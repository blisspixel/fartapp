# Can the same pfft sound different and still be the same experiment?

[Research index](README.md) · [Physical model](MODEL_REVIEW.md#pressure-and-playback) · [Controlled vent](VENT.md) · [Audio design](../AUDIO.md)

**Try to fool your ears.** A model listener backs away from a tiny vent. Should the pressure at the listener drop? Should the WAV samples get smaller? Make both predictions before looking at the result. A useful instrument lets the player be right about the first question and wrong about the second.

The first two sections describe reproducible CLI behavior. The later sections propose experiments and acceptance checks for interface work. All observations here come from calculations and rendered files. No microphone or listener study was involved.

## The vanishing six decibels

Build from the repository root with `cargo build --locked --bin fart`. Run the following from the repository root with fresh output filenames.

```sh
target/debug/fart quick --preset 3 --mode physical --distance 1 --wav near.wav --format json
target/debug/fart quick --preset 3 --mode physical --distance 2 --wav far.wav --format json
target/debug/fart quick --preset 3 --mode diagnostic --distance 1 --wav tone.wav --format json
```

These Linux x86-64 reference results use the rc.4 renderer on the [docking branch snapshot](https://github.com/blisspixel/fartapp/commit/34b194aaa1745dfcb79957c90bb3a9755058cbf0), 48 kHz mono PCM16 and a whole-clip window of 3,840 samples. The WAV hash is shortened for readability. Compare the full `wav_sha256` values locally.

| Render | Distance | Model pressure RMS | Model dB re 20 µPa | Decoded sample peak, dBFS | WAV SHA-256 prefix |
| --- | ---: | ---: | ---: | ---: | --- |
| Model | 1 m | 0.5110 mPa | 28.148 | −4.284 | `7b4781c14170` |
| Model | 2 m | 0.2555 mPa | 22.128 | −4.284 | `7b4781c14170` |
| Data tone | 1 m | 0.5110 mPa | 28.148 | −8.653 | `2d6adfb9c6f8` |

The [compact monopole expression, equation 2.24](https://publications.lib.chalmers.se/records/fulltext/251306/251306.pdf#page=26) relates radiated pressure to the derivative of volume flow in a homogeneous free field,

$$
p'(r,t)=\frac{\rho_\infty}{4\pi r}\frac{dQ}{dt}(t-r/c).
$$

The [renderer](../../crates/fart-core/src/acoustics.rs) takes a finite difference of a valve-modulated volume-flow proxy and omits the common propagation delay. At constant source strength, doubling distance halves pressure, giving $20\log_{10}(1/2)=-6.0206$ dB. The physical render divides each pressure series by its own absolute peak before fading, limiting and quantizing. The distance factor cancels. This is a useful check of the model and playback pipeline. It cannot validate a room, the valve mechanics or a loudspeaker.

The data tone report still contains the oscillator's modeled pressure. **That pressure describes the underlying run.** The tone samples encode a separate mapping. For file measurements here, divide signed PCM16 samples by 32768. The historical JSON field `true_peak_dbfs` describes floating-point sample peaks before quantization; `fart-core` now additionally computes the 4× oversampled 48-tap polyphase FIR intersample true peak (`intersample_true_peak_dbfs`, [ITU-R BS.1770-5, Annex 2](https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1770-5-202311-I%21%21PDF-E.pdf#page=20)) and Parseval-verified spectra (`fart bench spectrum`). Neither measurement gives exposure at the ear.

## Three clocks and two sounds

For preset 3 the 99% crossing occurs at **52.551 ms**, pressure equalizes at **58.389 ms**, and the clip lasts **80 ms**. A fourth clock, visual slow motion, belongs to the viewer. Keep each label attached to its own clock.

| Lane | What drives the sound | Where the 99% crossing falls in this clip |
| --- | --- | ---: |
| Model | Driven two-mass oscillator and a reduced radiation model. The pressure history ends before the minimum clip duration. | 52.551 ms |
| Data tone | The entire discharge is stretched across the clip. Pitch follows normalized log pressure and amplitude follows relative flow. | 71.982 ms |

For the data tone let $N$ be sample count, $f_s$ sample rate, $T$ elapsed model time and $i$ the zero-based sample index. The renderer uses

$$
t_i=T\frac{i}{N-1},\qquad
f_i=110+440\frac{\ln(p_i/p_b)}{\ln(p_0/p_b)}\ \mathrm{Hz},\qquad
a_i=\frac{q_i}{\max_j q_j}.
$$

Here $p_i$ is absolute reservoir pressure, $p_b$ is back pressure and $q_i$ is outward mass flow. For a complete run, the pitch control starts at 550 Hz and approaches 110 Hz while amplitude vanishes. A choked interval adds a square-wave component. The fade and global gain also affect the resulting samples. The crossing on the playback ruler is $(N-1)t_{99}/(T f_s)$. A cursor advanced by visual replay speed cannot be labeled as a live audio playhead unless it follows the audio clock.

**Try this trap.** If two discharge histories are time-scaled copies, normalizing each flow by its own maximum can erase the initial flow difference. Show a legend explaining the direction and normalization of each mapping. The player can still use the absolute mass-flow trace to tell which tank released more mass per second. [Hermann's definition of sonification](https://www.icad.org/Proceedings/2008/Hermann2008.pdf#page=2) motivates a reproducible mapping. [Walker's auditory graph experiments](https://sonify.psych.gatech.edu/publications/pdfs/2002JEPA-Walker.pdf) motivate testing whether listeners actually infer the intended quantity.

## Design study for a shared bench

Give the visitor a simple dare. **“Make two pffts tie in a race. Make one spend twice as much gas.”** Start with a pinned reference. Show one worked change, then remove the hint for the transfer attempt. For instance, compare a doubled tank at the original opening with the original tank at half the opening. Then ask for a new pair that ties at another time. [Klahr and Nigam's classroom experiment](https://doi.org/10.1111/j.0956-7976.2004.00737.x) supports explicitly teaching how to isolate variables. Whether this particular game helps beginners needs its own trial.

- **Read the traces.** Share one time ruler across gauge pressure in Pa and outward flow in mg/s. Give each quantity a separate ordinate with a common scale across runs. Use solid and dashed strokes, direct labels and a single accent at the cursor. Preserve axis limits when switching runs. When two curves coincide, report the difference numerically. [Cleveland and McGill's graphical perception experiment](https://doi.org/10.1016/S0020-7373%2886%2980019-0) found position judgments particularly accurate among the tasks tested.
- **Show the wager.** Ask for faster, unchanged or slower before revealing the comparison. Show the actual discrepancy and which settings changed. With a tie, offer the flow trace as the next clue. Keep the baseline, common units, model revision, sample source and rounding rule with an exported comparison.
- **Hear the data.** For a new comparison sonification, fix one maximum flow and one time scale across the pair. One possible mapping is $f(q)=220\,2^{q/q_{\rm ref}}$ Hz over $0\le q\le q_{\rm ref}$. Choose $q_{\rm ref}$ as the larger initial flow for two monotone discharges. Label 220, 311 and 440 Hz as zero, half and full scale. Fade to silence at the event boundary and offer a muted visual equivalent. Disable the mapping with a reason for zero reference flow, incomplete histories or unavailable data. This proposed mapping differs from the CLI tone.
- **Inspect the file.** For a waveform overview, draw the signed minimum and maximum in each sample window and a zero line. Mirroring absolute peaks loses polarity. Label that representation as an envelope. Never infer spectra from the 256 peak bars. Switch to individual signed samples when zoomed in.
- **Preserve provenance.** A recorded measurement would require its own capture chain, units, calibration and uncertainty. Keep illustrations, simulated pressure, mapped tones and normalized samples independently identifiable. A cached voice requires the matching run and mode. Keep [Pier 9's observerless transfer](../DOCK.md) free of audio.

## A spectrum that can be checked

The spring scale of 128.76 Hz is a model parameter. To inspect a rendered file, ask a different question. **Which Fourier bin carries the most power between 12.5 and 2,000 Hz?** Use the entire 80 ms preset 3 clip, subtract the ordinary mean, apply a periodic Hann window and take an unpadded transform. For interior positive frequencies the one-sided periodogram is

$$
P_k=\frac{2\left|\sum_{n=0}^{N-1}(x_n-\bar x)w_n e^{-2\pi i kn/N}\right|^2}{f_s\sum_n w_n^2},\qquad
w_n=\tfrac12-\tfrac12\cos(2\pi n/N).
$$

Units are squared full-scale amplitude per Hz. Do not double DC or an even-length Nyquist bin. If the samples are all zero there is no dominant bin. Use this standard-library Python check on the three files above.

```python
import cmath
import math
import struct
import wave

for name in ("near.wav", "far.wav", "tone.wav"):
    with wave.open(name, "rb") as stream:
        n, fs = stream.getnframes(), stream.getframerate()
        assert (n, fs, stream.getsampwidth(), stream.getnchannels()) == (3840, 48000, 2, 1)
        x = [s / 32768 for (s,) in struct.iter_unpack("<h", stream.readframes(n))]
    mean = sum(x) / n
    w = [0.5 - 0.5 * math.cos(math.tau * i / n) for i in range(n)]
    y = [(s - mean) * a for s, a in zip(x, w)]
    scale = fs * sum(a * a for a in w)
    power = {}
    for k in range(1, 161):
        z = sum(a * cmath.exp(-1j * math.tau * k * i / n) for i, a in enumerate(y))
        power[k * fs / n] = 2 * abs(z) ** 2 / scale
    print(name, max(power, key=power.get) if any(power.values()) else None)
```

The two normalized model files both give **137.5 Hz**. The mapped tone gives **237.5 Hz** with the adjacent 250 Hz bin only about 0.01 dB lower. The grid spacing is 12.5 Hz. Tapering and signal duration limit how closely neighboring components can be resolved, as [Harris's window analysis](https://doi.org/10.1109/PROC.1978.10837) explains. Zero padding can sample the spectrum more densely without adding observation time. A peak bin in this transient establishes neither perceived pitch nor a self-sustaining oscillator.

For a future spectrum implementation, test a bin-centered sinusoid, a silence buffer, and a doubled-distance pair. Check that the integrated one-sided spectrum equals $\sum_n[(x_n-\bar x)w_n]^2/\sum_n w_n^2$ within a declared floating-point tolerance. Keep that computational test separate from the human question of whether a player can explain what they heard.
