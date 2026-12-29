# Go-Free Rust Build & Policy Rehearsal (#92)

This document records Stage 3 and Wave 4 (`#92`) evidence toward future Go oracle retirement: verifying that the pure-Rust workspace, native `repoquality` policy checks, LLVM coverage floor enforcement, recorded Go-oracle fixture parity (`testdata/oracle/snapshots.json`), independent Python challengers, and Markdown documentation checks run with **no Go compiler or `go` shim on `PATH`** and **`FARTAPP_GO_ORACLE` unset**.

Go remains active in the repository and in CI branch protection until an explicit Stage 4 oracle-retirement decision is made.

---

## Pure-Rust Repository & Coverage Gates

`crates/fart-services/src/repoquality.rs` and `fart doctor` implement pure-Rust equivalents of the repository policy and Rust coverage gates in `internal/repoquality/`, paired in CI (`rust-quality`) as a dual-gate alongside Go's `repoquality`:

| Go Gate (`go run ./tools/repoquality ...`) | Pure-Rust CLI Equivalent (`fart doctor ...`) | What It Verifies |
| --- | --- | --- |
| `repository` (`dependencies`) | `--repo-check` | `package-lock.json` allowed npm licenses plus Go-free Cargo manifests (`Cargo.toml`, `crates/*/Cargo.toml`) |
| `repository` (`links`) | `--repo-check` | Local Markdown file and `#heading` fragment links across non-excluded Markdown files |
| `repository` (`media`) | `--repo-check` | `docs/media/manifest.json` assets match tracked `docs/media/` files and minimum dimensions |
| `repository` (`plugin`) | `--repo-check` | Portable `skills/fartapp-lab/SKILL.md` and `plugin.json` manifest structure and CLI recipes |
| `repository` (`assurance`) | `--repo-check` | `internal/assurance/registry.json` invariants map to real Go test declarations and Rust checks |
| `repository` (`workflows`) | `--repo-check` | `.github/workflows/*.yml` actions pin full 40-hex commit SHAs |
| `rust-coverage --profile ...` | `--rust-coverage <PATH>` | `cargo-llvm-cov --json --summary-only` meets `>= 90%` aggregate and `>= 80%` per-crate line coverage |

Fail-closed regression tests in `crates/fart-services/tests/wave18_repoquality.rs` (`seeded_defects_fail_closed_in_every_ported_check`) and `crates/fart-cli/tests/wave18_cli.rs` verify that seeded policy violations (unlisted npm license, dangling link, missing media manifest asset, malformed plugin skill, broken assurance target, unpinned workflow action, or below-floor crate coverage) fail non-zero without shelling out to Go.

## Recorded Go-Oracle Parity Fixtures (Wave 4 of `#92`)

`testdata/oracle/snapshots.json` (generated reproducibly via `python3 scripts/record_oracle_fixtures.py <fartapp> testdata/oracle/snapshots.json`) archives 23 Go oracle reference outputs covering all reservoir fixtures, restriction fixtures, walk `simulate`/`refine` runs, `reference inspect`, 4 representative hostile-input rejections, and all 5 toy intensities:

- **Always-on Go-free check:** `go_free_recorded_oracle_fixture_parity` in `crates/fart-cli/tests/parity.rs` runs on every `cargo test` invocation, even when Go is absent from `PATH` and `FARTAPP_GO_ORACLE` is unset, verifying Rust matches all 23 recorded Go oracle outputs within declared residual and relative tolerances.
- **Fail-closed drift control:** `recorded_oracle_snapshot_comparison_rejects_seeded_drift` in `crates/fart-cli/tests/parity.rs` verifies that seeded numeric (0.1% pressure) or structural (missing contract field) drift fails the recorded-snapshot comparison closed.
- **Anti-drift oracle check:** When `FARTAPP_GO_ORACLE` is set (as in CI `rust-quality` and 3-OS `rust-test`), `recorded_oracle_snapshots_match_live_go_oracle_when_enabled` confirms the live Go binary still matches `testdata/oracle/snapshots.json`, preventing silent fixture drift while Go remains active.

