# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** is an offline physics playground for desktop, terminal, and CLI.
Design a puff, hear real-physics valve synthesis, explore multiverse constants and supersonic De Laval nozzles, or try to hold a seed courier in orbit around a tiny moon.

![Scientific discharge lab with pressure and mass-flow curves, Cividis spectrogram, depth switcher, and top-right Settings gear](docs/media/readme/lab.png)

## Install

The [rc.12 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.12) ships the native desktop app, terminal lab, and both command-line tools.
Each command runs a versioned installer in your user account and verifies downloads against release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.12/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.12/scripts/install.ps1)))
```

[Review installers, verify provenance, or install manually](docs/INSTALL.md).
Windows builds are unsigned and macOS builds are ad hoc signed without notarization.

## Design a pulse

In [Designer](docs/DESIGNER.md), start with Human, Robot, Alien, or Rocket and adjust volume, opening, pressure, flap mass, spring stiffness, damping, and elevation. With **Humor & Fun Mode** enabled in the top-right gear Settings menu, playful characters react live to the Rust two-mass RK4 valve motion; click **Chamber view** (or pick Rocket, or turn Humor off in Settings) for a precision helical-spring chamber and De Laval rocket cutaway, or open **Human data** to see what the model misses.

![Butt designer showing the animated Human cartoon buddy reacting live to Rust RK4 flap motion beside the displacement trace](docs/media/readme/designer.png)

## Worlds, multiverse & aerospace propulsion

Open **Worlds** (`Page 8`) or use the CLI to test the same solvers from Earth Sea Level (CODATA SI default) to Mars, Titan, Lunar vacuum silence, CERN cryogenic beamlines, custom fundamental constants (`c`, `k_B`, `h`, `G`, `N_A`), playable real-physics soundboards, 5-gas voices (Air through Helium and SF₆), and supersonic De Laval nozzles with an interactive `P0/Pb` shock-sweep slider, Peng–Robinson & Redlich–Kwong real-gas EOS, multi-stage gravity-turn rocket ascents, and patched-conic Lambert interplanetary porkchop transfers.

![De Laval aerospace nozzle cutaway shaded by Mach number with a standing normal shock, centerline Mach and pressure plot, Redlich-Kwong Z, and Hohmann orbital benchmarks](docs/media/readme/nozzle.png)

## Try it in desktop or terminal

Open **F.A.R.T. Lab** in your Mac user Applications folder, run `~/.local/bin/fart-lab` on Linux, or launch `Lab.exe` on Windows:

1. **Pin run** at the default settings, double both volume and opening, and check whether the clock and flow meter agree.
2. Cycle **Explorer / Lab / Research** depth, drag across the plots, enable sound at low volume for **Hear A / B**, or open **Flight** to recover a circular orbit ([Lab guide](docs/LAB.md)).
3. Open the top-right **gear icon (Settings)** to toggle **Humor & Fun Mode**, Theme (including WCAG AAA High Contrast), CVD-safe colormaps, Reduced Motion, or +12% Large Text without changing any physics or audio.

Prefer the terminal? Run `fart tui --live`, `fart tui --dock`, `fart quick --room tiled-bathroom --stereo --wav room.wav`, `fart propulsion launch earth-leo-two-stage`, `fart propulsion transfer earth mars`, or `fart report nozzle shock-inside-bell --format tex`. Full CLI commands, inverse solvers, worksheets, CSV/data analysis, scientific calculator, persistent local worker, and 18 MCP/A2A agent tools live in the linked guides below.

The sound is synthesized from first-principles physics, the moon is fictional, and there is no biological calibration.

[Lab guide](docs/LAB.md) · [Designer](docs/DESIGNER.md) · [Pier 9](docs/DOCK.md) · [CLI & TUI handbook](docs/HANDBOOK.md) · [Agent tools](docs/AGENT_INTEGRATION.md) · [Research index](docs/research/README.md) · [Performance budgets](docs/PERFORMANCE_BUDGETS.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
