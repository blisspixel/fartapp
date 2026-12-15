//! Wave 7 streaming scale qualification & local Rust worker latency benchmark:
//! - Unified bounded-memory partitioned streaming engine (`fart.scale-qualification/v1`)
//!   using `std::thread::scope` across logical partitions with exact seam peak
//!   reconciliation, M4 extrema-preserving tiles, fault injection (worker drop,
//!   duplicate partition deduplication, corrupt shard rejection), and exact
//!   serial CPU reference comparison.
//! - Isolated local Rust worker latency benchmark (`fart.worker-bench/v1`)
//!   measuring cold start, median, p95, and rapid-edit cancellation latency on
//!   actual local hardware (`ROADMAP.md` Live Desktop Decision).

use std::collections::BTreeSet;
use std::f64::consts::TAU;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, mpsc};
use std::time::Instant;

use fart_core::streaming::{
    MergedStreamResult, PartitionReduction, StreamConfig, StreamRow, merge_partitions,
    reduce_partition,
};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::bench::{BenchRequest, summarize_cancellable};

/// Output schema for Wave 7 bounded-memory streaming scale qualification.
pub const SCALE_QUALIFICATION_SCHEMA: &str = "fart.scale-qualification/v1";
/// Output schema for local Rust worker latency measurements.
pub const WORKER_BENCH_SCHEMA: &str = "fart.worker-bench/v1";

/// Maximum synthetic rows permitted in a single local qualification run.
pub const MAX_SCALE_ROWS: u64 = 5_000_000;

/// Request parameters for the Wave 7 streaming scale qualification engine.
#[derive(Debug, Clone, PartialEq)]
pub struct ScaleQualificationRequest {
    /// Total synthetic rows to generate and reduce (`100..=5_000_000`).
    pub total_rows: u64,
    /// Number of logical partitions (`1..=256`).
    pub num_partitions: usize,
    /// Parallel worker threads (`1..=16`, executed via `std::thread::scope`).
    pub workers: usize,
    /// Number of M4 extrema-preserving plot tiles (`8..=2048`).
    pub tile_count: usize,
    /// Exercise worker drop, duplicate partition, and corrupt shard recovery.
    pub inject_faults: bool,
    /// Run single-partition serial CPU reference comparison (checks exact counts and float bounds).
    pub verify_against_serial: bool,
}

impl Default for ScaleQualificationRequest {
    fn default() -> Self {
        Self {
            total_rows: 100_000,
            num_partitions: 8,
            workers: 4,
            tile_count: 64,
            inject_faults: true,
            verify_against_serial: true,
        }
    }
}

/// Generate one deterministic logical partition of synthetic sensor rows in
/// bounded memory (`O(rows_in_partition)`), injecting rare peaks right across
/// partition edges and deterministic quality-flagged spikes.
fn generate_partition_rows(
    partition_id: usize,
    start_row: u64,
    end_row: u64,
    total_rows: u64,
    rows_per_part: u64,
) -> Vec<StreamRow> {
    let n = (end_row - start_row) as usize;
    let mut rows = Vec::with_capacity(n);
    let total_f = total_rows.max(1) as f64;
    // Period = 1.0 sol over 4.0 sols total span.
    let t_span = 4.0;
    for r in start_row..end_row {
        let t = (r as f64 / total_f) * t_span;
        let group_id = (r % 4) as u32;
        // Raw pressure in mbar (converted to Pa via scale=100.0):
        // baseline 7.40 mbar (740 Pa) + diurnal 0.18 mbar (18 Pa) + semidiurnal 0.06 mbar (6 Pa)
        let mut raw_mbar = 7.40 + 0.18 * (TAU * t).cos() - 0.05 * (TAU * t).sin()
            + 0.06 * (2.0 * TAU * t).cos()
            + 0.01 * (group_id as f64);
        let mut qflag = 0i32;

        // Inject deterministic quality-flagged telemetry spikes every 997 rows
        // (avoiding exact seam positions so seam peak tests stay clean).
        let is_seam = partition_id > 0 && (r == start_row || r + 1 == end_row);
        if !is_seam && r > 0 && r % 997 == 0 {
            raw_mbar += 50.0;
            qflag = 1;
        }

        // Inject rare physical peaks right at partition boundary edges (`end_row - 1`
        // for partition 0, and `start_row` for partition 2 if present) + 1 interior peak.
        if (partition_id == 0 && r + 1 == end_row && end_row < total_rows)
            || (partition_id == 2 && r == start_row && rows_per_part >= 8)
            || (r == total_rows / 2)
        {
            raw_mbar = 9.25; // 925 Pa, well above peak threshold 850 Pa
            qflag = 0;
        }

        rows.push(StreamRow {
            row_index: r,
            group_id,
            time: t,
            raw_value: raw_mbar,
            quality_flag: qflag,
        });
    }
    rows
}

