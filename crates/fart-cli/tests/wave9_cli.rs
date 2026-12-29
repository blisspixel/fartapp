//! CLI integration tests for Wave 9: `field`, `surrogate`, `doctor`, `config`,
//! and `update`.

use std::ffi::OsString;
use std::io::Cursor;

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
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
fn wave9_field_surrogate_doctor_config_and_update_cli_work() {
    for topic in ["field", "surrogate", "doctor", "config", "update"] {
        assert_eq!(run_cli(&["help", topic]).0, 0);
        assert_eq!(run_cli(&[topic, "--help"]).0, 0);
    }

    let (cf, of, _) = run_cli(&[
        "field",
        "benchmark",
        "--name",
        "sod-shock-tube",
        "--flux",
        "hllc",
    ]);
    assert_eq!(cf, 0);
    assert!(of.contains("\"passed\":true"));
    assert_eq!(
        run_cli(&[
            "field",
            "benchmark",
            "--name",
            "acoustic-wave",
            "--flux",
            "rusanov"
        ])
        .0,
        0
    );
    assert_eq!(
        run_cli(&["field", "certify", "--rho", "15", "--points", "7"]).0,
        0
    );
    assert!(run_cli(&["field", "abi"]).1.contains("fart_field_cabi.h"));
    assert!(
        run_cli(&["field", "3d", "--dims", "6,6,6", "--steps", "4"])
            .1
            .contains("\"passed\":true")
    );
    assert!(
        run_cli(&["field", "mpi", "--nx", "16", "--ranks", "4", "--steps", "6"])
            .1
            .contains("\"verified\":true")
    );

    assert!(
        run_cli(&["surrogate", "card"])
            .1
            .contains("preregistered_baseline")
    );
    assert!(
        run_cli(&["surrogate", "predict", "--pi", "0.95", "--gamma", "1.4"])
            .1
            .contains("in_domain")
    );
    assert!(
        run_cli(&["surrogate", "predict", "--pi", "0.10", "--gamma", "1.4"])
            .1
            .contains("out_of_distribution_refused")
    );

    assert!(run_cli(&["doctor"]).1.contains("\"healthy\":true"));
    assert!(
        run_cli(&["doctor", "--view", "explorer"])
            .1
            .contains("Explorer View")
    );
    assert!(
        run_cli(&["doctor", "--view", "lab"])
            .1
            .contains("F.A.R.T. Lab Quick Run")
    );
    assert!(
        run_cli(&["doctor", "--view", "research"])
            .1
            .contains("fart.quick-pfft/v1")
    );

    for asset in ["show", "bash", "zsh", "fish", "powershell", "manpage"] {
        assert_eq!(run_cli(&["config", asset]).0, 0);
    }

    assert!(
        run_cli(&["update", "check"])
            .1
            .contains("tuf-ed25519-and-anti-rollback")
    );
    // Built-in self-check verifies Ed25519 signature cleanly; unsigned/invalid metadata is refused.
    let (cu, ou, _) = run_cli(&["update", "verify"]);
    assert_eq!(cu, 0, "built-in fart update verify self-check must pass");
    assert!(ou.contains("\"verified\":true"));
    assert!(ou.contains("\"cryptographic_signatures_verified\":true"));
    assert_ne!(run_cli(&["update", "verify", "--meta", "{}"]).0, 0);
    assert_ne!(run_cli(&["update", "verify", "--bogus"]).0, 0);
    let (cp, op, _) = run_cli(&["update", "policy"]);
    assert_eq!(cp, 0, "fart update policy must emit JSON agility policy");
    assert!(op.contains("fart.tuf-agility-policy/v1"));
    assert!(op.contains("ml-dsa-87"));
    assert!(op.contains("\"backend_status\":\"native-fips204-ml-dsa-87\""));
    assert!(op.contains("\"fips_validation_claimed\":false"));
    assert!(op.contains("\"min_tls_version\":\"1.3\""));
    assert_ne!(run_cli(&["update", "policy", "--extra"]).0, 0);

    for bad in [
        vec!["field", "bad"],
        vec!["field", "benchmark", "--flux", "bad"],
        vec!["field", "benchmark", "--bad"],
        vec!["field", "certify", "--rho", "100"],
        vec!["field", "certify", "--bad"],
        vec!["field", "3d", "--dims", "6,6"],
        vec!["field", "3d", "--dims", "6,bad,6,6"],
        vec!["field", "3d", "--steps", "0"],
        vec!["field", "3d", "--bad"],
        vec!["field", "mpi", "--nx", "0"],
        vec!["field", "mpi", "--nx", "bogus"],
        vec!["field", "mpi", "--nx", "100000000"],
        vec!["field", "mpi", "--ranks", "1"],
        vec!["field", "mpi", "--bad"],
        vec!["surrogate", "bad"],
        vec!["surrogate", "predict", "--bad"],
        vec!["doctor", "--view", "bad"],
        vec!["doctor", "--bogus"],
        vec!["config", "bad"],
        vec!["config", "show", "--extra"],
        vec!["update", "bad"],
        vec!["update", "check", "--extra"],
    ] {
        assert_ne!(run_cli(&bad).0, 0, "expected failure for {bad:?}");
    }
}

