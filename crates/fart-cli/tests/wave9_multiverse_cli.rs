//! Wave 9 CLI, MCP (`universe_eval`), persistent worker (`eval_universe`),
//! and real-physics soundboard bundle integration tests.

use serde_json::Value;
use std::ffi::OsString;
use std::io::Cursor;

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

#[test]
fn cli_universe_list_eval_compare_soundboard_and_worker_mcp_integration() {
    // 1. Help & list (defaults to earth-standard CODATA SI)
    let (ch, oh, _) = run_cli(&["universe", "--help"], b"");
    assert_eq!(ch, 0);
    assert!(oh.contains("earth-standard"));

    let (cl, ol, el) = run_cli(&["universe", "list"], b"");
    assert_eq!(cl, 0, "{el}");
    let list: Value = serde_json::from_str(&ol).unwrap();
    assert_eq!(list["schema"], "fart.universe-list/v1");
    assert_eq!(list["default_universe"], "earth-standard");
    assert_eq!(list["count"], 8);

    // 2. Default eval (Earth CODATA SI) & custom constant overrides
    let (ce, oe, ee) = run_cli(&["universe", "eval"], b"");
    assert_eq!(ce, 0, "{ee}");
    let earth: Value = serde_json::from_str(&oe).unwrap();
    assert_eq!(earth["universe"]["id"], "earth-standard");
    assert_eq!(earth["validity"]["continuum_solver_valid"], true);
    assert_eq!(earth["record_sha256"].as_str().unwrap().len(), 64);

    let (cc, oc, ec) = run_cli(
        &[
            "universe",
            "eval",
            "earth-standard",
            "--c=1000",
            "--kb=2.761298e-23",
            "--h=6.62607015e-34",
            "--g=6.6743e-10",
            "--na=6.02214076e23",
            "--ambient-pa=101325",
            "--ambient-k=293.15",
            "--molar-mass=0.0289647",
            "--gamma=1.4",
            "--gravity=19.6",
            "--diameter=3.7e-10",
            "--volume-ml=120",
            "--area-mm2=1.1",
            "--cd=0.78",
            "--overpressure-pa=1200",
        ],
        b"",
    );
    assert_eq!(cc, 0, "{ec}");
    let custom: Value = serde_json::from_str(&oc).unwrap();
    assert_eq!(custom["universe"]["classification"], "multiverse-custom");
    assert!(
        custom["dimensionless_groups"]["relativistic_beta"]
            .as_f64()
            .unwrap()
            > 0.05
    );

    // 3. Compare two universes (earth-standard vs hot-boltzmann-2x & cern-lhc-beamline)
    let (cmp, ocmp, ecmp) = run_cli(
        &["universe", "compare", "earth-standard", "hot-boltzmann-2x"],
        b"",
    );
    assert_eq!(cmp, 0, "{ecmp}");
    let comp: Value = serde_json::from_str(&ocmp).unwrap();
    assert_eq!(comp["schema"], "fart.universe-compare/v1");
    assert!(
        (comp["ratios_b_over_a"]["sound_speed"].as_f64().unwrap() - 2.0_f64.sqrt()).abs() < 1e-10
    );

    let (cmp2, ocmp2, _) = run_cli(
        &["universe", "compare", "earth-standard", "cern-lhc-beamline"],
        b"",
    );
    assert_eq!(cmp2, 0);
    let comp2: Value = serde_json::from_str(&ocmp2).unwrap();
    assert_eq!(comp2["b"]["validity"]["continuum_solver_valid"], false);
    assert!(comp2["ratios_b_over_a"]["t99"].is_null());

    // 4. Soundboard bundle: all 6 playful presets synthesized offline with real 48 kHz PCM16
    let (cs, os, es) = run_cli(&["universe", "soundboard"], b"");
    assert_eq!(cs, 0, "{es}");
    let sb: Value = serde_json::from_str(&os).unwrap();
    assert_eq!(sb["schema"], "fart.soundboard-bundle/v1");
    assert_eq!(sb["count"], 6);
    let presets = sb["presets"].as_array().unwrap();
    assert!(
        presets[0]["fun_title"]
            .as_str()
            .unwrap()
            .contains("Squeaker")
    );
    for p in presets {
        assert!(p["samples"].as_u64().unwrap() > 500);
        assert!(p["pcm_base64"].as_str().unwrap().len() > 200);
        let fun_title = p["fun_title"].as_str().unwrap();
        let science_title = p["science_title"].as_str().unwrap();
        let fun_caption = p["fun_caption"].as_str().unwrap();
        assert!(fun_title.len() > 2 && science_title.len() > 2);
        assert_ne!(fun_title, science_title);
        let blob = format!("{fun_title} {fun_caption}").to_ascii_lowercase();
        for word in [
            "cartoon", "kid", "buddy", "googly", "pffft", "braaap", "chipmunk",
        ] {
            assert!(!blob.contains(word), "{blob} contains {word}");
        }
    }

    // Also test `fart quick --preset whoopee --format json`
    let (cq, oq, eq) = run_cli(&["quick", "--preset", "whoopee", "--format", "json"], b"");
    assert_eq!(cq, 0, "{eq}");
    let qv: Value = serde_json::from_str(&oq).unwrap();
    assert_eq!(qv["preset_patch"]["preset_id"], "whoopee");

    // 5. Persistent worker `eval_universe` (valid, custom constant, unknown field, bad type)
    let w_script = concat!(
        r#"{"schema":"fart.worker-request/v1","seq":1,"op":"eval_universe","universe":"gamow-low-c","overpressure_pa":20000}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":2,"op":"eval_universe","extra":1}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":3,"op":"eval_universe","universe":123}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":4,"op":"eval_universe","speed_of_light_m_s":"bad"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":5,"op":"shutdown"}"#,
        "\n",
    );
    let (cw, ow, ew) = run_cli(&["worker"], w_script.as_bytes());
    assert_eq!(cw, 0, "{ew}");
    let w_lines: Vec<Value> = ow
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(w_lines.len(), 4);
    assert_eq!(w_lines[0]["status"], "ok");
    assert_eq!(w_lines[0]["op"], "eval_universe");
    assert_eq!(w_lines[0]["result"]["universe"]["id"], "gamow-low-c");
    assert_eq!(w_lines[1]["error"]["code"], "unknown_field");
    assert_eq!(w_lines[2]["error"]["code"], "invalid_input");
    assert_eq!(w_lines[3]["error"]["code"], "invalid_input");

    // 6. CLI error handling matrix for `fart universe`
    for bad in [
        &["universe", "bogus"][..],
        &["universe", "list", "extra"],
        &["universe", "soundboard", "extra"],
        &["universe", "eval", "unknown-universe"],
        &["universe", "eval", "earth-standard", "extra-pos"],
        &["universe", "eval", "--c", "notnum"],
        &["universe", "eval", "--bogus", "1"],
        &["universe", "compare", "only-one"],
        &["universe", "compare", "bad-a", "earth-standard"],
        &["universe", "compare", "earth-standard", "bad-b"],
    ] {
        assert_ne!(run_cli(bad, b"").0, 0, "expected failure for {:?}", bad);
    }
    for ok_help in [
        &["universe", "help"][..],
        &["universe", "list", "--help"],
        &["universe", "eval", "--help"],
        &["universe", "compare", "--help"],
        &["universe", "soundboard", "--help"],
    ] {
        assert_eq!(run_cli(ok_help, b"").0, 0);
    }

    // 7. Round 5 CLI & service hardening regressions:
    // - Unknown option with ANSI escape is rejected immediately & sanitized on stderr.
    let (c_ansi, _, e_ansi) = run_cli(&["universe", "eval", "--bad\x1b[31mflag", "123"], b"");
    assert_ne!(c_ansi, 0);
    assert!(e_ansi.contains("unknown option"));
    assert!(
        !e_ansi.contains('\x1b'),
        "raw ANSI escape leaked to stderr: {e_ansi:?}"
    );
    // - Duplicate flags are rejected; `--help bogus` is rejected; `--` ends flags.
    for bad_r5 in [
        &["universe", "--help", "bogus"][..],
        &["universe", "eval", "--help", "--bogus"],
        &["universe", "compare", "--help", "extra"],
        &["universe", "eval", "--c", "1000", "--c", "2000"],
        &[
            "universe",
            "eval",
            "--volume-ml",
            "100",
            "--volume-ml",
            "120",
        ],
        &["universe", "eval", "--", "-unknown"],
    ] {
        assert_ne!(
            run_cli(bad_r5, b"").0,
            0,
            "expected failure for {:?}",
            bad_r5
        );
    }
    // - Custom overrides refresh gas_label & nonclaim so Earth labels are not left stale.
    assert!(
        custom["universe"]["nonclaim"]
            .as_str()
            .unwrap()
            .contains("Custom")
    );
    assert!(
        custom["universe"]["gas_label"]
            .as_str()
            .unwrap()
            .contains("Custom")
    );
    // - Soundboard exports intersample_true_peak_dbfs and accurate isothermal Trombone caption.
    let presets_arr = sb["presets"].as_array().unwrap();
    for p in presets_arr {
        assert!(p["intersample_true_peak_dbfs"].as_f64().is_some());
    }
    let trombone = presets_arr.iter().find(|p| p["id"] == "trombone").unwrap();
    assert!(
        trombone["science_caption"]
            .as_str()
            .unwrap()
            .contains("isothermal")
    );
    // - `fart quick --preset whoopee` emits custom preset humor caption (not fallback "Reference Pfft").
    let whoopee_cap = qv["humor"]["caption"].as_str().unwrap();
    assert!(whoopee_cap.contains("floppy") && !whoopee_cap.contains("Reference Pfft"));
    // - Worker `eval_universe` accepts `molecular_diameter_m` override.
    let w_diam = concat!(
        r#"{"schema":"fart.worker-request/v1","seq":1,"op":"eval_universe","universe":"earth-standard","molecular_diameter_m":5e-10}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":2,"op":"shutdown"}"#,
        "\n",
    );
    let (cwd, owd, ewd) = run_cli(&["worker"], w_diam.as_bytes());
    assert_eq!(cwd, 0, "{ewd}");
    let wd_val: Value = serde_json::from_str(owd.lines().next().unwrap()).unwrap();
    assert_eq!(wd_val["status"], "ok");
    assert!(
        (wd_val["result"]["universe"]["molecular_diameter_m"]
            .as_f64()
            .unwrap()
            - 5e-10)
            .abs()
            < 1e-18
    );

    // - MCP `universe_eval` accepts `molecular_diameter_m` override as well.
    let mcp_req = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"universe_eval","arguments":{"universe":"earth-standard","molecular_diameter_m":4.5e-10}}}"#,
        "\n",
    );
    let (cmcp, omcp, emcp) = run_cli(&["mcp", "stdio"], mcp_req.as_bytes());
    assert_eq!(cmcp, 0, "{emcp}");
    let mcp_val: Value = serde_json::from_str(omcp.lines().next().unwrap()).unwrap();
    let mcp_body: Value =
        serde_json::from_str(mcp_val["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert!(
        (mcp_body["universe"]["molecular_diameter_m"]
            .as_f64()
            .unwrap()
            - 4.5e-10)
            .abs()
            < 1e-18
    );
}
