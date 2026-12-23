//! Verification tests for Wave 17 / Wave C3 (#115, #117, #119):
//! - Bit-identical 16-lane Goertzel vs scalar reference across 36 varied records
//! - Projection-on-read physics parity when spectrogram is omitted
//! - Thread-invariant deterministic parallel batch execution & row cache reuse
//! - Bounded MCP `study_eval` continuation matching offline `fart batch` digest

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

use fart_core::acoustics::{AudioRenderMode, SourceMorphology, synthesize_procedural_audio};
use fart_services::agent_play::handle_mcp_jsonrpc;
use fart_services::batch::{
    BatchMode, BatchObservable, BatchRequest, BatchSampler, StudyCarry, StudyDesign,
    evaluate_study_block_json, parse_row_cache, run_batch_design, sample_bench_inputs,
    serialize_row_cache,
};
use fart_services::bench::{
    BenchRequest, capture_with_options, solve_bench_scalars, spectrum_16lane,
    spectrum_scalar_reference, summarize_cancellable,
};
use fart_services::worker::WorkerSession;
use serde_json::{Value, json};

#[test]
fn goertzel_16lane_matches_scalar_bit_identically_and_projection_on_read_preserves_scalars() {
    let mut points = vec![
        [100.0, 1.0, 0.8, 930.0],
        [50.0, 0.5, 0.9, 4200.0],
        [200.0, 2.0, 0.6, 350.0],
        [150.0, 1.3, 0.7, 2000.0],
    ];
    for idx in 0..32 {
        points.push(sample_bench_inputs(BatchSampler::Philox, 777, idx));
    }

    for pt in &points {
        let m = SourceMorphology {
            reservoir_volume_m3: pt[0] * 1e-6,
            aperture_area_m2: pt[1] * 1e-6,
            discharge_coefficient: pt[2],
            overpressure_pa: pt[3],
            ..SourceMorphology::reference_pfft()
        };
        let audio =
            synthesize_procedural_audio(&m, AudioRenderMode::PhysicalAcoustics, 48_000).unwrap();
        let pcm = &audio.wav_bytes[44..];
        let ref_spec = spectrum_scalar_reference(pcm);
        let fast_spec = spectrum_16lane(pcm);
        assert_eq!(ref_spec.len(), 6144);
        assert_eq!(fast_spec, ref_spec, "mismatch for {pt:?}");
    }

    // Empty PCM boundary
    assert_eq!(spectrum_16lane(&[]), vec![0_u8; 6144]);
    assert_eq!(spectrum_scalar_reference(&[]), vec![0_u8; 6144]);

    // Projection-on-read keeps all physical scalars equal while omitting spectrogram bytes
    let with_spec = capture_with_options([100.0, 1.0, 0.8, 930.0], None, true, None).unwrap();
    let without_spec = capture_with_options([100.0, 1.0, 0.8, 930.0], None, false, None).unwrap();
    let v_with: Value = serde_json::from_str(&with_spec.report).unwrap();
    let v_without: Value = serde_json::from_str(&without_spec.report).unwrap();
    assert!(v_with.get("spectrum_dbfs_plus_80").is_some());
    assert!(v_without.get("spectrum_dbfs_plus_80").is_none());
    assert_eq!(v_with["t99_s"], v_without["t99_s"]);
    assert_eq!(v_with["impulse_ns"], v_without["impulse_ns"]);
    assert_eq!(v_with["wav_sha256"], v_without["wav_sha256"]);

    let sum = summarize_cancellable(
        &BenchRequest {
            run_id: 9,
            volume_ml: 100.0,
            area_mm2: 1.0,
            cd: 0.8,
            overpressure_pa: 930.0,
        },
        Some(&AtomicBool::new(false)),
    )
    .unwrap();
    let fast_row = solve_bench_scalars([100.0, 1.0, 0.8, 930.0]).unwrap();
    assert!((sum.t99_s - fast_row.t99_s).abs() < 1e-12);
    assert!((sum.lower_damped_hz - fast_row.lower_damped_hz).abs() < 1e-9);
}

