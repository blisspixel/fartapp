//! Algorithm-agile TUF v2 update metadata, SHA-384/SHA-512 digest agility,
//! native pure-Rust FIPS 204 ML-DSA-87 verification, RFC 10073 section 9.3
//! key-separation rules, TLS 1.3 minimum fetch policy, and authenticated
//! offline root rotation (`#139`).
//!
//! Uses only the audited workspace crates (`serde`, `serde_json`,
//! `serde_json_canonicalizer`, `sha2`, `fips204`) under `#![forbid(unsafe_code)]`.
//! Historical `fart.tuf-update-bundle/v1` bundles remain verifiable whenever
//! the active trust root policy permits `legacy-ed25519` and 256-bit digests.
//!
//! No custom lattice cryptography is invented here: `ml-dsa-87` verification
//! defaults to [`NativeMlDsa87Verifier`] backed by the pure-Rust `fips204`
//! crate, while [`UnavailableMlDsa87Verifier`] remains available as an
//! explicit fail-closed stub for tests and policy audits. FIPS 140-3 CMVP
//! module validation is not claimed (`fips_validation_claimed: false`).

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use fips204::traits::{KeyGen as _, SerDes as _, Signer as _, Verifier as _};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256, Sha384, Sha512};

use crate::lab10::{
    PinnedEd25519Key, decode_lower_hex_fixed, parse_ed25519_pubkey_hex,
    verify_tuf_update_bundle_with_keys_reader,
};

/// Schema identifier for algorithm-agile TUF v2 root metadata documents.
pub const TUF_ROOT_V2_SCHEMA: &str = "fart.tuf-root/v2";

/// Schema identifier for algorithm-agile TUF v2 update bundles.
pub const TUF_BUNDLE_V2_SCHEMA: &str = "fart.tuf-update-bundle/v2";

/// Schema identifier for algorithm-agile TUF v2 verification receipts.
pub const TUF_VERIFICATION_V2_SCHEMA: &str = "fart.tuf-update-verification/v2";

/// Schema identifier for the offline algorithm-agility policy report.
pub const TUF_AGILITY_POLICY_SCHEMA: &str = "fart.tuf-agility-policy/v1";

/// Maximum bounded byte size for algorithm-agile TUF v2 metadata documents
/// (`256 KiB` accommodates multi-key FIPS 204 ML-DSA-87 2,592-byte public keys
/// and 4,627-byte signatures in dual-root transition envelopes).
pub const MAX_AGILE_METADATA_BYTES: usize = 256 * 1024;

/// FIPS 204 ML-DSA-87 (CNSA 2.0 Category 5) public key byte length.
pub const ML_DSA_87_PUBLIC_KEY_BYTES: usize = 2_592;

/// FIPS 204 ML-DSA-87 (CNSA 2.0 Category 5) signature byte length.
pub const ML_DSA_87_SIGNATURE_BYTES: usize = 4_627;

const _: () = assert!(fips204::ml_dsa_87::PK_LEN == ML_DSA_87_PUBLIC_KEY_BYTES);
const _: () = assert!(fips204::ml_dsa_87::SIG_LEN == ML_DSA_87_SIGNATURE_BYTES);

/// Ed25519 (RFC 8032) public key byte length.
pub const ED25519_PUBLIC_KEY_BYTES: usize = 32;

/// Ed25519 (RFC 8032) signature byte length.
pub const ED25519_SIGNATURE_BYTES: usize = 64;

/// Required minimum TLS transport version for update fetches (prevents PQ KEX downgrade).
pub const REQUIRED_MIN_TLS_VERSION: &str = "1.3";

const TUF_ROOT_V2_DOMAIN: &[u8] = b"fart.tuf-root/v2\n";
const TUF_BUNDLE_V2_DOMAIN: &[u8] = b"fart.tuf-update-bundle/v2\n";

/// Standardized signature suites recognized by the TUF v2 metadata schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TufSigSuite {
    /// RFC 8032 Ed25519 (32-byte public key, 64-byte signature; active today).
    Ed25519,
    /// NIST FIPS 204 ML-DSA-87 / CNSA 2.0 (2,592-byte public key, 4,627-byte signature).
    MlDsa87,
}

impl TufSigSuite {
    /// Canonical lowercase wire identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ed25519 => "ed25519",
            Self::MlDsa87 => "ml-dsa-87",
        }
    }

    /// Parse a strict canonical suite name; unknown or custom composite names fail closed.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "ed25519" => Ok(Self::Ed25519),
            "ml-dsa-87" => Ok(Self::MlDsa87),
            _ => Err(format!("unknown or unsupported signature suite: {raw}")),
        }
    }

    /// Expected raw public key byte length for this suite.
    #[must_use]
    pub const fn pubkey_bytes(self) -> usize {
        match self {
            Self::Ed25519 => ED25519_PUBLIC_KEY_BYTES,
            Self::MlDsa87 => ML_DSA_87_PUBLIC_KEY_BYTES,
        }
    }

    /// Expected raw signature byte length for this suite.
    #[must_use]
    pub const fn signature_bytes(self) -> usize {
        match self {
            Self::Ed25519 => ED25519_SIGNATURE_BYTES,
            Self::MlDsa87 => ML_DSA_87_SIGNATURE_BYTES,
        }
    }
}

/// Supported cryptographic hash algorithms for cross-role and artifact binding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TufDigestAlg {
    /// SHA-256 (256-bit; legacy v1 compatibility).
    Sha256,
    /// SHA-384 (384-bit; CNSA 2.0 minimum).
    Sha384,
    /// SHA-512 (512-bit; CNSA 2.0 strong).
    Sha512,
}

impl TufDigestAlg {
    /// Canonical lowercase JSON field name.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sha256 => "sha256",
            Self::Sha384 => "sha384",
            Self::Sha512 => "sha512",
        }
    }

    /// Parse a canonical hash algorithm identifier.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "sha256" => Ok(Self::Sha256),
            "sha384" => Ok(Self::Sha384),
            "sha512" => Ok(Self::Sha512),
            _ => Err(format!("unknown or unsupported digest algorithm: {raw}")),
        }
    }

    /// Output width in bits.
    #[must_use]
    pub const fn bits(self) -> u16 {
        match self {
            Self::Sha256 => 256,
            Self::Sha384 => 384,
            Self::Sha512 => 512,
        }
    }

    /// Expected lowercase hex string length.
    #[must_use]
    pub const fn hex_len(self) -> usize {
        (self.bits() as usize) / 4
    }

    /// Compute the lowercase hex digest of `bytes`.
    #[must_use]
    pub fn digest_hex(self, bytes: &[u8]) -> String {
        match self {
            Self::Sha256 => encode_lower_hex(&Sha256::digest(bytes)),
            Self::Sha384 => encode_lower_hex(&Sha384::digest(bytes)),
            Self::Sha512 => encode_lower_hex(&Sha512::digest(bytes)),
        }
    }
}

