# Valve bench

[Install](INSTALL.md) · [Human evidence](research/ANATOMY.md) · [Mechanical modes](research/VALVE_DESIGN.md) · [Agent guide](AGENT_INTEGRATION.md)

Open **Designer**. Start with Human, Robot, Alien or Rocket. These are fictional combinations of chamber size, opening, pressure, moving mass, stiffness, damping and elevation. Human, Robot and Alien draw the same instrument: a rigid chamber, a pressure dial, two spring-damper masses, and an exit slot. The masses move with the Rust RK4 solution (`x1`, `x2`). Rocket draws a nozzle section with the same two masses in the throat and a schematic shock-diamond exhaust. Rocket here is a pneumatic chamber on Earth. The [Flight lab](LAB.md#send-a-parcel) treats the separate fictional orbital transfer.

![Valve bench section with two spring-damper masses driven by the Rust RK4 solution](../docs/media/readme/designer.png)

## Pass the elevation check

Choose Human. Press **Pulse**, then drag the trace or use comma and period. Space starts or stops the visual replay. M enables sound. Start at low device volume. The animation runs at one thirtieth speed and the normalized sound plays once at normal speed. The two tips display signed displacement from the same calculation that generated the sound. Their travel is exaggerated.

Raise Earth elevation to 8,849 m. Keep the clock between 104 and 108 ms and tune the lower mechanical mode to 145–155 Hz. Try changing only mass. One mass setting does not move. The check passes only when all three conditions are true.

**Human data** compares the current run with published measurements and shows why a rigid air chamber is a poor model of an entire human event. The comparison remains available for every preset. The uniform-sphere energy ratio is a scale illustration. The model has no human injury, damage or extinction setting.

## Reproduce the design

```sh
fart bench design 200 2 930 150 144 0.025 8849 --wav summit.wav > summit.json
```

Use unused paths. The CLI refuses an existing WAV. Shell redirection can replace an existing JSON file. Omit the numbers for the default. **Copy CLI** gives the exact numerical settings for the selected case.

| Argument in order | Desktop choices | Rust range |
| --- | --- | --- |
| Chamber volume, mL | 100, 200, 350 | 50–400 |
| Opening, mm² | 0.65, 1, 2 | 0.5–2 |
| Initial gauge pressure, Pa | 930, 2000 | 350–2400 |
| Mass of each element, mg | 75, 150, 310 | 50–350 |
| First spring, N/m | 32, 72, 144 | 30–150 |
| Damping ratio | 0.025, 0.12 | 0.015–0.2 |
| Idealized geopotential height, m | 0, 3000, 8849 | 0–9000 |

The 972 desktop combinations are generated offline by the Rust CLI. Intermediate values are available in the CLI and agent tool. The drawing is a parametric engineering illustration. Only the labeled dimensions are quantitative. There is no manufacturing export. Motion pairs are in micrometres, rounded after every twelfth audio sample starting with index zero. Use the original WAV for spectral analysis. The display samples are decimated without an anti-alias filter.

## Record a movie

On Linux with a graphical session, use a new output path. On macOS or Windows replace the first token with the installed desktop executable. All seven values must be desktop choices. The renderer uses [Godot movie mode](https://docs.godotengine.org/en/4.8/tutorials/animation/creating_movies.html).

```sh
~/.local/bin/fart-lab --write-movie summit.avi --fixed-fps 60 -- --film 200 2 930 150 144 0.025 8849
```

The movie includes the attenuated desktop mix and slow replay. Scientific audio analysis should use the paired WAV. The initial and ending holds are presentation time. Keep the JSON and WAV alongside the movie. A video codec cannot preserve the original pressure history.
