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

#[test]
fn round4_worker_security_evidence_tamper_and_cli_parsing_regressions() {
    let root = repo_root();

    // 1. Worker strict JSON: duplicate keys, unknown keys, wrong-typed params, enclosure_frame
    //    cancellation & invalid mode, and no substring hijacking on "enclosure_frame".
    let script = concat!(
        r#"{"schema":"fart.worker-request/v1","seq":1,"op":"ping","op":"ping"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":2,"op":"ping","sneaky":1}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":3,"op":"calc_mach_area","area_ratio":2.0,"gamma":"1.4"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":4,"op":"eval_world","world_id":"enclosure_frame"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":5,"op":"enclosure_frame","mode":"bogus-mode"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":6,"op":"cancel","target_seq":7}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":7,"op":"enclosure_frame","mode":"reference"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":8,"op":"ping"}"#,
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
    // Duplicate key rejected
    assert_eq!(lines[0]["status"], "error");
    assert_eq!(lines[0]["error"]["code"], "invalid_json");
    // Unknown key rejected
    assert_eq!(lines[1]["status"], "error");
    assert_eq!(lines[1]["error"]["code"], "unknown_field");
    // Wrong-typed gamma ("1.4") rejected instead of defaulting
    assert_eq!(lines[2]["status"], "error");
    assert_eq!(lines[2]["error"]["code"], "invalid_input");
    // world_id="enclosure_frame" routed to eval_world (NOT hijacked by enclosure_frame!)
    assert_eq!(lines[3]["status"], "error");
    assert_eq!(lines[3]["error"]["code"], "unknown_world");
    // Invalid enclosure mode returns invalid_input (NOT unknown_op)
    assert_eq!(lines[4]["status"], "error");
    assert_eq!(lines[4]["error"]["code"], "invalid_input");
    assert!(
        lines[4]["error"]["message"]
            .as_str()
            .unwrap_or("")
            .contains("enclosure mode"),
        "expected enclosure mode diagnostic, got: {}",
        lines[4]
    );
    // Cooperative cancellation honored on enclosure_frame
    assert_eq!(lines[5]["status"], "cancelled");
    assert_eq!(lines[6]["status"], "cancelled");
    assert_eq!(lines[6]["seq"], 7);
    // Ping advertises enclosure_frame
    assert_eq!(lines[7]["status"], "ok");
    let ops = lines[7]["result"]["operations"].as_array().unwrap();
    assert!(ops.iter().any(|v| v.as_str() == Some("enclosure_frame")));

    // 2. Worker fails closed (non-zero exit) on overlong line (> 64 KiB)
    let mut overlong =
        String::from(r#"{"schema":"fart.worker-request/v1","seq":1,"op":"ping","pad":""#);
    overlong.push_str(&"a".repeat(70_000));
    overlong.push_str("\"}\n");
    let (code_big, stdout_big, _) = run_cli(&["worker"], overlong.as_bytes());
    assert_ne!(code_big, 0);
    let big_resp: Value = serde_json::from_str(stdout_big.lines().next().unwrap()).unwrap();
    assert_eq!(big_resp["error"]["code"], "line_too_long");

    // 3. CSV BOM accepted; duplicate headers & ragged rows rejected in calc fit
    let bom_csv = "\u{feff}time_s,value,sigma\n0.002,855,2\n0.006,735,2\n0.010,625,2\n0.015,505,2\n0.020,415,2\n";
    let (c_bom, _, e_bom) = run_cli(
        &[
            "calc",
            "fit",
            "-",
            "--free",
            "area,pressure",
            "--guess",
            "100,1.0,0.8,930",
        ],
        bom_csv.as_bytes(),
    );
    assert_eq!(c_bom, 0, "{e_bom}");

    let dup_csv = "time_s,value,value\n0.002,855,1\n0.006,735,1\n0.010,625,1\n0.015,505,1\n";
    assert_ne!(run_cli(&["calc", "fit", "-"], dup_csv.as_bytes()).0, 0);

    let ragged_csv = "time_s,value,sigma\n0.002,855,2\n0.006,735\n0.010,625,2\n0.015,505,2\n";
    assert_ne!(run_cli(&["calc", "fit", "-"], ragged_csv.as_bytes()).0, 0);

    // 4. Evidence tampering detection: modified report, forged go-oracle producer, missing witness
    let walk_case = root.join("testdata/walk/ordinary-low-pressure.json");
    let tmp_dir = std::env::temp_dir().join(format!("fart-r4-reg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let ev_path = tmp_dir.join("clean.fartevidence");
    assert_eq!(
        run_cli(
            &[
                "evidence",
                "capture",
                walk_case.to_str().unwrap(),
                "--output",
                ev_path.to_str().unwrap(),
            ],
            b"",
        )
        .0,
        0
    );
    let clean_text = std::fs::read_to_string(&ev_path).unwrap();
    let clean_json: Value = serde_json::from_str(&clean_text).unwrap();
    let rep_b64 = clean_json["report"]["base64"].as_str().unwrap();
    let rep_bytes = fart_services::go_compat::base64_decode_strict(rep_b64).unwrap();
    let rep_json: Value = serde_json::from_slice(&rep_bytes).unwrap();
    let rewrap = |mutated_report: &Value| -> Value {
        use sha2::{Digest, Sha256};
        let bytes = mutated_report.to_string().into_bytes();
        let digest = Sha256::digest(&bytes);
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        let mut env = clean_json.clone();
        env["report"] = serde_json::json!({
            "byte_length": bytes.len(),
            "sha256": hex,
            "base64": fart_services::go_compat::base64_encode(&bytes),
        });
        env
    };

    // Tamper 1: modify elapsed_s inside report with valid outer member SHA -> inner witness check MUST catch it!
    let mut r1 = rep_json.clone();
    r1["elapsed_s"] = serde_json::json!(99.0);
    let t1_path = tmp_dir.join("tamper-elapsed.fartevidence");
    std::fs::write(&t1_path, serde_json::to_string(&rewrap(&r1)).unwrap()).unwrap();
    let (ct1, ot1, _) = run_cli(
        &[
            "evidence",
            "verify",
            t1_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_ne!(ct1, 0);
    let vt1: Value = serde_json::from_str(&ot1).unwrap();
    assert_eq!(vt1["schema"], "fart.evidence-operation/v0alpha1");
    assert_eq!(vt1["status"], "invalid");
    assert!(
        vt1["message"].as_str().unwrap_or("").contains("witness"),
        "expected witness mismatch, got: {vt1}"
    );

    // Tamper 2: forged go-oracle implementation_revision with valid outer member SHA -> allowlist rejects it!
    let mut r2 = rep_json.clone();
    r2["implementation_revision"] = serde_json::json!("go-oracle.evil/v9");
    let t2_path = tmp_dir.join("tamper-producer.fartevidence");
    std::fs::write(&t2_path, serde_json::to_string(&rewrap(&r2)).unwrap()).unwrap();
    let (ct2, ot2, _) = run_cli(
        &[
            "evidence",
            "verify",
            t2_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_ne!(ct2, 0);
    let vt2: Value = serde_json::from_str(&ot2).unwrap();
    assert!(
        vt2["message"]
            .as_str()
            .unwrap_or("")
            .contains("implementation_revision"),
        "expected implementation_revision rejection, got: {vt2}"
    );

    // Tamper 3: invalid witness hex with valid outer member SHA -> rejected!
    let mut r3 = rep_json;
    r3["witness"] = serde_json::json!("not-a-64-char-hex-digest");
    let t3_path = tmp_dir.join("tamper-witness.fartevidence");
    std::fs::write(&t3_path, serde_json::to_string(&rewrap(&r3)).unwrap()).unwrap();
    assert_ne!(
        run_cli(&["evidence", "verify", t3_path.to_str().unwrap()], b"").0,
        0
    );

    // 5. Stage-2 CLI parsing parity: --flag=value, duplicate flags, --output flag-eating, empty completion
    let (ceq, oeq, eeq) = run_cli(&["assurance", "list", "--format=json"], b"");
    assert_eq!(ceq, 0, "{eeq}");
    let veq: Value = serde_json::from_str(&oeq).unwrap();
    assert_eq!(veq["schema"], "fart.assurance-list/v0alpha1");

    // Duplicate --format rejected
    assert_ne!(
        run_cli(
            &["assurance", "list", "--format", "json", "--format", "text"],
            b""
        )
        .0,
        0
    );
    // --output cannot eat another flag
    assert_ne!(
        run_cli(
            &[
                "evidence",
                "capture",
                walk_case.to_str().unwrap(),
                "--output",
                "--format",
                "json"
            ],
            b""
        )
        .0,
        0
    );
    // Missing evidence verify with --format json emits structured JSON error envelope
    let missing_path = tmp_dir.join("does-not-exist.fartevidence");
    let (cmiss, omiss, _) = run_cli(
        &[
            "evidence",
            "verify",
            missing_path.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_ne!(cmiss, 0);
    let vmiss: Value = serde_json::from_str(&omiss).unwrap();
    assert_eq!(vmiss["schema"], "fart.evidence-operation/v0alpha1");
    assert_eq!(vmiss["status"], "invalid");

    // Empty `fart completion` exits 1
    assert_eq!(run_cli(&["completion"], b"").0, 1);

    // Uppercase scenario token rejected
    let upper_scen = tmp_dir.join("upper-token.json");
    std::fs::write(
        &upper_scen,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"conformance.relation.atemporal","version":"v0alpha1","scope_id":"BadUpper"}]},"scope":{"id":"BadUpper"},"capability_requests":[{"id":"catalog.inspect"}]}"#,
    )
    .unwrap();
    let (cup, oup, _) = run_cli(
        &[
            "scenario",
            "validate",
            upper_scen.to_str().unwrap(),
            "--format",
            "json",
        ],
        b"",
    );
    assert_eq!(cup, 1);
    let vup: Value = serde_json::from_str(&oup).unwrap();
    assert_eq!(vup["document_status"], "invalid");

    // Text-format parity sanity check on assurance/law/scenario
    let (cat, oat, eat) = run_cli(
        &["assurance", "inspect", "PHY-001", "--format", "text"],
        b"",
    );
    assert_eq!(cat, 0, "{eat}");
    assert!(oat.contains("ASSURANCE PHY-001") && oat.contains("Declared checks:"));

    let (clt, olt, elt) = run_cli(
        &[
            "law",
            "inspect",
            "earth.continuum.si@v0alpha1",
            "--format",
            "text",
        ],
        b"",
    );
    assert_eq!(clt, 0, "{elt}");
    assert!(
        olt.contains("LAW CONTEXT")
            && olt.contains("CAPABILITY REPORT")
            && olt.contains("EVIDENCE REGISTRY")
    );

    let _ = std::fs::remove_dir_all(&tmp_dir);
}

#[test]
fn comprehensive_wave8_cli_worker_and_stage2_coverage_matrix() {
    use fart_services::go_compat::{base64_decode_strict, evidence_decode};
    use fart_services::worker::WorkerSession;

    let root = repo_root();
    let tmp_dir = std::env::temp_dir().join(format!("fart-cov-w8-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp_dir);
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // 1. All --help / -h routes and usage diagnostics in wave13.rs
    for help_cmd in [
        &["calc"][..],
        &["calc", "--help"],
        &["calc", "units", "--help"],
        &["calc", "convert", "--help"],
        &["calc", "propagate", "--help"],
        &["calc", "roots", "--help"],
        &["calc", "interval", "--help"],
        &["calc", "fit", "--help"],
        &["worker", "--help"],
        &["assurance", "--help"],
        &["law", "--help"],
        &["scenario", "--help"],
        &["evidence", "--help"],
        &["quickplay", "--help"],
        &["completion", "--help"],
    ] {
        let (c, o, e) = run_cli(help_cmd, b"");
        assert_eq!(c, 0, "help {:?} failed: {e}", help_cmd);
        assert!(!o.is_empty(), "empty help for {:?}", help_cmd);
    }

    // 2. calc subcommand flags, expressions, mass_flow fit, and error branches
    for bad in [
        &["calc", "bogus"][..],
        &["calc", "units", "extra"],
        &["calc", "convert", "1", "atm"],
        &["calc", "convert", "notnum", "atm", "Pa"],
        &["calc", "convert", "1", "atm", "Pa", "--sigma", "bad"],
        &["calc", "convert", "1", "atm", "Pa", "--ambient-pa", "bad"],
        &[
            "calc",
            "convert",
            "1",
            "atm",
            "Pa",
            "--ambient-sigma",
            "bad",
        ],
        &["calc", "convert", "1", "atm", "Pa", "--bogus"],
        &["calc", "propagate"],
        &["calc", "propagate", "-", "--extra"],
        &["calc", "roots"],
        &["calc", "roots", "bad"],
        &["calc", "roots", "2.0", "--gamma", "bad"],
        &["calc", "roots", "2.0", "--bogus"],
        &["calc", "interval"],
        &["calc", "interval", "--target-ms", "bad"],
        &[
            "calc",
            "interval",
            "--target-ms",
            "50",
            "--half-width-ms",
            "bad",
        ],
        &["calc", "interval", "--target-ms", "50", "--unknown", "nope"],
        &["calc", "interval", "--target-ms", "50", "--bogus"],
        &["calc", "fit"],
        &["calc", "fit", "-", "--guess", "1,2,3"],
        &["calc", "fit", "-", "--free", "unknown_param"],
        &["calc", "fit", "-", "--holdout-after", "bad"],
        &["calc", "fit", "-", "--bogus"],
        &["worker", "extra"],
        &["assurance"],
        &["assurance", "bogus"],
        &["assurance", "list", "extra"],
        &["assurance", "inspect"],
        &["assurance", "list", "--format", "xml"],
        &["law"],
        &["law", "bogus"],
        &["law", "list", "extra"],
        &["law", "inspect"],
        &["law", "inspect", "nonexistent@v0alpha1"],
        &["scenario"],
        &["scenario", "bogus"],
        &["scenario", "validate"],
        &["evidence"],
        &["evidence", "bogus"],
        &["evidence", "capture"],
        &["evidence", "inspect"],
        &["evidence", "verify"],
        &["evidence", "replay"],
        &["evidence", "reconstruct"],
        &["quickplay", "9"],
        &["quickplay", "3", "--seed", "notint"],
        &["quickplay", "3", "--bogus"],
        &["completion", "tcsh"],
        &["completion", "bash", "extra"],
    ] {
        assert_ne!(run_cli(bad, b"").0, 0, "expected failure for {:?}", bad);
    }

    // Valid calc propagate across all expressions & error shapes
    for expr_json in [
        r#"{"expression":"sum","inputs":[{"name":"a","value":1,"sigma":0.1,"unit":"Pa"},{"name":"b","value":2,"sigma":0.1,"unit":"Pa"}]}"#,
        r#"{"expression":"ratio","inputs":[{"name":"a","value":6,"sigma":0.1,"unit":"Pa"},{"name":"b","value":2,"sigma":0.1,"unit":"Pa"}]}"#,
        r#"{"expression":"product","inputs":[{"name":"a","value":3,"sigma":0.1,"unit":"1"},{"name":"b","value":4,"sigma":0.1,"unit":"1"}]}"#,
        r#"{"expression":"ideal_gas_mass","inputs":[{"name":"P","value":101325,"sigma":10,"unit":"Pa"},{"name":"V","value":0.0001,"sigma":1e-6,"unit":"m3"},{"name":"R","value":287,"sigma":0,"unit":"J/kg/K"},{"name":"T","value":293.15,"sigma":0.5,"unit":"K"}]}"#,
        r#"{"expression":"pressure_ratio","inputs":[{"name":"pg","value":930,"sigma":5,"unit":"Pa"},{"name":"pa","value":101325,"sigma":10,"unit":"Pa"}]}"#,
    ] {
        let (c, _, e) = run_cli(&["calc", "propagate", "-"], expr_json.as_bytes());
        assert_eq!(c, 0, "propagate failed for {expr_json}: {e}");
    }
    for bad_prop in [
        b"{not json"[..].as_ref(),
        br#"{"expression":"nope","inputs":[]}"#,
        br#"{"expression":"sum","inputs":"bad"}"#,
        br#"{"expression":"sum","inputs":[{"name":"a","value":1,"sigma":0.1}],"correlation":"bad"}"#,
        br#"{"expression":"sum","inputs":[{"name":"a","value":1,"sigma":0.1}],"correlation":[[1.0,0.0]]}"#,
        br#"{"expression":"sum","inputs":[{"name":"a","value":"bad","sigma":0.1}]}"#,
    ] {
        assert_ne!(run_cli(&["calc", "propagate", "-"], bad_prop).0, 0);
    }

    // Valid calc interval exercising every flag + all 4 unknowns
    for unk in ["volume_ml", "area_mm2", "cd", "overpressure_pa"] {
        let (c, _, e) = run_cli(
            &[
                "calc",
                "interval",
                "--target-ms=52.55",
                "--half-width-ms=1.0",
                &format!("--unknown={unk}"),
                "--volume-ml=100",
                "--area-mm2=1.0",
                "--cd=0.8",
                "--pressure-pa=930",
            ],
            b"",
        );
        assert_eq!(c, 0, "interval failed for {unk}: {e}");
    }
    assert_eq!(
        run_cli(
            &[
                "calc",
                "interval",
                "--target-ms",
                "52.55",
                "--unknown",
                "area_mm2",
                "--min",
                "0.6",
                "--max",
                "1.8"
            ],
            b""
        )
        .0,
        0
    );

    // calc fit with mass_flow_kg_s observable + CSV error matrix
    let mf_csv = "time_s,value,sigma\n0.002,3.6e-5,1e-6\n0.006,3.3e-5,1e-6\n0.010,3.0e-5,1e-6\n0.015,2.7e-5,1e-6\n0.020,2.4e-5,1e-6\n";
    let (cmf, _, emf) = run_cli(
        &[
            "calc",
            "fit",
            "-",
            "--observable",
            "mass_flow_kg_s",
            "--free",
            "area,pressure",
            "--guess",
            "100,1.0,0.8,930",
        ],
        mf_csv.as_bytes(),
    );
    assert_eq!(cmf, 0, "{emf}");
    assert_ne!(
        run_cli(
            &["calc", "fit", "-", "--observable", "bogus"],
            mf_csv.as_bytes()
        )
        .0,
        0
    );
    for bad_csv in [
        &b"\xff\xfe"[..],
        b"only_one_line\n",
        b"x,y\n1,2\n3,4\n5,6\n",
        b"time_s,value,sigma\nnotnum,1,1\n2,2,1\n3,3,1\n",
        b"time_s,value\n0.002,800\n",
    ] {
        assert_ne!(run_cli(&["calc", "fit", "-"], bad_csv).0, 0);
    }

    // 3. Direct WorkerSession & CLI worker protocol/error coverage
    let mut sess = WorkerSession::new();
    assert_eq!(sess.processed_count(), 0);
    sess.record_rejected_frame().unwrap();
    assert_eq!(sess.processed_count(), 1);
    assert!(
        sess.handle_line(r#"{"op":"enclosure_frame"}"#)
            .unwrap()
            .unwrap()
            .contains("invalid_input")
    );
    for line in [
        "[]",
        r#"{"schema":"wrong/v0","seq":1,"op":"ping"}"#,
        r#"{"seq":"bad","op":"ping"}"#,
        r#"{"seq":1}"#,
        r#"{"seq":1,"op":"bad\u0007op"}"#,
        r#"{"seq":1,"op":"unknown_op"}"#,
        r#"{"seq":1,"op":"shutdown","extra":1}"#,
        r#"{"seq":1,"op":"cancel","extra":1}"#,
        r#"{"seq":1,"op":"cancel"}"#,
        r#"{"seq":1,"op":"eval_bench","extra":1}"#,
        r#"{"seq":1,"op":"eval_bench","volume_ml":"bad"}"#,
        r#"{"seq":1,"op":"eval_bench","include_spectrum":"yes"}"#,
        r#"{"seq":1,"op":"eval_bench","volume_ml":100,"area_mm2":1.0,"cd":0.1,"overpressure_pa":99999}"#,
        r#"{"seq":1,"op":"eval_bench","volume_ml":100,"area_mm2":1.0,"cd":0.8,"overpressure_pa":930,"include_spectrum":true}"#,
        r#"{"seq":1,"op":"eval_world","extra":1}"#,
        r#"{"seq":1,"op":"eval_world"}"#,
        r#"{"seq":1,"op":"eval_world","world_id":"mars-jezero","volume_ml":100,"area_mm2":1.0,"cd":0.8,"overpressure_pa":930}"#,
        r#"{"seq":1,"op":"calc_mach_area","extra":1}"#,
        r#"{"seq":1,"op":"calc_mach_area","area_ratio":"bad"}"#,
        r#"{"seq":1,"op":"calc_mach_area","area_ratio":2.0}"#,
        r#"{"seq":1,"op":"enclosure_frame","extra":1}"#,
        r#"{"seq":1,"op":"enclosure_frame","mode":123}"#,
    ] {
        let resp = sess.handle_line(line).unwrap().unwrap();
        let v: Value = serde_json::from_str(&resp).unwrap();
        assert!(
            matches!(v["status"].as_str(), Some("ok" | "error" | "cancelled")),
            "unexpected resp: {resp}"
        );
    }
    // Worker CLI blank line + invalid UTF-8 frame + shutdown
    let mut raw_worker_in = Vec::new();
    raw_worker_in.extend_from_slice(b"\n");
    raw_worker_in.extend_from_slice(b"\xff\xfe\n");
    raw_worker_in.extend_from_slice(b"{\"op\":\"enclosure_frame\"}\n");
    raw_worker_in.extend_from_slice(b"{\"op\":\"shutdown\"}\n");
    let (cw, ow, _) = run_cli(&["worker"], &raw_worker_in);
    assert_eq!(cw, 0);
    assert!(ow.contains("invalid_utf8") && ow.contains("reference-enclosure"));

    // 4. All 9 testdata/scenarios/*.json fixtures (both json and text) + malformed scenario matrix
    let scen_dir = root.join("testdata/scenarios");
    for entry in std::fs::read_dir(&scen_dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) == Some("json") {
            let p = path.to_str().unwrap();
            let (_, oj, _) = run_cli(&["scenario", "validate", p, "--format", "json"], b"");
            let v: Value = serde_json::from_str(&oj).unwrap();
            assert_eq!(v["schema"], "fart.scenario-validation/v0alpha2");
            let _ = run_cli(&["scenario", "validate", p, "--format", "text"], b"");
        }
    }
    // Missing scenario file
    assert_eq!(
        run_cli(
            &[
                "scenario",
                "validate",
                tmp_dir.join("missing-scen.json").to_str().unwrap(),
                "--format",
                "json"
            ],
            b""
        )
        .0,
        1
    );
    // Malformed scenario probes exercising every validation branch in go_compat.rs
    let malformed_scenarios = [
        "{bad json",
        "[]",
        r#"{"schema":"fart.scenario-probe/v0alpha1","schema":"fart.scenario-probe/v0alpha1"}"#,
        r#"{"schema":"fart.other/v1"}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","extra":1}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":"bad","scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":["bad"]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0","extra":1}]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"BAD","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"BAD","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s1"}]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":"bad","capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0","extra":1},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":"bad"}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":["bad"]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"BAD"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"catalog.inspect"},{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"unknown.law","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"catalog.inspect"}]}"#,
    ];
    for (idx, body) in malformed_scenarios.iter().enumerate() {
        let p = tmp_dir.join(format!("bad-scen-{idx}.json"));
        std::fs::write(&p, body).unwrap();
        let (cj, oj, _) = run_cli(
            &[
                "scenario",
                "validate",
                p.to_str().unwrap(),
                "--format",
                "json",
            ],
            b"",
        );
        assert_eq!(cj, 1, "expected invalid scenario #{idx}: {oj}");
        let (ct, _, et) = run_cli(
            &[
                "scenario",
                "validate",
                p.to_str().unwrap(),
                "--format",
                "text",
            ],
            b"",
        );
        assert_eq!(ct, 1);
        assert!(!et.is_empty());
    }

    // 5. Text formats for assurance list, law list, quickplay 1..=5, evidence inspect/verify/reconstruct
    assert!(
        run_cli(&["assurance", "list", "--format", "text"], b"")
            .1
            .contains("PHY-001")
    );
    assert!(
        run_cli(&["law", "list", "--format", "text"], b"")
            .1
            .contains("LAW CONTEXTS")
    );
    for lvl in ["1", "2", "3", "4", "5"] {
        let (cq, oq, eq) = run_cli(&["quickplay", lvl, "--format", "text"], b"");
        assert_eq!(cq, 0, "{eq}");
        assert!(!oq.is_empty());
    }
    let walk_case = root.join("testdata/walk/ordinary-low-pressure.json");
    let ev_path = tmp_dir.join("cov.fartevidence");
    assert_eq!(
        run_cli(
            &[
                "evidence",
                "capture",
                walk_case.to_str().unwrap(),
                "--output",
                ev_path.to_str().unwrap(),
                "--format",
                "text",
            ],
            b""
        )
        .0,
        0
    );
    assert!(
        run_cli(
            &[
                "evidence",
                "inspect",
                ev_path.to_str().unwrap(),
                "--format",
                "text"
            ],
            b""
        )
        .1
        .contains("Evidence: verified")
    );
    assert!(
        run_cli(
            &[
                "evidence",
                "reconstruct",
                ev_path.to_str().unwrap(),
                "--format",
                "text"
            ],
            b""
        )
        .1
        .contains("WALK")
            || run_cli(
                &[
                    "evidence",
                    "reconstruct",
                    ev_path.to_str().unwrap(),
                    "--format",
                    "text"
                ],
                b""
            )
            .0 == 0
    );

    // 6. base64_decode_strict & evidence_decode negative cases
    for bad_b64 in ["abc", "!!!!", "ab==", "abd=", "AA==AAAA", "A=AA", "AB=A"] {
        assert!(
            base64_decode_strict(bad_b64).is_err(),
            "accepted bad b64 {bad_b64}"
        );
    }
    for bad_ev in [
        &b"not json"[..],
        b"[]",
        b"{\"schema\":\"wrong\"}",
        b"{\"schema\":\"fart.walk-evidence/v0alpha1\",\"request\":1,\"report\":2}",
        b"{\"schema\":\"fart.walk-evidence/v0alpha1\",\"request\":{\"byte_length\":0,\"sha256\":\"\",\"base64\":\"\"},\"report\":{}}",
        b"{\"schema\":\"fart.walk-evidence/v0alpha1\",\"request\":{\"byte_length\":2,\"sha256\":\"0000000000000000000000000000000000000000000000000000000000000000\",\"base64\":\"e30=\"},\"report\":{\"byte_length\":2,\"sha256\":\"0000000000000000000000000000000000000000000000000000000000000000\",\"base64\":\"e30=\"}}",
    ] {
        assert!(evidence_decode(bad_ev).is_err());
    }

    // 7. Extra scenario missing-field checks, law short-id / bad-ref, worker typed errors, and subcommand --help
    assert_eq!(run_cli(&["law", "inspect", "earth.continuum.si"], b"").0, 0);
    assert_ne!(run_cli(&["law", "inspect", "a@b@c"], b"").0, 0);
    for sub_help in [
        &["assurance", "list", "--help"][..],
        &["assurance", "inspect", "--help"],
        &["law", "list", "--help"],
        &["law", "inspect", "--help"],
        &["scenario", "validate", "--help"],
        &["evidence", "capture", "--help"],
        &["evidence", "verify", "--help"],
    ] {
        assert_eq!(run_cli(sub_help, b"").0, 0, "help failed: {:?}", sub_help);
    }
    let bad_walk = tmp_dir.join("bad-walk.json");
    std::fs::write(&bad_walk, r#"{"schema":"fart.walk-case/v0alpha1"}"#).unwrap();
    assert_ne!(
        run_cli(
            &[
                "evidence",
                "capture",
                bad_walk.to_str().unwrap(),
                "--output",
                tmp_dir.join("never.fartevidence").to_str().unwrap(),
                "--format",
                "json",
            ],
            b""
        )
        .0,
        0
    );
    let missing_field_scenarios = [
        r#"{}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1"}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{}}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1"}]},"scope":{"id":"s0"},"capability_requests":[{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"capability_requests":[{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{},"capability_requests":[{"id":"catalog.inspect"}]}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"}}"#,
        r#"{"schema":"fart.scenario-probe/v0alpha1","law_context_set":{"contexts":[{"id":"earth.continuum.si","version":"v0alpha1","scope_id":"s0"}]},"scope":{"id":"s0"},"capability_requests":[{}]}"#,
    ];
    for (idx, body) in missing_field_scenarios.iter().enumerate() {
        let p = tmp_dir.join(format!("miss-scen-{idx}.json"));
        std::fs::write(&p, body).unwrap();
        assert_eq!(
            run_cli(
                &[
                    "scenario",
                    "validate",
                    p.to_str().unwrap(),
                    "--format",
                    "json"
                ],
                b""
            )
            .0,
            1
        );
    }
    let big_line = "x".repeat(70_000);
    assert!(
        sess.handle_line(&big_line)
            .unwrap()
            .unwrap()
            .contains("line_too_long")
    );
    for w_err in [
        r#"{"seq":1,"op":"cancel","target_seq":"bad"}"#,
        r#"{"seq":1,"op":"eval_bench","area_mm2":"bad"}"#,
        r#"{"seq":1,"op":"eval_bench","cd":"bad"}"#,
        r#"{"seq":1,"op":"eval_bench","overpressure_pa":"bad"}"#,
        r#"{"seq":1,"op":"eval_world","world_id":123}"#,
        r#"{"seq":1,"op":"eval_world","world_id":"mars-jezero","volume_ml":999}"#,
        r#"{"seq":1,"op":"calc_mach_area","area_ratio":-1.0,"gamma":1.4}"#,
    ] {
        let r = sess.handle_line(w_err).unwrap().unwrap();
        assert!(
            r.contains("\"error\""),
            "expected error for {w_err}, got {r}"
        );
    }

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
