# Performance, Hardware, and Resource Budgets

F.A.R.T. Lab targets deterministic, CPU-only, offline execution on modest
hardware so every laboratory experiment, audio render, archive verification, and
benchmark run remains accessible without specialized GPUs or cloud services.

## 1. Minimum CPU-only hardware targets

| Resource | Minimum Target (1.0 CLI & 2.0 TUI) | Optional 3.0 Native Enclosure / 3D Field |
| --- | --- | --- |
| CPU | Any 64-bit x86_64 or arm64 CPU (2 cores, 1.5 GHz+) | 4 cores, 2.0 GHz+ |
| RAM | 256 MiB available process memory | 1 GiB available (3D FV / Godot scene) |
| Storage | < 50 MiB installed binaries + fixtures | < 250 MiB including Godot export & archives |
| Audio hardware | None required (deterministic offline WAV synthesis) | Optional OS audio playback device |
| Network | Zero network required for all core, TUI, audio, and radio flows | Optional explicit `fart update verify` bundle fetch |

## 2. Latency and memory budgets

| Operation | Target Budget (CPU-only) | Enforcement |
| --- | --- | --- |
| CLI startup (`fart version`, `fart help`) | < 25 ms | Zero lazy network/plugin loading |
| Ordinary `fart quick` (`ref:rp1:v1` + WAV synthesis) | < 150 ms, < 32 MiB RSS | `O(count + H)` sonification cursor and bounded buffer sizing |
| Coupled blowdown `walk refine` (1e-10 relative tolerance) | < 100 ms | Regularized Gauss-Kronrod quadrature (max 1,000,000 evals hard cap) |
| `.fart` archive verification (`fart archive verify`) | < 50 ms | Bounded 64 KiB–8 MiB input ceilings before tree allocation |
| 1D / axisymmetric Euler FV benchmark (`fart field benchmark`) | < 200 ms | Bounded grid sizes and fixed-order conservative loops |
| 3D Euler FV enclosure check (`fart field 3d`) | < 500 ms (6x6x6 default) | Explicit CFL guard and step cap |
| Optional update verification (`fart update verify`) | < 20 ms | Pure-Rust SHA-256 & TUF expiry/version checks |
| Optional procedural radio / Symphony WAV export | < 500 ms per 6 s clip | Sample-rate cap and local 4× BS.1770-5 digital ceiling limiter (not ITU-T H.872 ear-exposure assessment) |

## 3. Ranked play fairness budgets (never wall-clock timed)

Ranked challenges (`G0`–`G4`, `C-Sharp Correspondence`, and `G5` Consortium)
strictly prohibit wall-clock speed penalties so disabled players, screen-reader
users, and slow CPU-only machines compete on identical terms:

- **Attempts budget:** Bounded by explicit session `max_attempts` (never seconds).
- **Actions / branches / checkpoints:** Counted in logical session ticks only.
- **Solver work & fidelity:** Accounted by deterministic evaluation counts and
  declared tolerances, never wall-clock duration.
- **Accessibility parity:** `--screen-reader`, `--ascii`, and `--no-joke` carry
  zero score or evaluation penalties, verified in
  `crates/fart-services/tests/wave13_assurance.rs`.

## 4. Measured release worker & 3-way GDExtension comparison (`scripts/benchmark_worker.py`)

Measured on Windows 11 (`10.0.26300-SP0`, `AMD64`, 32 logical CPUs) against the
release `fart.exe` binary (`40` iterations of off-grid continuous `eval_bench`,
plus multiverse, De Laval normal-shock nozzle, Hohmann orbital checks, in-process
`fart-gdext`, and fresh `fart bench` subprocess spawns):

| Workload / Metric | Measured Baseline | Budget / Contract |
| --- | --- | --- |
| Worker cold start (warm OS cache / post-build uncached) | `6.795 ms` / `665.993 ms` | `< 25 ms` warm OS cache |
| Persistent NDJSON worker `eval_bench` (median / p95 / max) | `3.133 ms` / `4.956 ms` / `6.050 ms` | `< 150 ms` |
| In-process `fart-gdext` (`NativeEnclosureBridge::eval_offgrid_bench_json`, median / p95 / max) | `3.019 ms` / `4.250 ms` / `4.283 ms` | Bit-identical SHA-256 parity (`true`) |
| In-process isolated Rust worker thread (`benchmark_bench_worker`, median / p95) | `3.189 ms` / `4.248 ms` | `< 150 ms` |
| Fresh subprocess `fart bench 115 1.12 0.77 1380` (10 spawns, median / p95 / max) | `13.710 ms` / `15.189 ms` / `15.189 ms` | Off-UI-thread desktop `Thread` |
| Invalid out-of-domain input rejection / immediate recovery | `0.047 ms` / `2.274 ms` | Zero silent clamping |
| Multiverse `eval_universe` (`earth-standard`) | `1.048 ms` | `< 25 ms` |
| De Laval `eval_nozzle` (`shock-inside-bell`, 33 stations + RK `Z`) | `0.463 ms` | `< 25 ms` |
| Tsiolkovsky + Hohmann `eval_mission` (`earth` LEO->GEO) | `0.136 ms` | `< 25 ms` |
| Peak worker process working set (RSS) | `6.57–6.68 MiB` | `< 32 MiB` |
| Cancellation, invalid-recovery & no-occurrence conformance | Verified (`true`) | Mandatory |

### Architectural decision (`#live-desktop-decision`)

- Steady-state solve latency differs by ~0.1 ms between in-process `fart-gdext`
  (`3.019 ms` median) and the persistent NDJSON `fart worker` (`3.133 ms`
  median), while fresh off-UI-thread CLI subprocess solves (`13.710 ms` median)
  also finish under one 60 Hz frame with zero main-thread blocking.
- All three paths share the exact same safe Rust `fart-services` solvers and
  produce bit-identical `record_sha256` digests (`fart data worker-bench --compare-gdext`).
- F.A.R.T. Lab therefore keeps the desktop client decoupled over background-thread
  CLI / persistent-worker execution rather than shipping C-ABI GDExtension native
  libraries across 5 desktop architectures (isolating faults, keeping worker RSS
  at ~6.7 MiB, and preserving clean signing boundaries). Revisit only if
  high-rate per-frame coupled fluid-structure updates require `< 1 ms` shared memory.

Reproduce on any machine with `python scripts/benchmark_worker.py <path-to-fart> 40`
or `fart data worker-bench --iterations 40 --compare-gdext`. Separate `egui`
client parity remains open under [ROADMAP.md](../ROADMAP.md#live-desktop-decision).
