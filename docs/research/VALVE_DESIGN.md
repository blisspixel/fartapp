# Which part of the valve changes the sound?

[Research index](README.md) · [Open lab](../LAB.md) · [Discharge clock](MODEL_REVIEW.md#independent-discharge-clock) · [Sound measurements](SOUND_AND_SIGHT.md)

**Make the valve heavier. Will it empty more slowly?** In this designer the mechanical frequencies fall, while the release time stays fixed. Take the original valve to the high-elevation setting and the reverse happens. The clock changes while both undamped frequencies stay fixed. These predictions follow from the way the model passes information between the gas and the moving parts.

## Run a controlled comparison

The arguments are chamber volume in mL, fixed opening in mm², gauge pressure in Pa, mass of **each** moving element in mg, first spring stiffness in N/m, dimensionless damping setting and geopotential height in m. The discharge coefficient is 0.8.

```sh
fart bench design 200 1 930 150 72 0.025 0
fart bench design 200 1 930 150 72 0.025 3000
fart bench design 200 1 930 150 72 0.025 8849
```

Keep all the inputs except height fixed. Record release time, initial mass flow and mechanical frequencies separately. To isolate a mechanical change, restore the first row and change only mass. The [independent calculation below](#independent-calculation) uses the same physical inputs.

## Two masses, two modes, one identifiable ratio

Each mass $m$ has a spring to ground, $k_1$ or $k_2$. A third spring $k_c$ resists their relative motion. For free, small motions with pressure, damping and contact removed, the elastic energy is

$$
U=\tfrac12 k_1x_1^2+\tfrac12 k_2x_2^2+\tfrac12 k_c(x_1-x_2)^2 .
$$

The force $-\nabla U$ gives $m\ddot{\mathbf x}+K\mathbf x=0$. Substituting $\mathbf x=\mathbf v\cos(\omega t)$ gives the [normal-mode problem](https://web.mit.edu/8.03-esg/watkins/8.03/coupp.pdf),

$$
K=\begin{pmatrix}k_1+k_c&-k_c\\-k_c&k_2+k_c\end{pmatrix},
\qquad
(k_1+k_c-m\omega^2)(k_2+k_c-m\omega^2)-k_c^2=0.
$$

Solving the quadratic gives the two eigenvalues of $K/m$ and their frequencies,

$$
\omega_\pm^2=\frac{k_1+k_2+2k_c\pm\sqrt{(k_1-k_2)^2+4k_c^2}}{2m},
\qquad f_\pm=\frac{\omega_\pm}{2\pi}.
$$

At $m=150$ mg $=0.000150$ kg and $(k_1,k_2,k_c)=(72,64,28)$ N/m, the frequencies are **106.935 and 144.871 Hz**. The amplitude ratios $v_2/v_1=(k_1+k_c-m\omega^2)/k_c$ are approximately $+1.153$ and $-0.867$. The low mode moves the masses together. For the same amplitude of the first mass, the high mode stretches the connecting spring more because the masses move oppositely.

The designer fixes $k_2=8k_1/9$ and $k_c=7k_1/18$. Thus $\omega_\pm^2=(k_1/m)(24\pm5\sqrt2)/18$. The frequency ratio is always **1.354763**. Doubling mass divides both frequencies by $\sqrt2$. Doubling all springs as well restores both. Even two perfect frequency measurements can identify only $k_1/m$ here. The driven displacements can still differ because the acceleration from a given pressure force depends on mass.

## Where the model couples and where it stops

The [gas solver](../../crates/fart-core/src/blowdown.rs) first produces a history through a prescribed aperture $A$. The [sound renderer](../../crates/fart-core/src/acoustics.rs) then drives the two masses using that history. The force-bearing area multiplying pressure in the mechanical equations is a separate parameter from the gas opening. Displacements affect the synthesized sound without changing the reservoir's mass flow. This is **one-way coupling**.

- **Drive.** The Designer uses an explicitly driven reed. For pressure-bearing area $S=3.5$ mm² and initial gauge pressure $d$, let $g=\min(1,30\times10^{-6} k_1/(Sd))$ in SI. The pressure in the mechanical forcing terms is $g\Delta p(t)[1+0.35\sin(2\pi f_-t)]$. The gain bounds the nominal static deflection scale before modulation. It does not bound actual resonant motion. The chosen 35% modulation and 30 µm scale are sound-design choices. The imposed drive tracks the lower undamped frequency. A matching spectral peak therefore cannot confirm that prediction. Earlier bench and replay clips retain their original forcing.
- **Damping.** The code uses $c_i=2\zeta\sqrt{mk_i}$ on each mass. At $\zeta=0.025$ these coefficients are 0.005196 and 0.004899 N s/m. The setting refers to the isolated oscillators. Coupled modal damping would require analyzing the damped system.
- **Flutter.** The historical `fundamental_flutter_hz` field uses the isolated first spring, 110.266 Hz here. The two free modes, a peak in a finite recording and a self-sustained oscillation are distinct quantities. Pressure-dependent forcing, displacement limits and impacts affect the rendered trace. Several sign crossings can occur in a decaying transient. [Energy and stability checks](MODEL_REVIEW.md#oscillator-and-energy) describe stronger evidence.
- **Radiation.** For outward mass flow $q$, displacement modulation $M$ and fixed positive ambient density $\rho$, the renderer sets $Q=qM/\rho$. The assumed pressure at distance $r$ is $p^\prime=\rho\dot Q/(4\pi r)=(4\pi r)^{-1}\,d(qM)/dt$. Density cancels explicitly within each run. Altitude still changes the gas history. Peak normalization further separates playback amplitude from the modeled pressure. No atmospheric absorption or calibrated listening level follows from this calculation.

See [the anatomy comparison](ANATOMY.md) for actual measurements and the missing volume balance. The human-inspired two-mass analogy has a precedent in [Ishizaka and Flanagan's vocal-fold model](https://doi.org/10.1002/j.1538-7305.1972.tb02651.x). That study concerned voiced sound in a particular airway. The designer's sizes and materials are fictional parameter choices. There are no human measurements, fitted tissue properties or validated anatomical scaling laws behind them. Stiffness alone cannot specify a material without geometry and boundary conditions.

The gas impulse refers to a fixed source under the [declared momentum convention](../BLOWDOWN_REFERENCE.md#energy-recoil-and-history). The [courier activity](../LAB.md#send-a-parcel) assigns an equivalent instantaneous change in momentum to a fictional mass. It does not simulate a freely moving source, losses during transfer or propulsion performance.

## Why elevation changes the clock

Use the dry lower layer of the [U.S. Standard Atmosphere, 1976, Part 1 and Table 4](https://ntrs.nasa.gov/api/citations/19770009539/downloads/19770009539.pdf#page=19), with the bench's rounded $R=287.05$ J/(kg K). The designer restricts geopotential height to $0\le h\le9000$ m. It treats the 8849 m elevation label as a geopotential input. Geometric elevation differs slightly. These are reference conditions without weather or humidity corrections.

With lapse rate $L=0.0065$ K/m, integrate $dp_b/dh=-g_0p_b/(RT)$ with $g_0=9.80665$ m/s² to get

$$
T=288.15-0.0065h,\qquad
p_b=101325\left(\frac{T}{288.15}\right)^{9.80665/(287.05\cdot0.0065)},
\qquad
\rho=\frac{p_b}{287.05T}.
$$

Air in the rigid reservoir is held at this local temperature for the entire discharge. **The 0 m designer is 5 K cooler than the indoor bench.** Both start 930 Pa above their respective ambient pressures in this comparison.

| Height (m) | Temperature (K) | Ambient (Pa) | Density (kg/m³) | Excess (mg) | Initial flow (mg/s) | 99% time (ms) |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 288.15 | 101325 | 1.22501 | 2.24873 | 38.17458 | 106.00962 |
| 3000 | 268.65 | 70108 | 0.90913 | 2.41195 | 32.88161 | 131.99526 |
| 8849 | 230.6315 | 31439 | 0.47489 | 2.80955 | 23.75107 | 212.78294 |
| 9000 | 229.65 | 30742 | 0.46635 | 2.82156 | 23.53593 | 215.64242 |

At 9000 m the [published geopotential table](https://ntrs.nasa.gov/api/citations/19770009539/downloads/19770009539.pdf#page=71) independently gives 229.65 K, about 307.42 hPa and 0.46635 kg/m³. This checks the atmosphere calculation alone.

At fixed initial gauge pressure $d$, the excess mass $Vd/(RT)$ increases as the gas cools. Meanwhile the initial flow falls, approximately as $C_d A\sqrt{2\rho d}$ at small $d/p_b$. Both effects lengthen the release. At 8849 m only 62.2% of the sea-level initial flow remains while the excess mass rises by 24.9%. The resulting 99% clock is 2.007 times as long.

## Independent calculation

Run with Python 3. The snippet uses the stiffness eigenvalues and the [integrated isothermal clock](MODEL_REVIEW.md#independent-discharge-clock) instead of stepping the oscillator or sampling a discharge history. All four examples remain subsonic because the smallest $p_b/(p_b+d)$ exceeds 0.97, well above the sonic threshold of 0.5283. The polynomial here applies to that branch with $\gamma=1.4$.

```python
from math import expm1, hypot, log1p, pi, sqrt

def modes(m, k1, k2, kc):
    center = (k1 + k2)/2 + kc
    split = hypot((k1 - k2)/2, kc)
    return tuple(sqrt(k/m)/(2*pi) for k in (center-split, center+split))

def release(h):
    assert 0 <= h <= 9000
    R, L, g = 287.05, 0.0065, 9.80665
    T = 288.15 - L*h
    pb = 101325*(T/288.15)**(g/(R*L))
    V, A, cd, d = 200e-6, 1e-6, 0.8, 930
    def H(dp):
        y = sqrt(expm1((2/7)*log1p(dp/pb)))
        return sqrt(7)*(y + 2*y**3/3 + y**5/5)
    t99 = V*(H(d)-H(0.01*d))/(cd*A*sqrt(R*T))
    r = pb/(pb+d)
    q0 = cd*A*(pb+d)*sqrt(7*(r**(10/7)-r**(12/7))/(R*T))
    return T, pb, pb/(R*T), d*V/(R*T)*1e6, q0*1e6, t99*1000

print(modes(0.00015, 72, 64, 28))
for h in (0, 3000, 8849, 9000):
    print(h, release(h))
```

The first output is the frequency pair in Hz. The remaining rows follow the table's column order. These are consistency checks on equations and unit conversions. Empirical validation would require independent pressure, flow, displacement and calibrated acoustic observations on a physical apparatus.
