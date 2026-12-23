# Flow Visualization & Acoustic Measurement Lab

[Research index](research/README.md) · [Verification plan](VERIFICATION.md) · [Audio architecture](AUDIO.md)

Documentation for Wave C1 test-stand flow imaging (`#105`) and array/planetary
acoustic measurement tools (`#106`).

## Test-stand flow visualization (`#105`)

- **Numerical schlieren & shadowgraph (`fart field schlieren`):**
  Computes $S = 1 - \exp(-k |\nabla \rho| / \max |\nabla \rho|)$ and discrete
  $\nabla^2 \rho$ directly from solved compressible Euler fields
  (`crates/fart-core/src/flow_viz.rs`), rendered deterministically using a pure-Rust
  zero-dependency stored-block PNG encoder (`crates/fart-core/src/png_encode.rs`)
  with CVD-safe `cividis`, `viridis`, `grayscale`, and `high-contrast` colormaps plus
  centerline `--ascii` grids. Shock/contact peaks replace schematic labels only where a
  solved field exists (`feature_provenance: "computed-euler-density-gradient"`); uniform
  fields emit zero gradient everywhere.
- **Synchronized replay (`fart field replay`):** Exports frames tied bit-for-bit to
  one coupled FSI trace and digest so time-scrubbed overlays cannot diverge from audio.
- **Space-time valve pressure topography (`fart bench topography`):** Maps modeled axial
  channel pressure across gap sections and time, explicitly labeled
  `model-view-not-clinical-measurement`.

## Acoustic measurement lab (`#106`)

- **Virtual mic array & beamforming (`fart acoustics array`, `ACO-001`):** Evaluates
  exact complex free-field monopole + dipole radiation across 3D microphones (`1/r`
  spreading, `-k*r` phase, $\cos \theta$ dipole directivity) and localizes the source via
  Delay-and-Sum (DAS) and diagonal-removed Cross-Spectral Matrix (CSM) maps within the
  Rayleigh diffraction limit $\lambda R / D$.
- **Modeled 1/3-octave SPL maps (`fart acoustics map`):** Renders spatially distributed
  dB re $20\ \mu\text{Pa}$ grids with geometric spreading and planetary attenuation,
  labeled `modeled-uncalibrated-spl-not-exposure-certified`.
- **Planetary propagation & Mars CO2 relaxation (`fart acoustics planetary`):** Implements
  Maurice et al. (2022) dual-speed Martian CO2 vibrational relaxation
  ($c \approx 240\ \text{m/s} \to 250.2\ \text{m/s}$ across $\approx 240\ \text{Hz}$),
  ISO 9613-1 Earth absorption, cryogenic Titan propagation, and Moon vacuum silence.
- **AES69 SOFA HRIR tables & Woodworth fallback (`fart acoustics hrtf`):** Supports bounded
  `sofa.hrir-table/v1` JSON datasets offline alongside an Apache-2.0 synthetic KEMAR-geometry
  reference table (`--builtin`) and Woodworth-Schlosberg ITD/ILD fallback. Raw binary HDF5
  `.sofa` parsing is omitted from the zero-dependency Rust core; external SOFA datasets
  are converted offline to `sofa.hrir-table/v1` JSON with explicit license provenance.
