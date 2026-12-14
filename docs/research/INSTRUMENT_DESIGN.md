# Can you trust the picture?

[Research index](README.md) · [Open lab](../LAB.md) · [Three ways to investigate](WORKBENCH.md) · [Sound and sight](SOUND_AND_SIGHT.md)

A tug waits for the signal. Two vents finish together. Did they release the same amount of gas? The most important interaction is the moment a player reaches for another instrument. The lab should let a child point to the difference and a reviewer recover the source values behind it.

This is a design review and test plan. The numerical study below replays a display calculation against the bundled histories. The proposed interface checks still need evidence on each platform.

## A measurement error in the drawing layer

Set 100 mL, 1 mm², discharge coefficient 0.8 and 350 Pa above ambient. The ideal gas is at fixed temperature and volume during discharge. Subtracting the equilibrium mass from $m=pV/(RT)$ shows that the fraction of excess mass remaining equals the fraction of gauge pressure remaining. At the 99% release marker the pressure must therefore read **3.50 Pa**.

The [solver](../../crates/fart-core/src/diagnostics.rs) places this crossing at 32.235866 ms. The stored pressure history has just eight points. Its last interval starts at 22.924205 ms and 45.3560 Pa and ends near zero at 35.817466 ms. A straight line between them gives **12.5994 Pa** at the crossing. A correct solver can thus produce a misleading chart even when the displayed marker is exactly on time.

