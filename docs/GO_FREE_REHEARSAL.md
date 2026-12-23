# Go-Free Rust Build & Policy Rehearsal (#92)

This document records Stage 3 evidence toward future Go oracle retirement: verifying that the pure-Rust workspace, native `repoquality` policy checks, LLVM coverage floor enforcement, and Markdown documentation checks run with **no Go compiler or `go` shim on `PATH`** and **`FARTAPP_GO_ORACLE` unset**.

Go remains active in the repository and in CI branch protection until an explicit Stage 4 oracle-retirement decision is made.

---

## Pure-Rust Repository & Coverage Gates

`crates/fart-services/src/repoquality.rs` and `fart doctor` implement pure-Rust equivalents of the repository policy and Rust coverage gates in `internal/repoquality/`:

| Go Gate (`go run ./tools/repoquality ...`) | Pure-Rust CLI Equivalent (`fart doctor ...`) | What It Verifies |
| --- | --- | --- |
| `repository` (`dependencies`) | `--repo-check` | `package-lock.json` allowed npm licenses plus Go-free Cargo manifests (`Cargo.toml`, `crates/*/Cargo.toml`) |
| `repository` (`links`) | `--repo-check` | Local Markdown file and `#heading` fragment links across non-excluded Markdown files |
| `repository` (`media`) | `--repo-check` | `docs/media/MANIFEST.json` assets match tracked `docs/media/` files and minimum dimensions |
| `repository` (`plugin`) | `--repo-check` | Portable `skills/fartapp-lab/SKILL.md` and `.claude-plugin/plugin.json` manifest structure and CLI recipes |
| `repository` (`assurance`) | `--repo-check` | `internal/assurance/registry.json` invariants map to real Go test declarations and Rust checks |
| `repository` (`workflows`) | `--repo-check` | `.github/workflows/*.yml` actions pin full 40-hex commit SHAs |
| `rust-coverage --profile ...` | `--rust-coverage <PATH>` | `cargo-llvm-cov --json --summary-only` meets `>= 90%` aggregate and `>= 80%` per-crate line coverage |

Fail-closed regression tests in `crates/fart-services/tests/wave18_repoquality.rs` (`seeded_defects_fail_closed_in_every_ported_check`) and `crates/fart-cli/tests/wave18_cli.rs` verify that seeded policy violations (unlisted npm license, dangling link, missing media manifest asset, malformed plugin skill, broken assurance target, unpinned workflow action, or below-floor crate coverage) fail non-zero without shelling out to Go.

---

## Rehearsal Environment & Sequence

Rehearsed on Windows with every `go.exe`, `go.cmd` shim, and `\go\` directory removed from `PATH` (`Get-Command go` verified empty) and `FARTAPP_GO_ORACLE` unset:

```pwsh
$env:CARGO_TARGET_DIR = 'C:\GitHub\fartapp\target'
Remove-Item Env:FARTAPP_GO_ORACLE -ErrorAction SilentlyContinue
while ($g = Get-Command go -ErrorAction SilentlyContinue) {
    $badDir = Split-Path $g.Source -Parent
    $env:PATH = (($env:PATH -split ';') | Where-Object { $_ -and ($_ -ne $badDir) }) -join ';'
}
$env:PATH = (($env:PATH -split ';') | Where-Object { $_ -and ($_ -notmatch '(?i)\\go(\\|$)') }) -join ';'

