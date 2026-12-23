# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics lab, sound synthesizer, and game for **desktop, terminal, and CLI**.

Design a pressurized puff, audition first-principles valve acoustics across five gases, tune fundamental constants (`c`, `k_B`, `h`, `G`, `N_A`), trace standing normal shocks inside a converging-diverging De Laval rocket bell, or launch a 6-gram courier around a tiny moon. Bodily acoustics and aerospace propulsion share the exact same chamber, valve/nozzle, exit-flow, sound, and thrust equations under one `#![forbid(unsafe_code)]` Rust verification bar.

![F.A.R.T. Lab Discharge Bench with pressure and mass-flow traces, Cividis spectrogram, async Live Solve control, and Settings gear](docs/media/readme/lab.png)

## One solver, both worlds

Run a single command offline and inspect the exact deterministic JSON, 48 kHz WAV synthesis, or shock visualization behind the desktop views:

```sh
# 1. Solve a 100 mL / 1 mm^2 / 930 Pa chamber discharge with 4x true-peak WAV output
fart bench 100 1 0.8 930 --wav puff.wav

# 2. Evaluate the flagship "Could you fart into Earth orbit?" nozzle & RK4 ascent model
fart mission escape-earth --variant methalox --origin earth

# 3. Inspect a standing normal shock inside an overexpanded De Laval nozzle bell
fart propulsion nozzle shock-inside-bell

# 4. Generate a Cividis Euler Numerical Schlieren PNG of a Sod shock tube (HLLC flux)
fart field schlieren --case sod-shock-tube --cells 120 --flux hllc --png schlieren.png --force
```

Every surface in the repository — the CLI, the `htop`-style Terminal Lab, the Godot desktop app, the persistent local NDJSON worker, and 27 read-only MCP/A2A agent tools — calls the same audited Rust core without reimplementing equations in the UI.

## Install

The [v0.9.0-rc.15 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.15) ships native standalone bundles for the desktop app, terminal lab, and `fart` CLI across Linux, macOS, and Windows. The Go reference oracle stays in the source tree for differential checks and is omitted from release ZIPs.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.15/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.15/scripts/install.ps1)))
```

Both installers write only under your user profile and verify downloads against the release `SHA256SUMS` digest. Windows binaries do not yet carry an Authenticode signature, and macOS apps use ad-hoc signing without notarization (`#95`).

