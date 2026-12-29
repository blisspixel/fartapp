# Soundboard Acoustic Instrument Stage Prototype (#143)

This note documents the layered acoustic instrument stage and truthful replay
clock implemented in `native/godot/scripts/enclosure.gd` for the Soundboard
sub-tab (`Lab & Bench -> Soundboard & Planetary Voices`).

## Scope and invariants

- **Zero physics or audio changes:** The Rust continuum solver, two-mass valve
  oscillator, monopole radiator, 48 kHz PCM16 synthesis, `waveform_peaks`, and
  `wav_sha256` / `record_sha256` digests are unchanged.
- **Humor remains caption-only:** Switching Humor ON or OFF changes only titles
  and captions. The schematic cutaway, layers, audio clip, and numerical readouts
  stay identical.
- **Plain and High Contrast fallback:** WCAG AAA High Contrast (`scheme == 3`)
  automatically disables decorative shading and grain layers and renders the
  clean unshaded schematic. Users can also toggle `Stage: Layered` /
  `Stage: Plain` directly from the Soundboard sidebar (`enc_snd_stage`) or
  control individual layers (`housing`, `depth`, `trace`) for comparison.

## Layer stack

1. **Technical illustration (`stage_layer_housing`):** Brushed bezel with
   deterministic grain restricted strictly to the decorative outer border (never
   on measurement plots or text), recessed enamel dial plate engraved
   `SCHEMATIC CUTAWAY / TWO-MASS VALVE`, corner fasteners, reservoir graduation
   ticks, and flanged throat conduit.
2. **Contact depth (`stage_layer_depth`):** Inexpensive baked shadow offsets and
   top bevel highlight ramps derived from existing appearance tokens (`paper`,
   `panel`, `soft`, `ink`, `accent`). No HDR, bloom, glare, chromatic aberration,
   or full-screen visual noise.
3. **Signal visualization (`stage_layer_trace`):** Draws the verified 64-bin
   Rust PCM16 normalized peak envelope (`Normalized Peak Envelope (48.0 kHz Rust)`)
   with upper/lower envelope contours alongside unnormalized `4x TP` (`dBFS`)
   and `f0` (`Hz`) readouts, plus a restrained decorative ghost trace of the
   prior auditioned preset when switching between active presets.

## Truthful replay clock states

| Clock state | Condition | Visual cursor and motion |
| --- | --- | --- |
| `audio-est` | Sound ON, unmuted, non-vacuum, reduced motion OFF | Uses Godot `AudioStreamPlayer.get_playback_position()` against clip duration; labeled `EST. AUDIO CLOCK` per Godot audio-latency guidance |
| `viewer-preview` | Sound OFF or muted, non-vacuum, reduced motion OFF | Advances at 1.0x preview time; explicitly labeled `VIEWER PREVIEW (MUTED)`, never live audio |
| `static-reduced-motion` | Reduced motion ON, non-vacuum | Decorative rings halted and cursor static (`STATIC VIEW (REDUCED MOTION)`); never slows a live audio cursor |
| `silent-vacuum` | Lunar Vacuum (`vacuum_silence == true`) | Audio stopped, zero animation, explicit `SILENT: NO ACOUSTIC MEDIUM (-144.0 dBFS)` |

## Verification status

- **Automated headless verification (completed):**
  - `crates/fart-services/tests/soundboard_stage_parity.rs` verifies deterministic
    quiet (`stealth-poot`), loud (`rocket-pfft`), and silent (`moon-vacuum`)
    Rust artifacts plus static stage-contract and negative-control checks.
  - Godot `--headless -- --smoke` verifies layered-vs-plain parity across digests,
    peaks, numerical values, and captions, invalid layer-name rejection, all four
    replay clock states, High Contrast plain fallback, and Humor ON/OFF invariance.
- **Native desktop captures still needed (open on #143):**
  - Matched native desktop screenshots and short motion clips of quiet, loud, and
    silent-vacuum presets across System, Light, Dark, High Contrast, and 200% text,
    plus frame-time / idle-CPU / audio-glitch measurements and assistive-technology
    verification. The screenshot provenance manifest under `docs/media` is
    intentionally left unchanged until verified native app captures are recorded.
