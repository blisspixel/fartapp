//! Wave 8 CLI, persistent cancellable worker, and Stage-2 Go-to-Rust CLI
//! compatibility & differential parity integration tests.

use serde_json::Value;
use std::ffi::OsString;
use std::io::Cursor;
use std::path::PathBuf;
use std::process::Command;

fn run_cli(args: &[&str], stdin_bytes: &[u8]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut input = Cursor::new(stdin_bytes);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = fart_cli::run(&os_args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn cli_calc_units_convert_propagate_roots_interval_and_fit() {
    let (c, o, e) = run_cli(&["calc", "units"], b"");
    assert_eq!(c, 0, "{e}");
    let v: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(v["schema"], "fart.calc-units/v1");
    assert!(v["count"].as_u64().unwrap() >= 40);

    // Exact conversion + gauge refusal + gauge with --ambient-pa
    let (c, o, e) = run_cli(
        &["calc", "convert", "1", "atm", "Pa", "--sigma", "0.001"],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let conv: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(conv["output"]["exact_output_rational"], "101325");
    assert_eq!(conv["output"]["value"], 101_325.0);

    let (c_bad, _, e_bad) = run_cli(&["calc", "convert", "930", "Pa_g", "Pa"], b"");
    assert_ne!(c_bad, 0);
    assert!(e_bad.contains("frame_mismatch"), "{e_bad}");

    let (c_ok, o_ok, e_ok) = run_cli(
        &[
            "calc",
            "convert",
            "930",
            "Pa_g",
            "Pa",
            "--sigma",
            "3",
            "--ambient-pa",
            "101325",
            "--ambient-sigma",
            "4",
        ],
        b"",
    );
    assert_eq!(c_ok, 0, "{e_ok}");
    let gconv: Value = serde_json::from_str(&o_ok).unwrap();
    assert_eq!(gconv["output"]["value"], 102_255.0);
    assert!((gconv["output"]["sigma"].as_f64().unwrap() - 5.0).abs() < 1e-12);

    // Correlated GUM propagation from stdin
    let gum_req = r#"{"expression":"difference","inputs":[{"name":"p1","value":102255,"sigma":10,"unit":"Pa"},{"name":"p2","value":101325,"sigma":10,"unit":"Pa"}],"correlation":[[1.0,0.99],[0.99,1.0]]}"#;
    let (c, o, e) = run_cli(&["calc", "propagate", "-"], gum_req.as_bytes());
    assert_eq!(c, 0, "{e}");
    let gum: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(gum["schema"], "fart.calc-propagate/v1");
    assert!(gum["result"]["sigma_1"].as_f64().unwrap() < 2.0);

    // Multi-branch Mach-area roots
    let (c, o, e) = run_cli(&["calc", "roots", "2.0", "--gamma", "1.4"], b"");
    assert_eq!(c, 0, "{e}");
    let roots: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(roots["classification"], "multiple");
    assert_eq!(roots["branch_count"], 2);

    // Feasible interval
    let (c, o, e) = run_cli(
        &[
            "calc",
            "interval",
            "--target-ms",
            "52.55",
            "--half-width-ms",
            "1.0",
            "--unknown",
            "area_mm2",
        ],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let iv: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(iv["schema"], "fart.calc-feasible-interval/v1");
    assert_eq!(iv["classification"], "unique");

    // Nonlinear trace fit from CSV stdin (degenerate free area+cd -> withheld sigmas!)
    let mut csv = String::from("time_s,value,sigma\n");
    for (t, p) in [
        (0.002, 855.0),
        (0.005, 765.0),
        (0.008, 682.0),
        (0.012, 582.0),
        (0.016, 493.0),
        (0.020, 415.0),
        (0.025, 330.0),
        (0.030, 258.0),
    ] {
        csv.push_str(&format!("{t},{p},2.0\n"));
    }
    let (c, o, e) = run_cli(
        &[
            "calc",
            "fit",
            "-",
            "--free",
            "area,cd,pressure",
            "--guess",
            "100,1.0,0.8,930",
            "--holdout-after",
            "0.022",
        ],
        csv.as_bytes(),
    );
    assert_eq!(c, 0, "{e}");
    let fit: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(fit["schema"], "fart.calc-fit/v1");
    assert_eq!(fit["identifiability"]["rank_deficient"], true);
    assert_eq!(fit["holdout_count"], 2);
}

#[test]
fn persistent_worker_handles_offgrid_invalid_cancel_enclosure_and_shutdown() {
    let script = concat!(
        r#"{"schema":"fart.worker-request/v1","seq":1,"op":"ping"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":2,"op":"eval_bench","volume_ml":123.5,"area_mm2":1.15,"cd":0.77,"overpressure_pa":1450}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":3,"op":"eval_bench","volume_ml":999.0,"area_mm2":0.1,"cd":0.77,"overpressure_pa":1450}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":4,"op":"eval_world","world_id":"mars-jezero"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":5,"op":"enclosure_frame","mode":"no-occurrence"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":6,"op":"calc_mach_area","area_ratio":2.0,"gamma":1.4}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":7,"op":"cancel","target_seq":8}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":8,"op":"eval_bench","volume_ml":100,"area_mm2":1.0,"cd":0.8,"overpressure_pa":930}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":9,"op":"shutdown"}"#,
        "\n",
    );
    let (code, stdout, stderr) = run_cli(&["worker"], script.as_bytes());
    assert_eq!(code, 0, "{stderr}");
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 8);
    assert_eq!(lines[0]["status"], "ok");
    assert_eq!(lines[0]["op"], "ping");
    // Off-grid continuous bench evaluation succeeded
    assert_eq!(lines[1]["status"], "ok");
    assert!(lines[1]["result"]["t99_s"].as_f64().unwrap() > 0.0);
    assert!(lines[1]["result"]["record_sha256"].as_str().unwrap().len() == 64);
    // Out-of-domain returned structured field-level explanations without crashing worker
    assert_eq!(lines[2]["status"], "error");
    assert_eq!(lines[2]["error"]["code"], "out_of_domain");
    assert_eq!(
        lines[2]["error"]["field_errors"].as_array().unwrap().len(),
        2
    );
    // World profile evaluation succeeded
    assert_eq!(lines[3]["status"], "ok");
    assert_eq!(lines[3]["result"]["world"]["id"], "mars-jezero");
    // Enclosure no-occurrence conformance never fabricates room or audio
    assert_eq!(lines[4]["status"], "ok");
    assert_eq!(lines[4]["result"]["spatial_room_active"], false);
    assert_eq!(lines[4]["result"]["audio_active"], false);
    // Mach-area dual-branch roots
    assert_eq!(lines[5]["status"], "ok");
    assert_eq!(lines[5]["result"]["branch_count"], 2);
    // Cooperative cancellation
    assert_eq!(lines[6]["status"], "cancelled");
    assert_eq!(lines[7]["status"], "cancelled");
}

#[test]
fn stage2_go_compat_commands_and_optional_go_oracle_parity() {
    let root = repo_root();

    // 1. assurance list & inspect
    let (c, o, e) = run_cli(&["assurance", "list", "--format", "json"], b"");
    assert_eq!(c, 0, "{e}");
    let al: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(al["schema"], "fart.assurance-list/v0alpha1");
    assert!(al["invariants"].as_array().unwrap().len() >= 20);

    let (c, o, e) = run_cli(
        &["assurance", "inspect", "PHY-001", "--format", "json"],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let ai: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(ai["invariant"]["id"], "PHY-001");
    assert_ne!(run_cli(&["assurance", "inspect", "UNKNOWN-999"], b"").0, 0);

    // 2. law list & inspect
    let (c, o, e) = run_cli(&["law", "list", "--format", "json"], b"");
    assert_eq!(c, 0, "{e}");
    let ll: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(ll["schema"], "fart.law-context-list/v0alpha1");
    assert_eq!(ll["law_contexts"].as_array().unwrap().len(), 3);

    let (c, o, e) = run_cli(
        &[
            "law",
            "inspect",
            "earth.continuum.si@v0alpha1",
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let li: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(li["law_context"]["id"], "earth.continuum.si");
    assert_eq!(
        li["capability_report"]["capabilities"]
            .as_array()
            .unwrap()
            .len(),
        4
    );

    // 3. scenario validate (valid + multi-law refusal + unresolved capability)
    let atemp = root.join("testdata/scenarios/atemporal-probe.json");
    let (c, o, e) = run_cli(
        &[
            "scenario",
            "validate",
            atemp.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let sv: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(sv["document_status"], "valid");
    assert_eq!(sv["law_context"]["id"], "conformance.relation.atemporal");

    let multi = root.join("testdata/scenarios/multi-law-probe-limit.json");
    let (c_m, o_m, _) = run_cli(
        &[
            "scenario",
            "validate",
            multi.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(c_m, 1);
    let sm: Value = serde_json::from_str(&o_m).unwrap();
    assert_eq!(
        sm["diagnostics"][0]["reason_code"],
        "multi_law_not_supported"
    );

    let unres = root.join("testdata/scenarios/minimal-opaque-unresolved-capability.json");
    let (c_u, o_u, _) = run_cli(
        &[
            "scenario",
            "validate",
            unres.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(c_u, 1);
    let su: Value = serde_json::from_str(&o_u).unwrap();
    assert_eq!(
        su["diagnostics"][0]["reason_code"],
        "capability_not_defined"
    );

    // 4. evidence capture, inspect, verify, replay, reconstruct, and tamper/overwrite refusal
    let walk_case = root.join("testdata/walk/ordinary-low-pressure.json");
    let tmp_dir = std::env::temp_dir().join(format!("fart-ev-wave8-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let ev_path = tmp_dir.join("ordinary.fartevidence");

    let (c, o, e) = run_cli(
        &[
            "evidence",
            "capture",
            walk_case.to_str().unwrap(),
            "--output",
            ev_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(c, 0, "{e}");
    let cap: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(cap["status"], "verified");

    // Refuses overwrite
    assert_ne!(
        run_cli(
            &[
                "evidence",
                "capture",
                walk_case.to_str().unwrap(),
                "--output",
                ev_path.to_str().unwrap()
            ],
            b""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(&["evidence", "verify", ev_path.to_str().unwrap()], b"").0,
        0
    );
    let (cr, or, er) = run_cli(&["evidence", "replay", ev_path.to_str().unwrap()], b"");
    assert_eq!(cr, 0, "{er}");
    assert!(or.contains("fart.walk-report/v0alpha1"));
    assert_eq!(
        run_cli(
            &[
                "evidence",
                "reconstruct",
                ev_path.to_str().unwrap(),
                "--format",
                "json"
            ],
            b""
        )
        .0,
        0
    );

    // 5. quickplay + --wav refusal
    let (c, o, e) = run_cli(&["quickplay", "3", "--seed", "7", "--format", "json"], b"");
    assert_eq!(c, 0, "{e}");
    let qp: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(qp["schema"], "fart.quick-play/v0alpha1");
    assert_eq!(qp["intensity"], 3);
    assert_eq!(qp["seed"], 7);
    assert_eq!(qp["preset"], "ordinary");
    assert_ne!(run_cli(&["quickplay", "3", "--wav", "x.wav"], b"").0, 0);

    // 6. completion
    for sh in ["bash", "zsh", "fish", "powershell"] {
        let (c, o, e) = run_cli(&["completion", sh], b"");
        assert_eq!(c, 0, "{e}");
        assert!(o.contains("calc") && o.contains("worker") && o.contains("assurance"));
    }

    // 7. Go/Rust differential parity when FARTAPP_GO_ORACLE is set!
    if let Ok(go_bin) = std::env::var("FARTAPP_GO_ORACLE") {
        let run_go = |args: &[&str]| -> Value {
            let out = Command::new(&go_bin).args(args).output().unwrap();
            assert!(
                out.status.success(),
                "go oracle failed on {:?}: {}",
                args,
                String::from_utf8_lossy(&out.stderr)
            );
            serde_json::from_slice(&out.stdout).unwrap()
        };

        // Exact JSON parity on assurance list & inspect
        let go_al = run_go(&["assurance", "list", "--format", "json"]);
        assert_eq!(al, go_al);
        let go_ai = run_go(&["assurance", "inspect", "PHY-001", "--format", "json"]);
        assert_eq!(ai, go_ai);

        // Exact JSON parity on law list & inspect
        let go_ll = run_go(&["law", "list", "--format", "json"]);
        assert_eq!(ll, go_ll);
        let go_li = run_go(&[
            "law",
            "inspect",
            "earth.continuum.si@v0alpha1",
            "--format",
            "json",
        ]);
        assert_eq!(li, go_li);

        // Exact JSON parity on scenario validate
        let go_sv = run_go(&[
            "scenario",
            "validate",
            atemp.to_str().unwrap(),
            "--format",
            "json",
        ]);
        assert_eq!(sv, go_sv);

        // Cross-language quickplay numerical parity
        let go_qp = run_go(&["quickplay", "3", "--seed", "7", "--format", "json"]);
        assert_eq!(qp["schema"], go_qp["schema"]);
        assert_eq!(qp["preset"], go_qp["preset"]);
        assert_eq!(qp["stop"], go_qp["stop"]);
        assert_eq!(qp["choked"], go_qp["choked"]);
        assert!(
            (qp["elapsed_s"].as_f64().unwrap() - go_qp["elapsed_s"].as_f64().unwrap()).abs()
                < 1e-12
        );
        assert!(
            (qp["mass_out_kg"].as_f64().unwrap() - go_qp["mass_out_kg"].as_f64().unwrap()).abs()
                < 1e-12
        );

        // Cross-language .fartevidence interoperability: Go captures -> Rust verifies & reconstructs!
        let go_ev_path = tmp_dir.join("from-go.fartevidence");
        let _ = run_go(&[
            "evidence",
            "capture",
            walk_case.to_str().unwrap(),
            "--output",
            go_ev_path.to_str().unwrap(),
            "--format",
            "json",
        ]);
        let (cv, ov, ev_err) = run_cli(
            &[
                "evidence",
                "verify",
                go_ev_path.to_str().unwrap(),
                "--format",
                "json",
            ],
            b"",
        );
        assert_eq!(cv, 0, "{ev_err}");
        let verified_go: Value = serde_json::from_str(&ov).unwrap();
        assert_eq!(verified_go["status"], "verified");
        let (crec, _, erec) = run_cli(
            &[
                "evidence",
                "reconstruct",
                go_ev_path.to_str().unwrap(),
                "--format",
                "json",
            ],
            b"",
        );
        assert_eq!(crec, 0, "{erec}");
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
