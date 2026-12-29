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
| CLI commands & exit codes | `0` = verified/completed, `1` = usage/refusal/failure, `2` = command owned by the other CLI (`fart` implements all 52 commands natively; legacy `fartapp` exits `2` for Rust-only commands) | `crates/fart-cli`, `internal/cli/parity.tsv` |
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
- **Pinned development toolchains:** Go `1.27.5`, Rust `1.100.1` (`rust-toolchain.toml`),
  and C11 (`native/kokkos/fart_field_cabi_ref.c`) verified in GitHub Actions CI.

## 5. Release signing, checksums, SBOM, provenance, and install/uninstall checks

Every tagged release bundle follows a reproducible verification pipeline:

1. **Checksums:** Deterministic `SHA256SUMS` covering all compiled binaries,
   schemas, completions (`fart config bash|zsh|fish|powershell`), and ROFF
   manpage (`fart config manpage`).
2. **SBOM & provenance:** CycloneDX JSON inventory generated from locked `Cargo.lock`,
   paired with GitHub artifact build provenance
   attestations and TUF anti-rollback metadata verifiable offline via
   `fart update verify`. The inventory lists the Rust crates in the zip. It does
   not list the Go oracle, which is not a release file.
3. **Attestations & signing:** GitHub artifact attestations sign the release ZIPs,
   companion metadata JSONs, and `SHA256SUMS` prior to publication (these are not
   OS-native code signatures or Apple notarization); unsigned developer builds
   report their commit via `fart version`. A source build of the Go oracle
   reports its commit via `fartapp version`.
4. **Install / uninstall hygiene:** Binaries are self-contained executables with
   zero system-wide registry mutations, zero background daemons, and zero
   auto-elevation; uninstalling removes only the binary and user-created archives.

## Verifying the rc.15 bundles

Download the ZIP and matching JSON for your platform from GitHub Releases.
Authenticate both before unpacking or executing anything. Using the Linux
x86-64 pair as an example, run the following from the download directory.

```sh
base=fartapp-v0.9.0-rc.15-x86_64-unknown-linux-gnu
for file in "$base.zip" "$base.json" SHA256SUMS; do
  gh attestation verify "$file" --repo blisspixel/fartapp \
    --signer-workflow blisspixel/fartapp/.github/workflows/release.yml \
    --deny-self-hosted-runners || exit 1
done
sha256sum --check --ignore-missing SHA256SUMS
unzip "$base.zip" -d lab
(cd lab && sha256sum --check SHA256SUMS)
./lab/fart update verify --meta "$base.json" --artifact "$base.zip"
```

Check that the attestation source digest is the commit of the intended tag.
The offline command checks the archive digest, linked metadata hashes, minimum
release sequence (15 for rc.15), expiry against the system clock, and Ed25519
signatures against compiled-in pinned keys (or an explicit `--pubkey <64-hex>`
pin); unpinned CI builds signed with an ephemeral per-build key require either
supplying the signed receipt's `--pubkey` or configuring `FART_TUF_ROOT_PUBKEY_HEX`
and `FART_TUF_SIGNING_KEY_HEX` in the release environment (`#95`). It accepts
regular archives up to 128 MiB and does not persist update state or install
anything. The no-argument command is a self-test.
GitHub artifact attestations provide the signatures for distribution. These
are not OS-native code signatures or Apple notarization.

Maintainers dispatch **Release bundles** on green main and verify its source
commit before tagging. The read-only build uploads five CLI ZIP/JSON pairs and
four desktop ZIPs. The attestation job signs all fourteen archives/metadata files
and `SHA256SUMS` (fifteen release files total). Download the `release-assets`
artifact, verify it, and attach all fifteen files to an empty draft before
publication. Each CLI archive includes `fart`, the license, completion scripts,
the manpage, schemas, a CycloneDX lockfile inventory, and internal SHA256SUMS.
The Go oracle is not in the archive. CI still builds it for parity.

