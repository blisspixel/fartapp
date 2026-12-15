//! Certified `.fart` archive integration tests: full v0.8 ontology round trips,
//! recording policies, privacy-safe export, migration, hostile-input defenses,
//! and atomic cancellation/no-clobber publication.

use std::collections::BTreeMap;
use std::fs;

use fart_services::archive::{
    ARCHIVE_SCHEMA, ArchiveError, ArchiveLineage, ClaimSeparation, FartArchive,
    LEGACY_EVIDENCE_SCHEMA, RecordingPolicy, build_archive, migrate_legacy_evidence,
    validate_member_name,
};
use fart_services::capability::verify_ontology_corpus;
use serde_json::json;

fn sample_archive(policy: RecordingPolicy) -> FartArchive {
    let mut members = BTreeMap::new();
    members.insert(
        "scenario".to_owned(),
        json!({"law": "earth.continuum.si@v0alpha1"}),
    );
    members.insert("history".to_owned(), json!([{"t": 0.0}, {"t": 0.05}]));
    members.insert("certificate".to_owned(), json!({"status": "code-verified"}));
    members.insert(
        "host_metadata".to_owned(),
        json!({"hostname": "redacted-in-export"}),
    );
    build_archive(
        policy,
        ArchiveLineage {
            record_id: "rec:test-001".to_owned(),
            occurrence_id: None,
            trace_id: Some("trace:001".to_owned()),
            parent_record_id: Some("rec:parent-000".to_owned()),
            reenactment_of: None,
            journal_order_is_software_only: true,
        },
        ClaimSeparation {
            replayable: true,
            internally_consistent: true,
            code_verified: true,
            solution_verified: true,
            empirically_validated: false,
            fictional_law_consistent: false,
        },
        "operator",
        false,
        members,
    )
    .unwrap()
}

#[test]
fn all_twenty_v08_ontology_fixtures_round_trip_through_certified_fart() {
    let corpus = verify_ontology_corpus().unwrap();
    assert_eq!(corpus.len(), 20);
    for item in corpus {
        let mut members = BTreeMap::new();
        members.insert(
            "ontology_fixture".to_owned(),
            json!({
                "id": item.id,
                "corpus": item.corpus,
                "canonical_sha256": item.canonical_sha256,
                "measurement_mutates_identity": item.measurement_mutates_identity
            }),
        );
        let archive = build_archive(
            RecordingPolicy::FullReconstruction,
            ArchiveLineage {
                record_id: format!("rec:{}", item.id),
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
                fictional_law_consistent: item.id == "cs.rich-formal",
            },
            "researcher",
            true,
            members,
        )
        .unwrap();
        let bytes = archive.to_canonical_bytes().unwrap();
        let decoded = FartArchive::from_bytes(&bytes).unwrap();
        assert_eq!(decoded, archive);
        let summary = decoded.summarize();
        assert_eq!(summary.schema, ARCHIVE_SCHEMA);
        assert!(!summary.claims_recurrence);
        assert!(summary.verified);
    }
}

