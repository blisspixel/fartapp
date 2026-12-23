//! Wave 12 CLI, MCP (18 tools), persistent worker, declarative worksheet DAG,
//! and `fart ask --dry-run` unification tests covering multi-stage ascent,
//! universal Lambert interplanetary porkchop transfers, and nozzle P0/Pb sweeps.

use std::ffi::OsString;
use std::io::Cursor;

use serde_json::{Value, json};

fn run_fart(args: &[&str]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::<u8>::new();
    let mut stderr = Vec::<u8>::new();
    let code = fart_cli::run(&os_args, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn run_fart_stdin(args: &[&str], input: &str) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(input.as_bytes().to_vec());
    let mut stdout = Vec::<u8>::new();
    let mut stderr = Vec::<u8>::new();
    let code = fart_cli::run(&os_args, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn propulsion_launch_transfer_and_sweep_cli_roundtrip() {
    let (code, out, err) = run_fart(&["propulsion", "list"]);
    assert_eq!(code, 0, "stderr={err}");
    let list: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(list["vehicle_count"], 4);
    assert_eq!(list["planet_count"], 4);

    for vehicle in [
        "earth-leo-two-stage",
        "mars-ascent-vehicle",
        "lunar-ascent-stage",
        "silt-seed-hopper",
    ] {
        let (c, o, e) = run_fart(&["propulsion", "launch", vehicle]);
        assert_eq!(c, 0, "{vehicle}: {e}");
        let doc: Value = serde_json::from_str(&o).unwrap();
        assert_eq!(doc["schema"], "fart.propulsion-launch/v1");
        assert_eq!(doc["orbit"]["orbit_achieved"], true, "{vehicle} orbit");
        assert!(doc["record_sha256"].as_str().unwrap().len() == 64);
    }

    // Override pitch kick & target alt cleanly
    let (c, o, e) = run_fart(&[
        "propulsion",
        "launch",
        "earth-leo-two-stage",
        "--pitch-kick-deg",
        "10.0",
        "--target-alt-m",
        "220000",
    ]);
    assert_eq!(c, 0, "stderr={e}");
    let doc: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(doc["vehicle"]["pitch_kick_deg"], 10.0);

    // Interplanetary Lambert transfer + 9x9 porkchop
    let (c, o, e) = run_fart(&["propulsion", "transfer", "earth", "mars"]);
    assert_eq!(c, 0, "stderr={e}");
    let tr: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(tr["schema"], "fart.propulsion-transfer/v1");
    assert_eq!(tr["porkchop"]["cells"].as_array().unwrap().len(), 81);
    let c3 = tr["transfer"]["departure_c3_km2_s2"].as_f64().unwrap();
    assert!((c3 - 8.67).abs() < 0.25, "Earth->Mars C3={c3}");

    // Off-Hohmann hyperbolic/fast transfer
    let (c, o, e) = run_fart(&[
        "propulsion",
        "transfer",
        "earth",
        "mars",
        "--tof-days",
        "180",
        "--transfer-angle-deg",
        "155",
    ]);
    assert_eq!(c, 0, "stderr={e}");
    let fast: Value = serde_json::from_str(&o).unwrap();
    assert!(
        fast["transfer"]["total_dv_m_s"].as_f64().unwrap()
            > tr["transfer"]["total_dv_m_s"].as_f64().unwrap()
    );

    // Nozzle P0/Pb shock sweep
    let (c, o, e) = run_fart(&["propulsion", "sweep", "shock-inside-bell", "--steps", "9"]);
    assert_eq!(c, 0, "stderr={e}");
    let sw: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(sw["step_count"], 9);
    let regimes: Vec<&str> = sw["frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["regime"]["id"].as_str().unwrap())
        .collect();
    assert!(regimes.contains(&"shock-inside-nozzle"), "{regimes:?}");
    assert!(
        regimes.contains(&"underexpanded-prandtl-meyer"),
        "{regimes:?}"
    );
}

#[test]
fn mcp_18_tools_worker_worksheet_and_ask_unification() {
    // 1. MCP tools/list exposes all 20 read-only tools and each new tool executes cleanly.
    let list_req = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
    let list_resp: Value =
        serde_json::from_str(&fart_services::agent_play::handle_mcp_jsonrpc(list_req)).unwrap();
    let tools = list_resp["result"]["tools"].as_array().unwrap();
    assert_eq!(
        tools.len(),
        27,
        "expected 27 MCP tools, got {}",
        tools.len()
    );

    let mcp_calls = [
        json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"propulsion_mission","arguments":{"body":"earth","dry_mass_kg":10000.0,"propellant_mass_kg":30000.0,"specific_impulse_s":380.0}}}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"propulsion_realgas","arguments":{"gas":"co2","temperature_k":310.0,"pressure_pa":7000000.0}}}),
        json!({"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"propulsion_launch","arguments":{"vehicle":"mars-ascent-vehicle"}}}),
        json!({"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"propulsion_transfer","arguments":{"from":"earth","to":"mars"}}}),
        json!({"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"bench_bellows","arguments":{"volume_ml":200.0,"final_volume_ml":100.0,"area_mm2":1.0,"overpressure_pa":930.0}}}),
        json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"bench_spectrum","arguments":{"volume_ml":100.0,"area_mm2":1.0,"cd":0.8,"overpressure_pa":930.0}}}),
    ];
    for req in mcp_calls {
        let resp: Value = serde_json::from_str(&fart_services::agent_play::handle_mcp_jsonrpc(
            &req.to_string(),
        ))
        .unwrap();
        assert!(resp.get("error").is_none(), "MCP error for {req}: {resp}");
        assert!(resp["result"]["content"][0]["text"].as_str().is_some());
    }

    // Reject unknown argument on new MCP tools
    let bad_mcp = json!({"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"propulsion_launch","arguments":{"vehicle":"earth-leo-two-stage","evil":1}}});
    let bad_resp: Value = serde_json::from_str(&fart_services::agent_play::handle_mcp_jsonrpc(
        &bad_mcp.to_string(),
    ))
    .unwrap();
    assert!(bad_resp.get("error").is_some());

    // 2. Persistent worker handles eval_launch and eval_transfer
    let worker_in = concat!(
        "{\"schema\":\"fart.worker-request/v1\",\"seq\":1,\"op\":\"ping\"}\n",
        "{\"schema\":\"fart.worker-request/v1\",\"seq\":2,\"op\":\"eval_launch\",\"vehicle\":\"lunar-ascent-stage\"}\n",
        "{\"schema\":\"fart.worker-request/v1\",\"seq\":3,\"op\":\"eval_transfer\",\"from\":\"earth\",\"to\":\"venus\"}\n",
        "{\"schema\":\"fart.worker-request/v1\",\"seq\":4,\"op\":\"shutdown\"}\n"
    );
    let (wc, wo, we) = run_fart_stdin(&["worker"], worker_in);
    assert_eq!(wc, 0, "worker err: {we}");
    let lines: Vec<Value> = wo
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[1]["result"]["orbit"]["orbit_achieved"], true);
    assert_eq!(
        lines[2]["result"]["porkchop"]["cells"]
            .as_array()
            .unwrap()
            .len(),
        81
    );

    // 3. Declarative worksheet DAG chains universe -> nozzle -> mission -> launch -> transfer -> assert
    let sheet = json!({
        "schema": "fart.worksheet/v1",
        "title": "Wave 12 Unified Propulsion & Multiverse DAG",
        "cells": [
            { "id": "u", "kind": "universe", "universe": "earth-standard" },
            { "id": "nz", "kind": "nozzle", "scenario": "vacuum-methalox-upper" },
            { "id": "ms", "kind": "mission", "body": "earth", "dry_mass_kg": 10000.0, "propellant_mass_kg": 30000.0, "specific_impulse_s": "@nz.performance.specific_impulse_s" },
            { "id": "ln", "kind": "launch", "vehicle": "earth-leo-two-stage" },
            { "id": "tr", "kind": "transfer", "from": "earth", "to": "mars" },
            { "id": "chk_isp", "kind": "assert", "actual": "@nz.performance.specific_impulse_s", "op": "gt", "expected": 350.0 },
            { "id": "chk_dv", "kind": "assert", "actual": "@ms.vehicle.delta_v_available_m_s", "op": "gt", "expected": 4500.0 },
            { "id": "chk_pe", "kind": "assert", "actual": "@ln.orbit.final_periapsis_altitude_m", "op": "gt", "expected": 120000.0 },
            { "id": "chk_c3", "kind": "assert", "actual": "@tr.transfer.departure_c3_km2_s2", "op": "approx", "expected": 8.67, "tolerance": 0.25 }
        ]
    });
    let (sc, so, se) = run_fart_stdin(&["bench", "worksheet"], &sheet.to_string());
    assert_eq!(sc, 0, "worksheet err: {se}");
    let ws: Value = serde_json::from_str(&so).unwrap();
    assert_eq!(ws["all_assertions_passed"], true);
    assert_eq!(ws["assertions_passed"], 4);

    // 4. `fart ask --dry-run` recognizes Wave 8-12 intents cleanly
    for (prompt, expected_family) in [
        (
            "Plan an Earth to Mars interplanetary porkchop transfer",
            "propulsion-transfer",
        ),
        (
            "Simulate a multi-stage rocket launch with Max-Q",
            "propulsion-launch",
        ),
        (
            "Analyze a De Laval nozzle with a standing normal shock",
            "propulsion-nozzle",
        ),
        (
            "Inspect Planck scales in a multiverse with smaller c",
            "universe",
        ),
        ("Convert 930 Pa_g to absolute Pa", "calc"),
        ("Preview the planetary voices soundboard", "soundboard"),
    ] {
        let (ac, ao, ae) = run_fart(&["ask", "--dry-run", prompt]);
        assert_eq!(ac, 0, "ask failed on '{prompt}': {ae}");
        let rec: Value = serde_json::from_str(&ao).unwrap();
        assert_eq!(rec["proposed_family"], expected_family, "prompt='{prompt}'");
    }
}

#[test]
fn round7_mcp_and_worksheet_security_regressions() {
    // 1. Worksheet heavy-cell budget caps `universe` and `nozzle` cells (MAX_HEAVY_CELLS = 8)
    let mut cells = Vec::new();
    for i in 0..9 {
        cells.push(
            json!({ "id": format!("u{i}"), "kind": "universe", "universe": "earth-standard" }),
        );
    }
    let heavy_sheet = json!({
        "schema": "fart.worksheet/v1",
        "title": "Overbudget",
        "cells": cells
    });
    let (sc, _, se) = run_fart_stdin(&["bench", "worksheet"], &heavy_sheet.to_string());
    assert_ne!(sc, 0);
    assert!(se.contains("heavy solver cell budget"), "stderr={se}");

    // 2. Worksheet error strips BiDi overrides before echoing to stderr
    let bidi_sheet = json!({
        "schema": "fart.worksheet/v1",
        "title": "BiDi",
        "cells": [
            { "id": "c1", "kind": "evil\u{202E}kind" }
        ]
    });
    let (bc, _, be) = run_fart_stdin(&["bench", "worksheet"], &bidi_sheet.to_string());
    assert_ne!(bc, 0);
    assert!(!be.contains('\u{202E}'));

    // 3. `mcp_requests_audio` counts both `bench_spectrum` and `bench_worksheet` (with bench/design cells)
    //    against the 8-call audio synthesis DoS budget in `fart mcp stdio`.
    let spec_req = json!({
        "jsonrpc": "2.0",
        "id": 10,
        "method": "tools/call",
        "params": {
            "name": "bench_spectrum",
            "arguments": { "volume_ml": 100.0, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0 }
        }
    });
    let ws_audio_req = json!({
        "jsonrpc": "2.0",
        "id": 11,
        "method": "tools/call",
        "params": {
            "name": "bench_worksheet",
            "arguments": {
                "worksheet": {
                    "schema": "fart.worksheet/v1",
                    "title": "audio-cell",
                    "cells": [
                        { "id": "b1", "kind": "bench", "volume_ml": 100.0, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0 }
                    ]
                }
            }
        }
    });
    assert!(fart_services::agent_play::mcp_requests_audio(
        &spec_req.to_string()
    ));
    assert!(fart_services::agent_play::mcp_requests_audio(
        &ws_audio_req.to_string()
    ));
    let mut mcp_stdin = String::new();
    for _ in 0..5 {
        mcp_stdin.push_str(&spec_req.to_string());
        mcp_stdin.push('\n');
    }
    for _ in 0..4 {
        mcp_stdin.push_str(&ws_audio_req.to_string());
        mcp_stdin.push('\n');
    }
    let (mc, _, me) = run_fart_stdin(&["mcp", "stdio"], &mcp_stdin);
    assert_ne!(mc, 0, "9 audio-synthesizing MCP calls must trip budget");
    assert!(
        me.contains("audio tool call budget"),
        "expected audio tool call budget error, got stderr={me}"
    );

    // 4. Heavy compute MCP tools (`sobol_sensitivity`, `study_eval`) enforce cumulative session budget.
    let sobol_req = json!({
        "jsonrpc": "2.0",
        "id": 20,
        "method": "tools/call",
        "params": {
            "name": "sobol_sensitivity",
            "arguments": { "observable": "t99_s", "samples": 16 }
        }
    });
    let mut heavy_stdin = String::new();
    for _ in 0..9 {
        heavy_stdin.push_str(&sobol_req.to_string());
        heavy_stdin.push('\n');
    }
    let (hc, _, he) = run_fart_stdin(&["mcp", "stdio"], &heavy_stdin);
    assert_ne!(hc, 0, "9 heavy compute MCP calls must trip budget");
    assert!(
        he.contains("heavy compute tool budget"),
        "expected heavy compute budget error, got stderr={he}"
    );
}
