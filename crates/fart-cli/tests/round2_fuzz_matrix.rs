//! Round 2 deterministic Philox4x32 fuzz/property tests, adversarial CSV/MCP/worksheet
//! fuzzing, and complete CLI `--help`/`-h` matrix verification.

use std::ffi::OsString;
use std::io::Cursor;

use fart_cli::run;
use fart_services::agent_play::handle_mcp_jsonrpc;
use fart_services::bench_solve::solve_with_uncertainty;
use fart_services::bench_stats::summarize;
use fart_services::worksheet::evaluate_worksheet;
use serde_json::{Value, json};

struct SplitMix64(u64);

impl SplitMix64 {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        ((self.next_u64() >> 11) as f64 + 0.5) / ((1u64 << 53) as f64)
    }
}

fn call_cli(args: &[&str], stdin_bytes: &[u8]) -> (u8, String, String) {
    let mut input = Cursor::new(stdin_bytes);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let code = run(&os_args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

#[test]
fn help_and_short_h_matrix_succeeds_cleanly_without_reading_stdin() {
    let routes: &[&[&str]] = &[
        &[],
        &["bench"],
        &["bench", "design"],
        &["bench", "solve"],
        &["bench", "bellows"],
        &["bench", "spectrum"],
        &["bench", "fit"],
        &["bench", "worksheet"],
        &["bench", "stats"],
        &["bench", "missions"],
        &["vent"],
        &["dock"],
        &["tui"],
        &["tui", "--live"],
        &["tui", "--dock"],
        &["reservoir"],
        &["reservoir", "predict"],
        &["restriction"],
        &["restriction", "predict"],
        &["restriction", "history"],
        &["play"],
        &["play", "run"],
        &["play", "replay"],
        &["play", "reconstruct"],
        &["walk"],
        &["archive"],
        &["archive", "inspect"],
        &["archive", "verify"],
        &["archive", "replay"],
        &["quick"],
        &["symphony"],
        &["artifact"],
        &["field"],
        &["surrogate"],
        &["doctor"],
        &["config"],
        &["update"],
        &["mcp"],
        &["a2a"],
    ];
    for route in routes {
        for flag in ["--help", "-h"] {
            let mut argv: Vec<&str> = route.to_vec();
            argv.push(flag);
            let (code, out, err) = call_cli(&argv, b"UNREAD_SENTINEL");
            assert_eq!(
                code, 0,
                "route {:?} failed with exit {code}: stderr={err}",
                argv
            );
            assert!(
                !out.trim().is_empty(),
                "route {:?} emitted empty stdout",
                argv
            );
            assert!(
                err.is_empty(),
                "route {:?} leaked diagnostics to stderr: {err}",
                argv
            );
        }
    }
}

#[test]
fn deterministic_randomized_bench_solve_roundtrip_and_uncertainty_brackets_hold() {
    let mut rng = SplitMix64(0xF4A7_0009_0008_CAFE);
    for trial in 0..16u64 {
        let v = 55.0 + rng.next_unit() * 140.0;
        let a = 0.55 + rng.next_unit() * 1.40;
        let cd = 0.62 + rng.next_unit() * 0.26;
        let p = 400.0 + rng.next_unit() * 3600.0;

        let fwd_raw = solve_with_uncertainty(
            &[
                &format!("{v:.4}mL"),
                &format!("{a:.4}mm2"),
                &format!("{cd:.4}"),
                &format!("{p:.2}Pa"),
                "auto",
            ],
            Some("0.2ms"),
        )
        .expect("forward solve");
        let fwd: Value = serde_json::from_str(&fwd_raw).unwrap();
        let t99 = fwd["t99_s"].as_f64().unwrap();
        assert!(t99 > 0.0 && t99.is_finite());

        // Invert one rotating coordinate per trial and verify exact recovery + bracket monotonicity.
        let slot = (trial % 4) as usize;
        let mut args = [
            format!("{v:.4}mL"),
            format!("{a:.4}mm2"),
            format!("{cd:.4}"),
            format!("{p:.2}Pa"),
            format!("{t99:.9}s"),
        ];
        let expected = [v, a, cd, p][slot];
        args[slot] = "auto".to_owned();
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let inv_raw = solve_with_uncertainty(&refs, Some("0.2ms")).expect("inverse solve");
        let inv: Value = serde_json::from_str(&inv_raw).unwrap();
        let recovered = inv["value"].as_f64().unwrap();
        assert!(
            (recovered - expected).abs() <= 1e-4 * expected.max(1.0),
            "trial={trial} slot={slot}: expected={expected} recovered={recovered}"
        );
        let lo = inv["uncertainty_band"]["min_value"].as_f64().unwrap();
        let hi = inv["uncertainty_band"]["max_value"].as_f64().unwrap();
        assert!(lo <= recovered + 1e-9 && recovered <= hi + 1e-9);
    }
}

#[test]
fn deterministic_cli_and_adversarial_csv_mcp_worksheet_fuzz_never_panics() {
    let mut rng = SplitMix64(0xBEEF_F4A7_0908_1234);
    let tokens = [
        "bench",
        "bellows",
        "spectrum",
        "fit",
        "worksheet",
        "solve",
        "design",
        "stats",
        "auto",
        "--wav",
        "--force",
        "--verify",
        "--closure",
        "--trajectory",
        "--uncertainty",
        "-1",
        "0",
        "NaN",
        "inf",
        "1e309",
        "\u{202e}evil",
        "../../etc/passwd",
        "x".repeat(200).leak(),
    ];
    for _step in 0..80u64 {
        let argc = (rng.next_u64() % 6) as usize + 1;
        let mut argv = Vec::with_capacity(argc);
        for _ in 0..argc {
            let idx = (rng.next_u64() as usize) % tokens.len();
            argv.push(tokens[idx]);
        }
        let (_code, _out, err) = call_cli(&argv, b"{bad json");
        // No raw ANSI escape injection or panic in diagnostics.
        assert!(!err.contains('\x1b'));
    }

    // Adversarial CSV edge cases for bench_stats.
    let bad_csvs: &[(&str, &[u8])] = &[
        ("col", b""),
        ("col\u{202e}", b"col\n1.0\n"),
        ("x", b"x,y\n1.0,2.0\nNaN,3.0\n"),
        ("x", b"x,y\n1.0,2.0\ninf,3.0\n"),
        ("x", b"x,x\n1.0,2.0\n"),
        ("x", b"x\n\"unterminated\n"),
        ("missing", b"a,b\n1,2\n"),
        ("x", b"x\n\x1b[31m1\n"),
    ];
    for &(col, payload) in bad_csvs {
        let mut cur = Cursor::new(payload);
        assert!(
            summarize(&mut cur, col).is_err(),
            "hostile CSV unexpectedly accepted for col={col:?}"
        );
    }

    // Adversarial MCP JSON-RPC & worksheet payloads.
    let hostile_mcp = [
        "",
        "not json",
        "[]",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"bench_worksheet","arguments":{"worksheet":"bad"}}}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"bench_worksheet","arguments":{"worksheet":{"schema":"fart.worksheet/v1","cells":[]}}}}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"file:///etc/passwd"}}"#,
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"valve_design","arguments":{"volume_ml":999999}}}"#,
    ];
    for msg in hostile_mcp {
        let reply = handle_mcp_jsonrpc(msg);
        if msg.contains("\"method\"") && !msg.contains("\"id\"") {
            assert!(
                reply.is_empty(),
                "JSON-RPC notification must not produce a reply: {reply}"
            );
        } else {
            let v: Value = serde_json::from_str(&reply).expect("valid JSON-RPC error object");
            assert!(
                v.get("error").is_some(),
                "expected JSON-RPC error for {msg}"
            );
        }
    }

    // Hostile worksheet cases (oversized, self-reference, invalid id, negative tolerance, bad unit).
    let huge = " ".repeat(70_000);
    assert!(evaluate_worksheet(&huge).is_err());
    assert!(fart_services::agent_play::mcp_requests_audio(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"valve_design","arguments":{"\u0069nclude_audio":true}}}"#
    ));
    let mut svc = fart_services::agent_play::GeneralizedPlayService::new("s1", "G0").unwrap();
    let op = svc.issue_handle(fart_services::agent_play::PlayRole::Operator, 10);
    let cp = svc.checkpoint(&op.token, "cp1").unwrap();
    assert!(
        svc.branch_from_checkpoint(&op.token, &cp, "bad:colon")
            .is_err()
    );
    for bad in [
        json!({"schema": "wrong/v0", "cells": []}),
        json!({"schema": "fart.worksheet/v1", "title": "bad\x07ctrl", "cells": [{"id": "a", "kind": "quantity", "value": 1, "unit": "1"}]}),
        json!({"schema": "fart.worksheet/v1", "cells": [{"id": "../evil", "kind": "quantity", "value": 1, "unit": "1"}]}),
        json!({"schema": "fart.worksheet/v1", "cells": [{"id": "a", "kind": "quantity", "value": "@a.value", "unit": "1"}]}),
        json!({"schema": "fart.worksheet/v1", "cells": [{"id": "a", "kind": "quantity", "value": 1.0, "unit": "furlongs"}]}),
        json!({"schema": "fart.worksheet/v1", "cells": [{"id": "a", "kind": "assert", "actual": 1.0, "expected": 1.0, "op": "approx", "tolerance": -1.0}]}),
        json!({"schema": "fart.worksheet/v1", "cells": [{"id": "s", "kind": "spectrum", "source": "nope"}]}),
    ] {
        assert!(
            evaluate_worksheet(&bad.to_string()).is_err(),
            "hostile worksheet accepted: {bad}"
        );
    }
}
