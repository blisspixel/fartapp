//! CLI integration tests for Wave 11: `fart enclosure` and `fart expand`.

use std::ffi::OsString;
use std::io::Cursor;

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
fn wave11_enclosure_and_expand_cli_work() {
    for topic in ["enclosure", "expand"] {
        assert_eq!(run_cli(&["help", topic]).0, 0);
        assert_eq!(run_cli(&[topic, "--help"]).0, 0);
    }

    assert!(
        run_cli(&["enclosure", "inspect", "--mode", "reference"])
            .1
            .contains("\"browser_shell\":false")
    );
    assert!(
        run_cli(&["enclosure", "inspect", "--mode", "no-occurrence"])
            .1
            .contains("\"spatial_room_active\":false")
    );
    for mode in ["broadcast", "freestyle", "campaign"] {
        let (c, out, _) = run_cli(&["enclosure", "inspect", "--mode", mode]);
        assert_eq!(c, 0, "enclosure mode {mode} failed");
        assert!(out.contains("\"native_only_narrative_truth\":false"));
    }

    assert!(
        run_cli(&[
            "enclosure",
            "automate",
            "--mode",
            "tiled-chamber",
            "--automate"
        ])
        .1
        .contains("\"automation_indicator_visible\":true")
    );

    assert!(
        run_cli(&["expand", "bubble", "--radius-mm", "2.0"])
            .1
            .contains("minnaert_frequency_hz")
    );
    assert!(
        run_cli(&[
            "expand",
            "chemistry",
            "--odor-ppm",
            "0.0",
            "--hazard-ppm",
            "75.0"
        ])
        .1
        .contains("\"hazard_flagged\":true")
    );
    assert!(
        run_cli(&["expand", "pack", "cosmological", "--scale", "1.0"])
            .1
            .contains("COSMOLOGICAL INITIAL DATA")
    );
    assert!(
        run_cli(&["expand", "consortium"])
            .1
            .contains("\"dropout_recovered\":true")
    );
    assert!(
        run_cli(&["expand", "apocalypse", "planetary", "--energy-j", "1e33"])
            .1
            .contains("exceeds_gravitational_binding_energy_budget")
    );

    for bad in [
        vec!["enclosure", "bad"],
        vec!["enclosure", "inspect", "--mode", "electron"],
        vec!["enclosure", "inspect", "--bad"],
        vec!["expand", "bad"],
        vec!["expand", "chemistry", "--bad"],
        vec!["expand", "pack", "unknown"],
        vec!["expand", "apocalypse", "unknown"],
    ] {
        assert_ne!(run_cli(&bad).0, 0, "expected failure for {bad:?}");
    }
}
