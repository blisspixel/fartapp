# 1.0 Production Assurance Case

This document collects the production assurance evidence, requirements trace,
invariant registry binding, dependency inventory, hazard/threat summary, NIST
SSDF alignment, independent verification evidence, reproducible-build checks,
and explicit nonclaims for F.A.R.T. Lab (`fartapp` Go oracle and `fart` native
Rust workspace).

## 1. Requirements trace and ratified contracts

| Contract / Requirement | Canonical Specification | Executable Enforcement |
| --- | --- | --- |
| Core simulation equations and conservation ledgers | [SIMULATION.md](SIMULATION.md), [BLOWDOWN_REFERENCE.md](BLOWDOWN_REFERENCE.md) | `internal/idealmixturereservoir`, `internal/restrictionflow`, `internal/coupledblowdown`, `crates/fart-core` |
| Ratified wire contracts (RFC-001 through RFC-014) | [RFC_INDEX.md](RFC_INDEX.md) | `testdata/schemas/*.schema.json`, `internal/scenarioprobe/ratification_test.go`, `crates/fart-services/tests/wave12_ratification.rs`, `crates/fart-cli/tests/wave4_science.rs`, `crates/fart-cli/tests/wave10_propulsion_cli.rs` |
| Bounded universality and negative-space refusal | [UNIVERSALITY.md](UNIVERSALITY.md) | `testdata/scenarios/*.json`, `fart capability inspect`, `crates/fart-services/tests/wave13_assurance.rs` |
| Record identity vs context-occurrence separation | [RECORD_IDENTITY.md](RECORD_IDENTITY.md) | `crates/fart-services/src/archive.rs`, `crates/fart-services/src/worlds.rs` |
| Cross-language Go/Rust parity (8-ULP randomized + corpora) | [RUST_CORE.md](RUST_CORE.md), [VERIFICATION.md](VERIFICATION.md) | `crates/fart-cli/tests/parity.rs` (`FARTAPP_GO_ORACLE` on Linux, macOS, Windows) |
| Finite-volume 1D, axisymmetric, 3D, and in-process domain decomposition | [KOKKOS_BACKEND.md](KOKKOS_BACKEND.md) | `crates/fart-core/src/field.rs`, `crates/fart-core/src/field3d.rs`, `native/kokkos/fart_field_cabi_ref.c` |
| Native 2.0 TUI and 3.0 Reference Enclosure isolation | [NATIVE_ENCLOSURE.md](NATIVE_ENCLOSURE.md) | `crates/fart-tui`, `crates/fart-gdext`, `native/godot/` |
| Brand marks, community kit, and governance | [BRAND_AND_COMMUNITY.md](BRAND_AND_COMMUNITY.md) | `brand/manifest.json`, `brand/variants/`, `brand/community-kit/` |

## 2. Invariant registry binding

Of the 34 named invariants in `internal/assurance/registry.json`
([INVARIANTS.md](INVARIANTS.md)), 23 are currently bound directly to Go
executable checks in the Go registry metadata and 11 remain labeled
`design-candidate` in the Go registry while their executable checks live in
`crates/fart-core` / `crates/fart-services` tests (cross-language registry
unification is tracked under Wave 14). Current executable coverage spans:

1. **Mass, energy, and impulse conservation (`PHY-001`, `PHY-003`, `PHY-004`, `PHY-005`):**
   Closed thermodynamic, mechanical valve RK4, moving-boundary `p dV` bellows,
   and finite-volume ledgers across reservoir, restriction, coupled blowdown,
   1D/axisymmetric Euler, and 3D reflective-enclosure Euler solvers.
2. **Positivity, admissibility, and strict input validation (`PHY-002`, `JSON-001`, `CLI-001`–`CLI-005`):**
   Positive density, temperature, and pressure enforced on all continuum states;
   non-positive, non-finite, duplicate-key, or unknown inputs yield typed refusals
   without silent clamping.
3. **No implicit cross-law bridging (`ONT-001`, `CAP-001`–`CAP-008`, `SCN-001`–`SCN-004`):**
   `ContinuousPressureWave`, `DiscreteFieldState`, and `conformance.no-occurrence`
   refuse fabricated Earth anatomy, air composition, acoustic rooms, or social fields.
