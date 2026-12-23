# What the model can predict

[Research overview](../RESEARCH.md) · [Simulation](../SIMULATION.md) · [Verification](../VERIFICATION.md) · [Metrology](../METROLOGY.md) · [Audio](../AUDIO.md)

**The strongest quantitative result is discharge time under a specified gas law, thermal closure and aperture.** It has an independent mathematical check down to fractions of a microsecond. The largest physical uncertainty here is whether those assumptions describe the source. The jet and sound stages add hypotheses that need separate measurements.

This review compares the Linux x86-64 **v0.9.0-rc.3** quick command with the corrected source in this tree. Numbers below are calculated or simulated unless explicitly identified as experimental. Decimal places support regression testing. They carry no implication of laboratory precision.

| Question | Evidence and limits |
| --- | --- |
| Which gas is being simulated? | [Definition and assumptions](#definition-and-assumptions) |
| When does the release reach 99%? | [Independent discharge clock](#independent-discharge-clock) |
| What was wrong in the released build? | [Numerical findings](#numerical-findings) |
| What controls uncertainty? | [Identifiability and physical limits](#identifiability-and-physical-limits) |
| Does the model sustain flutter? | [Oscillator and energy](#oscillator-and-energy) |
| What does the listener hear? | [Pressure and playback](#pressure-and-playback) |
| How strong are the field tests? | [Field verification](#field-verification) |
| How can these results be challenged? | [Reproduction and validation](#reproduction-and-validation) |

## Definition and assumptions

The [Rust RP-1 event](../../crates/fart-core/src/rp1.rs) and [Go definition](../../internal/referencepfft/rp1.go) specify masses of nitrogen, oxygen and carbon dioxide, component heat capacities and gas constants. A mass-weighted mixture determines $R$ and $c_v$. The [quick morphology](../../crates/fart-core/src/acoustics.rs) uses one air surrogate with $R=287.05$ and $c_v=717.625$ J/(kg K), so $\gamma=1+R/c_v=1.4$. Its default shares the RP-1 nominal geometry, temperature and pressure. The component inventory and fractional step limits differ. For reproducibility record the command, preset, gas, numerical policy and version alongside the reference ID.

The [Rust reservoir path](../../crates/fart-core/src/blowdown.rs) and [Go path](../../internal/coupledblowdown/accurate_path.go) assume a well-mixed, calorically perfect gas in a rigid volume $V$. The outflow carries the instantaneous composition and specific stagnation enthalpy $c_pT$. With $m$ retained and $\dot m<0$, the first law is

$$
\frac{d}{dt}(m c_v T)=\dot Q_{\rm heat}+c_p T\dot m.
$$

Zero heat input gives $d\ln T=(\gamma-1)d\ln m$. Isothermal discharge instead requires $\dot Q_{\rm heat}=-RT\dot m>0$. Writing $x=m/m_0$ gives $p=p_0 x^n$, $T=T_0 x^{n-1}$, with $n=1$ or $\gamma$ respectively for isothermal or adiabatic discharge. The ideal equalization mass is $m_e=m_0(p_b/p_0)^{1/n}$. The fraction released is $(m_0-m)/(m_0-m_e)$. Thus 100% means removal of the **excess** above equilibrium. Most gas can remain in the tank.

The [restriction](../../crates/fart-core/src/restriction/flow.rs) treats each instant as steady isentropic expansion to the back pressure or the sonic throat. This approximation requires a nearly uniform upstream stagnation state. An isothermal tank and adiabatic nozzle involve different control volumes. The underlying relations are tabulated in [NACA Report 1135, Equations, Tables, and Charts for Compressible Flow](https://ntrs.nasa.gov/api/citations/19930091059/downloads/19930091059.pdf) and derived for mass flow by [NASA Glenn](https://www.grc.nasa.gov/www/BGH/mflchk.html). Applying one discharge coefficient $C_d$ to a transient aperture is an additional modeling choice.

## Independent discharge clock

For absolute pressures $p>p_b>0$, put $r=p_b/p$, $\alpha=(\gamma-1)/\gamma$ and $r_*=(2/(\gamma+1))^{1/\alpha}$. Positive mass outflow is

$$
q=-\dot m=\frac{C_d A p}{\sqrt{RT}}\Phi(r),\qquad
\Phi(r)=
\begin{cases}
\sqrt{2/\alpha}\ r^{1/\gamma}\sqrt{1-r^\alpha},& r>r_* \\
\sqrt{\gamma}\ (2/(\gamma+1))^{(\gamma+1)/(2(\gamma-1))},& r\le r_* .
\end{cases}
$$

For constant $T,A,C_d$ define $S=V/(C_d A\sqrt{RT})$, in seconds. Since $dm=V\,dp/(RT)$, the positive time **remaining** at pressure $p$ is $S\int_{p_b}^p dp'/(p'\Phi(p_b/p'))$. On the subsonic branch let $y^2=(p/p_b)^\alpha-1$. Then

$$
\frac{dp}{p\Phi}=\sqrt{2/\alpha}\,(1+y^2)^{1/(\gamma-1)-1/2}\,dy .
$$

For $\gamma=7/5$ the exponent is exactly two. The apparent endpoint singularity disappears. Define $\eta=\ln(p/p_b)$, $\eta_*=-\ln r_*$, $y=\sqrt{\exp(\alpha\min(\eta,\eta_*))-1}$ and $\Phi_*=\Phi(r_*)$. Integrating across both branches gives the dimensionless remaining clock

$$
H(\eta)=\sqrt7\left(y+\frac{2y^3}{3}+\frac{y^5}{5}\right)+
\frac{\max(0,\eta-\eta_*)}{\Phi_*}.
$$

For fraction $f$ released, $p_f=p_b+(1-f)(p_0-p_b)$ and $t_f=S[H(\eta_0)-H(\eta_f)]$. This derivation uses no time stepping. The [diagnostic implementation](../../crates/fart-core/src/diagnostics.rs) uses the fraction $(H_L-H_f)/(H_L-H_R)$ of the observed time between adjacent samples bracketing $p_f$. It evaluates small ratios with `ln_1p` and `exp_m1`, treats the solver's pressure-tolerance endpoint as equilibrium, and leaves unreached milestones absent. This preserves the recorded clock, including any bias in a legacy history. Other gas exponents, thermal closures and compliant geometries retain linear mass interpolation.

## Numerical findings

Default inputs are $V=10^{-4}$ m³, $A=10^{-6}$ m², $C_d=0.8$, $T=293.15$ K, $p_b=101325$ Pa and $p_0-p_b=930$ Pa. The excess mass is 1.105186 mg. Its isothermal replacement heat is $RT(m_0-m_e)=V(p_0-p_b)=0.093$ J. That is a testable thermal requirement even for a very short release.

| Fraction of excess released | rc.3 quick (ms) | Independent clock (ms) | rc.3 excess time (ms) |
| --- | ---: | ---: | ---: |
| 90% | 40.106095 | 39.926674 | 0.179421 |
| 99% | 53.562268 | 52.550838 | 1.011429 |
| 99.9% | 57.906433 | 56.542894 | 1.363539 |
| Equalization | 58.389119 | 58.389119 | 0.000000 |

**Why the endpoint was right while the milestones drifted.** The [adaptive quadrature](../../internal/coupledblowdown/accurate_quadrature.go) and its Rust counterpart resolve the total integral. Interpolation between retained samples is a separate operation. Near equalization $q\sim C_d A\sqrt{2p_b/V}\sqrt{m-m_e}$ for isothermal flow. Remaining time scales as the square root of remaining excess, so linear mass interpolation systematically places late events too late. The [Rust regression](../../crates/fart-core/tests/wave5_physics.rs) independently integrates $dm/q$ by composite Simpson quadrature in $w=\sqrt{(p-p_b)/(p_0-p_b)}$, split at choking. It checks all five intensity presets to $10^{-10}$ s using both full histories and endpoints alone. [Go reference tests](../../internal/coupledblowdown/reference_test.go) supply additional independent time solutions.

**A second error affected the strongest preset.** Level 5 starts at 211325 Pa. The sonic-to-subsonic transition is near 191.8 kPa. A fractional step cap of 0.0005 requires $\lceil\ln(p_b/p_0)/\ln(0.9995)\rceil=1470$ intervals. At 15 evaluations each, even the minimum 22050 exceeds the previous budget of 20000. The rc.3 accurate and legacy fields both reported 0.950204233 s after a silent fallback. The independent clock gives **0.964385989 s**. The [quick service](../../crates/fart-services/src/quick.rs) and [renderer](../../crates/fart-core/src/acoustics.rs) now budget 40000 and surface solver errors. The default legacy clock remains a separate approximation at 50.574636 ms, 13.38% low.

**Vacuum is a boundary test.** The exterior sound buffer is identically zero. Internally a 1 Pa floor keeps the gas-flow calculation finite. After 2048 full withdrawals, $m/m_0=0.9995^{2048}=0.35906$, so the observed duration is a cutoff and all three milestones stay absent. The constant choked solution gives $t=-S\ln(m/m_0)/\Phi_*=0.644577$ s for the default vacuum run. A continuum nozzle near very low pressure would also need a rarefaction check. No claim about propagation through a solid follows from silence in the gas.

## Identifiability and physical limits

At fixed pressure ratio and gas properties the entire isothermal clock scales as $V/(C_d A\sqrt{RT})$. Doubling the area while halving $C_d$ leaves the pressure history invariant. A pressure trace alone cannot identify both. Measure area independently or report the combined conductance $C_d A$. For small $\Delta p=p_0-p_b$,

$$
t_e \sim \frac{V}{C_d A}\sqrt{\frac{2\Delta p}{RTp_b}}.
$$

At fixed $p_b$ the local log sensitivities to $V,C_d,A,T,\Delta p$ are $1,-1,-1,-1/2,1/2$ respectively. Since $\Delta p$ is a small difference of two absolute pressures, uncertainty in the pressure difference and its covariance with ambient pressure matter. A single differential transducer makes this distinction easier to verify. The [four-corner sweep](../../crates/fart-core/src/diagnostics.rs) gives 37.105–77.852 ms across two thermal closures and $C_d\in\{0.6,0.9\}$ for the default. It is a conditional sensitivity range. No probabilities, aperture uncertainty or instrument errors enter it. Incomplete central discharges or missing corners now suppress that range.

For an opening with zero resting area and $A\sim C(p-p_b)$, set $z=m-m_e$ and $\kappa=(dp/dm)_e$. The low-speed flux gives $\dot z\sim-Kz^{3/2}$ with $K=C_d C\kappa\sqrt{2\rho_e\kappa}$. Consequently $z^{-1/2}$ grows asymptotically at rate $K/2$. Mathematical equalization takes infinite time. Applying that slope to the entire release, as in the compliant tail estimate, extrapolates beyond its local derivation. A better check fits the late slope and reports the time of entry into that regime separately.

The default acoustic crossing time $V^{1/3}/a$ is 0.23% of discharge duration, supporting a spatially lumped tank away from startup. Initial exit Mach is 0.114. The reported Reynolds number of 2969 uses the **reservoir** density, exit speed, geometric diameter 1.128 mm and assumed viscosity $1.81\times10^{-5}$ Pa s. Geometry and boundary layers still control losses. A nominal Helmholtz frequency of 176 Hz uses an assumed effective neck length of 1.7 radii. It has no measured transfer function here.

The [exterior estimate](../../crates/fart-core/src/acoustics.rs) integrates exit speed to get a stroke ratio $L/D=1015.44$. [Gharib, Rambod and Shariff (1998)](https://doi.org/10.1017/S0022112097008410) observed a formation number around 3.6–4.5 in their piston-cylinder experiments. The code's $\min(1,4/(L/D))=0.00394$ translates this analogy into a fraction of stroke. Reading it as measured vortex mass, circulation or energy would require a separate entrainment model. Likewise the 69.96 mm reach comes from a cap of $62D$, with no resolved centerline velocity field.

## Oscillator and energy

[Ishizaka and Flanagan (1972)](https://doi.org/10.1002/j.1538-7305.1972.tb02651.x) studied coupled masses in a specific vocal-fold and airway system. The [renderer](../../crates/fart-core/src/acoustics.rs) borrows a mechanical topology. It first solves the reservoir history with fixed area, then drives two masses from pressure and modulates an acoustic volume-flow proxy. The mass balance never receives the modulated flow. Integrating that proxy cannot certify how much gas exited.

For two equal masses $\mu$, uncoupled springs $k_1,k_2$ and coupling $k_c$, the undamped, unforced eigenfrequencies follow from the two eigenvalues of the stiffness matrix,

$$
f_\pm=\frac{1}{2\pi}\sqrt{\frac{k_1+k_2+2k_c\pm\sqrt{(k_1-k_2)^2+4k_c^2}}{2\mu}} .
$$

With $\mu=0.00011$ kg and $(k_1,k_2,k_c)=(72,64,28)$ N/m, these are **124.87 and 169.17 Hz**. The serialized `fundamental_flutter_hz` is $\sqrt{k_1/\mu}/(2\pi)=128.76$ Hz, the first spring in isolation. Measured pitch would require spectral analysis of the driven response. The current `self_oscillation_detected` criterion accepts four sign crossings and pressure RMS above 1 µPa. A decaying transient can satisfy both.

In Wave 3 (`rc.8`), `fart-core/src/acoustics.rs` implemented RK4 mechanical
energy tracking $E=\mu(v_1^2+v_2^2)/2+(k_1x_1^2+k_2x_2^2+k_c(x_1-x_2)^2)/2$
with explicit `MechanicalEnergyLedger` terms ($\Delta E$, $W_{\rm drive}$,
$D_{\rm viscous}$, $D_{\rm contact}$, and residual) plus exact coupled damped
eigenmodes (`CoupledModalSummary`), verified under timestep refinement in
`wave3_physics_acoustics.rs`. Full limit-cycle bifurcation analysis under
constant upstream pressure remains a separate stability test beyond transient
discharge runs.

## Pressure and playback

For an acoustically compact volume source in a homogeneous, quiescent free field, the monopole pressure is $p'(r,t)=\rho_\infty\dot Q(t-r/a)/(4\pi r)$, with $Q$ in m³/s. See the [compact source derivation, §2.2](https://publications.lib.chalmers.se/records/fulltext/251306/251306.pdf#page=26). The implementation omits the common propagation delay, differentiates sampled volume flow and bounds distance below by 5 cm. A constant delay preserves stationary amplitude. Synchronizing multiple observers would require restoring phase. At 169 Hz and aperture radius 0.564 mm, $ka\approx0.00175$ using 343 m/s sound speed. Compactness at that frequency says little about broadband turbulence or room reflections.

A reproducible check on rc.3 uses `quick --format json` at 48 kHz. At 1 m the modeled 0.511 mPa RMS gives $20\log_{10}(p_{\rm rms}/20\,\mu{\rm Pa})=28.148$ dB. At 2 m the prediction drops to 22.128 dB, the expected $-6.021$ dB. Both WAV digests were identical because the physical waveform is peak-normalized before fading and limiting. At 16 kHz the 1 m estimate was 28.037 dB. The 80 ms minimum clip also exceeds the 58.39 ms discharge. Always report observation window, sample rate and distinction between modeled pressure, normalized playback and diagnostic pitch mapping.

**Digital levels & aeroacoustic refinements.** The historical `true_peak_dbfs` field stores the maximum discrete sample magnitude in dBFS before PCM16 quantization. `fart-core` now additionally computes the 4× oversampled 48-tap polyphase FIR intersample true peak (`intersample_true_peak_dbfs`, ITU-R BS.1770-5 Annex 2) and enforces `<= -1.0 dBFS` on both discrete and intersample peaks alongside unweighted whole-buffer RMS `<= -18.0 dBFS`, RK4 mechanical valve energy conservation ledgers, exact coupled damped eigenmodes, and a monopole / Curle dipole / Lighthill quadrupole aeroacoustic decomposition. The `compliant` flag checks those local digital ceilings with a legacy `standard` string. [ITU-T H.872 §9.3.1](https://www.itu.int/rec/dologin_pub.asp?id=T-REC-H.872-202410-I%21%21PDF-E&lang=e&type=items#page=25) addresses integrated loudness over a 30-minute interval and true peak. [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I/en) defines the corresponding measurement algorithms. Neither the local digital checks nor the simulated pressure establishes standards conformity or the listener's actual sound exposure.

## Field verification

The [one-dimensional benchmarks](../../crates/fart-core/src/field.rs) and [three-dimensional tests](../../crates/fart-core/tests/wave13_field3d.rs) exercise separate solvers. They provide no spatial refinement evidence for the quick jet proxy.

| Current check | How to falsify a stronger claim |
| --- | --- |
| Sod pressure & full profile (`sod-shock-tube`, `wave16_field_gates.rs`) | Verified against exact Toro Riemann solution across `[100, 200, 400]` cells (catching wrong `gamma` and wrong `t_end` perturbations). Physical boundary layers, heat conduction, and viscosity remain outside Euler. |
| Periodic acoustic return & quarter-period wave (`acoustic-wave`) | `run_field_benchmark("acoustic-wave")` checks full-period return (`l1 < 1e-3`), exact mass/energy conservation (`< 1e-12`), and quarter-period traveling-wave accuracy (`q_l1 ≈ 1.78e-5 < 3.5e-4`, amplitude retention `99.3% > 80%`, falsifying flat `6.37e-4` and frozen `9.01e-4` fields for both HLLC and Rusanov). |
| Salari–Knupp forced Euler MMS (`manufactured-solution`, `wave16_field_gates.rs`) | Evaluates 2nd-order SSP-RK2 + MUSCL/minmod across `[32, 64, 128]` with an exact telescoping periodic source `S_i(t)` over 3-point Gauss-Legendre cell averages for `rho`, `mom`, and `E` (observed HLLC orders `1.75 / 1.91 / 1.91`, Rusanov `1.82 / 1.89 / 1.86`, conservation `< 1e-12`, and unforced `S = 0` error `> 20x` larger). Applies strictly to smooth periodic code verification, not discontinuous empirical datasets. |
| [3D slab decomposition](../../crates/fart-core/src/field3d.rs) | In-process partition comparisons test halo indexing. Distributed transport, process failure, load balance and scaling require actual multi-process experiments. |

## Reproduction and validation

From the repository root, the following checks exercise the independent clock and the two implementation families.

```sh
cargo test --locked -p fart-core --test wave5_physics
go test ./internal/coupledblowdown ./internal/referencepfft
cargo run --locked -p fart-cli -- quick --format json
cargo run --locked -p fart-cli -- quick --preset 5 --format json
cargo run --locked -p fart-cli -- quick --vacuum --format json
```

For experimental validation, start with an instrumented, non-biological air source. Archive volume and aperture metrology, synchronized differential pressure, temperature, independent flow measurements, microphone calibration, geometry and raw recordings. For the default isothermal case, 99.9% release leaves **0.93 Pa** above ambient. If pressure uncertainty approaches that signal, report an interval or a censored crossing. Adiabatic mass conversion additionally needs temperature or a validated closure.

Fit conductance only on a prespecified subset. Hold out aperture, initial pressure and distance combinations. Compare pressure trajectories, milestone errors, integrated mass, angle-dependent spectra and distance decay against repeatability and calibration uncertainty. Evaluate the pressure model before normalizing any waveforms. A systematic residual versus pressure ratio would motivate testing variable discharge coefficient or heat transfer before adding complexity to the oscillator. Until those measurements exist, reproducible numerical agreement is the evidentiary limit.
