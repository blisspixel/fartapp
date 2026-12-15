//! End-to-end CLI tests for `fart archive` certified `.fart` operations.

use std::ffi::OsString;
use std::fs;
use std::io::Cursor;

use fart_cli::run;

fn invoke(args: &[&str], stdin_bytes: &[u8]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(stdin_bytes);
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = run(&os_args, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8(stdout).unwrap(),
        String::from_utf8(stderr).unwrap(),
    )
}

#[test]
fn archive_cli_capture_inspect_verify_replay_export_migrate_and_refusals() {
    let dir = std::env::temp_dir().join(format!("fart-cli-archive-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let out_path = dir.join("walk.fart");
    let export_path = dir.join("safe.fart");
    let legacy_path = dir.join("legacy.fartevidence");
    let migrated_path = dir.join("migrated.fart");

    let (code, out, err) = invoke(&["help", "archive"], b"");
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("fart.archive/v1"));

    let fixture = "../../testdata/walk/ordinary-low-pressure.json";
    let (code, out, err) = invoke(
        &[
            "archive",
            "capture",
            fixture,
            "--output",
            out_path.to_str().unwrap(),
            "--policy",
            "full-reconstruction",
        ],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"status\":\"captured\""));

    // Second capture without --force refuses
    let (code, _, err) = invoke(
        &[
            "archive",
            "capture",
            fixture,
            "--output",
            out_path.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(code, 1);
    assert!(err.contains("destination_exists"));

    // Capture with --force succeeds
    let (code, _, err) = invoke(
        &[
            "archive",
            "capture",
            fixture,
            "--output",
            out_path.to_str().unwrap(),
            "--force",
        ],
        b"",
    );
    assert_eq!(code, 0, "{err}");

    for op in ["inspect", "verify", "replay"] {
        let (code, out, err) = invoke(&["archive", op, out_path.to_str().unwrap()], b"");
        assert_eq!(code, 0, "{op}: {err}");
        assert!(out.contains("\"verified\":true"));
        assert!(out.contains("\"claims_recurrence\":false"));
    }

    // Export privacy-safe
    let (code, out, err) = invoke(
        &[
            "archive",
            "export",
            out_path.to_str().unwrap(),
            "--output",
            export_path.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"privacy_safe\":true"));

    // Migrate legacy .fartevidence with verified base64/byte_length/sha256 envelopes
    let req_raw = br#"{"schema":"fart.walk-case/v0alpha1"}"#;
    let rep_raw = br#"{"status":"predicted"}"#;
    let req_b64 = "eyJzY2hlbWEiOiJmYXJ0LndhbGstY2FzZS92MGFscGhhMSJ9";
    let rep_b64 = "eyJzdGF0dXMiOiJwcmVkaWN0ZWQifQ==";
    let req_sha = fart_services::agent_play::sha256_hex(req_raw);
    let rep_sha = fart_services::agent_play::sha256_hex(rep_raw);
    let legacy_doc = format!(
        r#"{{"schema":"fart.walk-evidence/v0alpha1","request":{{"byte_length":{},"sha256":"{req_sha}","base64":"{req_b64}"}},"report":{{"byte_length":{},"sha256":"{rep_sha}","base64":"{rep_b64}"}}}}"#,
        req_raw.len(),
        rep_raw.len()
    );
    fs::write(&legacy_path, &legacy_doc).unwrap();
    let (code, out, err) = invoke(
        &[
            "archive",
            "migrate",
            legacy_path.to_str().unwrap(),
            "--output",
            migrated_path.to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("\"status\":\"migrated\""));
    // Second migrate with --force succeeds cleanly
    let (code, _, err) = invoke(
        &[
            "archive",
            "migrate",
            legacy_path.to_str().unwrap(),
            "--output",
            migrated_path.to_str().unwrap(),
            "--force",
        ],
        b"",
    );
    assert_eq!(code, 0, "{err}");
    // Forged legacy .fartevidence without envelope digests must fail
    let forged_path = dir.join("forged.fartevidence");
    fs::write(
        &forged_path,
        r#"{"schema":"fart.walk-evidence/v0alpha1","request":{"sha256":"abc"},"report":{"status":"predicted"}}"#,
    )
    .unwrap();
    let (code, _, _) = invoke(
        &[
            "archive",
            "migrate",
            forged_path.to_str().unwrap(),
            "--output",
            dir.join("forged.fart").to_str().unwrap(),
        ],
        b"",
    );
    assert_eq!(code, 1);

    // Refusals
    let (code, _, _) = invoke(&["archive", "bogus"], b"");
    assert_eq!(code, 1);
    let (code, _, _) = invoke(&["archive", "verify", "missing.fart"], b"");
    assert_eq!(code, 1);
    let (code, _, _) = invoke(&["archive", "capture"], b"");
    assert_eq!(code, 1);

    let _ = fs::remove_dir_all(&dir);
}
