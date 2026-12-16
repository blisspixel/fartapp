# One experiment, three depths

[Roadmap](../../ROADMAP.md#engineering-direction) · [Compute contract](../COMPUTE.md) · [Verification plan](../VERIFICATION.md)

This acceptance plan tracks the three-depth offline scientific workbench.
Waves 4–10 have now shipped the first Rust implementations of four-clock
Cholesky/QR/SVD identifiability (`fart bench fit`), declarative DAG worksheets
(`fart bench worksheet`), rational unit conversions & correlated GUM / roots /
LM fitting (`fart calc`), world/character profiles & 3-depth views (`fart profile`),
synthetic Mars/Lunar harmonic & channel field data analysis (`fart data harmonic|channels`),
and 1M-row laptop parallel streaming (`fart data scale`). Beyond-RAM spill
streaming (100 GiB under 2 GiB RAM), real NASA PDS archival ingest, live desktop
`egui` vs Godot parity, and independent human evaluations remain open.

## What changed when the puff got bigger?

Pin the default 100 mL chamber, then double both the volume and opening at fixed pressure and discharge coefficient. Both clocks read about 52.55 ms. Initial mass flow doubles. The instrument has received two identical times and would like a second opinion.

| View | What the person does | What the app reveals |
| --- | --- | --- |
| Explorer | Tap one large control to change the chamber, guess which finishes first, replay and swap sides. | An animated race, optional sound, visual finish markers and a spoken or text hint. A tie opens the flow meter. No reading, arithmetic, timer pressure or hearing required to play. |
| Lab | Unlink the controls, change one variable, pin, scrub and compare. | Labeled axes, units, linked plots, a sample table and a short explanation of why the curves differ. |
| Research | Reproduce the run, inspect the model, vary assumptions and challenge the fit. | Raw samples, equations, boundary conditions, solver revision, tolerances, convergence, conservation residuals, parameter covariance, identifiable combinations and exportable commands. |

Switch views without rerunning, losing a selection or changing the evidence digest. Test a round trip through all three views while paused on one sample. Changing a physical assumption creates a new linked run. Label illustrations, interpolation and sonification. Preserve the original observations even when the display is downsampled. A five-year-old's voluntary replay and an analyst's successful reproduction answer different questions. Test both with appropriate participants.

## What the Rust engine owns

Expose the same typed operations to an offline CLI, the terminal and any graphical client. A run records input hashes, units, time base, coordinate frame where relevant, missing values, transforms, model revision, numerical settings, random streams and execution backend. A result carries validity limits and a link to the evidence for each claim. Keep the graph of operations exportable as data. Replaying an untrusted case must never execute embedded code.

Build the first analysis around the [four-clock inverse problem](EXPERIMENT_DESIGN.md). In the shared-coefficient model, fit log times with their covariance. If the covariance is positive definite, whiten by triangular solves with its Cholesky factor. Use pivoted QR for the linearized least-squares step and singular values of the scaled, whitened Jacobian to diagnose rank. Report the scaling and rank threshold. Handle exact constraints separately when the covariance is singular.

Free the two opening coefficients. Show the flat profile, the unresolved direction and the conductances the measurements actually determine. Withhold finite error bars for unidentified quantities. Add a separately measured area, propagate its uncertainty and test whether the degeneracy breaks. Compare analytic sensitivities with finite differences over a range of step sizes. Check interval coverage on seeded ensembles with known truth, including correlated clock errors. Hold out independent measurements for validation.

### Candidate tooling to evaluate in order

| Need | Rust candidate | Required comparison |
| --- | --- | --- |
| Quantities and conversions | Existing domain types against [uom](https://docs.rs/uom/latest/uom/) | Reject incompatible dimensions. Distinguish gauge from absolute pressure and temperature differences from absolute values. |
| Dense and sparse linear algebra | [faer](https://docs.rs/faer/latest/faer/) | Compare well-conditioned, nearly singular and exactly deficient fits with analytic cases and an independent high-precision calculation. |
| Inverse problems | [argmin](https://docs.rs/argmin/latest/argmin/solver/) | Recover the known solution where unique. Detect the flat family, failed convergence and sensitivity to starting values. |
| Spectral analysis | [RustFFT](https://docs.rs/rustfft/latest/rustfft/) | Compare complex spectra with a direct transform for tones, impulses, silence and gaps. Report normalization, leakage and window effects. |
| Columnar data and parallel batches | [Arrow IPC](https://docs.rs/arrow-ipc/latest/arrow_ipc/reader/index.html) and [Rayon](https://docs.rs/rayon/latest/rayon/iter/index.html) | Verify units, nulls and timestamps across chunk boundaries. Compare results under changed worker counts and partition order. |

These are candidates for isolated benchmarks. Each adoption needs a measured advantage, dependency review, cross-platform tests and an update to the [Rust policy](../RUST_CORE.md). Keep a small independent reference implementation for each quantitative kernel. A numerical library cannot decide whether a model applies.

## From calculator to reproducible worksheet

The first delivered operation is [solve one missing bench quantity](NUMERICAL_METHODS.md). These next steps borrow useful workflows from Wolfram without requiring its runtime.

| Workflow | Today | Next acceptance test |
| --- | --- | --- |
| [Quantities](https://reference.wolfram.com/language/guide/Units.html) and [uncertainty](https://reference.wolfram.com/language/ref/Around.html) | A small set of explicit bench units | Convert a quantity with uncertainty, retain shared calibration covariance and catch an absolute versus gauge pressure mismatch. |
| [Constrained equations](https://reference.wolfram.com/language/ref/Reduce.html) and [root finding](https://reference.wolfram.com/language/ref/FindRoot.html) | One monotone clock on a bounded domain | Return the feasible interval for a rounded reading. Explain multiple, missing or unresolved roots without choosing one silently. |
| [Fitting](https://reference.wolfram.com/language/ref/NonlinearModelFit.html) and [parametric integration](https://reference.wolfram.com/language/ref/ParametricNDSolveValue.html) | Fixed model families and a controlled inverse example | Fit local traces with a declared noise model. Plot residuals, sensitivity and prediction bands on held-out data. |
| [Notebooks](https://reference.wolfram.com/language/ref/Notebook.html) and [interactive controls](https://reference.wolfram.com/language/ref/Manipulate) | Individual commands, linked desktop plots and export | Connect typed data, fit, chart and explanation cells. Change one input, recompute affected cells, flag stale output and replay the entire document offline from the CLI. |

Start with a bounded declarative expression tree, explicit units, cycle detection, memory and operation budgets, cancellation and no arbitrary code or network access. Keep exact rational values where supported and identify the first numerical approximation. A general symbolic algebra system is outside this first scope.

## Offline field test

On a clean machine with networking disabled, open local data and documentation, complete an analysis, interrupt it, reopen the last verified checkpoint and export a self-contained small case. Repeat with only the CLI available. Include unit conversion, descriptive statistics, fitting, spectral inspection, a searchable equation reference and readable CSV and JSON exports. Preserve the original data when a file is corrupt, disk space runs out or a schema is unknown.

1. Start with synthetic sensor data with known gaps, drift and calibration error. Test rejection of missing units and ambiguous timestamps.
2. Select a small [Mars 2020 MEDA](https://pds-atmospheres.nmsu.edu/data_and_services/atmospheres_data/PERSEVERANCE/meda_04032023.html) pressure series. Preserve product identifiers, labels and quality flags. Estimate a daily harmonic by fitting sine and cosine terms at actual sample times. Compare with a held-out sol and report gaps and residual correlation.
3. Select [LRO Diviner](https://pds-geosciences.wustl.edu/missions/lro/diviner.htm) observations. Compare like channels over matched terrain and local time bins. Keep brightness temperature distinct from inferred surface temperature. Report sampling coverage before interpreting differences.
4. Verify redistribution terms, archive source hashes and retain the analysis recipe before bundling excerpts. Have a second analyst reproduce each result offline. Treat these as analysis exercises. They do not validate the vent model or qualify the app for flight operations.

Turn the same data into optional short puzzles. Hide part of a trace, invite a prediction, then reveal the observations and their uncertainty. The measured series stays read-only. A fictional change of atmosphere creates a clearly marked simulation.

## Scaling qualification

Use one workload at every scale. Filter flagged samples, convert units, calculate grouped statistics, locate rare peaks, fit a periodic component and request a plot of a short interval. Inject known events at partition edges. Verify that summary plots retain extrema and let users recover source rows. Mark approximate queries with an error contract. Count rejected, duplicated and missing rows explicitly.

| Proposed gate | Workload and failure test |
| --- | --- |
| Laptop | A million rows with an exact small reference. Measure first useful plot, interaction latency, peak memory and battery-sensitive CPU use. |
| Beyond RAM | Scan 100 GiB under a 2 GiB process memory budget. Use bounded batches, backpressure and spill files. Cancel halfway, resume and compare with uninterrupted output. |
| Single server | Partition 1 TiB, prune unused columns and time ranges, and compare serial with multicore throughput and numerical error. Include cold-cache I/O and scratch space. |
| Cluster | Run 100 TiB across independent workers. Lose a worker, retry duplicate partitions and reject corrupt shards. Commit each logical partition once. Measure strong and weak scaling, network bytes and cost per completed analysis. |
| Multi-site | Attempt a 1 PiB campaign only after the smaller gates pass. Schedule work near immutable partitions, reconcile replicas by digest and transfer compact results. Prove recovery from a disconnected site and rerun a selected partition locally. |

All sizes are proposed test targets. Publish generated and physically read bytes separately. Record hardware, data distribution, input manifest, software versions, wall time, throughput, memory, energy where measured and deviation from the reference. Report exact counts, tolerance-bounded floating results and byte-identical artifacts separately. Require independent reproduction before advertising capacity.

The desktop requests bounded plot tiles, summaries and selected raw intervals. Rust workers own quantitative reductions and checkpoints. A standalone installation runs the same plan locally without a server. A cluster is an optional deployment. [CERN's distributed grid](https://home.cern/science/computing/grid/) and [ROOT's analysis model](https://root.cern/primer/) are design references for data placement and parallel analysis. No CERN-scale benchmark has been run here.
