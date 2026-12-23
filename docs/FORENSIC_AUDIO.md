# Forensic Audio Lab

[Research index](research/README.md) · [Verification plan](VERIFICATION.md) · [Audio architecture](AUDIO.md)

Documentation for Wave C2 backward puff parameter inference (`#109`).

## Workflow (`fart forensic FILE.wav`)

Implemented in `crates/fart-core/src/forensic.rs`, `crates/fart-services/src/forensic.rs`,
and `crates/fart-cli/src/wave16.rs`:

- **Bounded strict WAV input:** Accepts 16-bit mono PCM RIFF/WAVE files up to 16 MiB
  (`8..192 kHz`) opened safely via `open_regular_nonblock` without modifying input files.
- **Feature extraction:**
  - Frame-wise YIN $f_0(t)$ contour (`de Cheveigne & Kawahara 2002`) with parabolic lag
    interpolation, voicing confidence, secondary pitch candidates, and subharmonic ratio.
  - Harmonic partial amplitudes `[H2/H1..H5/H1]`, onset/duration/decay $\tau$, and high-pass
    impulsive crackle detection (candidate wetness indicator).
  - Parseval-verified radix-2 / Bluestein spectral centroid, bandwidth, 85% rolloff, flatness,
    HNR, RMS, and 4x oversampled intersample true peak via `crate::spectrum::analyze_spectrum`.
- **ABC inference, model comparison & posterior predictive check:** Evaluates seeded Philox4x32
  candidates inside declared priors over the coupled `valve.two-mass-fsi/v1` + `wet-interface/v1`
  forward synthesizer, reporting 90% posterior intervals (`[p05, p50, p95]`), dry-vs-wet
  log Bayes factor, and resynthesized posterior predictive verification.
- **Explicit non-identifiability & `--no-joke` invariance:** Every report explicitly lists
  confounded directions (`Cd * A`, `k / mu`, `gain / r`, and `gas_mixture vs T`), carries a
  forward-model mismatch notice, and keeps `physics_sha256` bit-identical between Sherlock prose
  and clinical `--no-joke` output. Supports optional non-clobbering `--csv` and `--json-out` exports.
