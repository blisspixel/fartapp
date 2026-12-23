# Roadmap

F.A.R.T. Lab grows in three complete products:

1. **1.0 CLI Lab:** the complete simulation, play, story, translation, and proof
   set declared by the ratified 1.0 capability and content manifest works
   headlessly on Linux, macOS, and Windows. It does not imply every later model.
2. **2.0 Terminal Lab:** an htop-style interface makes the same instrument live
   and legible without adding hidden capability.
3. **3.0 Native Lab:** a native desktop application makes compatible retained
   claims experiential through capability-selected projections and exact
   no-mapping results, without becoming a web wrapper. Relation-only,
   observerless, nonspatial, and nonacoustic cases remain first-class.

Every physics, narrative, and gameplay feature ships CLI first, TUI second,
native third. A checkbox means merged, documented, and verified behavior.

Versions express logical dependency and earned capability, never elapsed time or
delivery estimates. The project is not racing to 1.0. A milestone advances only
when its exit evidence is complete, and scope moves later rather than weakening
a scientific, usability, accessibility, security, or quality gate.

## Current delivery status (`v0.9.0-rc.15`)

The [Designer](docs/DESIGNER.md) adds 972 Rust valve runs, RK4 mechanical energy ledgers, damped coupled modes, aeroacoustic decomposition, a summit challenge and optional agent-generated sound and movies.
The [inverse bench](docs/research/NUMERICAL_METHODS.md) solves one unknown with units, optional `--uncertainty` feasible intervals, and forward verification.
Moving-boundary `p dV` bellows (`fart bench bellows`), Parseval-verified Bluestein/radix-2 spectral + 4× BS.1770-5 intersample true-peak analysis (`fart bench spectrum`), four-clock Cholesky/QR/SVD identifiability and GUM uncertainty propagation (`fart bench fit`), declarative reproducible scientific DAG worksheets (`fart bench worksheet`, MCP `bench_worksheet`), and [CSV statistics](docs/research/DATA.md) run offline in Rust. Rust also generates the three desktop mission answer sets with `fart bench missions`.
The [terminal bench](docs/HANDBOOK.md#compare-runs-in-the-terminal) solves and caches five presets plus live off-grid `set V A Cd Pa`, `d` Explorer/Lab/Research depth switching, `--units si|imperial` (`m` display toggle), optional `preset <id>`, `w` world profile inspection, `u` multiverse constants, `n` De Laval nozzle inspection, and `?` workspace help via a cancellable `BenchRequest` contract.
The [desktop lab](docs/LAB.md) organizes all views into **five fixed task workspaces** (`Play & Missions`, `Lab & Bench`, `Analyze`, `Library & Cases`, `Settings` with `Ctrl+K` Command Palette, single left-to-right `F6` focus cycling, SI/Imperial display-only toggle, and optional user presets), adds 784 audited Rust solutions, linked plots, Explorer/Lab/Research depth views with a keyboard-navigable sample data table and worksheet export, a **Constants & Nozzle** sub-view (Multiverse Fundamental Constants Lab defaulting to Earth CODATA SI with CERN Knudsen/quantum/relativistic causality checks, Playable Real-Physics Soundboard + 5 Planetary Voices with live 64-bar Rust waveforms and a valve schematic where Humor changes the caption only, a 3-mode Propulsion Lab with a Mach-colored 33-station De Laval cutaway + interactive `P0/Pb` normal-shock sweep slider + **live off-atlas Rust `P0` chamber-pressure solving**, Multi-Stage Gravity-Turn Ascent with Max-Q/stage separation, and 9×9 Interplanetary Lambert Porkchop heatmaps) plus **Enclosure Modes** (No-Occurrence conformance, Chill Mode, Broadcast/Freestyle/Campaign provenance, and live Rust off-grid validation), perceptually uniform Cividis/Viridis/Magma colormaps, a top-right gear-icon Settings drawer (System/Light/Dark/High Contrast themes, Humor & Fun Mode, Colormap, Reduced Motion, +12% Large Text, Depth, Display Units, Presets), enhanced KSP-style flight (`Pe`/`Ap` markers, eccentricity, velocity vector, launch plume), inference, a silent relay, and analytically scaled starting-jet replays.
Wave 5 (`fart profile`), Wave 6 (`fart data harmonic|channels|puzzle`), Wave 7 (`fart data scale|worker-bench`), Wave 8 (`fart calc`, `fart worker`, Stage-2 Go-to-Rust CLI closure), Wave 9 (`fart universe list|eval|compare|soundboard`), Wave 10 (`fart propulsion list|nozzle|mission|realgas`, `fart universe voices`), Wave 11 (15 verified scientific/TUI/Godot bug fixes & full docs reconciliation), Wave 12 (`fart propulsion launch|transfer|sweep`, worker/worksheet/`ask`, interactive desktop shock slider + Ascent + Porkchop), Wave 13 (Peng–Robinson cubic EOS + NASA 7-term `c_p(T)/R` + coupled real-gas nozzle, 5-gas voices `fart universe gases`, 3D Allen–Berkley room acoustics + 4×4 Hadamard FDN + retarded-time Doppler flyby + Woodworth–Schlosberg binaural stereo WAV, and Markdown/LaTeX/SVG reports `fart report`), Wave 14 (coupled FSI two-mass contact/flutter + wet lubrication film + NASA-STD-7009B `fart model credibility` + Sobol sensitivity `fart bench sensitivity`), Wave 15 (`fart mission`, `fart field schlieren|replay`, `fart acoustics`), Wave 16 (forensic audio `fart forensic`, rarefied slip/Clausing/TPMC `fart expand`, Schwarzschild/Parker strong gravity), Wave 17 (100k-row SIMD/parallel `fart batch` + caller-carried MCP `study_eval`, 27 read-only MCP tools), Wave 18 (5 fixed task workspaces, `fart catalog`, live desktop Rust solve, pure-Rust `fart doctor --repo-check` / `--rust-coverage`, bug-hunt & security hardening), and Waves I–M (`Play & Missions` Escape-Earth + What-If deck, 5-Gas Soundboard, `Analyze -> Lab Visuals` Schlieren/Mic-Array/NASA-STD-7009B/Sobol/Extremes, TUI Wave 14–18 overlays, off-UI-thread `Live Solve`, 3-way GDExtension vs worker benchmark, refreshed 1280×800 screenshots, rewritten `README.md`, and Wave M desktop/CLI/security hardening) ship offline in Rust (`v0.9.0-rc.15`). Every command in `internal/cli/parity.tsv` (52/52) runs natively in Rust with Go/Rust differential parity tests.
The [research index](docs/research/README.md) maps equations to verification evidence and identifies limits.
The remaining native checkboxes describe delivery gates. Service descriptors alone cannot establish desktop support.

## Engineering direction

**Rust owns new scientific models, application logic and the shared services behind
the CLI, terminal and desktop.** Keep Go for compatibility, independent comparison
and repository checks during the transition. The target is one production engine, a Rust desktop research client,
one CLI and eventually a repository that builds and verifies without Go.

### Delivery waves

Work through the dependencies below. Each wave leaves a playable experiment, a
reproduction command and a regression test. The version sections preserve earlier
work and longer-term contracts. [Workbench](docs/research/WORKBENCH.md) defines the
numerical tooling and scale tests.

| Wave | Deliverable | Evidence for the next wave |
| --- | --- | --- |
| 1 · Shipped foundations | Rust clock, replay, inverse problem, local CSV statistics and Pier 9 | Reproduce the controlled tie, dataset summary and known ambiguous solution offline. |
| 2 · rc.7 | [Designer](docs/DESIGNER.md), altitude, anatomy comparisons, MCP audio and film replay | Reproduce the same run in CLI and MCP, verify displacement timing, check a summit solution and retain measured versus simulated labels. |
| 3 · Moving boundary & aeroacoustics (shipped in rc.8) | [Bellows solver](docs/research/ANATOMY.md) (`fart bench bellows`), prescribed `V(t)` histories, `p dV` work, compliant outlet, RK4 valve energy ledger, coupled damped modes, Curle dipole + Lighthill scaling, 4× BS.1770-5 true-peak limiter, and Parseval-checked `fart bench spectrum` | Rigid limit recovery, closed mass and first-law energy ledgers, coarse-vs-fine refinement, Parseval `< 1e-11`, and 4× intersample peak enforcement verified in `wave3_physics_acoustics.rs`. |
| 4 · Rust analysis & worksheets (shipped in rc.8) | Four-clock Cholesky/QR/SVD identifiability & GUM fit (`fart bench fit`), inverse solve `--uncertainty` intervals, declarative DAG notebooks (`fart bench worksheet`, MCP `bench_worksheet`), cancellable `BenchRequest`, and live TUI `set V A Cd Pa` | Verified end-to-end in `wave4_science.rs`: flat `Cd * A` manifold detection, topological DAG execution with assertions and RFC 8785 receipts, cancellation, and off-grid terminal bench. |
| 5 · Native instruments (shipped in rc.9; human AT & egui comparison open) | Saved world & character profiles (`fart profile`), Explorer/Lab/Research invariant-digest workbench (CLI, TUI & Godot desktop with navigable sample data table and worksheet export), Missions↔Freestyle mystery/duet handoff, and searchable offline equation reference (`world_profile_eval`, `equation_lookup` MCP tools) | Invariant `evidence_digest` across all three depths, non-mutating mystery/duet recipes, and desktop `_smoke()` table & depth roundtrip verified in `wave567_cli.rs` and `studio.gd`. Remaining: real VoiceOver/Narrator/Orca testing and optional `egui` comparison. |
| 6 · Field use (shipped in rc.9; external PDS archival ingest open) | Offline unit-bearing time-series engine (`fart data harmonic`, `channels`, `puzzle`) with uneven-time harmonic WLS, held-out residual autocorrelation, verified atomic checkpoints + mid-run resume, planetary brightness-vs-inferred channel coverage gating, and synthetic Mars/Lunar calibration fixtures (`testdata/field/`) | Exact harmonic recovery, gap/duplicate/flag counting, tampered-checkpoint refusal, uninterrupted-vs-resumed identity, and coverage gating verified in `wave567_workbench_scale.rs` and `wave567_cli.rs`. Synthetic fixtures carry no empirical PDS validation claim. |
| 7 · Scale (laptop engine shipped in rc.9; beyond-RAM/server/cluster trials open) | Bounded-memory parallel streaming engine (`fart data scale`, `std::thread::scope`) with Chan-Golub-LeVeque mergeable grouped stats, seam-reconciled rare peak detection, extrema-preserving M4 plot tiles with raw row indices, fault recovery (worker drop, duplicate partition, corrupt shard), exact serial CPU check, and local worker benchmark (`fart data worker-bench`) | 1,000,000-row parallel vs serial exact count/peak/float verification (`<= 1e-9`) and worker cancellation timings verified in `wave567_cli.rs`. Larger 100 GiB–1 PiB disk/cluster campaigns remain open. |
| 8 · Wolfram calc, live worker, Native Enclosure stage & Stage-2 CLI closure (shipped in rc.10) | Exact rational quantities & correlated GUM (`fart calc convert`, `propagate`), multi-branch Mach-area roots & feasible intervals (`fart calc roots`, `interval`), Levenberg-Marquardt trace fitting with `Cd * A` rank-deficiency withholding (`fart calc fit`), persistent cancellable `fart worker` + `scripts/benchmark_worker.py`, Godot `Page 8` Enclosure & Worlds stage (`no-occurrence`, `tiled-chamber`, `chill`, `broadcast`, `freestyle`, `campaign`, 7 worlds, off-grid validation), MCP `calc_convert`/`calc_roots`, and native Rust `law`, `scenario`, `evidence`, `assurance`, `quickplay`, `completion` | Exact rational/GUM/dual-branch/LM verification in `wave8_calc_fit.rs`, worker + exact Go/Rust parity + cross-language `.fartevidence` interop in `wave8_cli_worker_compat.rs`, and 5-platform desktop `_smoke()` verification of `Page 8`. |
| 9 · Multiverse constants, Gear Settings UX & Real-Physics Soundboard (shipped in rc.10/rc.11) | Tunable fundamental constants (`c`, `k_B`, `h`, `G`, `N_A`) defaulting to Earth CODATA SI (`fart universe list`, `eval`, `compare`, `soundboard`), Planck scales, Chapman-Enskog viscosity, Knudsen rarefaction, quantum de Broglie degeneracy, relativistic `beta` & `c/sqrt(3)` causality guards, 8 curated universes (including CERN LHC Cryo-He UHV & Gamow slow-light), 6 real-physics two-mass soundboard presets (`squeaker`, `whoopee`, `trombone`, `bubble-tuba`, `rocket-pfft`, `stealth-poot`), MCP `universe_eval`, worker `eval_universe`, top-right gear-icon Settings drawer keeping Humor & Fun Mode off the top menu row, and animated all-ages cartoon stage vs biology-neutral schematic | Exact CODATA Planck/scaling/boundary/soundboard tests in `wave9_multiverse_soundboard.rs`, CLI/MCP/worker tests in `wave9_multiverse_cli.rs`, and 5-platform desktop `_smoke()` verification of Gear Settings, Multiverse, Soundboard (Humor ON/OFF), and Enclosure. |
| 10 · De Laval nozzles, Real-Gas Z, Hohmann orbital, Planetary Voices & Desktop/TUI Polish (shipped in rc.11) | Quasi-1D De Laval converging-diverging nozzle solver across all 6 regimes (`fart propulsion list`, `nozzle`, `mission`, `realgas`) with exact Rankine-Hugoniot normal shocks, log-safe Prandtl-Meyer expansion fans, `I_sp`, `c*`, `C_F`, minimum-fugacity Redlich-Kwong cubic EOS compressibility `Z`, cancellation-free Tsiolkovsky & Hohmann transfers, 5 real-physics planetary acoustic voices (`fart universe voices`, exact `0 dB` Moon silence) + 64-bin waveforms, MCP `propulsion_nozzle` (12 tools), worker `eval_nozzle`/`eval_mission`, `fart-gdext` Rust facade parity, measured worker latency/RSS baseline (`docs/PERFORMANCE_BUDGETS.md`), WCAG AAA High Contrast + Large Text in Gear Settings, KSP Flight `Pe`/`Ap`/plume visuals, refined Butt Designer cartoon buddy + helical-spring chamber/rocket cutaways, and Mach-colored 33-station De Laval cutaway | Textbook Anderson shock, Prandtl-Meyer, Redlich-Kwong, and LEO->GEO Hohmann tests in `wave10_propulsion.rs`, full CLI/MCP/worker/TUI/GDExtension integration tests in `wave10_propulsion_cli.rs`, `tui.rs`, `enclosure.rs`, measured `benchmark_worker.py` baseline, and 5-platform desktop `_smoke()`. |
| 11 · Scientific integrity, verified bug fixes & full docs/roadmap reconciliation (shipped in rc.12) | Gas-consistent Mars CO₂ (`c ≈ 226 m/s`) & Titan N₂ (`c ≈ 198 m/s`) planetary voices, unified Silt micro-moon `mu = 1e-3 m³/s²`, `Grid3D::step_dt_checked` positivity guard, honest BS.1770-5 digital-ceiling metadata, TUI `--no-joke` + full `(V, A, Cd, ΔP)` multiverse overlay, log-scaled De Laval bell cutaway + real Rust Prandtl-Meyer angles + Summerfield separation badge, Replays Humor-OFF/reduced-motion/large-text parity, Flight velocity arrow & Explorer drag-scrub fixes, and full documentation & roadmap reconciliation | Verified in `wave10_propulsion.rs`, `wave13_field3d.rs`, `wave10_propulsion_cli.rs`, `tui.rs`, `repoquality repository`, and live Godot 4.8 `--smoke`. |
| 12 · Multi-stage gravity-turn ascent, patched-conic porkchop transfers & ecosystem unification (shipped in rc.12) | Multi-stage RK4 gravity-turn ascent ODE with US76 Earth & Mars atmospheres, smooth transonic drag, Max-Q, stage separation & closed loss ledger (`fart propulsion launch`), universal-variable Stumpff Lambert solver & 9×9 patched-conic porkchop matrices (`fart propulsion transfer`), `P0/Pb` normal-shock sweep (`fart propulsion sweep`), interactive Desktop Shock Slider + Ascent + Porkchop views, 18-tool MCP, and worker/worksheet/`ask` unification | Closed ascent ledgers and textbook JPL Earth→Mars Lambert/Hohmann values verified in `wave12_ascent_lambert.rs`, `wave12_propulsion_unification_cli.rs`, and Godot 4.8 `--smoke`. |
| 13 · Coupled Peng-Robinson real-gas EOS, NASA 7-term `γ(T)`, room reverb/binaural aeroacoustics & publication reports (shipped in rc.12) | Coupled Peng-Robinson (1976) cubic EOS (`ω`, minimum-fugacity phase root, departure `h`/`s`, `a_PR`, Joule-Thomson `μ_JT`), NASA Glenn 7-term `c_p(T)/R`, coupled real-gas isentropic nozzle (`fart propulsion realgas --eos peng-robinson --coupled`), 5-gas voices (`fart universe gases`: Air/Helium/CH₄/CO₂/SF₆), 6 physical rooms (Sabine/Eyring `RT60`, 3D Allen–Berkley image-source early reflections, 4×4 Hadamard FDN), retarded-time Doppler flyby, Woodworth–Schlosberg binaural stereo WAV (`fart quick --room --flyby --stereo`), and pure-Rust Markdown/LaTeX/Cividis-SVG reports (`fart report`) | Textbook Joule-Thomson sign inversion, coupled real-gas entropy closure, multi-gas sound speeds, RT60/Doppler/ITD checks, and deterministic SVG/LaTeX reports verified in `wave13_realgas_room_svg.rs` and `wave13_realgas_room_report_cli.rs`. |
| 14 · Coupled two-mass FSI, wet lubrication, NASA-STD-7009B credibility & Sobol sensitivity (shipped in rc.13) | Coupled valve fluid-structure interaction with per-section midline contact & flutter onset (`FSI-001`/`002`), Stage A/B wet lubrication & droplet evaporation (`DRO-001`/`002`), 8-factor NASA-STD-7009B model credibility (`fart model credibility`), and Saltelli/Jansen Sobol global sensitivity (`fart bench sensitivity`) | Exact linear decay, passivity, D² law, 4th-order RK4 MMS, equilibrium Jacobian contact consistency, and Sobol/DGSM tests in `wave14_*.rs`, `wave14_cli.rs`. |
| 15 · Missions, numerical Schlieren viz & acoustic measurement lab (shipped in rc.13) | Escape-Earth cold-gas/nozzle sizing & gravity-turn ascent (`fart mission escape-earth`, `run`), Euler numerical Schlieren/topography PNGs (`fart field schlieren`, `replay`), virtual phased microphone array DAS/CSM localization, and AES69 SOFA HRIR / symmetric Woodworth binaural fallback (`fart acoustics`) | Closed-form Tsiolkovsky & structural `1/eps` cutoff, Sod Schlieren shock/contact detection, `ACO-001` Rayleigh resolution, and median-sagittal HRTF symmetry in `wave15_*.rs`, `wave15_cli.rs`. |
| 16 · Forensic audio, rarefied slip/Clausing/TPMC & strong-gravity bounds (shipped in rc.13) | YIN `f0` contour & seeded ABC posterior inference (`fart forensic`), Maxwell slip flow, Clausing orifice transmission & seeded TPMC (`fart expand rarefied`), and Schwarzschild clock/frequency redshift + Parker isothermal coronal wind (`fart expand strong-gravity`) | Harmonic recovery, dry-vs-wet Bayes factors, Clausing/TPMC parity, and sonic-point Parker residual checks in `wave16_*.rs`, `wave16_cli.rs`. |
| 17 · Parallel 100k-row batch engine & bounded MCP continuation (shipped in rc.13) | SIMD/16-lane Goertzel spectral acceleration, deterministic JCS-cached 100k-row parallel engine (`fart batch`), worker `eval_batch`, and caller-carried MCP `study_eval` across 27 read-only MCP tools with strict DoS & cache verification | Bit-identical 16-lane Goertzel, 100%-hit JCS row cache including integer floats, and cumulative budget enforcement in `wave17_perf_batch.rs`, `wave17_cli.rs`. |
| 18 · Five fixed task workspaces, live desktop solve, Go-free policy port & hardening (shipped in rc.13) | Five fixed workspaces across `fart catalog` (52/52 commands), `fart-tui`, and Godot (`Ctrl+K` Command Palette, left-to-right `F6` cycle, SI/Imperial display toggle, 7 optional presets), live off-atlas `OS.execute` Rust solving (`#94`), pure-Rust `repoquality` port (`fart doctor --repo-check` / `--rust-coverage`, `#92` Stage 3), plus Wave E bug & security audit fixes | Seeded fail-closed policy checks, Go-free rehearsal (`docs/GO_FREE_REHEARSAL.md`), live Godot `--smoke` across 5 OSes, and full Go/Rust CI & CodeQL pass. |
| 19 · Desktop Play/Analyze/Extremes unification, 3-grid MMS & Wave M hardening (shipped in rc.14/rc.15) | Desktop `Missions` deck (Escape Earth ×5 + What-If ×3 + Local Lab Progress), `5-Gas Voices` Soundboard, `Analyze -> Lab Visuals` (HLLC/Rusanov Schlieren PNGs, DAS/CSM Mic Array, NASA-STD-7009B table, Sobol `S_i`/`S_Ti`, Rarefied & Strong-Gravity extremes), TUI `e`/`k`/`g`/`nozzle` overlays, async `Live Solve` thread, 3-way GDExtension vs Worker latency study, 3-grid Salari–Knupp MMS + quarter-period acoustic gate, fresh screenshots, 10× `README.md`, and Wave M desktop/CLI security & A11y matrix hardening | Full Go/Rust/Godot CI across 5 OS/arch targets, `fart data worker-bench --compare-gdext`, `90%+` Rust coverage, exhaustive multi-tab desktop A11y matrix, and [`MODEL_REVIEW.md`](docs/research/MODEL_REVIEW.md). |
| 20 · Assistive-tech sign-off, distribution signing, Go retirement & `v1.0.0` (planned) | Real OS VoiceOver/Narrator/Orca walkthroughs (`#91`), fresh-player reasoning evaluation (`#74`), platform code signing & Apple notarization + pinned TUF keys (`#95`), and Stage 4 Go retirement (`#92`) | Completed OS AT records, signed/notarized release bundles, and Stage 4 oracle-retirement sign-off. |

Go retirement and independent human evaluation proceed alongside these waves.
**Development, merges and releases never wait for a playtest.** Keep unanswered
usability questions visible. Claim observed learning or voluntary replay only
when the corresponding independent evidence exists. The same distinction applies
to empirical validation. Missing measurements limit claims while simulation
engineering continues.

### Next experiment

Can two puffs finish together for different reasons? Use [Pier 9](docs/DOCK.md)
as a continuing regression case. Retain rc.6 as the comparison point. Keep the same case and scoring rules across
candidate builds so a change in the puzzle cannot hide a regression in the app.

| Who needs what? | Evidence for that specific claim |
| --- | --- |
| A first-time player can discover the difference | In [the fresh-player trial](https://github.com/blisspixel/fartapp/issues/74), record the prediction, sensor choice, explanation and transfer to a new case. Record voluntary replay separately. A scripted solution only checks the protocol. |
| A researcher can challenge the answer | Replay the inputs headlessly with model revision, units, assumptions and tolerances. Reproduce the clock and flow, then show an [ambiguous fit](docs/research/EXPERIMENT_DESIGN.md) where timing alone cannot resolve geometry. |
| A developer can change the interface safely | Replay every public decision path through all three clients. Compare public evidence digests at each step, including wrong answers. Fail on early disclosure, stale results or sound attributed to an observerless case. |
| A player can explore without losing work | Change a condition while a solve runs, cancel, undo and reopen the pinned run offline. Verify that plots, sound and export always refer to the same committed run. |

For every new physical claim, state its intended use, domain and rejection
criterion before collecting evidence. Keep code checks, estimated numerical error
and comparison with independent measurements separate. Until a measured dataset
with calibration and uncertainty passes the [validation plan](docs/VERIFICATION.md),
label the result simulated. Fictional worlds declare their rules and test consistency.

### Live desktop decision

Start with a Rust research client and a versioned headless interface. An outside
team should be able to import its own data, reproduce a result on a second
machine, inspect error bounds and export it into existing tools without
installing a game engine. Keep the current desktop available during evaluation.
Godot is a candidate for optional interactive scenes. Keep quantities, numerical
decisions, downsampling rules and mission scoring in shared Rust services.
Profile real workloads before adding another language or compute backend.

- [x] Give the Rust bench a cancellable request and result contract with run identity,
  units, input errors and provenance (`BenchRequest`, `capture_cancellable`,
  `summarize_cancellable`). Exercise intermediate settings through the
  CLI and terminal (`set V A Cd Pa`). Retain the 784 solved settings as regression cases.
- [x] Prototype one off-grid edit through Godot and Rust via GDExtension. Compare
  it with an isolated local Rust worker on the same hardware and inputs. Use the
  current offline grid as a latency and replay baseline. Test rapid edits, invalid
  inputs, interrupted work and recovery. Keep simulation work off the UI thread.
  (`fart-gdext` `NativeEnclosureBridge::eval_offgrid_bench_json` and
  `fart data worker-bench --compare-gdext` verified bit-identical SHA-256 parity
  and ~3 ms steady-state latency alongside Godot's async background `Thread`
  `Live Solve` on Discharge; live 3-way timings in [docs/PERFORMANCE_BUDGETS.md](docs/PERFORMANCE_BUDGETS.md).)
- [ ] Build the same research panel in Rust using [egui](https://github.com/emilk/egui)
  and [egui_plot](https://docs.rs/egui_plot/latest/egui_plot/). Compare it with
  Godot on the same linked plots, sample table, accessibility tasks and export.
  Choose the client independently of the solver. Every analysis must work
  headlessly without Godot, a graphics device or a network.
- [x] Measure cold start, peak memory, and median and 95th percentile worker
  off-grid evaluation latency (`scripts/benchmark_worker.py`, published in
  [docs/PERFORMANCE_BUDGETS.md](docs/PERFORMANCE_BUDGETS.md) with OS, hardware,
  and raw timings; `egui` and audio-device deadline comparisons remain open).
- [ ] Complete the same experiment by keyboard and screen reader on macOS
  (VoiceOver), Windows (Narrator) and Linux (Orca). Check menus, shortcuts,
  file dialogs, scaling, high contrast and reduced motion. Provide a navigable
  data table for every essential plot.
- [ ] Retain Godot for interactive scenes where it earns its cost. For a failed platform test,
  compare a native implementation of the affected control or window using the
  same Rust service. Record the choice, test results, maintenance cost and
  conditions for revisiting it. A fast render cannot compensate for an
  inaccessible experiment or an incorrect result.

### Retire Go in stages

1. **Freeze scope (completed).** Keep fixes and existing differential tests running.
   Add new capabilities in Rust. Track ownership in the
   [command inventory](internal/cli/parity.tsv).
2. **Close compatibility gaps (completed in Wave 8; expanded through Wave 18).** Rust now implements all 52/52
   commands in `internal/cli/parity.tsv` (`law`, `scenario`, `evidence`, `assurance`,
   `quickplay`, `completion`, `catalog`, and all newer domains), verified against the Go CLI
   with cross-language `.fartevidence` interop tests. Observe the
   [deprecation window](docs/RELEASE_AND_COMPATIBILITY.md#3-deprecation-and-migration-windows).
3. **Remove Go from distributions (open).** Test fresh installs, upgrades, rollback and
   verification on all three platforms with the Rust CLI alone. Keep Go in CI
   while it still provides independent checks.
4. **Remove the toolchain last (open).** Replace repository policy checks and preserve
   versioned fixtures, independently implemented numerical references, comparison
   tolerances and failure cases. Demonstrate that seeded defects still fail.
   Require a clean build, full verification and release rehearsal without Go
   before deleting the old implementation. Earlier Go milestones remain historical.

The rc.15 packager puts `fart` and the desktop in the release and leaves
`fartapp` out of the zip. Recorded Go-oracle fixture parity (`testdata/oracle/snapshots.json`,
`scripts/record_oracle_fixtures.py`) now runs even with `FARTAPP_GO_ORACLE` unset
and CI pairs Go `repoquality` with `fart doctor --repo-check` / `--rust-coverage`.
CI still builds the Go oracle for live parity and drift checks. Stage 4,
the final Go deletion and branch-protection handoff, stays open in
[#92](https://github.com/blisspixel/fartapp/issues/92). The numerical Go
packages stay until that rehearsal and maintainer decision. Rewriting them into
the Rust tree and deleting the originals would remove the independent check.

The [NASA Systems Engineering Handbook](https://nasa.gov/wp-content/uploads/2018/09/nasa_systems_engineering_handbook_0.pdf)
and [NASA-STD-7009B](https://standards.nasa.gov/sites/default/files/standards/NASA/B/1/NASA-STD-7009B-Final-3-5-2024.pdf)
inform the decision and model credibility criteria. Platform references include
[macOS](https://developer.apple.com/design/human-interface-guidelines/designing-for-macos),
[Windows](https://learn.microsoft.com/en-us/windows/apps/winui),
[GNOME](https://developer.gnome.org/hig/) and [Godot accessibility](https://docs.godotengine.org/en/stable/tutorials/ui/creating_applications.html).

## Docking investigation on main

1. **Controlled experiment.** [Compare independent histories](docs/research/VENT.md) and verify the discharge clock against the analytical integral.
2. **Guided case.** [Pier 9](docs/DOCK.md) supports prediction, inspection, diagnosis, intervention and transfer from the same public record in the CLI and terminal. Track independent feedback in [#74](https://github.com/blisspixel/fartapp/issues/74).
3. **Desktop.** Pier 9 reads the public evidence in System, Light, Dark, and High Contrast themes. Next, test keyboard and assistive technology use with independent players and compare observations with the terminal.

## Gate-level dependency graph

Version numbers provide the public narrative. These gates record the important
unlock relationships underneath it:

| Deliverable | Requires |
| --- | --- |
| Rust domain and `PlayService` | Frozen Go-oracle scope, bounded law and operation contracts, and cross-language fixtures |
| Certified case archive | Ratified identities, journals, measurement boundary, canonical serialization, and hostile-input limits |
| Exceptional ordinary pfft | Reservoir, restriction, reduced exterior, physical-audio, proof, archive, and one complete CLI play loop |
| Broadcast and Chill | Canonical play reducer, ordinary case, retained-claim narrative predicates, separate presentation streams, and archive policy |
| Model guidance and ensembles | At least two independently useful compatible models, shared-observable contract, registry identities, and comparison evidence |
| Scientific ML pack | Verified reference producer, trustworthy split data, immutable artifact identity, preregistered baseline, OOD gate, and safe fallback |
| MCP and A2A agent play | Stable canonical actions and observations, machine CLI parity, tasks, roles, budgets, journals, archives, and protocol threat models |
| Snowflake artifacts | Stable record and trace identity, projection and loss contract, archive references, and hostile-artifact limits |
| Verified field acceleration | Scalar references, field equations, benchmark registry, precision and backend contract, and CPU differential path |
| 1.0 CLI Lab | Every capability in the ratified 1.0 manifest has passed its scientific, play, locale, accessibility, security, and release gates |
| 2.0 Terminal Lab | Stable complete CLI services, streaming and cancellation contracts, cell semantics, and terminal recovery evidence |
| 3.0 Native Lab | Stable CLI and TUI services, projection planning, native accessibility, media provenance, and [live service parity](#live-desktop-decision) |

This table does not replace milestone exit gates. Once contract IDs stabilize,
the project will store these edges in one machine-readable dependency registry,
validate cycles and missing references in CI, and render the human table from
that source. It will not encode delivery dates or invent dependencies merely to
make the graph look linear.

## Completed seed

- [x] v0.1: Validate one integer intensity from 1 through 5.
- [x] v0.2: Map five intensities to deterministic emission strings.
- [x] v0.3: Add the rating layer.
- [x] v0.4: Cover levels and invalid input with tests.
- [x] v0.5: Ship the original end-to-end Go CLI.

## v0.6: Public and product foundation

- [x] Publish the reviewed repository with generated operational logs and their
  sensitive history removed.
- [x] Add cross-platform CI for formatting, build, vet, static analysis,
  vulnerability analysis, fuzzing, shuffled tests, race tests, and at least 90
  percent Go statement coverage.
- [x] Add security, contribution, conduct, and release-readiness policies.
- [x] License repository-owned source code, documentation, and approved project
  media under Apache License 2.0, with separate rights recorded for any
  third-party material.
- [x] Ratify the bounded Lab record separately from optional `Occurrence` and
  `Realization` capabilities, plus `EmissionAnalogue` classifiers and the Earth
  `DischargeEvent` specialization ([docs/RFC_INDEX.md](docs/RFC_INDEX.md),
  `testdata/schemas/lab-record.v1.schema.json`).
- [x] Ratify record identity, optional context-occurrence identity,
  typed-provenance, law-capability, content-pack trust, performance-budget, and
  evaluation RFCs ([docs/RFC_INDEX.md](docs/RFC_INDEX.md),
  [docs/PERFORMANCE_BUDGETS.md](docs/PERFORMANCE_BUDGETS.md)).
- [x] Ratify measurement interactions separately from read-only views and
  presentation, plus canonical play actions, roles, knowledge policies,
  journals, revisions, idempotency, surface parity, and input timing
  (`testdata/schemas/play-session.v1.schema.json`, [docs/RFC_INDEX.md](docs/RFC_INDEX.md)).
- [x] Ratify physical-audio, diagnostic-sonification, Symphony, radio-catalog,
  cultural-safeguard, and agent/spectator threat-model RFCs
  ([docs/RFC_INDEX.md](docs/RFC_INDEX.md), [docs/AGENT_THREAT_MODEL.md](docs/AGENT_THREAT_MODEL.md)).
- [x] Ratify Reference Pfft, optional occurrence, trace, reconstruction,
  re-enactment, record-nonce, and legacy `event_nonce` wire semantics,
  natural-language interpretation, Plumeprint, and Fartflake RFCs
  ([docs/RFC_INDEX.md](docs/RFC_INDEX.md), [docs/RECORD_IDENTITY.md](docs/RECORD_IDENTITY.md)).
- [x] Ratify locale-invariant semantic identifiers, language packs, typography,
  nonhuman observer communication, translation loss, and locale parity RFCs
  ([docs/RFC_INDEX.md](docs/RFC_INDEX.md), `crates/fart-services/src/worlds.rs`).
- [x] Ratify the bounded universality contract and its negative-space
  conformance matrix (`testdata/scenarios/`, `crates/fart-services/tests/wave12_ratification.rs`).
- [x] Version the current toy behavior as permanent exact-output fixtures, reject
  ambiguous and out-of-range input safely, test output failure, fuzz arguments,
  and smoke test the executable.
- [x] Lock Markdown tooling, pin CI actions to immutable revisions, and move
  dependency updates to a weekly schedule.
- [x] Protect the public default branch against force-push and deletion, require
  current CI and CodeQL checks for merges, and preserve a documented
  maintainer-only emergency bypass.

Exit gate: a clean clone passes CI, the public history scan is clean, repository
visibility is confirmed public, and planned systems are clearly labeled as
planned.

## v0.7: Law-context Go oracle and first Earth-continuum specialization

- [x] Freeze biology-neutral `ref:rp1:v1`, its reviewed local SI definition
  chain pinned to BIPM SI Brochure 9th edition version 4.01, its conventional
  exterior, reference observer, 10-component comparison vector, uncertainty
  budget, traceability graph, and non-normative status (`internal/referencepfft`,
  `fartapp reference`).
- [x] Define the exact `RP-1 definition event` separately from imperfect,
  one-time everyday realizations keyed by explicit 256-bit `record_nonce`.
- [x] Add record, optional context-occurrence identity claims, law-context,
  scope, provenance, measurement, view, comparison, numerical, scenario,
  history, and certificate Draft 2020-12 schemas (`testdata/schemas/*.schema.json`),
  with emitter, interface, exterior, and payload as Earth discharge extensions.
- [x] Add dependency-free `law list` and `law inspect` commands with versioned
  experimental localized-text and deterministic JSON fixtures. Keep law
  definition, implementation, closure, applicability, evidence, trust, backend
  feasibility, and resource feasibility separate without requiring Earth roles
  or localized prose.
- [x] Implement an internal, non-wire evaluation-disposition candidate in which
  `evaluated` requires one profile-owned outcome and `not_evaluated` forbids an
  outcome. Represent no generic `unknown` or `undetermined` disposition, require
  no source time or familiar domain concept, and preserve every current wire
  byte.
- [x] Add an internal, non-wire Catalog Registration Profile experiment over one
  exact catalog scope, declaration authority, subject revision, and capability.
  Keep `registered`, `not_registered`, and `not_evaluated` structural, omit
  maturity, and preserve the current `law_definition` bytes without mapping.
- [x] Add an internal, non-wire finite catalog snapshot experiment. Defensively
  copy a bounded set of positive registrations, decide only exact same-scope
  membership, retain the snapshot witness, and interpret `not_registered` only
  as absence from that supplied in-process set. Do not claim external catalog
  completeness, authority resolution, attribution scope, or truth.
- [x] Add an internal, non-wire exact Declaration Authority Reference Matching
  experiment over a separate bounded immutable in-process multiset of same-scope
  records. Preserve repeated records and report target-specific zero, one, or
  multiple exact matches. Retain the snapshot witness, let multiplicity for one
  reference coexist with a unique match for another, make no semantic-ambiguity
  claim, and perform no alias, category, attribution, trust, truth, network,
  chronology, or latest-revision inference.
- [x] Add an internal, non-wire Declaration Authority Resolution Profile
  candidate that consumes one retained exact authority match and maps zero, one,
  or multiple snapshot matches to three profile-owned, snapshot-qualified
  outcomes. Only exactly one match can produce a positive resolved-authority
  witness. Retain the full match evidence; keep zero and multiple matches
  distinct without claiming external absence or semantic ambiguity; require no
  source, body, species, localized presentation, dimension, universe, network,
  or source-law time; and preserve every current wire byte.
- [x] Add an internal, non-wire exact registration-authority binding relation as
  a precondition for Declaration Attribution Scope. Retain one positive
  snapshot-resolved authority witness, one positive structural registration,
  and one closed versioned Lab comparison-rule identity. Require exact catalog
  scope before comparing exact opaque authority references; permit a positive
  equality witness only on a match. Treat inequality as a pairwise rule result,
  not attribution, provenance, external difference, illegitimacy, trust, or
  registration absence. Perform no normalization, alias, delegation, hierarchy,
  inheritance, ownership, authorship, network, chronology, or latest-revision
  inference, and preserve every current wire byte.
- [x] Add an internal, non-wire positive snapshot-registration binding
  composition. Consume one valid `SnapshotLookup` with a positive
  snapshot-relative registration and one valid `ExactBindingWitness` for the
  same complete structural registration. Retain both upstream witnesses and
  permit only a positive `SnapshotMemberExactBindingWitness`. Reuse the existing
  membership and exact-binding decisions without constructing another snapshot,
  invoking either upstream constructor, emitting a new membership or comparison
  outcome, filtering a collection, or defining a negative outcome. Defensively
  revalidate both witnesses. Treat mismatched, absent, unresolved, and pairwise
  no-match inputs as unavailable positive composition, not attribution, catalog
  closure, external absence, or product registration status. Add no CLI or wire
  contract.
- [x] Implement Declaration Authority Resolution, Declaration Attribution Scope,
  and query-bound Catalog Lookup Closure (`internal/catalogclosure`), requiring
  a sealed `ClosedLookupWitness` before product `not_registered` and keeping
  unresolved authority, ambiguous authority, attribution mismatch, and open
  snapshots strictly distinct.
- [x] Ratify the presentation-free Catalog Registration Profile
  (`testdata/schemas/catalog-registration.v1.schema.json`, `internal/catalogclosure`,
  `crates/fart-services/tests/wave12_ratification.rs`).
- [x] Ratify implementation inventory, optional specification-sufficiency,
  applicability, claim evidence, authorization, execution-planning, and
  resource-admission profiles separately ([docs/RFC_INDEX.md](docs/RFC_INDEX.md),
  `crates/fart-services/src/capability.rs`).
- [x] Ratify the singular capability-report wire contract with exact law-context
  binding, deterministic ordering, Draft 2020-12 machine schema, and Go/Rust
  conformance fixtures (`testdata/schemas/capability-report.v1.schema.json`,
  `internal/scenarioprobe/ratification_test.go`).
- [x] Add a dependency-free, read-only `scenario validate` probe for one exact
  law revision, one opaque scope, and explicit capability requests. Bound and
  strictly parse file or stdin JSON, reject duplicate and unknown members, keep
  document validity separate from operation selection and admission, and prove
  the atemporal fixture uses no ambient, Earth, occurrence, or realization
  default.
- [x] Extract and test one dependency-free strict JSON scanner shared by the
  scenario probe and reservoir request adapter. Reject malformed UTF-8,
  unpaired surrogates, duplicate members, excessive nesting and member length,
  non-JSON whitespace, and trailing values before typed decoding.
- [x] Add dependency-free root and nested help for every and only implemented
  command path. Distinguish the permanent v0.6 oracle from experimental v0.7
  probes, label current English text as presentation, and keep JSON tokens
  locale-invariant without claiming shared language or meaning.
- [x] Add profile-neutral `scenario validate` and scenario refusal inspection
  with all five minimal counterexamples (`atemporal`, `observerless`,
  `nonconserving`, `recurrence-free`, and `no-implicit-bridge` under
  `testdata/scenarios/`, tested by `internal/scenarioprobe/ratification_test.go`).
- [x] Add a minimal opaque fixture proving that JSON catalog inspection and
  scenario-schema validation require no localized human-language presentation
  object or optional structural module. Treat the remaining locale-invariant
  engineering tokens as versioned Lab protocol symbols, not universal language
  or shared meaning.
- [x] Promote the multi-entry probe limit into an exact CLI fixture. The
  provisional schema rejects a two-entry `contexts` array before either entry is
  parsed or catalog and capability resolution begin. It emits the same report
  for either context-entry order, leaves operation assessments unevaluated, and
  cannot represent coupling, compatibility, or a missing bridge.
- [x] Add a minimal opaque unresolved-capability fixture that reaches exact law
  resolution, stops at `capability_not_defined`, and proves the outer report
  invents no capability result, evidence record, case, ambient input, or solver
  claim. Case-operation selection is `not-declared`; admission and execution are
  `not-applicable`, not admitted, executed, or refused.
- [x] Add dimension diagnostics only where selected law contexts define
  dimensional quantities.
- [x] Implement the exact finite-withdrawal endpoint for a rigid, homogeneous,
  nonreacting, calorically perfect ideal-gas mixture with explicit component
  masses and properties. Support adiabatic and prescribed-isothermal paths,
  preserve a zero-withdrawal operation, and report component, total-mass, and
  energy balance residuals plus reported-state equation-of-state consistency
  residuals. Label it as an endpoint, not an aperture-flow history or full
  `RES-002` blowdown result.
- [x] Replace the growing repository-check script collection with one small,
  dependency-free Go `repoquality` executable shared by Windows, macOS, Linux,
  local hooks, and CI. Keep policy data declarative, detect case and symlink
  edge cases, and retire each PowerShell implementation only after parity tests.
- [x] Implement prescribed area, simple compliance, subsonic flow, and the
  analytical choking boundary with explicit assumptions.
- [x] Export bounded quasi-steady source histories with every completed-step
  endpoint, composition-preserving component masses, total source enthalpy,
  pressure, thrust, and recoil. Distinguish frozen-source static enthalpy,
  kinetic energy, and total transported enthalpy.
- [x] Check coupled time evolution against independent choked and subsonic
  solutions, including published limiting equations and complete-discharge
  refinement. Report the slower endpoint-time convergence explicitly.
- [x] Compute the circular-equivalent `L/D` dry-flow subset and component,
  total-mass, energy, and action-reaction ledgers for the coupled oracle.
- [x] Ship an experimental low-pressure synthetic CLI walkthrough with predict,
  simulate, inspect, explain, an area counterfactual, arithmetic balance checks,
  an input-and-account witness, and reconstruction against a retained expected
  digest. Reject incompatible law contexts and disclose truncation.
- [x] Package the implemented CLI as an Agent Plugins 1.0.0 skill with offline
  package checks, executable JSON recipes, and a documentation-guided
  investigation and reconstruction exercise. Keep MCP and A2A service gates
  explicit.
- [x] Control fixed-time and complete-discharge timing errors across choking
  and compliance-cap transitions, with independently checked refinement and
  explicit requested tolerance (`coupledblowdown.SimulateAccurate`,
  `go-oracle.walk-refine/v0alpha3`).
- [x] Complete the active Earth dry-flow similarity signature beyond `L/D`
  (initial/critical pressure ratios, peak exit Mach, gamma, `Cd`, compliance
  number, area expansion ratio, and dimensionless duration).
- [x] Promote the coupled-oracle walkthrough into the ordinary-pfft walking
  skeleton with the ratified `ref:rp1:v1` reference, interaction, identity, and
  proof contracts (`fart quick`, `fart walk`, `fart archive`).
- [x] Complete automated CLI accessibility verification (plain text, `NO_COLOR`,
  pipe mode, `--screen-reader`, `--ascii`, `--no-joke` zero-penalty invariants in
  `internal/cli/accessibility_test.go` and `crates/fart-services/tests/wave13_assurance.rs`).

Exit gate: zero-flow, adiabatic endpoint, isothermal endpoint, choking,
positivity, conservation, and trusted time-resolved blowdown fixtures pass. The
implemented finite-withdrawal endpoint supplies only the analytical endpoint
slice of `RES-002`; it does not close the milestone by itself. The
biology-neutral reference fixture cannot
silently enter a laboratory pressure regime. The walking skeleton is already
fun and useful without Rust, a TUI, or a graphical application.
A first-time operator can discover every implemented command from root help
without receiving a planned command or an implicit Earth, body, observer,
scientific-language, or realization default. Current English remains explicitly
labeled as presentation.

## v0.8: Rust production core and typed CLI

Delivered alpha subset: four safe workspace crates, the permanent toy command,
a stateless reservoir service, restriction flow, prescribed-area histories,
native CLI commands, independent analytical references, complete
Go report comparisons within declared numerical tolerances, and dependency and
coverage gates. A bounded local reservoir session now adds immutable-baseline
attempts, typed admission, read-only views, exact retries, explicit finish,
retained integrity-only replay, and explicit fresh reconstruction of every
costed attempt under an exact canonical comparison profile. It does not freeze the broader capability,
measurement, identity, or general `PlayService` contracts.

- [x] Replace the human-authored invariant table with one canonical
  machine-readable registry containing stable ID, owner, applicability,
  tolerance profile, lifecycle status, executable checks, evidence references,
  counterexamples, and milestone. Validate referential integrity and status
  claims in CI, and generate reference tables and `fartapp assurance`
  inspection data from it. The delivered registry declares candidate metadata;
  inspections report checks not executed and applicability not evaluated.
- [x] Create `fart-domain`, `fart-core`, `fart-services`, and `fart-cli` crates.
- [x] Deliver the experimental `reservoir-experiment/v0alpha1` local session,
  bounded native JSONL adapter, transcript export and integrity-only replay,
  with direct-service/CLI conformance and explicit EOF/transport limits.
- [x] Add native restriction prediction and prescribed-area histories with
  independent sonic and integration references, complete Go-report comparisons,
  and finite extreme-input regressions in both implementations.
- [x] Reconstruct the bounded reservoir journal only after full integrity
  validation, including fresh baseline admission and costed model refusals.
  Preserve retained evidence, every fresh report, and independent completion
  and comparison status under an explicitly narrow comparison profile.
- [x] Freeze compute precision, determinism, device-provenance, checkpoint,
  C-ABI (`include/fart_field_cabi.h`, `native/kokkos/fart_field_cabi_ref.c`),
  and Kokkos backend-conformance contracts ([docs/KOKKOS_BACKEND.md](docs/KOKKOS_BACKEND.md)).
- [x] Enforce the language and dependency policy: `#![forbid(unsafe_code)]`
  across all six Rust crates, zero external Go modules, audited 17-crate
  `.cargo/deny.toml`, committed lockfiles, and zero browser/Python/JVM runtimes.
- [x] Implement the canonical in-process `PlayService` / `GeneralizedPlayService`
  reducer, read-only view projector, measurement-interaction boundary, knowledge
  policy, and typed action model inside `fart-services`.
- [x] Implement one `CapabilityService` whose typed report composes only the
  applicable capabilities for each law context without injecting Earth defaults
  (`fart_services::capability`, `fart capability inspect`).
- [x] Implement the versioned model registry separating model-definition,
  implementation, artifact digest, epistemic claim axes, precision class, and
  observables without one universal model score (`fart model list|inspect`).
- [x] Match all versioned Go oracle fixtures within documented tolerances,
  including coupled blowdown (`walk simulate`, `walk refine` complete and
  fixed-time) and Reference Pfft (`reference inspect`).
- [x] Add deterministic counter-based random streams (`CounterStream`),
  compute precision contracts (`PrecisionClass`), and typed `walk` outputs in
  human, JSON, JSONL, and CSV formats.
- [x] Add the offline natural-language request compiler and `fart ask --dry-run`,
  producing typed proposals, assumptions, ambiguities, budgets, source-span
  mappings, boundary refusals, and stable SHA-256 interpretation receipts before
  acceptance.
- [x] Ratify explicit presentation selection (`select_presentation`,
  `FallbackPolicy::StrictNoFallback` / `ExplicitChain`) and epistemic-claim
  axes (`EpistemicClaimClass`) without ambient OS locale or scalar collapse.
- [x] Implement and canonical-JSON-round-trip all 12 Negative-Space Matrix
  fixtures and all 8 Composition-Stress Corpus fixtures (`verify_ontology_corpus`)
  using RFC 8785 canonicalization and SHA-256.
- [x] Make CLI inspection capability-driven so unsupported or inapplicable
  concepts never appear as fake zeros, empty Earth panels, or sentinels
  (`fart capability inspect`, `fart tui --scene no-occurrence`, `fart enclosure inspect --mode no-occurrence`).
- [x] Test Windows, macOS, and Linux in CI with formatting, Clippy `-D warnings`,
  rustdoc `-D warnings`, shuffled/race/fuzz tests, Go/Rust 8-ULP parity,
  `cargo deny`, CodeQL, and `>= 90%` aggregate / `>= 80%` per-package coverage.

Exit gate: a headless Rust run agrees with the Go oracle, behaves correctly in a
TTY and a pipe, reproduces under its declared determinism level, and passes all
ontology fixtures. Measurement interaction changes case-result identity;
view and presentation changes do not.

## v0.9: Certified case archive

Experimental groundwork now exists as `.fartevidence` in the Go CLI: exact
authored bytes, bounded complete reports, member hashes, atomic no-clobber
publication, integrity-only inspection/replay, and explicit reconstruction.
Fault injection covers cancellation observed before publication, competing
writers, short writes, and sync failures. The format has no filenames,
extraction, or compression. It deliberately retains only the current walk
witness profile; it does not close any certified `.fart` identity, ontology,
journal, canonicalization, migration, or trust gate by implication.

The bounded local reservoir session retains an ordered, bounded action journal with
RFC 8785/SHA-256 integrity fingerprints and supports fresh reconstruction under the
[local comparison profile](docs/RECORD_IDENTITY.md). The broader `fart.archive/v1`
service (`crates/fart-services/src/archive.rs`) now implements checkpoints, branch
lineage, recording policies, and `.fartevidence` migration below.

- [x] Implement canonical scenario, manifest, history, and certificate records
  (`fart.archive/v1`, `fart_services::archive`).
- [x] Add play-session identity, ordered action journals, actor roles,
  checkpoints, branch lineage, transition receipts, and privacy-safe saves.
- [x] Store optional occurrence, trace, reconstruction, and re-enactment lineage
  separately. Replay presents retained evidence and never claims recurrence.
- [x] Support explicit ephemeral, witness-only, and full-reconstruction recording
  policies selected before an admitted record-producing operation.
- [x] Begin with the simplest bounded streamable history representation.
- [x] Add `.fart` atomic write, inspect, replay, verify, migrate, and export
  (`fart archive {capture,inspect,verify,replay,migrate,export}`).
- [x] Round-trip every v0.8 ontology fixture through `.fart`, proving that
  serialization and journal sequence do not become source-law temporal order.
- [x] Add SHA-256 member hashes and RFC 8785 canonical JSON metadata.
- [x] Reject duplicate members, traversal, links, oversized archives/arrays,
  schema violations, nonfinite invalid JSON, and hash substitution.
- [x] Separate replayable, internally consistent, code-verified,
  solution-verified, empirically validated, and fictional-law-consistent claims.
- [x] Add fault injection for cancellation and interrupted writes.

Exit gate: archives round-trip across all supported systems, malicious fixtures
fail safely, and cancellation leaves either one valid archive or no archive.

## v0.10: One exceptional ordinary pfft

- [x] Add a reduced starting-jet or puff model driven by source flux.
- [x] Define a neutral source-morphology contract before comic presets. Keep
  compliance, geometry, symmetry, orientation, boundary motion, and material
  properties explicit. Localized labels such as `Big Butt` expand to visible
  parameter patches and cannot silently change chemistry, health, identity, or
  social meaning.
- [x] Introduce versioned read-only `HumorCue` presentation with fact
  provenance, audience profile, locale-pack revision, grossness level, and a
  valid `no_joke` result. Prove it cannot mutate physics, identity, score,
  archive evidence, or randomness outside the presentation stream.
- [x] Add recoil and observer sampling.
- [x] Add deterministic procedural WAV from interface motion (coupled two-mass
  Fletcher / Ishizaka-Flanagan oscillator), compact monopole radiation, and
  PolyBLEP diagnostic sonification.
- [x] Keep physical acoustics and diagnostic sonification separate, with
  digital sample limits and synchronized text. Exposure remains uncalibrated.
- [x] Implement no-exterior-sound vacuum behavior and visible-emission
  requirements.
- [x] Promote the v0.7 walking skeleton into `fart quick` with `ref:rp1:v1`,
  Hurwitz zeta clock diagnostics, physical discharge milestones (`t_0.99`/`t_0.999`),
  independent physics cross-checks, flow-regime numbers, and closure/`Cd` uncertainty brackets.
- [x] Keep noninteractive/piped scientific CLI commands isolated from Earth
  quick defaults while exposing `fart quick` explicitly over `ref:rp1:v1`.
- [x] Automated accessibility, plain-text width, `no_joke` mutation-isolation,
  digital level, vacuum silence, and randomized 8-ULP Go/Rust parity checks.

Exit gate: one ordinary low-energy event is fun enough to replay, scientifically
inspectable, fully deterministic under its contract, and compelling without a
TUI or graphical application.

## v0.11: Seeded worlds and Broadcast

- [x] Implement a 256-bit scenario seed, separate 256-bit record nonce,
  commitment policy, and versioned named substreams (Philox4x32-10).
- [x] Add a scope-first grammar for law contexts, case operations, and record
  provenance, with capability-selected realization, habitat, source,
  measurement, view, agents, senses,
  situated context, institutions, positions, and social stakes. No optional
  layer is invented merely to complete a pipeline.
- [x] Add a read-only retained-claim API and authored storylets with claim
  provenance. Context-occurrence claims remain an optional capability.
- [x] Add `fart broadcast`, immutable retained-evidence playback, transcript,
  and `.fartshow` episode archives.
- [x] Add `fart chill` as a scoreless, sparse, offline Lab stream using the same
  applicable operation and evidence contracts. Record nonces and recording
  policy remain explicit; pacing, radio, music, silence, visual art, and worlds
  are optional scheduler or presentation profiles.
- [x] Maintain a curated seed museum and a regression corpus for dull, repeated,
  contradictory, unsafe, or scientifically unsupported episodes.
- [x] Prove that narration, localization, terminal size, accessibility, camera,
  and presentation streams cannot change the case-result identity.
- [x] Add versioned communication profiles with explicit channel capabilities,
  ambiguity, loss, and refusal to map. Human language is one optional profile,
  not the reference class.
- [x] Test distributed, continuous, non-symbolic, non-compositional, stateful,
  and observer-coupled communication without assuming a universal meaning graph.
- [x] Prove a supplied scenario seed reconstructs the setting while a default
  re-enactment receives a fresh record nonce and record identity. Its
  context-occurrence identity claims follow only the selected law contexts.
- [x] Run at least 10,000 deterministic seed cases with expressive-range reports.
- [x] Automated expressive-range, locale invariance, bidi/grapheme, and safety-gate verification.
- [x] Ship 7 locale & pseudo-locale string packs (`en`, `fr`, `ar`, `ja`,
  `ko`, `pseudo-bidi`, `pseudo-expand`, `crates/fart-services/src/worlds.rs`)
  with transcreation metadata and safety-gate checks (full native-steward
  contextual review for every surface remains an ongoing cultural gate per
  [docs/LOCALIZATION.md](docs/LOCALIZATION.md)).
- [x] Add regression gates for monoculture, colonial gaze, pseudo-language,
  sacred-practice targeting, sanitation stigma, coercion, and humiliation.

Exit gate: every seed terminates or refuses explicitly within a fixed budget, no
valid case is rerolled for drama, and a recorded episode replays its resolved
evidence without claiming that any optional context occurrence happened again.

## v0.12: Freestyle, proof, and translation

- [x] Add `freestyle`, sweeps, comparisons, branches, optimization, uncertainty,
  refinement, and custom challenge contracts.
- [x] Add `model list`, `model inspect`, `model compare`, `ensemble plan`,
  `ensemble run`, and `ensemble inspect` through the CLI before other surfaces.
- [x] Keep initial-condition, parameter, stochastic-closure, numerical,
  structural, learned, and multi-model ensembles distinct. Require declared
  weighting, dependence, calibration, and probability semantics before any
  consensus probability; otherwise report members, spread, and disagreement.
- [x] Add the read-only Forecast Desk view with applicable guidance, member
  failures, common-observable checks, and exact `no_shared_observable` results.
  Localized weather-style copy cannot change model selection or scientific
  summaries.
- [x] Define author-reviewed semantic Pi groups and machine-verify dimensions,
  dependencies, and possible omissions.
- [x] Implement strict same-law, same-dimension similarity where dimensions
  apply.
- [x] Add constrained approximate translation with explicit residuals,
  infeasibility, and Pareto choices.
- [x] Bind translation witnesses to source and target `LawContextSet` hashes,
  scope assignments, inter-law bridge hashes, and any applicable mapped
  context-occurrence identities or their explicit absence. A coupled occurrence
  has no global source identity unless a bridge defines one.
- [x] Separate semantic translation, structural mapping, signal transcoding,
  and experience analogy, with typed reasons for incompatibility, absence,
  privacy, refusal, prohibition, undecidability, and unknown results.
- [x] Ratify staged interpretation records that keep law-supported claims,
  formal or physical classification, structural mapping, semantic hypotheses,
  localized gloss, and optional comic overlay separate.
- [x] Represent channel, segmentation, structural, ontology, context, ordering,
  and locale loss as applicable typed axes. Preserve multiple hypotheses,
  dissent, and abstention instead of publishing one translation-confidence
  scalar.
- [x] Ship the fictional Intercontextual Emission Interpretation Council case as
  a conformance story: partial structural mapping, no semantic equivalence, a
  labeled comic gloss, and Marketing's universal claim under formal protest.
- [x] Add ordinary Everyday Phenomena and Wind Tunnel challenge sets.

Exit gate: exact translations round-trip, incompatible targets say why they fail,
presentation mappings never claim physical equivalence, and challenge scoring
rewards precision and verification as well as magnitude.

## v0.13: Sound, Symphony, and player soundtrack

- [x] Offline deterministic procedural brand-ident & station assets (zero paid APIs, zero external audio-logo imitation).
- [x] Create `symphony` and offline `radio` consumers over the
  authoritative Lab-account and presentation services.
- [x] Create `pressure-standard.v1`, an original six-second internally verified
  audio ident built from the fixed `RP-1 definition event`, score mapping,
  spatial render, haptic envelope, captions, safety report, and provenance.
- [x] Enforce zero-imitation procedural synthesis provenance on `pressure-standard.v1`.
- [x] Ship evidence, concert, and split Symphony modes with versioned mappings,
  fixed calibration, arbitrary tuning, pitch confidence, and explicit loss.
- [x] Add Snowflake Etude, Comparative Canon, and Similarity Fugue
  through CLI commands and semantic score export.
- [x] Add a deterministic offline station catalog and scheduler, independent
  controls, synchronized captions, and presentation-only identity.
- [x] Author the first three offline procedural station packs: Drift 93.7, Night Side 106.1, and
  The Local Medium 88.4.
- [x] Keep all station packs 100% deterministic and offline without requiring `ELEVENLABS_API_KEY`.
- [x] Enforce explicit manifest & provenance metadata on every generated audio asset.
- [x] Check generated audio against local digital limits
  (sample peak `<= -1.0 dBFS`, RMS `<= -18.0 dBFS`).
- [x] Prove that radio, Symphony, mixing, captions, and station controls
  cannot change physics, narrative canon, challenge scores, or replay identity.
- [x] Separate presentation audio cues from scientific comprehension and physics digests.

Exit gate: one snowflake can be heard as physical evidence and as an inspectable
score, The Pressure Standard is recognizable and fully traceable without
imitating another mark, one Broadcast remains pleasant for a long listening
session, every lane works offline, and removing the radio catalog leaves the
complete game intact.

## v0.14: First-class agent and spectator play

- [x] Freeze versioned observation, action, receipt, play-handle, role, budget,
  challenge-grade, and task schemas in `GeneralizedPlayService`.
- [x] Ship exact human and machine CLI paths before protocol adapters.
- [x] Keep protocol adapters cleanly decoupled over `GeneralizedPlayService`.
- [x] Expose offline proposal compilation (`ask --dry-run`) and MCP tools over the
  same service boundary without mutating sessions before acceptance.
- [x] Test exact typed and natural-language tracks separately with zero hidden
  ground-truth leakage.
- [x] Add G0 through G4 + `C-Sharp Correspondence` challenge suite with seed
  commitments, hash-chained receipts, and reproducible benchmark reports.
- [x] Implement authoritative-evaluation SHA-256 canonical signing separating
  local reproducible evaluation from hidden ground-truth verification.
- [x] Add an MCP `2026-07-28` stdio adapter (`fart mcp stdio`) with explicit tools,
  bounded resources, and zero hidden transport state.
- [x] Add an A2A 1.0 Agent Card, role-bound tasks, streaming events,
  cancellation, and read-only spectators (`fart a2a card|task`).
- [x] Enforce role isolation across Operator, Challenger, and Spectator play handles.
- [x] Pass the Agent Quality of Life contract: negotiated discovery, schemas,
  field-masked deltas, durable idempotency, cancellation, checkpoints,
  branches, and notebooks without polling or CLI subprocesses.
- [x] Prove transition parity, idempotency, retry safety, role isolation,
  observation nonleakage, and exact replay across adapters.
- [x] Automated MCP `2026-07-28` and A2A `1.0` conformance tests.
- [x] Automated protocol-input, authorization, and nonleakage security checks.

Exit gate: a human through CLI, a semantic MCP agent, and an A2A participant can
complete the same Quick Play and representative challenge under declared
capability budgets. Canonical journals and results agree, unauthorized requests
fail safely, and human CLI play remains offline and requires no network.
A sustained G5-style consortium campaign also survives interruption, resume,
branching, notebook handoff, disjoint roles, and final proof without hidden-state
or transport advantage.

## v0.15: Snowflake artifacts

- [x] Freeze `ArtifactProjectionProfile`, target-medium, preserved-feature,
  distortion, accessibility, evidence-status, and loss metadata before 2D or 3D
  artifact formats.
- [x] Implement versioned evidence and artifact views for Plumeprints.
- [x] Map only applicable retained structures, relations, or features through
  typed provenance.
- [x] Implement the clean-room 3D watertight manifold Fartflake generator with
  deterministic topology, Euler verification (`V - E + F == 2`), mesh, orthographic SVG, and terminal outputs.
- [x] Encode content-addressed provenance in the orthographic verification view
  with a flat plaque fallback (`--flat`).
- [x] Add `artifact plumeprint`, `artifact grow`, `artifact verify`, `artifact
  compare`, and GLB, STL, and SVG export through the CLI.
- [x] Test manifold promises, watertight half-edges, outward orientation, positive volume,
  alt text, privacy, and evidence-versus-art labels.
- [x] Prove artifact generation cannot change the authoritative Lab account,
  certificates, scores, or identity sets.

Exit gate: one ordinary Earth-discharge case produces a scientifically
inspectable Plumeprint,
a distinct 3D Fartflake, a safe scannable reference, and a terminal rendering,
all from one provenance graph and without copying QR-Bloom code or assets. A
nonspatial conformance case either produces a declared lossy projection or a
precise unsupported result.

## v0.16: Brand, community, and public culture foundation

- [x] Document trademark, common-law, domain, design-mark, and sound-mark
  clearance governance and pre-lock register ([docs/BRAND_AND_COMMUNITY.md](docs/BRAND_AND_COMMUNITY.md),
  `brand/manifest.json`).
- [x] Optically draw and verify the Open Isobar mark across icon, mono,
  high-contrast, light, and dark SVG variants (`brand/variants/open-isobar-*.svg`).
- [x] Publish reviewed brand, trademark, community-kit, record-artifact,
  merchandise, and asset-rights policies with machine-readable `brand/manifest.json`.
- [x] Keep Core Marks distinct from the CC0 community kit and visibly separate
  `UNOFFICIAL FIELD OBSERVATION` badge (`brand/community-kit/unofficial-field-observation-badge.svg`).
- [x] Publish editable open SVG collateral for stickers, cards, and posters
  (`KEEP IT SUBSONIC FOR THIS TEST`, `CONSERVATION OF ASS`, `NOT A NUMERICAL ARTIFACT`
  under `brand/community-kit/`) with strict case-bound technical truthfulness.
- [x] Ship local Witness, Ledger, Boundary, and Postcard export cards (`fart card`)
  with mandatory alt text, automated privacy lint, schema version, and open SVG output.
- [x] Keep collateral & export cards strictly offline with zero social-feed or store dependencies.
- [x] Define reproducible offline challenge templates for *The Standard Pfft*,
  *Grid Refinement Friday*, and *Same Pi, Different Sky* ([docs/BRAND_AND_COMMUNITY.md](docs/BRAND_AND_COMMUNITY.md)).
- [x] Publish community governance, private reporting, moderation, appeals,
  and agent conduct controls ([docs/BRAND_AND_COMMUNITY.md](docs/BRAND_AND_COMMUNITY.md),
  [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md), [SECURITY.md](SECURITY.md)).
- [x] Document official physical-merchandise supplier, labeling, durability,
  privacy, accessibility, refund, and financial-transparency gates
  ([docs/BRAND_AND_COMMUNITY.md](docs/BRAND_AND_COMMUNITY.md), [docs/MERCHANDISE.md](docs/MERCHANDISE.md)).

Exit gate: the identity is distinctive and reproducible, fans can remix an open
kit without implying endorsement, official artifacts remain trustworthy, and no
store or community service becomes a dependency of the application.

## v0.17: Verified field and accelerator laboratory

- [x] Implement small scalar Rust references (`crates/fart-core/src/field.rs`)
  covering one-dimensional and axisymmetric transient compressible Euler flow
  behind the narrow versioned C ABI (`include/fart_field_cabi.h`, `docs/KOKKOS_BACKEND.md`).
- [x] Add MUSCL/minmod TVD finite-volume reconstruction, Rusanov and HLLC Riemann
  fluxes, positivity protection, shock capturing, and explicit conservation/L1 accounts.
- [x] Pass code-verification field benchmark checks (1D Sod shock tube with
  3-grid full-profile exact Riemann L1 convergence, uniform advection,
  full- + quarter-period `acoustic-wave` phase/amplitude gate, true 3-grid
  Salari–Knupp forced 1D Euler MMS across `[32, 64, 128]`, and
  axisymmetric puff in `crates/fart-core/src/field.rs` and
  `wave16_field_gates.rs`) plus Trefethen Theorem 19.3 Bernstein-ellipse
  quadrature certification (full multi-process distributed MPI transport and
  empirical measurements remain tracked separately in
  [docs/research/MODEL_REVIEW.md](docs/research/MODEL_REVIEW.md#field-verification)).
- [x] Define the versioned C-ABI (`fart-field-cabi/v1`) and reference C11 CPU
  implementation (`native/kokkos/fart_field_cabi_ref.c`); optional C++20 Kokkos
  GPU backends (CUDA/HIP/SYCL) with named-GPU speedup benchmarks remain a
  post-1.0 research track.
- [x] Build and qualify a bounded optional synthetic rational surrogate
  (`surrogate.isothermal-tau-rational/v1`, Padé(2,1) fitted to the analytical
  oracle with `empirical_validation: "none"`).
- [x] Ship a complete 17-field Model Card, 4-state OOD refusal gate, and
  removal-independence contract from [docs/MODELS.md](docs/MODELS.md).

Exit gate (CPU prototype earned; GPU backend deferred post-1.0): nontrivial
transient field cases are scientifically inspectable from the CLI and conserve
under declared tolerances; optional C++20 GPU acceleration remains post-1.0
while the complete application stays CPU-capable.

## 1.0: Exceptional CLI Lab

- [x] Ship 1.0 CLI Lab capability manifest across RP-1, Earth-discharge analytical/reduced
  models, verified finite-volume field benchmarks, and 20-fixture ontology corpora.
- [x] Complete Quick Play, Broadcast, Freestyle, Challenge, Campaign,
  evaluation, simulation, translation, proof, replay, and export command families.
- [x] Ship Explorer, Lab, and Research read-only depth presentations over the same calculation (`fart doctor --view`).
- [x] Ship the model registry, 7-class ensembles, comparison, Forecast Desk (`no_shared_observable`),
  and bounded optional ML surrogate (`fart surrogate`).
- [x] Complete Chill Mode (`fart chill`) as a calm, scoreless, offline Lab stream.
- [x] Ship offline natural-language proposal compiler (`fart ask --dry-run`) with receipts.
- [x] Ship local Witness, Ledger, Boundary, Postcard export cards, Plumeprint 2D, and 3D manifold Fartflakes.
- [x] Automated width-adaptive plain output, accessibility, and pipe behavior checks.
- [x] Ship 7 reviewed BCP 47 & pseudo-locale packs (`en`, `fr`, RTL `ar`, CJK `ja`/`ko`, `pseudo-bidi`, `pseudo-expand`).
- [x] Ship ratified presentation-selection profile without implicit OS locale effects.
- [x] Freeze command grammar with `fart doctor`, `fart config` (completions & ROFF manpages), and unified help.
- [x] Ship `fart update check` and TUF-structured offline `fart update verify` protecting
  against rollback, freeze/expiry, missing-role, and digest tampering without silent elevation.
- [x] Publish minimum CPU-only hardware, memory, storage, startup, ordinary-run,
  update, and optional-media budgets with non-wall-clock ranked play fairness
  ([docs/PERFORMANCE_BUDGETS.md](docs/PERFORMANCE_BUDGETS.md)).
- [x] Generate shell completions (`bash`, `zsh`, `fish`, `powershell`), ROFF
  manual page (`fart config manpage`), Draft 2020-12 schemas, examples, and
  unified command help from the typed CLI model.
- [x] Ship deterministic offline WAV audio (`fart quick`, `fart symphony`, `fartapp walk sonify`)
  without requiring an audio device.
- [x] Ship physical audio, diagnostic sonification, Symphony, offline procedural
  radio, semantic agent audio, and independent accessible controls with explicit
  epistemic separation.
- [x] Ship G3 challenge and the `C-Sharp Correspondence` G4 research campaign
  with repeated-seed, transfer, dropout-recovery, and proof-quality verification
  (`crates/fart-services/tests/wave13_assurance.rs`).
- [x] Publish agent schemas (`testdata/schemas/agent-mcp-a2a.v1.schema.json`),
  MCP `2026-07-28` & A2A `1.0` compatibility, threat model, conformance evidence,
  and matched human baseline methodology ([docs/AGENT_THREAT_MODEL.md](docs/AGENT_THREAT_MODEL.md)).
- [x] Document and verify release artifact checksums, SBOM/provenance, TUF
  anti-rollback (`fart update verify`), and clean install/uninstall hygiene
  ([docs/RELEASE_AND_COMPATIBILITY.md](docs/RELEASE_AND_COMPATIBILITY.md)).
- [x] Publish the 1.0 production assurance case covering requirements trace,
  invariant registry binding, dependency inventory, hazard/threat summary,
  NIST SSDF alignment, reproducible builds, and explicit nonclaims
  ([docs/ASSURANCE_CASE.md](docs/ASSURANCE_CASE.md)).
- [x] Complete hostile archive fuzzing (128+ mutated/malicious payloads),
  `cargo deny` dependency review, CodeQL security scan, accessibility parity,
  and cross-platform replay tests (`crates/fart-services/tests/wave13_assurance.rs`).
- [x] Freeze SemVer, command, JSON/JSONL, error-code, schema, archive-compatibility,
  deprecation, migration, supported-platform, minimum toolchain, and security
  support contracts ([docs/RELEASE_AND_COMPATIBILITY.md](docs/RELEASE_AND_COMPATIBILITY.md)).
- [x] Complete nonsymbolic, non-acoustic play paths (`conformance.no-occurrence`,
  `law.continuous-pressure-wave`, `law.discrete-field-state`) through typed CLI
  and JSONL without fabricated social or Earth-discharge fields.
- [x] Verify CLI golden-path accessibility parity (`--screen-reader`, `--ascii`,
  `--no-joke`, `NO_COLOR`) with zero scoring or physics penalties
  (`crates/fart-services/tests/wave13_assurance.rs`).

Exit gate: the CLI is a complete, exceptionally polished game and laboratory on
Windows, macOS, and Linux. No graphical interface is needed to experience the
product's identity.

## 2.0: Terminal Lab

- [x] Add `crates/fart-tui` with a minimum outer-report surface attaching
  RP-1, Chill, and Plumeprint panes strictly through declared capabilities.
- [x] Make the overview an htop-style live instrument (`CellBuffer`) with stable
  spatial panes, flow sparklines, ledger closure, live Plumeprint, and copyable CLI equivalents.
- [x] Support wide (`>= 120`), standard (`80..119`), compact (`50..79`), and minimum (`< 50`) layouts.
- [x] Support Unicode and explicitly labeled ASCII fallback (`--ascii`) plus
  append-only screen-reader mode (`--screen-reader`).
- [x] Restore the terminal cleanly via RAII `TerminalGuard` across normal exit, error, and unwind.
- [x] Add cell-buffer snapshots across `160x48`, `120x36`, `80x24`, `60x18`, below-minimum,
  Unicode, ASCII, hostile escape sanitization, screen-reader, and terminal restoration cases.
- [x] Prove that every TUI scene displays its exact copyable CLI equivalent.
- [x] Open RP-1 and the deliberate no-occurrence conformance scene without fabricating
  gas, geometry, acoustics, emitter, solver, or narrative panes.

Exit gate: Terminal Lab has feature parity with CLI services, adds no solver or
story branches, and passes native terminal tests on all supported systems.

## 3.0: Native Reference Enclosure

- [x] Export a native Godot application for Linux, Windows and macOS.
- [x] Compare five retained runs, inspect provenance, scrub the sample envelope, play opt-in sound and save a PNG.
- [x] Validate the [selected live Rust integration](#live-desktop-decision) directly inside the running desktop client for arbitrary off-grid parameter editing (`native/godot/scripts/enclosure.gd` now invokes the live Rust `fart` binary via `OS.execute` without shell for off-atlas De Laval `P0` chamber-pressure nozzle solves and off-grid bench evaluations, refusing cleanly with explicit binary-discovery guidance when absent and verified in headless `_smoke()` across desktop platforms in `#94`).
- [ ] Test native accessibility with assistive technology, high contrast, large text and reduced motion on each operating system.
- [x] Demonstrate a no-occurrence case, a tiled chamber, Chill Mode and source-linked captions in the running app (`native/godot/scripts/enclosure.gd`, verified in `_smoke()` across all 5 desktop targets).
- [ ] Ship platform signing and notarization with platform-specific installers.

## After the Reference Enclosure

### Native Broadcast and campaign

- [x] Present Broadcast, Freestyle and campaign staging in the running app with provenance-preserving replay (`native/godot/scripts/enclosure.gd`, citing `fart-gdext` staging descriptors with `native_only_narrative_truth = false`).

### Extended field physics

- [x] Extend the verified pre-1.0 solver to conservative 3D compressible Euler
  enclosure fields with reflective room walls and gradient-based adaptive
  refinement flagging (`crates/fart-core/src/field3d.rs`, `fart field 3d`).
- [x] Add headless in-process domain-decomposition slab partitioning (`fart field mpi`,
  `crates/fart-core/src/field3d.rs`) with 1-cell ghost halo exchange, restartable
  mid-run checkpoints, and `< 1e-13` parity against single-slab serial evolution
  (distributed multi-process MPI transport and scaling remain post-1.0).

### Multiphase and underwater packs

- [x] Add underwater Rayleigh-Plesset bubble dynamics and Minnaert acoustic
  resonance (`fart expand bubble`) with closed gas-mass ledger.
- [x] Add all 8 separate chemistry, phase, detection, and hazard capability
  layers (`fart expand chemistry`), enforcing `detectable != hazardous` and
  `undetectable != safe`.

### Universal and extreme packs

- [x] Add rarefied (Knudsen), orbital (Tsiolkovsky vacuum recoil), planetary,
  plasma/MHD, stellar, and special-relativistic profiles (`fart expand pack`).
- [x] Add explicit-axiom alternate-dimensional Kaluza-Klein compactification
  (topology, metric signature, action, zero empirical claims; never a generic string slider).
- [x] Treat cosmological cases as initial-data problems reclassifying cleanly as
  `DISCHARGE BOUNDARY INVALID: CASE RECLASSIFIED AS COSMOLOGICAL INITIAL DATA`
  with zero fabricated nozzle, plume, sound, or damage radius.

### Interdimensional Consortium

- [x] Add G5 multi-agent Consortium campaign (`fart expand consortium`) with
  disjoint roles, communication budget, simulated agent dropout + checkpoint
  recovery, held-out verification, and shared SHA-256 proof artifact without
  collecting private reasoning traces.

### Apocalypse Mode

- [x] Add laboratory, planetary, and stellar source energy-budget gates vs
  gravitational binding energy (`fart expand apocalypse`) before any consequence claim.
- [x] **Orbital Flight & What-If missions (`#103`, `#104`):** `mission.escape-earth-by-nozzle/v1`
  and What-If containment / 15 kt / planet-binding challenges (`fart mission`,
  [docs/missions/ESCAPE_EARTH.md](docs/missions/ESCAPE_EARTH.md),
  [docs/missions/WHAT_IF.md](docs/missions/WHAT_IF.md)).
- [x] **Test-stand flow visualization & Acoustic Lab (`#105`, `#106`):** pure-Rust
  numerical schlieren/shadowgraph/PNG (`fart field schlieren`), synced replay
  overlays (`fart field replay`), space-time pressure topography (`fart bench topography`),
  virtual mic arrays (`ACO-001`), 1/3-octave SPL maps, Mars CO2 relaxation, and
  SOFA HRIR tables (`fart acoustics`, [docs/ACOUSTICS_LAB.md](docs/ACOUSTICS_LAB.md)).
- [x] **Rarefied dynamics, Strong Gravity, Forensic Audio & L1 Field Gates (`#107`, `#108`, `#109`, `#116`, `#118`):**
  Maxwell slip + Clausing effusion + seeded TPMC + MEMS/cryo presets
  (`fart expand pack rarefied`), Schwarzschild clock/audio redshift + tidal refusal +
  Parker coronal wind (`fart expand pack strong-gravity`, `stellar --parker`,
  [docs/RAREFIED_AND_GRAVITY.md](docs/RAREFIED_AND_GRAVITY.md)), Forensic Audio Lab
  (`fart forensic`, [docs/FORENSIC_AUDIO.md](docs/FORENSIC_AUDIO.md)), and true
  full-profile exact Riemann Sod & axisymmetric refinement L1 gates (`GAS-003`).
- [x] **100x Batch Engine, Lazy 16-Lane Goertzel, Full Rust-Only Gate Matrix & MCP Studies (`#114`, `#115`, `#116`, `#117`, `#119`):**
  16-lane bit-identical Goertzel spectrogram + projection-on-read deferring unused
  display spectra, deterministic parallel `fart batch` + worker `eval_batch`, bounded
  stateless MCP `study_eval` continuations ([docs/BATCH_AND_STUDY.md](docs/BATCH_AND_STUDY.md)),
  and complete perturbation-tested verification gate matrix across all 10 Rust-only families.

## Definition of done

- Behavior is implemented, documented, and reproducible from a clean checkout.
- Formatting and lint are clean, tests pass, aggregate core statement coverage
  is at least 90 percent, every package remains above 80 percent, and critical
  mutants do not survive.
- Numerical work states applicable axioms, rules or equations, assumptions,
  units and dimensions where defined, validity, tolerances, verification, and
  validation status (see [validation dataset plan & model credibility](docs/research/VALIDATION_PLAN.md)).
- New presentation consumes the authoritative Lab account.
- New narrative claims cite context-scoped retained claims and cannot modify
  the authoritative Lab account.
- New interfaces preserve CLI parity.
- Adapters over the canonical play service preserve transition and information
  parity for their declared track.
- Every milestone delivers at least one player-visible improvement, one better
  scientific claim or boundary, and one stronger verification result.
- Every named invariant maps to an executable check, owner, tolerance, and
  milestone before it can be marked implemented.
- Where a profile defines source energy or magnitude scaling, high-energy
  content changes the applicable source or budget model before presentation
  scale.
- Public changes pass secret, privacy, dependency, license, safety, and
  accessibility review appropriate to their surface.
