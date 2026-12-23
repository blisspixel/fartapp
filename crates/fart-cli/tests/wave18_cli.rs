//! Wave 18 CLI integration tests for `fart catalog` and `fart tui --workspaces` (#110).

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;

use fart_services::workspace_catalog::WorkspaceId;
use serde_json::Value;

fn run(args: &[&str]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = fart_cli::run(&os_args, &mut &b""[..], &mut out, &mut err);
    (
        code,
        String::from_utf8(out).expect("utf8 stdout"),
        String::from_utf8(err).expect("utf8 stderr"),
    )
}

#[test]
fn catalog_covers_every_parity_tsv_command_across_text_json_and_sr() {
    let (code, json_out, err) = run(&["catalog", "--format", "json"]);
    assert_eq!(code, 0, "{err}");
    assert!(err.is_empty());
    let doc: Value = serde_json::from_str(&json_out).expect("valid json");
    assert_eq!(doc["schema"], "fart.catalog/v1");
    assert_eq!(doc["workspace_count"], 5);

    let listed: BTreeSet<String> = doc["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["command"].as_str().unwrap().to_owned())
        .collect();
    let parity: BTreeSet<String> = include_str!("../../../internal/cli/parity.tsv")
        .lines()
        .filter_map(|line| {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                None
            } else {
                t.split('\t').next().map(str::to_owned)
            }
        })
        .collect();
    assert_eq!(
        listed, parity,
        "catalog must exactly match internal/cli/parity.tsv"
    );

    // Workspace filter works cleanly in text, json, and sr modes.
    for ws in WorkspaceId::ALL {
        let (c_t, out_t, _) = run(&["catalog", "--workspace", ws.as_str()]);
        assert_eq!(c_t, 0);
        assert!(out_t.contains(ws.title()));

        let (c_j, out_j, _) = run(&["catalog", "--workspace", ws.as_str(), "--format", "json"]);
        assert_eq!(c_j, 0);
        let fdoc: Value = serde_json::from_str(&out_j).unwrap();
        assert_eq!(fdoc["workspace_filter"], ws.as_str());
        assert_eq!(fdoc["workspace_count"], 1);
    }

    let (c_sr, out_sr, _) = run(&["catalog", "--format", "sr"]);
    assert_eq!(c_sr, 0);
    assert!(out_sr.contains("Command Catalog Screen-Reader View"));
    assert!(!out_sr.contains('\x1b'));

    // Golden snapshot assertions (#110) covering text, JSON, and screen-reader catalog surfaces.
    let (c_txt, out_txt, _) = run(&["catalog"]);
    assert_eq!(c_txt, 0);
    assert!(!out_txt.contains('\x1b'));
    let catalog_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("testdata")
        .join("catalog");
    let norm = |s: String| s.replace("\r\n", "\n");
    assert_eq!(
        norm(out_txt),
        norm(std::fs::read_to_string(catalog_dir.join("catalog.txt")).expect("read catalog.txt"))
    );
    assert_eq!(
        norm(json_out),
        norm(std::fs::read_to_string(catalog_dir.join("catalog.json")).expect("read catalog.json"))
    );
    assert_eq!(
        norm(out_sr),
        norm(
            std::fs::read_to_string(catalog_dir.join("catalog.sr.txt"))
                .expect("read catalog.sr.txt")
        )
    );

    let (c_h, out_h, _) = run(&["catalog", "--help"]);
    assert_eq!(c_h, 0);
    assert!(out_h.contains("Usage:"));

    let (c_tui_ws, out_tui_ws, _) = run(&[
        "tui",
        "--workspaces",
        "--width",
        "100",
        "--height",
        "24",
        "--ascii",
    ]);
    assert_eq!(c_tui_ws, 0);
    assert!(out_tui_ws.contains("Five Task Workspaces"));

    let (c_tui_imp, out_tui_imp, _) = run(&[
        "tui",
        "--scene",
        "rp1",
        "--units",
        "imperial",
        "--screen-reader",
    ]);
    assert_eq!(c_tui_imp, 0);
    assert!(out_tui_imp.contains("units=imperial") && out_tui_imp.contains("psi (gauge)"));

    for bad in [
        vec!["catalog", "--workspace"],
        vec!["catalog", "--workspace", "bogus"],
        vec!["catalog", "--format", "yaml"],
        vec!["catalog", "--unknown"],
        vec!["tui", "--units", "furlongs"],
        vec!["tui", "--live", "--units", "bad"],
        vec!["doctor", "--repo-check", "--format", "yaml"],
        vec!["doctor", "--rust-coverage"],
    ] {
        let (bc, _, _) = run(&bad);
        assert_eq!(bc, 1, "expected exit 1 for {bad:?}");
    }

    // Exercise `fart doctor --repo-check` cleanly against the real repository (#92).
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..");
    let root_str = repo_root.to_str().unwrap();
    let (dc, d_out, d_err) = run(&["doctor", "--repo-check", "--root", root_str]);
    assert_eq!(dc, 0, "doctor --repo-check failed: {d_err}\n{d_out}");
    assert!(d_out.contains("local Markdown links verified:"));

    let (dcj, dj_out, _) = run(&[
        "doctor",
        "--repo-check",
        "--root",
        root_str,
        "--format",
        "json",
    ]);
    assert_eq!(dcj, 0);
    let rdoc: Value = serde_json::from_str(&dj_out).unwrap();
    assert_eq!(rdoc["schema"], "fart.repoquality-report/v1");
    assert_eq!(rdoc["passed"], true);
}
