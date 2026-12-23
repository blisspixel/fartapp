"""Measure cold start, off-grid median/p95 latency, invalid-input recovery,
and cooperative cancellation on the isolated local Rust worker (`fart worker`)."""
import json
import math
import os
import platform
import statistics
import subprocess
import sys
import threading
import time
from pathlib import Path

MAX_RESPONSE_BYTES = 1024 * 1024
REQUEST_TIMEOUT_S = 60.0
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000


def get_process_rss_mib(pid):
    """Best-effort OS peak/current RSS for the worker child process in MiB."""
    try:
        if sys.platform == "win32":
            import ctypes
            from ctypes import wintypes

            class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
                _fields_ = [
                    ("cb", wintypes.DWORD),
                    ("PageFaultCount", wintypes.DWORD),
                    ("PeakWorkingSetSize", ctypes.c_size_t),
                    ("WorkingSetSize", ctypes.c_size_t),
                    ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                    ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                    ("PagefileUsage", ctypes.c_size_t),
                    ("PeakPagefileUsage", ctypes.c_size_t),
                ]

            kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)
            kernel32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
            kernel32.OpenProcess.restype = wintypes.HANDLE
            kernel32.CloseHandle.argtypes = [wintypes.HANDLE]
            kernel32.CloseHandle.restype = wintypes.BOOL

            psapi = ctypes.WinDLL("psapi", use_last_error=True)
            psapi.GetProcessMemoryInfo.argtypes = [
                wintypes.HANDLE,
                ctypes.POINTER(PROCESS_MEMORY_COUNTERS),
                wintypes.DWORD,
            ]
            psapi.GetProcessMemoryInfo.restype = wintypes.BOOL

            hproc = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, int(pid))
            if hproc:
                try:
                    counters = PROCESS_MEMORY_COUNTERS()
                    counters.cb = ctypes.sizeof(counters)
                    if psapi.GetProcessMemoryInfo(
                        hproc, ctypes.byref(counters), counters.cb
                    ):
                        return round(counters.PeakWorkingSetSize / (1024.0 * 1024.0), 2)
                finally:
                    kernel32.CloseHandle(hproc)
        elif Path(f"/proc/{pid}/status").is_file():
            for line in Path(f"/proc/{pid}/status").read_text(encoding="utf-8").splitlines():
                if line.startswith("VmHWM:"):
                    kb = int(line.split()[1])
                    return round(kb / 1024.0, 2)
    except (OSError, ValueError, IndexError, AttributeError, OverflowError):
        return None
    except Exception as exc:
        if exc.__class__.__name__ == "ArgumentError":
            return None
        raise
    return None


def send_req(proc, payload, timeout_s=REQUEST_TIMEOUT_S):
    line = (json.dumps(payload, separators=(",", ":")) + "\n").encode("utf-8")
    timed_out = threading.Event()

    def _on_timeout():
        timed_out.set()
        try:
            proc.kill()
        except OSError:
            pass

    timer = threading.Timer(timeout_s, _on_timeout)
    timer.daemon = True
    timer.start()
    try:
        t0 = time.perf_counter()
        proc.stdin.write(line)
        proc.stdin.flush()
        resp_bytes = proc.stdout.readline(MAX_RESPONSE_BYTES)
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
    finally:
        timer.cancel()
    if timed_out.is_set():
        raise RuntimeError(f"worker timed out after {timeout_s:.1f}s")
    if not resp_bytes:
        raise RuntimeError("worker closed stdout unexpectedly")
    if not resp_bytes.endswith(b"\n"):
        raise RuntimeError("worker response exceeded bounded byte size")
    return json.loads(resp_bytes.decode("utf-8")), elapsed_ms


