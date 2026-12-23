# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics playground for desktop, terminal, and CLI.
Design a puff, hear real-physics valve synthesis, explore multiverse constants and supersonic De Laval nozzles, or try to hold a seed courier in orbit around a tiny moon.
Butts and rockets get the same serious lab treatment: both share the same pressurized-chamber, valve or nozzle, exit-flow, sound, and thrust solvers under one verification bar.

![Scientific discharge lab with pressure and mass-flow curves, Cividis spectrogram, depth switcher, and top-right Settings gear](docs/media/readme/lab.png)

## Install

The [rc.13 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.13) ships the native desktop app, the terminal lab, and the Rust command-line tool. The Go oracle stays in the source tree for differential checks. It is not in the release zip.
Each command runs a versioned installer in your user account and verifies downloads against release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.13/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.13/scripts/install.ps1)))
```

[Review installers, verify provenance, or install manually](docs/INSTALL.md).
Windows builds are unsigned and macOS builds are ad hoc signed without notarization.

## Design a pulse

In [Designer](docs/DESIGNER.md), start with Human, Robot, Alien, or Rocket and adjust volume, opening, pressure, flap mass, spring stiffness, damping, and elevation. The plate is a valve section: a rigid chamber, two spring-damper masses, and the exit slot, driven by the Rust RK4 motion. Rocket switches that plate to a nozzle section. **Human data** shows what the rigid-air model misses.

![Valve bench section with the two spring-damper masses and the displacement trace](docs/media/readme/designer.png)

## Workspaces, multiverse & aerospace propulsion

All desktop, TUI (`fart tui --workspaces`), and CLI (`fart catalog`) views organize capabilities into **five fixed task workspaces** (`Play & Missions`, `Lab & Bench`, `Analyze`, `Library & Cases`, `Settings`) with a **`Ctrl+K` (`Cmd+K`) Command Palette**, single left-to-right `F6` navigation, display-only **SI / Imperial** unit toggling (`fl oz`, `in²`, `psi (gauge)`), and optional starting presets without changing any solver output or digest ([Workspaces walkthrough](docs/WORKSPACES_WALKTHROUGH.md)). Inside **Lab & Bench -> Constants & Nozzle**, explore multiverse constants, the sound bench, and the nozzle, ascent, and transfer views—plus **live off-atlas `P0` chamber-pressure nozzle solving** executed directly against the sibling Rust `fart` binary—or open **Library & Cases -> Enclosure Modes** for conformance and off-grid validation. Humor changes the sound-bench caption. The drawing and the audio stay on the same clip. [The lab guide](docs/LAB.md) lists every control.

![De Laval aerospace nozzle cutaway shaded by Mach number with a standing normal shock, centerline Mach and pressure plot, Redlich-Kwong Z, and Hohmann orbital benchmarks](docs/media/readme/nozzle.png)

## Try it in desktop or terminal

Open **F.A.R.T. Lab** in your Mac user Applications folder, run `~/.local/bin/fart-lab` on Linux, or launch `Lab.exe` on Windows:

1. **Pin run** at the default settings, double both volume and opening, and check whether the clock and flow meter agree.
2. Cycle **Explorer / Lab / Research** depth, drag across the plots, enable sound at low volume for **Hear A / B**, or open **Flight** to recover a circular orbit ([Lab guide](docs/LAB.md)).
3. Open the top-right **gear icon (Settings)** to toggle **Humor & Fun Mode**, Theme (including WCAG AAA High Contrast), CVD-safe colormaps, Reduced Motion, or +12% Large Text without changing any physics or audio.

Prefer the terminal? Run `fart tui --live`, `fart tui --dock`, `fart catalog`, `fart quick --room tiled-bathroom --stereo --wav room.wav`, `fart propulsion launch earth-leo-two-stage`, `fart propulsion transfer earth mars`, `fart mission escape-earth --variant methalox`, `fart forensic --help`, or `fart batch --count 1024`. All 52 CLI commands, inverse solvers, worksheets, CSV/data analysis, scientific calculator, persistent local worker, and 27 read-only MCP tools + A2A endpoints live in the linked guides below.

The sound is synthesized from first-principles physics, the moon is fictional, and there is no biological calibration.

[Lab guide](docs/LAB.md) · [Designer](docs/DESIGNER.md) · [Pier 9](docs/DOCK.md) · [CLI & TUI handbook](docs/HANDBOOK.md) · [Agent tools](docs/AGENT_INTEGRATION.md) · [Research index](docs/research/README.md) · [Performance budgets](docs/PERFORMANCE_BUDGETS.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
