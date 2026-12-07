//! CLI integration tests for Wave 6: `broadcast`, `chill`, `freestyle`,
//! `ensemble`, `translate`, and `model compare`.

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
fn wave6_broadcast_chill_freestyle_ensemble_translate_and_model_compare_cli() {
    for topic in ["broadcast", "chill", "freestyle", "ensemble", "translate"] {
        let (c, o, _) = run_cli(&["help", topic]);
        assert_eq!(c, 0, "help {topic}");
        assert!(!o.is_empty());
        let (c2, _, _) = run_cli(&[topic, "--help"]);
        assert_eq!(c2, 0, "{topic} --help");
    }

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave6-cli-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let show = dir.join("ep.fartshow");
    let show_s = show.to_string_lossy().into_owned();

    let (cb, ob, _) = run_cli(&[
        "broadcast",
        "--seed",
        "1001",
        "--enactment",
        "1",
        "--locale",
        "fr",
        "--output",
        &show_s,
        "--format=json",
    ]);
    assert_eq!(cb, 0);
    assert!(ob.contains("fart.show/v1"));
    assert!(show.is_file());

    let (cb_txt, _, _) = run_cli(&[
        "broadcast",
        "--seed",
        &"0".repeat(64),
        "--locale",
        "ar",
        "--output",
        &show_s,
        "--force",
        "--format",
        "text",
    ]);
    assert_eq!(cb_txt, 0);

    let (cc, oc, _) = run_cli(&[
        "chill",
        "--seed",
        "4004",
        "--count",
        "2",
        "--locale",
        "ja",
        "--format=json",
    ]);
    assert_eq!(cc, 0);
    assert!(oc.contains("\"scoreless\":true"));
    let (cc_t, _, _) = run_cli(&["chill", "--format", "text"]);
    assert_eq!(cc_t, 0);

    let (cf, of, _) = run_cli(&["freestyle", "--challenge", "wind-tunnel", "--format=json"]);
    assert_eq!(cf, 0);
    assert!(of.contains("\"challenge_passed\":true"));
    let (cf2, _, _) = run_cli(&[
        "freestyle",
        "--sweep",
        "area",
        "--steps",
        "3",
        "--format",
        "text",
    ]);
    assert_eq!(cf2, 0);

    let (ce, oe, _) = run_cli(&[
        "ensemble",
        "run",
        "--class",
        "multi-model",
        "--members",
        "3",
        "--seed",
        "9001",
        "--disjoint",
        "--format=json",
    ]);
    assert_eq!(ce, 0);
    assert!(oe.contains("no_shared_observable"));
    let (ce_t, _, _) = run_cli(&[
        "ensemble",
        "inspect",
        "--class",
        "numerical",
        "--format",
        "text",
    ]);
    assert_eq!(ce_t, 0);

    let (ct, ot, _) = run_cli(&["translate", "--mode", "council"]);
    assert_eq!(ct, 0);
    assert!(ot.contains("pareto_frontier"));

    let (cm, om, _) = run_cli(&[
        "model",
        "compare",
        "continuum.rigid-calorically-perfect-ideal-mixture",
        "continuum.quasi-steady-coupled-blowdown",
    ]);
    assert_eq!(cm, 0);
    assert!(om.contains("fart.model-compare/v1"));

    // Usage / invalid option refusals.
    for bad in [
        vec!["broadcast", "--seed", "bad"],
        vec!["broadcast", "--locale", "xx"],
        vec!["broadcast", "--bad"],
        vec!["chill", "--seed", "bad"],
        vec!["chill", "--count", "99"],
        vec!["chill", "--bad"],
        vec!["freestyle", "--sweep", "bad"],
        vec!["freestyle", "--bad"],
        vec!["ensemble", "badop"],
        vec!["ensemble", "run", "--class", "bad"],
        vec!["ensemble", "run", "--seed", "bad"],
        vec!["ensemble", "run", "--bad"],
        vec!["translate", "--mode", "bad"],
        vec!["translate", "--bad"],
        vec!["model", "compare", "nope", "also-nope"],
    ] {
        let (code, _, _) = run_cli(&bad);
        assert_ne!(code, 0, "expected failure for {bad:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
