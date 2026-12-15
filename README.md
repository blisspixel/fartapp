# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics playground for desktop and terminal.
Design a puff, hear it, then try to keep a seed courier in orbit around a very small moon.

![Pressure, mass flow and a spectrogram for a 150 mL chamber beside a pinned 100 mL reference](docs/media/readme/lab.png)

## Install

The [rc.7 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.7) includes the desktop app, terminal lab and both command-line tools.
These commands run a versioned installer in your user account. It checks both downloads against the release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.7/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.7/scripts/install.ps1)))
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

Prefer the terminal? Run `fart tui --live` (presets `1`–`5` plus live off-grid `set V A Cd Pa`), `fart tui --dock` to investigate a suspicious maintenance ticket, or `fart bench 100 1 0.8 930 --wav puff.wav` to get the numerical record, RK4 valve energy ledger, aeroacoustic decomposition, and 4× BS.1770-5 intersample true-peak-checked WAV.

Want research-grade analysis?

- **Inverse solve with uncertainty:** [Solve for the opening](docs/research/NUMERICAL_METHODS.md) with `fart bench solve 150mL auto 0.8 930Pa 79ms --uncertainty 0.5ms`.
- **Moving-boundary thermodynamics:** Simulate `p dV` compression/expansion and compliant outlets with `fart bench bellows 200 100 0.08 1.0 0.8 930 --closure isothermal --trajectory cosine --verify`.
- **Parseval-verified spectrum:** Run `fart bench spectrum 100 1 0.8 930` (or `--wav puff.wav`) for exact Bluestein/radix-2 PSD and 4× intersample true-peak metering.
- **Identifiability & GUM uncertainty:** Run `fart bench fit < observations.json` for Cholesky whitening, Householder QR, Jacobi SVD null-space detection, and JCGM 100:2008 error propagation.
- **Reproducible scientific worksheets:** Run `fart bench worksheet < notebook.json` (or MCP `bench_worksheet`) to evaluate declarative DAG notebooks with automated assertions and RFC 8785 SHA-256 receipts.
- **Local CSV statistics:** [Analyze a local CSV](docs/research/DATA.md) with `fart bench stats gauge_pa < vent.csv`.

The desktop includes 784 bench settings, 972 valve designs, and a **Settings** menu for theme, humor captions, perceptually uniform colormaps (Cividis, Viridis, Magma), and reduced motion. The sound is synthesized and the moon is fictional. There is no biological calibration.

[Lab guide](docs/LAB.md) · [Pier 9](docs/DOCK.md) · [CLI and TUI handbook](docs/HANDBOOK.md) · [Agent tools](docs/AGENT_INTEGRATION.md) · [Research index](docs/research/README.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
