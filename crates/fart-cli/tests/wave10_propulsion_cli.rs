//! Wave 10 CLI, MCP (`propulsion_nozzle`), persistent worker (`eval_nozzle`,
//! `eval_mission`), and planetary acoustic voices (`fart universe voices`)
//! end-to-end integration tests.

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
fn cli_propulsion_nozzle_mission_realgas_voices_mcp_and_worker_integrate() {
    // 1. Help & list
    let (ch, oh, _) = run_cli(&["propulsion", "help"], b"");
    assert_eq!(ch, 0);
    assert!(oh.contains("earth-bench-de-laval"));
    assert_eq!(run_cli(&["help", "propulsion"], b"").0, 0);

    let (cl, ol, el) = run_cli(&["propulsion", "list"], b"");
    assert_eq!(cl, 0, "{el}");
    let list: Value = serde_json::from_str(&ol).unwrap();
    assert_eq!(list["schema"], "fart.propulsion-list/v1");
    assert_eq!(list["nozzle_count"], 8);
    assert_eq!(list["gas_count"], 8);
    assert_eq!(list["body_count"], 7);

    // 2. De Laval nozzle evaluations: default, shock-inside-bell, custom overrides
    let (cn, on, en) = run_cli(&["propulsion", "nozzle"], b"");
    assert_eq!(cn, 0, "{en}");
    let def_n: Value = serde_json::from_str(&on).unwrap();
    assert_eq!(def_n["schema"], "fart.propulsion-nozzle/v1");
    assert_eq!(def_n["axial_profile"].as_array().unwrap().len(), 33);
    assert_eq!(def_n["record_sha256"].as_str().unwrap().len(), 64);

    let (csh, osh, esh) = run_cli(&["propulsion", "nozzle", "shock-inside-bell"], b"");
    assert_eq!(csh, 0, "{esh}");
    let sh: Value = serde_json::from_str(&osh).unwrap();
    assert_eq!(sh["regime"]["id"], "shock-inside-nozzle");
    assert!(sh["regime"]["shock"]["upstream_mach"].as_f64().unwrap() > 1.0);
    assert_eq!(sh["verification"]["second_law_satisfied"], true);

    let (cc, oc, ec) = run_cli(
        &[
            "propulsion",
            "nozzle",
            "vacuum-methalox-upper",
            "--gas=hydrogen-h2",
            "--chamber-pa=8000000",
            "--chamber-k=2800",
            "--ambient-pa=0",
            "--throat-m2=0.01",
            "--area-ratio=80",
            "--gamma=1.38",
        ],
        b"",
    );
    assert_eq!(cc, 0, "{ec}");
    let h2_n: Value = serde_json::from_str(&oc).unwrap();
    assert!(h2_n["performance"]["specific_impulse_s"].as_f64().unwrap() > 800.0);

    let (cm, om, em) = run_cli(
        &[
            "propulsion",
            "nozzle",
            "earth-bench-de-laval",
            "--molar-mass=0.020",
        ],
        b"",
    );
    assert_eq!(cm, 0, "{em}");
    let custom_m: Value = serde_json::from_str(&om).unwrap();
    assert_eq!(custom_m["spec"]["gas_id"], "custom");
    assert!(custom_m["thermodynamics"]["real_gas_chamber"].is_null());

    // 3. Tsiolkovsky + Hohmann orbital mission
    let (cmis, omis, emis) = run_cli(
        &[
            "propulsion",
            "mission",
            "earth",
            "--dry-kg=10000",
            "--prop-kg=30000",
            "--isp=380",
            "--thrust-n=1000000",
            "--start-alt-m=400000",
            "--target-alt-m=35786000",
        ],
        b"",
    );
    assert_eq!(cmis, 0, "{emis}");
    let mis: Value = serde_json::from_str(&omis).unwrap();
    assert_eq!(mis["schema"], "fart.propulsion-mission/v1");
    assert_eq!(mis["transfer"]["transfer_feasible"], true);
    assert!(mis["vehicle"]["initial_twr_surface"].as_f64().unwrap() > 2.0);

    // 4. Redlich-Kwong real-gas Z audit
    let (crg, org, erg) = run_cli(
        &[
            "propulsion",
            "realgas",
            "co2",
            "--temp-k=330",
            "--pressure-pa=7000000",
        ],
        b"",
    );
    assert_eq!(crg, 0, "{erg}");
    let rg: Value = serde_json::from_str(&org).unwrap();
    assert_eq!(rg["schema"], "fart.propulsion-realgas/v1");
    assert_eq!(rg["audit"]["real_gas_warning"], true);
    assert!(rg["audit"]["compressibility_z"].as_f64().unwrap() < 0.80);

    // 5. Real-physics planetary acoustic voices (`fart universe voices`) + waveform peaks on soundboard
    let (cv, ov, ev) = run_cli(&["universe", "voices"], b"");
    assert_eq!(cv, 0, "{ev}");
    let voices: Value = serde_json::from_str(&ov).unwrap();
    assert_eq!(voices["schema"], "fart.world-voices/v1");
    assert_eq!(voices["count"], 5);
    let varr = voices["voices"].as_array().unwrap();
    assert_eq!(varr[0]["id"], "earth-sea-level");
    assert_eq!(varr[0]["vacuum_silence"], false);
    assert_eq!(varr[0]["waveform_peaks"].as_array().unwrap().len(), 64);
    let moon = varr.iter().find(|v| v["id"] == "moon-vacuum").unwrap();
    assert_eq!(moon["vacuum_silence"], true);
    assert_eq!(moon["radiated_rms_pa"].as_f64().unwrap(), 0.0);
    let everest = varr.iter().find(|v| v["id"] == "everest-8849m").unwrap();
    assert!(
        everest["fun_caption"]
            .as_str()
            .unwrap()
            .contains("longer discharge")
    );
    for voice in varr {
        let fun_title = voice["fun_title"].as_str().unwrap();
        let science_title = voice["science_title"].as_str().unwrap();
        let fun_caption = voice["fun_caption"].as_str().unwrap();
        assert_ne!(fun_title, science_title);
        let blob = format!("{fun_title} {fun_caption}").to_ascii_lowercase();
        for word in ["cartoon", "kid", "buddy", "googly", "toot", "chipmunk"] {
            assert!(!blob.contains(word), "{blob} contains {word}");
        }
    }
    // Wave 11 planetary gas consistency: Mars CO2 sound speed ~226 m/s; Titan cryo N2 ~198 m/s.
    let mars_v = varr.iter().find(|v| v["id"] == "mars-jezero").unwrap();
    let c_mars = mars_v["sound_speed_m_s"].as_f64().unwrap();
    assert!(
        (c_mars - 226.1).abs() < 3.0,
        "expected Mars CO2 c~226 m/s, got {c_mars}"
    );
    let titan_v = varr.iter().find(|v| v["id"] == "titan-surface").unwrap();
    let c_titan = titan_v["sound_speed_m_s"].as_f64().unwrap();
    assert!(
        (c_titan - 197.6).abs() < 3.0,
        "expected Titan N2 c~198 m/s, got {c_titan}"
    );
    assert_eq!(mars_v["playback_normalized"], true);
    assert_eq!(moon["playback_normalized"], false);

    // Wave 11 CLI `--no-joke` parity on `fart tui`
    let (ctui, otui, etui) = run_cli(
        &[
            "tui",
            "--scene",
            "rp1",
            "--width",
            "120",
            "--height",
            "30",
            "--no-joke",
        ],
        b"",
    );
    assert_eq!(ctui, 0, "{etui}");
    assert!(otui.contains("Conservation & Audit"));
    assert!(!otui.contains("Conservation of Ass"));

    // Round 6 fail-closed overflow protection: extreme RK & orbital CLI inputs must fail (never emit null/signed NaN).
    assert_ne!(
        run_cli(
            &[
                "propulsion",
                "realgas",
                "co2",
                "--temp-k=1e-130",
                "--pressure-pa=1e120",
            ],
            b"",
        )
        .0,
        0
    );
    assert_ne!(
        run_cli(
            &[
                "propulsion",
                "mission",
                "earth",
                "--dry-kg=1000",
                "--prop-kg=100",
                "--isp=300",
                "--start-alt-m=1e150",
            ],
            b"",
        )
        .0,
        0
    );
    assert_ne!(
        run_cli(
            &[
                "propulsion",
                "mission",
                "earth",
                "--dry-kg=1000",
                "--prop-kg=100",
                "--isp=300",
                "--thrust-n=1e-320",
            ],
            b"",
        )
        .0,
        0
    );

    let (csb, osb, esb) = run_cli(&["universe", "soundboard"], b"");
    assert_eq!(csb, 0, "{esb}");
    let sb: Value = serde_json::from_str(&osb).unwrap();
    for p in sb["presets"].as_array().unwrap() {
        assert_eq!(p["waveform_peaks"].as_array().unwrap().len(), 64);
    }

    // 6. MCP `propulsion_nozzle` + persistent worker `eval_nozzle` & `eval_mission`
    let mcp_req = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"propulsion_nozzle","arguments":{"scenario":"sea-level-methalox-booster","ambient_pressure_pa":0}}}"#,
        "\n",
    );
    let (cmcp, omcp, emcp) = run_cli(&["mcp", "stdio"], mcp_req.as_bytes());
    assert_eq!(cmcp, 0, "{emcp}");
    let mcp_v: Value = serde_json::from_str(omcp.lines().next().unwrap()).unwrap();
    let mcp_body: Value =
        serde_json::from_str(mcp_v["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(mcp_body["regime"]["id"], "underexpanded-prandtl-meyer");

    let w_req = concat!(
        r#"{"schema":"fart.worker-request/v1","seq":1,"op":"eval_nozzle","scenario":"shock-inside-bell"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":2,"op":"eval_mission","body":"silt-moonlet","dry_mass_kg":0.004,"propellant_mass_kg":0.0001,"specific_impulse_s":60}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":3,"op":"eval_nozzle","bogus":1}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":4,"op":"eval_mission","body":"mars","dry_mass_kg":"bad"}"#,
        "\n",
        r#"{"schema":"fart.worker-request/v1","seq":5,"op":"shutdown"}"#,
        "\n",
    );
    let (cw, ow, ew) = run_cli(&["worker"], w_req.as_bytes());
    assert_eq!(cw, 0, "{ew}");
    let wl: Vec<Value> = ow
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(wl.len(), 4);
    assert_eq!(wl[0]["status"], "ok");
    assert_eq!(wl[0]["result"]["regime"]["id"], "shock-inside-nozzle");
    assert_eq!(wl[1]["status"], "ok");
    assert_eq!(wl[1]["result"]["transfer"]["transfer_feasible"], true);
    assert_eq!(wl[2]["error"]["code"], "unknown_field");
    assert_eq!(wl[3]["error"]["code"], "invalid_input");

    // 7. Error & sanitization hardening matrix for `fart propulsion` and `fart universe voices`
    let (c_ansi, _, e_ansi) = run_cli(&["propulsion", "nozzle", "--bad\x1b[31mflag", "1"], b"");
    assert_ne!(c_ansi, 0);
    assert!(!e_ansi.contains('\x1b'));
    for bad in [
        &["propulsion", "bogus"][..],
        &["propulsion", "list", "extra"],
        &["propulsion", "nozzle", "unknown-scenario"],
        &["propulsion", "nozzle", "earth-bench-de-laval", "extra"],
        &["propulsion", "nozzle", "--gas", "air", "--gas", "co2"],
        &[
            "propulsion",
            "nozzle",
            "--area-ratio",
            "2",
            "--area-ratio",
            "3",
        ],
        &["propulsion", "nozzle", "--gas", "unobtainium"],
        &[
            "propulsion",
            "mission",
            "bad-body",
            "--dry-kg",
            "1",
            "--prop-kg",
            "1",
            "--isp",
            "300",
        ],
        &["propulsion", "mission", "earth", "--dry-kg", "1"],
        &[
            "propulsion",
            "mission",
            "earth",
            "--dry-kg",
            "1",
            "--dry-kg",
            "2",
            "--prop-kg",
            "1",
            "--isp",
            "300",
        ],
        &["propulsion", "mission", "earth", "--bogus", "1"],
        &["propulsion", "realgas", "co2", "--temp-k", "300"],
        &[
            "propulsion",
            "realgas",
            "co2",
            "--temp-k",
            "300",
            "--temp-k",
            "310",
            "--pressure-pa",
            "1e5",
        ],
        &["propulsion", "realgas", "co2", "--bogus", "1"],
        &["universe", "voices", "extra"],
    ] {
        assert_ne!(run_cli(bad, b"").0, 0, "expected failure for {:?}", bad);
    }
    for ok_help in [
        &["propulsion", "list", "--help"][..],
        &["propulsion", "nozzle", "--help"],
        &["propulsion", "mission", "--help"],
        &["propulsion", "realgas", "--help"],
        &["universe", "voices", "--help"],
    ] {
        assert_eq!(run_cli(ok_help, b"").0, 0);
    }
}
