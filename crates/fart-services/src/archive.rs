//! Certified `.fart` case archive (`fart.archive/v1`) with RFC 8785 canonical
//! metadata, SHA-256 member hashes, explicit recording policies, checkpoints,
//! branch lineage, separate occurrence/trace/reconstruction/re-enactment
//! lineage, migration from legacy `.fartevidence`, hostile-input defenses, and
//! atomic no-clobber publication.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static ARCHIVE_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn scrub_sensitive_value(v: &mut Value) {
    match v {
        Value::Object(map) => {
            map.retain(|k, _| {
                let kl = k.to_ascii_lowercase();
                !matches!(
                    kl.as_str(),
                    "host_metadata" | "local_path" | "host_path" | "username" | "hostname"
                )
            });
            for val in map.values_mut() {
                scrub_sensitive_value(val);
            }
        }
        Value::Array(arr) => {
            for item in arr.iter_mut() {
                scrub_sensitive_value(item);
            }
        }
        _ => {}
    }
}

use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

use crate::json::{Limits, document};

/// Canonical certified `.fart` archive schema.
pub const ARCHIVE_SCHEMA: &str = "fart.archive/v1";
/// Legacy experimental Go evidence carrier schema accepted by `migrate`.
pub const LEGACY_EVIDENCE_SCHEMA: &str = "fart.walk-evidence/v0alpha1";
/// Maximum total encoded `.fart` archive bytes (16 MiB).
pub const MAX_ARCHIVE_BYTES: usize = 16 * 1024 * 1024;
/// Maximum number of members in one `.fart` archive.
pub const MAX_ARCHIVE_MEMBERS: usize = 64;

/// Recording policy selected explicitly before an admitted record-producing op.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordingPolicy {
    /// No durable archive written; encounter passes after presentation.
    Ephemeral,
    /// Retain compact canonical digest witness without full history samples.
    WitnessOnly,
    /// Retain complete inputs, history, receipts, and certificate for reconstruction.
    FullReconstruction,
}

impl RecordingPolicy {
    /// Stable wire spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ephemeral => "ephemeral",
            Self::WitnessOnly => "witness-only",
            Self::FullReconstruction => "full-reconstruction",
        }
    }

    /// Parse wire spelling strictly.
    pub fn parse(raw: &str) -> Result<Self, ArchiveError> {
        match raw {
            "ephemeral" => Ok(Self::Ephemeral),
            "witness-only" => Ok(Self::WitnessOnly),
            "full-reconstruction" => Ok(Self::FullReconstruction),
            _ => Err(ArchiveError::InvalidSchema("unsupported_recording_policy")),
        }
    }
}

/// Separate verification/validation claim axes retained in the archive certificate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClaimSeparation {
    /// Retained bytes and digests verify for replay.
    pub replayable: bool,
    /// Double-entry balances and schema invariants close internally.
    pub internally_consistent: bool,
    /// Equations verified against independent analytical references.
    pub code_verified: bool,
    /// Numerical discretization error controlled under refinement.
    pub solution_verified: bool,
    /// Validated against relevant empirical physical measurements.
    pub empirically_validated: bool,
    /// Internally consistent with declared fictional-law axioms.
    pub fictional_law_consistent: bool,
}

/// Distinct lineage references (replay never claims physical recurrence).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArchiveLineage {
    /// Content-addressed Lab record identity.
    pub record_id: String,
    /// Optional context-scoped occurrence identity (`None` when inapplicable).
    pub occurrence_id: Option<String>,
    /// Optional retained trace digest.
    pub trace_id: Option<String>,
    /// Optional parent checkpoint or branch record ID.
    pub parent_record_id: Option<String>,
    /// Optional re-enactment source record ID (distinct from replay).
    pub reenactment_of: Option<String>,
    /// Whether journal sequence is strictly a software ordering, never source time.
    pub journal_order_is_software_only: bool,
}

