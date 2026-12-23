//! End-to-end CLI and MCP verification tests for Wave C1 (`#103`, `#104`, `#105`, `#106`):
//! `fart mission`, `fart field schlieren/replay`, `fart bench topography`, and `fart acoustics`.

use serde_json::Value;
use std::ffi::OsString;
use std::path::PathBuf;

fn run_cli(args: &[&str], stdin_data: &str) -> (u8, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let code = fart_cli::run(&os, &mut stdin_data.as_bytes(), &mut out, &mut err);
    (
        code,
        String::from_utf8_lossy(&out).into_owned(),
        String::from_utf8_lossy(&err).into_owned(),
    )
}

fn temp_file(stem: &str, ext: &str) -> PathBuf {
    std::env::temp_dir().join(format!("fart-wave15-{stem}-{}.{ext}", std::process::id()))
}

#[test]
fn mission_escape_earth_and_what_if_cli_enforce_no_joke_invariance_and_refusals() {
    let (c_list, o_list, _) = run_cli(&["mission", "list", "--format", "text"], "");
    assert_eq!(c_list, 0);
    assert!(o_list.contains("escape-earth") && o_list.contains("planet-binding"));
    assert_eq!(run_cli(&["mission", "--help"], "").0, 0);

    let (c1, o1, _) = run_cli(
        &[
            "mission",
            "escape-earth",
            "--variant",
            "methalox",
            "--format",
            "json",
        ],
        "",
    );
    let (c2, o2, _) = run_cli(
        &[
            "mission",
            "escape-earth",
            "--variant",
            "methalox",
            "--format",
            "json",
            "--no-joke",
        ],
        "",
    );
    assert_eq!(c1, 0);
    assert_eq!(c2, 0);
    let j1: Value = serde_json::from_str(&o1).unwrap();
    let j2: Value = serde_json::from_str(&o2).unwrap();
    assert_eq!(j1["physics_sha256"], j2["physics_sha256"]);
    assert!(j1["humor_caption"].is_string());
    assert!(j2.get("humor_caption").is_none());
    assert_eq!(j1["ascent_orbit_achieved"], true);

    let (c_sr, o_sr, _) = run_cli(
        &[
            "mission",
            "escape-earth",
            "--variant",
            "silt-moonlet",
            "--format",
            "sr",
            "--no-joke",
        ],
        "",
    );
    assert_eq!(c_sr, 0);
    assert!(o_sr.contains("metres per second"));

    for (m, extra) in [
        ("containment", &["--pressure", "600000"][..]),
        ("15kt", &[][..]),
        ("planet-binding", &["--body", "moon"][..]),
    ] {
        let mut args = vec!["mission", "run", m, "--format", "json"];
        args.extend_from_slice(extra);
        let (cm, om, _) = run_cli(&args, "");
        assert_eq!(cm, 0, "failed mission {m}");
        let jm: Value = serde_json::from_str(&om).unwrap();
        assert_eq!(jm["schema"], "fart.mission.what-if/v1");
    }
    assert_ne!(run_cli(&["mission", "run", "unknown-mission"], "").0, 0);
}

