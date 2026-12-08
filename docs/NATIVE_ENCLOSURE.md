# Native Reference Enclosure (3.0)

The 3.0 Native Reference Enclosure is a thin native Godot 4 application
(`native/godot/`) wired directly to the Rust core through
`crates/fart-gdext` (`cdylib` + `rlib`).

## Architectural guarantees

- **Zero browser shells:** No Chromium, Electron, Tauri, embedded webview, HTML
  UI, or localhost web server.
- **Single source of scientific truth:** All thermodynamics, blowdown, acoustics,
  and ledger calculations execute inside `fart-core` / `fart-services`.
- **Capability-selected projections:** The `NoOccurrenceConformance` mode proves
  the enclosure refuses to fabricate a room, emitter, sound field, or haptics
  when no occurrence is declared.
- **Synchronized presentation revisions:** Every frame, caption, accessibility
  node, and opt-in automation action cites the same `presentation_revision` and
  `source_physics_digest`.
