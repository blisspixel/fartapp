"""Reproducible Go-free Rust build, parity, and policy rehearsal harness (#92).

Executes the Rust workspace build, lint, docs, unit/integration tests (including
all 23 recorded Go-oracle fixture snapshots and seeded fail-closed repoquality
tests), pure-Rust policy checks (`fart doctor --repo-check`), independent Python
challengers, and Markdown checks in a child environment with every `go`/`gofmt`
executable removed from `PATH` and `FARTAPP_GO_ORACLE` unset.

Does not delete Go sources or modify CI branch-protection requirements. Emits a
machine-readable JSON record (`fart.go-free-rehearsal/v1`) naming every check,
workflow step, and Rust test that still depends on Go prior to Stage 4 retirement.
"""

from __future__ import annotations

import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

REHEARSAL_SCHEMA = "fart.go-free-rehearsal/v1"
REPOQUALITY_SCHEMA = "fart.repoquality-report/v1"
SNAPSHOT_SCHEMA = "fart.go-oracle-parity-snapshots/v1"

GO_ENV_VARS_TO_UNSET = (
    "FARTAPP_GO_ORACLE",
    "GOROOT",
    "GOPATH",
    "GOBIN",
    "GOTOOLCHAIN",
    "GOCACHE",
    "GOMODCACHE",
)

_GO_DIR_RE = re.compile(r"(?i)(?:^|[\\/])go(?:[\\/]bin)?$")
_WORKFLOW_JOB_RE = re.compile(r"^  ([A-Za-z0-9_-]+):\s*$")
_WORKFLOW_STEP_NAME_RE = re.compile(r"^\s*-\s*name:\s*(.+?)\s*$")
_GO_WORKFLOW_PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("actions/setup-go", re.compile(r"actions/setup-go\b")),
    ("FARTAPP_GO_ORACLE", re.compile(r"\bFARTAPP_GO_ORACLE\b")),
    ("go command", re.compile(r"(?:^|[\s\"'`(;])go\s+(?:build|test|run|vet|mod|install|env)\b")),
    ("gofmt command", re.compile(r"\bgofmt\b")),
)
_RUST_FN_RE = re.compile(r"^\s*(?:pub\s+)?(?:async\s+)?fn\s+([A-Za-z0-9_]+)\s*\(")


def build_go_free_env(
    base_env: dict[str, str] | None = None,
    *,
    cargo_target_dir: str | None = None,
) -> dict[str, str]:
    """Return an environment with Go stripped from PATH and Go vars unset."""
    env = dict(os.environ if base_env is None else base_env)
    for var in GO_ENV_VARS_TO_UNSET:
        env.pop(var, None)

    path_key = "PATH"
    for key in list(env.keys()):
        if key.upper() == "PATH":
            path_key = key
            break

    raw_path = env.get(path_key, "")
    sep = os.pathsep
    entries = [p for p in raw_path.split(sep) if p]

    # Remove directories whose names indicate a Go toolchain directory.
    cleaned: list[str] = []
    for entry in entries:
        norm = entry.rstrip("\\/")
        if _GO_DIR_RE.search(norm):
            continue
        cleaned.append(entry)

    # Iteratively strip any remaining directory containing a `go` or `gofmt` binary.
    for tool in ("go", "gofmt"):
        for _ in range(32):
            probe_path = sep.join(cleaned)
            found = shutil.which(tool, path=probe_path)
            if not found:
                break
            bad_dir = os.path.normcase(os.path.normpath(str(Path(found).parent)))
            next_cleaned = [
                entry
                for entry in cleaned
                if os.path.normcase(os.path.normpath(entry)) != bad_dir
            ]
            if len(next_cleaned) == len(cleaned):
                raise RuntimeError(
                    f"unable to strip directory for {tool!r} ({found}) from PATH"
                )
            cleaned = next_cleaned

    final_path = sep.join(cleaned)
    for tool in ("go", "gofmt"):
        remaining = shutil.which(tool, path=final_path)
        if remaining is not None:
            raise RuntimeError(
                f"Go tool {tool!r} still resolvable after PATH scrubbing: {remaining}"
            )

    env[path_key] = final_path
    if cargo_target_dir:
        env["CARGO_TARGET_DIR"] = cargo_target_dir
    return env


