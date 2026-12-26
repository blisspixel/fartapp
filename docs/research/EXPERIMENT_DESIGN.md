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
It did not match a hundred. Run the Rust comparison offline from the repository root.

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

For each case reuse seeds 17, 41, 83 and 107. Add uniform zero-mean noise
with standard deviation 2 Pa. Every schedule receives the same noisy
reading at a given grid point, even though the schedules differ. The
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

### Observed results

One Windows release-mode run using the locked workspace produced these
results. Each arm attempted 16 traces. Reject nonconvergence, inadequate
rank or an unstable Jacobian audit. Score only the 14 traces completed
by **all** arms. Every scored fit had rank two. Coverage counts noiseless
targets inside the fitted two-sigma model bands. Bias is mean estimate
minus truth. The targets on each trace are correlated.

| Readings | Failed | Median RMSE (Pa) | Worst RMSE (Pa) | Covered | Area bias (mm²) | Pressure bias (Pa) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Uniform 100 | 0 | 0.475 | 4.355 | 193/280 | 0.000780 | -2.098 |
| Uniform 10 | 1 | 1.057 | 5.293 | 217/280 | 0.003594 | -1.103 |
| Stratified 10 | 1 | 1.208 | 4.894 | 225/280 | 0.000505 | -2.493 |
| Designed 10 | 2 | 0.828 | 4.403 | 211/280 | 0.000589 | -2.368 |

Both excluded traces were short transients. The designed fits did not
converge on seeds 41 and 107. Stratified sampling failed on 41 and uniform
ten on 107. The clock shift gave the worst errors. Only 20 of 80 targets
in those four traces fell inside the designed bands.

The designed median missed the hundred-reading median by 74%, outside
the 10% tolerance. Coverage differed by 6.43 percentage points, beyond
the five-point tolerance. Each successful designed schedule made eight
calls to the fitter versus one for each fixed schedule. These counts
exclude internal forward evaluations. The output pairs the schedule in
seconds and incremental predicted gains with the realized errors.

This small comparison uses the same model for generation and estimation.
It measures software behavior under synthetic noise and timing mismatch.
It cannot establish physical accuracy or calibrated uncertainty.