- **Build from source:** `cargo install --locked --path crates/fart-cli` (Rust) or `go install ./cmd/fartapp` (Go oracle) — full instructions in [Install & paths](docs/INSTALL.md).
- **Verify SLSA attestations & TUF update metadata:** Follow [Release & compatibility verification](docs/RELEASE_AND_COMPATIBILITY.md#verifying-the-rc15-bundles) using `gh attestation verify` and `fart update verify`.
- **AI Agents & MCP:** Load the zero-write 27-tool server and portable skill (`plugin.json`) via [Agent & MCP integration](docs/AGENT_INTEGRATION.md).

## Choose your workspace

Desktop, Terminal Lab (`fart tui --workspaces`), and CLI (`fart catalog`, 52 commands) organize the entire laboratory into **five fixed workspaces** with a **`Ctrl+K` (`Cmd+K`) Command Palette**, left-to-right `F6` focus cycling, and display-only SI / Imperial toggles that never alter physics outputs or SHA-256 digests ([Workspaces walkthrough](docs/WORKSPACES_WALKTHROUGH.md)):

| Who you are | Start in Workspace | Key experiments & commands |
| --- | --- | --- |
| **Game Player** | **Play & Missions** | Hold a bound ring around Silt moon (`Flight`), crack [Pier 9](docs/DOCK.md), solve modulo `Relay`, or race `Escape Earth` & `What-If` ladders (`fart mission list`) |
| **Student / Tinkerer** | **Lab & Bench** | Sweep volume/area/`Cd`/pressure on `Discharge` (plus async off-grid `Live Solve`), explore `Explorer` vs `Lab` vs `Research` depths, or hear 5 real gases (`fart universe gases`) |
| **Propulsion Engineer** | **Lab & Bench -> Constants & Nozzle** | Scrub `P0/Pb` normal shocks, check Redlich–Kwong & Peng–Robinson compressibility `Z`, run gravity-turn ascent (`fart propulsion launch`), or inspect 9×9 porkchop grids (`fart propulsion transfer`) |
| **Analyst / Researcher** | **Analyze** | Inspect Euler Numerical Schlieren CFD (`HLLC` vs `Rusanov`), 9-mic DAS/CSM array localization, 12-model NASA-STD-7009B credibility, Sobol `S_i`/`S_Ti` sensitivity (`Cd*A` confounding), and Schwarzschild/Knudsen extremes |
| **Educator / Accessibility** | **Settings** | Flip `Humor & Fun Mode` on or off (schematic & sound stay identical), switch WCAG AAA High Contrast or `+12%` Large Text, toggle `fart quick --no-joke`, or use `--screen-reader` / `--ascii` TUI |

## Desktop lab highlights

### Valve Designer & Anatomical Limits

Model Human, Robot, Alien, or Rocket spring-damper valve mechanics solved by Rust RK4 integration, compare coupled two-mass displacement against the rigid chamber limit, and toggle **Human data** to inspect what a rigid air model leaves unmodeled ([Designer guide](docs/DESIGNER.md)).

![Valve Designer workspace showing Section A-A spring-damper diagram, two-mass displacement trace, and elevation check](docs/media/readme/designer.png)

### Escape Earth & What-If Missions Deck

Compare cold-gas, methalox, and nuclear-thermal H2 nozzles across Earth, Moon, and Mars ascent gravity-turn loss ledgers alongside containment hoop stress, 15 kt yield gaps, and planet-binding budgets — plus a strictly zero-telemetry local session progress panel.

![Play and Missions deck showing Earth Methalox gravity-turn Delta-v loss budget, comparison ladder, and local session progress](docs/media/readme/missions.png)

### De Laval Nozzles, Ascent & Orbital Flight

Examine Mach-shaded De Laval nozzles with standing normal shocks, scrub live chamber-to-back pressure sweeps, inspect multi-stage launch vehicles and Lambert porkchop contours, or switch to **Play & Missions -> Flight** to test periapsis/apoapsis orbital sensitivity.

![De Laval aerospace nozzle cutaway with standing normal shock, centerline Mach/pressure plot, Redlich-Kwong Z, and Hohmann orbital table](docs/media/readme/nozzle.png)

![Orbital flight game showing seed courier trajectory with Pe/Ap markers, eccentricity, and velocity tangent vector around Silt](docs/media/readme/flight.png)

### Analyze Lab Visuals: CFD, Arrays & Uncertainty

Decode pure-Rust Cividis Sod shock-tube Numerical Schlieren visualizations (`HLLC` vs `Rusanov`) with conservative L1 and mass/energy closure benchmarks alongside Phased Mic Array beamforming, NASA-STD-7009B credibility, Sobol global sensitivity, and Rarefied/Strong-Gravity bounds.

![Analyze Lab Visuals displaying pure-Rust Sod Shock Tube Numerical Schlieren CFD and conservative finite-volume benchmarks](docs/media/readme/schlieren.png)

## Architecture & five surfaces

```mermaid
flowchart LR
  Core["fart-domain -> fart-core -> fart-services<br/>Safe Rust (#!forbid unsafe_code, zero GUI logic)"]
  CLI["CLI: fart (52 cmds)"]
  TUI["Terminal Lab: fart-tui<br/>--live / --dock / overlays"]
  Desktop["Godot Desktop: Lab.exe<br/>5 Workspaces + async Live Solve"]
  Worker["Persistent NDJSON Worker<br/>fart worker (~3.1 ms/eval)"]
  MCP["MCP / A2A Server<br/>27 read-only agent tools"]
  Oracle["Go Oracle: fartapp<br/>Cross-language diff checks"]

  Core --> CLI
  Core --> TUI
  Core --> Desktop
  Core --> Worker
  Core --> MCP
  Oracle -. "FARTAPP_GO_ORACLE parity" .-> CLI
```

Measured 3-way off-grid latency comparisons across in-process `fart-gdext` (`3.02 ms` median), persistent NDJSON `fart worker` (`3.13 ms` median, `6.68 MiB` RSS), and fresh CLI subprocesses (`13.71 ms` median, bit-identical SHA-256 parity across all paths) are published in [Performance & resource budgets](docs/PERFORMANCE_BUDGETS.md).

## Verification & scientific honesty

F.A.R.T. Lab separates three tiers of evidence explicitly ([Verification contract](docs/VERIFICATION.md)):

- **Code verification:** `#![forbid(unsafe_code)]` across all 6 Rust crates (`>= 90%` aggregate / `>= 80%` per-crate line coverage), Go oracle differential tests (`>= 90%` / `>= 80%` statement coverage, `-shuffle=on`, `-race`, fuzzing), strict `cargo deny`, `CodeQL`, and 5-OS desktop export + `--smoke` CI checks across all workspace tabs, banks, and depths.
- **Solution verification:** 3-grid Salari–Knupp Method of Manufactured Solutions (`order 1.75–1.91`), quarter-period acoustic standing-wave gate, Gauss-Kronrod error estimators, Sod/axisymmetric finite-volume conservation ledgers, and Peng–Robinson / De Laval analytical textbook cross-checks ([Model review](docs/research/MODEL_REVIEW.md)). Agreement between Go and Rust establishes cross-language software verification — not physical accuracy.
- **Empirical validation:** **None claimed.** Every sound clip is synthesized from first-principles continuum models, the Silt moon is fictional, NASA-STD-7009B tables report `none` / `synthetic-only` validation, and zero biological, medical, or flight calibration is implied.

## Documentation & open community trials

- **Guides:** [Lab guide](docs/LAB.md) · [Designer](docs/DESIGNER.md) · [Pier 9](docs/DOCK.md) · [CLI & TUI handbook](docs/HANDBOOK.md) · [Agent & MCP tools](docs/AGENT_INTEGRATION.md)
- **Science & Quality:** [Research index](docs/research/README.md) · [Model review](docs/research/MODEL_REVIEW.md) · [Simulation equations](docs/SIMULATION.md) · [Quality gates](docs/QUALITY.md) · [Performance budgets](docs/PERFORMANCE_BUDGETS.md) · [Roadmap](ROADMAP.md)
- **Open human & trust milestones:** Help record an independent walkthrough for Fresh Player Reasoning (`#74`, [trial sheet](docs/FRESH_PLAYER_TRIAL_SHEET.md)) or Assistive-Technology screen-reader testing (`#91`, [AT template](docs/ACCESSIBILITY_PASS_TEMPLATE.md)); release code signing (`#95`) and final Stage-4 Go retirement (`#92`) remain openly tracked.
- **License & Contribution:** [Apache 2.0](LICENSE) · [Contributing](CONTRIBUTING.md)