/// Monotonic signature-suite transition policy enforced by a trust root.
///
/// Ordered strictly from weakest to strongest so root rotation refuses silent
/// downgrades (`LegacyEd25519 < DualTransition < PostQuantumOnly`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TufSuitePolicy {
    /// Classical Ed25519 only (historical v1 and pre-PQ transition compatibility).
    LegacyEd25519,
    /// Explicit dual-signature transition requiring both Ed25519 and FIPS 204 ML-DSA-87.
    DualTransition,
    /// Post-quantum ML-DSA-87 only (requires >= 384-bit digests per CNSA 2.0).
    PostQuantumOnly,
}

impl TufSuitePolicy {
    /// Canonical lowercase wire identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::LegacyEd25519 => "legacy-ed25519",
            Self::DualTransition => "dual-transition",
            Self::PostQuantumOnly => "post-quantum-only",
        }
    }

    /// Parse a canonical suite policy identifier.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "legacy-ed25519" => Ok(Self::LegacyEd25519),
            "dual-transition" => Ok(Self::DualTransition),
            "post-quantum-only" => Ok(Self::PostQuantumOnly),
            _ => Err(format!("unknown TUF suite policy: {raw}")),
        }
    }
}

/// Pluggable FIPS 204 ML-DSA-87 verification backend boundary.
///
/// Production builds default to [`NativeMlDsa87Verifier`] backed by the
/// pure-Rust `fips204` crate; [`UnavailableMlDsa87Verifier`] remains available
/// as an explicit fail-closed stub.
pub trait MlDsa87Verifier {
    /// Human-readable backend status reported in receipts (e.g. `"native-fips204-ml-dsa-87"` or `"not-compiled-in"`).
    fn backend_status(&self) -> &'static str;

    /// Verify a raw FIPS 204 ML-DSA-87 signature (4,627 bytes) under a 2,592-byte public key.
    fn verify_ml_dsa_87(
        &self,
        pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES],
        msg: &[u8],
        sig: &[u8; ML_DSA_87_SIGNATURE_BYTES],
    ) -> Result<bool, String>;
}

/// Default native pure-Rust NIST FIPS 204 ML-DSA-87 verifier (`fips204`).
///
/// Performs FIPS 204 Algorithm 3 (`ML-DSA.Verify`) with an empty FIPS 204
/// context string (`b""`), because TUF v2 domain separation is carried inside
/// the canonical signing payload. This does not claim FIPS 140-3 CMVP module
/// validation (`fips_validation_claimed: false`).
#[derive(Debug, Clone, Copy, Default)]
pub struct NativeMlDsa87Verifier;

impl MlDsa87Verifier for NativeMlDsa87Verifier {
    fn backend_status(&self) -> &'static str {
        "native-fips204-ml-dsa-87"
    }

    fn verify_ml_dsa_87(
        &self,
        pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES],
        msg: &[u8],
        sig: &[u8; ML_DSA_87_SIGNATURE_BYTES],
    ) -> Result<bool, String> {
        let pk = fips204::ml_dsa_87::PublicKey::try_from_bytes(*pubkey)
            .map_err(|e| format!("invalid ml-dsa-87 public key encoding: {e}"))?;
        Ok(pk.verify(msg, sig, &[]))
    }
}

/// Return the default native FIPS 204 ML-DSA-87 verifier backend.
#[must_use]
pub const fn default_ml_dsa_87_verifier() -> NativeMlDsa87Verifier {
    NativeMlDsa87Verifier
}

/// Explicit fail-closed ML-DSA-87 stub verifier for tests and fallback audits.
#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailableMlDsa87Verifier;

impl MlDsa87Verifier for UnavailableMlDsa87Verifier {
    fn backend_status(&self) -> &'static str {
        "not-compiled-in"
    }

    fn verify_ml_dsa_87(
        &self,
        _pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES],
        _msg: &[u8],
        _sig: &[u8; ML_DSA_87_SIGNATURE_BYTES],
    ) -> Result<bool, String> {
        Err(
            "ml-dsa-87 cryptographic verifier backend is not compiled in; refusing unverified PQ claim"
                .to_owned(),
        )
    }
}

/// One validated key entry inside a TUF v2 trust root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TufRootKey {
    /// Lowercase SHA-256 hex digest of `public_key` bytes.
    pub key_id: String,
    /// Cryptographic suite owning this public key.
    pub suite: TufSigSuite,
    /// Raw public key bytes (32 bytes for Ed25519, 2,592 bytes for ML-DSA-87).
    pub public_key: Vec<u8>,
}

/// Parsed, schema-validated TUF v2 root document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TufRootMetadata {
    /// Monotonic root version (`>= 1`).
    pub version: u64,
    /// Expiry tick (valid iff `current_tick < expires_tick`).
    pub expires_tick: u64,
    /// Active signature-suite policy.
    pub suite_policy: TufSuitePolicy,
    /// Minimum digest strength in bits (`256`, `384`, or `512`).
    pub min_digest_bits: u16,
    /// Minimum TLS version enforced for update fetches (`"1.3"`).
    pub min_tls_version: String,
    /// Required distinct valid signatures per required suite (`>= 1`).
    pub threshold: usize,
    /// Pinned public keys declared by this root.
    pub keys: Vec<TufRootKey>,
}

/// Active verified trust state maintained across offline root rotations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TufTrustState {
    /// Currently pinned active root metadata.
    pub root: TufRootMetadata,
    /// Number of authenticated rotations completed from the initial trust anchor.
    pub rotations_applied: usize,
}

impl TufTrustState {
    /// Construct an initial trust state from a validated pinned root JSON document.
    pub fn from_pinned_root_json(root_json: &str) -> Result<Self, String> {
        let doc = parse_agile_json(root_json)?;
        let root = parse_root_object(&doc)?;
        Ok(Self {
            root,
            rotations_applied: 0,
        })
    }