def benchmark_worker(binary, iterations=20):
    if iterations < 1 or iterations > 2000:
        raise ValueError("iterations must be in 1..=2000")
    t_start = time.perf_counter()
    proc = subprocess.Popen(
        [str(binary), "worker"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
    )
    try:
        ping_resp, _ = send_req(proc, {"schema": "fart.worker-request/v1", "seq": 1, "op": "ping"})
        cold_start_ms = (time.perf_counter() - t_start) * 1000.0
        if ping_resp.get("status") != "ok":
            raise RuntimeError(f"ping failed: {ping_resp}")
        if "enclosure_frame" not in ping_resp.get("result", {}).get("operations", []):
            raise RuntimeError(f"ping missing enclosure_frame capability: {ping_resp}")

        eval_latencies = []
        for i in range(iterations):
            v_ml = 75.0 + (i % 10) * 11.5
            a_mm2 = 0.75 + (i % 5) * 0.22
            cd = 0.72 + (i % 4) * 0.04
            pa = 650.0 + (i % 7) * 380.0
            resp, dt_ms = send_req(
                proc,
                {
                    "schema": "fart.worker-request/v1",
                    "seq": 10 + i,
                    "op": "eval_bench",
                    "volume_ml": v_ml,
                    "area_mm2": a_mm2,
                    "cd": cd,
                    "overpressure_pa": pa,
                },
            )
            if resp.get("status") != "ok" or not resp.get("result", {}).get("record_sha256"):
                raise RuntimeError(f"off-grid eval {i} failed: {resp}")
            eval_latencies.append(dt_ms)

        # Invalid-input diagnostic & immediate recovery check
        bad_resp, bad_ms = send_req(
            proc,
            {
                "schema": "fart.worker-request/v1",
                "seq": 100,
                "op": "eval_bench",
                "volume_ml": 999.0,
                "area_mm2": 0.1,
                "cd": 0.8,
                "overpressure_pa": 930.0,
            },
        )
        if bad_resp.get("status") != "error" or bad_resp.get("error", {}).get("code") != "out_of_domain":
            raise RuntimeError(f"expected out_of_domain error: {bad_resp}")

        rec_resp, rec_ms = send_req(
            proc,
            {
                "schema": "fart.worker-request/v1",
                "seq": 101,
                "op": "eval_bench",
                "volume_ml": 100.0,
                "area_mm2": 1.0,
                "cd": 0.8,
                "overpressure_pa": 930.0,
            },
        )
        if rec_resp.get("status") != "ok":
            raise RuntimeError(f"recovery after invalid input failed: {rec_resp}")

        # Cooperative cancellation check
        cancel_resp, _ = send_req(
            proc, {"schema": "fart.worker-request/v1", "seq": 102, "op": "cancel", "target_seq": 103}
        )
        skipped_resp, _ = send_req(
            proc,
            {
                "schema": "fart.worker-request/v1",
                "seq": 103,
                "op": "eval_bench",
                "volume_ml": 100.0,
                "area_mm2": 1.0,
                "cd": 0.8,
                "overpressure_pa": 930.0,
            },
        )
        if cancel_resp.get("status") != "cancelled" or skipped_resp.get("status") != "cancelled":
            raise RuntimeError(f"cancellation contract failed: {cancel_resp} / {skipped_resp}")

        # No-occurrence enclosure conformance & dual-branch Mach-area check
        no_occ, _ = send_req(
            proc, {"schema": "fart.worker-request/v1", "seq": 104, "op": "enclosure_frame", "mode": "no-occurrence"}
        )
        if no_occ.get("result", {}).get("spatial_room_active") or no_occ.get("result", {}).get("audio_active"):
            raise RuntimeError(f"no-occurrence fabricated room/audio: {no_occ}")

        roots, _ = send_req(
            proc, {"schema": "fart.worker-request/v1", "seq": 105, "op": "calc_mach_area", "area_ratio": 2.0, "gamma": 1.4}
        )
        if roots.get("result", {}).get("branch_count") != 2:
            raise RuntimeError(f"expected 2 Mach-area branches: {roots}")

        # Wave 9/10 Multiverse, De Laval Nozzle, and Hohmann Mission timings
        univ_resp, univ_ms = send_req(
            proc, {"schema": "fart.worker-request/v1", "seq": 106, "op": "eval_universe", "universe": "earth-standard"}
        )
        if univ_resp.get("status") != "ok":
            raise RuntimeError(f"eval_universe failed: {univ_resp}")

        noz_resp, noz_ms = send_req(
            proc, {"schema": "fart.worker-request/v1", "seq": 107, "op": "eval_nozzle", "scenario": "shock-inside-bell"}
        )
        if noz_resp.get("status") != "ok" or noz_resp.get("result", {}).get("regime", {}).get("id") != "shock-inside-nozzle":
            raise RuntimeError(f"eval_nozzle failed: {noz_resp}")

        mis_resp, mis_ms = send_req(
            proc,
            {
                "schema": "fart.worker-request/v1",
                "seq": 108,
                "op": "eval_mission",
                "body": "earth",
                "dry_mass_kg": 10000.0,
                "propellant_mass_kg": 30000.0,
                "specific_impulse_s": 380.0,
                "thrust_n": 1000000.0,
            },
        )
        if mis_resp.get("status") != "ok" or not mis_resp.get("result", {}).get("transfer", {}).get("transfer_feasible"):
            raise RuntimeError(f"eval_mission failed: {mis_resp}")

        peak_rss_mib = get_process_rss_mib(proc.pid)

        proc.stdin.write(
            (json.dumps({"schema": "fart.worker-request/v1", "seq": 999, "op": "shutdown"}) + "\n").encode("utf-8")
        )
        proc.stdin.flush()
        rc = proc.wait(timeout=10)
        if rc != 0:
            raise RuntimeError(f"worker exited with non-zero status {rc}")
    finally:
        if proc.poll() is None:
            proc.kill()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                pass
        for stream in (proc.stdin, proc.stdout):
            if stream is not None:
                try:
                    stream.close()
                except OSError:
                    pass

    sorted_ms = sorted(eval_latencies)
    p50 = statistics.median(sorted_ms)
    p95_idx = min(len(sorted_ms) - 1, max(0, math.ceil(0.95 * len(sorted_ms)) - 1))

    # Compare against in-process GDExtension / worker-thread parity (`fart data worker-bench --compare-gdext`, max 50)
    gdext_iters = min(iterations, 50)
    gdext_raw = subprocess.check_output(
        [str(binary), "data", "worker-bench", "--iterations", str(gdext_iters), "--compare-gdext"],
        timeout=120,
    )
    gdext_doc = json.loads(gdext_raw.decode("utf-8"))
    cmp_gd = gdext_doc.get("compare_gdext", {})
    if not cmp_gd.get("gdext_payload_parity"):
        raise RuntimeError(f"GDExtension payload parity check failed: {gdext_doc}")

    # Compare against fresh per-call OS subprocess spawns (`fart bench ...`)
    sub_count = min(iterations, 10)
    sub_latencies = []
    expected_sha = None
    for idx in range(sub_count):
        t_sub = time.perf_counter()
        sub_out = subprocess.check_output(
            [str(binary), "bench", "115", "1.12", "0.77", "1380"],
            timeout=60,
        )
        dt_sub = (time.perf_counter() - t_sub) * 1000.0
        sub_doc = json.loads(sub_out.decode("utf-8"))
        sha = sub_doc.get("record_sha256", "")
        if len(sha) != 64:
            raise RuntimeError(f"subprocess bench missing SHA-256: {idx}")
        if expected_sha is None:
            expected_sha = sha
        elif sha != expected_sha:
            raise RuntimeError(f"subprocess determinism mismatch: {sha} != {expected_sha}")
        sub_latencies.append(dt_sub)
    sub_sorted = sorted(sub_latencies)
    sub_p50 = statistics.median(sub_sorted)
    sub_p95_idx = min(len(sub_sorted) - 1, max(0, math.ceil(0.95 * len(sub_sorted)) - 1))

    return {
        "schema": "fart.worker-benchmark-report/v1",
        "os": platform.platform(),
        "machine": platform.machine(),
        "cpu_count": os.cpu_count(),
        "iterations": iterations,
        "cold_start_ms": round(cold_start_ms, 3),
        "median_eval_ms": round(p50, 3),
        "p95_eval_ms": round(sorted_ms[p95_idx], 3),
        "max_eval_ms": round(sorted_ms[-1], 3),
        "invalid_reject_ms": round(bad_ms, 3),
        "recovery_eval_ms": round(rec_ms, 3),
        "universe_eval_ms": round(univ_ms, 3),
        "nozzle_eval_ms": round(noz_ms, 3),
        "mission_eval_ms": round(mis_ms, 3),
        "peak_rss_mib": peak_rss_mib,
        "invalid_recovery_verified": True,
        "cancellation_verified": True,
        "no_occurrence_conformance_verified": True,
        "three_way_comparison": {
            "in_process_gdext": {
                "cold_ms": round(float(cmp_gd.get("gdext_cold_ms", 0.0)), 3),
                "median_ms": round(float(cmp_gd.get("gdext_median_ms", 0.0)), 3),
                "p95_ms": round(float(cmp_gd.get("gdext_p95_ms", 0.0)), 3),
                "max_ms": round(float(cmp_gd.get("gdext_max_ms", 0.0)), 3),
                "payload_parity_verified": bool(cmp_gd.get("gdext_payload_parity", False)),
            },
            "isolated_worker_thread_in_process": {
                "median_ms": round(float(gdext_doc.get("warm_median_ms", 0.0)), 3),
                "p95_ms": round(float(gdext_doc.get("warm_p95_ms", 0.0)), 3),
            },
            "persistent_ndjson_worker": {
                "cold_start_ms": round(cold_start_ms, 3),
                "median_ms": round(p50, 3),
                "p95_ms": round(sorted_ms[p95_idx], 3),
                "max_ms": round(sorted_ms[-1], 3),
                "peak_rss_mib": peak_rss_mib,
            },
            "fresh_subprocess": {
                "samples": sub_count,
                "median_ms": round(sub_p50, 3),
                "p95_ms": round(sub_sorted[sub_p95_idx], 3),
                "max_ms": round(sub_sorted[-1], 3),
            },
        },
    }


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: python scripts/benchmark_worker.py <path-to-fart-binary> [iterations]")
    bin_path = Path(sys.argv[1]).resolve()
    if not bin_path.is_file():
        raise SystemExit(f"missing fart executable: {bin_path}")
    try:
        iters = int(sys.argv[2]) if len(sys.argv) > 2 else 20
    except ValueError as exc:
        raise SystemExit(f"invalid integer iterations: {sys.argv[2]!r}") from exc
    report = benchmark_worker(bin_path, iters)
    print(json.dumps(report, indent=2))
