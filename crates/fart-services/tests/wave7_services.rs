//! Service tests for Wave 7: `pressure-standard.v1` ident, Symphony modes &
//! pieces, offline procedural radio with removal-independence proof, generalized
//! `PlayService` (expiring handles, idempotency, checkpoints, branches,
//! cancellation, non-leakage, G0-G4 & C-Sharp Correspondence signing), MCP
//! `2026-07-28`, and A2A `1.0`.

use fart_services::agent_play::{
    A2A_PROTOCOL_VERSION, GeneralizedPlayService, MCP_PROTOCOL_VERSION, PlayRole, TaskState,
    a2a_agent_card_json, campaign_challenges, handle_mcp_jsonrpc, run_a2a_task_json,
};
use fart_services::symphony::{
    IDENT_DURATION_S, IDENT_ID, SymphonyMode, SymphonyPiece, offline_radio_stations,
    render_symphony_piece, synthesize_pressure_standard_ident, tune_offline_radio_json,
};
use fart_services::worlds::Seed256;
use serde_json::Value;

#[test]
fn pressure_standard_ident_symphony_and_offline_radio_removal_independence_hold() {
    let ident = synthesize_pressure_standard_ident(16_000).expect("ident");
    assert_eq!(ident.asset_id, IDENT_ID);
    assert!((ident.listening.duration_s - IDENT_DURATION_S).abs() < 1e-3);
    assert!(ident.listening.compliant);
    assert!(ident.wav_bytes.starts_with(b"RIFF"));
    assert_eq!(ident.haptic_envelope.len(), 60);
    assert!(ident.to_json().contains("pressure-standard.v1"));
    assert!(
        ident
            .to_text()
            .contains("Digital level limits passed: true")
    );

    for mode in [
        SymphonyMode::Evidence,
        SymphonyMode::Concert,
        SymphonyMode::Split,
    ] {
        for piece in [
            SymphonyPiece::SnowflakeEtude,
            SymphonyPiece::ComparativeCanon,
            SymphonyPiece::SimilarityFugue,
        ] {
            let bundle = render_symphony_piece(mode, piece, 440.0, 16_000).expect("piece");
            assert!(bundle.listening.compliant);
            assert!(!bundle.events.is_empty());
        }
    }
    assert!(
        render_symphony_piece(
            SymphonyMode::Evidence,
            SymphonyPiece::SnowflakeEtude,
            10.0,
            16_000
        )
        .is_err()
    );
    assert_eq!(SymphonyMode::parse("split"), Some(SymphonyMode::Split));
    assert_eq!(SymphonyMode::parse("nope"), None);
    assert_eq!(
        SymphonyPiece::parse("fugue"),
        Some(SymphonyPiece::SimilarityFugue)
    );
    assert_eq!(SymphonyPiece::parse("nope"), None);

    // Offline procedural radio: all 3 stations work deterministically and share
    // an identical physics removal-independence digest.
    let stations = offline_radio_stations();
    assert_eq!(stations.len(), 3);
    let seed = Seed256::from_u64(884);
    let mut invariant_digest = None;
    for st in &stations {
        let j = tune_offline_radio_json(st.id, seed).expect("tune");
        let v: Value = serde_json::from_str(&j).unwrap();
        let d = v["removal_independence_physics_digest"]
            .as_str()
            .unwrap()
            .to_owned();
        if let Some(ref want) = invariant_digest {
            assert_eq!(&d, want);
        } else {
            invariant_digest = Some(d);
        }
    }
    assert!(tune_offline_radio_json("unknown-fm", seed).is_err());
}

