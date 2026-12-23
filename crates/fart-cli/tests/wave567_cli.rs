//! End-to-end CLI and TUI tests for Waves 5, 6, and 7:
//! profiles, Explorer/Lab/Research depth invariance, offline field checkpoints,
//! planetary channels, hidden-trace puzzles, and 1,000,000-row streaming scale.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use serde_json::Value;

fn run_cli(args: &[&str], stdin: &[u8]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let mut input = stdin;
    let code = fart_cli::run(&os_args, &mut input, &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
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
fn wave5_profiles_depth_invariance_mystery_duet_and_equations_work() {
    // 1. Built-in worlds & characters
    let (cw, ow, _) = run_cli(&["profile", "worlds"], b"");
    assert_eq!(cw, 0);
    let worlds: Value = serde_json::from_str(&ow).unwrap();
    assert_eq!(worlds["count"], 7);

    let (cc, oc, _) = run_cli(&["profile", "characters"], b"");
    assert_eq!(cc, 0);
    let chars: Value = serde_json::from_str(&oc).unwrap();
    assert_eq!(chars["count"], 4);

    // 2. Mars Jezero puff is initially choked; Moon Vacuum emits vacuum silence
    let (cm, om, _) = run_cli(
        &["profile", "eval", "mars-jezero", "100", "1", "0.8", "930"],
        b"",
    );
    assert_eq!(cm, 0);
    let mars: Value = serde_json::from_str(&om).unwrap();
    assert_eq!(mars["physics"]["initially_choked"], true);
    assert_eq!(mars["physics"]["vacuum_silence"], false);

    let (cv, ov, _) = run_cli(&["profile", "eval", "moon-vacuum"], b"");
    assert_eq!(cv, 0);
    let moon: Value = serde_json::from_str(&ov).unwrap();
    assert_eq!(moon["physics"]["vacuum_silence"], true);
    assert!(moon["physics"]["helmholtz_hz"].is_null());

    // 3. Save world & character atomically (no-clobber default, --force replaces), then evaluate saved JSON
    let dir = std::env::temp_dir().join(format!("fart-w567-prof-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let world_file = dir.join("titan.json");
    let char_file = dir.join("mika.json");

    assert_eq!(
        run_cli(
            &[
                "profile",
                "save",
                "world",
                "titan-surface",
                "--output",
                world_file.to_str().unwrap()
            ],
            b""
        )
        .0,
        0
    );
    // No-clobber refuses second save without --force
    assert_ne!(
        run_cli(
            &[
                "profile",
                "save",
                "world",
                "titan-surface",
                "--output",
                world_file.to_str().unwrap()
            ],
            b""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "profile",
                "save",
                "world",
                "titan-surface",
                "--output",
                world_file.to_str().unwrap(),
                "--force"
            ],
            b""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "profile",
                "save",
                "character",
                "mika",
                "--output",
                char_file.to_str().unwrap()
            ],
            b""
        )
        .0,
        0
    );
    let (ce, oe, _) = run_cli(
        &[
            "profile",
            "eval",
            world_file.to_str().unwrap(),
            "120",
            "1.0",
            "0.8",
            "930",
        ],
        b"",
    );
    assert_eq!(ce, 0);
    assert!(oe.contains("titan-surface"));

    // 4. Three-depth Explorer <-> Lab <-> Research invariant evidence_digest round-trip on the 75/0.5 vs 150/1.0 tie!
    let mut digests = Vec::new();
    for depth in ["explorer", "lab", "research"] {
        let (cd, od, ed) = run_cli(
            &[
                "profile",
                "depth",
                depth,
                "150",
                "1.0",
                "0.8",
                "930",
                "--pin",
                "75",
                "0.5",
                "0.8",
                "930",
                "--sample",
                "5",
                "--prediction",
                "tie",
            ],
            b"",
        );
        assert_eq!(cd, 0, "depth {depth} failed: {ed}");
        let v: Value = serde_json::from_str(&od).unwrap();
        assert_eq!(v["depth"], depth);
        assert_eq!(v["selected_sample_idx"], 5);
        assert_eq!(v["prediction"], "tie");
        digests.push(v["evidence_digest"].as_str().unwrap().to_owned());
        if depth == "research" {
            assert!(
                !v["view"]["sample_table_rows"]
                    .as_array()
                    .unwrap()
                    .is_empty()
            );
            assert!(
                v["view"]["reproduction_cli"]
                    .as_str()
                    .unwrap()
                    .contains("fart bench")
            );
        }
    }
    assert_eq!(digests[0], digests[1]);
    assert_eq!(digests[1], digests[2]);

    // 5. Trade a mystery: clock tie with different flow accepts "need_another_instrument"
    let (cmys, omys, _) = run_cli(
        &[
            "profile", "mystery", "75", "0.5", "0.8", "930", "150", "1.0", "0.8", "930",
            "--sensor", "clock",
        ],
        b"",
    );
    assert_eq!(cmys, 0);
    let mys: Value = serde_json::from_str(&omys).unwrap();
    assert_eq!(mys["need_another_instrument_valid"], true);
    assert_eq!(mys["original_runs_mutated"], false);

    // Perfect alibi (0.90*0.80 == 1.20*0.60) is ambiguous even under BOTH sensors!
    let (cal, oal, _) = run_cli(
        &[
            "profile", "mystery", "100", "0.90", "0.80", "930", "100", "1.20", "0.60", "930",
            "--sensor", "both",
        ],
        b"",
    );
    assert_eq!(cal, 0);
    let alibi: Value = serde_json::from_str(&oal).unwrap();
    assert_eq!(alibi["need_another_instrument_valid"], true);

    // 6. Duet pattern keeps musical spacing separate and stays silent in observerless mode
    let (cdu, odu, _) = run_cli(
        &[
            "profile",
            "duet",
            "75",
            "0.5",
            "0.8",
            "930",
            "150",
            "1.0",
            "0.8",
            "930",
            "--pattern",
            "A-B-B-A",
            "--spacing",
            "0.4",
            "--observerless",
        ],
        b"",
    );
    assert_eq!(cdu, 0);
    let duet: Value = serde_json::from_str(&odu).unwrap();
    assert_eq!(duet["audio_active"], false);
    assert_eq!(duet["events"].as_array().unwrap().len(), 4);
    assert!(duet["events"][0]["fundamental_flutter_hz"].is_null());

    // 7. Searchable offline equation reference
    let (ceq, oeq, _) = run_cli(&["profile", "equations", "gharib"], b"");
    assert_eq!(ceq, 0);
    let eqv: Value = serde_json::from_str(&oeq).unwrap();
    assert!(eqv["match_count"].as_u64().unwrap() >= 1);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wave6_offline_field_harmonic_checkpoints_planetary_channels_and_puzzle_work() {
    let root = repo_root();
    let mars_csv = root.join("testdata/field/synthetic-mars-meda-pressure.csv");
    let lunar_csv = root.join("testdata/field/synthetic-lunar-diviner-channels.csv");

    // 1. Uninterrupted Mars harmonic fit with holdout Sol 2..3
    let (ch, oh, eh) = run_cli(
        &[
            "data",
            "harmonic",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--sigma",
            "sigma_pa",
            "--quality",
            "quality_flag",
            "--period",
            "1.0",
            "--harmonics",
            "2",
            "--drift",
            "--holdout",
            "2.0",
            "--gap-threshold",
            "0.05",
        ],
        b"",
    );
    assert_eq!(ch, 0, "harmonic failed: {eh}");
    let hdoc: Value = serde_json::from_str(&oh).unwrap();
    assert_eq!(hdoc["ingestion"]["flagged_rows"], 2);
    assert_eq!(hdoc["ingestion"]["duplicate_timestamps"], 1);
    assert_eq!(hdoc["sampling"]["gap_count"], 2);
    assert!((hdoc["fit"]["offset"].as_f64().unwrap() - 740.0).abs() < 1e-4);
    assert!((hdoc["fit"]["linear_drift"].as_f64().unwrap() - 1.5).abs() < 1e-4);
    let amp1 = 18.0_f64.hypot(-6.0);
    assert!((hdoc["fit"]["harmonics"][0]["amplitude"].as_f64().unwrap() - amp1).abs() < 1e-4);
    assert!(hdoc["fit"]["holdout_rmse"].as_f64().unwrap() < 1e-4);

    // 2. Interrupt midway -> atomic checkpoint -> resume -> exact match with uninterrupted fit!
    let dir = std::env::temp_dir().join(format!("fart-w6-cp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let cp_path = dir.join("mars.checkpoint.json");

    let (ci, oi, ei) = run_cli(
        &[
            "data",
            "harmonic",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--sigma",
            "sigma_pa",
            "--quality",
            "quality_flag",
            "--period",
            "1.0",
            "--harmonics",
            "2",
            "--drift",
            "--holdout",
            "2.0",
            "--checkpoint",
            cp_path.to_str().unwrap(),
            "--chunk-rows",
            "20",
            "--interrupt-after",
            "2",
        ],
        b"",
    );
    assert_eq!(ci, 0, "interrupt run failed: {ei}");
    let idoc: Value = serde_json::from_str(&oi).unwrap();
    assert_eq!(idoc["status"], "interrupted");
    assert_eq!(idoc["processed_train_rows"], 40);
    assert!(cp_path.is_file());

    let (cr, or, er) = run_cli(
        &[
            "data",
            "harmonic",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--sigma",
            "sigma_pa",
            "--quality",
            "quality_flag",
            "--period",
            "1.0",
            "--harmonics",
            "2",
            "--drift",
            "--holdout",
            "2.0",
            "--checkpoint",
            cp_path.to_str().unwrap(),
            "--chunk-rows",
            "20",
        ],
        b"",
    );
    assert_eq!(cr, 0, "resume run failed: {er}");
    let rdoc: Value = serde_json::from_str(&or).unwrap();
    assert_eq!(rdoc["status"], "completed");
    assert_eq!(rdoc["resumed_from_checkpoint"], true);
    assert!(
        (rdoc["fit"]["offset"].as_f64().unwrap() - hdoc["fit"]["offset"].as_f64().unwrap()).abs()
            < 1e-10
    );
    assert!(
        (rdoc["fit"]["harmonics"][0]["amplitude"].as_f64().unwrap()
            - hdoc["fit"]["harmonics"][0]["amplitude"].as_f64().unwrap())
        .abs()
            < 1e-10
    );

    // Tampered checkpoint must be refused cleanly.
    fs::write(
        &cp_path,
        b"{\"schema\":\"fart.field-checkpoint/v1\",\"source_sha256\":\"bad\"}",
    )
    .unwrap();
    let (ct, _, et) = run_cli(
        &[
            "data",
            "harmonic",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--period",
            "1.0",
            "--checkpoint",
            cp_path.to_str().unwrap(),
        ],
        b"",
    );
    assert_ne!(ct, 0);
    assert!(et.contains("checkpoint"));

    // Missing explicit units CSV must be refused cleanly.
    let unitless = dir.join("unitless.csv");
    fs::write(&unitless, "t,y\n0,1\n1,2\n2,3\n").unwrap();
    let (cu, _, eu) = run_cli(
        &[
            "data",
            "harmonic",
            unitless.to_str().unwrap(),
            "--time",
            "t",
            "--value",
            "y",
            "--period",
            "1.0",
        ],
        b"",
    );
    assert_ne!(cu, 0);
    assert!(eu.contains("missing explicit time unit"));

    // 3. Lunar radiometer channel comparison
    let (cl, ol, el) = run_cli(
        &[
            "data",
            "channels",
            lunar_csv.to_str().unwrap(),
            "--bin-width",
            "6",
            "--expected",
            "10",
            "--min-coverage",
            "0.5",
        ],
        b"",
    );
    assert_eq!(cl, 0, "channels failed: {el}");
    let ldoc: Value = serde_json::from_str(&ol).unwrap();
    assert_eq!(ldoc["summary"]["bin_count"], 4);
    assert_eq!(ldoc["summary"]["sufficient_coverage_bins"], 3);
    assert_eq!(ldoc["ingestion"]["flagged_rows"], 1);

    // 4. Hidden-trace read-only puzzle
    let (cpz, opz, epz) = run_cli(
        &[
            "data",
            "puzzle",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--sigma",
            "sigma_pa",
            "--quality",
            "quality_flag",
            "--period",
            "1.0",
            "--harmonics",
            "2",
            "--drift",
            "--cutoff",
            "2.0",
        ],
        b"",
    );
    assert_eq!(cpz, 0, "puzzle failed: {epz}");
    let pdoc: Value = serde_json::from_str(&opz).unwrap();
    assert_eq!(pdoc["source_mutated"], false);
    assert_eq!(pdoc["within_2sigma_fraction"], 1.0);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wave7_laptop_million_row_streaming_scale_worker_bench_and_tui_depth_work() {
    // 1. Real 1,000,000-row parallel partitioned streaming qualification with fault injection + exact serial check!
    let (cs, os, es) = run_cli(
        &[
            "data",
            "scale",
            "--rows",
            "1000000",
            "--partitions",
            "16",
            "--workers",
            "4",
            "--tiles",
            "128",
        ],
        b"",
    );
    assert_eq!(cs, 0, "1M-row scale failed: {es}");
    let sdoc: Value = serde_json::from_str(&os).unwrap();
    assert_eq!(sdoc["workload"]["total_rows"], 1_000_000);
    assert_eq!(sdoc["workload"]["physically_read_bytes"], 0);
    assert_eq!(sdoc["fault_tolerance"]["worker_drops_recovered"], 1);
    assert_eq!(sdoc["fault_tolerance"]["duplicates_ignored"], 1);
    assert_eq!(sdoc["fault_tolerance"]["corrupt_shards_rejected"], 1);
    assert_eq!(sdoc["plot_tiles"]["global_min_row_preserved"], true);
    assert_eq!(sdoc["plot_tiles"]["global_max_row_preserved"], true);
    assert!(sdoc["peaks"]["seam_peak_count"].as_u64().unwrap() >= 1);
    assert_eq!(sdoc["serial_reference_check"]["passed"], true);
    assert_eq!(sdoc["serial_reference_check"]["counts_exact"], true);
    assert_eq!(sdoc["serial_reference_check"]["peaks_exact"], true);

    // 2. Local Rust worker latency benchmark + cancellation verification + --compare-gdext parity
    let (cw, ow, ew) = run_cli(&["data", "worker-bench", "--iterations", "4"], b"");
    assert_eq!(cw, 0, "worker-bench failed: {ew}");
    let wdoc: Value = serde_json::from_str(&ow).unwrap();
    assert_eq!(wdoc["iterations"], 4);
    assert_eq!(wdoc["cancellation_verified"], true);
    assert!(wdoc["cold_start_ms"].as_f64().unwrap() >= 0.0);

    let (cg, og, eg) = run_cli(
        &[
            "data",
            "worker-bench",
            "--iterations",
            "3",
            "--compare-gdext",
        ],
        b"",
    );
    assert_eq!(cg, 0, "worker-bench --compare-gdext failed: {eg}");
    let gdoc: Value = serde_json::from_str(&og).unwrap();
    assert_eq!(gdoc["iterations"], 3);
    assert_eq!(gdoc["compare_gdext"]["iterations"], 3);
    assert_eq!(gdoc["compare_gdext"]["gdext_payload_parity"], true);
    assert_eq!(
        gdoc["cold_record_sha256"],
        gdoc["compare_gdext"]["gdext_cold_record_sha256"]
    );
    assert!(gdoc["compare_gdext"]["gdext_median_ms"].as_f64().unwrap() >= 0.0);

    // 3. Live TUI depth (`d`) and world (`w`) cycling
    let (ctui, otui, etui) = run_cli(&["tui", "--live", "--ascii"], b"p\nd\nd\nw\nw\nq\n");
    assert_eq!(ctui, 0, "tui live depth/world failed: {etui}");
    assert!(otui.contains("[RESEARCH"));
    assert!(otui.contains("[EXPLORER"));
    assert!(otui.contains("everest-8849m") || otui.contains("mars-jezero"));

    // 4. Help routes and bad invocations
    for help_args in [
        vec!["profile", "--help"],
        vec!["help", "profile"],
        vec!["data", "--help"],
        vec!["help", "data"],
        vec!["data", "equations", "chan"],
    ] {
        let (c, o, _) = run_cli(&help_args, b"");
        assert_eq!(c, 0, "help route {help_args:?} failed");
        assert!(!o.is_empty());
    }
    for bad in [
        vec!["profile", "unknown"],
        vec!["profile", "eval", "not-a-world-or-file"],
        vec!["profile", "depth", "bogus", "100", "1", "0.8", "930"],
        vec!["data", "unknown"],
        vec!["data", "scale", "--rows", "50"],
        vec!["data", "worker-bench", "--iterations", "0"],
        vec!["data", "worker-bench", "--iterations", "51"],
        vec![
            "data",
            "worker-bench",
            "--iterations",
            "2",
            "--iterations",
            "3",
        ],
        vec!["data", "worker-bench", "--compare-gdext", "--compare-gdext"],
    ] {
        assert_ne!(run_cli(&bad, b"").0, 0, "expected failure for {bad:?}");
    }
}

#[test]
fn round3_security_and_bug_regressions_checkpoints_flags_profiles_and_mcp() {
    let root = repo_root();
    let mars_csv = root.join("testdata/field/synthetic-mars-meda-pressure.csv");
    let dir = std::env::temp_dir().join(format!("fart-r3-reg-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // 1. Cross-parameter checkpoint mismatch (changing --period on resume) must fail cleanly.
    let cp_path = dir.join("cross.checkpoint.json");
    assert_eq!(
        run_cli(
            &[
                "data",
                "harmonic",
                mars_csv.to_str().unwrap(),
                "--time",
                "time_sol",
                "--value",
                "pressure_pa",
                "--period",
                "1.0",
                "--harmonics",
                "2",
                "--checkpoint",
                cp_path.to_str().unwrap(),
                "--chunk-rows",
                "20",
                "--interrupt-after",
                "1",
            ],
            b""
        )
        .0,
        0
    );
    let (cm, _, em) = run_cli(
        &[
            "data",
            "harmonic",
            mars_csv.to_str().unwrap(),
            "--time",
            "time_sol",
            "--value",
            "pressure_pa",
            "--period",
            "2.5",
            "--harmonics",
            "2",
            "--checkpoint",
            cp_path.to_str().unwrap(),
            "--chunk-rows",
            "20",
        ],
        b"",
    );
    assert_ne!(cm, 0);
    assert!(em.contains("differ from current request"));

    // 2. Missing flag value at end-of-args or flag-eating (`--time-unit --drift`) must fail.
    assert_ne!(
        run_cli(
            &[
                "data",
                "harmonic",
                mars_csv.to_str().unwrap(),
                "--time",
                "time_sol",
                "--value",
                "pressure_pa",
                "--period",
                "1.0",
                "--quality",
            ],
            b""
        )
        .0,
        0
    );
    assert_ne!(
        run_cli(
            &[
                "data",
                "harmonic",
                mars_csv.to_str().unwrap(),
                "--time",
                "time_sol",
                "--value",
                "pressure_pa",
                "--period",
                "1.0",
                "--time-unit",
                "--drift",
            ],
            b""
        )
        .0,
        0
    );

    // 3. Tampered profile_sha256, near-vacuum (< 1 Pa), and raw ESC key in custom profile rejected cleanly.
    let bad_prof = dir.join("bad_world.json");
    fs::write(
        &bad_prof,
        r#"{"schema":"fart.world-profile/v1","id":"near-vac","display_name":"Near Vac","ambient_pressure_pa":0.5,"ambient_temperature_k":250,"gas_constant_j_kg_k":287,"gamma":1.4,"gravity_m_s2":1.0}"#,
    )
    .unwrap();
    assert_ne!(
        run_cli(&["profile", "eval", bad_prof.to_str().unwrap()], b"").0,
        0
    );

    let esc_prof = dir.join("esc_world.json");
    fs::write(
        &esc_prof,
        "{\"schema\":\"fart.world-profile/v1\",\"\u{001b}]52;c;bad\":1}",
    )
    .unwrap();
    let (ce, _, ee) = run_cli(&["profile", "eval", esc_prof.to_str().unwrap()], b"");
    assert_ne!(ce, 0);
    assert!(!ee.contains('\x1b'), "stderr leaked raw ESC: {ee:?}");

    // 4. Saved profile with tampered profile_sha256 is refused on reload; whitespace-padded id outputs valid JSON.
    let saved_w = dir.join("saved_mars.json");
    let (cs, os, _) = run_cli(
        &[
            "profile",
            "save",
            "world",
            " mars-jezero\n",
            "--output",
            saved_w.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(cs, 0);
    let saved_resp: Value = serde_json::from_str(&os).expect("profile save must emit valid JSON");
    assert_eq!(saved_resp["id"], "mars-jezero");
    let raw_saved = fs::read_to_string(&saved_w).unwrap();
    let tampered = raw_saved.replace("mars-jezero", "mars-hacked");
    let tampered_w = dir.join("tampered_mars.json");
    fs::write(&tampered_w, tampered).unwrap();
    assert_ne!(
        run_cli(&["profile", "eval", tampered_w.to_str().unwrap()], b"").0,
        0
    );

    // 5. Perfect Alibi mystery monotonicity: clock-only and flow-only ALSO accept need_another_instrument!
    for sensor in ["clock", "flow", "both"] {
        let (cmys, omys, _) = run_cli(
            &[
                "profile", "mystery", "100", "0.90", "0.80", "930", "100", "1.20", "0.60", "930",
                "--sensor", sensor,
            ],
            b"",
        );
        assert_eq!(cmys, 0);
        let v: Value = serde_json::from_str(&omys).unwrap();
        assert_eq!(
            v["need_another_instrument_valid"], true,
            "Perfect Alibi must allow need_another_instrument under sensor={sensor}"
        );
    }

    // 6. MCP world_profile_eval refuses wrong-typed numeric arguments with -32602 instead of silently defaulting.
    let mcp_bad = b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{\"name\":\"world_profile_eval\",\"arguments\":{\"world\":\"mars-jezero\",\"volume_ml\":\"250\"}}}\n";
    let (cmcp, omcp, _) = run_cli(&["mcp", "stdio"], mcp_bad);
    assert_eq!(cmcp, 0);
    assert!(omcp.contains("-32602"), "expected -32602, got {omcp}");

    let _ = fs::remove_dir_all(&dir);
}