/// Refusal returned by archive creation, decoding, verification, or publication.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArchiveError {
    /// Archive exceeds size or member bounds.
    TooLarge,
    /// Malformed JSON, duplicate key, or nonfinite number.
    InvalidSyntax(&'static str),
    /// Schema violation or missing required field.
    InvalidSchema(&'static str),
    /// Member name contains traversal, path separators, or control bytes.
    UnsafeMemberName,
    /// Computed SHA-256 does not match the manifest digest.
    HashMismatch(String),
    /// Destination already exists and `force` was false.
    DestinationExists,
    /// Operation cancelled before publication; no archive left behind.
    Cancelled,
    /// Filesystem I/O or atomic publication error.
    Io(String),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooLarge => write!(f, "archive_too_large"),
            Self::InvalidSyntax(r) => write!(f, "invalid_syntax:{r}"),
            Self::InvalidSchema(r) => write!(f, "invalid_schema:{r}"),
            Self::UnsafeMemberName => write!(f, "unsafe_member_name"),
            Self::HashMismatch(name) => write!(f, "hash_mismatch:{name}"),
            Self::DestinationExists => write!(f, "destination_exists"),
            Self::Cancelled => write!(f, "cancelled_before_publication"),
            Self::Io(msg) => write!(f, "io_error:{msg}"),
        }
    }
}

impl std::error::Error for ArchiveError {}

/// In-memory verified certified `.fart` archive.
#[derive(Clone, Debug, PartialEq)]
pub struct FartArchive {
    /// Recording policy chosen prior to admission.
    pub recording_policy: RecordingPolicy,
    /// Separate lineage metadata.
    pub lineage: ArchiveLineage,
    /// Separate verification/validation claim flags.
    pub claims: ClaimSeparation,
    /// Declared actor role (`operator`, `researcher`, `spectator`).
    pub actor_role: String,
    /// Whether personal/host metadata was stripped for privacy-safe export.
    pub privacy_safe: bool,
    /// Canonical JSON members keyed by validated flat member names.
    pub members: BTreeMap<String, Value>,
    /// Manifest mapping each member name to its RFC 8785 SHA-256 hex digest.
    pub manifest_sha256: BTreeMap<String, String>,
    /// Overall canonical archive digest.
    pub archive_digest: String,
}

/// Summary produced by read-only `inspect` and `replay`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveSummary {
    /// Archive schema.
    pub schema: String,
    /// Overall archive SHA-256 digest.
    pub archive_digest: String,
    /// Recording policy string.
    pub recording_policy: &'static str,
    /// Member count.
    pub member_count: usize,
    /// Record ID.
    pub record_id: String,
    /// Whether replay ever claims physical recurrence (always `false`).
    pub claims_recurrence: bool,
    /// Whether every member hash verified.
    pub verified: bool,
}

/// Validate a strict flat member name (forbids traversal, slashes, symlinks, control chars).
pub fn validate_member_name(name: &str) -> Result<(), ArchiveError> {
    if name.is_empty()
        || name.len() > 64
        || name == "."
        || name == ".."
        || name.contains("..")
        || name.contains('/')
        || name.contains('\\')
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    {
        return Err(ArchiveError::UnsafeMemberName);
    }
    Ok(())
}

/// Build a verified `FartArchive` with RFC 8785 SHA-256 hashes over every member.
pub fn build_archive(
    recording_policy: RecordingPolicy,
    lineage: ArchiveLineage,
    claims: ClaimSeparation,
    actor_role: impl Into<String>,
    privacy_safe: bool,
    raw_members: BTreeMap<String, Value>,
) -> Result<FartArchive, ArchiveError> {
    if raw_members.is_empty() || raw_members.len() > MAX_ARCHIVE_MEMBERS {
        return Err(ArchiveError::InvalidSchema("invalid_member_count"));
    }
    if lineage.record_id.is_empty() || !lineage.journal_order_is_software_only {
        return Err(ArchiveError::InvalidSchema("invalid_lineage"));
    }
    let mut members = BTreeMap::new();
    let mut manifest = BTreeMap::new();
    for (name, value) in raw_members {
        validate_member_name(&name)?;
        if recording_policy == RecordingPolicy::WitnessOnly && name == "history" {
            continue;
        }
        let digest = canonical_sha256(&value)?;
        manifest.insert(name.clone(), digest);
        members.insert(name, value);
    }
    if members.is_empty() {
        return Err(ArchiveError::InvalidSchema(
            "empty_members_after_policy_filter",
        ));
    }
    let mut archive = FartArchive {
        recording_policy,
        lineage,
        claims,
        actor_role: actor_role.into(),
        privacy_safe,
        members,
        manifest_sha256: manifest,
        archive_digest: String::new(),
    };
    archive.archive_digest = compute_archive_digest(&archive)?;
    Ok(archive)
}