#[test]
fn generalized_play_service_mcp_2026_07_28_and_a2a_1_0_conform() {
    assert_eq!(campaign_challenges().len(), 6);
    assert!(GeneralizedPlayService::new("s1", "bogus").is_err());

    let mut svc = GeneralizedPlayService::new("s1", "c-sharp-correspondence").unwrap();
    let op = svc.issue_handle(PlayRole::Operator, 5);
    let spec = svc.issue_handle(PlayRole::Spectator, 5);

    // Spectator cannot mutate and masked delta NEVER leaks hidden ground truth.
    assert_eq!(
        svc.commit_overpressure(&spec.token, "k0", 1850.0),
        Err("spectator_cannot_mutate")
    );
    let delta = svc
        .get_masked_delta(
            &spec.token,
            &[
                "revision",
                "overpressure_pa",
                "challenge",
                "notebook_count",
                "hidden_target_overpressure_pa",
            ],
        )
        .unwrap();
    assert!(delta.get("hidden_target_overpressure_pa").is_none());
    assert_eq!(delta["viewer_role"], "spectator");

    // Idempotent commit + conflict detection + notebook + checkpoint + branch isolation.
    let r1 = svc.commit_overpressure(&op.token, "k1", 1850.0).unwrap();
    let r2 = svc.commit_overpressure(&op.token, "k1", 1850.0).unwrap();
    assert_eq!(r1, r2);
    assert_eq!(
        svc.commit_overpressure(&op.token, "k1", 9999.0),
        Err("idempotency_key_conflict")
    );
    assert_eq!(
        svc.commit_overpressure(&op.token, "k_bad", -1.0),
        Err("invalid_overpressure")
    );
    assert_eq!(
        svc.add_notebook_entry(&op.token, "calibrated C#4").unwrap(),
        1
    );
    assert_eq!(svc.checkpoint(&op.token, "cp1").unwrap(), "cp1");
    assert_eq!(
        svc.branch_from_checkpoint(&spec.token, "cp1", "s1-spec-branch")
            .unwrap_err(),
        "spectator_cannot_mutate"
    );
    let branched = svc
        .branch_from_checkpoint(&op.token, "cp1", "s1-branch")
        .unwrap();
    let _ = branched;
    assert!(
        svc.branch_from_checkpoint(&op.token, "missing", "s2")
            .is_err()
    );

    // Task lifecycle + cooperative cancellation + authoritative signing.
    assert_eq!(
        svc.submit_task(&op.token, "t1").unwrap(),
        TaskState::Submitted
    );
    assert_eq!(
        svc.cancel_task(&op.token, "t1").unwrap(),
        TaskState::Cancelled
    );
    assert_eq!(
        svc.task_state(&spec.token, "t1").unwrap(),
        TaskState::Cancelled
    );
    assert_eq!(
        svc.evaluate_challenge(&op.token, "t1").unwrap_err(),
        "task_already_cancelled"
    );

    assert_eq!(
        svc.submit_task(&op.token, "t2").unwrap(),
        TaskState::Submitted
    );
    let eval = svc.evaluate_challenge(&op.token, "t2").unwrap();
    assert!(eval.passed);
    assert_eq!(eval.relative_error_band, "within_tolerance");
    assert_eq!(eval.evaluation_signature.len(), 64);
    assert_eq!(
        svc.task_state(&spec.token, "t2").unwrap(),
        TaskState::Completed
    );

    // Expiring handle refuses after TTL ticks.
    svc.advance_ticks(10);
    assert_eq!(svc.task_state(&op.token, "t2"), Err("expired_play_handle"));

    // MCP 2026-07-28 stdio JSON-RPC conformance (server/discover, stateless _meta, cacheControl, initialize compat).
    let disc: Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":10,"method":"server/discover","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientInfo":{"name":"test-host","version":"1.0"}}}}"#,
    ))
    .unwrap();
    assert_eq!(disc["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    assert_eq!(disc["result"]["stateless"], true);
    let bad_meta: Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":11,"method":"tools/list","params":{"_meta":{"io.modelcontextprotocol/protocolVersion":"2024-11-05"}}}"#,
    ))
    .unwrap();
    assert_eq!(bad_meta["error"]["code"], -32602);
    let init: Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
    ))
    .unwrap();
    assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
    let tools: Value = serde_json::from_str(&handle_mcp_jsonrpc(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
    ))
    .unwrap();
    assert_eq!(tools["result"]["tools"].as_array().unwrap().len(), 27);
    assert_eq!(tools["result"]["cacheControl"]["cacheScope"], "server");
    assert!(
        handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","id":3,"method":"resources/list"}"#)
            .contains("fart://reference/rp1")
    );
    for (tool, args_json) in [
        ("reference_inspect", "{}"),
        ("model_list", "{}"),
        ("model_credibility", "{}"),
        (
            "sobol_sensitivity",
            r#"{"observable":"clock-log","samples":64,"seed":7}"#,
        ),
        ("mission_escape_earth", r#"{"variant":"vacuum-air"}"#),
        ("mission_what_if", r#"{"mission":"15kt"}"#),
        ("field_schlieren", r#"{"case":"sod-shock-tube","cells":80}"#),
        ("acoustics_array", r#"{"freq_hz":2000.0}"#),
        (
            "capability_inspect",
            r#"{"law_context":"earth.continuum.si@v0alpha1"}"#,
        ),
        ("challenge_list", "{}"),
        (
            "bench_worksheet",
            r#"{"worksheet":{"schema":"fart.worksheet/v1","title":"mcp-smoke","cells":[{"id":"b","kind":"bellows","volume_ml":100.0,"overpressure_pa":930,"area_mm2":1.0,"cd":0.62,"steps":200}]}}"#,
        ),
        ("equation_lookup", r#"{"query":"parseval"}"#),
        ("calc_convert", r#"{"value":"1","from":"atm","to":"Pa"}"#),
        ("calc_roots", r#"{"area_ratio":2.0,"gamma":1.4}"#),
        (
            "universe_eval",
            r#"{"universe":"gamow-low-c","volume_ml":100,"area_mm2":1.0}"#,
        ),
        ("propulsion_nozzle", r#"{"scenario":"shock-inside-bell"}"#),
        (
            "world_profile_eval",
            r#"{"world":"mars-jezero","volume_ml":100,"area_mm2":1.0,"cd":0.8,"overpressure_pa":930}"#,
        ),
    ] {
        let req = format!(
            r#"{{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{{"name":"{tool}","arguments":{args_json}}}}}"#
        );
        let resp = handle_mcp_jsonrpc(&req);
        assert!(resp.contains("\"result\""), "tool {tool} failed: {resp}");
        assert!(
            !resp.contains("hidden_target"),
            "leaked ground truth in {tool}"
        );
    }
    assert!(handle_mcp_jsonrpc("not-json").contains("-32700"));
    assert!(handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","id":5,"method":"nope"}"#).contains("-32601"));
    assert!(
        handle_mcp_jsonrpc(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"bad"}}"#
        )
        .contains("-32601")
    );
    assert!(handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"capability_inspect","arguments":{"law_context":"no_at_sign"}}}"#).contains("-32602"));

    // A2A 1.0 Agent Card, send, sendSubscribe, cancel, and read-only spectator.
    let card: Value = serde_json::from_str(&a2a_agent_card_json()).unwrap();
    assert_eq!(card["protocolVersion"], A2A_PROTOCOL_VERSION);
    let s1 = run_a2a_task_json("tasks/send", "G0", 930.0).unwrap();
    assert!(s1.contains("\"passed\":true"));
    let s2 = run_a2a_task_json("tasks/sendSubscribe", "G2", 95_000.0).unwrap();
    assert!(s2.contains("streamEvents"));
    let sc = run_a2a_task_json("tasks/cancel", "G0", 930.0).unwrap();
    assert!(sc.contains("cancelled"));
    let sp = run_a2a_task_json("spectator", "G0", 930.0).unwrap();
    assert!(sp.contains("spectatorView") && !sp.contains("hidden_target"));
    assert!(run_a2a_task_json("unknown", "G0", 930.0).is_err());
}
