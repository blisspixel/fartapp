//! CLI & MCP integration tests for Wave 16 / Wave C2:
//! - `#107`: `fart expand pack rarefied` (slip flow, Clausing effusion, TPMC, MEMS/cryo)
//! - `#108`: `fart expand pack strong-gravity` & `stellar --parker`
//! - `#109`: `fart forensic` (`--no-joke` physics_sha256 invariance, CSV/JSON atomic exports)
//! - `#116/#118`: `fart field benchmark` true full-profile L1 & axisymmetric metrics
//! - MCP tools: `expand_rarefied`, `expand_strong_gravity`

use std::ffi::OsString;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use fart_services::agent_play::handle_mcp_jsonrpc;
use serde_json::{Value, json};

fn run_cli(args: &[&str], stdin_data: &str) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(stdin_data.as_bytes().to_vec());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = fart_cli::run(&os, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn temp_path(stem: &str, ext: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fartapp-wave16-{}-{}-{}.{}",
        std::process::id(),
        stem,
        id,
        ext
    ))
}

#[test]
fn expand_rarefied_strong_gravity_and_parker_cli_and_mcp_work() {
    for topic in ["forensic", "expand"] {
        assert_eq!(run_cli(&["help", topic], "").0, 0);
        assert_eq!(run_cli(&[topic, "--help"], "").0, 0);
    }

    // 1. Rarefied slip-flow, free-molecular Clausing + TPMC, presets, and transitional refusal.
    let (cs, out_slip, _) = run_cli(&["expand", "pack", "rarefied", "--kn", "0.03"], "");
    assert_eq!(cs, 0);
    let vs: Value = serde_json::from_str(&out_slip).unwrap();
    assert_eq!(vs["mode"], "slip-flow");
    assert!(vs["maxwell_slip_multiplier"].as_f64().unwrap() > 1.05);

    let (cf, out_fm, _) = run_cli(
        &[
            "expand",
            "pack",
            "rarefied",
            "--kn",
            "25",
            "--length-over-radius",
            "5",
            "--tpmc",
            "--seed",
            "99",
        ],
        "",
    );
    assert_eq!(cf, 0);
    let vf: Value = serde_json::from_str(&out_fm).unwrap();
    assert_eq!(vf["mode"], "free-molecular");
    assert!(vf["tpmc"]["transmission_prob"].as_f64().unwrap() > 0.25);

    let (cp, out_cryo, _) = run_cli(
        &[
            "expand",
            "pack",
            "rarefied",
            "--preset",
            "cryo-he-lhc-beamline",
        ],
        "",
    );
    assert_eq!(cp, 0);
    assert!(out_cryo.contains("\"classical_blowdown_allowed\":false"));

    // Transitional Kn = 0.5 refused cleanly.
    assert_ne!(
        run_cli(&["expand", "pack", "rarefied", "--kn", "0.5"], "").0,
        0
    );

    // 2. Strong gravity (static observer + horizon refusal + tidal 10 Msun refusal) & Parker wind.
    let (cg, out_grav, _) = run_cli(
        &[
            "expand",
            "pack",
            "strong-gravity",
            "--mass-solar",
            "4.3e6",
            "--r-over-rs",
            "10",
            "--source-length-m",
            "0.1",
            "--local-freq-hz",
            "200",
            "--local-duration-s",
            "0.5",
        ],
        "",
    );
    assert_eq!(cg, 0);
    let vg: Value = serde_json::from_str(&out_grav).unwrap();
    assert_eq!(vg["status"], "static-observer-valid");
    assert!((vg["redshift_alpha"].as_f64().unwrap() - 0.9_f64.sqrt()).abs() < 1e-10);
    assert_ne!(vg["local_audio_sha256"], vg["distant_audio_sha256"]);

    let (ct, out_tidal, _) = run_cli(
        &[
            "expand",
            "pack",
            "strong-gravity",
            "--mass-solar",
            "10",
            "--r-over-rs",
            "2",
        ],
        "",
    );
    assert_eq!(ct, 0);
    assert!(out_tidal.contains("refused-tidal-disruption"));

    // Horizon refused.
    assert_ne!(
        run_cli(
            &["expand", "pack", "strong-gravity", "--r-over-rs", "1.0"],
            ""
        )
        .0,
        0
    );

    let (cw, out_wind, _) = run_cli(
        &[
            "expand",
            "pack",
            "stellar",
            "--parker",
            "--mass-solar",
            "1.0",
            "--temp-k",
            "1.5e6",
            "--mu",
            "0.6",
        ],
        "",
    );
    assert_eq!(cw, 0);
    let vw: Value = serde_json::from_str(&out_wind).unwrap();
    assert!(vw["max_residual"].as_f64().unwrap() < 1e-10);

    // 3. Field benchmark #118 metrics via CLI.
    let (fb_c, fb_out, _) = run_cli(
        &[
            "field",
            "benchmark",
            "--name",
            "axisymmetric-puff",
            "--flux",
            "hllc",
        ],
        "",
    );
    assert_eq!(fb_c, 0);
    let vfb: Value = serde_json::from_str(&fb_out).unwrap();
    assert_eq!(vfb["error_metric_kind"], "grid-refinement-l1-density");
    assert!(vfb["peak_overpressure"].as_f64().unwrap() > 0.0);

    // 4. MCP expand_rarefied & expand_strong_gravity.
    for req in [
        json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"expand_rarefied","arguments":{"kn":20.0,"length_over_radius":1.0,"run_tpmc":true,"seed":7}}}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"expand_rarefied","arguments":{"preset":"mems-micro-orifice"}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"expand_strong_gravity","arguments":{"mass_solar":4.3e6,"r_over_rs":5.0}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"expand_strong_gravity","arguments":{"parker":true,"mass_solar":1.0,"temperature_k":1.5e6,"mu":0.6}}}),
    ] {
        let resp: Value = serde_json::from_str(&handle_mcp_jsonrpc(&req.to_string())).unwrap();
        assert!(resp.get("result").is_some(), "unexpected error: {resp}");
    }
    assert!(
        handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"expand_rarefied","arguments":{"bogus":1}}}"#)
            .contains("\"error\"")
    );
    assert!(
        handle_mcp_jsonrpc(r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"expand_strong_gravity","arguments":{"bogus":1}}}"#)
            .contains("\"error\"")
    );
}