impl FartArchive {
    /// Encode as deterministic canonical JSON bytes bounded by `MAX_ARCHIVE_BYTES`.
    pub fn to_canonical_bytes(&self) -> Result<Vec<u8>, ArchiveError> {
        let value = self.to_json_value();
        let canonical = to_canonical_json(&value)
            .map_err(|_| ArchiveError::InvalidSyntax("canonical_encode_failed"))?;
        if canonical.len() > MAX_ARCHIVE_BYTES {
            return Err(ArchiveError::TooLarge);
        }
        Ok(canonical.into_bytes())
    }

    /// Project as a JSON `Value`.
    pub fn to_json_value(&self) -> Value {
        let mut member_obj = Map::new();
        for (k, v) in &self.members {
            member_obj.insert(k.clone(), v.clone());
        }
        let mut manifest_obj = Map::new();
        for (k, v) in &self.manifest_sha256 {
            manifest_obj.insert(k.clone(), json!(v));
        }
        json!({
            "schema": ARCHIVE_SCHEMA,
            "archive_digest": self.archive_digest,
            "recording_policy": self.recording_policy.as_str(),
            "actor_role": self.actor_role,
            "privacy_safe": self.privacy_safe,
            "lineage": {
                "record_id": self.lineage.record_id,
                "occurrence_id": self.lineage.occurrence_id,
                "trace_id": self.lineage.trace_id,
                "parent_record_id": self.lineage.parent_record_id,
                "reenactment_of": self.lineage.reenactment_of,
                "journal_order_is_software_only": self.lineage.journal_order_is_software_only
            },
            "claims": {
                "replayable": self.claims.replayable,
                "internally_consistent": self.claims.internally_consistent,
                "code_verified": self.claims.code_verified,
                "solution_verified": self.claims.solution_verified,
                "empirically_validated": self.claims.empirically_validated,
                "fictional_law_consistent": self.claims.fictional_law_consistent
            },
            "manifest_sha256": Value::Object(manifest_obj),
            "members": Value::Object(member_obj)
        })
    }