4. **Presentation, accessibility, and identity isolation (`OBS-001`, `ACC-001`, `ID-001`–`ID-002`, `DET-001`, `LOC-001`):**
   `HumorCue`, locale transcreation, TUI color/ASCII/screen-reader modes, and
   Godot Settings/staging never mutate authoritative physics or audio digests.
5. **Memory safety and narrow boundaries (`SURF-001`, `ART-001`, `CMP-001`–`CMP-002`):**
   `#![forbid(unsafe_code)]` across all six Rust workspace crates (`fart-domain`,
   `fart-core`, `fart-services`, `fart-tui`, `fart-gdext`, `fart-cli`);
   dependency-free Go standard-library oracle.

## 3. Dependency inventory and supply-chain discipline

- **Go (`go.mod`):** Zero third-party modules (`stdlib` only).
- **Rust (`Cargo.lock`, `.cargo/deny.toml`):** Strictly allowlisted minimal
  dependency graph (22 external crates / 28 workspace+external packages in
  `Cargo.lock`) enforced in CI by `cargo deny --locked check` (licenses,
  advisories, bans, and sources).
- **Zero browser runtimes or cloud audio APIs:** No Electron, WebView, Chromium,
  or paid voice API dependencies exist anywhere in the workspace.
- **GitHub Actions (`.github/workflows/`):** All actions pinned to immutable
  40-character commit SHAs verified by `go run ./tools/repoquality repository`.

## 4. Hazard, safety, and threat summary

- **Acoustic digital caps:** Procedural WAV synthesis enforces local digital
  ceilings (discrete sample peak and 4× polyphase BS.1770-5 Annex 2 intersample
  true peak `<= -1.0 dBFS`, whole-clip RMS `<= -18.0 dBFS` in
  `crates/fart-core/src/acoustics.rs`) and writes deterministically offline
  without requiring audio hardware. Local digital caps do not establish listener
  SPL, headphone exposure, or ITU-T H.872 personal audio compliance.
- **File safety:** All CLI export paths use atomic no-clobber creation unless
  explicitly overridden with `--force`, and archive readers enforce size,
  duplicate-key, and path-traversal limits (`crates/fart-services/tests/wave13_assurance.rs`).
- **Agent and protocol security:** Expiring role-bound `play_handle` tokens,
  strict spectator isolation, hidden ground-truth sealing, and bounded stdio
  JSON-RPC framing are documented in [AGENT_THREAT_MODEL.md](AGENT_THREAT_MODEL.md).

## 5. NIST SSDF (SP 800-218) practice alignment

| SSDF Group | Repository Practice |
| --- | --- |
| PO (Prepare the Organization) | Pinned Go/Rust toolchains, explicit architecture contracts ([PROJECT_LAYOUT.md](PROJECT_LAYOUT.md), [QUALITY.md](QUALITY.md)) |
| PS (Protect the Software) | Branch protection, signed commit/release provenance, TUF anti-rollback check (`fart update verify`) |
| PW (Produce Well-Secured Software) | `unsafe_code = "forbid"`, strict Clippy/rustdoc `-D warnings`, Go `-race`, fuzzing, hostile archive stress suite, CodeQL across Go/Rust/C/Actions |
| RV (Respond to Vulnerabilities) | Automated `cargo deny` advisory gate, explicit security policy ([SECURITY.md](../SECURITY.md)), deprecation and migration policy ([RELEASE_AND_COMPATIBILITY.md](RELEASE_AND_COMPATIBILITY.md)) |

## 6. Independent verification and reproducible builds

- **Software verification vs. empirical validation:** Cross-language Go/Rust
  agreement, analytical manufactured solutions, Sod shock-tube convergence,
  Trefethen Theorem 19.3 quadrature bounds, and MPI/serial bit-near parity
  (`max rel err < 1e-13`) establish **code and solution verification**. They do
  **not** constitute empirical or biological validation.
- **Reproducible builds:** Both `go build -trimpath` and `cargo build --locked`
  use deterministic pinned toolchains and locked dependency trees; canonical
  JSON (`RFC 8785`) and SHA-256 digests (`fart archive verify`) verify artifact
  reproducibility across Linux, macOS, and Windows CI runners.

## 7. Explicit nonclaims

- No empirical biological, anatomical, medical, or clinical calibration is claimed.
- No cryptographic authorship proof is implied by unsigned local content digests.
- No wall-clock real-time determinism or multi-vendor GPU bit-identity is promised.