## 6. Algorithm-agile TUF v2 metadata and offline root rotation

To prepare for long-horizon publisher metadata trust ahead of NSA CNSA 2.0
milestones (acquisition gate 2027-01-01, legacy retirement 2030-12-31,
operational mandate 2031-12-31) and NIST IR 8547 (classical public-key
cryptography deprecated after 2030, disallowed after 2035), `fart-services`
implements an algorithm-agile TUF v2 layer (`crates/fart-services/src/tuf_agile.rs`)
alongside historical v1 Ed25519 verification (`#139`):

- **Versioned schemas and metadata ceiling:** `fart.tuf-root/v2` and
  `fart.tuf-update-bundle/v2` raise the bounded metadata ceiling to `256 KiB`
  so multi-key transition roots and bundles can carry NIST FIPS 204 `ML-DSA-87`
  public keys (`2,592` bytes) and signatures (`4,627` bytes) without loosening
  input bounds.
- **Suite and digest agility:** Standardized signature suites are strictly
  `ed25519` (active pure-Rust RFC 8032 verifier) and `ml-dsa-87` (active
  pure-Rust NIST FIPS 204 Category 5 verifier via `fips204 = "=0.5.2"`).
  Unknown or ad-hoc composite suite names fail closed. Cross-role
  (`timestamp -> snapshot -> targets`) and target payload bindings support real
  streaming `sha256`, `sha384`, and `sha512` digests with policy-enforced
  `min_digest_bits` (`256`, `384`, or `512`).
- **RFC 10073 section 9.3 key separation:** Roots, root rotations, and update
  bundles enforce strict key separation across classical Ed25519 and PQ
  ML-DSA-87 slots, rejecting duplicate key IDs, duplicate raw key or signature
  bytes, embedded Ed25519 key material inside ML-DSA-87 public keys, and keys
  or signatures from suites incompatible with the active policy.
- **Monotonic transition policies and offline root rotation:** Root documents
  declare `suite_policy` (`legacy-ed25519` < `dual-transition` <
  `post-quantum-only`), `min_digest_bits`, `min_tls_version` (`"1.3"`), and
  `threshold`. `verify_root_rotation_chain` and
  `verify_root_rotation_chain_default` enforce TUF Section 5.3 sequential
  version increments (`v + 1`), dual-threshold authentication under both the
  prior root and the new root, strict anti-downgrade on suite policy and digest
  strength, expiry checks, and atomic refusal on any error.
- **Historical metadata preservation:** Existing `fart.tuf-update-bundle/v1`
  bundles continue to verify when the active trust root permits
  `legacy-ed25519` with `min_digest_bits = 256` and `threshold = 1`, and are
  refused once a rotated root mandates `dual-transition`, `post-quantum-only`,
  or `>= 384`-bit digests.
- **Transport floor:** `scripts/install.sh` (`--tlsv1.3`) and
  `scripts/install.ps1` (`[Net.SecurityProtocolType]::Tls13`) enforce TLS 1.3
  minimum to prevent downgrade before hybrid PQ key exchange.
- **Native verifier backend and honest non-claims:** `fartapp` uses the
  pure-Rust `fips204 = "=0.5.2"` crate (`MIT OR Apache-2.0`, zero C/FFI,
  compatible with `#![forbid(unsafe_code)]`) for `NativeMlDsa87Verifier` as the
  default `MlDsa87Verifier` backend (`"native-fips204-ml-dsa-87"`), while
  retaining `UnavailableMlDsa87Verifier` as an explicit fail-closed test and
  fallback stub. Inspect live backend status offline with `fart update policy`.
  No FIPS 140-3 CMVP module validation is claimed (`fips_validation_claimed:
  false`), no PQ certification is claimed (`pq_certification_claimed: false`),
  no live PQ signing keys are issued (`live_pq_keys_issued: false`), Issue
  `#139` remains open for the production offline root key ceremony and live
  release key provisioning, and native OS code signing / notarization remains
  tracked separately in `#95`.
