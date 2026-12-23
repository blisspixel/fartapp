# Desktop lab

[Install the preview](INSTALL.md) · [Research index](research/README.md) · [Terminal controls](HANDBOOK.md#compare-runs-in-the-terminal)

Start in the [interactive lab](LAB.md). Select **Replays** for the original five experiments.

## Inspect a replay

| Action | Control |
| --- | --- |
| Switch runs | Select a name or press 1–5 |
| Compare | Press P to pin, choose another run, then C |
| Inspect evidence | E shows the record digest and a command you can copy |
| Return to the plume | Escape |
| Rotate the illustration | Drag inside the chamber |
| Replay or pause | Space. Replay speed cycles between 1, ½ and ¼ of the visual rate |
| Scrub | Drag on the waveform or use left and right arrows |
| Enable sound | M, then start a fresh replay. Audio plays once at normal speed from the start |
| Keep a picture | Save image opens a PNG file chooser |

Start with low device volume. The app opens paused and muted. The displayed sample peak describes digital amplitude.
A slower visual replay leaves the sound unchanged. The screen-reader terminal alternative is `fart tui --live --screen-reader`.

## What is live

The [build script](../scripts/prepare_desktop.py) runs Rust Quick Play five times, verifies the WAV digest, and packages the report, mono PCM16 samples at 48 kHz and 256 peak windows together.
The desktop app selects those records offline. It never spawns a shell. Use the matching CLI version to inspect a record, for example `fart quick --preset 3 --format json`.
The [bench](../native/godot/scripts/bench.gd) reads the reports. The [chamber](../native/godot/scripts/chamber.gd) uses the envelope for an illustrative projection. Its filaments have no calibrated velocity or length.

The [studio](../native/godot/scripts/studio.gd) organizes every view into **five fixed task workspaces** (`Play & Missions`, `Lab & Bench`, `Analyze`, `Library & Cases`, `Settings`) with a `Ctrl+K` Command Palette, left-to-right `F6` focus cycling, SI/Imperial display-only toggle, and optional user presets ([Workspaces walkthrough](WORKSPACES_WALKTHROUGH.md)). It selects from a separate audited grid of 784 solutions (`bench.json`). The [Designer](DESIGNER.md) adds 972 distinct driven-reed records (`designer.json`). **Constants & Nozzle** (`Lab & Bench`) and **Enclosure Modes** (`Library & Cases`) add `enclosure.json` carrying 12 multiverse presets, 6 valve soundboard clips, 5 planetary voices, 8 De Laval nozzle solutions, 3 Hohmann benchmarks, and 7 enclosure mode frames—and invoke the validated sibling Rust `fart` binary directly via `OS.execute` (no shell) for live off-atlas De Laval `P0` sweeps and off-grid bench solves (`#94`). The Rust `fart-gdext` facade is pure safe Rust (`unsafe_code = "forbid"`). [Remaining gates](../ROADMAP.md#30-native-reference-enclosure) include an `egui` comparison client, human assistive-technology verification (`#91`), and platform signing/notarization (`#95`).

## Reproduce the screenshots

Use Godot 4.8, Python 3.11+ and the repository Rust toolchain from the repository root.

```sh
cargo build --locked --bin fart
python3 scripts/prepare_desktop.py target/debug/fart
godot --headless --path native/godot --editor --import
LAB_SCREEN_DIR="$PWD" godot --path native/godot --audio-driver Dummy -- --smoke
```

A graphical session writes `Lab.png`, `Map.png`, `Flight.png`, `Designer.png`, `Chamber.png`, `Rocket.png`, `Anatomy.png`, `Nozzle.png`, `Enclosure.png`, and the other smoke captures in the chosen directory. Omit the environment variable and add `--headless` for a logic check.
Run `bash scripts/desktop.sh` on Linux x86-64 for the four distribution archives. It downloads the pinned editor and templates into temporary storage and checks SHA-256 before extraction.
