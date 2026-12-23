# The open lab

[Install](INSTALL.md) · [Workspaces walkthrough](WORKSPACES_WALKTHROUGH.md) · [Research index](research/README.md) · [Build and capture](NATIVE_ENCLOSURE.md)

## Start with a prediction

Reset, then pin the 100 mL run. Before changing anything, predict which plot will move if you double the tank volume. Try it. Double the opening too. The 99% release time returns to 52.55 ms. The initial mass flow doubles. The stopwatch has declined to comment.

Open **Response map**. Pick a point along a line of constant time. The clock depends on volume divided by effective opening at fixed initial pressure. Try changing the coefficient, then find the old time on the new map. Only the marked conditions have stored histories.

![Volume and opening map of release time with selectable solutions and equal-time contours](../docs/media/readme/map.png)

Use **Live Solve** (`Discharge`) to dispatch a background-thread off-grid solve directly through `fart` without blocking playback or the UI. Use **Pin run** (P), **Restore pin** (R), **Undo** (Z) and **Depth** (D) to cycle **Explorer**, **Lab**, and **Research** views over the exact same pinned run digest — Explorer shows a large Square-vs-Circle race and common-scale flow meter with zero arithmetic required, Lab shows linked curves and the live spectrogram probe, and Research shows solver residuals, a keyboard-navigable sample data table, and **Copy Worksheet** (`fart.worksheet/v1`) export. Drag across the plots to compare instants. Dots mark solver samples. Between samples the cursor interpolates mass flow linearly and gauge pressure in square-root space, anchored at the 90% and 99% milestones. Comma and period move the cursor. CSV keeps the original samples. See the [display audit](research/INSTRUMENT_DESIGN.md). Space runs the display. M toggles sound. Lower device volume before enabling it. **Hear A / B** plays the pinned and current sounds. Open the top-right **gear icon (Settings)** to switch Theme (System, Light, Dark, WCAG AAA High Contrast), toggle **Humor & Fun Mode** on or off (kept inside Settings rather than on the top menu row), pick a perceptually uniform scientific colormap (Cividis [CVD-safe default], Viridis, Magma), toggle Reduced Motion, +12% Large Text, or **SI / Imperial display-only units** (with `Copy CLI`, CSV export, and `record_sha256` digests strictly unchanged in SI), apply optional **User Presets** (`Player`, `Student`, `Lab Pro`, `Propulsion`, `Educator`, `Researcher`, `Accessible`), switch Workbench Depth, or press **`Ctrl+K` (`Cmd+K`)** to jump anywhere across the **five fixed task workspaces** (`Play & Missions`, `Lab & Bench`, `Analyze`, `Library & Cases`, `Settings`) — all persisted locally without changing any physics or audio.

Explore the [valve designer](DESIGNER.md) for moving flaps, material settings and the summit challenge.

## Pick a question

| Activity | What to try |
| --- | --- |
| Free play | Cycle to Last call and land between 78 and 80 ms. Try Photo finish with a different initial flow, then Perfect alibi with different hardware. Use Hint if stuck. |
| [Pier 9](DOCK.md) | Choose one more sensor before signing off on a maintenance ticket. The desktop reads the same public steps as the terminal. |
| [Inference](research/EXPERIMENT_DESIGN.md) | Predict a fourth time from three observations. Look for a case where the prediction succeeds and the inferred geometry is wrong. |
| Flight | Match the ring with live `Pe`/`Ap` orbit markers, eccentricity, velocity vector, and launch exhaust plume; change payload, then enable the fictional assist and find the escape boundary. |
| Scale | Compare energy orders of magnitude. Check which values would change if you doubled the courier mass. |
| Relay | Match three phases modulo five in a fictional world without sound or spatial motion. |
| **Missions** (`Play & Missions`) | Inspect 5 Escape-Earth ascent missions (`cold-gas`, `methalox`, `ntr-h2` on Earth/Moon/Mars) and 3 What-If budgets (`containment`, `15kt`, `planet-binding`) with Delta-v / mass comparison ladders, `Copy CLI`, and zero-telemetry Local Lab Progress tracking. |
| [Replays](NATIVE_ENCLOSURE.md) | Rotate the illustrative plume, compare the original five runs and save a picture. |
| **Constants & Nozzle** (`Lab & Bench`) and **Enclosure Modes** (`Library & Cases`) | Explore **Multiverse Fundamental Constants** (Earth CODATA SI default plus Mars, Moon vacuum, Titan, CERN LHC Cryo-He UHV, Gamow slow-light `c`, High-G, Hot-Boltzmann, and custom boundary probes), play the 6 modeled **Soundboard** presets, **5 Planetary Voices** (`earth-sea-level`, `everest-8849m`, `mars-jezero`, `titan-surface`, `moon-vacuum`), or **5-Gas Voices** (`air`, `helium-he`, `methane-ch4`, `co2`, `sf6` via `fart universe gases`) with live 64-bar waveforms (Humor changes the caption only), switch the **Nozzle** hub between **Cutaway** (Mach-colored 33-station bell + `P0/Pb` normal-shock sweep + live off-atlas Rust `P0` solving + Redlich–Kwong `Z` + Hohmann table), **Ascent**, and **9×9 Porkchop**, and inspect **Enclosure Modes**. |
| **Lab Visuals** (`Analyze`) | Inspect pure-Rust **Schlieren CFD** (`HLLC` vs `Rusanov` Sod shock tube + `sod-shock-tube` / `axisymmetric-puff` benchmarks), **Mic Array** (DAS/CSM localization + 9-mic SPL bars), **Credibility & UQ** (12-model NASA-STD-7009B matrix + Sobol `S_i`/`S_Ti` + `Cd*A` note), and **Extremes** (Rarefied slip flow + Schwarzschild strong gravity). |

