//! Wave 4 CLI integration tests: moving-boundary bellows, Parseval-verified spectrum,
//! inverse solve uncertainty intervals, four-clock Cholesky/QR/SVD identifiability fit,
//! declarative reproducible scientific worksheets, live cancellable bench, and TUI `set`.

use std::ffi::OsString;
use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};

use fart_cli::run;
use fart_services::agent_play::handle_mcp_jsonrpc;
use fart_services::bench::{BenchRequest, capture_cancellable};
use serde_json::{Value, json};

fn call(args: &[&str], stdin_bytes: &[u8]) -> (u8, String, String) {
    let mut input = Cursor::new(stdin_bytes);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let trimmed = args.strip_prefix(&["fart"]).unwrap_or(args);
    let os_args: Vec<OsString> = trimmed.iter().map(OsString::from).collect();
    let code = run(&os_args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn cli_bench_bellows_and_spectrum_and_solve_uncertainty_work() {
    // 1. Moving-boundary isothermal squeeze with coarse-vs-fine refinement verification.
    let (code, out, err) = call(
        &[
            "fart",
            "bench",
            "bellows",
            "200",
            "100",
            "0.08",
            "1.0",
            "0.8",
            "930",
            "--closure",
            "isothermal",
            "--trajectory",
            "cosine",
            "--max-duration",
            "2.0",
            "--steps",
            "2000",
            "--verify",
        ],
        b"",
    );
    assert_eq!(code, 0, "stderr={err}");
    let bel: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(bel["schema"], "fart.bench.bellows/v1");
    assert_eq!(bel["equalized"], true);
    assert!(bel["boundary_work_j"].as_f64().unwrap() < 0.0);
    assert!(bel["refinement"]["emitted_mass_diff_kg"].as_f64().unwrap() < 1e-7);

    // 2. Parseval-verified spectrum directly from bench parameters AND from WAV file.
    let (code, out, err) = call(
        &["fart", "bench", "spectrum", "100", "1", "0.8", "930"],
        b"",
    );
    assert_eq!(code, 0, "stderr={err}");
    let spec: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(spec["schema"], "fart.bench.spectrum/v1");
    assert!(spec["parseval_relative_error"].as_f64().unwrap() < 1e-11);
    assert!(spec["true_peak_4x_dbfs"].as_f64().unwrap() <= -1.0 + 1e-6);

    let tmp_wav = std::env::temp_dir().join(format!("fart-wave4-spec-{}.wav", std::process::id()));
    let (code, _out, err) = call(
        &[
            "fart",
            "bench",
            "100",
            "1",
            "0.8",
            "930",
            "--wav",
            tmp_wav.to_str().unwrap(),
            "--force",
        ],
        b"",
    );
    assert_eq!(code, 0, "stderr={err}");
    let (code, out_wav, err) = call(
        &[
            "fart",
            "bench",
            "spectrum",
            "--wav",
            tmp_wav.to_str().unwrap(),
        ],
        b"",
    );
    let _ = std::fs::remove_file(&tmp_wav);
    assert_eq!(code, 0, "stderr={err}");
    let spec_wav: Value = serde_json::from_str(&out_wav).unwrap();
    assert_eq!(spec["wav_sha256"], spec_wav["wav_sha256"]);
    assert_eq!(
        spec["interpolated_peak_hz"],
        spec_wav["interpolated_peak_hz"]
    );

    // 3. Inverse solve with --uncertainty band + gauge-vs-absolute helpful refusal.
    let (code, out, err) = call(
        &[
            "fart",
            "bench",
            "solve",
            "150mL",
            "auto",
            "0.8",
            "930Pa",
            "79ms",
            "--uncertainty",
            "0.5ms",
        ],
        b"",
    );
    assert_eq!(code, 0, "stderr={err}");
    let sol: Value = serde_json::from_str(&out).unwrap();
    let val = sol["value"].as_f64().unwrap();
    let lo = sol["uncertainty_band"]["min_value"].as_f64().unwrap();
    let hi = sol["uncertainty_band"]["max_value"].as_f64().unwrap();
    assert!(lo < val && val < hi);

    let (code, _out, err) = call(
        &[
            "fart", "bench", "solve", "150mL", "auto", "0.8", "102255Pa", "79ms",
        ],
        b"",
    );
    assert_ne!(code, 0);
    assert!(err.contains("gauge pressure above 101325 Pa"));
}

#[test]
fn cli_bench_fit_and_worksheet_and_mcp_and_cancellable_live_bench_work() {
    // 1. Four-clock identifiability fit over stdin.
    let (code, bench_out, _) = call(&["fart", "bench", "100", "1", "0.8", "930"], b"");
    assert_eq!(code, 0);
    let b1: Value = serde_json::from_str(&bench_out).unwrap();
    let t1 = b1["t99_s"].as_f64().unwrap();

    let (code, bench_out2, _) = call(&["fart", "bench", "150", "1.2", "0.8", "2000"], b"");
    assert_eq!(code, 0);
    let b2: Value = serde_json::from_str(&bench_out2).unwrap();
    let t2 = b2["t99_s"].as_f64().unwrap();

    let fit_req = json!({
        "observations": [
            {"volume_ml": 100.0, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0, "observed_t99_s": t1 / 1.05, "sigma_t99_s": t1 * 0.005},
            {"volume_ml": 150.0, "area_mm2": 1.2, "cd": 0.8, "overpressure_pa": 2000.0, "observed_t99_s": t2 / 1.05, "sigma_t99_s": t2 * 0.005}
        ],
        "rel_input_sigma": [0.01, 0.02, 0.05, 0.01],
        "contrast_vector": [1.0, -1.0]
    });
    let (code, fit_out, err) = call(&["fart", "bench", "fit"], fit_req.to_string().as_bytes());
    assert_eq!(code, 0, "stderr={err}");
    let fit: Value = serde_json::from_str(&fit_out).unwrap();
    assert_eq!(fit["schema"], "fart.bench.fit/v1");
    assert_eq!(fit["flat_conductance_manifold_detected"], true);
    assert!((fit["fitted_conductance_multiplier"].as_f64().unwrap() - 1.05).abs() < 1e-3);

    // 2. Scientific worksheet via CLI (pass -> exit 0, failed assert -> exit 1) & MCP.
    let sheet = json!({
        "schema": "fart.worksheet/v1",
        "title": "CLI + MCP Verification Sheet",
        "cells": [
            {"id": "v", "kind": "quantity", "value": 100.0, "unit": "mL"},
            {"id": "run", "kind": "bench", "volume_ml": "@v.value", "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0},
            {"id": "spec", "kind": "spectrum", "source": "run"},
            {"id": "ok_check", "kind": "assert", "actual": "@spec.parseval_relative_error", "op": "lt", "expected": 1e-10}
        ]
    });
    let (code, ws_out, err) = call(
        &["fart", "bench", "worksheet"],
        sheet.to_string().as_bytes(),
    );
    assert_eq!(code, 0, "stderr={err}");
    let ws: Value = serde_json::from_str(&ws_out).unwrap();
    assert_eq!(ws["all_assertions_passed"], true);

    // Failed assertion returns exit 1 while still outputting full JSON report.
    let fail_sheet = json!({
        "schema": "fart.worksheet/v1",
        "cells": [
            {"id": "x", "kind": "quantity", "value": 10.0, "unit": "mL"},
            {"id": "bad", "kind": "assert", "actual": "@x.value", "op": "gt", "expected": 20.0}
        ]
    });
    let (code, fail_out, _) = call(
        &["fart", "bench", "worksheet"],
        fail_sheet.to_string().as_bytes(),
    );
    assert_eq!(code, 1);
    let fail_ws: Value = serde_json::from_str(&fail_out).unwrap();
    assert_eq!(fail_ws["all_assertions_passed"], false);

    // MCP bench_worksheet tool call matches CLI SHA-256 identically.
    let mcp_req = json!({
        "jsonrpc": "2.0",
        "id": 99,
        "method": "tools/call",
        "params": {
            "name": "bench_worksheet",
            "arguments": {"worksheet": sheet}
        }
    });
    let mcp_raw = handle_mcp_jsonrpc(&mcp_req.to_string());
    let mcp_val: Value = serde_json::from_str(&mcp_raw).unwrap();
    let mcp_text = mcp_val["result"]["content"][0]["text"].as_str().unwrap();
    let mcp_ws: Value = serde_json::from_str(mcp_text).unwrap();
    assert_eq!(mcp_ws["worksheet_sha256"], ws["worksheet_sha256"]);

    // 3. Cancellable live-bench contract respects AtomicBool cancellation cleanly.
    let req = BenchRequest {
        run_id: 42,
        volume_ml: 112.5,
        area_mm2: 1.15,
        cd: 0.78,
        overpressure_pa: 1350.0,
    };
    let cancel = AtomicBool::new(true);
    assert_eq!(
        capture_cancellable(&req, Some(&cancel)).err().as_deref(),
        Some("cancelled")
    );
    cancel.store(false, Ordering::Release);
    let cap = capture_cancellable(&req, Some(&cancel)).expect("uncancelled live bench");
    let cap_val: Value = serde_json::from_str(&cap.report).unwrap();
    assert_eq!(cap_val["run_id"], 42);

    // 4. TUI live off-grid `set` command solves continuous bench coordinates.
    let mut out_tui = Vec::new();
    fart_tui::bench::session(
        &mut &b"set 112.5 1.15 0.78 1350\nset 999 1 0.8 930\nq\n"[..],
        &mut out_tui,
        false,
        false,
        false,
    )
    .unwrap();
    let rendered = String::from_utf8(out_tui).unwrap();
    assert!(rendered.contains("CUSTOM #1"));
    assert!(rendered.contains("fart bench 112.5 1.15 0.78 1350"));
    assert!(rendered.contains("Out of bounds"));
}