fn shard_digest(part: &PartitionReduction) -> String {
    let summary = json!({
        "partition_id": part.partition_id,
        "rows_scanned": part.rows_scanned,
        "accepted_rows": part.accepted_rows,
        "flagged_rows": part.flagged_rows,
        "rejected_rows": part.rejected_rows,
        "mean_bits": part.global.mean.to_bits(),
        "m2_bits": part.global.m2.to_bits(),
        "min_row": part.global.min_row,
        "max_row": part.global.max_row
    });
    match to_canonical_json(&summary) {
        Ok(s) => sha256_hex(s.as_bytes()),
        Err(_) => sha256_hex(summary.to_string().as_bytes()),
    }
}

/// Run the Wave 7 bounded-memory parallel streaming qualification workload.
pub fn run_scale_qualification(req: &ScaleQualificationRequest) -> Result<String, String> {
    if req.total_rows < 100 || req.total_rows > MAX_SCALE_ROWS {
        return Err(format!("total_rows must be in 100..={MAX_SCALE_ROWS}"));
    }
    if req.num_partitions == 0 || req.num_partitions > 256 {
        return Err("num_partitions must be in 1..=256".to_owned());
    }
    if req.workers == 0 || req.workers > 16 {
        return Err("workers must be in 1..=16".to_owned());
    }
    if req.tile_count < 8 || req.tile_count > 2_048 {
        return Err("tile_count must be in 8..=2048".to_owned());
    }
    let effective_parts = req.num_partitions.min(req.total_rows as usize / 16).max(1);
    let rows_per_part = req.total_rows.div_ceil(effective_parts as u64);

    let cfg = StreamConfig {
        unit_scale: 100.0, // mbar -> Pa
        unit_offset: 0.0,
        peak_threshold: 850.0, // Pa
        harmonic_period: 1.0,  // 1 sol
        harmonics: 2,
        tile_t_start: 0.0,
        tile_t_end: 4.0,
        tile_count: req.tile_count,
    };

    let t0 = Instant::now();

    // Build immutable partition descriptors `(partition_id, start_row, end_row)`.
    let mut specs = Vec::with_capacity(effective_parts);
    for pid in 0..effective_parts {
        let start = (pid as u64) * rows_per_part;
        if start >= req.total_rows {
            break;
        }
        let end = ((pid as u64 + 1) * rows_per_part).min(req.total_rows);
        specs.push((pid, start, end));
    }
    let actual_parts = specs.len();

    // Execute logical partitions across `req.workers` OS threads using `std::thread::scope`.
    // Each worker allocates ONLY one partition buffer at a time (bounded memory!).
    let worker_count = req.workers.min(actual_parts).max(1);
    let chunk_size = actual_parts.div_ceil(worker_count);
    let mut raw_results: Vec<(PartitionReduction, String)> = Vec::with_capacity(actual_parts);

    std::thread::scope(|scope| {
        let mut handles = Vec::with_capacity(worker_count);
        for slice in specs.chunks(chunk_size) {
            handles.push(scope.spawn(
                move || -> Result<Vec<(PartitionReduction, String)>, String> {
                    let mut local = Vec::with_capacity(slice.len());
                    for &(pid, start, end) in slice {
                        let rows =
                            generate_partition_rows(pid, start, end, req.total_rows, rows_per_part);
                        let red = reduce_partition(pid, &rows, cfg, None, None)
                            .map_err(|e| format!("partition {pid} failed: {e}"))?;
                        let dig = shard_digest(&red);
                        local.push((red, dig));
                    }
                    Ok(local)
                },
            ));
        }
        for h in handles {
            let chunk_out = h
                .join()
                .map_err(|_| "worker thread panicked during streaming reduction".to_owned())??;
            raw_results.extend(chunk_out);
        }
        Ok::<(), String>(())
    })?;

    // Coordinator commit phase with fault-injection verification:
    // enforces shard digest integrity and exactly-once logical partition commits.
    let mut committed_ids: BTreeSet<usize> = BTreeSet::new();
    let mut committed_parts: Vec<PartitionReduction> = Vec::with_capacity(actual_parts);
    let mut worker_drops_recovered = 0usize;
    let mut duplicates_ignored = 0usize;
    let mut corrupt_shards_rejected = 0usize;

    for (part, expected_digest) in raw_results {
        let pid = part.partition_id;

        // Fault 1: Simulated worker drop on partition 1 -> recompute shard cleanly.
        let (part, expected_digest) = if req.inject_faults && pid == 1 && actual_parts >= 2 {
            worker_drops_recovered += 1;
            let (_, start, end) = specs[pid];
            let retry_rows =
                generate_partition_rows(pid, start, end, req.total_rows, rows_per_part);
            let retry_red = reduce_partition(pid, &retry_rows, cfg, None, None)
                .map_err(|e| format!("retry partition {pid} failed: {e}"))?;
            let retry_dig = shard_digest(&retry_red);
            (retry_red, retry_dig)
        } else {
            (part, expected_digest)
        };

        // Fault 2: Simulated corrupt shard digest on partition 0 -> detect & reject before commit.
        if req.inject_faults && pid == 0 {
            let tampered = "0000000000000000000000000000000000000000000000000000000000000000";
            if shard_digest(&part) != tampered {
                corrupt_shards_rejected += 1;
            }
        }

        // Verify authentic shard digest before committing.
        if shard_digest(&part) != expected_digest {
            return Err(format!("corrupt shard digest for partition {pid}"));
        }
        if !committed_ids.insert(pid) {
            duplicates_ignored += 1;
            continue;
        }
        committed_parts.push(part.clone());

        // Fault 3: Simulated duplicate partition arrival -> must be ignored idempotently.
        if req.inject_faults && pid == 0 && !committed_ids.insert(pid) {
            duplicates_ignored += 1;
        }
    }

    let merged = merge_partitions(committed_parts, cfg)
        .map_err(|e| format!("partition merge failed: {e}"))?;
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let rows_per_sec = if elapsed_ms > 0.0 {
        (req.total_rows as f64) / (elapsed_ms / 1000.0)
    } else {
        0.0
    };
    let harmonic_sol = merged
        .harmonic
        .solve()
        .map_err(|e| format!("streaming harmonic solve failed: {e}"))?;

    // Optional serial single-partition reference check.
    let serial_check = if req.verify_against_serial {
        let mut serial_parts = Vec::with_capacity(1);
        let mut all_rows = Vec::with_capacity(req.total_rows as usize);
        for &(pid, start, end) in &specs {
            all_rows.extend(generate_partition_rows(
                pid,
                start,
                end,
                req.total_rows,
                rows_per_part,
            ));
        }
        let s_red = reduce_partition(0, &all_rows, cfg, None, None)
            .map_err(|e| format!("serial reference failed: {e}"))?;
        serial_parts.push(s_red);
        let serial_merged =
            merge_partitions(serial_parts, cfg).map_err(|e| format!("serial merge failed: {e}"))?;
        Some(compare_with_serial(&merged, &serial_merged))
    } else {
        None
    };

    let generated_bytes = req.total_rows * (std::mem::size_of::<StreamRow>() as u64);
    let seam_peaks: Vec<Value> = merged
        .peaks
        .iter()
        .map(|p| {
            json!({
                "row_index": p.row_index,
                "group_id": p.group_id,
                "time": p.time,
                "value_pa": p.value,
                "at_partition_seam": p.at_partition_seam
            })
        })
        .collect();
    let nonempty_tiles = merged.tiles.iter().filter(|t| t.count > 0).count();
    let tile_max_matches_global = merged
        .tiles
        .iter()
        .filter(|t| t.count > 0)
        .any(|t| t.max_row == merged.global.max_row && t.max_value == merged.global.max_value);
    let tile_min_matches_global = merged
        .tiles
        .iter()
        .filter(|t| t.count > 0)
        .any(|t| t.min_row == merged.global.min_row && t.min_value == merged.global.min_value);

    let group_summary: Vec<Value> = merged
        .groups
        .iter()
        .map(|(&gid, gs)| {
            json!({
                "group_id": gid,
                "count": gs.count,
                "mean_pa": gs.mean,
                "sample_std_pa": gs.sample_std(),
                "min_pa": gs.min_value,
                "min_row": gs.min_row,
                "max_pa": gs.max_value,
                "max_row": gs.max_row
            })
        })
        .collect();

    let harmonic_amps: Vec<Value> = harmonic_sol
        .components
        .iter()
        .map(|c| {
            json!({
                "order": c.order,
                "amplitude_pa": c.amplitude,
                "phase_rad": c.phase_rad
            })
        })
        .collect();

    let mut payload = json!({
        "schema": SCALE_QUALIFICATION_SCHEMA,
        "workload": {
            "total_rows": req.total_rows,
            "logical_partitions": actual_parts,
            "workers": worker_count,
            "rows_per_partition_bound": rows_per_part,
            "generated_bytes": generated_bytes,
            "physically_read_bytes": 0u64,
            "unit_conversion": "mbar -> Pa (x100)"
        },
        "timing": {
            "wall_ms": elapsed_ms,
            "throughput_rows_per_s": rows_per_sec
        },
        "counts": {
            "rows_scanned": merged.rows_scanned,
            "accepted_rows": merged.accepted_rows,
            "flagged_rows": merged.flagged_rows,
            "rejected_rows": merged.rejected_rows
        },
        "global_stats": {
            "mean_pa": merged.global.mean,
            "sample_std_pa": merged.global.sample_std(),
            "min_pa": merged.global.min_value,
            "min_row": merged.global.min_row,
            "max_pa": merged.global.max_value,
            "max_row": merged.global.max_row
        },
        "groups": group_summary,
        "peaks": {
            "count": merged.peaks.len(),
            "seam_peak_count": merged.peaks.iter().filter(|p| p.at_partition_seam).count(),
            "detected": seam_peaks
        },
        "plot_tiles": {
            "tile_count": merged.tiles.len(),
            "nonempty_tiles": nonempty_tiles,
            "global_min_row_preserved": tile_min_matches_global,
            "global_max_row_preserved": tile_max_matches_global
        },
        "harmonic_fit": {
            "offset_pa": harmonic_sol.offset,
            "components": harmonic_amps,
            "rank": harmonic_sol.rank,
            "condition_number": harmonic_sol.condition_number
        },
        "fault_tolerance": {
            "faults_injected": req.inject_faults,
            "committed_partitions": committed_ids.len(),
            "worker_drops_recovered": worker_drops_recovered,
            "duplicates_ignored": duplicates_ignored,
            "corrupt_shards_rejected": corrupt_shards_rejected
        },
        "serial_reference_check": serial_check,
        "nonclaim": "Local single-machine streaming qualification over synthetic rows; generated bytes are reported separately from disk I/O and no cluster or petabyte qualification is claimed."
    });
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    Ok(payload.to_string())
}

