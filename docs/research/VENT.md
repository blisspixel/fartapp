# One clock, two causes

Build the current source with `cargo build --locked --bin fart`. From the repository root try a null experiment, a slower pair and a faster pair.

```sh
target/debug/fart vent --ratio 1
target/debug/fart vent --ratio 2
target/debug/fart vent --ratio 0.75 --json
```

## Make a prediction

The maintenance log says the vent took twice as long to release 99% of its excess mass. Did someone fit a bigger tank or a narrower port? Write down which measurement you would request next.

| Independent solve | Volume (mL) | Area (mm²) | Time to 99% (ms) | Initial flow (mg/s) | Excess mass (mg) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Reference | 100 | 1 | 52.551 | 37.848 | 1.105 |
| Double volume | 200 | 1 | 105.102 | 37.848 | 2.210 |
| Half opening | 100 | 0.5 | 105.102 | 18.924 | 1.105 |

These are computed readings. The last digits are for reproducing the calculation. The model is a rigid, well-mixed, isothermal air surrogate at 293.15 K, initially 930 Pa above 101325 Pa, with a prescribed area and constant discharge coefficient 0.8.

## What the clock can identify

At fixed gas, temperature and pressure endpoints the [integrated flow law](MODEL_REVIEW.md#independent-discharge-clock) gives

$$
t_{99}=\frac{V}{C_d A\sqrt{RT}}\left[H(\eta_0)-H(\eta_{99})\right].
$$

The bracket is dimensionless. Volume divided by area gives length and the square root of specific gas constant times temperature gives speed. Multiplying volume by a factor or dividing the opening by that factor scales the entire clock equally. Even a perfect pressure trace cannot separate those interventions here.

Initial mass flow scales as $C_d A$ and excess mass as $V\Delta p/(RT)$. Either separates the two hypotheses in this ideal experiment. Together with time, initial flow identifies volume and **effective conductance**. Separating area from discharge coefficient still needs an independent measurement. A changed port can change the coefficient in a real apparatus.

In logarithmic coordinates for volume and area with fixed coefficient, clock sensitivity is $(1,-1)$ and initial flow sensitivity is $(0,1)$. The stacked matrix has determinant one. Full rank establishes local identifiability in the assumed model. It says nothing about instrument noise. At a factor near one the difference can disappear below readout resolution.

## Reproduce and falsify

The [service](../../crates/fart-services/src/vent.rs) runs all three histories independently for ratios 0.5 through 2. JSON retains SI inputs, mass closure and estimated integration error for total time. That estimate excludes milestone interpolation and model error. The text table rounds for display.

Run `cargo test --locked -p fart-cli --test vent`. The [checks](../../crates/fart-cli/tests/vent.rs) compare seven intervention ratios to the analytic clock within 10 ns, paired times within 1 ns, and the mass balance within 1 picogram. These are regression tolerances. No apparatus has been calibrated to those bounds.
