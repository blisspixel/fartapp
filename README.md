# F.A.R.T. Lab

**Flatulence Aerodynamics Research & Testing** turns a puff of gas into a sound you can take apart.
Choose a preset, listen to the synthesized result, then see how pressure, opening size and reservoir volume change the discharge.

![Braaap in the desktop lab with a rotatable plume, discharge times and audio waveform](docs/media/readme/experiment.png)

## Install

The [rc.4 preview](https://github.com/blisspixel/fartapp/releases/tag/v0.9.0-rc.4) includes the desktop app, terminal lab and both command-line tools.
These commands run a versioned installer in your user account. It checks both downloads against the release checksums.

**Linux and macOS** · x86-64 and ARM64

```sh
installer="$(curl -fsSL https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.4/scripts/install.sh)" && sh -c "$installer"
```

**Windows** · x86-64 PowerShell

```powershell
& ([scriptblock]::Create((Invoke-RestMethod https://raw.githubusercontent.com/blisspixel/fartapp/v0.9.0-rc.4/scripts/install.ps1)))
```

[Review the installers, verify provenance or install manually](docs/INSTALL.md).
Windows builds are unsigned and macOS builds are ad hoc signed without notarization.

## Try a comparison

Open **F.A.R.T. Lab** in your Mac user Applications folder, run `~/.local/bin/fart-lab` on Linux, or open the `Lab.exe` path printed on Windows.

1. Select **Whisper** and pin it as the baseline.
2. Select **Braaap** and open **Compare**. Check how long the extra gas takes to escape.
3. Return to **Experiment** and drag across the waveform. Audio starts muted. Lower your device volume before turning it on and pressing **Replay**.

![Whisper and Braaap compared by pressure, volume, opening, discharge time, spring frequency and jet energy](docs/media/readme/compare.png)

Prefer the terminal? Run `fart tui --live`. Enter `1`, `p`, then `3` to repeat the comparison. Press Enter after each command and use `q` to quit.

The desktop preview replays five experiments calculated in Rust. The plume is an illustration. The waveform comes from the actual synthesized samples.
The model has no biological calibration.

[Play Pier 9 from source](docs/DOCK.md) · [Desktop controls](docs/NATIVE_ENCLOSURE.md) · [CLI and TUI handbook](docs/HANDBOOK.md) · [Research index](docs/research/README.md) · [Roadmap](ROADMAP.md) · [Contributing](CONTRIBUTING.md) · [Apache 2.0](LICENSE)