#[test]
fn flow_viz_schlieren_replay_and_topography_cli_write_atomic_pngs() {
    let png_sch = temp_file("schlieren", "png");
    let _ = std::fs::remove_file(&png_sch);
    let p_str = png_sch.to_str().unwrap();

    let (c_sod, o_sod, _) = run_cli(
        &[
            "field",
            "schlieren",
            "--case",
            "sod-shock-tube",
            "--cells",
            "120",
            "--png",
            p_str,
            "--ascii",
        ],
        "",
    );
    assert_eq!(c_sod, 0);
    let js: Value = serde_json::from_str(&o_sod).unwrap();
    assert_eq!(js["schema"], "fart.field-schlieren/v1");
    assert_eq!(js["feature_provenance"], "computed-euler-density-gradient");
    assert!(js["ascii_preview"].as_str().unwrap().contains('\n'));
    let raw_png = std::fs::read(&png_sch).unwrap();
    assert_eq!(&raw_png[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

    // No-clobber rejects overwrite without --force; --force succeeds.
    assert_ne!(
        run_cli(
            &["field", "schlieren", "--case", "uniform", "--png", p_str],
            ""
        )
        .0,
        0
    );
    let (c_uni, o_uni, _) = run_cli(
        &[
            "field",
            "schlieren",
            "--case",
            "uniform",
            "--png",
            p_str,
            "--force",
        ],
        "",
    );
    assert_eq!(c_uni, 0);
    let ju: Value = serde_json::from_str(&o_uni).unwrap();
    assert_eq!(ju["max_gradient"], 0.0);
    let _ = std::fs::remove_file(&png_sch);

    let (c_rep, o_rep, _) = run_cli(&["field", "replay", "--frames", "12"], "");
    assert_eq!(c_rep, 0);
    let jr: Value = serde_json::from_str(&o_rep).unwrap();
    assert_eq!(jr["frames"].as_array().unwrap().len(), 12);

    let png_top = temp_file("topo", "png");
    let _ = std::fs::remove_file(&png_top);
    let (c_top, o_top, _) = run_cli(
        &[
            "bench",
            "topography",
            "--nx",
            "12",
            "--nt",
            "24",
            "--png",
            png_top.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(c_top, 0);
    let jt: Value = serde_json::from_str(&o_top).unwrap();
    assert!(
        jt["nonclaim"]
            .as_str()
            .unwrap()
            .contains("model-view-not-clinical-measurement")
    );
    let _ = std::fs::remove_file(&png_top);
}

#[test]
fn acoustics_lab_cli_and_mcp_cover_array_map_planetary_and_sofa_hrtf() {
    assert_eq!(run_cli(&["acoustics", "--help"], "").0, 0);
    let (ca, oa, _) = run_cli(&["acoustics", "array", "--freq", "2000", "--ascii"], "");
    assert_eq!(ca, 0);
    let ja: Value = serde_json::from_str(&oa).unwrap();
    assert!(ja["das_error_m"].as_f64().unwrap() < ja["rayleigh_resolution_m"].as_f64().unwrap());

    let (cm, om, _) = run_cli(
        &[
            "acoustics",
            "map",
            "--world",
            "mars-jezero",
            "--band-hz",
            "1000",
        ],
        "",
    );
    assert_eq!(cm, 0);
    let jm: Value = serde_json::from_str(&om).unwrap();
    assert!(
        jm["nonclaim"]
            .as_str()
            .unwrap()
            .contains("modeled-uncalibrated-spl")
    );

    let (_, mp_lo, _) = run_cli(
        &[
            "acoustics",
            "planetary",
            "--world",
            "mars-jezero",
            "--freq",
            "50",
        ],
        "",
    );
    let (_, mp_hi, _) = run_cli(
        &[
            "acoustics",
            "planetary",
            "--world",
            "mars-jezero",
            "--freq",
            "1000",
        ],
        "",
    );
    let v_lo: Value = serde_json::from_str(&mp_lo).unwrap();
    let v_hi: Value = serde_json::from_str(&mp_hi).unwrap();
    let step =
        v_hi["phase_speed_m_s"].as_f64().unwrap() - v_lo["phase_speed_m_s"].as_f64().unwrap();
    assert!((8.5..=11.5).contains(&step));

    let (ch, oh, _) = run_cli(&["acoustics", "hrtf", "--builtin", "--azimuth", "90"], "");
    assert_eq!(ch, 0);
    let jh: Value = serde_json::from_str(&oh).unwrap();
    assert_eq!(jh["mode"], "sofa-hrir");
    assert!(jh["expected_itd_s"].as_f64().unwrap() < -0.0005);

    let sofa_path = temp_file("hrtf", "json");
    let sofa_doc = serde_json::json!({
        "schema": "sofa.hrir-table/v1",
        "license": "Apache-2.0",
        "sample_rate_hz": 48000,
        "entries": [{
            "azimuth_deg": -90.0,
            "elevation_deg": 0.0,
            "left_ir": [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.8],
            "right_ir": [1.0, 0.0, 0.0, 0.0, 0.0]
        }]
    });
    std::fs::write(&sofa_path, sofa_doc.to_string()).unwrap();
    let (cs, os, _) = run_cli(
        &[
            "acoustics",
            "hrtf",
            "--sofa",
            sofa_path.to_str().unwrap(),
            "--azimuth",
            "-90",
        ],
        "",
    );
    let _ = std::fs::remove_file(&sofa_path);
    assert_eq!(cs, 0);
    let js_hrtf: Value = serde_json::from_str(&os).unwrap();
    assert!(js_hrtf["expected_itd_s"].as_f64().unwrap() > 0.0005);

    let mcp_in = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"mission_escape_earth","arguments":{"variant":"vacuum-air","no_joke":true}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"mission_what_if","arguments":{"mission":"planet-binding","body":"moon"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"field_schlieren","arguments":{"case":"sod-shock-tube","cells":80}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"acoustics_array","arguments":{"freq_hz":1800.0,"dipole_x":0.1}}}"#,
        "\n"
    );
    let (cmcp, omcp, _) = run_cli(&["mcp", "stdio"], mcp_in);
    assert_eq!(cmcp, 0);
    for line in omcp.lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        assert!(v.get("result").is_some(), "MCP call failed: {v}");
    }
}

#[test]
fn wave15_cli_formats_all_options_error_paths_and_mcp_rejections() {
    // 1. mission list & escape-earth full option matrix
    for fmt in ["json", "sr", "text"] {
        assert_eq!(run_cli(&["mission", "list", "--format", fmt], "").0, 0);
    }
    assert_eq!(
        run_cli(
            &[
                "mission",
                "escape-earth",
                "--origin",
                "earth",
                "--target",
                "orbit",
                "--gas",
                "flatus-mixture",
                "--temp",
                "310",
                "--pressure",
                "200000",
                "--ambient",
                "0",
                "--area-ratio",
                "4",
                "--stages",
                "2",
                "--eps",
                "0.08",
                "--dt",
                "0.5",
                "--payload",
                "70",
                "--predict",
                "1e6",
                "--format",
                "text"
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(&["mission", "escape-earth", "--format", "sr"], "").0,
        0
    );
    // 2. mission run text & sr & --no-joke across all three What-If missions
    for m in ["containment", "15kt", "planet-binding"] {
        for fmt in ["text", "sr"] {
            assert_eq!(run_cli(&["mission", "run", m, "--format", fmt], "").0, 0);
            assert_eq!(
                run_cli(&["mission", "run", m, "--format", fmt, "--no-joke"], "").0,
                0
            );
        }
    }
    assert_eq!(
        run_cli(
            &[
                "mission",
                "run",
                "15kt",
                "--predict",
                "1e-3",
                "--pressure",
                "1500"
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &["mission", "run", "planet-binding", "--body", "silt-moonlet"],
            ""
        )
        .0,
        0
    );

    // 3. acoustics flags & field / topography variants
    let png_a = temp_file("arr", "png");
    let png_m = temp_file("map", "png");
    let png_t = temp_file("topoforce", "png");
    for p in [&png_a, &png_m, &png_t] {
        let _ = std::fs::remove_file(p);
    }
    assert_eq!(
        run_cli(
            &[
                "acoustics",
                "array",
                "--x",
                "0.1",
                "--y",
                "0.2",
                "--dipole-x",
                "0.05",
                "--colormap",
                "cividis",
                "--png",
                png_a.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "acoustics",
                "map",
                "--world",
                "titan-cryo",
                "--band-hz",
                "500",
                "--grid",
                "16",
                "--colormap",
                "high-contrast",
                "--ascii",
                "--png",
                png_m.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "acoustics",
                "planetary",
                "--world",
                "everest-summit",
                "--freq",
                "440",
                "--distance",
                "5"
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &["acoustics", "hrtf", "--azimuth", "-45", "--elevation", "10"],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "field",
                "schlieren",
                "--case",
                "sod-shock-tube",
                "--flux",
                "rusanov",
                "--colormap",
                "viridis"
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(run_cli(&["field", "replay", "--legacy-sine"], "").0, 0);
    assert_eq!(
        run_cli(
            &[
                "bench",
                "topography",
                "--nx",
                "10",
                "--nt",
                "20",
                "--colormap",
                "grayscale",
                "--ascii",
                "--png",
                png_t.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    assert_eq!(
        run_cli(
            &[
                "bench",
                "topography",
                "--force",
                "--png",
                png_t.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    for p in [&png_a, &png_m, &png_t] {
        let _ = std::fs::remove_file(p);
    }

    // 4. Bare help routes & exhaustive CLI/MCP bad-flag / refusal coverage
    assert_eq!(run_cli(&["mission"], "").0, 0);
    assert_eq!(run_cli(&["acoustics"], "").0, 0);
    for bad in [
        &["mission", "bad"][..],
        &["mission", "list", "--bad"],
        &["mission", "list", "--format", "xml"],
        &["mission", "escape-earth", "--variant"],
        &["mission", "escape-earth", "--variant", "bad"],
        &["mission", "escape-earth", "--origin"],
        &["mission", "escape-earth", "--target"],
        &["mission", "escape-earth", "--gas"],
        &["mission", "escape-earth", "--temp", "abc"],
        &["mission", "escape-earth", "--pressure", "abc"],
        &["mission", "escape-earth", "--ambient", "abc"],
        &["mission", "escape-earth", "--area-ratio", "abc"],
        &["mission", "escape-earth", "--stages", "abc"],
        &["mission", "escape-earth", "--eps", "abc"],
        &["mission", "escape-earth", "--dt", "abc"],
        &["mission", "escape-earth", "--payload", "abc"],
        &["mission", "escape-earth", "--predict", "abc"],
        &["mission", "escape-earth", "--variant"],
        &[
            "mission",
            "escape-earth",
            "--variant",
            "cold-gas",
            "--variant",
            "vacuum-air",
        ],
        &["mission", "escape-earth", "--temp", "NaN"],
        &["mission", "escape-earth", "--bogus"],
        &["mission", "run"],
        &["mission", "run", "containment", "--predict", "abc"],
        &["mission", "run", "containment", "--body"],
        &["mission", "run", "containment", "--pressure", "abc"],
        &["mission", "run", "containment", "--bogus"],
        &["acoustics", "bad"],
        &["acoustics", "array", "--freq", "abc"],
        &["acoustics", "array", "--dipole-x", "abc"],
        &["acoustics", "array", "--dipole-x", "NaN"],
        &["acoustics", "array", "--freq", "inf"],
        &["acoustics", "array", "--x", "abc"],
        &["acoustics", "array", "--y", "abc"],
        &["acoustics", "array", "--colormap"],
        &["acoustics", "array", "--png"],
        &["acoustics", "array", "--bogus"],
        &["acoustics", "map", "--world"],
        &["acoustics", "map", "--band-hz", "abc"],
        &["acoustics", "map", "--grid", "abc"],
        &["acoustics", "map", "--colormap"],
        &["acoustics", "map", "--png"],
        &["acoustics", "map", "--world", "moon-vacuum"],
        &["acoustics", "map", "--bogus"],
        &["acoustics", "planetary", "--world"],
        &["acoustics", "planetary", "--freq", "abc"],
        &["acoustics", "planetary", "--distance", "abc"],
        &["acoustics", "planetary", "--bogus"],
        &["acoustics", "hrtf", "--sofa"],
        &["acoustics", "hrtf", "--sofa", "nonexistent-sofa-file.json"],
        &["acoustics", "hrtf", "--azimuth", "abc"],
        &["acoustics", "hrtf", "--elevation", "abc"],
        &["acoustics", "hrtf", "--bogus"],
        &["field", "schlieren", "--case"],
        &["field", "schlieren", "--cells", "abc"],
        &["field", "schlieren", "--flux", "bad"],
        &["field", "schlieren", "--colormap"],
        &["field", "schlieren", "--png"],
        &["field", "schlieren", "--bogus"],
        &["field", "replay", "--frames", "abc"],
        &["field", "replay", "--bogus"],
        &["bench", "topography", "--nx", "abc"],
        &["bench", "topography", "--nt", "abc"],
        &["bench", "topography", "--colormap"],
        &["bench", "topography", "--png"],
        &["bench", "topography", "--bogus"],
    ] {
        assert_ne!(run_cli(bad, "").0, 0, "expected error for {bad:?}");
    }

    let bad_sofa = temp_file("badsofa", "json");
    std::fs::write(
        &bad_sofa,
        r#"{"schema":"wrong","sample_rate_hz":48000,"entries":[]}"#,
    )
    .unwrap();
    assert_ne!(
        run_cli(
            &["acoustics", "hrtf", "--sofa", bad_sofa.to_str().unwrap()],
            ""
        )
        .0,
        0
    );

    // Passing override flags BEFORE --variant must preserve the overrides rather than clobbering them.
    let (co, oo, _) = run_cli(
        &[
            "mission",
            "escape-earth",
            "--stages",
            "3",
            "--origin",
            "moon",
            "--variant",
            "cold-gas",
        ],
        "",
    );
    assert_eq!(co, 0);
    let mo: Value = serde_json::from_str(&oo).unwrap();
    assert_eq!(mo["stages"], 3);
    assert_eq!(mo["origin"], "moon");
    let _ = std::fs::remove_file(&bad_sofa);

    let mcp_bad = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"mission_escape_earth","arguments":{"bogus":1}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"mission_escape_earth","arguments":{"stages":99}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"mission_escape_earth","arguments":{"no_joke":1}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"mission_what_if","arguments":{"bogus":1}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"mission_what_if","arguments":{"mission":"containment","pressure_pa":"bad"}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"field_schlieren","arguments":{"bogus":1}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"field_schlieren","arguments":{"cells":5}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"acoustics_array","arguments":{"bogus":1}}}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":9,"method":"tools/call","params":{"name":"acoustics_array","arguments":{"freq_hz":"bad"}}}"#,
        "\n"
    );
    let (cb, ob, _) = run_cli(&["mcp", "stdio"], mcp_bad);
    assert_eq!(cb, 0);
    for line in ob.lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["error"]["code"], -32602, "expected -32602: {v}");
    }
}