#[test]
fn batch_engine_is_thread_invariant_cacheable_and_matches_study_eval_continuation() {
    let mut cache1 = HashMap::new();
    let rep1 = run_batch_design(
        &BatchRequest {
            count: 256,
            sampler: BatchSampler::Sobol,
            observable: BatchObservable::T99S,
            mode: BatchMode::PhysicsScalars,
            seed: 42,
            threads: 1,
            tolerance_rel: None,
            block_size: 64,
            explicit_rows: Vec::new(),
        },
        &mut cache1,
    )
    .unwrap();

    let mut cache4 = HashMap::new();
    let rep4 = run_batch_design(
        &BatchRequest {
            count: 256,
            sampler: BatchSampler::Sobol,
            observable: BatchObservable::T99S,
            mode: BatchMode::PhysicsScalars,
            seed: 42,
            threads: 4,
            tolerance_rel: None,
            block_size: 64,
            explicit_rows: Vec::new(),
        },
        &mut cache4,
    )
    .unwrap();

    assert_eq!(rep1.batch_digest, rep4.batch_digest);
    assert_eq!(rep1.stats.mean, rep4.stats.mean);
    assert_eq!(rep1.cache_hits, 0);

    // Serialize + reload cache -> 100% cache hit rate on second run, identical digest
    let serialized = serialize_row_cache(&cache4);
    let mut reloaded = parse_row_cache(&serialized).unwrap();
    let rep_cached = run_batch_design(
        &BatchRequest {
            count: 256,
            sampler: BatchSampler::Sobol,
            observable: BatchObservable::T99S,
            mode: BatchMode::PhysicsScalars,
            seed: 42,
            threads: 2,
            tolerance_rel: None,
            block_size: 64,
            explicit_rows: Vec::new(),
        },
        &mut reloaded,
    )
    .unwrap();
    assert_eq!(rep_cached.cache_hits, 256);
    assert_eq!(rep_cached.batch_digest, rep1.batch_digest);

    // Tolerance stopping works deterministically
    let rep_tol = run_batch_design(
        &BatchRequest {
            count: 512,
            sampler: BatchSampler::Philox,
            observable: BatchObservable::LogT99,
            mode: BatchMode::PhysicsScalars,
            seed: 19,
            threads: 4,
            tolerance_rel: Some(0.5),
            block_size: 64,
            explicit_rows: Vec::new(),
        },
        &mut HashMap::new(),
    )
    .unwrap();
    assert!(rep_tol.stopped_on_tolerance);
    assert!(rep_tol.stats.rows_evaluated < 512);

    // Study continuation (#119): 1 pass of 4 blocks == 2+2 == 1+1+1+1 == run_batch_design
    let design = StudyDesign {
        sampler: BatchSampler::Sobol,
        observable: BatchObservable::T99S,
        total_blocks: 4,
        block_size: 64,
        seed: 42,
        threads: 4,
    };
    let one_shot: Value =
        serde_json::from_str(&evaluate_study_block_json(&design, 0, 4, None).unwrap()).unwrap();
    assert_eq!(one_shot["completed"], true);
    assert_eq!(one_shot["study_digest"], rep1.batch_digest);
    assert!(
        one_shot["unverified_carry_notice"]
            .as_str()
            .unwrap()
            .contains("unverified")
    );

    // Split into 4 sequential carried MCP calls
    let mut carry_val: Option<StudyCarry> = None;
    let mut final_val = Value::Null;
    for blk in 0..4 {
        let req = json!({
            "jsonrpc": "2.0",
            "id": blk + 1,
            "method": "tools/call",
            "params": {
                "name": "study_eval",
                "arguments": {
                    "design": {
                        "sampler": "sobol",
                        "observable": "t99_s",
                        "total_blocks": 4,
                        "block_size": 64,
                        "seed": 42,
                        "threads": 4
                    },
                    "from_block": blk,
                    "blocks": 1,
                    "carry": carry_val.as_ref().map(|c| json!({
                        "design_digest": c.design_digest,
                        "next_block": c.next_block,
                        "rows_done": c.rows_done,
                        "sum": c.sum,
                        "sum_sq": c.sum_sq,
                        "min": c.min,
                        "max": c.max,
                        "chained_digest": c.chained_digest
                    }))
                }
            }
        });
        let resp: Value = serde_json::from_str(&handle_mcp_jsonrpc(&req.to_string())).unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        let step: Value = serde_json::from_str(text).unwrap();
        let co = &step["carry"];
        carry_val = Some(StudyCarry {
            design_digest: co["design_digest"].as_str().unwrap().to_owned(),
            next_block: co["next_block"].as_u64().unwrap() as usize,
            rows_done: co["rows_done"].as_u64().unwrap() as usize,
            sum: co["sum"].as_f64().unwrap(),
            sum_sq: co["sum_sq"].as_f64().unwrap(),
            min: co["min"].as_f64().unwrap(),
            max: co["max"].as_f64().unwrap(),
            chained_digest: co["chained_digest"].as_str().unwrap().to_owned(),
        });
        final_val = step;
    }
    assert_eq!(final_val["completed"], true);
    assert_eq!(final_val["study_digest"], rep1.batch_digest);

    // Changing block_size changes design_digest, and mismatched carry is rejected
    let alt_design = StudyDesign {
        block_size: 128,
        total_blocks: 2,
        ..design.clone()
    };
    assert_ne!(
        design.design_digest().unwrap(),
        alt_design.design_digest().unwrap()
    );
    assert!(evaluate_study_block_json(&alt_design, 1, 1, carry_val).is_err());

    // Worker eval_batch agrees identically with run_batch_design
    let mut worker = WorkerSession::new();
    let w_resp: Value = serde_json::from_str(
        &worker
            .handle_line(
                r#"{"seq":1,"op":"eval_batch","count":256,"sampler":"sobol","observable":"t99_s","seed":42,"threads":2}"#,
            )
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert_eq!(w_resp["status"], "ok");
    assert_eq!(w_resp["result"]["batch_digest"], rep1.batch_digest);

    // Whole-number explicit rows reuse solve_bench_scalars's RFC 8785 cache digest cleanly
    let int_row = solve_bench_scalars([100.0, 1.0, 0.8, 930.0]).unwrap();
    let mut int_cache = HashMap::new();
    int_cache.insert(int_row.input_digest.clone(), int_row);
    let rep_int = run_batch_design(
        &BatchRequest {
            count: 1,
            sampler: BatchSampler::Sobol,
            observable: BatchObservable::T99S,
            mode: BatchMode::PhysicsScalars,
            seed: 42,
            threads: 1,
            tolerance_rel: None,
            block_size: 1,
            explicit_rows: vec![[100.0, 1.0, 0.8, 930.0]],
        },
        &mut int_cache,
    )
    .unwrap();
    assert_eq!(
        rep_int.cache_hits, 1,
        "integer float row must hit canonical JCS cache digest"
    );

    // Worker eval_batch tracks cumulative session row budget across requests
    let mut budget_worker = WorkerSession::new();
    for seq in 1..=5_u64 {
        let line = format!(
            r#"{{"seq":{seq},"op":"eval_batch","count":65536,"tolerance_rel":0.95,"sampler":"sobol","observable":"t99_s","seed":1,"threads":2}}"#
        );
        let resp: Value =
            serde_json::from_str(&budget_worker.handle_line(&line).unwrap().unwrap()).unwrap();
        if seq <= 4 {
            assert_eq!(resp["status"], "ok");
        } else {
            assert_eq!(resp["status"], "error");
        }
    }
}
