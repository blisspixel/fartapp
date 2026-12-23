# Validation dataset plan & model credibility framework

[Research index](README.md) · [Verification plan](../VERIFICATION.md) · [Quantitative model review](MODEL_REVIEW.md)

This document records the project's empirical validation plan and
NASA-STD-7009B Appendix E credibility self-assessment structure (`#102`).
No label or table in this plan claims NASA, NIST, aerospace, medical, or
regulatory approval or endorsement; NASA-STD-7009B is cited strictly as a
public methodology reference per [docs/VERIFICATION.md](../VERIFICATION.md).

## Quantitative validation equation

For every declared observable $y$, model-vs-observation discrepancy and total
validation uncertainty follow:

$$E = \big|\bar y_{\text{model}} - \bar y_{\text{exp}}\big|, \qquad u_{\text{val}} = \sqrt{u_{\text{num}}^2 + u_{\text{input}}^2 + u_{\text{exp}}^2},$$

with candidate acceptance gated on $E \le k \, u_{\text{val}}$ ($k = 2$ for
nominal 95% coverage) inside an explicitly stated parameter envelope. Model
evaluation always precedes acoustic waveform normalization (`HUM-001`,
[docs/AUDIO.md](../AUDIO.md)); normalizing audio before evaluating physical
observables invalidates energy and pressure comparisons.

## Primary physical bench path

Consistent with [MODEL_REVIEW.md](MODEL_REVIEW.md#reproduction-and-validation), the
primary validation path is a **non-biological instrumented orifice and compliant
mucosa/elastomer bench rig** equipped with:

1. Upstream reservoir static pressure transducer (separating isothermal/adiabatic clock scaling),
2. Downstream calibrated microphone or laser vibrometer (removing the unidentifiable $C_d \cdot A$ product when paired with flow timing), and
3. Synthetic dry/humid gas feeds (N2, CO2, H2/He surrogate) eliminating human subject calibration uncertainty.

No user audio or pressure recordings are ever collected automatically or transmitted
off-device; any experimental CSV or WAV inspected via CLI stays local on disk.

## Public dataset inventory (what each constrains and cannot constrain)

| Dataset / citation | Observable constrained | What it cannot constrain (nonclaims) | Role in F.A.R.T. Lab |
| --- | --- | --- | --- |
| Suarez et al. (1997), *Am J Physiol* 272:G1028; Tomlin, Lowis & Read (1991), *Gut* 32:665 | Bulk gas component distribution spread (~74% H2+CO2+CH4; teaching default bounds for `gas.flatus-mixture/v1`) | Daily volumes in Tomlin do not calibrate per-passage transient flow rate or individual clinical anatomy | Input composition bounds & Dirichlet priors (`#100`) |
| Sensors (2022) 22:838 GC-TCD protocol | Representative measurement RMS errors (`O2 0.8%`, `N2 0.9%`, `CO2 0.14%`, `CH4 0.11%`, `H2 0.26%`) | Tissue mechanics, orifice area $A$, discharge coefficient $C_d$, or wet mucus adhesion | Input pedigree uncertainty floor (`GcTcdUncertaintySpec`) |
| Levitt et al. (1998), *Gut* 43:100; Oblizajek et al. (2019), *Neurogastroenterol Motil* | Population passage volume spread (`107 ± 8.1 mL`), resting/squeeze high-resolution manometry pressure envelopes | Dynamic valve gap $h(t)$, orifice area, or aeroacoustic pitch of any simulated preset | Qualitative range checks only; never inverse calibration |
| Bassotti, Germani & Morelli (1996), *Dig Dis Sci* | Temporal ordering between colonic propagated contraction pressure rise and sphincter relaxation | Instantaneous $C_d A(t)$ or limit-cycle waveform shape | Upstream pressure drive timing sanity target (`#99`) |
| Chan, Titze & Titze (1997), *JASA* (physical mucosa model) | Onset pressure band (`0.13–0.34 kPa` on `11 mm` fold) and monotonic increase of $p_{\text{th}}$ with mucosal fluid viscosity $\mu_f$ | Human biological sphincter equivalence or post-contact mucosal rupture | Non-biological qualitative trend & threshold target (`#99`, `#101`) |
| Murugappan et al. (2010), *JASA* 127:2578 (ex vivo porcine larynx) | Qualitative spectral harmonic suppression, jitter/shimmer, and subharmonic chaos as surface liquid viscosity increases | Quantitative human anorectal mucosal stiffness or droplet breakup thresholds | Stage A wet-film spectral sensitivity direction (`#101`) |
| Laudato, Zea & Sundström (2024), *JASA* | Peak acoustic power in post-buckling regime of collapsible flexible tubes | Detailed 3D turbulent acoustic spectra | Qualitative target for optional `StarlingTubeLaw` (`#99`) |

## Model credibility table (NASA-STD-7009B Appendix E self-assessment)

Every built-in model registered in [`crates/fart-services/src/capability.rs`](../../crates/fart-services/src/capability.rs)
publishes an eight-factor self-assessment record in
[`crates/fart-services/src/credibility.rs`](../../crates/fart-services/src/credibility.rs),
enforced in CI so no new model can register without all eight factors:

1. **Data Pedigree** (Development)
2. **Verification** (Development)
3. **Validation** (Development)
4. **Development Technical Review** (Development)
5. **Use Assessment** (Use)
6. **Input Pedigree** (Use)
7. **Uncertainty Characterization** (Use)
8. **Results Robustness** (Use)

Inspect the machine-readable JSON, RFC-4180 CSV, or human summary locally at any time:

```sh
fart model credibility
fart model credibility --format csv
fart doctor --view research
```

For variance-based global sensitivity (Saltelli first-order $S_i$, Jansen total-order
$S_{T_i}$, 95% bootstrap confidence intervals, and Kucherenko-Song derivative screening $\nu_i$):

```sh
fart bench sensitivity --observable clock-log --samples 2048 --seed 777
fart bench sensitivity --observable onset --samples 128 --seed 19
```