    /// Decode and strictly verify a `.fart` archive from untrusted bytes.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, ArchiveError> {
        if bytes.len() > MAX_ARCHIVE_BYTES {
            return Err(ArchiveError::TooLarge);
        }
        let limits = Limits {
            nodes: 131_072,
            array: 4097,
            journal: 1024,
        };
        let doc =
            document(bytes, limits).map_err(|d| ArchiveError::InvalidSyntax(d.reason_code))?;
        let root = doc
            .as_object()
            .ok_or(ArchiveError::InvalidSchema("root_not_object"))?;
        for k in root.keys() {
            if !matches!(
                k.as_str(),
                "schema"
                    | "archive_digest"
                    | "recording_policy"
                    | "actor_role"
                    | "privacy_safe"
                    | "lineage"
                    | "claims"
                    | "manifest_sha256"
                    | "members"
            ) {
                return Err(ArchiveError::InvalidSchema("unknown_root_field"));
            }
        }
        if root.get("schema").and_then(Value::as_str) != Some(ARCHIVE_SCHEMA) {
            return Err(ArchiveError::InvalidSchema("unsupported_archive_schema"));
        }
        let policy = RecordingPolicy::parse(
            root.get("recording_policy")
                .and_then(Value::as_str)
                .ok_or(ArchiveError::InvalidSchema("missing_recording_policy"))?,
        )?;
        let valid_lineage_text = |s: &str| {
            s.len() <= 128
                && !s.chars().any(|c| {
                    c.is_control()
                        || matches!(
                            c as u32,
                            0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069
                        )
                })
        };
        let actor_role = root
            .get("actor_role")
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty() && s.len() <= 64 && valid_lineage_text(s))
            .ok_or(ArchiveError::InvalidSchema("missing_actor_role"))?
            .to_owned();
        let privacy_safe = root
            .get("privacy_safe")
            .and_then(Value::as_bool)
            .ok_or(ArchiveError::InvalidSchema("missing_privacy_safe"))?;
        let lin_obj = root
            .get("lineage")
            .and_then(Value::as_object)
            .ok_or(ArchiveError::InvalidSchema("missing_lineage"))?;
        for k in lin_obj.keys() {
            if !matches!(
                k.as_str(),
                "record_id"
                    | "occurrence_id"
                    | "trace_id"
                    | "parent_record_id"
                    | "reenactment_of"
                    | "journal_order_is_software_only"
            ) {
                return Err(ArchiveError::InvalidSchema("unknown_lineage_field"));
            }
        }
        let opt_str = |k: &str| match lin_obj.get(k) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(s)) if valid_lineage_text(s) => Ok(Some(s.clone())),
            Some(_) => Err(ArchiveError::InvalidSchema("invalid_lineage_field_type")),
        };
        let lineage = ArchiveLineage {
            record_id: lin_obj
                .get("record_id")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty() && valid_lineage_text(s))
                .ok_or(ArchiveError::InvalidSchema("missing_record_id"))?
                .to_owned(),
            occurrence_id: opt_str("occurrence_id")?,
            trace_id: opt_str("trace_id")?,
            parent_record_id: opt_str("parent_record_id")?,
            reenactment_of: opt_str("reenactment_of")?,
            journal_order_is_software_only: lin_obj
                .get("journal_order_is_software_only")
                .and_then(Value::as_bool)
                .ok_or(ArchiveError::InvalidSchema("missing_journal_order_flag"))?,
        };
        if !lineage.journal_order_is_software_only {
            return Err(ArchiveError::InvalidSchema(
                "journal_order_claimed_temporal",
            ));
        }
        let claims_obj = root
            .get("claims")
            .and_then(Value::as_object)
            .ok_or(ArchiveError::InvalidSchema("missing_claims"))?;
        for k in claims_obj.keys() {
            if !matches!(
                k.as_str(),
                "replayable"
                    | "internally_consistent"
                    | "code_verified"
                    | "solution_verified"
                    | "empirically_validated"
                    | "fictional_law_consistent"
            ) {
                return Err(ArchiveError::InvalidSchema("unknown_claims_field"));
            }
        }
        let req_bool = |k: &str| {
            claims_obj
                .get(k)
                .and_then(Value::as_bool)
                .ok_or(ArchiveError::InvalidSchema("missing_claim_bool"))
        };
        let claims = ClaimSeparation {
            replayable: req_bool("replayable")?,
            internally_consistent: req_bool("internally_consistent")?,
            code_verified: req_bool("code_verified")?,
            solution_verified: req_bool("solution_verified")?,
            empirically_validated: req_bool("empirically_validated")?,
            fictional_law_consistent: req_bool("fictional_law_consistent")?,
        };
        let manifest_obj = root
            .get("manifest_sha256")
            .and_then(Value::as_object)
            .ok_or(ArchiveError::InvalidSchema("missing_manifest"))?;
        let members_obj = root
            .get("members")
            .and_then(Value::as_object)
            .ok_or(ArchiveError::InvalidSchema("missing_members"))?;
        if members_obj.is_empty()
            || members_obj.len() > MAX_ARCHIVE_MEMBERS
            || manifest_obj.len() != members_obj.len()
        {
            return Err(ArchiveError::InvalidSchema(
                "manifest_member_count_mismatch",
            ));
        }
        let mut members = BTreeMap::new();
        let mut manifest = BTreeMap::new();
        for (name, value) in members_obj {
            validate_member_name(name)?;
            let declared = manifest_obj
                .get(name)
                .and_then(Value::as_str)
                .ok_or(ArchiveError::InvalidSchema("missing_member_digest"))?;
            let actual = canonical_sha256(value)?;
            if declared != actual {
                return Err(ArchiveError::HashMismatch(name.clone()));
            }
            members.insert(name.clone(), value.clone());
            manifest.insert(name.clone(), declared.to_owned());
        }
        let declared_archive_digest = root
            .get("archive_digest")
            .and_then(Value::as_str)
            .ok_or(ArchiveError::InvalidSchema("missing_archive_digest"))?
            .to_owned();
        let archive = Self {
            recording_policy: policy,
            lineage,
            claims,
            actor_role,
            privacy_safe,
            members,
            manifest_sha256: manifest,
            archive_digest: declared_archive_digest.clone(),
        };
        let expected = compute_archive_digest(&archive)?;
        if declared_archive_digest != expected {
            return Err(ArchiveError::HashMismatch("archive_digest".to_owned()));
        }
        Ok(archive)
    }

    /// Read-only inspection and integrity replay summary (never claims recurrence).
    pub fn summarize(&self) -> ArchiveSummary {
        ArchiveSummary {
            schema: ARCHIVE_SCHEMA.to_owned(),
            archive_digest: self.archive_digest.clone(),
            recording_policy: self.recording_policy.as_str(),
            member_count: self.members.len(),
            record_id: self.lineage.record_id.clone(),
            claims_recurrence: false,
            verified: true,
        }
    }

    /// Produce a privacy-safe copy recursively stripping sensitive keys across
    /// all members, verifying the canonical export against `privacy_lint`, and
    /// recomputing canonical digests.
    pub fn export_privacy_safe(&self) -> Result<Self, ArchiveError> {
        let mut filtered = self.members.clone();
        for key in [
            "host_metadata",
            "local_path",
            "host_path",
            "username",
            "hostname",
        ] {
            filtered.remove(key);
        }
        for val in filtered.values_mut() {
            scrub_sensitive_value(val);
        }
        let out = build_archive(
            self.recording_policy,
            self.lineage.clone(),
            self.claims,
            self.actor_role.clone(),
            true,
            filtered,
        )?;
        let encoded = out.to_canonical_bytes()?;
        let as_str = std::str::from_utf8(&encoded)
            .map_err(|_| ArchiveError::InvalidSyntax("non_utf8_canonical"))?;
        if !crate::artifact::privacy_lint(as_str) {
            return Err(ArchiveError::InvalidSchema("privacy_lint_failed"));
        }
        Ok(out)
    }

    /// Atomically publish this archive to `destination` via same-directory
    /// temp staging + sync + hard-link (no-clobber) or rename (`force = true`).
    /// If `cancelled()` returns true before commit, leaves no destination file.
    pub fn write_atomic(
        &self,
        destination: &Path,
        force: bool,
        cancelled: impl Fn() -> bool,
    ) -> Result<(), ArchiveError> {
        if self.recording_policy == RecordingPolicy::Ephemeral {
            return Err(ArchiveError::InvalidSchema("cannot_write_ephemeral_policy"));
        }
        let raw_dest = destination.to_string_lossy();
        if destination.as_os_str().is_empty()
            || destination.file_name().is_none()
            || raw_dest.ends_with('/')
            || raw_dest.ends_with('\\')
        {
            return Err(ArchiveError::Io("invalid destination path".to_owned()));
        }
        if cancelled() {
            return Err(ArchiveError::Cancelled);
        }
        let parent = destination
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        if let Ok(meta) = fs::symlink_metadata(destination) {
            if meta.is_dir() {
                return Err(ArchiveError::Io("destination is a directory".to_owned()));
            }
            if !force {
                return Err(ArchiveError::DestinationExists);
            }
        }
        let bytes = self.to_canonical_bytes()?;
        let pid = std::process::id();
        let prefix: String = self.archive_digest.chars().take(12).collect();
        let mut temp_path = parent.join(".fart-tmp");
        let mut created = false;
        let write_result = (|| -> Result<(), ArchiveError> {
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                opts.mode(0o600);
            }
            let mut file: Option<File> = None;
            for _ in 0..16 {
                let seq = ARCHIVE_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let nanos = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.subsec_nanos())
                    .unwrap_or(0);
                let temp_name = format!(".fart-{pid}-{seq}-{nanos:09x}-{prefix}.tmp");
                temp_path = parent.join(temp_name);
                match opts.open(&temp_path) {
                    Ok(f) => {
                        file = Some(f);
                        created = true;
                        break;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                    Err(e) => return Err(ArchiveError::Io(e.to_string())),
                }
            }
            let mut file = file.ok_or_else(|| {
                ArchiveError::Io("failed to allocate unique temporary archive path".to_owned())
            })?;
            if cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            file.write_all(&bytes)
                .map_err(|e| ArchiveError::Io(e.to_string()))?;
            file.sync_all()
                .map_err(|e| ArchiveError::Io(e.to_string()))?;
            drop(file);
            if cancelled() {
                return Err(ArchiveError::Cancelled);
            }
            if force {
                #[cfg(windows)]
                {
                    let mut last_err = None;
                    for attempt in 0..16u64 {
                        match fs::rename(&temp_path, destination) {
                            Ok(()) => {
                                last_err = None;
                                break;
                            }
                            Err(e)
                                if (e.kind() == std::io::ErrorKind::PermissionDenied
                                    || matches!(e.raw_os_error(), Some(5 | 32 | 33)))
                                    && attempt < 15 =>
                            {
                                last_err = Some(e);
                                std::thread::sleep(std::time::Duration::from_millis(
                                    15 * (attempt + 1),
                                ));
                            }
                            Err(e) => {
                                last_err = Some(e);
                                break;
                            }
                        }
                    }
                    if let Some(e) = last_err {
                        return Err(ArchiveError::Io(e.to_string()));
                    }
                }
                #[cfg(not(windows))]
                fs::rename(&temp_path, destination).map_err(|e| ArchiveError::Io(e.to_string()))?;
                created = false;
            } else {
                fs::hard_link(&temp_path, destination).map_err(|e| {
                    if e.kind() == std::io::ErrorKind::AlreadyExists {
                        ArchiveError::DestinationExists
                    } else {
                        ArchiveError::Io(e.to_string())
                    }
                })?;
                let _ = fs::remove_file(&temp_path);
                created = false;
            }
            Ok(())
        })();
        if write_result.is_err() && created {
            let _ = fs::remove_file(&temp_path);
        }
        write_result
    }

    /// Render a concise JSON receipt after a migration operation.
    pub fn to_migrated_json(&self) -> String {
        json!({
            "status": "migrated",
            "schema": ARCHIVE_SCHEMA,
            "archive_digest": self.archive_digest
        })
        .to_string()
    }

    /// Render a concise JSON receipt after a privacy-safe export operation.
    pub fn to_exported_json(&self) -> String {
        json!({
            "status": "exported",
            "privacy_safe": true,
            "schema": ARCHIVE_SCHEMA,
            "archive_digest": self.archive_digest
        })
        .to_string()
    }
}