    /// Extract pinned Ed25519 keys for historical v1 bundle compatibility.
    #[must_use]
    pub fn pinned_ed25519_keys(&self) -> Vec<PinnedEd25519Key> {
        self.root
            .keys
            .iter()
            .filter(|k| k.suite == TufSigSuite::Ed25519 && k.public_key.len() == 32)
            .map(|k| {
                let mut pk = [0_u8; 32];
                pk.copy_from_slice(&k.public_key);
                PinnedEd25519Key {
                    key_id: k.key_id.clone(),
                    public_key: pk,
                }
            })
            .collect()
    }
}

fn encode_lower_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_lower_hex_len(s: &str, expected_len: usize) -> bool {
    s.len() == expected_len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn decode_lower_hex_vec(hex: &str, expected_bytes: usize) -> Result<Vec<u8>, String> {
    if !is_lower_hex_len(hex, expected_bytes * 2) {
        return Err(format!(
            "expected {} lowercase hex characters ({} bytes)",
            expected_bytes * 2,
            expected_bytes
        ));
    }
    let mut out = Vec::with_capacity(expected_bytes);
    for i in 0..expected_bytes {
        let byte = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)
            .map_err(|_| "invalid hex byte".to_owned())?;
        out.push(byte);
    }
    Ok(out)
}

/// Compute canonical lowercase SHA-256 `key_id` for any suite's raw public key bytes.
#[must_use]
pub fn key_id_for_raw_pubkey(pubkey: &[u8]) -> String {
    encode_lower_hex(&Sha256::digest(pubkey))
}

fn parse_agile_json(raw: &str) -> Result<Value, String> {
    if raw.len() > MAX_AGILE_METADATA_BYTES {
        return Err("TUF v2 metadata exceeds 256 KiB limit".to_owned());
    }
    crate::json::document(
        raw.as_bytes(),
        crate::json::Limits {
            nodes: 2048,
            array: 64,
            journal: 64,
        },
    )
    .map_err(|d| format!("invalid TUF v2 JSON: {}", d.reason_code))
}

