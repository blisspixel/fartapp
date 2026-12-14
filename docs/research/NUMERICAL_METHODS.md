# Solve for one unknown and check the answer

[Lab guide](../LAB.md) · [Integrated clock](MODEL_REVIEW.md#independent-discharge-clock) · [Four-clock experiment](EXPERIMENT_DESIGN.md) · [Research index](README.md)

**Can a 150 mL chamber finish in 79 ms?** Yes. At the reference overpressure, an opening of 0.99780073 mm² does it. If a stopwatch rounds to the nearest millisecond, even a 1 mm² opening already reads 79 ms. Solving an exact equation and interpreting a rounded observation answer different questions.

## A reproducible calculation

Build with `cargo build --locked --bin fart`. The argument order is volume, geometric opening area, discharge coefficient, initial gauge pressure and time to release 99% of the initial excess mass. Substitute `auto` for one quantity.

```sh
target/debug/fart bench solve 150mL auto 0.8 930Pa 79ms
target/debug/fart bench solve 0.00015m3 auto 0.8 0.93kPa 0.079s
target/debug/fart bench 150 0.997800729213798 0.8 930
```

The first two expressions describe identical inputs. The third reproduces the [forward run](../../crates/fart-services/src/bench.rs) in the bench's native units. The [inverse report](../../crates/fart-services/src/bench_solve.rs) records the inputs, solved coordinate, forward time, signed residual `forward_s − t99_s`, tolerance, replay and record digest. For this example the residual was about $1.9\times10^{-15}$ s on Linux x86-64. Inspect the unrounded replay before comparing digests.

| Arguments after `bench solve` | Result | Interpretation |
| --- | ---: | --- |
| `0.15L 0.01cm2 0.8 0.93kPa auto` | 78.826258 ms | Original chamber |
| `auto 1mm2 0.8 930Pa 79ms` | 150.330618 mL | Change only volume |
| `150mL auto 0.8 930Pa 79ms` | 0.99780073 mm² | Change only area |
| `150mL 1mm2 auto 930Pa 79ms` | 0.79824058 | Change only coefficient |
| `150mL 1mm2 0.8 auto 79ms` | 934.103178 Pa | Change only overpressure |
| `150mL 1mm2 0.8 auto 40ms` | Unreachable | Permitted times span 48.353798–167.586678 ms |

The four 79 ms designs give the same answer to one measurement. The fit cannot tell you which component changed. For example, at fixed gas and initial pressure the response surface has straight constant-time contours $V=(t C_d/K)A$. Adding an independent measurement can break some symmetries, as the [crossed intervention](EXPERIMENT_DESIGN.md) illustrates.

## Reduce the equation before searching

The model is a well-mixed rigid isothermal chamber, ideal air surrogate at $T=293.15$ K, $R=287.05$ J/(kg K), $\gamma=7/5$, fixed aperture and constant $C_d$. The [isentropic mass-flow relation](https://www.grc.nasa.gov/www/BGH/mflchk.html) uses **absolute** pressure. The bench input $d$ is the initial excess over $p_b=101325$ Pa. Thus the initial and final absolute pressures are $p_b+d$ and $p_b+0.01d$. Throughout the allowed 350–4200 Pa range the lowest downstream-to-upstream ratio is $101325/105525\approx0.9602$, above the sonic threshold $(5/6)^{7/2}\approx0.5283$.

For $u=d/p_b$ define the following dimensionless functions using the [subsonic primitive](MODEL_REVIEW.md#independent-discharge-clock).

$$
y(u)=\sqrt{(1+u)^{2/7}-1},\qquad
F(y)=y+\tfrac23 y^3+\tfrac15 y^5,\qquad
D(u)=\sqrt7\,[F(y(u))-F(y(0.01u))].
$$

Then $K(d)=D(u)/\sqrt{RT}$ in s/m and $t=K(d)V/(C_d A)$. One mL equals $10^{-6}$ m³ and one mm² equals $10^{-6}$ m². The conversion factors cancel in this particular ratio. One cm² is **100** mm². The coefficient is dimensionless. For a floating-point implementation evaluate $y^2$ as `expm1((2/7) * log1p(u))` to avoid subtracting nearly equal numbers.

Three inverses are algebraic checks on the implementation,

$$
V=\frac{t C_d A}{K},\qquad A=\frac{K V}{t C_d},\qquad C_d=\frac{K V}{t A}.
$$

For pressure the target moves with the initial condition. Monotonicity of a single primitive alone does not establish uniqueness of their difference.

## Why the pressure root is unique

Write $r=1/(1+u)$ and $\Phi(r)=\sqrt7\,r^{5/7}\sqrt{1-r^{2/7}}$. Differentiate the time integral with respect to both endpoints,

$$
\frac{dD}{d\ln u}=s(u)-s(0.01u),\qquad s(u)=\frac{1-r}{\Phi(r)}.
$$

Set $z=r^{1/7}$. Factoring $1-z^7$ gives

$$
s(u)=\frac{1}{\sqrt7}\sqrt{\frac{1-z}{1+z}}\sum_{j=-5}^{1}z^j .
$$

Both positive factors decrease strictly with $z$ on $(0,1)$. In the sum the derivative of $z+z^{-1}$ is $1-z^{-2}<0$, and the remaining derivatives are nonpositive. Since $z$ decreases with $u$, $s(u)>s(0.01u)$. Thus the time increases strictly and continuously with gauge pressure throughout the bench.

The implementation brackets each requested physical coordinate inside its supported range and bisects, reversing the comparison for decreasing responses. A 1 ps margin on the reachable time interval allows for endpoint roundoff when reusing a forward result. In exact arithmetic $n$ halvings reduce the pressure bracket to $3850/2^n$ Pa. Binary floating-point midpoints eventually repeat. The final forward residual provides a second check. [Brent's original paper](https://maths-people.anu.edu.au/~brent/pd/rpb005a.pdf) describes a faster safeguarded interpolation strategy if future models make each evaluation expensive.

**Sensitivity.** The local relative amplification from timing to inferred pressure is $D/[s(u)-s(0.01u)]$. It is 1.9995 at 930 Pa. This agrees with the low-pressure limit $D(u)\sim0.9\sqrt{2u}$. For the 150 mL, 1 mm², $C_d=0.8$ chamber, solving at 78.5 and 79.5 ms gives 922.319 and 945.962 Pa. That range reflects rounding alone. It excludes sensor bias, uncertainty in other inputs and thermal model error.

## Independent numerical check

Check the integral directly without using the primitive or the history interpolation. Let $w=\sqrt{(p-p_b)/d}$. The interval is $[0.1,1]$ for the 99% crossing. Substitute $p=p_b(1+uw^2)$ into $dp/(p\Phi)$ and use [composite Simpson quadrature](https://dlmf.nist.gov/3.5#ii). This Python 3 example needs only the standard library.

```python
from math import expm1, log1p, sqrt

def clock(dp, n):
    u = dp / 101325
    h = 0.9 / n
    def f(i):
        w = 0.1 + i*h
        L = log1p(u*w*w)
        phi = sqrt(7 * -expm1(-2*L/7)) / (1 + u*w*w)**(5/7)
        return 2*u*w / ((1 + u*w*w) * phi)
    total = f(0) + f(n) + sum((4 if i % 2 else 2)*f(i) for i in range(1, n))
    return total*h / (3*sqrt(287.05*293.15))

for n in (4, 8, 16, 32, 64, 128):
    k = clock(930, n)
    print(n, 100*k/0.8, 150*k/(0.8*0.079))
```

The columns are subinterval count, reference time in seconds for 100 mL and 1 mm², and area in mm² for the 150 mL target. The coefficient is 0.8 throughout.

| Subintervals | Reference time (s) | Target area (mm²) |
| ---: | ---: | ---: |
| 4 | 0.052550838407633 | 0.997800729259 |
| 8 | 0.052550838405408 | 0.997800729217 |
| 16 | 0.052550838405269 | 0.997800729214 |
| 128 | 0.052550838405260 | 0.997800729214 |

The ratio of successive time differences from 4, 8 and 16 intervals is about 16, consistent with fourth-order convergence. At finer grids roundoff obscures this trend. The solver's $10^{-8}$ s forward tolerance is an acceptance threshold for arithmetic agreement under shared physical assumptions.

For a separate arbitrary-precision worksheet, these Wolfram Language expressions use exact rational inputs until [numerical integration](https://reference.wolfram.com/language/ref/NIntegrate.html). Raising [working precision](https://reference.wolfram.com/language/ref/WorkingPrecision.html) cannot restore digits lost in rounded input data.

```wolfram
Clear[w, u, r, k]
u = 930/101325;
r = 1/(1 + u w^2);
k = NIntegrate[
  2 u w r/(Sqrt[7] r^(5/7) Sqrt[1 - r^(2/7)]),
  {w, 1/10, 1}, WorkingPrecision -> 50
]/Sqrt[(28705/100) (29315/100)];
N[{100 k/(4/5), 150 k/((4/5) (79/1000))}, 14]
```

## A counterexample from the exported trace

In the reference run `fart bench 100 1 0.8 930` the final raw pressure samples are approximately 13.605843 Pa at 51.327465 ms and zero gauge at 58.389119 ms. A straight line crosses 9.3 Pa at **53.562268 ms**. The physical clock gives **52.550838 ms**. Near equilibrium, outward mass flow scales as the square root of remaining overpressure, so pressure approaches zero quadratically in time. A straight chord biases this crossing late.

Keep the raw observations when exporting CSV. Use the integrated landmark to locate the event. A small forward residual cannot establish that a graph, a resampled dataset or an instrument resolves it to the same precision.
