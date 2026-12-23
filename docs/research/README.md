# Research index

[Try a controlled experiment](VENT.md) to see how an extra sensor can distinguish equal discharge clocks.

Start with [What the model can predict](MODEL_REVIEW.md) for the equations, assumptions, independent clock, numerical corrections and a proposed validation experiment.
The [design bibliography](../RESEARCH.md) covers the wider research programme. A cited method may still be a proposal.

## Find a task

| I want to… | Start here | Status |
| --- | --- | --- |
| Analyze a local CSV and check an external dataset | [Data guide](DATA.md) | Streaming Rust command and a pinned Jena weather archive example |
| Design and record a character | [Designer](../DESIGNER.md) and [valve equations](VALVE_DESIGN.md) | Desktop, CLI, agent audio and film |
| Compare with anatomical evidence | [Human measurements and the volume discrepancy](ANATOMY.md) | Literature comparison and proposed validation |
| Solve for a missing input or reproduce a number | [Numerical methods](NUMERICAL_METHODS.md) | Rust CLI with independent quadrature example |
| Pick a mission or invent a game | [Mission route and Freestyle](MISSIONS.md) | Playable examples and proposed progression |
| Check the plot against the solver | [Can you trust the picture?](INSTRUMENT_DESIGN.md) | Reproduction and visual acceptance tests |
| Trace a model, uncertainty budget or source | [Result index](#trace-a-result) | Model-specific evidence and open questions |
| Evaluate Rust libraries, worksheets, calculator, multiverse, or propulsion | [Workbench](WORKBENCH.md) and [Handbook](../HANDBOOK.md) | Shipped offline in Rust (`fart bench`, `calc`, `data`, `profile`, `universe`, `propulsion`, `worker`) |

## Working studies

- [One experiment, three depths](WORKBENCH.md) plans Rust numerical tooling, independent offline analysis and scale qualification.

- [Inverse problem and likelihood](EXPERIMENT_DESIGN.md) derives the hidden vent experiment and tests an exact ambiguity in the solver.
- [Sound and sight](SOUND_AND_SIGHT.md) examines amplitude, timing and proposed listening experiments.
- [Play design](PLAY_DESIGN.md) proposes challenges and a way to evaluate learning and enjoyment separately.
- [Validation dataset plan & NASA-STD-7009B credibility](VALIDATION_PLAN.md) defines the empirical validation error equation, public dataset bounds, non-biological rig path, and eight-factor credibility self-assessment tables.
- [Flagship Escape-Earth mission](../missions/ESCAPE_EARTH.md) and [What-If mission series](../missions/WHAT_IF.md) teach cold-gas nozzle sizing, Tsiolkovsky staging limits, thin-wall hoop stress, expansion exergy, and relativistic binding budgets.
- [Flow visualization & Acoustic Measurement Lab](../ACOUSTICS_LAB.md) documents numerical schlieren, synced replays, pressure topography, virtual mic beamforming (`ACO-001`), Mars CO2 vibrational dispersion, and SOFA HRIR tables.
- [Rarefied Gas Dynamics & Strong-Gravity Scales](../RAREFIED_AND_GRAVITY.md) documents Maxwell slip, Clausing effusion, seeded MolFlow-style TPMC (`#107`), Schwarzschild redshift/tidal limits, and the Parker isothermal wind nozzle (`#108`).
- [Forensic Audio Lab](../FORENSIC_AUDIO.md) documents YIN $f_0(t)$ contour tracking, crackle detection, ABC posterior inference, dry-vs-wet comparison, identifiability bounds, and posterior predictive checks (`#109`).
- [Parallel Batch Engine, Lazy Spectrograms & MCP Study Continuation](../BATCH_AND_STUDY.md) documents bit-identical 16-lane Goertzel kernels, projection-on-read architecture, deterministic `std::thread::scope` batching (`fart batch`, `eval_batch`), and bounded stateless MCP `study_eval` continuations (`#115`, `#117`, `#119`).
- [Lab guide](../LAB.md) describes what ships, from the spectral estimator to the orbit and energy comparisons.

## Trace a result

| Question | Read | Inspect or reproduce |
| --- | --- | --- |
| How is an experiment defined? | [Gas and boundary conditions](MODEL_REVIEW.md#definition-and-assumptions), [reference units](../METROLOGY.md) | [Preset service](../../crates/fart-services/src/quick.rs) |
| When has 99% of the excess mass left? | [Independent clock](MODEL_REVIEW.md#independent-discharge-clock), [coupled equations](../BLOWDOWN_REFERENCE.md) | [Solver](../../crates/fart-core/src/blowdown.rs), [milestones](../../crates/fart-core/src/diagnostics.rs), [regressions](../../crates/fart-core/tests/wave5_physics.rs) |
| Why did the answer change after rc.3? | [Timing errors and solver budget](MODEL_REVIEW.md#numerical-findings) | [Numerical reproduction](MODEL_REVIEW.md#reproduction-and-validation) |
| Can one infer opening area from release time? | [Identifiability and uncertainty](MODEL_REVIEW.md#identifiability-and-physical-limits) | [Go reference](../../internal/coupledblowdown), [walk evidence](../WALK_EVIDENCE.md) |
| Does the displayed frequency equal the pitch? | [Oscillator and energy](MODEL_REVIEW.md#oscillator-and-energy) | [Synthesis](../../crates/fart-core/src/acoustics.rs), [audio design](../AUDIO.md) |
| Can a digital peak establish ear exposure? | [Pressure and playback](MODEL_REVIEW.md#pressure-and-playback) | [Report and sample extraction](../../scripts/prepare_desktop.py) |
| How much of the plume is calculated? | [Desktop projection](../NATIVE_ENCLOSURE.md), [field verification](MODEL_REVIEW.md#field-verification) | [Illustration](../../native/godot/scripts/chamber.gd), [separate field solver](../../crates/fart-core/src/field3d.rs) |
| What would count as experimental evidence? | [Validation experiment](MODEL_REVIEW.md#reproduction-and-validation) | [Verification plan](../VERIFICATION.md), [model scope](../SIMULATION.md), [assurance registry](../ASSURANCE.md) |

## Reading a comparison

For preset 3 the corrected 99% crossing is about **52.55 ms**. The model reaches its stopping condition at about **58.39 ms**. The audio clip lasts **80 ms**.
These are three clocks. The first measures depletion relative to equilibrium, the second describes the solver run, and the third counts rendered samples.
Use the first for a discharge milestone and the third to locate a waveform sample. Visual replay deliberately takes longer so the cursor is easy to follow.

A preset comparison changes several inputs together. For a causal test, vary one input while holding the closure, aperture law, other inputs and stopping rule fixed.
Report solver error separately from parameter uncertainty and measurement uncertainty. The project has no empirical biological calibration.