impl ArchiveSummary {
    /// Render a concise JSON receipt for capture status output.
    pub fn to_status_json(&self, status: &str) -> String {
        json!({
            "status": status,
            "schema": self.schema,
            "archive_digest": self.archive_digest,
            "recording_policy": self.recording_policy,
            "member_count": self.member_count
        })
        .to_string()
    }

    /// Render a concise JSON receipt for `inspect`, `verify`, or `replay`.
    pub fn to_operation_json(&self, operation: &str) -> String {
        json!({
            "operation": operation,
            "schema": self.schema,
            "archive_digest": self.archive_digest,
            "recording_policy": self.recording_policy,
            "member_count": self.member_count,
            "record_id": self.record_id,
            "claims_recurrence": self.claims_recurrence,
            "verified": self.verified
        })
        .to_string()
    }
}

/// Package a serialized walk report JSON string into a certified `fart.archive/v1`.
pub fn capture_walk_report_archive(
    report_json: &str,
    policy: RecordingPolicy,
) -> Result<FartArchive, ArchiveError> {
    if report_json.len() > MAX_ARCHIVE_BYTES {
        return Err(ArchiveError::TooLarge);
    }
    let report_val = document(
        report_json.as_bytes(),
        Limits {
            nodes: 131_072,
            array: 4097,
            journal: 1024,
        },
    )
    .map_err(|d| ArchiveError::InvalidSyntax(d.reason_code))?;
    let mut members = BTreeMap::new();
    members.insert("report".to_owned(), report_val);
    build_archive(
        policy,
        ArchiveLineage {
            record_id: "rec:cli-capture".to_owned(),
            occurrence_id: None,
            trace_id: None,
            parent_record_id: None,
            reenactment_of: None,
            journal_order_is_software_only: true,
        },
        ClaimSeparation {
            replayable: true,
            internally_consistent: true,
            code_verified: true,
            solution_verified: false,
            empirically_validated: false,
            fictional_law_consistent: false,
        },
        "operator",
        true,
        members,
    )
}

