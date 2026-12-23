# Task Workspaces Walkthrough Guide (#110)

All F.A.R.T. Lab surfaces (`fart catalog`, Terminal Lab `fart tui`, and the Native Desktop) organize every capability into the **five fixed workspaces** below while keeping solvers, physics outputs, JSON schemas, and exported CSV rows strictly invariant and SI.

| Order | Workspace | Included Destinations | CLI Filter |
| ---: | --- | --- | --- |
| 1 | **Play & Missions** | Flight, Pier 9, Relay, Missions | `fart catalog --workspace play` |
| 2 | **Lab & Bench** | Discharge Bench (+ async `Live Solve`), Designer, Constants & Nozzle (`Cutaway`, `Ascent`, `Porkchop`, `Sounds` incl. 5-Gas bank, live off-atlas `P0` solve) | `fart catalog --workspace bench` |
| 3 | **Analyze** | Inference, Scale, Lab Visuals (`Schlieren CFD`, `Mic Array`, `Credibility & UQ`, `Extremes`), Research sample table & residuals | `fart catalog --workspace analyze` |
| 4 | **Library & Cases** | Replays (`Experiment`, `Compare`, `Evidence`), Enclosure Modes | `fart catalog --workspace library` |
| 5 | **Settings** | Theme (incl. WCAG AAA High Contrast), Humor On/Off, Colormap, Reduced Motion, +12% Text Scale, Depth, SI / Imperial display units, Optional User Presets, Command Palette / Shortcuts | `fart catalog --workspace settings` |

---

## Navigation Rules Across Surfaces

- **Single visual cycle order:** `F6` advances strictly left-to-right across workspaces and sub-views (`Flight -> Pier 9 -> Relay -> Missions -> Discharge -> Designer -> Constants & Nozzle -> Inference -> Scale -> Lab Visuals -> Replays -> Enclosure Modes`); `Shift+F6` moves backward. `Ctrl+PageDown` / `Ctrl+PageUp` (`Cmd+PageDown` / `Cmd+PageUp` on macOS) switch workspaces directly.
- **Always-visible navigation:** Top workspace tabs, Command Palette search button (`Ctrl+K` / `Cmd+K`), `Depth` selector, and Settings gear stay visible on every page including **Replays**.
- **Display-only units (`SI` / `Imperial`):** Toggling Imperial units changes only displayed labels (`fl oz`, `in²`, `psi (gauge)`), with units always printed explicitly. `Copy CLI`, `Copy Worksheet`, `Export CSV`, and `record_sha256` digests remain strictly SI and byte-identical.
- **Optional user presets:** Selecting a preset (`Player`, `Student`, `Lab Pro`, `Propulsion`, `Educator`, `Researcher`, `Accessible`) sets only starting workspace, depth, humor, and units—never hiding scientific tools and never overriding accessibility preferences (`High Contrast`, `Large Text`, `Reduced Motion`).

---

## Walkthrough Notes by User Type

### 1. Curious Player or Student (`Player` / `Student` presets)

- **Desktop goal:** Launch, inspect an ordinary release, hear it (after lowering volume), and start one mission in 3 actions or fewer.
- **Steps:**
  1. Press `Ctrl+K` (or click **Lab & Bench** -> **Discharge**), ensure **Depth: Explorer** for Square-vs-Circle comparison or **Depth: Lab** for linked pressure/flow traces.
  2. Click **Play** (`Space`) or adjust **Volume / Opening** sliders; pin a baseline (`P`) and cycle **Missions** (`Last call`, `Photo finish`, `Perfect alibi`).
  3. Open **Play & Missions -> Flight** (`F6`) to launch the 4 g courier and toggle the fictional orbital assist (`E`).
- **Terminal equivalent:** `fart tui --live` (`1..5`, `p`, `d`, `?` for workspace help).

### 2. Student Exploring Causal Inference

- **Desktop goal:** Compare double volume vs double opening, then inspect confounding on the four-run Inference card.
- **Steps:**
  1. In **Lab & Bench -> Discharge**, pin `100 mL, 1.0 mm²`, double both sliders, and confirm `t99` returns to `52.55 ms` while initial flow doubles.
  2. Switch to **Analyze -> Inference**, cycle **Case A / Case B / Case C**, and click **Reveal fourth reading** to compare predicted vs confounded fits.

### 3. Biologist or Clinician (`Biologist / Lab Pro` preset: `Research` depth, Humor `Off`)

- **Desktop goal:** Inspect two-mass valve anatomy data cleanly with explicit SI units and reproducible export.
- **Steps:**
  1. Select preset `Lab Pro` inside **Settings** (turns Humor **Off**, sets **Depth: Research**, and opens **Lab & Bench**).
  2. Open **Designer** -> **Human**, click **Human data** to inspect the Suarez et al. passage comparison, and use **Copy CLI** (`fart bench design ...`).
  3. Use `fart forensic <recording.wav>` from CLI for YIN `f0` contours, ABC posterior uncertainty intervals, and dry-vs-wet Bayes factors.

### 4. Aerospace / Propulsion Engineer (`Propulsion` preset: `Nozzle` view, Humor `Off`, `Research` depth)

- **Desktop goal:** Evaluate a live off-atlas De Laval chamber pressure through the Rust solver and export its CLI/digest.
- **Steps:**
  1. Open **Lab & Bench -> Constants & Nozzle -> Nozzle**.
  2. Select `shock-inside-bell` (`NORMAL SHOCK`), move the **Off-Atlas Chamber P0 Scale** slider (or click **Live 1.125x P0**) to invoke `fart propulsion nozzle shock-inside-bell --chamber-pa ...` through the live Rust binary.
  3. Inspect the live `I_sp`, `Thrust`, mass-continuity residual, Shock `Δs/R`, and `record_sha256` while verifying the `"simulation only"` scope line remains intact.

### 5. Researcher / Educator (`Researcher` / `Educator` preset)

- **Desktop goal:** Inspect solver convergence residuals, navigate trace samples via keyboard, and export a CSV/worksheet DAG.
- **Steps:**
  1. Enable **Depth: Research** (`D`) in **Discharge** to inspect `DQK15` error estimates, `Cd·A` identifiability, and full SHA-256 digests.
  2. Move keyboard focus (`Tab` / Arrow keys) through the navigable sample data table, then trigger **Export CSV** or **Copy Worksheet** (`fart.worksheet/v1`).

### 6. Accessibility & Keyboard-Only User (`Accessible` preset)

- **Coverage:** Every screen, mission, preset, and unit toggle is reachable by `Tab` / `Shift+Tab`, `F6` / `Shift+F6`, `Ctrl+PgUp` / `Ctrl+PgDn`, and `Ctrl+K` / `Cmd+K` Command Palette; high-contrast WCAG AAA theme, +12% text scale, Reduced Motion, modal focus trapping, and navigable sample tables operate independently of humor or workspace selection.
- **Verification boundary:** Automated headless Godot smoke tests check control visibility, `accessibility_name` coverage, focus links, modal focus trapping, quiet live announcements, order parity, and digest invariance across OSes. Human assistive-technology validation with VoiceOver (macOS), Narrator (Windows), and Orca (Linux) remains separately tracked in issue [#91](https://github.com/blisspixel/fartapp/issues/91) using [ACCESSIBILITY_PASS_TEMPLATE.md](ACCESSIBILITY_PASS_TEMPLATE.md).
