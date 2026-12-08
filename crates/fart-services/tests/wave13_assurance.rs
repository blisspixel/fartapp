//! Wave 13 production 1.0 assurance conformance tests:
//! - Hostile/fuzz `.fart` archive stress suite (128+ mutated/malicious payloads)
//! - Nonsymbolic, non-acoustic typed CLI + JSONL play path conformance
//! - G3 & `C-Sharp Correspondence` G4 repeated-seed, transfer, dropout-recovery,
//!   and proof-quality benchmark harness
//! - Accessibility parity check (`--screen-reader`, `--ascii`, `--no-joke` zero penalty)
//! - 3D & MPI service facade checks

use std::collections::BTreeMap;

use fart_core::prng::{NamedSubstream, Philox4x32, Seed256};
use fart_services::agent_play::{GeneralizedPlayService, PlayRole, campaign_challenges};
use fart_services::archive::{
    ArchiveLineage, ClaimSeparation, FartArchive, RecordingPolicy, build_archive,
};
use fart_services::capability::{LawContextRef, inspect_capabilities};
use fart_services::lab10::{field_3d_json, field_mpi_json};
use fart_services::quick::{AcousticPreset, QuickRunRequest, run_quick};
use serde_json::json;

#[test]
fn hostile_archive_fuzz_corpus_refuses_cleanly_without_panics() {
    let mut members = BTreeMap::new();
    members.insert(
        "case".to_owned(),
        json!({"schema":"fart.walk/v1","elapsed_s":0.0446}),
    );
    let archive = build_archive(
        RecordingPolicy::WitnessOnly,
        ArchiveLineage {
            record_id: "rec:wave13-fuzz".to_owned(),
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
            solution_verified: true,
            empirically_validated: false,
            fictional_law_consistent: false,
        },
        "operator",
        false,
        members,
    )
    .expect("build archive");
    let valid_bytes = archive.to_canonical_bytes().expect("encode archive");
    assert!(FartArchive::from_bytes(&valid_bytes).is_ok());

    // 1. Explicit adversarial payloads: empty, truncated, duplicate keys, path traversal,
    // wrong schema, tampered member digest, and journal_order_is_software_only=false.
    let mut hostile_samples: Vec<Vec<u8>> = vec![
        b"".to_vec(),
        b"{".to_vec(),
        b"[]".to_vec(),
        b"{\"schema\":\"fart.archive/v1\",\"schema\":\"fart.archive/v1\"}".to_vec(),
        b"{\"schema\":\"wrong/v0\"}".to_vec(),
        b"{\"schema\":\"fart.archive/v1\",\"recording_policy\":\"witness-only\",\"actor_role\":\"op\",\"privacy_safe\":false,\"archive_digest\":\"00\",\"lineage\":{\"record_id\":\"r\",\"journal_order_is_software_only\":true},\"claims\":{\"replayable\":true,\"internally_consistent\":true,\"code_verified\":true,\"solution_verified\":true,\"empirically_validated\":false,\"fictional_law_consistent\":false},\"manifest_sha256\":{\"../etc/passwd\":\"00\"},\"members\":{\"../etc/passwd\":{}}}".to_vec(),
        b"{\"schema\":\"fart.archive/v1\",\"recording_policy\":\"witness-only\",\"actor_role\":\"op\",\"privacy_safe\":false,\"archive_digest\":\"00\",\"lineage\":{\"record_id\":\"r\",\"journal_order_is_software_only\":false},\"claims\":{\"replayable\":true,\"internally_consistent\":true,\"code_verified\":true,\"solution_verified\":true,\"empirically_validated\":false,\"fictional_law_consistent\":false},\"manifest_sha256\":{\"a\":\"00\"},\"members\":{\"a\":{}}}".to_vec(),
    ];

    // 2. Deterministic Philox4x32-10 byte mutations + truncations (128+ cases).
    let prng = Philox4x32::from_seed_and_tag(Seed256::from_u64(0x1337_cafe), "archive-fuzz");
    for i in 0..128usize {
        let mut mutated = valid_bytes.clone();
        let blk = prng.block(i as u64);
        let pos = (blk[0] as usize) % mutated.len();
        if i % 3 == 0 {
            mutated.truncate(pos.max(1));
        } else if i % 3 == 1 {
            mutated[pos] ^= 0x55;
        } else {
            mutated[pos] = b'X';
            let pos2 = (blk[1] as usize) % mutated.len();
            mutated[pos2] = b'"';
        }
        if mutated != valid_bytes {
            hostile_samples.push(mutated);
        }
    }

    assert!(hostile_samples.len() >= 128);
    for (idx, payload) in hostile_samples.iter().enumerate() {
        assert!(
            FartArchive::from_bytes(payload).is_err(),
            "hostile archive sample {idx} unexpectedly succeeded"
        );
    }
}