fn decode_strict_base64(input: &str) -> Result<Vec<u8>, ArchiveError> {
    if !input.len().is_multiple_of(4) || input.is_empty() {
        return Err(ArchiveError::InvalidSchema("invalid_legacy_base64"));
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (idx, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let is_last = idx + 1 == bytes.len() / 4;
        let a = val(chunk[0]).ok_or(ArchiveError::InvalidSchema("invalid_legacy_base64"))?;
        let b = val(chunk[1]).ok_or(ArchiveError::InvalidSchema("invalid_legacy_base64"))?;
        match (chunk[2], chunk[3]) {
            (b'=', b'=') if is_last => {
                if (b & 0x0f) != 0 {
                    return Err(ArchiveError::InvalidSchema("noncanonical_legacy_base64"));
                }
                out.push((a << 2) | (b >> 4));
            }
            (c_byte, b'=') if is_last => {
                let c = val(c_byte).ok_or(ArchiveError::InvalidSchema("invalid_legacy_base64"))?;
                if (c & 0x03) != 0 {
                    return Err(ArchiveError::InvalidSchema("noncanonical_legacy_base64"));
                }
                out.push((a << 2) | (b >> 4));
                out.push((b << 4) | (c >> 2));
            }
            (c_byte, d_byte) => {
                let c = val(c_byte).ok_or(ArchiveError::InvalidSchema("invalid_legacy_base64"))?;
                let d = val(d_byte).ok_or(ArchiveError::InvalidSchema("invalid_legacy_base64"))?;
                out.push((a << 2) | (b >> 4));
                out.push((b << 4) | (c >> 2));
                out.push((c << 6) | d);
            }
        }
    }
    Ok(out)
}

fn verify_legacy_envelope_member(
    member: &Value,
    max_decoded_bytes: usize,
    limits: Limits,
) -> Result<(Value, String), ArchiveError> {
    let obj = member
        .as_object()
        .ok_or(ArchiveError::InvalidSchema("invalid_legacy_member"))?;
    for k in obj.keys() {
        if !matches!(k.as_str(), "byte_length" | "sha256" | "base64") {
            return Err(ArchiveError::InvalidSchema("unknown_legacy_member_field"));
        }
    }
    let byte_len =
        obj.get("byte_length")
            .and_then(Value::as_u64)
            .filter(|&n| n >= 2 && (n as usize) <= max_decoded_bytes)
            .ok_or(ArchiveError::InvalidSchema("invalid_legacy_byte_length"))? as usize;
    let expected_sha = obj
        .get("sha256")
        .and_then(Value::as_str)
        .filter(|s| {
            s.len() == 64
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or(ArchiveError::InvalidSchema("invalid_legacy_sha256"))?;
    let encoded = obj
        .get("base64")
        .and_then(Value::as_str)
        .filter(|s| s.len() <= max_decoded_bytes.div_ceil(3) * 4)
        .ok_or(ArchiveError::InvalidSchema("missing_legacy_base64"))?;
    let decoded = decode_strict_base64(encoded)?;
    if decoded.len() != byte_len {
        return Err(ArchiveError::InvalidSchema("legacy_byte_length_mismatch"));
    }
    let mut hasher = Sha256::new();
    hasher.update(&decoded);
    let actual_sha: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if actual_sha != expected_sha {
        return Err(ArchiveError::HashMismatch("legacy_member".to_owned()));
    }
    let parsed =
        document(&decoded, limits).map_err(|d| ArchiveError::InvalidSyntax(d.reason_code))?;
    if !parsed.is_object() {
        return Err(ArchiveError::InvalidSchema("legacy_member_not_object"));
    }
    Ok((parsed, actual_sha))
}

/// Migrate a legacy experimental Go `.fartevidence` (`fart.walk-evidence/v0alpha1`)
/// JSON carrier into a certified `fart.archive/v1` archive without upgrading its
/// empirical or solution-verification claims.
/// Strictly verifies envelope fields, canonical RFC 4648 base64, exact byte
/// lengths, SHA-256 digests, and embedded JSON validity.
pub fn migrate_legacy_evidence(bytes: &[u8]) -> Result<FartArchive, ArchiveError> {
    if bytes.len() > MAX_ARCHIVE_BYTES {
        return Err(ArchiveError::TooLarge);
    }
    let limits = Limits {
        nodes: 131_072,
        array: 4097,
        journal: 1024,
    };
    let doc = document(bytes, limits).map_err(|d| ArchiveError::InvalidSyntax(d.reason_code))?;
    let root = doc
        .as_object()
        .ok_or(ArchiveError::InvalidSchema("root_not_object"))?;
    for k in root.keys() {
        if !matches!(k.as_str(), "schema" | "request" | "report") {
            return Err(ArchiveError::InvalidSchema("unknown_legacy_evidence_field"));
        }
    }
    if root.get("schema").and_then(Value::as_str) != Some(LEGACY_EVIDENCE_SCHEMA) {
        return Err(ArchiveError::InvalidSchema("not_legacy_walk_evidence"));
    }
    let request_env = root
        .get("request")
        .ok_or(ArchiveError::InvalidSchema("missing_legacy_request"))?;
    let report_env = root
        .get("report")
        .ok_or(ArchiveError::InvalidSchema("missing_legacy_report"))?;
    let (decoded_request, req_sha) = verify_legacy_envelope_member(request_env, 65_536, limits)?;
    let (decoded_report, rep_sha) =
        verify_legacy_envelope_member(report_env, MAX_ARCHIVE_BYTES, limits)?;
    let mut members = BTreeMap::new();
    members.insert("legacy_request".to_owned(), decoded_request);
    members.insert("legacy_report".to_owned(), decoded_report);
    members.insert(
        "migration_note".to_owned(),
        json!({
            "source_schema": LEGACY_EVIDENCE_SCHEMA,
            "target_schema": ARCHIVE_SCHEMA,
            "request_sha256": req_sha,
            "report_sha256": rep_sha,
            "envelope_verified": true,
            "claims_upgraded": false
        }),
    );
    let record_id = format!("migrated:{}", &canonical_sha256(&doc)?[..16]);
    build_archive(
        RecordingPolicy::FullReconstruction,
        ArchiveLineage {
            record_id,
            occurrence_id: None,
            trace_id: None,
            parent_record_id: None,
            reenactment_of: None,
            journal_order_is_software_only: true,
        },
        ClaimSeparation {
            replayable: false,
            internally_consistent: false,
            code_verified: false,
            solution_verified: false,
            empirically_validated: false,
            fictional_law_consistent: false,
        },
        "operator",
        false,
        members,
    )
}

fn canonical_sha256(value: &Value) -> Result<String, ArchiveError> {
    let canonical = to_canonical_json(value)
        .map_err(|_| ArchiveError::InvalidSyntax("canonical_encode_failed"))?;
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

fn compute_archive_digest(archive: &FartArchive) -> Result<String, ArchiveError> {
    let mut val = archive.to_json_value();
    if let Some(obj) = val.as_object_mut() {
        obj.remove("archive_digest");
    }
    canonical_sha256(&val)
}
