//! CLI integration tests for Wave 7: `symphony`, `radio`, `mcp`, and `a2a`.

use std::ffi::OsString;
use std::io::Cursor;
use std::time::{SystemTime, UNIX_EPOCH};

fn run_cli_stdin(args: &[&str], input: &[u8]) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(input.to_vec());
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
fn wave7_symphony_radio_mcp_and_a2a_cli_routes_work() {
    for topic in ["symphony", "radio", "mcp", "a2a"] {
        let (c, o, _) = run_cli_stdin(&["help", topic], b"");
        assert_eq!(c, 0, "help {topic}");
        assert!(!o.is_empty());
        let (c2, _, _) = run_cli_stdin(&[topic, "--help"], b"");
        assert_eq!(c2, 0, "{topic} --help");
    }

    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave7-cli-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let wav = dir.join("ident.wav");
    let wav_s = wav.to_string_lossy().into_owned();

    let (ci, oi, _) = run_cli_stdin(
        &[
            "symphony",
            "ident",
            "--sample-rate",
            "8000",
            "--wav",
            &wav_s,
            "--format=json",
        ],
        b"",
    );
    assert_eq!(ci, 0);
    assert!(oi.contains("pressure-standard.v1"));
    assert!(wav.is_file());

    let (cs, os, _) = run_cli_stdin(
        &[
            "symphony",
            "score",
            "--mode",
            "concert",
            "--piece",
            "fugue",
            "--tuning",
            "440",
            "--sample-rate",
            "8000",
            "--wav",
            &wav_s,
            "--force",
            "--format",
            "text",
        ],
        b"",
    );
    assert_eq!(cs, 0);
    assert!(os.contains("similarity-fugue/v1"));

    let (crl, orl, _) = run_cli_stdin(&["radio", "list"], b"");
    assert_eq!(crl, 0);
    assert!(orl.contains("Drift 93.7"));
    let (crt, ort, _) = run_cli_stdin(
        &["radio", "tune", "--station", "night-side", "--seed", "1061"],
        b"",
    );
    assert_eq!(crt, 0);
    assert!(ort.contains("Night Side 106.1"));

    let (cmd, omd, _) = run_cli_stdin(&["mcp", "describe"], b"");
    assert_eq!(cmd, 0);
    assert!(omd.contains("2026-07-28"));

    let mcp_in = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"server/discover\"}\n\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\",\"params\":{\"_meta\":{\"io.modelcontextprotocol/protocolVersion\":\"2026-07-28\"}}}\n";
    let (cms, oms, _) = run_cli_stdin(&["mcp", "stdio"], mcp_in);
    assert_eq!(cms, 0);
    assert!(oms.contains("fart-lab-mcp"));
    assert!(oms.contains("\"stateless\":true"));
    assert!(oms.contains("reference_inspect"));

    let (cac, oac, _) = run_cli_stdin(&["a2a", "card"], b"");
    assert_eq!(cac, 0);
    assert!(oac.contains("\"protocolVersion\":\"1.0\""));

    let (cat, oat, _) = run_cli_stdin(
        &[
            "a2a",
            "task",
            "--method",
            "tasks/sendSubscribe",
            "--challenge",
            "G0",
            "--overpressure",
            "930",
        ],
        b"",
    );
    assert_eq!(cat, 0);
    assert!(oat.contains("\"passed\":true"));

    for bad in [
        vec!["symphony", "bad"],
        vec!["symphony", "score", "--mode", "bad"],
        vec!["symphony", "score", "--piece", "bad"],
        vec!["symphony", "score", "--bad"],
        vec!["radio", "bad"],
        vec!["radio", "tune", "--seed", "bad"],
        vec!["radio", "tune", "--bad"],
        vec!["mcp", "bad"],
        vec!["a2a", "bad"],
        vec!["a2a", "task", "--bad"],
    ] {
        let (code, _, _) = run_cli_stdin(&bad, b"");
        assert_ne!(code, 0, "expected failure for {bad:?}");
    }

    let _ = std::fs::remove_dir_all(&dir);
}