fn parse_root_object(doc: &Value) -> Result<TufRootMetadata, String> {
    let obj = doc
        .as_object()
        .ok_or_else(|| "TUF v2 root must be a JSON object".to_owned())?;
    for k in obj.keys() {
        if !matches!(
            k.as_str(),
            "schema"
                | "version"
                | "expires_tick"
                | "suite_policy"
                | "min_digest_bits"
                | "min_tls_version"
                | "threshold"
                | "keys"
                | "signatures"
        ) {
            return Err(format!("unknown field in TUF v2 root: {k}"));
        }
    }
    let schema = obj
        .get("schema")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing TUF v2 root schema".to_owned())?;
    if schema != TUF_ROOT_V2_SCHEMA {
        return Err(format!("unexpected TUF v2 root schema: {schema}"));
    }
    let version = obj
        .get("version")
        .and_then(Value::as_u64)
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero TUF v2 root.version".to_owned())?;
    let expires_tick = obj
        .get("expires_tick")
        .and_then(Value::as_u64)
        .ok_or_else(|| "missing TUF v2 root.expires_tick".to_owned())?;
    let suite_policy_str = obj
        .get("suite_policy")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing TUF v2 root.suite_policy".to_owned())?;
    let suite_policy = TufSuitePolicy::parse(suite_policy_str)?;
    let min_digest_bits = obj
        .get("min_digest_bits")
        .and_then(Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .filter(|&b| matches!(b, 256 | 384 | 512))
        .ok_or_else(|| "root.min_digest_bits must be 256, 384, or 512".to_owned())?;
    if suite_policy == TufSuitePolicy::PostQuantumOnly && min_digest_bits < 384 {
        return Err(
            "post-quantum-only policy requires min_digest_bits >= 384 (SHA-384/SHA-512)".to_owned(),
        );
    }
    let min_tls_version = obj
        .get("min_tls_version")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing TUF v2 root.min_tls_version".to_owned())?;
    if min_tls_version != REQUIRED_MIN_TLS_VERSION {
        return Err(format!(
            "TLS downgrade refused: min_tls_version must be {REQUIRED_MIN_TLS_VERSION}, got {min_tls_version}"
        ));
    }
    let threshold = obj
        .get("threshold")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .filter(|&t| t >= 1)
        .ok_or_else(|| "missing or zero TUF v2 root.threshold".to_owned())?;
    let keys_arr = obj
        .get("keys")
        .and_then(Value::as_array)
        .filter(|arr| !arr.is_empty() && arr.len() <= 16)
        .ok_or_else(|| "missing or empty TUF v2 root.keys array".to_owned())?;

    let mut keys = Vec::with_capacity(keys_arr.len());
    let mut seen_ids = BTreeSet::new();
    let mut seen_pubkeys = BTreeSet::new();
    for entry in keys_arr {
        let kobj = entry
            .as_object()
            .ok_or_else(|| "TUF v2 key entry must be an object".to_owned())?;
        if kobj.len() != 3
            || kobj
                .keys()
                .any(|k| !matches!(k.as_str(), "key_id" | "suite" | "pubkey"))
        {
            return Err("invalid fields in TUF v2 key entry".to_owned());
        }
        let suite_raw = kobj
            .get("suite")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing key suite".to_owned())?;
        let suite = TufSigSuite::parse(suite_raw)?;
        let pubkey_hex = kobj
            .get("pubkey")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing key pubkey".to_owned())?;
        let public_key = decode_lower_hex_vec(pubkey_hex, suite.pubkey_bytes())?;
        if suite == TufSigSuite::Ed25519 {
            let _ = parse_ed25519_pubkey_hex(pubkey_hex)?;
        }
        let declared_id = kobj
            .get("key_id")
            .and_then(Value::as_str)
            .filter(|s| is_lower_hex_len(s, 64))
            .ok_or_else(|| "invalid key_id (expected 64 lowercase hex)".to_owned())?;
        let computed_id = key_id_for_raw_pubkey(&public_key);
        if declared_id != computed_id {
            return Err(format!(
                "key_id mismatch for {suite_raw} key: declared {declared_id} != sha256(pubkey) {computed_id}"
            ));
        }
        if !seen_ids.insert(computed_id.clone()) || !seen_pubkeys.insert(public_key.clone()) {
            return Err(format!(
                "RFC 10073 section 9.3 key separation violation: duplicate key_id in TUF v2 root: {computed_id}"
            ));
        }
        keys.push(TufRootKey {
            key_id: computed_id,
            suite,
            public_key,
        });
    }

    enforce_root_key_separation(suite_policy, &keys)?;

    let ed_count = keys
        .iter()
        .filter(|k| k.suite == TufSigSuite::Ed25519)
        .count();
    let pq_count = keys
        .iter()
        .filter(|k| k.suite == TufSigSuite::MlDsa87)
        .count();
    match suite_policy {
        TufSuitePolicy::LegacyEd25519 if ed_count < threshold => {
            return Err(
                "legacy-ed25519 root has fewer Ed25519 keys than declared threshold".to_owned(),
            );
        }
        TufSuitePolicy::DualTransition if ed_count < threshold || pq_count < threshold => {
            return Err(
                "dual-transition root requires at least threshold keys for both ed25519 and ml-dsa-87"
                    .to_owned(),
            );
        }
        TufSuitePolicy::PostQuantumOnly if pq_count < threshold => {
            return Err(
                "post-quantum-only root has fewer ml-dsa-87 keys than declared threshold"
                    .to_owned(),
            );
        }
        _ => {}
    }

    Ok(TufRootMetadata {
        version,
        expires_tick,
        suite_policy,
        min_digest_bits,
        min_tls_version: min_tls_version.to_owned(),
        threshold,
        keys,
    })
}

fn suite_permitted_by_policy(policy: TufSuitePolicy, suite: TufSigSuite) -> bool {
    match policy {
        TufSuitePolicy::LegacyEd25519 => suite == TufSigSuite::Ed25519,
        TufSuitePolicy::DualTransition => true,
        TufSuitePolicy::PostQuantumOnly => suite == TufSigSuite::MlDsa87,
    }
}

fn reject_cross_suite_key_material_overlap(
    left_keys: &[TufRootKey],
    right_keys: &[TufRootKey],
) -> Result<(), String> {
    for left in left_keys {
        for right in right_keys {
            if left.suite == right.suite {
                continue;
            }
            if left.key_id == right.key_id || left.public_key == right.public_key {
                return Err(format!(
                    "RFC 10073 section 9.3 key separation violation: key {} reused across {} and {}",
                    left.key_id,
                    left.suite.as_str(),
                    right.suite.as_str()
                ));
            }
            let (ed_key, pq_key) = match (left.suite, right.suite) {
                (TufSigSuite::Ed25519, TufSigSuite::MlDsa87) => (left, right),
                (TufSigSuite::MlDsa87, TufSigSuite::Ed25519) => (right, left),
                _ => continue,
            };
            if ed_key.public_key.len() == ED25519_PUBLIC_KEY_BYTES
                && pq_key
                    .public_key
                    .windows(ED25519_PUBLIC_KEY_BYTES)
                    .any(|w| w == ed_key.public_key.as_slice())
            {
                return Err(format!(
                    "RFC 10073 section 9.3 key separation violation: raw ed25519 key {} material reused inside ml-dsa-87 key {}",
                    ed_key.key_id, pq_key.key_id
                ));
            }
        }
    }
    Ok(())
}

fn enforce_root_key_separation(
    suite_policy: TufSuitePolicy,
    keys: &[TufRootKey],
) -> Result<(), String> {
    for key in keys {
        if !suite_permitted_by_policy(suite_policy, key.suite) {
            return Err(format!(
                "RFC 10073 section 9.3 key separation violation: suite {} key {} is incompatible with {} root policy",
                key.suite.as_str(),
                key.key_id,
                suite_policy.as_str()
            ));
        }
    }
    reject_cross_suite_key_material_overlap(keys, keys)
}

/// Canonical domain-separated signing payload for a TUF v2 root document (excluding `signatures`).
pub fn canonical_root_v2_signing_payload(doc: &Value) -> Result<Vec<u8>, String> {
    let obj = doc
        .as_object()
        .ok_or_else(|| "TUF v2 root must be a JSON object".to_owned())?;
    let mut signed_fields = Map::new();
    for field in [
        "schema",
        "version",
        "expires_tick",
        "suite_policy",
        "min_digest_bits",
        "min_tls_version",
        "threshold",
        "keys",
    ] {
        let val = obj
            .get(field)
            .ok_or_else(|| format!("missing TUF v2 root field: {field}"))?;
        signed_fields.insert(field.to_owned(), val.clone());
    }
    let canon = serde_json_canonicalizer::to_string(&Value::Object(signed_fields))
        .map_err(|_| "TUF v2 root canonicalization failed".to_owned())?;
    let mut msg = Vec::with_capacity(TUF_ROOT_V2_DOMAIN.len() + canon.len());
    msg.extend_from_slice(TUF_ROOT_V2_DOMAIN);
    msg.extend_from_slice(canon.as_bytes());
    Ok(msg)
}

/// Canonical domain-separated signing payload for a TUF v2 update bundle (excluding `signatures`).
pub fn canonical_bundle_v2_signing_payload(doc: &Value) -> Result<Vec<u8>, String> {
    let obj = doc
        .as_object()
        .ok_or_else(|| "TUF v2 bundle must be a JSON object".to_owned())?;
    let mut signed_fields = Map::new();
    for field in [
        "schema",
        "min_tls_version",
        "root",
        "timestamp",
        "snapshot",
        "targets",
    ] {
        let val = obj
            .get(field)
            .ok_or_else(|| format!("missing TUF v2 bundle field: {field}"))?;
        signed_fields.insert(field.to_owned(), val.clone());
    }
    let canon = serde_json_canonicalizer::to_string(&Value::Object(signed_fields))
        .map_err(|_| "TUF v2 bundle canonicalization failed".to_owned())?;
    let mut msg = Vec::with_capacity(TUF_BUNDLE_V2_DOMAIN.len() + canon.len());
    msg.extend_from_slice(TUF_BUNDLE_V2_DOMAIN);
    msg.extend_from_slice(canon.as_bytes());
    Ok(msg)
}

/// Sign a TUF v2 root or bundle signing payload with a raw 32-byte Ed25519 seed,
/// returning a signature JSON object (`{"key_id", "suite", "sig"}`).
#[must_use]
pub fn sign_v2_payload_ed25519(seed: &[u8; 32], signing_payload: &[u8]) -> Value {
    let pk = crate::ed25519::derive_public_key(seed);
    let key_id = key_id_for_raw_pubkey(&pk);
    let sig = crate::ed25519::sign_ed25519(seed, signing_payload);
    json!({
        "key_id": key_id,
        "suite": TufSigSuite::Ed25519.as_str(),
        "sig": encode_lower_hex(&sig),
    })
}

/// Derive a raw 2,592-byte FIPS 204 ML-DSA-87 public key from a 32-byte seed.
#[must_use]
pub fn derive_ml_dsa_87_public_key(seed: &[u8; 32]) -> [u8; ML_DSA_87_PUBLIC_KEY_BYTES] {
    let (pk, _sk) = fips204::ml_dsa_87::KG::keygen_from_seed(seed);
    pk.into_bytes()
}

/// Sign a TUF v2 root or bundle signing payload with a raw 32-byte FIPS 204
/// ML-DSA-87 seed (deterministic Algorithm 2 with empty context), returning a
/// signature JSON object (`{"key_id", "suite", "sig"}`).
pub fn sign_v2_payload_ml_dsa_87(seed: &[u8; 32], signing_payload: &[u8]) -> Result<Value, String> {
    let (pk, sk) = fips204::ml_dsa_87::KG::keygen_from_seed(seed);
    let pk_bytes = pk.into_bytes();
    let key_id = key_id_for_raw_pubkey(&pk_bytes);
    let sig = sk
        .try_sign_with_seed(&[0_u8; 32], signing_payload, &[])
        .map_err(|e| format!("ml-dsa-87 signing failed: {e}"))?;
    Ok(json!({
        "key_id": key_id,
        "suite": TufSigSuite::MlDsa87.as_str(),
        "sig": encode_lower_hex(&sig),
    }))
}

fn verify_signatures_against_root(
    sig_arr: &[Value],
    signing_msg: &[u8],
    root: &TufRootMetadata,
    pq_verifier: &dyn MlDsa87Verifier,
    secondary_policy: Option<TufSuitePolicy>,
) -> Result<(Vec<String>, Vec<String>), String> {
    if sig_arr.is_empty() || sig_arr.len() > 16 {
        return Err("missing, empty, or oversized signatures array".to_owned());
    }
    let mut verified_ed: BTreeSet<String> = BTreeSet::new();
    let mut verified_pq: BTreeSet<String> = BTreeSet::new();
    let mut verified_suites: BTreeSet<&'static str> = BTreeSet::new();
    let mut seen_sig_keys: BTreeMap<String, TufSigSuite> = BTreeMap::new();
    let mut seen_sig_bytes: BTreeSet<Vec<u8>> = BTreeSet::new();

    for entry in sig_arr {
        let sobj = entry
            .as_object()
            .ok_or_else(|| "TUF v2 signature entry must be an object".to_owned())?;
        if sobj.len() != 3
            || sobj
                .keys()
                .any(|k| !matches!(k.as_str(), "key_id" | "suite" | "sig"))
        {
            return Err("invalid fields in TUF v2 signature entry".to_owned());
        }
        let key_id = sobj
            .get("key_id")
            .and_then(Value::as_str)
            .filter(|s| is_lower_hex_len(s, 64))
            .ok_or_else(|| "invalid signature key_id (expected 64 lowercase hex)".to_owned())?;
        let suite_raw = sobj
            .get("suite")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing signature suite".to_owned())?;
        let suite = TufSigSuite::parse(suite_raw)?;
        let sig_hex = sobj
            .get("sig")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing signature hex".to_owned())?;
        let sig_bytes = decode_lower_hex_vec(sig_hex, suite.signature_bytes())?;

        if let Some(&prev_suite) = seen_sig_keys.get(key_id) {
            if prev_suite != suite {
                return Err(format!(
                    "RFC 10073 section 9.3 key separation violation: key_id {key_id} reused across incompatible suites ({} and {})",
                    prev_suite.as_str(),
                    suite.as_str()
                ));
            }
            return Err(format!(
                "RFC 10073 section 9.3 key separation violation: duplicate signature for key_id {key_id}"
            ));
        }
        seen_sig_keys.insert(key_id.to_owned(), suite);

        if !seen_sig_bytes.insert(sig_bytes.clone()) {
            return Err(format!(
                "RFC 10073 section 9.3 key separation violation: duplicate signature bytes for key_id {key_id}"
            ));
        }

        let suite_allowed = suite_permitted_by_policy(root.suite_policy, suite)
            || secondary_policy.is_some_and(|p| suite_permitted_by_policy(p, suite));
        if !suite_allowed {
            return Err(match root.suite_policy {
                TufSuitePolicy::PostQuantumOnly => format!(
                    "post-quantum-only requires ml-dsa-87 signatures only; RFC 10073 section 9.3 refuses incompatible {} signature",
                    suite.as_str()
                ),
                other => format!(
                    "RFC 10073 section 9.3 key separation violation: {} refuses incompatible {} signature",
                    other.as_str(),
                    suite.as_str()
                ),
            });
        }

        if let Some(pinned) = root.keys.iter().find(|k| k.key_id == key_id) {
            if pinned.suite != suite {
                return Err(format!(
                    "RFC 10073 section 9.3 key separation violation: signature suite mismatch for key {key_id}: declared {} != root {}",
                    suite.as_str(),
                    pinned.suite.as_str()
                ));
            }
            match suite {
                TufSigSuite::Ed25519 => {
                    let pk: [u8; 32] = pinned
                        .public_key
                        .as_slice()
                        .try_into()
                        .map_err(|_| "corrupt pinned Ed25519 key length".to_owned())?;
                    let sig: [u8; 64] = sig_bytes
                        .as_slice()
                        .try_into()
                        .map_err(|_| "corrupt Ed25519 signature length".to_owned())?;
                    if !crate::ed25519::verify_ed25519(&pk, signing_msg, &sig) {
                        return Err(format!("invalid ed25519 signature for pinned key {key_id}"));
                    }
                    verified_ed.insert(key_id.to_owned());
                    verified_suites.insert(TufSigSuite::Ed25519.as_str());
                }
                TufSigSuite::MlDsa87 => {
                    let pk: [u8; ML_DSA_87_PUBLIC_KEY_BYTES] = pinned
                        .public_key
                        .as_slice()
                        .try_into()
                        .map_err(|_| "corrupt pinned ml-dsa-87 key length".to_owned())?;
                    let sig: [u8; ML_DSA_87_SIGNATURE_BYTES] = sig_bytes
                        .as_slice()
                        .try_into()
                        .map_err(|_| "corrupt ml-dsa-87 signature length".to_owned())?;
                    let ok = pq_verifier.verify_ml_dsa_87(&pk, signing_msg, &sig)?;
                    if !ok {
                        return Err(format!(
                            "invalid ml-dsa-87 signature for pinned key {key_id}"
                        ));
                    }
                    verified_pq.insert(key_id.to_owned());
                    verified_suites.insert(TufSigSuite::MlDsa87.as_str());
                }
            }
        }
    }

    match root.suite_policy {
        TufSuitePolicy::LegacyEd25519 => {
            if verified_ed.len() < root.threshold {
                return Err(format!(
                    "insufficient valid ed25519 signatures: verified {} < threshold {}",
                    verified_ed.len(),
                    root.threshold
                ));
            }
        }
        TufSuitePolicy::DualTransition => {
            if verified_ed.len() < root.threshold {
                return Err(format!(
                    "dual-transition requires >= {} valid ed25519 signatures, got {}",
                    root.threshold,
                    verified_ed.len()
                ));
            }
            if verified_pq.len() < root.threshold {
                return Err(format!(
                    "dual-transition requires >= {} valid ml-dsa-87 signatures, got {}",
                    root.threshold,
                    verified_pq.len()
                ));
            }
        }
        TufSuitePolicy::PostQuantumOnly => {
            if verified_pq.len() < root.threshold {
                return Err(format!(
                    "post-quantum-only requires >= {} valid ml-dsa-87 signatures, got {}",
                    root.threshold,
                    verified_pq.len()
                ));
            }
        }
    }

    let mut all_ids: Vec<String> = verified_ed.into_iter().chain(verified_pq).collect();
    all_ids.sort();
    let suites = verified_suites.into_iter().map(str::to_owned).collect();
    Ok((all_ids, suites))
}

/// Atomically verify an offline TUF Section 5.3 root-rotation chain using the
/// default [`NativeMlDsa87Verifier`] backend.
pub fn verify_root_rotation_chain_default(
    initial: &TufTrustState,
    updates: &[&str],
    current_tick: u64,
) -> Result<TufTrustState, String> {
    verify_root_rotation_chain(initial, updates, current_tick, &NativeMlDsa87Verifier)
}

/// Atomically verify an offline TUF Section 5.3 root-rotation chain from
/// `initial` across ordered `updates` (`v+1, v+2, ..., n`).
///
/// Every step enforces strict version increment (`next.version == prev.version + 1`),
/// RFC 10073 section 9.3 key separation across classical and PQ suites,
/// dual-threshold authentication by BOTH the prior root AND the new root,
/// monotonic suite-policy and digest-bit upgrades (refusing any downgrade),
/// TLS 1.3 minimum transport policy, and final root expiry (`current_tick < expires_tick`).
///
/// Atomic refusal: `initial` is never mutated; if any step fails, an `Err` is
/// returned with zero partial state transition.
pub fn verify_root_rotation_chain(
    initial: &TufTrustState,
    updates: &[&str],
    current_tick: u64,
    pq_verifier: &dyn MlDsa87Verifier,
) -> Result<TufTrustState, String> {
    let mut active = initial.root.clone();
    let mut rotations = initial.rotations_applied;

    for (idx, raw_update) in updates.iter().enumerate() {
        let doc = parse_agile_json(raw_update)?;
        let next = parse_root_object(&doc)?;
        let expected_version = active
            .version
            .checked_add(1)
            .ok_or_else(|| "root version overflow".to_owned())?;
        if next.version != expected_version {
            return Err(format!(
                "root rotation rollback or gap at step {}: expected version {}, got {}",
                idx + 1,
                expected_version,
                next.version
            ));
        }
        if next.suite_policy < active.suite_policy {
            return Err(format!(
                "suite policy downgrade refused at root v{}: {} -> {}",
                next.version,
                active.suite_policy.as_str(),
                next.suite_policy.as_str()
            ));
        }
        if next.min_digest_bits < active.min_digest_bits {
            return Err(format!(
                "digest strength downgrade refused at root v{}: {} -> {}",
                next.version, active.min_digest_bits, next.min_digest_bits
            ));
        }
        reject_cross_suite_key_material_overlap(&active.keys, &next.keys)?;

        let sig_arr = doc
            .get("signatures")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("missing signatures array on rotated root v{}", next.version))?;
        let signing_msg = canonical_root_v2_signing_payload(&doc)?;

        // TUF Section 5.3.4: verify against BOTH prior trusted root AND new root.
        verify_signatures_against_root(
            sig_arr,
            &signing_msg,
            &active,
            pq_verifier,
            Some(next.suite_policy),
        )
        .map_err(|e| format!("prior root v{} authentication failed: {e}", active.version))?;
        verify_signatures_against_root(
            sig_arr,
            &signing_msg,
            &next,
            pq_verifier,
            Some(active.suite_policy),
        )
        .map_err(|e| format!("new root v{} self-authentication failed: {e}", next.version))?;

        active = next;
        rotations += 1;
    }

    if current_tick >= active.expires_tick {
        return Err(format!(
            "active root v{} is expired at tick {} (expires_tick={})",
            active.version, current_tick, active.expires_tick
        ));
    }

    Ok(TufTrustState {
        root: active,
        rotations_applied: rotations,
    })
}