Near equalization, mass outflow scales approximately with the square root of gauge pressure. The [integrated clock](MODEL_REVIEW.md#independent-discharge-clock) explains why the square root varies almost linearly with remaining time. For a display fraction $f$ between sample times, try

$$
g(f) = \left[(1-f)\sqrt{g_0} + f\sqrt{g_1}\right]^2,
\qquad g=p-p_b.
$$

Use this approximation only for complete, monotonically decreasing traces in the fixed-area, rigid, isothermal air bench. Preserve the raw samples and their times. Draw intermediate vertices with the same evaluator used by the cursor. Show interpolated values with an approximation label. Reserve dots for actual samples. Never bridge missing observations or extend a truncated run to zero. Where available, evaluate the governing model directly.

### Reproduce the comparison

From the repository root, [prepare the desktop data](../NATIVE_ENCLOSURE.md#reproduce-the-screenshots), then run this Python check. It computes both competing display estimates from the same stored rows. The test cannot establish what a particular graphics driver or executable drew.

```python
import json
import math
from pathlib import Path

rows = json.loads(Path("native/godot/bench.json").read_text())["runs"]
assert len(rows) == 784
worst = [0.0, 0.0]
for row in rows:
    t = row["t99_s"]
    trace = row["trace"]
    a, b = next((a, b) for a, b in zip(trace, trace[1:]) if a[0] <= t <= b[0])
    f = (t - a[0]) / (b[0] - a[0])
    assert min(a[1], b[1]) >= -1e-8  # allow 0.00000001 Pa of roundoff
    left, right = (math.sqrt(max(0, p[1])) for p in (a, b))
    estimates = [a[1] + f * (b[1] - a[1]), (left + f * (right - left)) ** 2]
    for index, value in enumerate(estimates):
        residual = abs(value - 0.01 * row["overpressure_pa"])
        worst[index] = max(worst[index], residual)
print("Maximum absolute gauge error at t99 in Pa", worst)
assert worst[1] < 0.001
```

On the original 784-record grid the largest absolute error at this crossing was 9.09939 Pa for linear pressure and 0.00011631 Pa for the square-root estimate. The 350 Pa example used record prefix `6277aa27141d`. The 0.001 Pa target is a display regression tolerance at one milestone. It gives no error bound for other instants, flow, acoustic pressure or laboratory measurements.

The rc.6 cursor uses the square-root estimate with the known 90% and 99% crossings inserted as anchors. The smoke check exercises the 99% readout for all 784 runs. The comparison above isolates interpolation without those anchors.

**Native regression.** In the [studio](../../native/godot/scripts/studio.gd), select the example, seek programmatically to its unrounded 99% time and compare the cursor against 3.50 Pa. Inspect the curve independently at the same abscissa. It should cross the expected ordinate within one rendered pixel. Repeat at 930 Pa with a 9.30 Pa target, swap the pin, switch themes, then export. The raw CSV sample count, timestamps and record identity must survive every presentation change.

## What deserves visual emphasis

Use a neutral workspace with one strong focus indicator. Let an instrument occupy the largest region. Keep the run label, quantity, units and comparison visible while moving the cursor. Put a humorous line below the observation and let the player hide it. A decorative moon, rotating plume or celebration should never replace an axis or obscure a measured point.

| Question | Presentation | Acceptance test |
| --- | --- | --- |
| Which trace changed? | Aligned pressure and flow plots with one time ruler, direct labels and different line styles. Give the current and pinned values at the cursor. | Pin 100 mL at 1 mm² and compare 200 mL at 2 mm² at the same pressure and coefficient. Pressure coincides. Initial flow doubles. State the overlap explicitly even when one curve covers the other. |
| Which runs tie? | A [response map](../../native/godot/scripts/response_map.gd) with a log-time legend, labeled equal-time contours and distinct markers for solved points, pin and current. | Change only pressure. Keep the point location fixed, update the legend in ms and say when the pin is off this slice. At every corner both markers must remain visible against the field and the surrounding panel. |
| What is in the sound? | Signed sample extrema, a zero line and a spectrogram with a numerical probe. Label local amplitude in dBFS and frequency in Hz. | A 500 Hz half-scale sine peaks at bin 16 near −6 dBFS for a full interior window. Silence produces a floor everywhere and no peak label. A click on bin 16 must read 500 Hz, including when the pin stretches the time axis. |
| Did the prediction work? | Use neutral trial identifiers until the reveal, then show the held-out value, signed residual, assumed scatter and physical interpretation. | A reviewer cannot infer which trial has hidden bias from a button, tooltip, file name or accessibility label. A successful prediction still allows an incorrect inferred area. |

The trace design draws on [Cleveland and McGill's position-judgment experiment](https://doi.org/10.1016/S0020-7373%2886%2980019-0). The [science color-map review by Crameri, Shephard and Heron](https://doi.org/10.1038/s41467-020-19160-7) explains how nonuniform lightness changes can invent a visible boundary. Test the two ramps separately on a linear input gradient. Inspect lightness order, perceptual step sizes and grayscale. A steadily increasing luminance alone cannot demonstrate perceptual uniformity.

The [Rust spectral estimator](../../crates/fart-services/src/bench.rs) stores one-sided, window-corrected amplitude, rounded and clipped to an 80 dB range. The 96 frame centers are at sample indices $\lfloor j(N-1)/95\rfloor$ for a clip of $N$ samples. The lowest of the 64 rows is 31.25 Hz. Check that the first and last column centers align with their timestamps. Select values from the original bins before coloring. The lowest encoded bin combines silence with every amplitude below −79.5 dBFS because the level is rounded before clipping. Display a floor indicator. A 96-column texture stretched edge to edge over 796 pixels displaces the first and last centers inward by about 4.15 pixels. Use sample times to place the centers and crop the outer half-cells. The [whole-clip periodogram](SOUND_AND_SIGHT.md#a-spectrum-that-can-be-checked) has different units and a different window.

## A sound with a testable meaning

Offer a short, voluntary comparison. Ask, “Which puff starts faster?” Define faster here as greater initial mass flow. Let the player choose **hear the simulated vent**, **hear a data tone**, or **read the values**. Use a single reference pitch legend and the [shared-scale mapping](SOUND_AND_SIGHT.md#design-study-for-a-shared-bench) for both runs. Preserve playback order on screen. Expose a replay key and a visual equivalent. Normalized synthesis cannot recover absolute source pressure by ear.

Test the tone generator separately. With a positive common reference flow, 0%, 50% and 100% input should request 220, approximately 311 and 440 Hz before the envelope. Swapping the pair must exchange the outputs without changing the mapping. Mute, scrub, change run and switch views during the gap between A and B. Each action should cancel pending sound and clear stale playback labels. The observerless transfer has no sound. Report the simulation clock, audio sample clock and display speed separately.

[Hermann's sonification criteria](https://www.icad.org/Proceedings/2008/Hermann2008.pdf#page=2) motivate a deterministic, documented transformation. [Walker's auditory graph experiments](https://sonify.psych.gatech.edu/publications/pdfs/2002JEPA-Walker.pdf) motivate testing interpretation with actual listeners. A frequency test can pass even when users consistently decode the mapping backwards.

## Desktop acceptance before a usability claim

Apply [WCAG2ICT guidance for software](https://www.w3.org/TR/wcag2ict-22/) as design criteria. [Godot's application guidance](https://docs.godotengine.org/en/stable/tutorials/ui/creating_applications.html) describes explicit accessibility descriptions and focus order. The [W3C complex-image examples](https://www.w3.org/WAI/tutorials/images/complex/) show how an overview and a structured data alternative can coexist.

1. **Contrast.** Check ordinary text at 4.5 to 1 and essential non-text indicators at 3 to 1 against adjacent colors. A white square on the pale map endpoint `#ffe7a8` yields only 1.22 to 1. Use a contrasting outer stroke. Test the inactive slider track, focus indicator and cursor over the full field in both themes.
2. **Keyboard.** Visit every view and return. Traverse every slider, scrub by sample, jump to the milestone, toggle pin, dismiss dialogs and export without a pointer. Verify focus after each transition. Provide a click or tap alternative to dragging. A global shortcut must not intercept a focused control's own action.
3. **Assistive technology.** Test VoiceOver on macOS, Narrator on Windows and Orca on Linux. Announce a value such as “Opening, 0.90 square millimetres” instead of a grid index. Offer a navigable table with time, units, current value, pin, difference and sample status. Announce a committed selection once. Do not announce every animation frame.
4. **Native fit.** At 100%, 150% and 200% scale, resize to the supported minimum, switch displays and change the system theme while paused. Verify readable text, unclipped controls, stable selection and unchanged export. A reduced-motion path must reach the final result without replay.
5. **Human evidence.** Ask a first-time visitor to identify the tied clocks and explain the remaining difference. Ask an analyst to reproduce the cursor value from exported samples and the stated interpolation rule. Record hints, wrong interpretations, barriers and voluntary replay independently. A headless smoke test cannot answer those questions.
