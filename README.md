# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics playground for desktop and terminal.
Design a puff, hear it, then try to keep a seed courier in orbit around a very small moon.

![Pressure, mass flow and a spectrogram for a 150 mL chamber beside a pinned 100 mL reference](docs/media/readme/lab.png)

## Install

The [rc.6 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.6) includes the desktop app, terminal lab and both command-line tools.
These commands run a versioned installer in your user account. It checks both downloads against the release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.6/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.6/scripts/install.ps1)))
```

[Review the installers, verify provenance or install manually](docs/INSTALL.md).
Windows builds are unsigned and macOS builds are ad hoc signed without notarization.

## Try to fool the stopwatch

Open **F.A.R.T. Lab** in your Mac user Applications folder, run `~/.local/bin/fart-lab` on Linux, or open the `Lab.exe` path printed on Windows.

1. **Pin run** at the default settings. Double both the volume and opening. The clock agrees. Does the flow meter?
2. Drag across the plots to inspect the sound at the same instant. Start at low volume, enable sound and try **Hear A / B**.
3. Open **Flight**. Can you recover the original orbit by changing only the payload?

![A six-gram seed courier holding the ring around Silt in dark mode](docs/media/readme/flight.png)

Prefer the terminal? Run `fart tui --dock` to investigate a suspicious maintenance ticket, or `fart bench 100 1 0.8 930 --wav puff.wav` to get the numerical record and sound.

Want to work backward? [Solve for the opening](docs/research/NUMERICAL_METHODS.md) with `fart bench solve 150mL auto 0.8 930Pa 79ms`.
You can also [analyze a local CSV](docs/research/DATA.md) with `fart bench stats gauge_pa < vent.csv`.

The desktop includes 784 simulated air releases. The sound is synthesized and the moon is fictional. There is no biological calibration.

[Lab guide](docs/LAB.md) · [Pier 9](docs/DOCK.md) · [CLI and TUI handbook](docs/HANDBOOK.md) · [Research index](docs/research/README.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