cargo build --locked --workspace
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace --all-features
cargo test --locked --workspace --no-default-features
cargo run --locked --bin fart -- doctor --repo-check
npm run test:markdown
npm run lint:markdown
```

And with a generated `cargo llvm-cov --locked --workspace --all-features --json --summary-only --output-path target/rust.json` profile, the pure-Rust coverage gate runs independently via:

```pwsh
cargo run --locked -p fart-cli -- doctor --rust-coverage target/rust.json --aggregate 90 --package 80
```

Exact observed results from the Windows Go-free rehearsal (`Get-Command go` empty, `FARTAPP_GO_ORACLE` unset):

- `Get-Command go`: empty (Go absent from `PATH`).
- `cargo build --locked --workspace`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, and `cargo test --locked --workspace --no-default-features`: passed cleanly with zero Go tools on `PATH`.
- `cargo test --locked --workspace --all-features` (with `FARTAPP_GO_ORACLE` unset): all Rust workspace crates compiled and passed; tests explicitly gated on `FARTAPP_GO_ORACLE` (`crates/fart-cli/tests/parity.rs` and `stage2_go_compat_commands_and_optional_go_oracle_parity` in `crates/fart-cli/tests/wave8_cli_worker_compat.rs`) skipped their external Go oracle execution rather than running cross-language oracle parity.
- `fart doctor --repo-check`: verified 54 npm development packages (`MIT=53`, `PSF-2.0=1`; Go-free manifest check passed), local Markdown links, 12 media assets, Agent Plugins `1.0.0` (1 skill, 13 CLI recipes), 39 assurance invariants (`104` Go declarations, `5` Rust checks), and `23` workflow SHA pins in `4` files — matching `go run ./tools/repoquality repository` 1:1.
- `fart doctor --rust-coverage target/rust.json --aggregate 90 --package 80`: matched `go run ./tools/repoquality rust-coverage` 1:1 across all six crates (`fart-domain 99.8% (466/467)`, `fart-core 94.1% (16525/17562)`, `fart-services 88.3% (21250/24054)`, `fart-tui 92.7% (1137/1227)`, `fart-gdext 98.4% (311/316)`, `fart-cli 86.2% (6061/7031)`, aggregate `90.3% (45750/50657)`).

---

## Checks That Still Require Go Until Stage 4 Retirement

Removing Go in this repository is explicitly **not** complete until a separate Stage 4 decision updates GitHub workflows and branch protection. The following checks in `.github/workflows/ci.yml` still depend on Go:

1. **Go oracle binary & cross-language differential parity:** Building `./cmd/fartapp` with Go and running `crates/fart-cli/tests/parity.rs` plus Step 7 of `stage2_go_compat_commands_and_optional_go_oracle_parity` with `FARTAPP_GO_ORACLE` set (`rust-quality` and `rust-test` jobs).
2. **Required Go CI & branch-protection checks:** `Build, lint, fuzz, race, and coverage` (`quality`) and `Test on ${{ matrix.os }}` (`test`), including `internal/cli/surface_test.go`, `go test -race`, and `go test -shuffle=on -count=20 ./...`.
3. **Remaining Go CLI tools in CI `quality`:** `go run ./tools/repoquality fuzz --time 5s`, `go run ./tools/repoquality coverage --profile coverage.out --aggregate 90 --package 80`, `go run golang.org/x/vuln/cmd/govulncheck@v1.11.0 ./...`, and `go run github.com/rhysd/actionlint/cmd/actionlint@v1.7.12`.

### Stage 4 Retirement Prerequisites

Before deleting Go sources or removing Go from CI:

1. Record an explicit maintainer decision to retire the Go reference oracle (`#92`).
2. Switch `.github/workflows/ci.yml` policy and Rust coverage gates from `go run ./tools/repoquality` to `fart doctor --repo-check` and `fart doctor --rust-coverage`, and provide standalone workflow-lint/fuzz replacements for `actionlint` and `repoquality fuzz`.
3. Update branch protection required checks so retiring `quality` and `test` does not stall PRs.

---

## Scientific Honesty Scope

Building, linting, and testing the Rust workspace without Go establishes **single-language software verification** of the Rust implementation and repository policy rules. It does **not** constitute cross-language differential oracle agreement (which requires `FARTAPP_GO_ORACLE` or an archival reference artifact) and does **not** constitute empirical physical validation against calibrated laboratory measurements.