#[test]
fn root_help_and_completions_list_every_rust_command_in_parity_tsv() {
    let parity = std::fs::read_to_string("../../internal/cli/parity.tsv").expect("parity.tsv");
    let (_, root_help, _) = run_cli(&["--help"]);
    let (_, bash_comp, _) = run_cli(&["config", "bash"]);
    let mut checked = 0usize;
    for line in parity.lines().skip(1) {
        let cols: Vec<&str> = line.split('\t').collect();
        if cols.len() >= 2 && matches!(cols[1], "rust" | "both") {
            let cmd = cols[0];
            assert!(
                root_help.contains(&format!("  {cmd} ")),
                "root help missing Rust command `{cmd}`"
            );
            assert!(
                bash_comp.contains(cmd),
                "shell completions missing Rust command `{cmd}`"
            );
            checked += 1;
        }
    }
    assert!(
        checked >= 25,
        "parity.tsv check must cover all Rust commands, only checked {checked}"
    );
}

#[test]
fn round3_cli_qol_and_ergonomics_regressions() {
    // version --help & -V
    let (c_vh, o_vh, _) = run_cli(&["version", "--help"]);
    assert_eq!(c_vh, 0);
    assert!(o_vh.contains("fart version"));
    let (c_v, o_v, _) = run_cli(&["-V"]);
    assert_eq!(c_v, 0);
    assert!(o_v.contains("0.9.0-rc.15"));

    // a2a card rejects bogus args and handles --help
    assert_ne!(run_cli(&["a2a", "card", "--bogus"]).0, 0);
    assert_eq!(run_cli(&["a2a", "card", "--help"]).0, 0);

    // ensemble plan vs inspect differentiation
    let (c_ep, o_ep, _) = run_cli(&["ensemble", "plan", "--format", "json"]);
    assert_eq!(c_ep, 0);
    assert!(o_ep.contains("\"executed\":false"));
    let (c_ei, o_ei, _) = run_cli(&["ensemble", "inspect", "--format", "json"]);
    assert_eq!(c_ei, 0);
    assert!(o_ei.contains("fart.ensemble-inspect/v1"));

    // artifact verify is read-only; quick --wav rejects flag-eating
    assert_ne!(
        run_cli(&["artifact", "verify", "--output", "out.json"]).0,
        0
    );
    assert_ne!(run_cli(&["quick", "--wav", "--force"]).0, 0);

    // walk simulate rejects refine-only flags
    assert_ne!(
        run_cli(&["walk", "simulate", "--relative-tolerance", "1e-6", "-"]).0,
        0
    );

    // config bash gates on COMP_CWORD and avoids double trailing newline
    let (c_cb, o_cb, _) = run_cli(&["config", "bash"]);
    assert_eq!(c_cb, 0);
    assert!(o_cb.contains("COMP_CWORD -eq 1"));
    assert!(!o_cb.ends_with("\n\n"));
}