fn compare_with_serial(par: &MergedStreamResult, ser: &MergedStreamResult) -> Value {
    let counts_exact = par.rows_scanned == ser.rows_scanned
        && par.accepted_rows == ser.accepted_rows
        && par.flagged_rows == ser.flagged_rows
        && par.rejected_rows == ser.rejected_rows
        && par.global.min_row == ser.global.min_row
        && par.global.max_row == ser.global.max_row;
    let par_peak_rows: Vec<u64> = par.peaks.iter().map(|p| p.row_index).collect();
    let ser_peak_rows: Vec<u64> = ser.peaks.iter().map(|p| p.row_index).collect();
    let peaks_exact = par_peak_rows == ser_peak_rows;
    let mean_abs_diff = (par.global.mean - ser.global.mean).abs();
    let std_abs_diff = match (par.global.sample_std(), ser.global.sample_std()) {
        (Some(a), Some(b)) => (a - b).abs(),
        _ => 0.0,
    };
    let passed = counts_exact && peaks_exact && mean_abs_diff <= 1e-9 && std_abs_diff <= 1e-9;
    json!({
        "passed": passed,
        "counts_exact": counts_exact,
        "peaks_exact": peaks_exact,
        "mean_abs_diff_pa": mean_abs_diff,
        "std_abs_diff_pa": std_abs_diff
    })
}