---

## Automated Go-Free Rehearsal Harness

`scripts/rehearse_go_free.py` (covered by offline unit tests in `scripts/test_rehearse_go_free.py`) automates the Go-free rehearsal reproducibly across Windows, Linux, and macOS:

1. Strips every directory containing `go`, `go.exe`, `go.cmd`, `gofmt`, or matching a `\go` / `/go/bin` segment from child `PATH`, unsets `FARTAPP_GO_ORACLE`, `GOROOT`, `GOPATH`, `GOBIN`, `GOTOOLCHAIN`, `GOCACHE`, and `GOMODCACHE`, and fails closed if `shutil.which("go")` or `shutil.which("gofmt")` remains resolvable.
2. Runs the full Go-free verification pipeline: `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `cargo doc --locked --workspace --no-deps` (`RUSTDOCFLAGS=-D warnings`), `cargo build --locked --workspace`, `cargo test --locked --workspace --all-features`, `cargo test --locked --workspace --no-default-features`, `fart doctor --repo-check --format json` (validating `schema == "fart.repoquality-report/v1"` and `passed == true`), `scripts/dock_challenger.py`, `scripts/bench_audit.py`, `cargo deny --locked check`, `npm run test:markdown`, and `npm run lint:markdown` (plus optional `fart doctor --rust-coverage <path> --aggregate 90 --package 80` via `--coverage-json`).
3. Scans `.github/workflows/*.yml`, `crates/` Rust tests, and `testdata/oracle/snapshots.json` dynamically to emit a structured `fart.go-free-rehearsal/v1` JSON report naming every remaining Go dependency.

Run the harness and its unit tests locally with:

```sh
python3 -m unittest -v scripts/test_rehearse_go_free.py
python3 scripts/rehearse_go_free.py --report-json artifacts/go-free-rehearsal.json
```

For a fast check of PATH scrubbing and the remaining Go-dependency inventory without running full builds:

```sh
python3 scripts/rehearse_go_free.py --check-only
```

With a generated `cargo llvm-cov --locked --workspace --all-features --json --summary-only --output-path target/rust.json` profile, include the pure-Rust coverage floor check directly:

```sh
python3 scripts/rehearse_go_free.py --coverage-json target/rust.json
```

### Observed Rehearsal Results (`rustc 1.101.0`, Post-`f65a167`)

Exact observed results from running `python3 scripts/rehearse_go_free.py` on Windows (`Windows-11-10.0.26300-SP0`, `rustc 1.101.0 (4fe83d837 2026-12-22)`) with `go_absent_from_path: true`, `gofmt_absent_from_path: true`, and `fartapp_go_oracle_unset: true`:

- **12/12 Go-free steps passed** (`passed: true`, exit code `0`):
  - `cargo fmt --all --check`: PASS (`1.80s`)
  - `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`: PASS (`5.68s`)
  - `cargo doc --locked --workspace --no-deps` (`RUSTDOCFLAGS=-D warnings`): PASS (`10.31s`)
  - `cargo build --locked --workspace`: PASS (`7.30s`)
  - `cargo test --locked --workspace --all-features`: PASS (`154.20s`), including `go_free_recorded_oracle_fixture_parity` (all 23 snapshots in `testdata/oracle/snapshots.json`), `recorded_oracle_snapshot_comparison_rejects_seeded_drift`, and `seeded_defects_fail_closed_in_every_ported_check`; only the 6 tests explicitly gated on `FARTAPP_GO_ORACLE` skipped live Go binary execution.
  - `cargo test --locked --workspace --no-default-features`: PASS (`91.55s`)
  - `fart doctor --repo-check --format json`: PASS (`0.79s`), verifying `54` npm development packages (`MIT=53`, `PSF-2.0=1`; Go-free check passed), `959` local Markdown links in `105` files, `14` media assets, Agent Plugins `1.0.0` (`1` skill, `13` CLI recipes), `39` assurance invariants (`104` distinct Go declarations, `5` distinct Rust checks), and `23` workflow action pins in `4` files, matching `go run ./tools/repoquality repository` 1:1.
  - `scripts/dock_challenger.py`: PASS (`0.20s`)
  - `scripts/bench_audit.py`: PASS (`9.68s`)
  - `cargo deny --locked check`: PASS (`16.76s`)
  - `npm run test:markdown`: PASS (`10.72s`)
  - `npm run lint:markdown`: PASS (`2.61s`)
- **LLVM coverage parity (prior Wave 4 check, `5d0eb94`):** `fart doctor --rust-coverage target/rust.json --aggregate 90 --package 80` matched `go run ./tools/repoquality rust-coverage` 1:1 across all six crates (`fart-domain 99.8% (466/467)`, `fart-core 94.1% (16557/17589)`, `fart-services 88.3% (21471/24309)`, `fart-tui 92.8% (1141/1230)`, `fart-gdext 98.4% (311/316)`, `fart-cli 86.3% (6104/7070)`, aggregate `90.3% (46050/50981)`).

---

## Checks That Still Require Go Until Stage 4 Retirement

Removing Go in this repository is explicitly **not** complete until a separate Stage 4 decision updates GitHub workflows and branch protection. The live workflow and source audit (`scripts/rehearse_go_free.py --check-only`) records **28 workflow step dependencies** and **6 `FARTAPP_GO_ORACLE`-gated Rust tests** that still depend on Go:

1. **Go oracle binary & cross-language differential parity (6 Rust tests):** Building `./cmd/fartapp` with Go in `.github/workflows/ci.yml` (`rust-quality` and `rust-test`) and running `go_oracle_parity_when_explicitly_enabled`, `restriction_and_history_full_go_reports_when_explicitly_enabled`, `recorded_oracle_snapshots_match_live_go_oracle_when_enabled`, `walk_and_reference_go_rust_parity_when_explicitly_enabled`, `randomized_go_rust_parity_within_tight_ulp_bound` (`crates/fart-cli/tests/parity.rs`), plus `stage2_go_compat_commands_and_optional_go_oracle_parity` (`crates/fart-cli/tests/wave8_cli_worker_compat.rs`) with `FARTAPP_GO_ORACLE` set.
2. **Required Go CI & branch-protection checks (`.github/workflows/ci.yml`):** `Build, lint, fuzz, race, and coverage` (`quality`, 14 Go steps) and `Test on ${{ matrix.os }}` (`test`, 4 Go steps), including `internal/cli/surface_test.go`, `go test -race`, and `go test -shuffle=on -count=20 ./...`.
3. **Remaining Go CLI tools in CI `quality` and `dependency-audit.yml`:** `go run ./tools/repoquality fuzz --time 5s`, `go run ./tools/repoquality coverage --profile coverage.out --aggregate 90 --package 80`, `go run golang.org/x/vuln/cmd/govulncheck@v1.11.0 ./...` (in both `ci.yml` `quality` and `.github/workflows/dependency-audit.yml` `audit`, 2 Go steps), and `go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.12`.

### Stage 4 Retirement Prerequisites

Before deleting Go sources (`go.mod`, `cmd/fartapp`, `internal/`, `tools/repoquality/`) or removing Go from CI:

1. Record an explicit maintainer decision to retire the Go reference oracle (`#92`).
2. Switch `.github/workflows/ci.yml` policy and Rust coverage gates from `go run ./tools/repoquality` to `fart doctor --repo-check` and `fart doctor --rust-coverage`, remove the Go `govulncheck` job steps in `ci.yml` and `dependency-audit.yml`, and provide standalone workflow-lint/fuzz replacements for `actionlint` and `repoquality fuzz`.
3. Update branch protection required checks so retiring `quality` and `test` does not stall PRs.

---

## Scientific Honesty Scope

Building, linting, and testing the Rust workspace without Go establishes **single-language software verification** of the Rust implementation and repository policy rules. It does **not** constitute cross-language differential oracle agreement (which requires `FARTAPP_GO_ORACLE` or an archival reference artifact) and does **not** constitute empirical physical validation against calibrated laboratory measurements.