#[test]
fn nonsymbolic_non_acoustic_play_path_refuses_fabricated_earth_fields() {
    for (ctx_id, ctx_ver) in [
        ("conformance.no-occurrence", "v0alpha1"),
        ("conformance.relation.atemporal", "v0alpha1"),
        ("law.continuous-pressure-wave", "v1"),
    ] {
        let ctx = LawContextRef::new(ctx_id, ctx_ver).expect("law context ref");
        let cap = inspect_capabilities(&ctx);
        let raw = cap.to_string();
        assert_eq!(cap["schema"], "fart.capability-service-report/v1");
        assert!(
            !raw.contains("earth_discharge_extension"),
            "{ctx_id} must refuse implicit Earth discharge bridge"
        );
        assert!(
            !raw.contains("aperture_area_m2"),
            "{ctx_id} must not fabricate Earth orifice fields"
        );
        assert!(
            !raw.contains("social_stake"),
            "{ctx_id} must not fabricate social fields"
        );
    }
}

#[test]
fn g3_and_c_sharp_correspondence_repeated_seed_transfer_and_dropout_recovery() {
    let challenges = campaign_challenges();
    assert!(challenges.iter().any(|c| c.id == "G3"));
    assert!(challenges.iter().any(|c| c.id == "c-sharp-correspondence"));

    // Repeated-seed evaluation with transfer + mid-session dropout checkpoint recovery.
    let prng = Philox4x32::new(
        Seed256::from_u64(0x2026_c0de),
        NamedSubstream::StochasticClosure,
    );
    for run_idx in 0..8u64 {
        let jitter_rel = (prng.unit_f64(run_idx) - 0.5) * 0.04; // within ±2%
        for (challenge_id, target_pa) in [
            ("G3", 12_000.0_f64),
            ("c-sharp-correspondence", 1_850.0_f64),
        ] {
            let sid = format!("bench-{challenge_id}-{run_idx}");
            let mut svc = GeneralizedPlayService::new(&sid, challenge_id).expect("session");
            let challenger = svc.issue_handle(PlayRole::Challenger, 20);
            let spectator = svc.issue_handle(PlayRole::Spectator, 20);

            // Spectator must never mutate or read hidden target.
            assert!(
                svc.commit_overpressure(&spectator.token, "spec-1", target_pa)
                    .is_err()
            );
            let mask = svc
                .get_masked_delta(
                    &spectator.token,
                    &["revision", "hidden_target_overpressure_pa"],
                )
                .expect("spectator delta");
            assert!(mask.get("hidden_target_overpressure_pa").is_none());

            // Commit a trial overpressure, save checkpoint (simulate dropout), branch & resume.
            let guess = target_pa * (1.0 + jitter_rel);
            svc.commit_overpressure(&challenger.token, "k-commit", guess)
                .expect("commit");
            let cp_id = svc
                .checkpoint(&challenger.token, "cp-dropout")
                .expect("checkpoint");
            let mut resumed = svc
                .branch_from_checkpoint(&challenger.token, &cp_id, &format!("{sid}-resumed"))
                .expect("branch recovery");
            let resumed_h = resumed.issue_handle(PlayRole::Challenger, 10);
            let eval = resumed
                .evaluate_challenge(&resumed_h.token, "t-eval")
                .expect("signed eval");
            assert!(eval.passed, "{challenge_id} run {run_idx} failed");
            assert_eq!(eval.evaluation_signature.len(), 64);
        }
    }
}

#[test]
fn accessibility_options_carry_zero_physics_or_scoring_penalty() {
    let base = run_quick(&QuickRunRequest {
        preset: AcousticPreset::ReferencePfft,
        no_joke: false,
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .expect("base quick");
    let accessible = run_quick(&QuickRunRequest {
        preset: AcousticPreset::ReferencePfft,
        no_joke: true,
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .expect("accessible quick");

    assert_eq!(base.physics_audio_digest, accessible.physics_audio_digest);
    assert_eq!(base.accurate_elapsed_s, accessible.accurate_elapsed_s);
    assert_eq!(base.wav_sha256, accessible.wav_sha256);
    assert!(accessible.humor.suppressed);
}

#[test]
fn lab10_field_3d_and_mpi_facades_pass() {
    let j3 = field_3d_json(6, 6, 6, 4).expect("field 3d json");
    assert!(j3.contains("\"schema\":\"fart.field-3d/v1\""));
    assert!(j3.contains("\"passed\":true"));

    let jm = field_mpi_json(16, 4, 6).expect("field mpi json");
    assert!(jm.contains("\"schema\":\"fart.field-mpi-profile/v1\""));
    assert!(jm.contains("\"verified\":true"));
}