#[test]
fn recording_policies_privacy_export_migration_and_atomic_publication() {
    let witness_only = sample_archive(RecordingPolicy::WitnessOnly);
    assert!(!witness_only.members.contains_key("history"));
    assert_eq!(
        RecordingPolicy::parse("witness-only").unwrap(),
        RecordingPolicy::WitnessOnly
    );
    assert_eq!(
        RecordingPolicy::parse("ephemeral").unwrap(),
        RecordingPolicy::Ephemeral
    );
    assert!(RecordingPolicy::parse("bogus").is_err());

    let full = sample_archive(RecordingPolicy::FullReconstruction);
    assert!(full.members.contains_key("history"));
    let safe = full.export_privacy_safe().unwrap();
    assert!(safe.privacy_safe);
    assert!(!safe.members.contains_key("host_metadata"));

    // Atomic no-clobber, force overwrite, and cancellation fault injection
    let dir = std::env::temp_dir().join(format!("fart-archive-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let dest = dir.join("case.fart");

    // Ephemeral cannot be written
    let eph = sample_archive(RecordingPolicy::Ephemeral);
    assert!(eph.write_atomic(&dest, false, || false).is_err());
    assert!(!dest.exists());

    // Cancellation before commit leaves no destination file
    assert_eq!(
        full.write_atomic(&dest, false, || true),
        Err(ArchiveError::Cancelled)
    );
    assert!(!dest.exists());

    // Atomic write succeeds, second write without --force refuses, --force replaces
    full.write_atomic(&dest, false, || false).unwrap();
    assert_eq!(
        safe.write_atomic(&dest, false, || false),
        Err(ArchiveError::DestinationExists)
    );
    safe.write_atomic(&dest, true, || false).unwrap();
    let loaded = FartArchive::from_bytes(&fs::read(&dest).unwrap()).unwrap();
    assert_eq!(loaded.archive_digest, safe.archive_digest);
    let _ = fs::remove_dir_all(&dir);

    // Migration from legacy .fartevidence verifies envelope digests and preserves non-upgraded claims.
    let req_bytes = br#"{"schema":"fart.walk-case/v0alpha1"}"#;
    let rep_bytes = br#"{"status":"predicted"}"#;
    let b64 = |raw: &[u8]| -> String {
        let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for group in raw.chunks(3) {
            let bits = u32::from_be_bytes([
                0,
                group[0],
                *group.get(1).unwrap_or(&0),
                *group.get(2).unwrap_or(&0),
            ]);
            for i in 0..4 {
                out.push(if i > group.len() {
                    '='
                } else {
                    digits[((bits >> (18 - 6 * i)) & 63) as usize] as char
                });
            }
        }
        out
    };
    let legacy = json!({
        "schema": LEGACY_EVIDENCE_SCHEMA,
        "request": {
            "byte_length": req_bytes.len(),
            "sha256": fart_services::agent_play::sha256_hex(req_bytes),
            "base64": b64(req_bytes)
        },
        "report": {
            "byte_length": rep_bytes.len(),
            "sha256": fart_services::agent_play::sha256_hex(rep_bytes),
            "base64": b64(rep_bytes)
        }
    })
    .to_string();
    let migrated = migrate_legacy_evidence(legacy.as_bytes()).unwrap();
    assert!(!migrated.claims.empirically_validated);
    assert!(!migrated.claims.solution_verified);
    assert!(!migrated.claims.replayable);
    assert!(FartArchive::from_bytes(&migrated.to_canonical_bytes().unwrap()).is_ok());

    // Tampered or forged legacy .fartevidence envelopes must be rejected.
    let forged = json!({
        "schema": LEGACY_EVIDENCE_SCHEMA,
        "request": {"sha256": "abc"},
        "report": {"status": "predicted"}
    })
    .to_string();
    assert!(migrate_legacy_evidence(forged.as_bytes()).is_err());
    let wrong_digest = json!({
        "schema": LEGACY_EVIDENCE_SCHEMA,
        "request": {
            "byte_length": req_bytes.len(),
            "sha256": "0".repeat(64),
            "base64": b64(req_bytes)
        },
        "report": {
            "byte_length": rep_bytes.len(),
            "sha256": fart_services::agent_play::sha256_hex(rep_bytes),
            "base64": b64(rep_bytes)
        }
    })
    .to_string();
    assert!(migrate_legacy_evidence(wrong_digest.as_bytes()).is_err());
}

#[test]
fn hostile_archives_and_unsafe_member_names_are_refused() {
    for bad in [
        "",
        "../escape",
        "a/b",
        "a\\b",
        ".",
        "..",
        "BAD_UPPER",
        "space name",
    ] {
        assert_eq!(
            validate_member_name(bad),
            Err(ArchiveError::UnsafeMemberName)
        );
    }

    let archive = sample_archive(RecordingPolicy::FullReconstruction);
    let mut val = archive.to_json_value();

    // Tampered member -> HashMismatch
    val["members"]["scenario"]["law"] = json!("tampered");
    let err = FartArchive::from_bytes(val.to_string().as_bytes()).unwrap_err();
    assert!(matches!(err, ArchiveError::HashMismatch(_)));
    assert!(!err.to_string().is_empty());

    // Duplicate JSON member rejected
    let dup = br#"{"schema":"fart.archive/v1","schema":"fart.archive/v1"}"#;
    assert!(matches!(
        FartArchive::from_bytes(dup),
        Err(ArchiveError::InvalidSyntax(_))
    ));

    // Journal order claiming temporal semantics rejected
    let mut bad_order = archive.to_json_value();
    bad_order["lineage"]["journal_order_is_software_only"] = json!(false);
    assert!(matches!(
        FartArchive::from_bytes(bad_order.to_string().as_bytes()),
        Err(ArchiveError::InvalidSchema(_))
    ));
}