def audit_workflow_go_dependencies(repo_root: Path) -> list[dict[str, Any]]:
    """Scan .github/workflows/*.yml for steps referencing Go or FARTAPP_GO_ORACLE."""
    workflows_dir = repo_root / ".github" / "workflows"
    findings: list[dict[str, Any]] = []
    if not workflows_dir.is_dir():
        return findings

    for wf_path in sorted(workflows_dir.glob("*.yml")):
        rel = wf_path.relative_to(repo_root).as_posix()
        current_job = "<top-level>"
        current_step = "<unnamed-step>"
        in_jobs = False
        seen_step_reasons: set[tuple[str, str, str]] = set()
        for lineno, raw_line in enumerate(
            wf_path.read_text(encoding="utf-8").splitlines(), start=1
        ):
            stripped = raw_line.strip()
            if not stripped or stripped.startswith("#"):
                continue
            if raw_line.startswith("jobs:"):
                in_jobs = True
                continue
            if in_jobs and not raw_line.startswith(" "):
                in_jobs = False
            if in_jobs:
                job_m = _WORKFLOW_JOB_RE.match(raw_line)
                if job_m:
                    current_job = job_m.group(1)
                    current_step = "<job-level>"
                    continue
                step_m = _WORKFLOW_STEP_NAME_RE.match(raw_line)
                if step_m:
                    current_step = step_m.group(1).strip("\"'")
                    continue
            for reason, pattern in _GO_WORKFLOW_PATTERNS:
                if pattern.search(raw_line):
                    dedup_key = (current_job, current_step, reason)
                    if dedup_key in seen_step_reasons:
                        continue
                    seen_step_reasons.add(dedup_key)
                    findings.append(
                        {
                            "file": rel,
                            "job": current_job,
                            "step": current_step,
                            "line": lineno,
                            "reason": reason,
                        }
                    )
    return findings


def audit_oracle_gated_rust_tests(repo_root: Path) -> list[dict[str, Any]]:
    """Find Rust integration tests gated on FARTAPP_GO_ORACLE."""
    crates_dir = repo_root / "crates"
    gated: list[dict[str, Any]] = []
    if not crates_dir.is_dir():
        return gated

    for rs_path in sorted(crates_dir.rglob("*.rs")):
        text = rs_path.read_text(encoding="utf-8")
        if "FARTAPP_GO_ORACLE" not in text:
            continue
        rel = rs_path.relative_to(repo_root).as_posix()
        current_fn = "<module>"
        seen: set[str] = set()
        for lineno, line in enumerate(text.splitlines(), start=1):
            fn_m = _RUST_FN_RE.match(line)
            if fn_m:
                current_fn = fn_m.group(1)
            if "FARTAPP_GO_ORACLE" in line and not line.lstrip().startswith("//"):
                if current_fn not in seen:
                    seen.add(current_fn)
                    gated.append(
                        {
                            "file": rel,
                            "test_function": current_fn,
                            "line": lineno,
                        }
                    )
    return gated


def inspect_recorded_oracle_snapshots(repo_root: Path) -> dict[str, Any]:
    """Validate and summarize testdata/oracle/snapshots.json."""
    snap_path = repo_root / "testdata" / "oracle" / "snapshots.json"
    if not snap_path.is_file():
        return {"present": False, "path": "testdata/oracle/snapshots.json", "case_count": 0}
    doc = json.loads(snap_path.read_text(encoding="utf-8"))
    meta = doc.get("metadata", {})
    if meta.get("schema") != SNAPSHOT_SCHEMA:
        raise ValueError(
            f"unexpected snapshot schema {meta.get('schema')!r}, expected {SNAPSHOT_SCHEMA!r}"
        )
    json_count = len(doc.get("json_cases", []))
    text_count = len(doc.get("text_cases", []))
    declared = int(meta.get("case_count", 0))
    if declared != json_count + text_count:
        raise ValueError(
            f"snapshot case_count mismatch: metadata={declared}, actual={json_count + text_count}"
        )
    return {
        "present": True,
        "path": "testdata/oracle/snapshots.json",
        "schema": meta["schema"],
        "oracle_version": meta.get("oracle_version"),
        "recorded_from_commit": meta.get("recorded_from_commit"),
        "json_cases": json_count,
        "text_cases": text_count,
        "case_count": declared,
    }


def audit_remaining_go_dependencies(repo_root: Path) -> dict[str, Any]:
    """Inventory all active Go artifacts, workflow steps, and oracle-gated tests."""
    go_roots = [
        rel
        for rel in ("go.mod", "cmd/fartapp", "internal", "tools/repoquality")
        if (repo_root / rel).exists()
    ]
    workflow_steps = audit_workflow_go_dependencies(repo_root)
    oracle_tests = audit_oracle_gated_rust_tests(repo_root)
    snapshots = inspect_recorded_oracle_snapshots(repo_root)
    return {
        "go_sources_still_present": go_roots,
        "workflow_steps_requiring_go": workflow_steps,
        "workflow_step_count": len(workflow_steps),
        "rust_tests_gated_on_live_oracle": oracle_tests,
        "rust_oracle_test_count": len(oracle_tests),
        "recorded_oracle_snapshots": snapshots,
    }