fn verify_hash_map(
    hashes_val: &Value,
    label: &str,
    min_digest_bits: u16,
    data: &[u8],
) -> Result<Vec<String>, String> {
    let map = hashes_val
        .as_object()
        .filter(|m| !m.is_empty() && m.len() <= 4)
        .ok_or_else(|| format!("missing or empty {label}.hashes object"))?;
    let mut verified_algs = Vec::with_capacity(map.len());
    let mut strongest_bits = 0_u16;
    for (alg_name, hex_val) in map {
        let alg = TufDigestAlg::parse(alg_name)?;
        let expected = hex_val
            .as_str()
            .filter(|s| is_lower_hex_len(s, alg.hex_len()))
            .ok_or_else(|| {
                format!(
                    "invalid {label}.hashes.{alg_name} (expected {} lowercase hex)",
                    alg.hex_len()
                )
            })?;
        let actual = alg.digest_hex(data);
        if actual != expected {
            return Err(format!("{label} {alg_name} digest mismatch"));
        }
        strongest_bits = strongest_bits.max(alg.bits());
        verified_algs.push(alg_name.clone());
    }
    if strongest_bits < min_digest_bits {
        return Err(format!(
            "{label} digest downgrade refused: strongest {strongest_bits}-bit < policy {min_digest_bits}-bit"
        ));
    }
    verified_algs.sort();
    Ok(verified_algs)
}

