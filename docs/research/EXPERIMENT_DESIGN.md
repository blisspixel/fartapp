# Can four clocks identify a hidden vent?

[Controlled vent](VENT.md) · [Clock derivation](MODEL_REVIEW.md#independent-discharge-clock) · [Research index](README.md)

**Challenge.** Infer the volume, opening area and discharge coefficient of a simulated chamber. Spend three timing measurements. Predict the fourth before revealing it. Then try to construct a different chamber that fits all four readings.

This is an experimental design for the [vent solver](../../crates/fart-services/src/vent.rs). All numbers are synthetic. Run `cargo build --locked --bin fart` then `python3 scripts/bench_audit.py target/debug/fart`. The [audit](../../scripts/bench_audit.py) solves all four settings, checks the inverse and compares its Jacobian with centered log perturbations.

## Choose interventions that add information

Hold the air surrogate, rigid isothermal closure, 293.15 K temperature, 101325 Pa back pressure and initial 930 Pa excess pressure fixed. Reset initial pressure after every change. Time the release of 99% of the excess mass, equivalent here to a residual 9.3 Pa. Assume a constant opening throughout each run.

With $G=C_d A$, the [integrated clock](MODEL_REVIEW.md#independent-discharge-clock) gives $t=K V/G$. For these endpoints, $K=[H(\eta_0)-H(\eta_{99})]/\sqrt{RT}=0.000420406707242$ s/m. Here $\eta=\ln(p/p_b)$. The [independent CLI test](../../crates/fart-cli/tests/vent.rs) evaluates the polynomial directly. Do not estimate $K$ from the hidden chamber.

A clock has log sensitivities $(1,-1,-1)$ to $(V,A,C_d)$. Every fixed fractional intervention just multiplies the same unknown time scale by a known factor. Even a complete pressure trace preserves the symmetry $(V,A,C_d)\mapsto(\lambda\mu V,\lambda A,\mu C_d)$ for positive, admissible factors. It cannot distinguish members of that family. **Use independently known absolute additions** $D=100$ mL and $B=1$ mm².

| Run | Volume | Opening | Time to 99% (ms) |
| --- | --- | --- | ---: |
| Baseline $t_{00}$ | $V$ | $A$ | 52.550838 |
| Extra volume $t_{10}$ | $V+D$ | $A$ | 105.101677 |
| Extra opening $t_{01}$ | $V$ | $A+B$ | 26.275419 |
| Held out $t_{11}$ | $V+D$ | $A+B$ | Predict first |

For this fixture, run `target/debug/fart vent --ratio 2 --json` for the reference and volume rows and `target/debug/fart vent --ratio 0.5 --json` for the aperture row. Their absolute changes coincide with the specified additions only for this reference geometry. A hidden chamber must receive $D,B$ in physical units.

## Infer, predict and try to break the inference

If all four settings share one $C_d$, the first three times have an explicit inverse,

$$
V=\frac{D t_{00}}{t_{10}-t_{00}},\qquad
A=\frac{B t_{01}}{t_{00}-t_{01}},\qquad
C_d=\frac{K V}{A t_{00}} .
$$

This gives **100 mL, 1 mm² and 0.80**. Use SI units before evaluating the coefficient. The inverse proves uniqueness for positive additions and $t_{10}>t_{00}>t_{01}>0$ under the shared-coefficient assumption. Detection of a symmetry proves ambiguity in the original design. Absence of an obvious symmetry alone would be inconclusive, as [Villaverde and Massonis (2021)](https://doi.org/10.1371/journal.pcbi.1009032) illustrate.

Predict $\hat t_{11}=t_{10}t_{01}/t_{00}=52.550838$ ms. Measure the interaction $e=\ln(t_{11}t_{00}/(t_{10}t_{01}))$. It vanishes whenever time separates into a volume factor times an aperture factor. That is a weaker condition than a common $C_d$.

| Simulated change from 0.80 | $t_{01}$ (ms) | $t_{11}$ (ms) | $e$ | What the comparison detects |
| --- | ---: | ---: | ---: | --- |
| None | 26.275419 | 52.550838 | 0 | Consistent with the assumed model |
| $C_d=0.72$ only in the crossed run | 26.275419 | 58.389820 | 0.105361 | Failure of separability |
| $C_d=0.72$ whenever the opening is enlarged | 29.194910 | 58.389820 | 0 | A biased fit passes the test |

**The last row is the decisive experiment.** The inverse returns $A=1.25$ mm² and $C_d=0.64$. The true and fitted conductances agree exactly in both states, since $0.80(1)=0.64(1.25)$ and $0.72(2)=0.64(2.25)$ in mm². Even an ideal initial flow meter cannot distinguish these chambers. Independent optical measurement of the baseline area can. If the coefficient may change, report $G_0=K V/t_{00}$ and $G_1=K V/t_{01}$ until geometry is measured.

This matters for real apertures. [Kayser and Shambaugh (1991)](https://www.sciencedirect.com/science/article/pii/0009250991870177) studied gas discharge through 0.9–1.9 mm orifices and nozzles, finding different coefficient behavior across geometries. The virtual openings have equivalent circular diameters 1.13 and 1.60 mm. Diameter overlap alone provides no calibration for this transient pressure history.

## How good must the measurements be?

Write $x_{ij}=\ln(t_{ij}/1\,\mathrm{s})$, $a=t_{10}/(t_{10}-t_{00})$ and $b=t_{00}/(t_{00}-t_{01})$. For fixed $D,B,K$, the sensitivities of the fitted log parameters and interaction to $(x_{00},x_{10},x_{01},x_{11})$ are

$$
J=\begin{pmatrix}
a&-a&0&0\\
-b&0&b&0\\
a+b-1&-a&-b&0\\
1&-1&-1&1
\end{pmatrix}.
$$

Propagate the log-time covariance as $J\Sigma_x J^\mathsf{T}$ to first order, following [JCGM 100:2008 §5.2](https://www.bipm.org/documents/20126/2071204/JCGM_100_2008_E.pdf/cb0ef43f-baa5-11cf-3f85-4dcd86f77bd6?t=1659082531978&version=1.10#page=33). Include uncertain additions and gas conditions separately. In log coordinates $D$ contributes to volume and coefficient, $B$ to area and negatively to coefficient, and $K$ to coefficient. A shared timer gain cancels in volume, area and interaction but biases the fitted coefficient inversely.

For illustrative independent 0.1% timing standard uncertainties, $a=b=2$ gives relative standard uncertainties **0.283% for volume, 0.283% for area and 0.412% for coefficient**, with $u(e)=0.002$. A 1% volume addition gives $a=101$ and a first-order volume uncertainty of 14.3%. If the measured differences are unresolved, withhold the corresponding estimate. Reject nonpositive times and flag out-of-domain coefficients instead of clipping them. For bounded readouts, propagate the full timing intervals and check whether either denominator can vanish.

The 0.1% example is a design target. At the baseline crossing $q\approx3.786$ mg/s, so $|dt/dp|=V/(RTq)\approx0.314$ ms/Pa. Even a 0.2 Pa error confined to the final threshold contributes about 0.063 ms, already larger than 0.1% of 52.55 ms. A real uncertainty budget must also include the initial differential pressure used to define the threshold, common offsets, temperature variation, sensor bandwidth and timing alignment.

## A likelihood test with a blind spot

Let $h=(1,-1,-1,1)^T$. Under separability the mean log times satisfy $h^T m=0$. For additive Gaussian log errors of known positive definite covariance $S$, minimize $(x-m)^T S^{-1}(x-m)$ subject to this constraint. A Lagrange multiplier gives

$$
\hat m=x-Sh\frac{h^Tx}{h^TSh},\qquad
\Delta\chi^2=\frac{(h^Tx)^2}{h^TSh}.
$$

This is the likelihood ratio statistic against four free means. Under the stated null it is exactly the square of one standard normal, since the contrast has variance $h^TSh$. A common gain term proportional to the all-ones matrix drops out. With the assumed independent log standard deviations of 0.001, the audit reports 0, about 2775.21 and 0. These are noiseless design contrasts in assumed noise units. A measured significance would require an actual error model and observations.

Allow separate coefficients for the two openings. For any admissible baseline area $u$ expressed numerically in mm², choose $C_0=0.8/u$ and $C_1=1.44/(u+1)$. Every predicted time is constant along this curve. The derivative of the mean vector along its tangent is zero, so the Gaussian information matrix has a null direction even with perfect knowledge of the noise. Repeating these same observations cannot remove it.

The audit executes 44 fresh forward solves across 11 such geometries from 0.90 to 1.00 mm² and requires a weighted squared distance below $10^{-10}$ at each point. The algebraic common-coefficient solution above would need an enlarged opening of 2.25 mm², outside the current CLI range. It is an extrapolation of the equation. The 11 tested alternatives stay inside the range. An independent area measurement would add curvature along this flat direction.

## What to keep in the lab notebook

- Lock the three readings, prediction and assumed coefficient model before showing the crossed result. Keep raw SI readings and separate rounded displays, solver estimates, synthetic noise and any measured data.
- Compare a second milestone. Here $t_{90}/t_{99}=0.75977235$ regardless of $V,A,C_d$. A changed shape challenges the pressure law or measurement chain even when the four endpoint times agree.
- On a physical bench, randomize the four settings within repeated blocks and track a reference over time, following the [NIST factorial design example](https://www.itl.nist.gov/div898/handbook/pri/section3/pri3332.htm). Repeated deterministic solves provide no estimate of apparatus scatter. Record chamber dead volume, aperture metrology, pressure traces and calibration covariance.

## Can ten pressure readings replace a hundred?

**Keep the uniform worksheet.** In this [synthetic exercise](../../crates/fart-core/tests/pressure_schedule.rs)
for [#140](https://github.com/blisspixel/fartapp/issues/140), selecting readings
by predicted information gain helped relative to ten uniform readings.
It did not match a hundred, failed frequently on short transients, and cost
nearly eight times as many internal forward solver evaluations. Run the Rust
comparison offline from the repository root.

```console
cargo test --release --locked -p fart-core --test pressure_schedule -- --nocapture
```

### Protocol

This uses the nonlinear pressure trace fitter, separate from the four-clock
calculation above. Fix volume at 100 mL and discharge coefficient at 0.8.
Estimate area and initial excess pressure from the same starting guess
(1 mm², 930 Pa). The four cases use (1.1 mm², 1050 Pa), (0.65 mm², 1800 Pa)
for a poor initial guess, (2 mm², 850 Pa) for a short transient, and the first
pair again with a shared +0.0002 s measurement delay unknown to the fitter.

For each case run twelve frozen seeds (17, 41, 83, 107, 131, 157, 193, 229,
263, 307, 349, and 389), giving 48 synthetic traces per arm. Add uniform
zero-mean noise with standard deviation 2 Pa. Every schedule receives the same
noisy reading at a given grid point, even though the schedules differ. The
100-point grid starts at zero with spacing 0.00075 s. Keep 20 noiseless
nominal times halfway between grid points, starting at 0.000375 s and
spaced by 0.00375 s, exclusively for final evaluation.

- Take all 100 points, every eleventh point including both endpoints,
  or one seeded draw from each consecutive block of ten.
- For the designed schedule start at 0, 0.0135 and 0.0315 s. Refit after
  each reading from the third through the ninth. For every unused time
  obtain the model prediction standard error `s` from the fitter's
  log-parameter Jacobian and covariance. The planner sees sampled values
  only. Candidate-grid observations have zero placeholders and their
  residuals are ignored.
- Choose the largest `ln(1 + (s / 2 Pa)^2)`, taking the earliest tie.
  This is the local log determinant gain for one independent observation
  under the assumed noise model. The timestamps can go backwards because
  the simulated trace can be replayed. This is not a live sampling policy.
- Count both outer fitter calls and exact internal forward blowdown
  evaluations (`forward_evaluations` in `fit.rs`, covering initial,
  Levenberg-Marquardt Jacobian and trial, step-size audit, and holdout
  evaluations), including failed attempts.

### Observed results

One Windows release-mode run using the locked workspace produced these
results. Each arm attempted 48 traces. Reject nonconvergence, inadequate
rank or an unstable Jacobian audit. Score only the 39 traces completed
by **all** arms. Every scored fit had rank two. Coverage counts noiseless
targets inside the fitted two-sigma model bands. Bias is mean estimate
minus truth. The targets on each trace are correlated.

| Readings | Failed | Median RMSE (Pa) | Worst RMSE (Pa) | Covered | Area bias (mm²) | Pressure bias (Pa) | Fitter calls | Forward evals (mean paired) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Uniform 100 | 0 | 0.416 | 4.355 | 571/780 | -0.000015 | -2.215 | 48 | 2191 (44.5) |
| Uniform 10 | 2 | 0.997 | 5.293 | 626/780 | 0.001703 | -1.792 | 48 | 2180 (44.3) |
| Stratified 10 | 1 | 1.257 | 4.974 | 605/780 | -0.000144 | -2.184 | 48 | 2195 (44.3) |
| Designed 10 | 8 | 0.817 | 4.870 | 588/780 | 0.000154 | -2.176 | 349 | 15523 (352.3) |

Eight of the nine excluded traces were short transients. The designed arm
failed to converge on 8 of 12 short-transient seeds (41, 107, 131, 157, 193,
229, 349, and 389); stratified sampling failed on short seed 41, and uniform
ten failed on short seed 107 plus clock-shift seed 307. The hidden clock shift
gave the worst errors across all arms: on the 11 paired clock-shift traces
(220 held-out targets), designed bands covered only 68/220 targets (uniform
100 covered 50/220, uniform 10 covered 77/220, and stratified 10 covered
95/220).

The designed median beat ten uniform readings by 18.0%, but still missed the
hundred-reading median by 96.6%, far outside the 10% tolerance. Paired
coverage differed from uniform 100 by 2.18 percentage points (75.4% vs 73.2%,
inside the 5-point tolerance), but the designed schedule failed 8 of 12 short
transients and spent 15,523 internal forward evaluations (352.3 mean per
paired trace vs 44.5 for uniform 100 and 44.3 for uniform 10, a 7.95x solver
cost). The output pairs each schedule in seconds and incremental predicted
gains with the realized errors, and round-tripping observations through `ms`
and `kPa` display units back to SI preserves the fitted trace to floating-point
precision.

### Negative control: freeing area and discharge coefficient together

Freeing `[area_mm2, cd, overpressure_pa]` together on the baseline synthetic
trace (`A = 1.1 mm²`, `Cd = 0.80`, true `Cd * A = 0.88 mm²`, `P0 = 1050 Pa`,
seed 17, starting guess `(1.0 mm², 0.75, 930 Pa)`) leaves the product ambiguity
visible regardless of sample count:

| Schedule | Free | Numerical rank | `Cd * A` (mm²) | `P0` (Pa) | Individual `A`, `Cd` sigma | Forward evals |
| --- | ---: | ---: | ---: | ---: | --- | ---: |
| Uniform 10 | 3 | 2 | 0.8830 +/- 0.0025 | 1051.75 +/- 1.67 | Withheld | 53 |
| Uniform 100 | 3 | 2 | 0.8809 +/- 0.0009 | 1049.57 +/- 0.64 | Withheld | 53 |

Both schedules recover unit null vector `[0.707107, -0.707107, 0.000000]` in
`(ln A, ln Cd, ln P0)` coordinates and withhold individual `A` and `Cd` error
bars. Adding ten times more pressure readings tightens `Cd * A` and `P0`
without separating `A` from `Cd`; resolving that flat direction requires an
independent physical intervention or geometry metrology, as in the four-clock
experiment above.

This comparison uses the same model for generation and estimation.
It measures software behavior under synthetic noise and timing mismatch.
It cannot establish physical accuracy or calibrated uncertainty.

## Could a hidden start-time error look like a different initial pressure?

**Yes.** In the rigid isothermal constant-area blowdown model, a hidden common
start-time delay is mathematically indistinguishable from a lower initial
excess pressure using pressure-trace residuals alone. In this
[offline sensitivity worksheet](../../crates/fart-core/tests/start_time_sensitivity.rs)
for [#142](https://github.com/blisspixel/fartapp/issues/142), sweeping
candidate delays from 0 to 0.4 ms eliminates false-precision misses compared
with zero-delay bands, but roughly triples median interval width on undelayed
controls because the underlying ODE is autonomous. Keep the delay sweep as an
explicit sensitivity worksheet rather than a drop-in replacement for zero-delay
bands, and measure or bound clock alignment independently.

```console
cargo test --release --locked -p fart-core --test start_time_sensitivity -- --nocapture
```

### Sensitivity worksheet protocol

Lock the ten-reading uniform schedule from above (`0` to `74.25 ms`, spacing
`8.25 ms`), fixed `V = 100 mL`, fixed `Cd = 0.80`, starting guess
`(1 mm², 930 Pa)`, uniform zero-mean synthetic noise with `sigma = 2.0 Pa`,
and the same 20 noiseless held-out nominal half-step timestamps (`0.375` to
`71.625 ms`). Freeze 40 unseen synthetic traces split evenly across four
active-window chamber regimes (`(1.10 mm², 1050 Pa)`, `(0.75 mm², 1600 Pa)`,
`(0.85 mm², 1250 Pa)`, and `(1.00 mm², 930 Pa)`): 20 undelayed controls
(`0 ms`) and 20 delayed traces (`0.06, 0.13, 0.21, 0.29, 0.37 ms` for two
regimes and `0.08, 0.15, 0.24, 0.32, 0.40 ms` for the other two, so 18 delays
lie strictly between base grid points and 16 lie strictly between doubled grid
points).

- Sweep candidate common delays on `[0, 0.40 ms]` using a 9-point base grid
  (`0.05 ms` step) and a 17-point doubled grid (`0.025 ms` step). At each
  candidate delay shift all ten training timestamps together by `+delta`,
  refit area and initial pressure, and evaluate on the unshifted held-out
  nominal timestamps. Preserve every candidate's `chi^2`, convergence flag,
  numerical rank, domain boundary-hit flag, and Jacobian audit.
- Predeclare residual acceptance tolerances before viewing any test trace from
  4,000 independent synthetic noise simulations projected onto the 8-dof
  residual space and 1-dof profile contrast at the reference geometry:
  absolute tolerance `chi^2 <= 15.0485` (99th percentile) and profile
  tolerance `chi^2 - chi^2_min <= 3.6925` (95th percentile).
- Distinguish a **sensitivity envelope** from a **confidence interval**. For
  each resolved trace report both the pure point-estimate spread
  `[min P0_hat, max P0_hat]` across acceptable delays and the combined
  sensitivity envelope `[min (P0_hat - 2s), max (P0_hat + 2s)]`. The envelope
  width is governed by the assumed delay bound `[0, 0.40 ms]`, not by data
  curvature, and is not a calibrated confidence interval.
- Report a trace as **unresolved (abstention)** if any grid fit fails
  convergence, rank, boundary, or Jacobian checks, if no candidate meets the
  absolute residual tolerance, or if adjacent retained grid points jump in
  predicted start pressure by more than `2 * sigma_1` (coarse-grid check,
  separately verified by rejecting a 2-point `[0, 0.40 ms]` grid).

### Profile flatness on one trace

Because the rigid isothermal blowdown ODE `dP/dt = f(P; V, A, Cd, T, Pb)` has
no explicit time dependence, `P(t + delta; A, P0) = P(t; A, P(delta; A, P0))`.
On trace 1 (`baseline`, true `A = 1.10 mm²`, true `P0 = 1050 Pa`, true delay
`0 ms`), every candidate delay on the 9-point grid converges with full rank 2,
no boundary hit, and identical fitted area `1.09999 mm²`:

| Candidate delay (ms) | Fitted `P0` (Pa) | Local `1-sigma` (Pa) | Fitted `A` (mm²) | Objective `chi^2` | Holdout RMSE (Pa) |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 0.000 | 1049.674 | 1.667 | 1.09999 | 6.94554 | 0.169 |
| 0.100 | 1053.399 | 1.677 | 1.09999 | 6.94552 | 1.771 |
| 0.200 | 1057.130 | 1.687 | 1.09999 | 6.94549 | 3.716 |
| 0.300 | 1060.869 | 1.698 | 1.09999 | 6.94547 | 5.666 |
| 0.400 | 1064.613 | 1.708 | 1.09999 | 6.94544 | 7.621 |

Between `0.000 ms` and `0.400 ms`, `chi^2` changes by only `0.00010` while the
predicted start pressure shifts by `14.94 Pa` (nearly 9 local standard errors)
and held-out nominal RMSE grows from `0.169 Pa` to `7.621 Pa`.

### Observed results across 40 frozen traces

One Windows release-mode run using the locked workspace produced these results
across the 40 unseen synthetic traces (20 undelayed, 20 delayed):

| Arm | Resolved | Abstentions | Start-pressure misses | Undelayed median width (Pa) | Width vs zero-delay | Held-out coverage | Fitter calls | Forward evals |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Zero-delay (0 ms) | 40/40 | 0 | 17/40 (0 undelayed, 17 delayed) | 6.312 | 1.00x | 518/800 (64.8%) | 40 | 1756 |
| Known-delay oracle | 40/40 | 0 | 0/40 (0 undelayed, 0 delayed) | 6.312 | 1.00x | 780/800 (97.5%) | 40 | 1740 |
| Delay grid (9 pts, 0.05 ms) | 38/40 (95.0%) | 2 (fit) | 0/38 (0 undelayed, 0 delayed) | 19.053 | 3.02x | 750/760 (98.7%) | 360 | 15905 |
| Doubled grid (17 pts, 0.025 ms) | 32/40 (80.0%) | 8 (fit) | 0/32 (0 undelayed, 0 delayed) | 18.661 | 2.96x | 630/640 (98.4%) | 680 | 30092 |

- **Known-delay oracle sanity check:** Passes cleanly (`40/40` resolved, `0/40`
  start-pressure misses, `97.5%` held-out coverage), confirming the failure is
  start-time ambiguity rather than solver breakdown on the known-clock problem.
- **False-precision misses vs undelayed width:** Zero-delay two-sigma bands
  missed `17/20` delayed traces (`17/40` overall) while reporting a narrow
  `6.312 Pa` median width. Both sensitivity envelopes reduced misses to `0`
  (meeting the 10x miss-reduction target), whereas the pure point-estimate
  spread `[min P0_hat, max P0_hat]` without local two-sigma noise bands still
  missed `7/38` traces (`6/32` on the doubled grid) on undelayed controls where
  positive noise pushed `P0_hat(0)` above truth. However, on undelayed controls
  the sensitivity envelope median width grew to `19.053 Pa` (`3.02x` on the
  9-point grid, `2.96x` on the 17-point grid; even the point-estimate spread
  alone was `12.675 Pa`, already `2.01x`), exceeding the 2x width cap because
  every delay in `[0, 0.40 ms]` fits the autonomous ODE equally well.
- **Abstentions, grid-doubling stability, and solver cost:** Doubling grid
  density (`0.05 ms` to `0.025 ms`) preserved the zero-miss outcome and the
  `~3.0x` undelayed width conclusion (2.1% width difference), with zero
  coarse-grid or residual-tolerance abstentions on either grid. Under strict
  all-point convergence checking, however, `10/680` candidate fits (~1.5%)
  exited Levenberg-Marquardt without step acceptance despite reaching the flat
  minimum, lowering resolved traces from `38/40` (`95.0%`, meeting the 90%
  floor) to `32/40` (`80.0%`, below 90%) while raising cost from `15,905`
  evaluations (`9.1x` zero-delay) to `30,092` (`17.1x`).

All traces in this worksheet are synthetic outputs of the same solver used for
fitting. These numbers quantify software sensitivity to a common clock offset
under declared synthetic noise and make no physical calibration, sensor
bandwidth, or equipment accuracy claims.
