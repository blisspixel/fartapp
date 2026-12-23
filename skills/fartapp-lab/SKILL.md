---
name: "fartapp-lab"
description: "Use F.A.R.T. Lab to design valves, compare elevation, export audio or movies, inspect declared metadata, calculate explicit SI reservoir and restriction cases, or run a bounded native reservoir play session through the local CLI."
---

# F.A.R.T. Lab CLI

For valve design or a summit experiment, use the matching Rust `fart` binary.
See [the designer](../../docs/DESIGNER.md) for the seven numerical arguments.
Start with `fart bench design` and change one parameter at a time, or use
`fart bench solve --uncertainty`, `fart bench bellows`, `fart bench spectrum`,
`fart bench fit`, `fart bench worksheet`, `fart calc`, `fart universe`, `fart propulsion`, `fart mission`, `fart acoustics`, `fart forensic`, `fart batch`, `fart expand`, `fart report`, `fart worker`,
`fart profile`, `fart catalog`, and `fart data` for moving-boundary thermodynamics,
Parseval-verified spectral analysis, four-clock identifiability, declarative DAG
notebooks, exact rational unit conversion with gauge/absolute guards, correlated
GUM propagation, multi-branch root finding, Levenberg-Marquardt trace fitting,
multiverse fundamental-constant exploration (Earth CODATA SI default + CERN
Knudsen/quantum/relativistic causality checks), real-physics soundboard,
planetary & 5-gas acoustic voices, 3D room acoustics / Doppler flyby / binaural
stereo synthesis (`fart quick --room --flyby --stereo`), De Laval nozzles with
normal shocks and `P0/Pb` sweeps, Peng-Robinson & Redlich-Kwong real-gas EOS,
multi-stage gravity-turn rocket ascents, patched-conic Lambert porkchop transfers,
reproducible Markdown/LaTeX/SVG reports (`fart report`), 100k-row parallel batch
evaluation, YIN/ABC forensic audio inference, rarefied slip/Clausing/TPMC,
curated world/character profiles, offline harmonic/channel field data analysis
with checkpoints, and parallel streaming scale checks. A configured MCP host can
call all 27 read-only tools: `valve_design` (with optional `include_audio`),
`reference_inspect`, `model_list`, `capability_inspect`, `challenge_list`,
`bench_worksheet`, `equation_lookup`, `world_profile_eval`, `calc_convert`,
`calc_roots`, `universe_eval`, `propulsion_nozzle`, `propulsion_mission`,
`propulsion_realgas`, `propulsion_launch`, `propulsion_transfer`, `bench_bellows`,
`bench_spectrum`, `model_credibility`, `sobol_sensitivity`,
`mission_escape_earth`, `mission_what_if`, `field_schlieren`, `acoustics_array`,
`expand_rarefied`, `expand_strong_gravity`, and `study_eval`.
Preserve the replay values, WAV digest, units, atmosphere, model limits and
record digest. Do not turn body shape into fitted physiological parameters.
Use only new output paths in the requested location. For a movie, check that
all seven values are desktop choices and pass them individually after `--film`.
Use the [recording instructions](../../docs/DESIGNER.md#record-a-movie).
Do not execute generated command strings or send results externally.

For the legacy Go recipes, run from the package root containing `plugin.json`, `go.mod`, and `testdata/`,
two directories above this skill. Use a matching `fartapp` executable, or
`go run ./cmd/fartapp` with Go 1.27.5 or later from that root. If neither is available,
report the missing prerequisite. Package installation does not supply a shell
or an executable, and the skill body has no automatic path-variable expansion.
Calculations need no account, network service, or model API.

Read [recipes.json](recipes.json) for tested Go argument arrays and representative
results. Arguments exclude the executable and are passed separately. Paths are
relative to the package root; `input_argument` is the zero-based fixture argument
to replace with the user's file. Replace that argument with `-` to send the same
JSON bytes on standard input. Keep user inputs within the 65,536-byte limit.

For example, using the source package:

```console
go run ./cmd/fartapp law list --format json
go run ./cmd/fartapp assurance inspect PHY-001 --format json
go run ./cmd/fartapp scenario validate testdata/scenarios/atemporal-probe.json --format json
go run ./cmd/fartapp restriction predict testdata/restriction/gamma15-choked.json --format json
go run ./cmd/fartapp walk explain testdata/walk/ordinary-low-pressure.json --format json
```

Choose the operation that answers the request:

- `assurance list` and `assurance inspect` expose declared invariant metadata and
  check references. They execute no test or solver, read no evidence files, and
  establish neither a passing check nor applicability to a supplied case.
- `law list` and `law inspect` expose declared contexts and separate capability
  statuses. An available catalog inspection is not evidence of an available
  solver. Scenario validation checks a probe; it does not admit or execute a case.
- `reservoir predict` calculates a specified finite-reservoir withdrawal.
  `restriction predict` calculates one converging-restriction state.
  `restriction history` integrates at most 256 samples with frozen stagnation.
- `walk predict` reports an endpoint; `walk explain` reports model assumptions;
  `walk simulate` and `walk inspect` expose a coupled numerical account.
  `walk branch` compares one prescribed-area variant. Numerical accuracy requires
  step refinement; arithmetic residuals alone do not establish convergence.
- `walk certify` checks arithmetic balances. `walk witness` hashes the versioned
  software account. To reconstruct, retain that digest, supply it as
  `expected_witness` in the same case, and run `walk reconstruct`. A mismatch is
  a failed comparison. These operations create no archive or certificate authority.
- `walk refine` accepts explicit `--relative-tolerance` and `--max-evaluations`
  and reports numerical quadrature estimates. Inspect `tolerance_satisfied` and
  `discharge_complete` separately. It has a separate implementation profile.
- `evidence capture` preserves a request and legacy-method report in a new
  `.fartevidence` carrier. Use it when the user requests retention, with an
  explicit destination. It refuses existing destinations. `inspect`, `verify`,
  and `replay` do not integrate the solver; `reconstruct` calculates again.
  Carrier inputs allow 24 MiB, distinct from the 64 KiB request limit.
  A committed carrier can survive a stdout failure; inspect it before retrying.

Use `--format json` and inspect both exit status and the report. Completed
operations return 0. Failures return 1; input/model failures can still produce
structured JSON on stdout. Usage or output failures can instead write stderr.
Do not replace a refused input with a default case to make the command succeed.

For native Rust workflows, the `fart` executable exposes all 52 commands in `parity.tsv` (zero Go-only CLI gaps):
bounded local sessions (`play run`, `play replay`, `play reconstruct`),
stateless/coupled physics, calculation & reports (`bench`, `batch`, `calc`, `universe`, `propulsion`, `mission`, `acoustics`, `forensic`, `report`, `profile`, `data`, `vent`, `dock`, `reservoir`, `restriction`, `walk`, `reference`,
`law`, `scenario`, `assurance`, `evidence`, `quickplay`, `completion`,
`catalog`, `field`, `surrogate`, `model`, `capability`, `expand`), certified `.fart`
archives (`archive`), procedural acoustics (`quick`, `symphony`, `radio`),
seeded worlds/artifacts (`broadcast`, `chill`, `freestyle`, `ensemble`,
`translate`, `artifact`, `card`), offline adapters (`ask`, `worker`, `mcp`, `a2a`),
2.0 Terminal Lab (`tui`), 3.0 Native Enclosure (`enclosure`), and operations
(`doctor`, `config`, `update`). Use a matching native executable or
`cargo run --locked -p fart-cli --` with the repository's pinned Rust toolchain.
The Go recipe arrays do not run this native service.

```console
cargo run --locked -p fart-cli -- play run testdata/play/reservoir-session.jsonl --format jsonl
mkdir -p artifacts
cargo run --locked -p fart-cli -- play run testdata/play/reservoir-session.jsonl --format transcript > artifacts/session.json
cargo run --locked -p fart-cli -- play replay artifacts/session.json --format json
cargo run --locked -p fart-cli -- play reconstruct artifacts/session.json --format json
```

Read the [play session contract](../../docs/PLAY_SESSION.md) before editing the
command stream. Every prediction uses the immutable authored baseline. Exact
accepted retries return their original receipt without another attempt charge.
`--format transcript` emits the retained object for shell redirection; the caller
owns the output path and replacement behavior. Replay consumes that object,
checks its integrity without numerical evaluation, and does not restore a live
session. EOF never creates a finish: an unfinished run returns 1 but can still
retain a transcript whose integrity replay returns 0. Check completion,
truncation, and exit status separately.

Native reconstruction first checks the entire retained chain, then freshly
admits the baseline and recomputes every costed attempt, including model
refusals. It compares the full canonical transcript under the current
implementation and preserves the original summary beside the fresh evidence.
Inspect `status` independently from `retained_summary.complete`. Exact matches
return 0 even for unfinished sessions; mismatches and refused fresh admission
return 1. Preserve both sides of a mismatch. Agreement establishes neither
authentication nor empirical validity, and it promises no cross-platform bit
identity. Transcript input is bounded to 8 MiB and output to 16 MiB.

Keep the user's law context, closure, units, and input provenance explicit.
The numerical models require explicit SI inputs. An incompatible law context is
refused; omission of `law_context` in a walk case selects no context. The sample
cases are software examples, with no calibration to an ordinary biological event.
Report relevant assumptions, regime, stopping condition, and evidence limits with
the numerical result. The Go oracle command subset does not implement
`PlayService`, `fart tui`, `fart mcp`, or `fart a2a`; use the native Rust `fart`
CLI for those surfaces. Offline TUF verification (`fart update verify`) enforces role anti-rollback,
expiry, SHA-256 digests, and cryptographic Ed25519 signature checks against
compiled-in pinned keys or an explicit `--pubkey` pin (reporting
`cryptographic_signatures_verified: true` only on passing verified runs, and
refusing untrusted/unsigned metadata fail-closed).

Use `fartapp help <group> <operation>` or `go run ./cmd/fartapp help <group> <operation>`
for the current command contract. Consult the
[walkthrough](../../docs/WALKTHROUGH.md) for the coupled model and the
[carrier contract](../../docs/WALK_EVIDENCE.md) for retained evidence. Consult the
[interface plan](../../docs/INTERFACES.md) when distinguishing current CLI behavior
from planned adapters.
