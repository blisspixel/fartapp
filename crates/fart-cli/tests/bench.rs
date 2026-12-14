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
