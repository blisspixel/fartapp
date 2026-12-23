# Assistive-Technology Pass Recording Sheet (#91)

> [!IMPORTANT]
> Automated Godot headless smoke checks, `AccessibilityTree` node checks, and Terminal Lab snapshots verify control presence, `accessibility_name` labels, modal focus trapping, focus order, and digest invariance, **not** human usability. Issue [#91](https://github.com/blisspixel/fartapp/issues/91) remains open until real human walkthrough notes from **VoiceOver (macOS)**, **Narrator (Windows)**, and **Orca (Linux)** are recorded against a named commit.

## Walkthrough Scope (Per `docs/research/INSTRUMENT_DESIGN.md`)

Complete both of the following tasks on a built desktop binary using **keyboard navigation + OS screen reader only** (no pointer clicks, no source peeks):

1. **Task A — Pinned Discharge Lab Run:**
   - Open `Lab & Bench -> Discharge` via `F6` or `Ctrl+K` / `Cmd+K`.
   - Select or adjust one parameter, pin it (`P` / `Pin run`), adjust a second parameter, and inspect comparison values.
   - Switch `Depth` to `Research` (`D`), navigate the `Discharge trace sample data table` rows with arrow keys, toggle SI / Imperial display units (`Settings -> Units`), and trigger `Export CSV` or `Copy CLI` (`Record SHA-256` must remain invariant).
2. **Task B — Constants & Nozzle Soundbench Selection:**
   - Open `Lab & Bench -> Constants & Nozzle -> Sounds`.
   - Switch `Humor & Fun Mode` on and off inside `Settings`, select a sound preset (or planetary acoustic voice), and confirm the screen reader announces the selected control cleanly without streaming per-frame announcements during playback.

Verify these requirements from [Desktop acceptance before a usability claim](research/INSTRUMENT_DESIGN.md#desktop-acceptance-before-a-usability-claim):

- Values announce explicit units (for example `"Opening: 1.00 mm²"`, `"Overpressure: 930 Pa (gauge)"` or `"0.135 psi (g)"`, and sample table rows with time, pressure, flow, and thrust units).
- Committed selections are announced once; animation playback frames never spam live regions.
- Opening `Settings` or `Command Palette (Ctrl+K)` traps keyboard focus inside the modal and returns focus to the triggering control on `Escape` / `Done`.
- `System`, `Light`, `Dark`, and WCAG AAA `High Contrast` themes plus `+12% Large Text` and `Reduced Motion` remain legible and functional throughout.

---

## Recording Sheet (Fill Out Per Platform Against Exact Commit SHA)

| Field | macOS (`VoiceOver`) | Windows (`Narrator`) | Linux (`Orca`) |
| --- | --- | --- | --- |
| **Git Commit / Tag** | `<sha / tag>` | `<sha / tag>` | `<sha / tag>` |
| **OS & Screen Reader Version** | `<macOS version + VoiceOver>` | `<Windows build + Narrator>` | `<Distro + Desktop + Orca>` |
| **Task A: Controls & Units Announced** | `<notes>` | `<notes>` | `<notes>` |
| **Task A: Sample Table Navigation** | `<notes>` | `<notes>` | `<notes>` |
| **Task B: Soundbench & Humor Toggle** | `<notes>` | `<notes>` | `<notes>` |
| **Modal Focus Trap & Escape Return** | `<pass/fail + notes>` | `<pass/fail + notes>` | `<pass/fail + notes>` |
| **Animation Frame Silence Verified?** | `<yes/no>` | `<yes/no>` | `<yes/no>` |
| **Unreachable Controls / Barriers Found** | `<none or list>` | `<none or list>` | `<none or list>` |
| **Recorder & Date (UTC)** | `<initials + YYYY-MM-DD>` | `<initials + YYYY-MM-DD>` | `<initials + YYYY-MM-DD>` |