/// Verify an update bundle (historical v1 or algorithm-agile v2) in memory
/// using the default [`NativeMlDsa87Verifier`] backend.
pub fn verify_tuf_agile_bundle_default(
    metadata_json: &str,
    payload_bytes: &[u8],
    min_version: u64,
    current_tick: u64,
    trust: &TufTrustState,
) -> Result<String, String> {
    verify_tuf_agile_bundle(
        metadata_json,
        payload_bytes,
        min_version,
        current_tick,
        trust,
        &NativeMlDsa87Verifier,
    )
}

/// Verify an update bundle (either historical v1 or algorithm-agile v2) in memory
/// against an active [`TufTrustState`].
pub fn verify_tuf_agile_bundle(
    metadata_json: &str,
    payload_bytes: &[u8],
    min_version: u64,
    current_tick: u64,
    trust: &TufTrustState,
    pq_verifier: &dyn MlDsa87Verifier,
) -> Result<String, String> {
    verify_tuf_agile_bundle_reader(
        metadata_json,
        std::io::Cursor::new(payload_bytes),
        128 * 1024 * 1024,
        min_version,
        current_tick,
        trust,
        pq_verifier,
    )
}

/// Streaming algorithm-agile TUF verifier using the default
/// [`NativeMlDsa87Verifier`] backend.
pub fn verify_tuf_agile_bundle_reader_default<R: Read>(
    metadata_json: &str,
    reader: R,
    max_payload_bytes: u64,
    min_version: u64,
    current_tick: u64,
    trust: &TufTrustState,
) -> Result<String, String> {
    verify_tuf_agile_bundle_reader(
        metadata_json,
        reader,
        max_payload_bytes,
        min_version,
        current_tick,
        trust,
        &NativeMlDsa87Verifier,
    )
}