The free sandbox and optional objectives draw on the [choice of play modes](https://store.steampowered.com/app/220200/?l=english) and [mission criteria](https://store.steampowered.com/app/283740/Kerbal_Space_Program_Making_History_Expansion/) in Kerbal Space Program. The [Swirltran gallery](https://github.com/pueo-labs/swirltran/blob/main/docs/gallery.md) inspired the use of multiple views of a computed result.

If the pinned run makes a challenge impossible on the desktop grid, **Repin** offers a solvable reference. The current experiment stays in place. [Mission examples](research/MISSIONS.md) explain the science behind different solutions.
For the complete answer key, `fart bench missions` prints the grid and winning indices. Each row holds the four bench inputs, release time in seconds and initial mass flow in kg/s. Indices start at zero. Last call has one list. Photo finish and Perfect alibi have a list for each pin.

## Solve backward

Run `fart bench solve 150mL auto 0.8 930Pa 79ms --uncertainty 0.5ms` to find the opening that gives a 79 ms release along with its exact feasible interval. Replace exactly one of volume, opening, coefficient, gauge pressure or time with `auto`. For deeper offline analysis, use `fart bench bellows` (moving-boundary `p dV` thermodynamics), `fart bench spectrum` (Parseval-verified Bluestein/radix-2 PSD and 4× intersample true peak), `fart bench fit` (four-clock Cholesky/QR/SVD identifiability and GUM uncertainty propagation), `fart bench worksheet` (declarative reproducible scientific DAG notebooks), and `fart calc` (exact rational unit conversions with gauge/absolute and interval guards, correlated GUM propagation, multi-branch Mach-area roots, feasible intervals, and Levenberg-Marquardt trace fitting with prediction bands). The [calculation guide](research/NUMERICAL_METHODS.md) shows the units, limits and independent check.

## Audit your run

Use **Export CSV** for the time series and **Copy CLI** to reproduce a setting. The [Rust bench](../crates/fart-services/src/bench.rs) accepts volume in mL (50–200), opening in mm² (0.5–2), dimensionless discharge coefficient (0.6–0.9) and gauge pressure in Pa (350–4200), in that order.

```sh
fart bench 100 1 0.8 930 --wav puff.wav > run.json
```

The desktop ships 7 × 7 × 4 × 4 individually solved settings. The CLI also accepts intermediate inputs. The [build audit](../scripts/bench_audit.py) compares both milestone times with an [integrated clock](research/MODEL_REVIEW.md#independent-discharge-clock) to 10 ns and checks excess mass and mass balance to 1 pg. These tolerances test agreement under shared assumptions. They say nothing about physical instrument accuracy.

The 96-column spectrogram measures synthesized 48 kHz mono PCM16. Each centered 32 ms periodic Hann window has 1536 samples, with zero padding outside the clip. For bins 1 through 64, the amplitude is four times the DFT magnitude divided by 1536 after scaling signed counts by 32768. Color encodes 20 log₁₀ of this amplitude from −80 to 0 dBFS. The 31.25 Hz bin spacing does not guarantee resolution of nearby tones. Edge windows can attenuate short events. [Audio study](research/SOUND_AND_SIGHT.md) explains why playback level needs separate calibration.

## Send a parcel

![Six-gram courier on a bound orbit](../docs/media/readme/flight.png)

Transfer the magnitude of the modeled lab impulse J to a point mass m initially at rest at radius 20 m. The tangent speed is J/m plus an optional fictional 5 mm/s assist. Silt has radius 10 m and gravitational parameter μ = 0.001 m³/s². The vacuum trajectory uses an equivalent instantaneous kick. Sound comes from the air experiment.

Using [two-body mechanics](https://openstax.org/books/university-physics-volume-1/pages/13-key-equations), define $q=v^2r_0/\mu$. With angle measured from launch, conservation of specific angular momentum $r_0v$ and energy gives

$$
r(\theta)=\frac{r_0q}{1+(q-1)\cos\theta},\qquad e=|q-1|.
$$

Contact ends a path at the surface. Escape begins at $q=2$. The ring requires $|q-1|\leq0.1$. The animation advances by angle and crops the path. Except on a circular orbit, equal angular steps can take different times because $dt/d\theta=r^2/(r_0v)$. At default conditions a 4 g courier receives about 28.91 µN·s, giving 7.23 mm/s against a circular 7.07 mm/s. With the 5 mm/s assist the same courier reaches 12.23 mm/s, above the 10 mm/s escape speed.

Scale fixes the reference payload at 4 g. Compare $J^2/(2m)$ with $m\mu/r_0$ to escape from rest, the integrated jet energy and 9.80665 J to raise 1 kg by 1 m under standard gravity. For an ideal uniform sphere integrate $G M(r)\,dM/r$ over concentric shells to get binding magnitude $3\mu^2/(5GR)$ using [CODATA G](https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf#page=44). The large comparison sphere has μ = 4 × 10¹⁴ m³/s² and radius 6.4 × 10⁶ m. These energy scales alone cannot predict energy transfer or physical outcomes.
