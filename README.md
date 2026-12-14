# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing**

*From pfft to planetary extinction.*

![Candidate Open Isobar identity mark](brand/source/open-isobar-candidate.svg)

F.A.R.T. Lab is the world's most overengineered and fun fart app. It is a
vulgar comedy game, a serious simulation laboratory, and an attempt at a
Universal Flatulence Translator. There is no menu of prerecorded farts. One
calculated account must drive every supported sound, visual, particle,
vibration, recoil, damage result, explanation, and controller response.

“Fart” is the comic umbrella, not the scientific ontology. A supported case may
describe a gas discharge, non-gaseous transfer, machine, colony, planet, star,
distributed structure, source-free transition, speculative mathematical model,
or fictional law pack. It need not contain a human, body, source, interface,
Earth, three-dimensional geometry, linear time, observer, shared language, or
shared humor. Universal means extensible mappings and precise failures to map,
not one universal equation. See [Bounded universality](docs/UNIVERSALITY.md).

## Status

Current workspace release:
[v0.9.0-rc.4](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.4)
(full 1.0 CLI Lab, 2.0 Terminal Lab, 3.0 Native Reference Enclosure bridge, and
Post-3.0 Expansion Packs landed on `main`).

Download both CLIs in one platform ZIP. [Verify its provenance and contents](docs/RELEASE_AND_COMPATIBILITY.md#verifying-the-rc4-bundles) before use.

The premise is deeply silly. The engineering is dead serious: zero prerecorded
audio, zero browser shells or Electron, zero external Go modules, a tiny
audited Rust dependency tree (`cargo deny`, `unsafe_code = "forbid"`), >92% Go
and >95% Rust test coverage, and strict separation between code verification,
solution verification, and empirical validation.

| Implemented across Go (`fartapp`) & Rust (`fart`) | Explicitly NOT claimed |
| --- | --- |
| Dual-language Go + Rust continuum oracles verified within <= 8 ULPs on randomized mixtures | Empirical human or biological calibration |
| Coupled blowdown (legacy + regularized 7/15 Gauss-Kronrod + fixed-time Newton-bisection + Trefethen Bernstein-ellipse certificate) | Prerecorded sound effects or commercial sound-logo imitation |
| Hurwitz zeta clock error diagnostics, physical `t_0.90/0.99/0.999` milestones, independent `Phi(r)` / stroke / impulse cross-checks, and closure/`Cd` uncertainty brackets | Hosted cloud servers, telemetry, or paid API requirements |
| Biology-neutral Reference Pfft (`ref:rp1:v1`), BIPM SI defining-constant coordinate chain, everyday realizations, and traceability | Automatic scientific ratification from passing software ledgers |
| Coupled two-mass Fletcher / Ishizaka-Flanagan valve oscillator + monopole acoustics + digital sample peak and RMS limits + PolyBLEP + vacuum silence proof | Resolved 3D turbulent CFD or clinical acoustic measurements |
| Certified `fart.archive/v1` `.fart` case archives, atomic no-clobber/force publication, privacy-safe export, and legacy `.fartevidence` migration | External PKI or legal/standards-body endorsement |
| Philox4x32-10 256-bit seeded worlds, 10,000-seed sweep, 7 reviewed transcreation locale packs (`en`, `fr`, `ar`, `ja`, `ko`, pseudo-locales), `broadcast`, and `chill` | Word-for-word machine translation or unprotected humor targets |
| 7-class typed ensembles, Forecast Desk (`no_shared_observable`), `freestyle` sweeps & Wind Tunnel challenges, semantic Pi-group verifier, and Pareto Interpretation Council | Consensus probability without declared weighting/calibration |
| Original 6-second `pressure-standard.v1` ident, Symphony scores (`evidence`/`concert`/`split`), and 100% offline procedural radio (`Drift 93.7`, `Night Side 106.1`, `The Local Medium 88.4`) | Any dependence on ElevenLabs or external music APIs |
| Generalized `PlayService` (expiring handles, checkpoints/branches, G0–G5 signed challenges), MCP `2026-07-28` stdio adapter, and A2A `1.0` Agent Card/Tasks/Spectator | Hidden-state leakage to spectators or unauthenticated mutations |
| Deterministic 2D Plumeprints, clean-room 3D watertight manifold Fartflakes (`V - E + F == 2`, STL/GLB/SVG), and privacy-linted Witness/Ledger/Boundary/Postcard cards | Unchecked host-path leakage in shareable cards |
| Conservative 1D, axisymmetric, and adaptive 3D Euler FV solvers (MUSCL/TVD, Rusanov/HLLC, Sod/Advection/Acoustic/MMS/Puff, 3D enclosure, multi-rank MPI halo + checkpoint parity), C11 C-ABI reference (`include/fart_field_cabi.h`, `native/kokkos/fart_field_cabi_ref.c`), bounded ML surrogate (17-field card + 4-state OOD gate), `doctor`, `config`, and TUF `update verify` | Unbounded ML replacing conservation-checked physics oracles |
| **2.0 Terminal Lab** (`crates/fart-tui`): htop-style live `CellBuffer`, 4 layout bands, Unicode/ASCII, screen-reader mode, escape sanitization, and RAII terminal restoration | Terminal hijacking or fabricated panes in no-occurrence scenes |
| **3.0 Native Reference Enclosure** (`crates/fart-gdext` + `native/godot/`: Reference, Tiled Chamber, No-Occurrence, Chill, Native Broadcast, Freestyle, and Campaign staging) + **Post-3.0 Expansion Packs** (Rayleigh-Plesset bubbles, 8-layer chemistry/hazard, rarefied/orbital/planetary/plasma/stellar/relativistic/KK/cosmological, G5 Consortium, Apocalypse Mode) | Browser shells, Electron, webviews, native-only narrative truth, or generic string-theory sliders |

The reservoir predictor is a standalone SI continuum model. It accepts explicit
component masses and properties, rigid volume, temperature, closure, and
withdrawal fraction. It predicts exact adiabatic or prescribed-isothermal
endpoints with component, total-mass, energy, and equation-of-state checks. The
restriction predictor adds prescribed or linearly compliant area, subsonic
flow, and the analytical choking boundary. The walking skeleton couples those
oracles in time: rate from the restriction, thermodynamic path from the
reservoir, with mass, energy, and impulse ledgers plus an `L/D` dry-flow
signature. It is not a field solver, plume, sound, occurrence, or case
identity. The [evidence carrier](docs/WALK_EVIDENCE.md) retains the versioned
software account. The supporting catalog and authority experiments are summarized in the
[capability contract](docs/CAPABILITY_REPORT.md) and [roadmap](ROADMAP.md).

## Quick start

Both Go (`fartapp`) and Rust (`fart`) are built and tested on Linux, macOS, and
Windows in required CI jobs. Repository policy checks run in Go; PowerShell is
not a build or runtime prerequisite.

### Compare runs in the terminal

Build with `cargo build --release --locked --bin fart`. Start
`./target/release/fart tui --live`, then press Enter after each command.
Pin the first run with `p`, select a preset from `1` through `5`, and inspect
the change in discharge time and spring frequency. Use `i` for evidence,
`c` to clear the comparison and `q` to leave. Each preset is solved once
per session. Use `--screen-reader` for an append-only text transcript or
`--ascii` for simpler graphics. The digest matches `fart quick --preset N`.

Sample peak and whole-clip RMS describe digital samples. Neither establishes
headphone exposure, perceived loudness or safe playback volume.

### Fastest 30-second tour (native Rust `fart`)

```console
cargo build --locked --release -p fart-cli
mkdir -p artifacts
./target/release/fart 3
./target/release/fart quick --preset reference --wav artifacts/rp1.wav
./target/release/fart tui --scene rp1 --width 100 --height 24
./target/release/fart doctor
```

### Independent Go oracle (`fartapp`)

```console
go build -o artifacts/bin/fartapp ./cmd/fartapp
./artifacts/bin/fartapp --help
./artifacts/bin/fartapp reservoir predict testdata/reservoir/synthetic-mixture-adiabatic.json
./artifacts/bin/fartapp restriction predict testdata/restriction/gamma15-choked.json
./artifacts/bin/fartapp walk simulate testdata/walk/ordinary-low-pressure.json
./artifacts/bin/fartapp walk refine testdata/walk/ordinary-low-pressure.json --relative-tolerance 1e-8 --max-evaluations 100000
```

On Windows, build with `go build -o artifacts/bin/fartapp.exe ./cmd/fartapp`
and use `./artifacts/bin/fartapp.exe` in the examples. The build creates the
output directory; `artifacts/` is ignored by Git.

Install either CLI onto `PATH` from this checkout:

```console
go install ./cmd/fartapp
cargo install --locked --path crates/fart-cli
```

Ensure both install directories are on `PATH`. With Go and Cargo's default
locations, run this in the current shell and add the export to your shell's
startup file to keep it for future sessions:

```console
fartapp_go_bin="$(go env GOPATH)/bin"
export PATH="$fartapp_go_bin:$HOME/.cargo/bin:$PATH"
command -v fartapp
command -v fart
```

If you override `GOBIN` or Cargo's install root, use those directories instead.

A released Go tag can be installed without a checkout:

```console
go install github.com/blisspixel/fartapp/cmd/fartapp@v0.9.0-rc.4
```

`fartapp version` prints the module version from that install. A commit is
printed only when the build recorded one.

When a release publishes archives, they are attached to that GitHub release.
Shell completions and manual page:

```console
fartapp completion bash
fartapp completion zsh
fartapp completion fish
fart config bash
fart config zsh
fart config fish
fart config powershell
fart config manpage
```

One shared catalog names every command. `fartapp <command>` and `fart <command>`
both recognize it. A command that lives only in the other binary exits 2 and
prints the other CLI's example. `fartapp quickplay 3` runs one synthetic walk
and does not write audio. `fartapp 3 --wav braaap.wav` writes that level's toy
sound. `fartapp walk sonify <case.json> --output out.wav` writes diagnostic
sonification of the walk, not physical acoustics and not the toy sound. Both
commands leave an existing file unchanged unless `--force` is also given.

## Command parity

| Command | Go `fartapp` | Rust `fart` | Status |
| --- | --- | --- | --- |
| law | yes | no | Go oracle |
| scenario | yes | no | Go oracle |
| reservoir | yes | yes | both |
| restriction | yes | yes | both |
| walk | yes | yes | both |
| evidence | yes | no | Go oracle |
| assurance | yes | no | Go oracle |
| reference | yes | yes | both |
| quickplay | yes | no | Go oracle |
| completion | yes | no | Go oracle |
| version | yes | yes | both |
| help | yes | yes | both |
| play | no | yes | Rust CLI |
| ask | no | yes | Rust CLI |
| model | no | yes | Rust CLI |
| capability | no | yes | Rust CLI |
| archive | no | yes | Rust CLI |
| quick | no | yes | Rust CLI |
| broadcast | no | yes | Rust CLI |
| chill | no | yes | Rust CLI |
| freestyle | no | yes | Rust CLI |
| ensemble | no | yes | Rust CLI |
| translate | no | yes | Rust CLI |
| symphony | no | yes | Rust CLI |
| radio | no | yes | Rust CLI |
| mcp | no | yes | Rust CLI |
| a2a | no | yes | Rust CLI |
| artifact | no | yes | Rust CLI |
| card | no | yes | Rust CLI |
| field | no | yes | Rust CLI |
| surrogate | no | yes | Rust CLI |
| doctor | no | yes | Rust CLI |
| config | no | yes | Rust CLI |
| update | no | yes | Rust CLI |
| tui | no | yes | Rust CLI |
| enclosure | no | yes | Rust CLI |
| expand | no | yes | Rust CLI |

![v0.7 reservoir report snapshot showing mixture state, transfers, assumptions, nonclaims, and balance claims](docs/media/readme/reservoir-predict-v0.7-current.svg)

The image records the v0.7 presentation of a still-executable synthetic
verification case. Its large values are
chosen for clean analytical checking. They are not a biological default, an
ordinary pfft, or empirical validation. Use `--format json` for the complete
typed report. The [simulation contract](docs/SIMULATION.md) gives the equations
and limits.

The project still preserves the tiny command where it began:

```console
./artifacts/bin/fartapp 3
braaap (respectable)
```

![Current Go CLI printing the exact output for intensity three](docs/media/readme/cli-v0.6-current.png)

| Intensity | Exact output |
| ---: | --- |
| 1 | `pfft (gentle)` |
| 2 | `toot (respectable)` |
| 3 | `braaap (respectable)` |
| 4 | `blorp (respectable)` |
| 5 | `KABLAM (mighty)` |

Other current examples:

```console
./artifacts/bin/fartapp law list
./artifacts/bin/fartapp assurance inspect PHY-001 --format json
./artifacts/bin/fartapp reference inspect --format json
./artifacts/bin/fartapp reference trace emitted_mass_total
./artifacts/bin/fartapp law inspect conformance.relation.atemporal@v0alpha1 --format json
./artifacts/bin/fartapp scenario validate testdata/scenarios/atemporal-probe.json
./artifacts/bin/fartapp restriction predict testdata/restriction/ordinary-pressure-subsonic.json
./artifacts/bin/fartapp restriction history testdata/restriction/gamma15-choked-history.json
./artifacts/bin/fartapp walk explain testdata/walk/ordinary-low-pressure.json
./artifacts/bin/fartapp walk branch testdata/walk/ordinary-low-pressure.json
./artifacts/bin/fartapp walk witness testdata/walk/ordinary-low-pressure.json --format json
go test ./...
```

Every command is discoverable from root help. File and standard-input forms are
equivalent. Text is an English presentation; machine tokens are versioned Lab
protocol symbols, not a claim of shared language or meaning.

The native Rust CLI (`fart`) exposes 31 commands spanning core physics
(`reservoir`, `restriction`, `walk`, `reference`, `field`, `surrogate`, `model`,
`capability`, `expand`), play/worlds/audio/artifacts (`quick`, `broadcast`,
`chill`, `freestyle`, `ensemble`, `translate`, `symphony`, `radio`, `artifact`,
`card`), and sessions/archives/agents/operations (`play`, `archive`, `ask`,
`mcp`, `a2a`, `tui`, `enclosure`, `doctor`, `config`, `update`, `version`,
`help`):

```console
cargo build --locked --release -p fart-cli
mkdir -p artifacts

# Quick Play, acoustics & vacuum silence
./target/release/fart quick --preset reference --wav artifacts/rp1.wav
./target/release/fart quick --preset big-butt --no-joke --format json
./target/release/fart quick --vacuum --format text

# Worlds, ensembles, Symphony & offline radio
./target/release/fart broadcast --seed 1001 --locale fr --output artifacts/ep.fartshow
./target/release/fart chill --seed 4004 --count 3
./target/release/fart freestyle --challenge wind-tunnel --format json
./target/release/fart ensemble run --class multi-model --members 4 --format json
./target/release/fart translate --mode council
./target/release/fart symphony ident --wav artifacts/pressure-standard.wav
./target/release/fart radio tune --station drift --seed 937

# 2D/3D artifacts, cards & agent adapters
./target/release/fart artifact grow --preset reference --format glb --output artifacts/rp1.glb
./target/release/fart card witness --preset reference --format svg --output artifacts/witness.svg
./target/release/fart mcp describe
./target/release/fart a2a card

# Verified FV field solvers, surrogate, TUI, Godot enclosure & expansions
./target/release/fart field benchmark --name sod-shock-tube --flux hllc
./target/release/fart field certify --rho 15 --points 7
./target/release/fart field 3d --dims 6,6,6 --steps 4
./target/release/fart field mpi --nx 16 --ranks 4 --steps 6
./target/release/fart surrogate predict --pi 0.95 --gamma 1.4
./target/release/fart doctor
./target/release/fart tui --scene rp1 --width 120 --height 36
./target/release/fart enclosure inspect --mode reference
./target/release/fart enclosure inspect --mode broadcast
./target/release/fart expand bubble --radius-mm 2.0
./target/release/fart expand pack cosmological --scale 1.0
./target/release/fart expand consortium
./target/release/fart expand apocalypse planetary --energy-j 1e33

# Verified restriction & replayable local play sessions
./target/release/fart restriction predict testdata/restriction/gamma15-choked.json
./target/release/fart restriction history testdata/restriction/gamma15-choked-history.json
./target/release/fart play run testdata/play/reservoir-session.jsonl
./target/release/fart play run testdata/play/reservoir-session.jsonl --format transcript > artifacts/session.json
./target/release/fart play replay artifacts/session.json --format json
./target/release/fart play reconstruct artifacts/session.json --format json
```

The [session walkthrough](docs/PLAY_SESSION.md) covers explicit admission,
action costs, retries, observations, and retained evidence. Each prediction
uses the authored baseline. Replay verifies and presents retained data without
recalculating the solver. Reconstruction freshly admits the baseline and
recomputes every retained attempt, then compares the full canonical transcript.
Its [comparison and identity contract](docs/RECORD_IDENTITY.md) keeps retained
evidence, fresh results, authentication, and scientific identity distinct.
An unfinished session remains unfinished at EOF, even when reconstruction matches.

The [assurance registry](docs/ASSURANCE.md) exposes declared invariants,
tolerances, source checks, and counterexamples. Inspection does not execute
those checks or establish applicability. Human numerical reports use the
shared [design language](docs/DESIGN_LANGUAGE.md); JSON retains full precision.

The [coupled-oracle walkthrough](docs/WALKTHROUGH.md) follows one explicitly
synthetic 100 mL reservoir at about 930 Pa above ambient through prediction,
simulation, explanation, an area counterfactual, arithmetic checks, and retained
witness comparison. It is a low-energy test case, not the ratified Reference
Pfft or a biological measurement. JSON includes every retained sample, component
mass transfers, authored inputs, numerical policy, and evidence limits.

The separate `walk refine` operation regularizes the equalization endpoint,
integrates choking and compliance transitions, and reports estimated time,
impulse, and stroke error. Tolerance satisfaction and completed discharge are
separate outcomes. The [analytical reference](docs/BLOWDOWN_REFERENCE.md)
records independent checks, supported scope, and the remaining `RES-002` work.

Retain an account without copying witness values by hand:

```console
./artifacts/bin/fartapp evidence capture testdata/walk/ordinary-low-pressure.json --output artifacts/ordinary.fartevidence
./artifacts/bin/fartapp evidence verify artifacts/ordinary.fartevidence
./artifacts/bin/fartapp evidence replay artifacts/ordinary.fartevidence
./artifacts/bin/fartapp evidence reconstruct artifacts/ordinary.fartevidence --format json
```

The [Rust foundation](docs/RUST_CORE.md) uses the same authored reservoir
requests through a separate native implementation:

```console
cargo run --locked -p fart-cli -- 3
cargo run --locked -p fart-cli -- reservoir predict testdata/reservoir/synthetic-mixture-adiabatic.json --format json
```

The [project layout](docs/PROJECT_LAYOUT.md) explains package responsibilities,
dependency direction, and why conventional manifests stay at the root.

Agents can use the portable [fartapp-lab skill](skills/fartapp-lab/SKILL.md).
The [integration guide](docs/AGENT_INTEGRATION.md) records its executable
evidence, current protocol versions, and the MCP `2026-07-28` and A2A `1.0`
adapters (`fart mcp`, `fart a2a`).

## One calculation, no canned farts

For a familiar continuum specialization, a fart event can be modeled as a
pressure-driven discharge from a deformable reservoir through a compliant
interface into an external medium. That one definition opens real
thermodynamics, compressible flow, turbulence, fluid-structure interaction,
acoustics, multiphase transport, chemistry, orbital mechanics, through
relativistic and cosmological model packs (`fart expand pack`).

The wider platform begins more cautiously:

```text
declared law contexts + explicit inputs + supported operation
                              |
                       one Lab account
                /        /       |       \
             audio    visuals   ledgers   explanations
```

Presentation never edits the scientific account. Humor, locale, soundtrack,
camera, accessibility, and cosmetic source skin are read-only views. A child
can use an Explorer view and a specialist can use a Research view over the same
calculation. Humor may be absent, declined, or untranslatable without making a
case invalid. See [gameplay](docs/GAMEPLAY.md), [culture](docs/CULTURE.md), and
[localization](docs/LOCALIZATION.md).

### Absurd classifications with real boundaries

| Comic label | Scientific boundary |
| --- | --- |
| Dry fart | Predominantly single-phase carrier flow |
| Wet fart | Declared droplets or a supported condensation model |
| Shart | Dense liquid or particle loading with deposition |
| Solid fart | `FLATULENCE BOUNDARY CROSSED: EVENT RECLASSIFIED AS FECAL EJECTA` |
| Choked fart | Mach 1 at the controlling restriction, not automatically a supersonic plume |
| Plasma fart | A selected ionized or reacting model replaces ordinary gas chemistry |
| Solar fart | A stellar source pack disables the biological model |
| Cosmological fart | `DISCHARGE BOUNDARY INVALID: CASE RECLASSIFIED AS COSMOLOGICAL INITIAL DATA` |

The in-game language stays deadpan:

- **The Choked Cheek Criterion:** the selected restriction reaches sonic flow.
- **The Wetness Transition:** multiphase behavior appears only when supported
  breakup, transport, and deposition conditions are met.
- **The No-Sound-in-Vacuum Lemma:** recoil and structural vibration may remain,
  but no exterior acoustic wave propagates without a supporting medium.
- **Conservation of Ass:** every represented unit of mass, momentum, and energy
  must appear somewhere in the applicable ledger.

“Keep it subsonic for this test” is funny because it is also a real instruction.
The project does not let comic wording create an unsupported regime.

Bulk composition, trace odorants, reaction chemistry, condensation, aerosols,
observer detection, and hazard assessment are modeled as 8 separate capability
layers (`fart expand chemistry`). Detectable does not mean hazardous, and
undetectable does not mean safe. The humorous “Big Butt” and “Small Butt”
native presets (`fart quick --preset big-butt|small-butt`) are localized labels
over inspectable morphology and material parameter patches, never scientific
body types or hidden changes to composition, health, identity, or social worth.

## The Reference Pfft

The Reference Pfft (`ref:rp1:v1`, `fart reference inspect` / `fartapp reference inspect`)
is a low-energy, biology-neutral calibration event for the first ordinary
continuum case. It begins at explicitly declared ambient conditions with a soft
synthetic source and a finite budget. It is not an SI unit, a biological norm,
or a claim that one event can be recreated as the same encounter.

The project treats impermanence seriously. A retained record can be presented
again. A calculation can be reconstructed. A new enactment is still a new
encounter. The synthetic Paris standards-board debate explores whether a
universal-constant traceability chain could standardize measurands without
standardizing the fart itself. It is openly fictional brainstorming, not a real
meeting or endorsement. See [metrology](docs/METROLOGY.md) and the
[French debate](docs/DEBAT_NORMATIF.fr.md).

## Product path

The promotion order is non-negotiable:

1. **CLI Lab:** every model, parameter, run, sweep, comparison, and proof is
   available headlessly.
2. **Terminal Lab:** an htop-style live instrument exposes the same services.
3. **Native Lab:** a polished Godot application adds spatial audio, field
   visualization, haptics, worlds, story, and destruction.

The desktop application will not be a browser shell, embedded webview, or local
web server. CLI first is a delivery discipline, not a requirement that later
surfaces spawn a CLI process.

| Layer | Direction |
| --- | --- |
| Go oracle | Small, independent analytical references and permanent fixtures |
| Rust core | Typed domain, deterministic services, CLI, and Terminal Lab |
| Native compute | Optional verified CPU and accelerator field backends |
| Godot | Native Windows, macOS, and Linux presentation over the same services |
| MCP and A2A | First-class agent adapters over canonical actions and observations |

See [interfaces](docs/INTERFACES.md) and [compute](docs/COMPUTE.md).

![htop-style terminal laboratory concept](docs/media/readme/terminal-lab-concept-v1.svg)

Terminal Lab design concept (implemented live in `crates/fart-tui` via `fart tui`).
Unsupported law contexts replace entire panes instead of receiving fake Earth fields.

![Native continuum simulation in a functionless reference enclosure](docs/media/readme/ordinary-enclosure-concept-v1.webp)

Native Earth-continuum projection concept (bridged via `crates/fart-gdext` +
`native/godot/` and `fart enclosure`). It is one optional spatial view, not a
body, habitat, species, or universal default.

## Ways to play

- **Quick Play:** one immediate generated encounter with an explanation.
- **Broadcast:** watch a seeded universe, being or non-being, source, story, and
  scientific account like interdimensional television.
- **Chill:** subtle simulated structures, occasional releases, and music.
- **Freestyle:** construct, compare, sweep, amplify, and deliberately cross
  model boundaries.
- **Challenges:** optimize pitch, orbit, plume, damage, or similarity under
  honest mass, energy, numerical, and safety budgets.
- **Symphony:** organize procedural emissions through music theory without
  replacing physical audio with canned samples.
- **Forecast Desk:** compare compatible analytical, field, ensemble, and learned
  guidance without hiding disagreement or treating consensus as truth.
- **Agent Play:** humans and software agents receive equivalent actions,
  observations, budgets, and evidence through CLI, MCP, and A2A adapters, with
  long-running tasks, branches, notebooks, ensembles, and multiplayer roles.

Questions can range from “what would a ladybug-scale hypothetical source look
like after declared amplification?” to “what happens if the discharge boundary
is replaced by cosmological initial data?” The first must not invent insect
biology. The second must not describe the Big Bang as an explosion into an
exterior. String theory, extra dimensions, quantum superposition, analogue
gravity, cosmology, and fictional universes receive different model and
evidence classes. An exquisitely precise refusal is a valid result and often a
good punchline.

A **Plumeprint** is a declared two-dimensional projection of one retained
account. A **Fartflake** is a three-dimensional projection whose topology,
coordinates, distortion, and loss are explicit. Neither is the event itself.
See [snowflake artifacts](docs/SNOWFLAKES.md).

![Pressure Standard audiovisual ident concept](docs/media/pressure-standard/pressure-standard-concept-v1.webp)

The Pressure Standard (`pressure-standard.v1`, `fart symphony ident`) is an
original audiovisual ident derived directly from `ref:rp1:v1`. It does not
imitate any cinema logo, chord, pitch rise, cadence, or reveal. See [audio](docs/AUDIO.md).

## Proof standard

Every scientific feature must state:

- its law or model, assumptions, applicability envelope, and unsupported
  effects;
- its conservation and positivity evidence where those concepts apply;
- whether the claim is code verification, solution verification, empirical
  validation, literature-relative consistency, analogy, or fictional-axiom
  conformance;
- the exact implementation, precision, backend, and fixture revision needed to
  interpret the result.

The quality floor is 90 percent aggregate coverage and 80 percent for every Go
package and Rust crate, with stricter tests for numerical, protocol, archive,
and security code. Functional tests are not enough. The project also requires
properties, fuzzing, race checks, static analysis, cross-platform builds,
independent analytical fixtures, and progressively stronger numerical and
physical validation. It does not imply NASA, university, standards-body, or
laboratory approval. See [quality](docs/QUALITY.md),
[verification](docs/VERIFICATION.md), and [research](docs/RESEARCH.md).

## Documentation

| Area | Documents |
| --- | --- |
| Science | [Simulation](docs/SIMULATION.md), [models and ML](docs/MODELS.md), [research](docs/RESEARCH.md), [verification](docs/VERIFICATION.md), [compute](docs/COMPUTE.md), [Kokkos C-ABI](docs/KOKKOS_BACKEND.md), [metrology](docs/METROLOGY.md) |
| Protocols | [RFC Index](docs/RFC_INDEX.md), [universality](docs/UNIVERSALITY.md), [capability reports](docs/CAPABILITY_REPORT.md), [scenario probe](docs/SCENARIO_PROBE.md), [localization](docs/LOCALIZATION.md), [agent threat model](docs/AGENT_THREAT_MODEL.md) |
| Product | [Interfaces](docs/INTERFACES.md), [design language](docs/DESIGN_LANGUAGE.md), [native enclosure](docs/NATIVE_ENCLOSURE.md), [gameplay](docs/GAMEPLAY.md), [audio](docs/AUDIO.md), [agent play](docs/AGENT_PLAY.md), [snowflakes](docs/SNOWFLAKES.md) |
| Culture | [Culture](docs/CULTURE.md), [consortium](docs/CONSORTIUM.md), [French standards debate](docs/DEBAT_NORMATIF.fr.md), [design review](docs/DESIGN_REVIEW.md), [lab-director review](docs/LAB_DIRECTOR_REVIEW.md) |
| Public project | [Brand](docs/BRAND.md), [brand & community kit](docs/BRAND_AND_COMMUNITY.md), [community](docs/COMMUNITY.md), [merchandise](docs/MERCHANDISE.md), [media policy](docs/media/README.md), [media manifest](docs/media/manifest.json), [trademark policy](TRADEMARKS.md) |
| Engineering | [Roadmap](ROADMAP.md), [project layout](docs/PROJECT_LAYOUT.md), [Rust core](docs/RUST_CORE.md), [assurance case](docs/ASSURANCE_CASE.md), [performance budgets](docs/PERFORMANCE_BUDGETS.md), [release & compatibility](docs/RELEASE_AND_COMPATIBILITY.md), [quality](docs/QUALITY.md), [contributing](CONTRIBUTING.md), [security](SECURITY.md) |

## Contributing and license

Contributions are welcome under the [contribution guide](CONTRIBUTING.md),
[code of conduct](CODE_OF_CONDUCT.md), and [security policy](SECURITY.md).
Repository code and declared project assets are licensed under
[Apache License 2.0](LICENSE). Trademarks, fonts, music, and third-party media
retain their separately stated terms. No public artifact carries tool or model
authorship credit.

The idea is deliberately silly. The implementation should be flawless.
