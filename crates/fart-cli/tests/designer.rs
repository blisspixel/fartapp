//! Public contract for the desktop, MCP and command-line designer.
use serde_json::{Value, json};
use std::ffi::OsString;

fn invoke(args: &[&str], input: &str) -> (u8, String) {
    let mut out = vec![];
    let status = fart_cli::run(
        &args.iter().map(OsString::from).collect::<Vec<_>>(),
        &mut input.as_bytes(),
        &mut out,
        &mut std::io::sink(),
    );
    (status, String::from_utf8(out).unwrap())
}
fn valve(fields: &[&str]) -> Value {
    let mut args = vec!["bench", "design"];
    args.extend_from_slice(fields);
    let (code, s) = invoke(&args, "");
    assert_eq!(code, 0);
    serde_json::from_str(&s).unwrap()
}
#[test]
fn modes_and_separate_clocks() {
    let a = valve(&[]);
    let b = valve(&["200", "1", "930", "300", "72", "0.025", "0"]);
    let c = valve(&["200", "1", "930", "150", "72", "0.025", "8849"]);
    let summit = valve(&["200", "2", "930", "150", "144", "0.025", "8849"]);
    assert_eq!(a["t99_s"], b["t99_s"]);
    assert_eq!(a["modes_hz"], c["modes_hz"]);
    assert_ne!(a["wav_sha256"], b["wav_sha256"]);
    assert_ne!(a["wav_sha256"], c["wav_sha256"]);
    let f = a["drive_hz"].as_f64().unwrap();
    assert!((f - 106.93485391).abs() < 1e-6);
    assert!((f / b["drive_hz"].as_f64().unwrap() - 2_f64.sqrt()).abs() < 1e-12);
    assert!((a["ambient_equivalent_ml"].as_f64().unwrap() - 200. * 930. / 101325.).abs() < 1e-10);
    assert!((c["ambient_pa"].as_f64().unwrap() - 31438.94409).abs() < 0.01);
    assert!((c["t99_s"].as_f64().unwrap() - 0.21278294039).abs() < 1e-8);
    assert_eq!(summit["summit_goal"], true);
    assert_eq!(a["summit_goal"], false);
    assert_eq!(a["radiator"], "valve.two-mass-fsi/v1");
    assert_eq!(a["stability_verdict"], "limit-cycle");
    let motion = a["displacements_um"].as_array().unwrap();
    assert_eq!(
        motion.len() as u64,
        a["samples"].as_u64().unwrap().div_ceil(12)
    );
    let middle = &motion[motion.len() / 3..2 * motion.len() / 3];
    assert!(middle.iter().any(|x| x[0].as_i64().unwrap() > 15));
    assert!(middle.iter().any(|x| x[0].as_i64().unwrap() < 0));
    assert!(motion.iter().all(|pair| {
        pair.as_array()
            .unwrap()
            .iter()
            .all(|x| x.as_i64().unwrap() >= -140)
    }));

    let legacy = valve(&["--legacy-sine"]);
    assert_eq!(legacy["radiator"], "designer.driven-reed/v1");
    let legacy_motion = legacy["displacements_um"].as_array().unwrap();
    let legacy_middle = &legacy_motion[legacy_motion.len() / 3..2 * legacy_motion.len() / 3];
    assert!(legacy_middle.iter().any(|x| x[0].as_i64().unwrap() > 15));
    assert!(legacy_middle.iter().any(|x| x[0].as_i64().unwrap() < 0));
    assert!(legacy_motion.iter().all(|pair| {
        pair.as_array()
            .unwrap()
            .iter()
            .all(|x| x.as_i64().unwrap() >= -80)
    }));
}
#[test]
fn malformed_or_outside_design_is_refused() {
    for bad in ["-1", "9001", "inf", "NaN", "1e999", "planet"] {
        assert_eq!(
            invoke(
                &[
                    "bench", "design", "200", "1", "930", "150", "72", "0.025", bad
                ],
                ""
            ),
            (1, String::new())
        );
    }
    assert_eq!(invoke(&["bench", "design", "200"], "").0, 1);
    let path = std::env::temp_dir().join(format!("valve-{}.wav", std::process::id()));
    let doc = valve(&["--wav", path.to_str().unwrap()]);
    let raw = std::fs::read(&path).unwrap();
    assert_eq!(
        invoke(&["bench", "design", "--wav", path.to_str().unwrap()], "").0,
        1
    );
    assert_eq!(raw, std::fs::read(&path).unwrap());
    std::fs::remove_file(path).unwrap();
    assert_eq!(&raw[..4], b"RIFF");
    assert_eq!(raw.len() as u64, 44 + 2 * doc["samples"].as_u64().unwrap());
}
#[test]
fn mcp_matches_cli_with_optional_audio_and_no_write_authority() {
    let mut lines =
        String::from("{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n");
    for args in [
        json!({}),
        json!({"include_audio":true}),
        json!({"wav":"test.wav"}),
        json!({"mass_mg":"low"}),
        json!({"include_audio":1}),
        json!({"area_mm2":-1}),
    ] {
        lines += &format!(
            "{}\n",
            json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"valve_design","arguments":args}})
        );
    }
    let (code, s) = invoke(&["mcp", "stdio"], &lines);
    assert_eq!(code, 0);
    let parts: Vec<Value> = s
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(parts.len(), 6);
    let text = &parts[0]["result"]["content"];
    assert_eq!(text.as_array().unwrap().len(), 1);
    let reply: Value = serde_json::from_str(text[0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(reply["record_sha256"], valve(&[])["record_sha256"]);
    assert!(reply.get("displacements_um").is_none());
    let clip = &parts[1]["result"]["content"][1];
    assert_eq!(clip["mimeType"], "audio/wav");
    assert!(clip["data"].as_str().unwrap().starts_with("UklGR"));
    for error in &parts[2..] {
        assert_eq!(error["error"]["code"], -32602);
    }
}
