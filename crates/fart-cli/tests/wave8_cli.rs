//! CLI integration tests for Wave 8: `fart artifact` and `fart card`.

use std::ffi::OsString;
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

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
fn wave8_artifact_and_card_cli_routes_work() {
    for topic in ["artifact", "card"] {
        assert_eq!(run_cli(&["help", topic]).0, 0);
        assert_eq!(run_cli(&[topic, "--help"]).0, 0);
    }

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave8-cli-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let svg_p = dir.join("plume.svg").to_string_lossy().into_owned();
    let glb_p = dir.join("flake.glb").to_string_lossy().into_owned();
    let card_p = dir.join("card.svg").to_string_lossy().into_owned();

    let (c1, o1, _) = run_cli(&[
        "artifact",
        "plumeprint",
        "--preset",
        "reference",
        "--format",
        "text",
        "--output",
        &svg_p,
    ]);
    assert_eq!(c1, 0);
    assert!(o1.contains('O'));
    assert_eq!(run_cli(&["artifact", "plumeprint", "--format", "svg"]).0, 0);
    assert_eq!(
        run_cli(&["artifact", "plumeprint", "--format", "json"]).0,
        0
    );

    let (c2, o2, _) = run_cli(&[
        "artifact", "grow", "--preset", "big-butt", "--flat", "--format", "glb", "--output", &glb_p,
    ]);
    assert_eq!(c2, 0);
    assert!(o2.contains("\"verified\":true"));
    assert_eq!(run_cli(&["artifact", "verify", "--format", "stl"]).0, 0);
    assert_eq!(run_cli(&["artifact", "verify", "--format", "svg"]).0, 0);
    assert_eq!(run_cli(&["artifact", "verify", "--format", "glb"]).0, 0);

    let (c3, o3, _) = run_cli(&[
        "artifact",
        "compare",
        "--preset",
        "reference",
        "--other",
        "small-butt",
    ]);
    assert_eq!(c3, 0);
    assert!(o3.contains("volume_ratio_b_over_a"));

    let (c4, o4, _) = run_cli(&[
        "card",
        "witness",
        "--preset",
        "reference",
        "--format",
        "json",
        "--output",
        &card_p,
    ]);
    assert_eq!(c4, 0);
    assert!(o4.contains("\"privacy_lint_passed\":true"));
    assert_eq!(run_cli(&["card", "ledger", "--format", "svg"]).0, 0);
    assert_eq!(run_cli(&["card", "postcard", "--format", "text"]).0, 0);

    for bad in [
        vec!["artifact", "bad"],
        vec!["artifact", "plumeprint", "--preset", "bad"],
        vec!["artifact", "plumeprint", "--format", "bad"],
        vec!["artifact", "grow", "--format", "bad"],
        vec!["artifact", "compare", "--other", "bad"],
        vec!["artifact", "grow", "--bad"],
        vec!["card", "bad"],
        vec!["card", "witness", "--preset", "bad"],
        vec!["card", "witness", "--format", "bad"],
        vec!["card", "witness", "--bad"],
    ] {
        assert_ne!(run_cli(&bad).0, 0, "expected failure for {bad:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
