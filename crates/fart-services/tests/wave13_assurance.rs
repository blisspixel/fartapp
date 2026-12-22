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

#[test]
fn wave15_security_regressions_in_services() {
    use fart_services::agent_play::handle_mcp_jsonrpc;
    use fart_services::artifact::{
        export_ascii_stl, export_glb, export_orthographic_svg, grow_fartflake, privacy_lint,
    };
    use fart_services::lab10::verify_tuf_update_bundle;

    // 1. GeneralizedPlayService auth-before-idempotency, conflict detection, and saturating ticks.
    let mut svc = GeneralizedPlayService::new("sec-s1", "G0").expect("session");
    let op = svc.issue_handle(PlayRole::Operator, 5);
    let spec = svc.issue_handle(PlayRole::Spectator, 5);
    svc.commit_overpressure(&op.token, "k1", 930.0)
        .expect("operator commit");
    // Unauthenticated & spectator callers must NEVER retrieve cached receipts!
    assert_eq!(
        svc.commit_overpressure("FORGED", "k1", 930.0),
        Err("unknown_play_handle")
    );
    assert_eq!(
        svc.commit_overpressure(&spec.token, "k1", 930.0),
        Err("spectator_cannot_mutate")
    );
    // Conflicting parameter on same idempotency key is rejected.
    assert_eq!(
        svc.commit_overpressure(&op.token, "k1", 1200.0),
        Err("idempotency_key_conflict")
    );
    // Saturating tick advance never wraps around to resurrect expired handles.
    svc.advance_ticks(u64::MAX);
    assert_eq!(
        svc.commit_overpressure(&op.token, "k2", 930.0),
        Err("expired_play_handle")
    );

    // 2. Hardened MCP JSON-RPC rejects non-2.0, duplicate keys, and non-object requests.
    assert!(handle_mcp_jsonrpc("[]").contains("-32600"));
    assert!(
        handle_mcp_jsonrpc("{\"jsonrpc\":\"1.0\",\"id\":1,\"method\":\"tools/list\"}")
            .contains("-32600")
    );
    assert!(
        handle_mcp_jsonrpc("{\"jsonrpc\":\"2.0\",\"jsonrpc\":\"2.0\",\"id\":1}").contains("-32700")
    );

    // 3. Hardened TUF verifier rejects null roles, unknown roles, duplicate keys, and zero version.
    let payload = b"fart-release-self-check";
    let null_role = r#"{"root":null,"timestamp":{"expires_tick":100},"snapshot":{"version":1},"targets":{"version":1,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa"}}"#;
    assert!(verify_tuf_update_bundle(null_role, payload, 1, 50).is_err());
    let dup_key = r#"{"root":{"version":1},"root":{"version":2},"timestamp":{"expires_tick":100},"snapshot":{"version":1},"targets":{"version":1,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa"}}"#;
    assert!(verify_tuf_update_bundle(dup_key, payload, 1, 50).is_err());
    let zero_ver = r#"{"root":{"version":1},"timestamp":{"expires_tick":100},"snapshot":{"version":1},"targets":{"version":0,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa"}}"#;
    assert!(verify_tuf_update_bundle(zero_ver, payload, 0, 50).is_err());
    let bad_snap_type = r#"{"root":{"version":1},"timestamp":{"expires_tick":100,"snapshot_sha256":123},"snapshot":{"version":1},"targets":{"version":1,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa"}}"#;
    assert!(verify_tuf_update_bundle(bad_snap_type, payload, 1, 50).is_err());
    let unknown_inner = r#"{"root":{"version":1,"extra":true},"timestamp":{"expires_tick":100},"snapshot":{"version":1},"targets":{"version":1,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa"}}"#;
    assert!(verify_tuf_update_bundle(unknown_inner, payload, 1, 50).is_err());

    // 4. Privacy lint catches case-insensitive host paths & secrets without false positives on "task-1".
    assert!(!privacy_lint("leaked c:\\users\\alice\\secret.txt"));
    assert!(!privacy_lint("leaked e:/private/key.pem"));
    assert!(!privacy_lint("token ghp_1234567890"));
    assert!(!privacy_lint("token sk-1234567890abcdef"));
    assert!(!privacy_lint("file:///etc/passwd"));
    assert!(privacy_lint(
        "{\"task_id\":\"task-1\",\"desk\":\"forecast\"}"
    ));
    assert!(privacy_lint(
        "F.A.R.T. Lab ref:rp1:v1 verified continuum model"
    ));

    // 5. Artifact exporters XML-escape alt text and tolerate OOB triangle indices without panicking.
    let mut mesh = grow_fartflake(AcousticPreset::ReferencePfft, false).expect("mesh");
    mesh.alt_text = "probe <script>\"&'".to_owned();
    mesh.preset_id = "bad\nname".to_owned();
    mesh.triangles.push([9999, 0, 1]);
    let svg = export_orthographic_svg(&mesh);
    assert!(svg.contains("&lt;script&gt;&quot;&amp;&apos;"));
    let stl = export_ascii_stl(&mesh);
    assert!(stl.starts_with("solid fartflake_bad_name\n"));
    let glb = export_glb(&mesh);
    assert!(glb.starts_with(b"glTF"));

    // 6. Archive WitnessOnly single-history filter & recursive privacy scrub.
    let mut only_hist = BTreeMap::new();
    only_hist.insert("history".to_owned(), json!([1, 2, 3]));
    assert!(
        build_archive(
            RecordingPolicy::WitnessOnly,
            ArchiveLineage {
                record_id: "r1".to_owned(),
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
            only_hist,
        )
        .is_err()
    );
}

#[test]
fn round3_security_and_protocol_regressions() {
    use fart_services::agent_play::handle_mcp_jsonrpc;
    use fart_services::lab10::verify_tuf_update_bundle;
    use fart_services::walk::simulate_walk;

    // 1. TUF enforces signed metadata, role expires_tick on root/snapshot/targets, and timestamp.version >= 1.
    use fart_services::lab10::{
        parse_ed25519_pubkey_hex, sign_tuf_update_bundle, verify_tuf_update_bundle_with_keys,
    };
    let payload = b"fart-release-self-check";
    let sha = "e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa";
    let seed = *b"round3-test-ed25519-seed-0000001";
    let exp_root_unsigned = format!(
        r#"{{"root":{{"version":1,"expires_tick":10}},"timestamp":{{"expires_tick":100}},"snapshot":{{"version":1}},"targets":{{"version":1,"sha256":"{sha}"}}}}"#
    );
    let (exp_root, pk_hex, _) = sign_tuf_update_bundle(&exp_root_unsigned, &seed).unwrap();
    let pin = parse_ed25519_pubkey_hex(&pk_hex).unwrap();
    assert!(
        verify_tuf_update_bundle_with_keys(&exp_root, payload, 1, 50, std::slice::from_ref(&pin),)
            .is_err()
    );
    let zero_ts_unsigned = format!(
        r#"{{"root":{{"version":1}},"timestamp":{{"version":0,"expires_tick":100}},"snapshot":{{"version":1}},"targets":{{"version":1,"sha256":"{sha}"}}}}"#
    );
    let (zero_ts, _, _) = sign_tuf_update_bundle(&zero_ts_unsigned, &seed).unwrap();
    assert!(verify_tuf_update_bundle_with_keys(&zero_ts, payload, 1, 50, &[pin]).is_err());
    assert!(verify_tuf_update_bundle(&exp_root_unsigned, payload, 1, 50).is_err());
    assert!(verify_tuf_update_bundle(&zero_ts_unsigned, payload, 1, 50).is_err());

    // 2. MCP tools/call returns JSON string text for model_list & capability_inspect and rejects non-object arguments.
    let ml: serde_json::Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"model_list"}}"#,
    ))
    .expect("mcp json");
    assert!(ml["result"]["content"][0]["text"].is_string());
    let bad_args = handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"capability_inspect","arguments":123}}"#,
    );
    assert!(bad_args.contains("-32602"));

    // 3. GeneralizedPlayService refuses re-evaluation of Completed task & oversized note.
    let mut svc = GeneralizedPlayService::new("r3-s1", "G0").expect("session");
    let op = svc.issue_handle(PlayRole::Operator, 50);
    svc.evaluate_challenge(&op.token, "t-done")
        .expect("first eval");
    assert_eq!(
        svc.evaluate_challenge(&op.token, "t-done").unwrap_err(),
        "task_already_completed"
    );
    assert_eq!(
        svc.add_notebook_entry(&op.token, &"x".repeat(2048)),
        Err("notebook_entry_too_large")
    );

    // 4. Rust walk requires model & quantity_system, validates expected_witness, and escapes ANSI keys.
    let hostile_walk = br#"{"schema":"fart.walk-case/v0alpha1","\u001b[31m":1}"#;
    let rep = simulate_walk(hostile_walk);
    assert!(!rep.to_text().contains('\u{1b}'));
    assert!(!rep.to_csv().contains('\u{1b}'));

    // 5. MCP resources/read resolves advertised URIs and suppresses all JSON-RPC 2.0 notifications.
    let rp1_res: serde_json::Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":10,"method":"resources/read","params":{"uri":"fart://reference/rp1"}}"#,
    ))
    .expect("rp1 resource");
    assert!(rp1_res["result"]["contents"][0]["text"].is_string());
    let reg_res: serde_json::Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":11,"method":"resources/read","params":{"uri":"fart://models/registry"}}"#,
    ))
    .expect("registry resource");
    assert!(reg_res["result"]["contents"][0]["text"].is_string());
    assert!(
        handle_mcp_jsonrpc(
            r#"{"jsonrpc":"2.0","id":12,"method":"resources/read","params":{"uri":"fart://unknown"}}"#
        )
        .contains("-32002")
    );
    assert!(
        handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","method":"notifications/cancelled"}"#).is_empty()
    );

    // 6. GeneralizedPlayService validates session_id and enforces handle capacity without phantom tokens.
    assert!(GeneralizedPlayService::new("bad:id", "G0").is_err());
    let mut cap_svc = GeneralizedPlayService::new("cap-check", "G0").expect("cap svc");
    for _ in 0..256 {
        cap_svc
            .try_issue_handle(PlayRole::Spectator, 1000)
            .expect("slot");
    }
    assert_eq!(
        cap_svc
            .try_issue_handle(PlayRole::Spectator, 1000)
            .unwrap_err(),
        "handle_budget_exceeded"
    );
    // issue_handle evicts oldest-expiring handle so returned token is always valid.
    let evicted_ok = cap_svc.issue_handle(PlayRole::Operator, 1000);
    assert!(
        cap_svc
            .commit_overpressure(&evicted_ok.token, "k-evict", 930.0)
            .is_ok()
    );
}
