# Release, Versioning, and Compatibility Policy

This document freezes the 1.0 compatibility, semantic versioning, migration,
platform support, and release-artifact verification contract for F.A.R.T. Lab.

## 1. Semantic versioning (SemVer 2.0.0)

- **Major (`X.0.0`):** Breaking changes to ratified CLI commands, exit-code
  semantics, canonical JSON/JSONL field contracts, error-family codes, or
  `.fart` archive schema versions.
- **Minor (`1.Y.0`):** Backwards-compatible new subcommands, optional JSON fields
  (strictly ignored by unknown-field-tolerant consumers or versioned via new
  schema URIs), new versioned models, or new expansion packs.
- **Patch (`1.Y.Z`):** Bug fixes, numerical accuracy refinements within declared
  tolerances, security/dependency updates, and documentation corrections.

## 2. Wire and format compatibility guarantees

| Surface | Guarantee | Canonical Source |
| --- | --- | --- |
| CLI commands & exit codes | `0` = verified/completed, `1` = usage/refusal/failure, `2` = delegated to Go oracle (`fartapp`) | `crates/fart-cli`, `internal/cli/parity.tsv` |
| JSON & JSONL records | Explicit `"schema"` field on every output; strict duplicate/unknown/null refusal on inputs | [RFC_INDEX.md](RFC_INDEX.md), `testdata/schemas/` |
| Error codes | Stable `FART-E-<FAMILY>-<NNNN>` prefixes across Go and Rust | `crates/fart-services/src/lib.rs` |
| `.fart` archives | `fart.archive/v1` forward-verified; legacy `.fartevidence` migrated via `fart archive migrate` | `crates/fart-services/src/archive.rs` |
| C-ABI field solver | Explicit `abi_version = 1` handshake (`include/fart_field_cabi.h`) | [KOKKOS_BACKEND.md](KOKKOS_BACKEND.md) |

## 3. Deprecation and migration windows

- Deprecated CLI flags, schemas, or model versions remain functional for at least
  one full minor release cycle with explicit machine-readable deprecation notices
  before removal in the next major release.
- Migration utilities (`fart archive migrate`) preserve source digests and never
  overwrite source artifacts in place.

## 4. Supported platforms and minimum toolchains

- **Operating systems:** Linux (`x86_64`, `aarch64`), macOS (`arm64`, `x86_64`),
  and Windows (`x86_64`).
- **Pinned development toolchains:** Go `1.27.4`, Rust `1.100.1` (`rust-toolchain.toml`),
  and C11 (`native/kokkos/fart_field_cabi_ref.c`) verified in GitHub Actions CI.

## 5. Release signing, checksums, SBOM, provenance, and install/uninstall checks

Every tagged release bundle follows a reproducible verification pipeline:

1. **Checksums:** Deterministic `SHA256SUMS` covering all compiled binaries,
   schemas, completions (`fart config bash|zsh|fish|powershell`), and ROFF
   manpage (`fart config manpage`).
2. **SBOM & provenance:** CycloneDX/SPDX inventory generated from locked `Cargo.lock`
   and dependency-free `go.mod`, paired with SLSA build provenance attestations
   and TUF anti-rollback metadata verifiable offline via `fart update verify`.
3. **Signing / notarization:** Release artifacts and checksum manifests are signed
   prior to publication; unsigned developer builds report their exact commit hash
   via `fart version` and `fartapp version`.
4. **Install / uninstall hygiene:** Binaries are self-contained executables with
   zero system-wide registry mutations, zero background daemons, and zero
   auto-elevation; uninstalling removes only the binary and user-created archives.