def verify_repo_check_json(stdout_text: str) -> dict[str, Any]:
    """Parse and fail-closed validate `fart doctor --repo-check --format json`."""
    doc = json.loads(stdout_text)
    if doc.get("schema") != REPOQUALITY_SCHEMA:
        raise ValueError(
            f"unexpected repoquality schema {doc.get('schema')!r}, expected {REPOQUALITY_SCHEMA!r}"
        )
    if doc.get("passed") is not True:
        raise ValueError(f"fart doctor --repo-check reported passed={doc.get('passed')!r}")
    return doc


def _resolve_command(cmd: list[str], env: dict[str, str]) -> list[str]:
    exe = shutil.which(cmd[0], path=env.get("PATH"))
    if exe is not None:
        return [exe, *cmd[1:]]
    return cmd


def _run_step(
    step_id: str,
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str],
    extra_env: dict[str, str] | None = None,
) -> tuple[dict[str, Any], subprocess.CompletedProcess[str]]:
    step_env = dict(env)
    if extra_env:
        step_env.update(extra_env)
    resolved = _resolve_command(cmd, step_env)
    start = time.monotonic()
    proc = subprocess.run(
        resolved,
        cwd=cwd,
        env=step_env,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    elapsed = round(time.monotonic() - start, 3)
    record = {
        "id": step_id,
        "command": cmd,
        "exit_code": proc.returncode,
        "status": "pass" if proc.returncode == 0 else "fail",
        "duration_seconds": elapsed,
        "go_required": False,
    }
    return record, proc


def _git_head(repo_root: Path, env: dict[str, str]) -> str:
    proc = subprocess.run(
        _resolve_command(["git", "rev-parse", "--short", "HEAD"], env),
        cwd=repo_root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    return proc.stdout.strip() if proc.returncode == 0 else "unknown"


def _rustc_version(repo_root: Path, env: dict[str, str]) -> str:
    proc = subprocess.run(
        _resolve_command(["rustc", "--version"], env),
        cwd=repo_root,
        env=env,
        capture_output=True,
        text=True,
        check=False,
    )
    return proc.stdout.strip() if proc.returncode == 0 else "unknown"


def _fart_binary_path(repo_root: Path, env: dict[str, str]) -> Path:
    target_root = Path(env["CARGO_TARGET_DIR"]) if env.get("CARGO_TARGET_DIR") else repo_root / "target"
    suffix = ".exe" if os.name == "nt" else ""
    return target_root / "debug" / f"fart{suffix}"


def run_rehearsal(args: argparse.Namespace) -> dict[str, Any]:
    repo_root = Path(args.root).resolve() if args.root else Path(__file__).resolve().parent.parent
    go_free_env = build_go_free_env(cargo_target_dir=args.target_dir)
    remaining = audit_remaining_go_dependencies(repo_root)

    steps: list[dict[str, Any]] = []
    repo_check_summary: dict[str, Any] | None = None
    failed = False

    if not args.check_only:
        plan: list[tuple[str, list[str], dict[str, str] | None]] = [
            ("cargo_fmt_check", ["cargo", "fmt", "--all", "--check"], None),
            (
                "cargo_clippy",
                [
                    "cargo",
                    "clippy",
                    "--locked",
                    "--workspace",
                    "--all-targets",
                    "--all-features",
                    "--",
                    "-D",
                    "warnings",
                ],
                None,
            ),
            (
                "cargo_doc",
                ["cargo", "doc", "--locked", "--workspace", "--no-deps"],
                {"RUSTDOCFLAGS": "-D warnings"},
            ),
            ("cargo_build", ["cargo", "build", "--locked", "--workspace"], None),
        ]

        if args.quick:
            plan.extend(
                [
                    (
                        "cargo_test_recorded_oracle_parity",
                        [
                            "cargo",
                            "test",
                            "--locked",
                            "-p",
                            "fart-cli",
                            "--test",
                            "parity",
                            "go_free_recorded_oracle_fixture_parity",
                        ],
                        None,
                    ),
                    (
                        "cargo_test_repoquality_seeded_defects",
                        [
                            "cargo",
                            "test",
                            "--locked",
                            "-p",
                            "fart-services",
                            "--test",
                            "wave18_repoquality",
                        ],
                        None,
                    ),
                ]
            )
        else:
            plan.extend(
                [
                    (
                        "cargo_test_all_features",
                        ["cargo", "test", "--locked", "--workspace", "--all-features"],
                        None,
                    ),
                    (
                        "cargo_test_no_default_features",
                        ["cargo", "test", "--locked", "--workspace", "--no-default-features"],
                        None,
                    ),
                ]
            )

        fart_bin = _fart_binary_path(repo_root, go_free_env)
        plan.extend(
            [
                (
                    "fart_doctor_repo_check",
                    [str(fart_bin), "doctor", "--repo-check", "--root", str(repo_root), "--format", "json"],
                    None,
                ),
                (
                    "dock_challenger",
                    [sys.executable, str(repo_root / "scripts" / "dock_challenger.py"), str(fart_bin)],
                    None,
                ),
                (
                    "bench_audit",
                    [sys.executable, str(repo_root / "scripts" / "bench_audit.py"), str(fart_bin)],
                    None,
                ),
            ]
        )

        if args.coverage_json:
            plan.append(
                (
                    "fart_doctor_rust_coverage",
                    [
                        str(fart_bin),
                        "doctor",
                        "--rust-coverage",
                        str(Path(args.coverage_json).resolve()),
                        "--root",
                        str(repo_root),
                        "--aggregate",
                        "90",
                        "--package",
                        "80",
                    ],
                    None,
                )
            )

        cargo_deny_available = shutil.which("cargo-deny", path=go_free_env.get("PATH")) is not None
        if cargo_deny_available or args.require_cargo_deny:
            plan.append(("cargo_deny_check", ["cargo", "deny", "--locked", "check"], None))
        else:
            steps.append(
                {
                    "id": "cargo_deny_check",
                    "command": ["cargo", "deny", "--locked", "check"],
                    "exit_code": None,
                    "status": "skipped",
                    "reason": "cargo-deny not installed on PATH",
                    "duration_seconds": 0.0,
                    "go_required": False,
                }
            )

        if not args.skip_markdown:
            plan.extend(
                [
                    ("npm_test_markdown", ["npm", "run", "test:markdown"], None),
                    ("npm_lint_markdown", ["npm", "run", "lint:markdown"], None),
                ]
            )

        for step_id, cmd, extra_env in plan:
            rec, proc = _run_step(step_id, cmd, cwd=repo_root, env=go_free_env, extra_env=extra_env)
            if step_id == "fart_doctor_repo_check" and proc.returncode == 0:
                try:
                    repo_check_summary = verify_repo_check_json(proc.stdout)
                except ValueError as exc:
                    rec["status"] = "fail"
                    rec["error"] = str(exc)
            if rec["status"] != "pass":
                failed = True
                tail = (proc.stderr or proc.stdout).strip().splitlines()[-15:]
                rec["output_tail"] = "\n".join(tail)
                steps.append(rec)
                break
            steps.append(rec)

    report = {
        "schema": REHEARSAL_SCHEMA,
        "git_commit": _git_head(repo_root, go_free_env),
        "rustc_version": _rustc_version(repo_root, go_free_env),
        "platform": platform.platform(),
        "go_absent_from_path": shutil.which("go", path=go_free_env.get("PATH")) is None,
        "gofmt_absent_from_path": shutil.which("gofmt", path=go_free_env.get("PATH")) is None,
        "fartapp_go_oracle_unset": "FARTAPP_GO_ORACLE" not in go_free_env,
        "mode": "check-only" if args.check_only else ("quick" if args.quick else "full"),
        "passed": not failed,
        "steps": steps,
        "repo_check_report": repo_check_summary,
        "remaining_go_dependencies": remaining,
    }
    return report


def parse_args(argv: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Run a reproducible Go-free build, parity, and policy rehearsal for fartapp (#92)."
    )
    parser.add_argument("--root", help="Repository root (defaults to parent of scripts/).")
    parser.add_argument("--target-dir", help="Optional CARGO_TARGET_DIR override.")
    parser.add_argument("--report-json", help="Optional path to write the JSON rehearsal report.")
    parser.add_argument("--coverage-json", help="Optional cargo-llvm-cov JSON summary to enforce.")
    parser.add_argument(
        "--check-only",
        action="store_true",
        help="Verify PATH scrubbing and remaining Go dependency inventory without running builds.",
    )
    parser.add_argument(
        "--quick",
        action="store_true",
        help="Run fmt, clippy, doc, build, recorded-oracle parity, repoquality seeded defects, challengers, and markdown checks.",
    )
    parser.add_argument("--skip-markdown", action="store_true", help="Skip npm markdown checks.")
    parser.add_argument(
        "--require-cargo-deny",
        action="store_true",
        help="Fail instead of skipping if cargo-deny is not installed.",
    )
    return parser.parse_args(argv)


def main(argv: list[str] | None = None) -> int:
    args = parse_args(argv)
    report = run_rehearsal(args)
    rendered = json.dumps(report, indent=2, sort_keys=True) + "\n"
    if args.report_json:
        out_path = Path(args.report_json)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(rendered, encoding="utf-8", newline="\n")
    sys.stdout.write(rendered)
    return 0 if report["passed"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