/// Streaming algorithm-agile TUF verifier supporting both historical v1 bundles
/// (when permitted by the active trust policy) and v2 multi-suite/multi-digest bundles.
pub fn verify_tuf_agile_bundle_reader<R: Read>(
    metadata_json: &str,
    mut reader: R,
    max_payload_bytes: u64,
    min_version: u64,
    current_tick: u64,
    trust: &TufTrustState,
    pq_verifier: &dyn MlDsa87Verifier,
) -> Result<String, String> {
    if current_tick >= trust.root.expires_tick {
        return Err(format!(
            "active trust root v{} is expired at tick {}",
            trust.root.version, current_tick
        ));
    }

    let doc = parse_agile_json(metadata_json)?;
    let root_map = doc
        .as_object()
        .ok_or_else(|| "TUF bundle root must be a JSON object".to_owned())?;

    // Historical v1 bundle dispatch (no top-level "schema" field).
    if !root_map.contains_key("schema") {
        if trust.root.suite_policy != TufSuitePolicy::LegacyEd25519
            || trust.root.min_digest_bits > 256
            || trust.root.threshold > 1
        {
            return Err(format!(
                "v1 bundle downgrade refused under active policy {} (min_digest_bits={}, threshold={})",
                trust.root.suite_policy.as_str(),
                trust.root.min_digest_bits,
                trust.root.threshold
            ));
        }
        let pins = trust.pinned_ed25519_keys();
        return verify_tuf_update_bundle_with_keys_reader(
            metadata_json,
            reader,
            max_payload_bytes,
            min_version,
            current_tick,
            &pins,
            "trust-root-v2-legacy-ed25519",
        );
    }

    for k in root_map.keys() {
        if !matches!(
            k.as_str(),
            "schema"
                | "min_tls_version"
                | "root"
                | "timestamp"
                | "snapshot"
                | "targets"
                | "signatures"
        ) {
            return Err(format!("unknown top-level TUF v2 bundle field: {k}"));
        }
    }
    let schema = root_map
        .get("schema")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing TUF v2 bundle schema".to_owned())?;
    if schema != TUF_BUNDLE_V2_SCHEMA {
        return Err(format!("unsupported TUF bundle schema: {schema}"));
    }
    let min_tls = root_map
        .get("min_tls_version")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing TUF v2 bundle min_tls_version".to_owned())?;
    if min_tls != REQUIRED_MIN_TLS_VERSION {
        return Err(format!(
            "TLS downgrade refused in bundle: expected {REQUIRED_MIN_TLS_VERSION}, got {min_tls}"
        ));
    }

    for (role, allowed) in [
        ("root", &["version", "expires_tick"][..]),
        (
            "timestamp",
            &["version", "expires_tick", "snapshot_hashes"][..],
        ),
        (
            "snapshot",
            &["version", "expires_tick", "targets_hashes"][..],
        ),
        ("targets", &["version", "expires_tick", "hashes"][..]),
    ] {
        let obj = root_map
            .get(role)
            .and_then(Value::as_object)
            .ok_or_else(|| format!("missing or non-object TUF v2 role: {role}"))?;
        for k in obj.keys() {
            if !allowed.contains(&k.as_str()) {
                return Err(format!("unknown field inside TUF v2 {role} role: {k}"));
            }
        }
    }

    let sig_arr = root_map
        .get("signatures")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing TUF v2 signatures array".to_owned())?;
    let signing_msg = canonical_bundle_v2_signing_payload(&doc)?;
    let (verified_key_ids, verified_suites) =
        verify_signatures_against_root(sig_arr, &signing_msg, &trust.root, pq_verifier, None)?;

    let root_ver = doc["root"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero root.version".to_owned())?;
    if root_ver != trust.root.version {
        return Err(format!(
            "bundle root.version {} does not match active pinned root v{}",
            root_ver, trust.root.version
        ));
    }
    let ts_ver = doc["timestamp"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero timestamp.version".to_owned())?;
    let snap_ver = doc["snapshot"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero snapshot.version".to_owned())?;
    let targets_ver = doc["targets"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero targets.version".to_owned())?;
    if ts_ver < min_version || snap_ver < min_version || targets_ver < min_version {
        return Err("rollback rejected: role version below monotonic floor".to_owned());
    }
    for role in ["root", "timestamp", "snapshot", "targets"] {
        let role_exp = doc[role]
            .get("expires_tick")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("missing or invalid {role}.expires_tick"))?;
        if current_tick >= role_exp {
            return Err(format!("expired TUF v2 {role} metadata"));
        }
    }

    let snap_canon = serde_json_canonicalizer::to_string(&doc["snapshot"])
        .map_err(|_| "snapshot canonicalization failed".to_owned())?;
    let _ = verify_hash_map(
        &doc["timestamp"]["snapshot_hashes"],
        "timestamp.snapshot_hashes",
        trust.root.min_digest_bits,
        snap_canon.as_bytes(),
    )?;

    let tgt_canon = serde_json_canonicalizer::to_string(&doc["targets"])
        .map_err(|_| "targets canonicalization failed".to_owned())?;
    let _ = verify_hash_map(
        &doc["snapshot"]["targets_hashes"],
        "snapshot.targets_hashes",
        trust.root.min_digest_bits,
        tgt_canon.as_bytes(),
    )?;

    let target_hashes_obj = doc["targets"]
        .get("hashes")
        .and_then(Value::as_object)
        .filter(|m| !m.is_empty() && m.len() <= 4)
        .ok_or_else(|| "missing or empty targets.hashes object".to_owned())?;

    let mut expected_digests: Vec<(TufDigestAlg, String)> =
        Vec::with_capacity(target_hashes_obj.len());
    let mut strongest_bits = 0_u16;
    for (alg_name, hex_val) in target_hashes_obj {
        let alg = TufDigestAlg::parse(alg_name)?;
        let expected = hex_val
            .as_str()
            .filter(|s| is_lower_hex_len(s, alg.hex_len()))
            .ok_or_else(|| {
                format!(
                    "invalid targets.hashes.{alg_name} (expected {} lowercase hex)",
                    alg.hex_len()
                )
            })?;
        strongest_bits = strongest_bits.max(alg.bits());
        expected_digests.push((alg, expected.to_owned()));
    }
    if strongest_bits < trust.root.min_digest_bits {
        return Err(format!(
            "target digest downgrade refused: strongest {strongest_bits}-bit < policy {}-bit",
            trust.root.min_digest_bits
        ));
    }

    let mut h256 = Sha256::new();
    let mut h384 = Sha384::new();
    let mut h512 = Sha512::new();
    let mut total = 0_u64;
    let mut buf = [0_u8; 65_536];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|_| "cannot read target payload".to_owned())?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > max_payload_bytes {
            return Err("target payload exceeds maximum allowed size".to_owned());
        }
        h256.update(&buf[..n]);
        h384.update(&buf[..n]);
        h512.update(&buf[..n]);
    }
    if total == 0 {
        return Err("target payload is empty".to_owned());
    }
    let d256 = encode_lower_hex(&h256.finalize());
    let d384 = encode_lower_hex(&h384.finalize());
    let d512 = encode_lower_hex(&h512.finalize());

    let mut verified_digests = Map::new();
    for (alg, expected) in &expected_digests {
        let actual = match alg {
            TufDigestAlg::Sha256 => &d256,
            TufDigestAlg::Sha384 => &d384,
            TufDigestAlg::Sha512 => &d512,
        };
        if actual != expected {
            return Err(format!("target {} digest mismatch", alg.as_str()));
        }
        verified_digests.insert(alg.as_str().to_owned(), Value::String(actual.clone()));
    }

    Ok(json!({
        "schema": TUF_VERIFICATION_V2_SCHEMA,
        "verified": true,
        "cryptographic_signatures_verified": true,
        "suite_policy": trust.root.suite_policy.as_str(),
        "verified_suites": verified_suites,
        "verified_key_ids": verified_key_ids,
        "min_digest_bits": trust.root.min_digest_bits,
        "verified_digests": Value::Object(verified_digests),
        "min_tls_version": REQUIRED_MIN_TLS_VERSION,
        "root_version": root_ver,
        "rotations_applied": trust.rotations_applied,
        "timestamp_version": ts_ver,
        "snapshot_version": snap_ver,
        "version": targets_ver,
        "anti_rollback_passed": true,
        "pq_backend_status": pq_verifier.backend_status(),
        "fips_validation_claimed": false,
        "pq_certification_claimed": false
    })
    .to_string())
}

/// Offline JSON report summarizing F.A.R.T. Lab's algorithm-agile TUF policy,
/// CNSA 2.0 / NIST IR 8547 milestone alignment, and honest backend status.
#[must_use]
pub fn tuf_agility_policy_json() -> String {
    let default_pq = default_ml_dsa_87_verifier();
    json!({
        "schema": TUF_AGILITY_POLICY_SCHEMA,
        "offline": true,
        "root_schema_v2": TUF_ROOT_V2_SCHEMA,
        "bundle_schema_v2": TUF_BUNDLE_V2_SCHEMA,
        "max_metadata_bytes": MAX_AGILE_METADATA_BYTES,
        "min_tls_version": REQUIRED_MIN_TLS_VERSION,
        "signature_suites": {
            "ed25519": {
                "pubkey_bytes": ED25519_PUBLIC_KEY_BYTES,
                "signature_bytes": ED25519_SIGNATURE_BYTES,
                "status": "active-pure-rust"
            },
            "ml-dsa-87": {
                "standard": "NIST FIPS 204 (CNSA 2.0 Category 5)",
                "pubkey_bytes": ML_DSA_87_PUBLIC_KEY_BYTES,
                "signature_bytes": ML_DSA_87_SIGNATURE_BYTES,
                "status": "active-pure-rust-fips204",
                "backend_status": default_pq.backend_status()
            }
        },
        "digest_algorithms": ["sha256", "sha384", "sha512"],
        "suite_policies": ["legacy-ed25519", "dual-transition", "post-quantum-only"],
        "key_separation_policy": "rfc-10073-section-9.3-enforced",
        "root_rotation_protocol": "tuf-5.3-dual-threshold-atomic",
        "standards_context": {
            "cnsa_2_0_acquisition_gate": "2027-01-01",
            "cnsa_2_0_legacy_retirement": "2030-12-31",
            "cnsa_2_0_operational_mandate": "2031-12-31",
            "nist_ir_8547_classical_deprecated_after": 2030,
            "nist_ir_8547_classical_disallowed_after": 2035
        },
        "historical_v1_preserved": true,
        "fips_validation_claimed": false,
        "pq_certification_claimed": false,
        "live_pq_keys_issued": false
    })
    .to_string()
}

/// Parse an Ed25519 signing seed from 64 lowercase hex characters (re-exported test helper).
pub fn parse_ed25519_seed_hex(hex: &str) -> Result<[u8; 32], String> {
    decode_lower_hex_fixed::<32>(hex.trim())
}
