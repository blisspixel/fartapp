"""Record deterministic Go-oracle reference parity snapshots for Go-free CI/local checks (#92)."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path


def run_oracle(binary: Path, args: list[str], stdin_bytes: bytes = b"") -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        [str(binary), *args],
        input=stdin_bytes,
        capture_output=True,
        check=False,
    )


def build_json_cases(repo_root: Path) -> list[dict[str, object]]:
    cases: list[dict[str, object]] = []

    for path in sorted((repo_root / "testdata" / "reservoir").glob("*.json")):
        rel = path.relative_to(repo_root).as_posix()
        cases.append({
            "id": f"reservoir/{path.stem}",
            "kind": "reservoir",
            "args": ["reservoir", "predict", "-", "--format", "json"],
            "stdin_file": rel,
            "expected_status": 0,
        })

    for path in sorted((repo_root / "testdata" / "restriction").glob("*.json")):
        rel = path.relative_to(repo_root).as_posix()
        op = "history" if path.stem.endswith("history") else "predict"
        cases.append({
            "id": f"restriction/{path.stem}",
            "kind": "restriction",
            "args": ["restriction", op, "-", "--format", "json"],
            "stdin_file": rel,
            "expected_status": 0,
        })

    for stem in ["ordinary-low-pressure", "isothermal-choked"]:
        rel = f"testdata/walk/{stem}.json"
        cases.append({
            "id": f"walk/{stem}/simulate",
            "kind": "walk",
            "args": ["walk", "simulate", "-", "--format", "json"],
            "stdin_file": rel,
            "expected_status": 0,
        })
        cases.append({
            "id": f"walk/{stem}/refine",
            "kind": "walk",
            "args": [
                "walk",
                "refine",
                "-",
                "--relative-tolerance",
                "1e-8",
                "--max-evaluations",
                "100000",
                "--format",
                "json",
            ],
            "stdin_file": rel,
            "expected_status": 0,
        })

    cases.append({
        "id": "reference/inspect",
        "kind": "reference",
        "args": ["reference", "inspect", "--format", "json"],
        "expected_status": 0,
    })

    reservoir_base = json.loads((repo_root / "testdata" / "reservoir" / "synthetic-mixture-adiabatic.json").read_text(encoding="utf-8"))
    bad_schema_req = dict(reservoir_base)
    bad_schema_req["schema"] = "unknown"

    restriction_base = json.loads((repo_root / "testdata" / "restriction" / "gamma15-choked.json").read_text(encoding="utf-8"))
    bad_law_req = json.loads(json.dumps(restriction_base))
    bad_law_req["area"]["law"] = "unknown"

    hostile = [
        ("hostile/empty-stdin", "reservoir", ["reservoir", "predict", "-", "--format", "json"], ""),
        ("hostile/duplicate-json-key", "reservoir", ["reservoir", "predict", "-", "--format", "json"], r'{"schema":"one","sch\u0065ma":"two"}'),
        ("hostile/unknown-reservoir-schema", "reservoir", ["reservoir", "predict", "-", "--format", "json"], json.dumps(bad_schema_req, separators=(",", ":"))),
        ("hostile/unknown-restriction-law", "restriction", ["restriction", "predict", "-", "--format", "json"], json.dumps(bad_law_req, separators=(",", ":"))),
    ]
    for cid, kind, args, text in hostile:
        cases.append({
            "id": cid,
            "kind": kind,
            "args": args,
            "stdin_text": text,
            "expected_status": 1,
        })

    return cases


def main() -> int:
    if len(sys.argv) != 3:
        print("usage: record_oracle_fixtures.py <go_oracle_bin> <output_json>", file=sys.stderr)
        return 2

    binary = Path(sys.argv[1]).resolve()
    output_path = Path(sys.argv[2]).resolve()
    repo_root = Path(__file__).resolve().parent.parent

    if not binary.is_file():
        print(f"error: oracle binary not found: {binary}", file=sys.stderr)
        return 1

    ver_proc = run_oracle(binary, ["version"])
    if ver_proc.returncode != 0 or ver_proc.stderr:
        print(f"error: failed to read oracle version: {ver_proc.stderr!r}", file=sys.stderr)
        return 1
    oracle_version = ver_proc.stdout.decode("utf-8").strip()

    commit_proc = subprocess.run(
        ["git", "rev-parse", "HEAD"],
        cwd=repo_root,
        capture_output=True,
        text=True,
        check=True,
    )
    recorded_commit = commit_proc.stdout.strip()

    json_cases = []
    for spec in build_json_cases(repo_root):
        if "stdin_file" in spec:
            stdin_bytes = (repo_root / str(spec["stdin_file"])).read_bytes()
        elif "stdin_text" in spec:
            stdin_bytes = str(spec["stdin_text"]).encode("utf-8")
        else:
            stdin_bytes = b""

        proc = run_oracle(binary, list(spec["args"]), stdin_bytes)  # type: ignore[arg-type]
        if proc.returncode != spec["expected_status"]:
            print(
                f"error: {spec['id']} returned {proc.returncode}, expected {spec['expected_status']}: {proc.stderr!r}",
                file=sys.stderr,
            )
            return 1
        if proc.stderr:
            print(f"error: {spec['id']} wrote unexpected stderr: {proc.stderr!r}", file=sys.stderr)
            return 1

        entry = dict(spec)
        entry["expected_json"] = json.loads(proc.stdout.decode("utf-8"))
        json_cases.append(entry)

    text_cases = []
    for intensity in ["1", "2", "3", "4", "5"]:
        proc = run_oracle(binary, [intensity])
        if proc.returncode != 0 or proc.stderr:
            print(f"error: toy intensity {intensity} failed", file=sys.stderr)
            return 1
        text_cases.append({
            "id": f"toy/intensity-{intensity}",
            "args": [intensity],
            "expected_status": 0,
            "expected_stdout": proc.stdout.decode("utf-8"),
        })

    doc = {
        "metadata": {
            "schema": "fart.go-oracle-parity-snapshots/v1",
            "oracle_version": oracle_version,
            "recorded_from_commit": recorded_commit,
            "case_count": len(json_cases) + len(text_cases),
        },
        "json_cases": json_cases,
        "text_cases": text_cases,
    }

    output_path.parent.mkdir(parents=True, exist_ok=True)
    with output_path.open("w", encoding="utf-8", newline="\n") as fh:
        json.dump(doc, fh, indent=2, sort_keys=True)
        fh.write("\n")

    print(f"Recorded {doc['metadata']['case_count']} Go oracle snapshots to {output_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