#[test]
fn forensic_cli_enforces_no_joke_invariance_no_clobber_exports_and_error_guards() {
    let wav = temp_path("ref-puff", "wav");
    let csv_out = temp_path("f0-contour", "csv");
    let json_out = temp_path("case-file", "json");

    assert_eq!(
        run_cli(
            &[
                "quick",
                "--preset",
                "reference",
                "--wav",
                wav.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );

    let (c_joke, j_joke, e_joke) = run_cli(
        &[
            "forensic",
            wav.to_str().unwrap(),
            "--format",
            "json",
            "--seed",
            "123",
            "--candidates",
            "12",
            "--csv",
            csv_out.to_str().unwrap(),
            "--json-out",
            json_out.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(c_joke, 0, "stderr={e_joke}");
    let vj: Value = serde_json::from_str(&j_joke).unwrap();
    assert_eq!(vj["schema"], "fart.forensic-case/v1");
    assert!(!vj["case_file_prose"].is_null());
    assert!(csv_out.exists() && json_out.exists());

    // --no-joke strips detective prose while keeping physics_sha256 bit-identical.
    let (c_dry, j_dry, _) = run_cli(
        &[
            "forensic",
            wav.to_str().unwrap(),
            "--format",
            "json",
            "--seed",
            "123",
            "--candidates",
            "12",
            "--no-joke",
        ],
        "",
    );
    assert_eq!(c_dry, 0);
    let vd: Value = serde_json::from_str(&j_dry).unwrap();
    assert!(vd["case_file_prose"].is_null());
    assert_eq!(vj["physics_sha256"], vd["physics_sha256"]);

    // Text and screen-reader formats.
    assert!(
        run_cli(
            &["forensic", wav.to_str().unwrap(), "--candidates", "10"],
            ""
        )
        .1
        .contains("WATSON")
    );
    assert!(
        run_cli(
            &[
                "forensic",
                wav.to_str().unwrap(),
                "--candidates",
                "10",
                "--no-joke"
            ],
            ""
        )
        .1
        .contains("FORENSIC AUDIO INFERENCE REPORT")
    );
    assert!(
        run_cli(
            &[
                "forensic",
                wav.to_str().unwrap(),
                "--candidates",
                "10",
                "--format",
                "sr"
            ],
            ""
        )
        .1
        .contains("Forensic audio report.")
    );

    // Atomic no-clobber refuses overwrite without --force, succeeds with --force.
    assert_ne!(
        run_cli(
            &[
                "forensic",
                wav.to_str().unwrap(),
                "--candidates",
                "8",
                "--csv",
                csv_out.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "forensic",
                wav.to_str().unwrap(),
                "--candidates",
                "8",
                "--csv",
                csv_out.to_str().unwrap(),
                "--force"
            ],
            ""
        )
        .0,
        0
    );

    // Bad flags / missing file coverage.
    assert_eq!(run_cli(&["forensic"], "").0, 0);
    for bad in [
        &["forensic", "missing-file-xyz.wav"][..],
        &["forensic", wav.to_str().unwrap(), "--format", "xml"],
        &["forensic", wav.to_str().unwrap(), "--seed", "abc"],
        &["forensic", wav.to_str().unwrap(), "--candidates", "abc"],
        &["forensic", wav.to_str().unwrap(), "--csv"],
        &["forensic", wav.to_str().unwrap(), "--json-out"],
        &["forensic", wav.to_str().unwrap(), "--bogus"],
        &["forensic", wav.to_str().unwrap(), "second.wav"],
        &["expand", "pack"],
        &["expand", "pack", "rarefied", "--kn", "abc"],
        &["expand", "pack", "rarefied", "--length-over-radius", "abc"],
        &["expand", "pack", "rarefied", "--seed", "abc"],
        &["expand", "pack", "rarefied", "--preset"],
        &["expand", "pack", "rarefied", "--bogus"],
        &["expand", "pack", "strong-gravity", "--mass-solar", "abc"],
        &["expand", "pack", "strong-gravity", "--r-over-rs", "abc"],
        &[
            "expand",
            "pack",
            "strong-gravity",
            "--source-length-m",
            "abc",
        ],
        &["expand", "pack", "strong-gravity", "--local-freq-hz", "abc"],
        &[
            "expand",
            "pack",
            "strong-gravity",
            "--local-duration-s",
            "abc",
        ],
        &["expand", "pack", "strong-gravity", "--bogus"],
        &[
            "expand",
            "pack",
            "stellar",
            "--parker",
            "--mass-solar",
            "abc",
        ],
        &["expand", "pack", "stellar", "--parker", "--temp-k", "abc"],
        &["expand", "pack", "stellar", "--parker", "--mu", "abc"],
        &["expand", "pack", "stellar", "--parker", "--bogus"],
    ] {
        assert_ne!(run_cli(bad, "").0, 0, "expected error for {bad:?}");
    }

    for p in [&wav, &csv_out, &json_out] {
        let _ = std::fs::remove_file(p);
    }
}
