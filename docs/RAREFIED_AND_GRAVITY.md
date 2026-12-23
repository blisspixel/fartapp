# Rarefied Gas Dynamics & Strong-Gravity Scales

[Research index](research/README.md) · [Verification plan](VERIFICATION.md) · [Universality criteria](UNIVERSALITY.md)

Documentation for Wave C2 rarefied boundary regimes (`#107`) and astrophysical /
strong-gravity scale extensions (`#108`).

## Rarefied & MEMS regimes (`#107`, `fart expand pack rarefied`)

Implemented in `crates/fart-core/src/rarefied.rs` and exposed via `fart expand pack rarefied`
and MCP `expand_rarefied`:

- **Continuum & slip flow (`0 <= Kn < 0.1`):** Applies first-order Maxwell velocity slip
  ($1 + 4\frac{2-\sigma_v}{\sigma_v}\mathrm{Kn}$) and Smoluchowski temperature-jump factors
  to orifice and short-channel conductance. The slip correction vanishes identically as
  $\mathrm{Kn} \to 0$.
- **Free-molecular effusion & Clausing (`Kn >= 10`):** Evaluates
  $\dot{m} = W(L/R)\,(p - p_{\text{amb}})\,A / \sqrt{2\pi R_s T}$, where the transmission
  probability $W(L/R)$ solves Clausing's (1932) integral equation numerically ($W = 1$ for
  a thin orifice; $W(1) \approx 0.672$, $W(5) \approx 0.311$, $W(10) \approx 0.191$).
- **Seeded TPMC cross-check (`--tpmc --seed`):** Independent Philox4x32-seeded collisionless
  cosine-law test-particle Monte Carlo verifier for cylindrical channels (inspired by CERN's
  MolFlow+ "particles fly independently" method, not a MolFlow port).
- **Honest transitional & quantum refusals:** The transitional regime ($0.1 \le \mathrm{Kn} < 10$)
  refuses slip and effusion approximations and requires DSMC. The `cryo-he-lhc-beamline` preset
  refuses classical blowdown and notes the two-fluid helium II model as conceptual context only
  with zero solver claim. MEMS presets (`mems-micro-orifice`, `mems-squeeze-film-reed`) exercise
  microscale slip and wet squeeze-film scales.

## Strong gravity & astrophysical scales (`#108`, `fart expand pack strong-gravity|stellar --parker`)

Implemented in `crates/fart-core/src/strong_gravity.rs` and exposed via
`fart expand pack strong-gravity` / `stellar --parker` and MCP `expand_strong_gravity`:

- **Schwarzschild static-observer equivalence (`r / r_s > 1`):** Local source physics stays
  unchanged in proper time while distant observer clock duration stretches by $1/\alpha$ and
  audio pitch shifts by $\alpha = \sqrt{1 - r_s / r}$ ($r_s = 2GM/c^2$), emitting a deterministic
  `distant_audio_sha256` derived from `local_audio_sha256` and $r/r_s$.
- **Horizon & tidal refusals:** Coordinates at or inside the Schwarzschild horizon
  ($r/r_s \le 1$) are refused explicitly; radial tidal acceleration
  $\Delta a = 2GM\ell/r^3 \propto 1/M^2$ refuses continuum containment when $\Delta a$ exceeds the
  containment ceiling (stellar-mass `10 M_sun` fails at $r/r_s = 2$ while supermassive `4.3e6 M_sun`
  passes at the same $r/r_s = 2$). No claim is made about horizon interiors or quantum gravity.
- **Parker isothermal coronal wind (`stellar --parker`):** Solves Parker's (1958) transonic
  wind equation $M^2 - \ln M^2 = 4\ln(r/r_c) + 4r_c/r - 3$ across subsonic ($r < r_c$),
  exact sonic ($r = r_c = GM/(2a^2)$, $M = 1$), and supersonic ($r > r_c$) zones as a
  gravitational De Laval nozzle, checking $a < c/\sqrt{3}$.
