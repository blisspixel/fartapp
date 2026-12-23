# Project layout

The root is an entry point and workspace boundary. Source belongs with its
package, tests beside that source, and shared fixtures under `testdata/`.
This follows the Go project's
[module layout guidance](https://go.dev/doc/modules/layout) and Rust's
[Cargo workspace convention](https://doc.rust-lang.org/book/ch14-03-cargo-workspaces.html).
Neither ecosystem prescribes a maximum number of root files.

| Location | Responsibility |
| --- | --- |
| `cmd/fartapp/` | Thin Go executable: process arguments, streams, and exit status |
| `internal/cli/` | Go command routing, options, presentation, and CLI tests |
| `internal/` | Private Go domains, numerical oracles, document adapters, evidence, and repository checks |
| `crates/fart-domain/` | Validated Rust quantities, blowdown/restriction configs, and inputs |
| `crates/fart-core/` | Pure Rust numerical solvers: reservoir/restriction/blowdown, moving-boundary bellows, RK4 acoustics, Parseval/4× true-peak spectrum, four-clock identifiability, rational units/GUM/roots/LM fitting, multiverse fundamental constants, De Laval nozzles/normal shocks/Redlich-Kwong Z/Hohmann orbital mechanics, uneven-time harmonic & streaming data engines, 1D/3D FV Euler, surrogate, and PRNG |
| `crates/fart-services/` | Bounded services: bench/solve/bellows/spectrum/fit/worksheet DAGs, profiles, data/scale, calc, universe/soundboard/voices, propulsion, persistent worker, Go-compat `.fartevidence`/law/assurance parity, `.fart` archives, worlds, artifacts, MCP/A2A, and play sessions |
| `crates/fart-tui/` | 2.0 `htop`-style Terminal Lab cell renderer, live off-grid bench (with Explorer/Lab/Research depth, world, multiverse, and De Laval overlays), layouts, `--no-joke`, and screen-reader output |
| `crates/fart-gdext/` | 3.0 Native Reference Enclosure Rust facade and automation descriptors (pure safe Rust; Godot runtime consumes prebaked bundles from `scripts/prepare_desktop.py` and executes the validated sibling Rust `fart` binary via direct `OS.execute` without a shell for live off-atlas solves) |
| `crates/fart-cli/` | All 52 native Rust CLI commands (100% parity with `internal/cli/parity.tsv`), bounded streams, and Go/Rust differential parity tests |
| `include/` and `native/` | Clean-room C11 C-ABI field solver reference (`fart_field_cabi_ref.c`) and Godot 4 scene assets |
| `testdata/` | Shared authored cases, conformance corpora, and fixed expected outputs |
| `docs/` | Contracts, decisions, scientific references, walkthroughs, and release evidence |
| `brand/` and `docs/media/` | Reviewed assets and provenance manifests |
| `skills/` | Portable agent instructions and executable recipes |
| `tools/` | Thin development commands |
| `scripts/` | Installers, release/desktop packaging and audit scripts, plus optional PowerShell forwarding wrappers |
| `.github/` | CI, dependency updates, and repository templates |
| `.cargo/` | Rust dependency review configuration |
| `artifacts/` | Ignored local build, coverage, and experimental outputs |
| `target/` and `node_modules/` | Ignored tool-managed outputs |

Keep files at the root when tools or contributors expect to discover them
there: language manifests and lockfiles, toolchain pins, Git and Markdown
settings, portable `plugin.json`, README, roadmap, license, security policy,
and contribution policies. Moving these into an arbitrary configuration folder
would add special invocation requirements.

## Dependency direction

Go commands call `internal/cli`. Adapters call application/report packages,
which call validated domain and numerical packages. Numerical packages do not
import CLI or filesystem presentation code.

Rust uses `fart-cli -> {fart-tui, fart-gdext, fart-services} -> fart-core -> fart-domain`
with `unsafe_code = "forbid"` across all six crates. The assurance registry lives
in `internal/assurance/`; its generated reference belongs in `docs/INVARIANTS.md`.

Keep one coherent responsibility per file. Split parsing, calculation, and
presentation when they have different invariants or reasons to change. Avoid
empty scaffolding and one-function packages that add navigation without owning
a useful contract.

## Development commands

From the repository root:

```console
go run ./cmd/fartapp --help
go test ./internal/cli
go test ./...
cargo run --locked -p fart-cli -- --help
cargo test --locked --workspace
go run ./tools/repoquality repository
```

The earlier `go run .` and `go test .` development paths moved to
`./cmd/fartapp` and `./internal/cli` respectively. Installed Go command behavior
and permanent intensity outputs stay intact. Fixture arguments are still
relative to the repository root.

Do not commit binaries, raw coverage, staging files, credentials, local caches,
or machine-specific receipts. Keep compact release evidence under
`docs/releases/` and downloadable artifacts in GitHub Releases.
