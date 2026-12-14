//! Reproducible scientific bench integration checks.
use std::ffi::OsString;
fn run(args: &[&str]) -> (u8, String) {
    let mut output = vec![];
    let cli = args.iter().map(OsString::from).collect::<Vec<_>>();
    let status = fart_cli::run(
        &cli,
        &mut std::io::empty(),
        &mut output,
        &mut std::io::sink(),
    );
    (status, String::from_utf8(output).unwrap())
}
#[test]
fn paired_capture_is_reproducible_and_refuses_overwrite() {
    let path = std::env::temp_dir().join(format!("bench-run-{}.wav", std::process::id()));
    let args = [
        "bench",
        "100",
        "1",
        "0.8",
        "930",
        "--wav",
        path.to_str().unwrap(),
    ];
    let (status, doc) = run(&args);
    assert_eq!(status, 0);
    assert_ne!(run(&args).0, 0);
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    let row: serde_json::Value = serde_json::from_str(&doc).unwrap();
    use sha2::{Digest, Sha256};
    let hash: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    assert_eq!(row["wav_sha256"], hash);
    assert_eq!(row["spectrum_dbfs_plus_80"].as_array().unwrap().len(), 6144);
    assert!(row["mass_residual_kg"].as_f64().unwrap().abs() < 1e-15);
    assert_eq!(row["fictional_orbit"]["cases"][3]["state"], "ring");
    assert_eq!(row["fictional_orbit"]["assisted"][3]["state"], "escape");
    assert!((row["scale_j"]["moon_binding"].as_f64().unwrap() - 899.).abs() < 1.);
    assert_eq!(doc, run(&["bench", "100", "1", "0.8", "930"]).1);
}

#[test]
fn valid_range_and_help() {
    assert_eq!(run(&["bench", "--help"]), run(&["help", "bench"]));
    for bad in ["-1", "nan", "garbage", "201"] {
        assert_ne!(run(&["bench", bad, "1", "0.8", "930"]).0, 0);
    }
    assert_ne!(run(&["bench"]).0, 0);
    for args in [
        ["bench", "50", "0.5", "0.6", "350"],
        ["bench", "200", "2", "0.9", "4200"],
    ] {
        assert_eq!(run(&args).0, 0);
    }
}

#[test]
fn inverse_recovers_each_coordinate_and_replays_the_answer() {
    let solve = |fields: &[&str]| {
        let mut args = vec!["bench", "solve"];
        args.extend_from_slice(fields);
        let (status, text) = run(&args);
        assert_eq!(status, 0, "{fields:?}");
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    };
    let t = solve(&["0.15L", "0.01cm2", "0.8", "0.93kPa", "auto"]);
    let seconds = t["t99_s"].as_f64().unwrap();
    assert!((seconds - 0.078826257608).abs() < 1e-10);
    let time = format!("{seconds}s");
    for (i, expected) in [150., 1., 0.8, 930.].into_iter().enumerate() {
        let mut fields = ["150mL", "1mm2", "0.8", "930Pa", &time];
        fields[i] = "auto";
        let answer = solve(&fields);
        assert!((answer["value"].as_f64().unwrap() - expected).abs() < 1e-8);
        assert!(answer["residual_s"].as_f64().unwrap().abs() <= 1e-8);
    }
    let answer = solve(&["0.00015m3", "auto", "0.8", "930Pa", "79ms"]);
    let args = answer["replay"]
        .as_str()
        .unwrap()
        .split_whitespace()
        .skip(1)
        .collect::<Vec<_>>();
    let replay: serde_json::Value = serde_json::from_str(&run(&args).1).unwrap();
    assert!(answer["record_sha256"].is_string());
    assert_eq!(answer["record_sha256"], replay["record_sha256"]);
}

#[test]
fn solve_rejects_ambiguous_infeasible_and_invalid_inputs() {
    for args in [
        ["auto", "auto", "0.8", "930Pa", "79ms"],
        ["100mL", "1mm2", "0.8", "930Pa", "79ms"],
        ["100mL", "auto", "0.8", "930Pa", "1s"],
        ["auto", "1mm2", "NaN", "930Pa", "79ms"],
        ["100Pa", "auto", "0.8", "930Pa", "79ms"],
        ["100mL", "auto", "0.8", "930", "79ms"],
        ["100mL", "auto", "0.8", "4201Pa", "79ms"],
        ["100mL", "auto", "0.8", "930Pa", "-1ms"],
        ["100mL", "auto", "0.8", "930Pa", "1e999ms"],
    ] {
        let mut all = vec!["bench", "solve"];
        all.extend_from_slice(&args);
        assert_eq!(run(&all), (1, String::new()));
    }
    assert_eq!(run(&["bench", "solve"]).0, 1);
}

#[test]
fn forward_endpoints_survive_inverse_roundtrip() {
    for p in ["350", "4200"] {
        let row: serde_json::Value =
            serde_json::from_str(&run(&["bench", "150", "1", "0.8", p]).1).unwrap();
        let t = format!("{}s", row["t99_s"]);
        let result = run(&["bench", "solve", "150mL", "1mm2", "0.8", "auto", &t]);
        assert_eq!(result.0, 0);
        let out: serde_json::Value = serde_json::from_str(&result.1).unwrap();
        assert!((out["value"].as_f64().unwrap() - p.parse::<f64>().unwrap()).abs() < 1e-7);
    }
}

#[test]
fn solve_never_writes_files_or_interprets_expressions() {
    for text in [
        "930Pa\n",
        "930Pa;exit",
        "1+929Pa",
        &format!("{}930Pa", "0".repeat(1000)),
    ] {
        assert_eq!(
            run(&["bench", "solve", "150mL", "1mm2", "0.8", text, "auto"]),
            (1, String::new())
        );
    }
    assert_eq!(
        run(&[
            "bench", "solve", "150mL", "1mm2", "0.8", "930Pa", "auto", "--wav", "-"
        ]),
        (1, String::new())
    );
}
