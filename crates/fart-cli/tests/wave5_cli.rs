//! CLI integration tests for Wave 5 `fart quick`.

use std::ffi::OsString;
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = fart_cli::run(&os, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn quick_cli_supports_presets_no_joke_isolation_vacuum_wav_and_refusals() {
    let (code, out, _) = run_cli(&["help", "quick"]);
    assert_eq!(code, 0);
    assert!(out.contains("ref:rp1:v1"));

    let (code, out, _) = run_cli(&["quick", "--help"]);
    assert_eq!(code, 0);
    assert!(out.contains("ITU-T H.872"));

    let (c1, j1, _) = run_cli(&[
        "quick",
        "--preset",
        "big-butt",
        "--sample-rate",
        "16000",
        "--distance",
        "1.5",
        "--format",
        "json",
    ]);
    assert_eq!(c1, 0);
    let (c2, j2, _) = run_cli(&[
        "quick",
        "--preset",
        "big-butt",
        "--sample-rate",
        "16000",
        "--distance",
        "1.5",
        "--no-joke",
        "--format=json",
    ]);
    assert_eq!(c2, 0);
    let v1: Value = serde_json::from_str(&j1).unwrap();
    let v2: Value = serde_json::from_str(&j2).unwrap();
    assert_eq!(v1["physics_audio_digest"], v2["physics_audio_digest"]);
    assert_eq!(v1["wav_sha256"], v2["wav_sha256"]);
    assert!(v1["humor"]["caption"].is_string());
    assert!(v2["humor"]["caption"].is_null());

    // Vacuum silence & diagnostic mode + text output.
    let (cv, tv, _) = run_cli(&[
        "quick",
        "--vacuum",
        "--mode",
        "diagnostic",
        "--sample-rate",
        "16000",
        "--format=text",
    ]);
    assert_eq!(cv, 0);
    assert!(tv.contains("vacuum silence"));

    // Atomic WAV write + no-clobber + --force.
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave5-cli-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("quick.wav");
    let wav_s = wav.to_string_lossy().into_owned();

    let (cw1, _, _) = run_cli(&[
        "quick",
        "--intensity",
        "5",
        "--mode",
        "physical",
        "--sample-rate",
        "16000",
        "--wav",
        &wav_s,
    ]);
    assert_eq!(cw1, 0);
    assert!(wav.is_file());

    let (cw_dup, _, err_dup) = run_cli(&["quick", "--sample-rate", "16000", "--wav", &wav_s]);
    assert_ne!(cw_dup, 0);
    assert!(err_dup.contains("already exists"));

    let (cw_force, _, _) = run_cli(&[
        "quick",
        "--preset",
        "small-butt",
        "--sample-rate",
        "16000",
        "--wav",
        &wav_s,
        "--force",
    ]);
    assert_eq!(cw_force, 0);

    // Invalid option refusals.
    for bad in [
        vec!["quick", "--preset", "invalid"],
        vec!["quick", "--mode", "bogus"],
        vec!["quick", "--sample-rate", "100"],
        vec!["quick", "--distance", "-1"],
        vec!["quick", "--wav"],
        vec!["quick", "--format", "xml"],
        vec!["quick", "--unknown"],
    ] {
        let (cb, _, _) = run_cli(&bad);
        assert_ne!(cb, 0, "expected failure for {bad:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
