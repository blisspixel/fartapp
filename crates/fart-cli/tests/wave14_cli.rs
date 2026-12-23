//! End-to-end CLI tests for Wave B (#99 coupled FSI, #100 mixture, #101 wet mucus, #102 credibility & Sobol).

use std::ffi::OsString;
use std::io::Cursor;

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
fn quick_and_bench_design_use_coupled_fsi_by_default_and_support_gas_wet_and_legacy_flags() {
    // 1. Default `fart quick` runs coupled FSI + optional gas mixture + wet mucus interface
    let (c, out, err) = run_cli(&[
        "quick",
        "--gas",
        "flatus-mixture",
        "--film-um",
        "15",
        "--fletcher",
        "outward",
        "--sample-rate",
        "16000",
        "--format",
        "json",
    ]);
    assert_eq!(c, 0, "stderr={err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["oscillator"]["model_id"], "valve.two-mass-fsi/v1");
    assert!(v["oscillator"].get("self_oscillation_detected").is_none());
    assert!(v["oscillator"]["stability_verdict"].is_string());
    assert_eq!(v["gas_mixture"]["profile_id"], "gas.flatus-mixture/v1");
    assert!((v["gas_mixture"]["sound_speed_m_s"].as_f64().unwrap() - 482.9).abs() < 1.5);
    assert!(
        v["mechanical_ledger"]["film_dissipation_j"]
            .as_f64()
            .unwrap()
            >= 0.0
    );
    assert!(
        v["wet_interface"]["entrainment_screening"]["critical_weber_number"]
            .as_f64()
            .unwrap()
            > 10.0
    );

    // 2. Explicit opt-in legacy forced-sine mode
    let (cl, out_leg, err_leg) = run_cli(&[
        "quick",
        "--legacy-sine",
        "--sample-rate",
        "16000",
        "--format",
        "json",
    ]);
    assert_eq!(cl, 0, "stderr={err_leg}");
    let vl: Value = serde_json::from_str(&out_leg).unwrap();
    assert_eq!(vl["oscillator"]["model_id"], "designer.driven-reed/v1");
    assert_eq!(vl["oscillator"]["stability_verdict"], "legacy-forced-sine");

    // 3. Coupled bench design & legacy design opt-in
    let (cd, d_out, d_err) =
        run_cli(&["bench", "design", "--gas", "flatus-dry", "--film-um", "10"]);
    assert_eq!(cd, 0, "stderr={d_err}");
    let vd: Value = serde_json::from_str(&d_out).unwrap();
    assert_eq!(vd["radiator"], "valve.two-mass-fsi/v1");
    assert_eq!(vd["gas_mixture"]["profile_id"], "gas.flatus-mixture/v1");
    assert_eq!(vd["film_thickness_um"], 10.0);
}

#[test]
fn model_credibility_bench_sensitivity_and_doctor_research_view_work() {
    let (cm, m_out, m_err) = run_cli(&["model", "credibility", "--format", "json"]);
    assert_eq!(cm, 0, "stderr={m_err}");
    let vm: Value = serde_json::from_str(&m_out).unwrap();
    assert_eq!(vm["schema"], "fart.model-credibility-table/v1");
    assert_eq!(vm["model_count"], 12);

    let (cc, csv_out, _) = run_cli(&[
        "model",
        "credibility",
        "--format",
        "csv",
        "--model",
        "gas.flatus-mixture",
    ]);
    assert_eq!(cc, 0);
    assert!(csv_out.contains("SELF-ASSESSMENT ONLY"));
    assert!(csv_out.contains("gas.flatus-mixture"));

    let (cs, s_out, s_err) = run_cli(&[
        "bench",
        "sensitivity",
        "--observable",
        "clock-log",
        "--samples",
        "256",
        "--seed",
        "777",
    ]);
    assert_eq!(cs, 0, "stderr={s_err}");
    let vs: Value = serde_json::from_str(&s_out).unwrap();
    assert_eq!(vs["schema"], "fart.sobol-sensitivity/v1");

    let (cdr, doc_out, doc_err) = run_cli(&["doctor", "--view", "research"]);
    assert_eq!(cdr, 0, "stderr={doc_err}");
    let vd: Value = serde_json::from_str(&doc_out).unwrap();
    assert_eq!(
        vd["credibility_table"]["schema"],
        "fart.model-credibility-table/v1"
    );
}
