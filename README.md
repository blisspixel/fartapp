# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics playground for desktop and terminal.
Design a puff, hear it, then try to keep a seed courier in orbit around a very small moon.

![Pressure, mass flow and a spectrogram for a 150 mL chamber beside a pinned 100 mL reference](docs/media/readme/lab.png)

## Install

The [rc.11 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.11) includes the desktop app, terminal lab and both command-line tools.
These commands run a versioned installer in your user account. It checks both downloads against the release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.11/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.11/scripts/install.ps1)))
```

[Review the installers, verify provenance or install manually](docs/INSTALL.md).
Windows builds are unsigned and macOS builds are ad hoc signed without notarization.

## Design a pulse

In [Designer](docs/DESIGNER.md), try the Human, Robot, Alien or Rocket starting point. Take it to 8,849 m. Can you keep the same timing and change its sound? Open **Human data** to see what the model misses.

![A chamber cutaway with adjustable opening, springs, two moving flaps and a displacement trace](docs/media/readme/designer.png)

## Try to fool the stopwatch

Open **F.A.R.T. Lab** in your Mac user Applications folder, run `~/.local/bin/fart-lab` on Linux, or open the `Lab.exe` path printed on Windows.

1. **Pin run** at the default settings. Double both the volume and opening. The clock agrees. Does the flow meter?
2. Drag across the plots to inspect the sound at the same instant. Start at low volume, enable sound and try **Hear A / B**.
3. Open **Flight**. Can you recover the original orbit by changing only the payload?

[See the orbital experiment](docs/LAB.md#send-a-parcel)

Prefer the terminal? Run `fart tui --live` (presets `1`–`5`, live off-grid `set V A Cd Pa`, `d` Explorer/Lab/Research depth, `w` world profiles, `u` multiverse constants, and `n` De Laval aerospace nozzles), `fart tui --dock` to investigate a suspicious maintenance ticket, or `fart bench 100 1 0.8 930 --wav puff.wav` to get the numerical record, RK4 valve energy ledger, aeroacoustic decomposition, and 4× BS.1770-5 intersample true-peak-checked WAV.

Want research-grade analysis?

- **Inverse solve with uncertainty:** [Solve for the opening](docs/research/NUMERICAL_METHODS.md) with `fart bench solve 150mL auto 0.8 930Pa 79ms --uncertainty 0.5ms`.
- **Moving-boundary thermodynamics:** Simulate `p dV` compression/expansion and compliant outlets with `fart bench bellows 200 100 0.08 1.0 0.8 930 --closure isothermal --trajectory cosine --verify`.
- **Parseval-verified spectrum:** Run `fart bench spectrum 100 1 0.8 930` (or `--wav puff.wav`) for exact Bluestein/radix-2 PSD and 4× intersample true-peak metering.
- **Identifiability & GUM uncertainty:** Run `fart bench fit < observations.json` for Cholesky whitening, Householder QR, Jacobi SVD null-space detection, and JCGM 100:2008 error propagation.
- **Reproducible scientific worksheets:** Run `fart bench worksheet < notebook.json` (or MCP `bench_worksheet`) to evaluate declarative DAG notebooks with automated assertions and RFC 8785 SHA-256 receipts.
- **Worlds, characters, 3-depth workbench & equations:** Run `fart profile worlds`, `fart profile eval mars-jezero`, `fart profile depth research 150 1 0.8 930 --pin 75 0.5 0.8 930`, `fart profile mystery ...`, or `fart profile equations gharib` (also exposed via read-only MCP tools `world_profile_eval` and `equation_lookup`).
- **Offline field time-series, planetary channels & streaming scale:** Run `fart data harmonic` (with resumable checkpoints and held-out folds), `fart data channels` (brightness vs inferred surface temperature with coverage gating), `fart data scale --rows 1000000 --partitions 16 --workers 4`, `fart data worker-bench`, or `fart bench stats gauge_pa < vent.csv` ([CSV guide](docs/research/DATA.md)).
- **Scientific calculator, nonlinear fitting & local worker:** Run `fart calc convert 930 Pa_g Pa --ambient-pa 101325` (exact rational factors + absolute/gauge/interval frame guards), `fart calc propagate` (JCGM 100:2008 correlated GUM covariance), `fart calc roots 2.0 --gamma 1.4` (all subsonic & supersonic Mach-area branches), `fart calc interval`, `fart calc fit` (Levenberg-Marquardt trace fitting with `Cd * A` rank-deficiency error-bar withholding and 1σ/2σ prediction bands), or `fart worker` (persistent bounded cancellable JSON-lines local worker). Read-only MCP tools `calc_convert`, `calc_roots`, and `universe_eval` expose unit conversion, multi-branch root finding, and multiverse constant checks to agents.
- **Multiverse fundamental constants, planetary voices & real-physics soundboard:** Run `fart universe eval` (defaults to Earth Sea Level CODATA SI, or tune `c`, `k_B`, `h`, `G`, `N_A`, ambient gas, and gravity across Earth, Mars, Moon vacuum, Titan, CERN LHC Cryo-He UHV beamline, Gamow slow-light, High-G, and Hot-Boltzmann universes with Planck scales, Knudsen rarefaction, quantum degeneracy, and relativistic `c/sqrt(3)` causality guards), `fart universe compare`, `fart universe voices` (same chamber across Earth, Everest, Mars, Titan, and exact `0 dB` Moon vacuum silence), or `fart universe soundboard` / `fart quick --preset squeaker|whoopee|trombone|bubble-tuba|rocket-pfft|stealth-poot` (6 real-physics two-mass valve oscillator clips with zero pre-recorded audio).
- **Aerospace De Laval nozzles, normal shocks, real-gas Z & orbital propulsion:** Run `fart propulsion nozzle shock-inside-bell` (or `sea-level-methalox-booster`, `vacuum-methalox-upper`, `nuclear-thermal-h2`, `cern-cryo-he-venturi` across all 6 converging-diverging regimes with Rankine-Hugoniot normal shocks, Prandtl-Meyer expansion fans, `I_sp`, `c*`, `C_F`, and 33-station axial Mach profiles), `fart propulsion realgas co2 --temp-k 330 --pressure-pa 7000000` (Redlich-Kwong cubic EOS compressibility `Z`), or `fart propulsion mission earth --dry-kg 10000 --prop-kg 30000 --isp 380` (Tsiolkovsky & Keplerian Hohmann transfers; also exposed via MCP `propulsion_nozzle` and worker `eval_nozzle`/`eval_mission`).

The desktop includes 784 bench settings, 972 valve designs, an **Explorer / Lab / Research** depth switcher (with a keyboard-navigable sample data table and **Copy Worksheet** export), enhanced **Flight** orbital visuals (`Pe`/`Ap` markers, eccentricity, velocity vector, launch plume), a **Worlds** lab (`Page 8`: **Multiverse Fundamental Constants** defaulting to Earth CODATA SI, **Playable Real-Physics Soundboard + 5 Planetary Voices** with live 64-bar waveform envelope and animated all-ages cartoon character when Humor is on vs clean biology-neutral schematic when Humor is off, a Mach-colored 33-station **De Laval Nozzle & Hohmann Orbital** cutaway, and **3.0 Native Enclosure** modes with No-Occurrence conformance and off-grid validation), and a top-right **gear-icon Settings** drawer (keeping **Humor & Fun Mode**, System/Light/Dark/WCAG AAA High Contrast themes, Cividis/Viridis/Magma colormaps, Reduced Motion, +12% Large Text, and Workbench Depth cleanly out of the top menu bar). The sound is synthesized and the moon is fictional. There is no biological calibration.

[Lab guide](docs/LAB.md) · [Pier 9](docs/DOCK.md) · [CLI and TUI handbook](docs/HANDBOOK.md) · [Agent tools](docs/AGENT_INTEGRATION.md) · [Research index](docs/research/README.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
