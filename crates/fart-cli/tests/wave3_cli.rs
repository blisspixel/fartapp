//! End-to-end CLI tests for Wave 3 native commands: walk, reference, ask,
//! model, and capability.

use std::ffi::OsString;
use std::io::Cursor;

use fart_cli::run;

fn invoke(args: &[&str], stdin_bytes: &[u8]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(stdin_bytes);
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = run(&os_args, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

#[test]
fn wave3_walk_reference_ask_model_capability_cli_routes() {
    // Help topics
    for topic in ["walk", "reference", "ask", "model", "capability"] {
        let (code, out, err) = invoke(&["help", topic], b"");
        assert_eq!(code, 0, "help {topic}: {err}");
        assert!(!out.is_empty() && err.is_empty());
        let (code2, out2, _) = invoke(&[topic, "--help"], b"");
        assert_eq!(code2, 0);
        assert_eq!(out, out2);
    }

    // walk simulate + refine in text, json, jsonl, csv
    let fixture = "../../testdata/walk/ordinary-low-pressure.json";
    for fmt in ["text", "json", "jsonl", "csv"] {
        let (code, out, err) = invoke(&["walk", "simulate", fixture, "--format", fmt], b"");
        assert_eq!(code, 0, "simulate {fmt}: {err}");
        assert!(!out.is_empty() && err.is_empty());
    }
    let (code, out, err) = invoke(
        &[
            "walk",
            "refine",
            fixture,
            "--relative-tolerance=1e-8",
            "--max-evaluations=100000",
            "--format=json",
        ],
        b"",
    );
    assert_eq!(code, 0, "refine json: {err}");
    let val: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(val["status"], "predicted");
    assert_eq!(val["accuracy"]["discharge_complete"], true);

    // walk stdin + refusal paths
    let bytes = std::fs::read(fixture).unwrap();
    let (code, _, _) = invoke(&["walk", "simulate", "-", "--format=json"], &bytes);
    assert_eq!(code, 0);
    let (code, _, err) = invoke(&["walk", "simulate", "does-not-exist.json"], b"");
    assert_eq!(code, 1);
    assert!(err.contains("not found"));
    let (code, _, _) = invoke(&["walk", "badop"], b"");
    assert_eq!(code, 1);
    let (code, _, _) = invoke(&["walk", "simulate", fixture, "--format=xml"], b"");
    assert_eq!(code, 1);
    let (code, _, _) = invoke(
        &["walk", "refine", fixture, "--relative-tolerance=1e-20"],
        b"",
    );
    assert_eq!(code, 1);

    // reference inspect
    let (code, out, err) = invoke(&["reference", "inspect", "--format=json"], b"");
    assert_eq!(code, 0, "{err}");
    let rp1: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(rp1["profile_id"], "ref:rp1:v1");
    let (code, out, _) = invoke(&["reference", "inspect"], b"");
    assert_eq!(code, 0);
    assert!(out.contains("ref:rp1:v1"));
    let (code, _, _) = invoke(&["reference", "bad"], b"");
    assert_eq!(code, 1);

    // ask --dry-run
    let (code, out, err) = invoke(
        &["ask", "--dry-run", "simulate", "adiabatic", "reservoir"],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    let receipt: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(receipt["dry_run"], true);
    assert_eq!(receipt["executed"], false);
    assert_eq!(receipt["proposed_family"], "reservoir");
    let (code, _, _) = invoke(&["ask", "no-dry-run"], b"");
    assert_eq!(code, 1);

    // model list & inspect
    let (code, out, err) = invoke(&["model", "list"], b"");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("continuum.quasi-steady-coupled-blowdown"));
    let (code, out, _) = invoke(
        &[
            "model",
            "inspect",
            "continuum.quasi-steady-coupled-blowdown",
        ],
        b"",
    );
    assert_eq!(code, 0);
    assert!(out.contains("rust-blowdown/v0alpha1"));
    let (code, _, _) = invoke(&["model", "inspect", "missing"], b"");
    assert_eq!(code, 1);

    // capability inspect
    let (code, out, err) = invoke(
        &["capability", "inspect", "earth.continuum.si@v0alpha1"],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"earth_defaults_injected\":false"));
    let (code, _, _) = invoke(&["capability", "inspect", "missing-version"], b"");
    assert_eq!(code, 1);
}
