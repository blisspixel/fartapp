# Repository instructions

## Start tidy, stop tidy

Work in this repository may come from several agent tools, and sessions can end partway through a task.

- **Check first.** Before starting new work, run `git fetch --prune` and check `git worktree list`, local and remote branches, and open PRs. Finish, merge, or park leftover work instead of starting a parallel attempt. Squash merges hide merged work from ancestry, so check PR state, not only `git branch --merged`.
- **Checkpoint and hand off.** Commit and push at meaningful checkpoints. Before stopping, leave a short handoff note (in the PR or commit message) saying what is done and what is next.
- **Keep the tree clean.** Test fixtures, scratch scripts, logs, and generated output go only in the designated test or temp locations or a gitignored scratch directory (for example `.agents/`, added to `.gitignore`). Never leave throwaway test files elsewhere in the tree, and remove scratch artifacts before finishing.
- **Keep branches short-lived.** Merge promptly and delete branches after merge. Keep GitHub current: push finished work, update or close PRs, and close finished issues.
- **Goal state.** One `main` with CI passing. Never leave `main` red or work stranded on side branches.
- **Remove only with evidence.** Remove a worktree or branch only once its work is merged, contained in `main`, or pushed to the remote. Never use `--force` to remove one; report anything uncertain instead of deleting it. Run `git worktree prune` for entries whose directories are gone.
- **Ask when unclear.** If it is unclear whether leftover work should be finished, kept, or removed, or what the intended state is, stop and ask instead of guessing.

## Orientation and architecture

F.A.R.T. Lab maintains two independent implementations that share authored cases and fixtures under `testdata/`:

- **Go oracle (`fartapp`):** `cmd/fartapp/` and `internal/` — dependency-free reference models, CLI probes, `.fartevidence`, assurance metadata (`internal/assurance/`), and cross-platform repository policy (`internal/repoquality/`, invoked via `tools/repoquality`).
- **Rust core (`fart`):** Workspace crates enforcing `fart-cli -> fart-services -> fart-core -> fart-domain` (`unsafe_code = "forbid"`).
- **Go/Rust differential parity:** Full JSON report and toy-oracle comparisons live in `crates/fart-cli/tests/parity.rs` and run when `FARTAPP_GO_ORACLE` points to a freshly built `fartapp` binary (required in CI on Linux, macOS, and Windows).

Start from the canonical contributor and architecture contracts rather than guessing conventions:

- [CONTRIBUTING.md](CONTRIBUTING.md) — setup, full local/CI command inventory, 90% aggregate / 80% per-package coverage floors, corpus checks, and review discipline.
- [docs/PROJECT_LAYOUT.md](docs/PROJECT_LAYOUT.md) — package boundaries and dependency direction.
- [docs/QUALITY.md](docs/QUALITY.md) — toolchain pins, coverage/mutation/fuzz gates, and contract lifecycle states.
- [docs/RUST_CORE.md](docs/RUST_CORE.md) — Rust crate responsibilities, dependency allowlist, and Go/Rust comparison tolerances.
- [ROADMAP.md](ROADMAP.md) — milestone exit gates and dependency order.
- [docs/SIMULATION.md](docs/SIMULATION.md), [docs/VERIFICATION.md](docs/VERIFICATION.md), and [docs/UNIVERSALITY.md](docs/UNIVERSALITY.md) — equations, proof levels, and bounded-universality rules.

## Focused and full verification

Run targeted checks matching the area you changed, then run the full CI command set documented in [CONTRIBUTING.md](CONTRIBUTING.md) and `.github/workflows/ci.yml` before claiming readiness:

- **Go changes:** focused package/corpus tests, `go test -shuffle=on -count=20 ./...`, `go test -race ./...`, `go run ./tools/repoquality fuzz --time 5s`, `go run ./tools/repoquality repository`, and Go coverage (`>= 90%` aggregate, `>= 80%` per package).
- **Rust changes:** `cargo fmt --all --check`, `cargo clippy --locked --workspace --all-targets --all-features -- -D warnings`, `RUSTDOCFLAGS=-D warnings cargo doc --locked --workspace --no-deps`, `cargo test --locked --workspace --all-features`, `cargo test --locked --workspace --no-default-features`, `cargo deny --locked check`, Go/Rust parity with `FARTAPP_GO_ORACLE`, and Rust LLVM coverage (`>= 90%` aggregate, `>= 80%` per crate).
- **Docs and workflows:** `npm run test:markdown`, `npm run lint:markdown`, `go run ./tools/repoquality repository`, and `actionlint` (see [CONTRIBUTING.md](CONTRIBUTING.md) for pinned tool versions).

Preserve corpus, shuffled/race/fuzz, cross-platform, minimal-feature, and Go/Rust differential evidence; do not weaken or skip gates to make a build green.

## Scientific honesty and claims

- **Equal footing:** Never treat the bodily side as a joke layer on top of "real" aerospace work, or the aerospace side as too serious for play; features on either side meet the same physics, verification, and documentation bar.
- **Independent validation:** Agreement between Go and Rust (a shared implementation assumption) is cross-language software verification, not independent scientific validation.
- **Exact evidence reporting:** Always name the tested commit/revision and distinguish local checks, exact-revision CI runs, and real CLI flow evidence.
- **Scope of a green suite:** Passing tests and closed conservation ledgers do not establish empirical or physical accuracy; keep code verification, solution verification, and empirical validation explicitly separate per [CONTRIBUTING.md](CONTRIBUTING.md) and [docs/VERIFICATION.md](docs/VERIFICATION.md).