#[test]
fn downloaded_archive_checks_ed25519_signatures_digest_expiry_and_release_floor() {
    let root = std::env::temp_dir().join(format!("fart-verify-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let unsigned_meta = root.join("target.unsigned.json");
    let meta = root.join("target.json");
    let archive = root.join("download.zip");
    let seed = *b"cli-test-ed25519-pinned-seed-001";
    let wrong_seed = *b"cli-test-ed25519-unknown-seed002";
    let data = b"local release smoke test";
    let write_signed = |version: u64, expiry: u64, use_seed: &[u8; 32]| -> String {
        let targets = serde_json::json!({
            "expires_tick": expiry,
            "sha256": "440c00f441aa407ce4f16f6af40a133c62881dc02495ee36a1cbed3c0d44a3b3",
            "version": version
        });
        let targets_canon = serde_json_canonicalizer::to_string(&targets).unwrap();
        let targets_sha = fart_services::agent_play::sha256_hex(targets_canon.as_bytes());
        let snapshot = serde_json::json!({
            "expires_tick": expiry,
            "targets_sha256": targets_sha,
            "version": version
        });
        let snapshot_canon = serde_json_canonicalizer::to_string(&snapshot).unwrap();
        let snapshot_sha = fart_services::agent_play::sha256_hex(snapshot_canon.as_bytes());
        let document = serde_json::json!({
            "root": {"version": 1, "expires_tick": expiry},
            "timestamp": {"version": version, "expires_tick": expiry, "snapshot_sha256": snapshot_sha},
            "snapshot": snapshot,
            "targets": targets
        });
        std::fs::write(&unsigned_meta, document.to_string()).unwrap();
        let (signed, pk_hex, _) =
            fart_services::lab10::sign_tuf_update_bundle(&document.to_string(), use_seed).unwrap();
        std::fs::write(&meta, signed).unwrap();
        pk_hex
    };
    let pub_hex = write_signed(12, 4102444800, &seed);
    let verify_unsigned = || {
        run_cli(&[
            "update",
            "verify",
            "--meta",
            unsigned_meta.to_str().unwrap(),
            "--artifact",
            archive.to_str().unwrap(),
            "--pubkey",
            &pub_hex,
        ])
        .0
    };
    let verify_with_pin = |pk: &str| {
        run_cli(&[
            "update",
            "verify",
            "--meta",
            meta.to_str().unwrap(),
            "--artifact",
            archive.to_str().unwrap(),
            "--pubkey",
            pk,
        ])
    };
    // Missing archive fails
    assert_ne!(verify_with_pin(&pub_hex).0, 0);
    std::fs::write(&archive, data).unwrap();
    // Digest-valid bundle with missing signature fails
    assert_ne!(verify_unsigned(), 0);
    // Rollback (version 11 < 12) fails
    let pk11 = write_signed(11, 4102444800, &seed);
    assert_ne!(verify_with_pin(&pk11).0, 0);
    // Expired metadata fails
    let pk_exp = write_signed(12, 1, &seed);
    assert_ne!(verify_with_pin(&pk_exp).0, 0);
    // Valid signature + valid version + valid expiry + valid digest passes with cryptographic_signatures_verified=true
    let pk_ok = write_signed(12, 4102444800, &seed);
    let (code_ok, out_ok, _) = verify_with_pin(&pk_ok);
    assert_eq!(code_ok, 0);
    assert!(out_ok.contains("\"cryptographic_signatures_verified\":true"));
    // Valid signature from an unknown/unpinned key fails closed (both default built-in pins and mismatched --pubkey)
    let _wrong_pk = write_signed(12, 4102444800, &wrong_seed);
    assert_ne!(
        run_cli(&[
            "update",
            "verify",
            "--meta",
            meta.to_str().unwrap(),
            "--artifact",
            archive.to_str().unwrap(),
        ])
        .0,
        0
    );
    assert_ne!(verify_with_pin(&pk_ok).0, 0);
    // Tampered signature fails closed
    let pk_ok2 = write_signed(12, 4102444800, &seed);
    let mut doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&meta).unwrap()).unwrap();
    let s = doc["signatures"][0]["sig"].as_str().unwrap().to_owned();
    doc["signatures"][0]["sig"] =
        serde_json::Value::String(if let Some(rest) = s.strip_prefix('a') {
            format!("b{rest}")
        } else {
            format!("a{}", &s[1..])
        });
    std::fs::write(&meta, doc.to_string()).unwrap();
    assert_ne!(verify_with_pin(&pk_ok2).0, 0);
    // Valid order-independent flags (--artifact before --meta) succeed
    write_signed(12, 4102444800, &seed);
    assert_eq!(
        run_cli(&[
            "update",
            "verify",
            "--artifact",
            archive.to_str().unwrap(),
            "--meta",
            meta.to_str().unwrap(),
            "--pubkey",
            &pk_ok2,
        ])
        .0,
        0
    );
    // Missing metadata file produces open error (not inline JSON fallback).
    let (cm, _, em) = run_cli(&["update", "verify", "--meta", "nonexistent_tuf_meta.json"]);
    assert_ne!(cm, 0);
    assert!(em.contains("cannot open regular update file"));
    // Tampered payload fails closed
    std::fs::write(&archive, b"changed").unwrap();
    assert_ne!(verify_with_pin(&pk_ok2).0, 0);

    // `fart update sign --key-env` signs cleanly without taking private key in argv
    let cli_signed_out = root.join("cli-signed.json");
    let seed_hex: String = seed.iter().map(|b| format!("{b:02x}")).collect();
    let sign_proc = std::process::Command::new(env!("CARGO_BIN_EXE_fart"))
        .args([
            "update",
            "sign",
            "--meta",
            unsigned_meta.to_str().unwrap(),
            "--output",
            cli_signed_out.to_str().unwrap(),
            "--key-env",
            "FART_TEST_TUF_SIGNING_SEED",
        ])
        .env("FART_TEST_TUF_SIGNING_SEED", &seed_hex)
        .output()
        .expect("run fart update sign");
    assert!(
        sign_proc.status.success(),
        "sign stderr: {}",
        String::from_utf8_lossy(&sign_proc.stderr)
    );
    let os = String::from_utf8_lossy(&sign_proc.stdout);
    assert!(os.contains(&pk_ok2));
    // Re-writing without --force refuses clobbering
    assert_ne!(
        run_cli(&[
            "update",
            "sign",
            "--meta",
            unsigned_meta.to_str().unwrap(),
            "--output",
            cli_signed_out.to_str().unwrap(),
            "--key-env",
            "FART_TEST_TUF_SIGNING_SEED",
        ])
        .0,
        0
    );
    std::fs::write(&archive, data).unwrap();
    assert_eq!(
        run_cli(&[
            "update",
            "verify",
            "--meta",
            cli_signed_out.to_str().unwrap(),
            "--artifact",
            archive.to_str().unwrap(),
            "--pubkey",
            &pk_ok2,
        ])
        .0,
        0
    );
    std::fs::remove_dir_all(root).unwrap();
}
