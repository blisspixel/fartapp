# MODEL

- **Implemented languages:** Go (`fartapp`) and Rust (`fart` 6-crate workspace)
- **Native desktop presentation:** Godot 4.8 (`native/godot/`)
- **Updated:** 2026-12-15

## Understanding

The Go oracle (`cmd/fartapp`, `internal/`) preserves the five-level toy,
analytical reservoir/restriction/coupled-blowdown oracles, `.fartevidence`,
assurance metadata, and repository policy (`tools/repoquality`). The six-crate
Rust workspace (`fart-domain`, `fart-core`, `fart-services`, `fart-tui`,
`fart-gdext`, `fart-cli`) implements all 46 CLI commands in `parity.tsv`, the
2.0 Terminal Lab, and the backend services feeding the 3.0 Godot desktop lab.
The [README](../README.md) distinguishes working features from planned ones;
the [roadmap](../ROADMAP.md) owns milestone gates.

Executable analytical and cross-language checks establish bounded software and
numerical verification only; independent empirical validation, live desktop
runtime binding, OS assistive-technology sign-off, and platform signing remain
open.

## Structure

```text
README.md                 product overview and current CLI
ROADMAP.md                authoritative progressive plan
docs/SIMULATION.md        scientific and numerical contract
docs/GAMEPLAY.md          modes, story, seeds, and progression
docs/INTERFACES.md        CLI, TUI, native, archive, and release contract
docs/AUDIO.md             acoustics, sonification, Symphony, and radio contract
docs/AGENT_PLAY.md        play service, agent protocols, grades, and benchmarks
docs/CULTURE.md           cultural, religious, economic, and review safeguards
docs/RESEARCH.md          authoritative source basis
cmd/fartapp/              Go process entry point
internal/cli/             Go command behavior and CLI tests
internal/                 private Go domains, oracles, adapters, and checks
crates/fart-*/            native Rust domain, core, services, and CLI
testdata/                 shared authored inputs and conformance fixtures
artifacts/                ignored local outputs
go.mod                    Go module and compiler pin
Cargo.toml                Rust workspace and dependency policy
rust-toolchain.toml       Rust compiler and component pin
```

See [project layout](../docs/PROJECT_LAYOUT.md) for ownership and dependency
direction. Files under `.steward/DECISIONS/` retain historical decisions and
their original command paths.