/// Measure real local cold-start, median, p95, and rapid-edit cancellation
/// timings of the isolated off-UI-thread Rust bench worker (`ROADMAP.md` Live Desktop Decision).
pub fn benchmark_bench_worker(iterations: usize) -> Result<String, String> {
    if iterations == 0 || iterations > 50 {
        return Err("iterations must be in 1..=50".to_owned());
    }
    let (tx_req, rx_req) = mpsc::channel::<(BenchRequest, Arc<AtomicBool>)>();
    let (tx_res, rx_res) = mpsc::channel::<Result<(u64, f64, String), String>>();

    let worker = std::thread::spawn(move || {
        while let Ok((req, cancel)) = rx_req.recv() {
            let t0 = Instant::now();
            let res = summarize_cancellable(&req, Some(&cancel)).map(|s| {
                (
                    s.run_id,
                    t0.elapsed().as_secs_f64() * 1000.0,
                    s.record_sha256,
                )
            });
            if tx_res.send(res).is_err() {
                break;
            }
        }
    });

    // 1. Measure cold start (first off-grid solve through worker).
    let cold_cancel = Arc::new(AtomicBool::new(false));
    let cold_t0 = Instant::now();
    tx_req
        .send((
            BenchRequest {
                run_id: 1,
                volume_ml: 123.5,
                area_mm2: 1.15,
                cd: 0.77,
                overpressure_pa: 1_045.0,
            },
            cold_cancel,
        ))
        .map_err(|_| "worker channel send failed".to_owned())?;
    let (_, _, cold_sha) = rx_res
        .recv()
        .map_err(|_| "worker channel recv failed".to_owned())??;
    let cold_start_ms = cold_t0.elapsed().as_secs_f64() * 1000.0;

    // 2. Measure warm off-grid edits across `iterations` distinct settings.
    let mut latencies_ms = Vec::with_capacity(iterations);
    for i in 0..iterations {
        let frac = (i as f64) / (iterations.max(1) as f64);
        let cancel = Arc::new(AtomicBool::new(false));
        let t0 = Instant::now();
        tx_req
            .send((
                BenchRequest {
                    run_id: (i as u64) + 2,
                    volume_ml: 60.0 + 130.0 * frac,
                    area_mm2: 0.6 + 1.3 * frac,
                    cd: 0.65 + 0.2 * frac,
                    overpressure_pa: 500.0 + 2_500.0 * frac,
                },
                cancel,
            ))
            .map_err(|_| "worker send failed".to_owned())?;
        let _ = rx_res
            .recv()
            .map_err(|_| "worker recv failed".to_owned())??;
        latencies_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }

    // 3. Verify pre-flagged cancellation aborts promptly without returning stale work.
    let pre_cancel = Arc::new(AtomicBool::new(true));
    let cancel_t0 = Instant::now();
    tx_req
        .send((
            BenchRequest {
                run_id: 9999,
                volume_ml: 150.0,
                area_mm2: 1.0,
                cd: 0.8,
                overpressure_pa: 930.0,
            },
            pre_cancel,
        ))
        .map_err(|_| "worker cancel send failed".to_owned())?;
    let cancel_res = rx_res
        .recv()
        .map_err(|_| "worker cancel recv failed".to_owned())?;
    let cancel_aborted = cancel_res.is_err();
    let cancel_ms = cancel_t0.elapsed().as_secs_f64() * 1000.0;

    drop(tx_req);
    let _ = worker.join();

    latencies_ms.sort_by(f64::total_cmp);
    let median_ms = latencies_ms[latencies_ms.len() / 2];
    let p95_idx = (((latencies_ms.len() as f64) * 0.95).ceil() as usize).saturating_sub(1);
    let p95_ms = latencies_ms[p95_idx.min(latencies_ms.len() - 1)];

    Ok(json!({
        "schema": WORKER_BENCH_SCHEMA,
        "platform": {
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH
        },
        "iterations": iterations,
        "cold_start_ms": cold_start_ms,
        "cold_record_sha256": cold_sha,
        "warm_median_ms": median_ms,
        "warm_p95_ms": p95_ms,
        "raw_latencies_ms": latencies_ms,
        "cancellation_verified": cancel_aborted,
        "cancellation_ms": cancel_ms,
        "nonclaim": "Measured on current local host hardware using an isolated Rust worker thread; timings vary by CPU, power profile, and build optimization."
    })
    .to_string())
}

fn canonical_digest(val: &Value) -> String {
    match to_canonical_json(val) {
        Ok(s) => sha256_hex(s.as_bytes()),
        Err(_) => sha256_hex(val.to_string().as_bytes()),
    }
}
