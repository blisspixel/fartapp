//! CLI, worker, and MCP stdio integration tests for Wave C3 (#114, #115, #116, #117, #119).

use std::ffi::OsString;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

fn run_cli(args: &[&str], stdin_data: &str) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(stdin_data.as_bytes().to_vec());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = fart_cli::run(&os, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn temp_path(stem: &str, ext: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "fartapp-wave17-{}-{}-{}.{}",
        std::process::id(),
        stem,
        id,
        ext
    ))
}

#[test]
fn batch_cli_cache_resume_atomic_output_worker_eval_batch_and_mcp_study_eval() {
    assert_eq!(run_cli(&["help", "batch"], "").0, 0);
    assert_eq!(run_cli(&["batch", "--help"], "").0, 0);

    let cache = temp_path("batch-cache", "jsonl");
    let out_json = temp_path("batch-out", "json");

    let (c1, o1, e1) = run_cli(
        &[
            "batch",
            "--count",
            "128",
            "--sampler",
            "sobol",
            "--observable",
            "t99_s",
            "--mode",
            "physics",
            "--seed",
            "7",
            "--threads",
            "2",
            "--block-size",
            "64",
            "--cache",
            cache.to_str().unwrap(),
            "--output",
            out_json.to_str().unwrap(),
        ],
        "",
    );
    assert_eq!(c1, 0, "stderr={e1}");
    let v1: Value = serde_json::from_str(&o1).unwrap();
    assert_eq!(v1["rows_evaluated"], 128);
    assert_eq!(v1["cache_hits"], 0);
    assert!(cache.exists() && out_json.exists());

    // Second run with same cache gets 100% cache hits and matches batch_digest; --output respects no-clobber unless --force
    assert_ne!(
        run_cli(
            &[
                "batch",
                "--count",
                "128",
                "--seed",
                "7",
                "--output",
                out_json.to_str().unwrap(),
            ],
            ""
        )
        .0,
        0
    );
    let (c2, o2, e2) = run_cli(
        &[
            "batch",
            "--count",
            "128",
            "--sampler",
            "sobol",
            "--observable",
            "t99_s",
            "--seed",
            "7",
            "--threads",
            "4",
            "--block-size",
            "64",
            "--cache",
            cache.to_str().unwrap(),
            "--output",
            out_json.to_str().unwrap(),
            "--force",
        ],
        "",
    );
    assert_eq!(c2, 0, "stderr={e2}");
    let v2: Value = serde_json::from_str(&o2).unwrap();
    assert_eq!(v2["cache_hits"], 128);
    assert_eq!(v1["batch_digest"], v2["batch_digest"]);

    // Full mode without spectrogram + tolerance early stop
    let (cf, of, _) = run_cli(
        &[
            "batch",
            "--count",
            "128",
            "--mode",
            "full",
            "--tolerance",
            "0.4",
            "--block-size",
            "64",
        ],
        "",
    );
    assert_eq!(cf, 0);
    let vf: Value = serde_json::from_str(&of).unwrap();
    assert_eq!(vf["stopped_on_tolerance"], true);

    // Worker eval_batch with explicit rows & design + shutdown
    let worker_in = concat!(
        r#"{"seq":1,"op":"eval_batch","rows":[[100,1.0,0.8,930],[120,1.1,0.75,1100]]}"#,
        "\n",
        r#"{"seq":2,"op":"eval_batch","count":64,"sampler":"philox","seed":5,"threads":2}"#,
        "\n",
        r#"{"seq":3,"op":"shutdown"}"#,
        "\n"
    );
    let (cw, ow, _) = run_cli(&["worker"], worker_in);
    assert_eq!(cw, 0);
    let lines: Vec<Value> = ow
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines[0]["status"], "ok");
    assert_eq!(lines[0]["result"]["rows_evaluated"], 2);
    assert_eq!(lines[1]["status"], "ok");
    assert_eq!(lines[1]["result"]["rows_evaluated"], 64);

    // MCP stdio study_eval single bounded call
    let mcp_in = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"study_eval","arguments":{"design":{"sampler":"sobol","observable":"t99_s","total_blocks":2,"block_size":64,"seed":9,"threads":2},"from_block":0,"blocks":1}}}"#,
        "\n"
    );
    let (cm, om, _) = run_cli(&["mcp", "stdio"], mcp_in);
    assert_eq!(cm, 0);
    assert!(om.contains("fart.study-eval-reply/v1") && om.contains("unverified"));

    // Bad flags coverage
    for bad in [
        &["batch", "--count", "abc"][..],
        &["batch", "--count", "0"],
        &["batch", "--sampler"],
        &["batch", "--sampler", "bad"],
        &["batch", "--observable"],
        &["batch", "--observable", "bad"],
        &["batch", "--mode"],
        &["batch", "--mode", "bad"],
        &["batch", "--seed", "abc"],
        &["batch", "--threads", "abc"],
        &["batch", "--block-size", "abc"],
        &["batch", "--tolerance", "abc"],
        &["batch", "--cache"],
        &["batch", "--output"],
        &["batch", "--bogus"],
    ] {
        assert_ne!(run_cli(bad, "").0, 0, "expected error for {bad:?}");
    }

    // Poisoned cache with mismatched input_digest refused cleanly
    let bad_cache = std::env::temp_dir().join("fart_wave17_poison_cache.jsonl");
    std::fs::write(
        &bad_cache,
        concat!(
            r#"{"input_digest":"0000000000000000000000000000000000000000000000000000000000000000","#,
            r#""volume_ml":100,"area_mm2":1,"cd":0.8,"overpressure_pa":930,"t90_s":0.03,"t99_s":0.05,"elapsed_s":0.08,"excess_kg":1e-4,"impulse_ns":1e-3,"mass_residual_kg":0.0,"lower_damped_hz":100.0}"#,
            "\n"
        ),
    )
    .unwrap();
    assert_ne!(
        run_cli(
            &[
                "batch",
                "--count",
                "4",
                "--cache",
                bad_cache.to_str().unwrap()
            ],
            ""
        )
        .0,
        0
    );
    let _ = std::fs::remove_file(&bad_cache);

    // MCP study_eval rejects unknown fields in carry
    let mcp_bad_carry = concat!(
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"study_eval","arguments":{"design":{"sampler":"sobol","observable":"t99_s","total_blocks":2,"block_size":64,"seed":9,"threads":2},"from_block":1,"blocks":1,"carry":{"design_digest":"0","next_block":1,"rows_done":64,"sum":1.0,"sum_sq":1.0,"min":0.01,"max":0.05,"chained_digest":"0000000000000000000000000000000000000000000000000000000000000000","evil":1}}}}"#,
        "\n"
    );
    let (_, obc, _) = run_cli(&["mcp", "stdio"], mcp_bad_carry);
    assert!(obc.contains("unknown field in carry"), "{obc}");

    for p in [&cache, &out_json] {
        let _ = std::fs::remove_file(p);
    }
}
