//! Wave 6 offline field data services:
//! - Unit-bearing CSV ingestion with explicit counters for accepted, rejected,
//!   duplicated, flagged, and missing rows (never mutates original files).
//! - Uneven-timestamp harmonic weighted least-squares analysis (`fart.field-harmonic/v1`)
//!   with held-out fold cross-validation, gap reporting, and lag-1 residual correlation.
//! - Atomic verified checkpoints (`fart.field-checkpoint/v1`) enabling clean
//!   mid-run interruption and exact resumption bound to input SHA-256.
//! - Planetary radiometer channel comparison (`fart.field-channels/v1`) keeping
//!   brightness temperature distinct from inferred surface temperature and gating
//!   interpretation on per-bin sampling coverage.
//! - Read-only hidden-trace prediction puzzle scoring (`fart.field-puzzle/v1`).

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use fart_core::timeseries::{
    HarmonicFitConfig, HarmonicNormalAccumulator, PlanetaryChannelSample, TimeSeriesSample,
    compare_planetary_channels, fit_uneven_harmonic, score_hidden_trace_prediction,
};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::artifact::write_artifact_atomic;
use crate::json::{Limits, document};

/// Output schema for uneven-timestamp harmonic field analysis.
pub const FIELD_HARMONIC_SCHEMA: &str = "fart.field-harmonic/v1";
/// Output schema for verified resumable field checkpoints.
pub const FIELD_CHECKPOINT_SCHEMA: &str = "fart.field-checkpoint/v1";
/// Output schema for channel-matched planetary radiometer comparison.
pub const FIELD_CHANNELS_SCHEMA: &str = "fart.field-channels/v1";
/// Output schema for read-only hidden-trace prediction puzzles.
pub const FIELD_PUZZLE_SCHEMA: &str = "fart.field-puzzle/v1";

const MAX_FIELD_CSV_BYTES: usize = 32 * 1024 * 1024;
const MAX_FIELD_LINE_BYTES: usize = 65_536;
const MAX_CHECKPOINT_BYTES: usize = 256 * 1024;

/// Ingestion audit counters preserved on every field data report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IngestionCounts {
    /// Total non-header lines inspected.
    pub total_rows: usize,
    /// Rows passing schema, finiteness, and quality checks.
    pub accepted_rows: usize,
    /// Rows rejected due to corrupt fields, bad numbers, or nonfinite values.
    pub rejected_rows: usize,
    /// Rows filtered out by explicit sensor quality flag (`quality_flag != 0`).
    pub flagged_rows: usize,
    /// Rows with empty/missing required values.
    pub missing_rows: usize,
    /// Rows with duplicate timestamps (`t == prev_t` or previously observed).
    pub duplicate_timestamps: usize,
}

/// Request options for offline harmonic CSV analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct HarmonicCsvRequest {
    /// Time column header name (e.g. `"time_sol"` or `"time_s"`).
    pub time_column: String,
    /// Value column header name (e.g. `"pressure_pa"`).
    pub value_column: String,
    /// Optional uncertainty column header name (defaults to unit sigma `1.0`).
    pub sigma_column: Option<String>,
    /// Optional integer quality-flag column (`0` = valid; non-zero = flagged).
    pub quality_column: Option<String>,
    /// Explicit time unit label (required if not encoded in header suffix/parens).
    pub time_unit: Option<String>,
    /// Explicit value unit label (required if not encoded in header suffix/parens).
    pub value_unit: Option<String>,
    /// Fundamental period `P > 0` in declared time units.
    pub period: f64,
    /// Number of harmonics `1..=6`.
    pub harmonics: usize,
    /// Include linear drift term.
    pub include_linear_drift: bool,
    /// Optional holdout split timestamp (`t >= cutoff` evaluated out-of-sample).
    pub holdout_start_time: Option<f64>,
    /// Gap detection threshold in time units (`> 0`).
    pub gap_threshold: f64,
}

/// Parse unit-bearing harmonic CSV bytes strictly without mutating any source.
pub fn parse_harmonic_csv_bytes(
    bytes: &[u8],
    req: &HarmonicCsvRequest,
) -> Result<(String, String, Vec<TimeSeriesSample>, IngestionCounts), String> {
    if bytes.len() > MAX_FIELD_CSV_BYTES {
        return Err("field CSV exceeds 32 MiB limit".to_owned());
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| "field CSV must be valid UTF-8".to_owned())?;
    let mut lines = text.lines();
    let header_line = lines
        .next()
        .ok_or_else(|| "field CSV is empty (missing header)".to_owned())?;
    if header_line.len() > MAX_FIELD_LINE_BYTES {
        return Err("field CSV header exceeds 64 KiB".to_owned());
    }
    let headers = split_flat_csv_row(header_line)?;
    let time_idx = find_unique_col(&headers, &req.time_column)?;
    let value_idx = find_unique_col(&headers, &req.value_column)?;
    let sigma_idx = req
        .sigma_column
        .as_deref()
        .map(|c| find_unique_col(&headers, c))
        .transpose()?;
    let quality_idx = req
        .quality_column
        .as_deref()
        .map(|c| find_unique_col(&headers, c))
        .transpose()?;

    let time_unit = resolve_explicit_unit(&req.time_column, req.time_unit.as_deref())
        .ok_or_else(|| {
            format!(
                "missing explicit time unit for column '{}' (supply --time-unit or unit suffix like _s/_sol/_hr/(s))",
                req.time_column
            )
        })?;
    let value_unit = resolve_explicit_unit(&req.value_column, req.value_unit.as_deref())
        .ok_or_else(|| {
            format!(
                "missing explicit value unit for column '{}' (supply --value-unit or unit suffix like _pa/_k/_mbar/(Pa))",
                req.value_column
            )
        })?;

    let mut counts = IngestionCounts::default();
    let mut samples = Vec::new();
    let mut seen_times: HashSet<u64> = HashSet::new();

    for (row_idx, raw_line) in lines.enumerate() {
        if raw_line.trim().is_empty() {
            continue;
        }
        if raw_line.len() > MAX_FIELD_LINE_BYTES {
            counts.total_rows += 1;
            counts.rejected_rows += 1;
            continue;
        }
        counts.total_rows += 1;
        let Ok(cols) = split_flat_csv_row(raw_line) else {
            counts.rejected_rows += 1;
            continue;
        };
        if cols.len() != headers.len() {
            counts.rejected_rows += 1;
            continue;
        }
        let t_raw = cols[time_idx].trim();
        let v_raw = cols[value_idx].trim();
        if t_raw.is_empty() || v_raw.is_empty() {
            counts.missing_rows += 1;
            continue;
        }
        let quality_ok = if let Some(qi) = quality_idx {
            let q_raw = cols[qi].trim();
            if q_raw.is_empty() {
                counts.missing_rows += 1;
                continue;
            }
            match q_raw.parse::<i64>() {
                Ok(0) => true,
                Ok(_) => {
                    counts.flagged_rows += 1;
                    false
                }
                Err(_) => {
                    counts.rejected_rows += 1;
                    continue;
                }
            }
        } else {
            true
        };
        if !quality_ok {
            continue;
        }
        let Ok(time) = t_raw.parse::<f64>() else {
            counts.rejected_rows += 1;
            continue;
        };
        let Ok(value) = v_raw.parse::<f64>() else {
            counts.rejected_rows += 1;
            continue;
        };
        if !time.is_finite() || !value.is_finite() {
            counts.rejected_rows += 1;
            continue;
        }
        let sigma = if let Some(si) = sigma_idx {
            let s_raw = cols[si].trim();
            if s_raw.is_empty() {
                counts.missing_rows += 1;
                continue;
            }
            match s_raw.parse::<f64>() {
                Ok(sv) if sv.is_finite() && sv > 0.0 => sv,
                _ => {
                    counts.rejected_rows += 1;
                    continue;
                }
            }
        } else {
            1.0
        };
        let norm_t = if time == 0.0 { 0.0_f64 } else { time };
        if !seen_times.insert(norm_t.to_bits()) {
            counts.duplicate_timestamps += 1;
            continue;
        }
        counts.accepted_rows += 1;
        samples.push(TimeSeriesSample {
            row_index: row_idx,
            time: norm_t,
            value,
            sigma,
            quality_ok: true,
        });
    }
    Ok((time_unit, value_unit, samples, counts))
}

/// Run offline uneven-timestamp harmonic analysis on unit-bearing CSV bytes.
pub fn analyze_harmonic_csv(
    bytes: &[u8],
    source_label: &str,
    req: &HarmonicCsvRequest,
) -> Result<String, String> {
    let source_sha256 = sha256_hex(bytes);
    let (time_unit, value_unit, samples, counts) = parse_harmonic_csv_bytes(bytes, req)?;
    let fit = fit_uneven_harmonic(
        &samples,
        HarmonicFitConfig {
            period: req.period,
            harmonics: req.harmonics,
            include_linear_drift: req.include_linear_drift,
            holdout_start_time: req.holdout_start_time,
            gap_threshold: req.gap_threshold,
        },
    )
    .map_err(|e| format!("harmonic fit failed: {e}"))?;

    let components: Vec<Value> = fit
        .solution
        .components
        .iter()
        .map(|c| {
            json!({
                "order": c.order,
                "cos_coeff": c.cos_coeff,
                "sin_coeff": c.sin_coeff,
                "amplitude": c.amplitude,
                "phase_rad": c.phase_rad
            })
        })
        .collect();
    let cond = if fit.solution.condition_number.is_finite() {
        json!(fit.solution.condition_number)
    } else {
        json!("infinite")
    };
    let mut payload = json!({
        "schema": FIELD_HARMONIC_SCHEMA,
        "source_label": source_label,
        "source_sha256": source_sha256,
        "source_bytes": bytes.len(),
        "source_mutated": false,
        "units": {
            "time": time_unit,
            "value": value_unit
        },
        "ingestion": {
            "total_rows": counts.total_rows,
            "accepted_rows": counts.accepted_rows,
            "rejected_rows": counts.rejected_rows,
            "flagged_rows": counts.flagged_rows,
            "missing_rows": counts.missing_rows,
            "duplicate_timestamps": counts.duplicate_timestamps
        },
        "sampling": {
            "training_count": fit.training_count,
            "holdout_count": fit.holdout_count,
            "gap_count": fit.gap_count,
            "max_gap": fit.max_gap,
            "mean_step": fit.mean_step
        },
        "fit": {
            "period": req.period,
            "t_ref": fit.solution.t_ref,
            "offset": fit.solution.offset,
            "linear_drift": fit.solution.linear_drift,
            "harmonics": components,
            "rank": fit.solution.rank,
            "param_count": fit.solution.param_count,
            "rank_deficient": fit.solution.rank_deficient,
            "condition_number": cond,
            "param_std_errors": fit.solution.param_std_errors,
            "train_rmse": fit.train_rmse,
            "train_reduced_chi2": fit.train_reduced_chi2,
            "train_lag1_autocorr": fit.train_lag1_autocorr,
            "holdout_rmse": fit.holdout_rmse,
            "holdout_mae": fit.holdout_mae,
            "holdout_lag1_autocorr": fit.holdout_lag1_autocorr
        },
        "nonclaim": "Offline time-series analysis exercise; retains source digest and residual diagnostics without validating vent physics or qualifying flight operations."
    });
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    Ok(payload.to_string())
}

/// Resumable chunked harmonic analysis supporting mid-run interruption and
/// verified checkpoint restoration (`WORKBENCH.md` Offline field test).
///
/// When `interrupt_after_chunks` triggers before completion, writes an atomic
/// verified checkpoint at `checkpoint_path` and returns `Ok((json, false))`.
/// On resume (or uninterrupted run), finishes from the exact row cursor and
/// returns `Ok((json, true))` matching an uninterrupted single-pass fit.
pub fn analyze_harmonic_csv_checkpointed(
    bytes: &[u8],
    source_label: &str,
    req: &HarmonicCsvRequest,
    checkpoint_path: &Path,
    chunk_rows: usize,
    interrupt_after_chunks: Option<usize>,
) -> Result<(String, bool), String> {
    if chunk_rows == 0 || chunk_rows > 1_000_000 {
        return Err("chunk_rows must be in 1..=1_000_000".to_owned());
    }
    let source_sha256 = sha256_hex(bytes);
    let (time_unit, value_unit, mut samples, counts) = parse_harmonic_csv_bytes(bytes, req)?;
    samples.sort_by(|a, b| a.time.total_cmp(&b.time));
    let train: Vec<TimeSeriesSample> = if let Some(cutoff) = req.holdout_start_time {
        samples
            .iter()
            .copied()
            .filter(|s| s.time < cutoff)
            .collect()
    } else {
        samples.clone()
    };
    if train.is_empty() {
        return Err("no training samples available for checkpointed harmonic fit".to_owned());
    }
    let t_ref = train[0].time;

    // Load and verify existing checkpoint if present.
    let (mut cursor, mut acc, mut resumed_from_checkpoint) = if checkpoint_path.exists() {
        let raw_cp =
            fs::read(checkpoint_path).map_err(|e| format!("cannot read checkpoint: {e}"))?;
        if raw_cp.len() > MAX_CHECKPOINT_BYTES {
            return Err("checkpoint exceeds 256 KiB limit".to_owned());
        }
        let cp = document(&raw_cp, Limits::RESERVOIR)
            .map_err(|e| format!("corrupt checkpoint JSON: {}", e.reason_code))?;
        if cp["schema"].as_str() != Some(FIELD_CHECKPOINT_SCHEMA) {
            return Err("checkpoint schema mismatch".to_owned());
        }
        if cp["source_sha256"].as_str() != Some(source_sha256.as_str()) {
            return Err(
                "checkpoint source_sha256 does not match current input (refusing stale checkpoint)"
                    .to_owned(),
            );
        }
        // Verify internal checkpoint digest before trusting state.
        let claimed = cp["checkpoint_sha256"]
            .as_str()
            .ok_or_else(|| "checkpoint missing checkpoint_sha256".to_owned())?
            .to_owned();
        let mut without_hash = cp.clone();
        if let Some(obj) = without_hash.as_object_mut() {
            obj.remove("checkpoint_sha256");
        }
        if canonical_digest(&without_hash) != claimed {
            return Err(
                "checkpoint digest verification failed (tampered or truncated checkpoint)"
                    .to_owned(),
            );
        }
        let saved_cursor = cp["processed_train_rows"]
            .as_u64()
            .ok_or_else(|| "checkpoint missing processed_train_rows".to_owned())?
            as usize;
        if saved_cursor > train.len() {
            return Err("checkpoint cursor exceeds training sample count".to_owned());
        }
        let mut restored = HarmonicNormalAccumulator::new(
            req.period,
            req.harmonics,
            req.include_linear_drift,
            t_ref,
        )
        .map_err(|e| e.to_owned())?;
        let xtx = decode_f64_vec(&cp["xtx"], restored.param_count * restored.param_count)?;
        let xty = decode_f64_vec(&cp["xty"], restored.param_count)?;
        let ywy = cp["ywy"]
            .as_f64()
            .filter(|v| v.is_finite())
            .ok_or_else(|| "checkpoint invalid ywy".to_owned())?;
        let saved_count = cp["count"]
            .as_u64()
            .ok_or_else(|| "checkpoint invalid count".to_owned())?;
        if saved_count as usize != saved_cursor {
            return Err("checkpoint count disagrees with cursor".to_owned());
        }
        restored.xtx = xtx;
        restored.xty = xty;
        restored.ywy = ywy;
        restored.count = saved_count;
        (saved_cursor, restored, true)
    } else {
        let fresh = HarmonicNormalAccumulator::new(
            req.period,
            req.harmonics,
            req.include_linear_drift,
            t_ref,
        )
        .map_err(|e| e.to_owned())?;
        (0usize, fresh, false)
    };

    let mut chunks_this_call = 0usize;
    while cursor < train.len() {
        let end = (cursor + chunk_rows).min(train.len());
        for s in &train[cursor..end] {
            acc.push(s.time, s.value, s.sigma)
                .map_err(|e| e.to_owned())?;
        }
        cursor = end;
        chunks_this_call += 1;

        // Persist verified atomic checkpoint after every chunk.
        let mut cp_doc = json!({
            "schema": FIELD_CHECKPOINT_SCHEMA,
            "source_label": source_label,
            "source_sha256": source_sha256,
            "processed_train_rows": cursor,
            "total_train_rows": train.len(),
            "period": req.period,
            "harmonics": req.harmonics,
            "include_linear_drift": req.include_linear_drift,
            "t_ref": t_ref,
            "count": acc.count,
            "xtx": acc.xtx,
            "xty": acc.xty,
            "ywy": acc.ywy
        });
        let cp_sha = canonical_digest(&cp_doc);
        if let Some(obj) = cp_doc.as_object_mut() {
            obj.insert("checkpoint_sha256".to_owned(), json!(cp_sha));
        }
        let cp_bytes =
            to_canonical_json(&cp_doc).map_err(|_| "checkpoint canonicalize failed".to_owned())?;
        write_artifact_atomic(checkpoint_path, cp_bytes.as_bytes(), true)?;

        if let Some(limit) = interrupt_after_chunks
            && chunks_this_call >= limit
            && cursor < train.len()
        {
            return Ok((
                json!({
                    "schema": FIELD_CHECKPOINT_SCHEMA,
                    "status": "interrupted",
                    "resumed_from_checkpoint": resumed_from_checkpoint,
                    "source_sha256": source_sha256,
                    "processed_train_rows": cursor,
                    "total_train_rows": train.len(),
                    "checkpoint_sha256": cp_sha
                })
                .to_string(),
                false,
            ));
        }
        // Clear flag only after first pass is observed; keep true in final report.
        let _ = &mut resumed_from_checkpoint;
    }

    let solution = acc
        .solve()
        .map_err(|e| format!("harmonic solve failed: {e}"))?;
    let components: Vec<Value> = solution
        .components
        .iter()
        .map(|c| {
            json!({
                "order": c.order,
                "cos_coeff": c.cos_coeff,
                "sin_coeff": c.sin_coeff,
                "amplitude": c.amplitude,
                "phase_rad": c.phase_rad
            })
        })
        .collect();
    let cond = if solution.condition_number.is_finite() {
        json!(solution.condition_number)
    } else {
        json!("infinite")
    };
    let out = json!({
        "schema": FIELD_HARMONIC_SCHEMA,
        "status": "completed",
        "resumed_from_checkpoint": resumed_from_checkpoint,
        "source_label": source_label,
        "source_sha256": source_sha256,
        "units": { "time": time_unit, "value": value_unit },
        "ingestion": {
            "total_rows": counts.total_rows,
            "accepted_rows": counts.accepted_rows,
            "rejected_rows": counts.rejected_rows,
            "flagged_rows": counts.flagged_rows,
            "missing_rows": counts.missing_rows,
            "duplicate_timestamps": counts.duplicate_timestamps
        },
        "fit": {
            "period": req.period,
            "t_ref": solution.t_ref,
            "offset": solution.offset,
            "linear_drift": solution.linear_drift,
            "harmonics": components,
            "rank": solution.rank,
            "param_count": solution.param_count,
            "rank_deficient": solution.rank_deficient,
            "condition_number": cond,
            "param_std_errors": solution.param_std_errors
        }
    });
    Ok((out.to_string(), true))
}

/// Compare planetary radiometer channels from CSV keeping `brightness_temperature_k`
/// distinct from `inferred_surface_temperature_k` and reporting bin coverage.
pub fn analyze_planetary_channels_csv(
    bytes: &[u8],
    source_label: &str,
    bin_width_hr: u32,
    expected_samples_per_bin: usize,
    min_coverage_fraction: f64,
) -> Result<String, String> {
    if bytes.len() > MAX_FIELD_CSV_BYTES {
        return Err("planetary channel CSV exceeds 32 MiB limit".to_owned());
    }
    let source_sha256 = sha256_hex(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "planetary channel CSV must be valid UTF-8".to_owned())?;
    let mut lines = text.lines();
    let header_line = lines
        .next()
        .ok_or_else(|| "planetary channel CSV is empty".to_owned())?;
    let headers = split_flat_csv_row(header_line)?;
    let terrain_idx = find_unique_col(&headers, "terrain_class")?;
    let lt_idx = find_unique_col(&headers, "local_time_hr")?;
    let bright_idx = find_unique_col(&headers, "brightness_temperature_k")?;
    let surf_idx = find_unique_col(&headers, "inferred_surface_temperature_k")?;
    let quality_idx = headers.iter().position(|h| h == "quality_flag");

    let mut samples = Vec::new();
    let mut counts = IngestionCounts::default();
    for raw_line in lines {
        if raw_line.trim().is_empty() {
            continue;
        }
        counts.total_rows += 1;
        let Ok(cols) = split_flat_csv_row(raw_line) else {
            counts.rejected_rows += 1;
            continue;
        };
        if cols.len() != headers.len() {
            counts.rejected_rows += 1;
            continue;
        }
        let quality_ok = if let Some(qi) = quality_idx {
            match cols[qi].trim().parse::<i64>() {
                Ok(0) => true,
                Ok(_) => {
                    counts.flagged_rows += 1;
                    false
                }
                Err(_) => {
                    counts.rejected_rows += 1;
                    continue;
                }
            }
        } else {
            true
        };
        if !quality_ok {
            continue;
        }
        let terrain = cols[terrain_idx].trim();
        if terrain.is_empty() {
            counts.missing_rows += 1;
            continue;
        }
        let (Ok(lt), Ok(tb), Ok(ts)) = (
            cols[lt_idx].trim().parse::<f64>(),
            cols[bright_idx].trim().parse::<f64>(),
            cols[surf_idx].trim().parse::<f64>(),
        ) else {
            counts.rejected_rows += 1;
            continue;
        };
        if !lt.is_finite() || !tb.is_finite() || tb <= 0.0 || !ts.is_finite() || ts <= 0.0 {
            counts.rejected_rows += 1;
            continue;
        }
        counts.accepted_rows += 1;
        samples.push(PlanetaryChannelSample {
            terrain_class: terrain.to_owned(),
            local_time_hr: lt,
            brightness_temperature_k: tb,
            inferred_surface_temperature_k: ts,
            quality_ok: true,
        });
    }
    let bins = compare_planetary_channels(
        &samples,
        bin_width_hr,
        expected_samples_per_bin,
        min_coverage_fraction,
    )
    .map_err(|e| format!("planetary channel analysis failed: {e}"))?;

    let sufficient_bins = bins.iter().filter(|b| b.sufficient_coverage).count();
    let bin_json: Vec<Value> = bins
        .iter()
        .map(|b| {
            json!({
                "terrain_class": b.terrain_class,
                "local_time_bin_start_hr": b.local_time_bin_start_hr,
                "local_time_bin_width_hr": b.local_time_bin_width_hr,
                "sample_count": b.sample_count,
                "expected_samples_per_bin": b.expected_samples_per_bin,
                "sampling_coverage_fraction": b.sampling_coverage_fraction,
                "sufficient_coverage": b.sufficient_coverage,
                "brightness_mean_k": b.brightness_mean_k,
                "inferred_surface_mean_k": b.inferred_surface_mean_k,
                "mean_diff_inferred_minus_brightness_k": b.mean_diff_inferred_minus_brightness_k
            })
        })
        .collect();
    let mut payload = json!({
        "schema": FIELD_CHANNELS_SCHEMA,
        "source_label": source_label,
        "source_sha256": source_sha256,
        "source_mutated": false,
        "channel_separation_contract": "brightness_temperature_k and inferred_surface_temperature_k are kept strictly distinct; interpret differences only where sufficient_coverage is true.",
        "ingestion": {
            "total_rows": counts.total_rows,
            "accepted_rows": counts.accepted_rows,
            "rejected_rows": counts.rejected_rows,
            "flagged_rows": counts.flagged_rows,
            "missing_rows": counts.missing_rows
        },
        "summary": {
            "bin_count": bins.len(),
            "sufficient_coverage_bins": sufficient_bins,
            "min_coverage_fraction": min_coverage_fraction
        },
        "bins": bin_json
    });
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    Ok(payload.to_string())
}

/// Run a read-only hidden-trace prediction puzzle over unit-bearing CSV bytes.
pub fn evaluate_hidden_trace_puzzle_csv(
    bytes: &[u8],
    req: &HarmonicCsvRequest,
    cutoff_time: f64,
    predicted_values: Option<&[f64]>,
) -> Result<String, String> {
    let source_sha256 = sha256_hex(bytes);
    let (time_unit, value_unit, mut samples, _) = parse_harmonic_csv_bytes(bytes, req)?;
    samples.sort_by(|a, b| a.time.total_cmp(&b.time));

    // If caller omits predictions, produce an automated baseline harmonic forecast
    // trained strictly on the visible prefix (`t < cutoff_time`).
    let (visible, hidden): (Vec<_>, Vec<_>) =
        samples.iter().copied().partition(|s| s.time < cutoff_time);
    if visible.is_empty() || hidden.is_empty() {
        return Err("cutoff_time must leave non-empty visible prefix and hidden tail".to_owned());
    }
    let preds: Vec<f64> = if let Some(user_preds) = predicted_values {
        user_preds.to_vec()
    } else {
        let fit = fit_uneven_harmonic(
            &visible,
            HarmonicFitConfig {
                period: req.period,
                harmonics: req.harmonics,
                include_linear_drift: req.include_linear_drift,
                holdout_start_time: None,
                gap_threshold: req.gap_threshold,
            },
        )
        .map_err(|e| format!("baseline visible fit failed: {e}"))?;
        hidden
            .iter()
            .map(|s| fit.solution.predict(s.time))
            .collect()
    };
    let score = score_hidden_trace_prediction(&samples, cutoff_time, &preds)
        .map_err(|e| format!("hidden trace score failed: {e}"))?;

    Ok(json!({
        "schema": FIELD_PUZZLE_SCHEMA,
        "source_sha256": source_sha256,
        "source_mutated": false,
        "units": { "time": time_unit, "value": value_unit },
        "cutoff_time": cutoff_time,
        "used_baseline_harmonic_forecast": predicted_values.is_none(),
        "visible_count": score.visible_count,
        "hidden_count": score.hidden_count,
        "rmse": score.rmse,
        "mean_abs_z": score.mean_abs_z,
        "within_2sigma_fraction": score.within_2sigma_fraction
    })
    .to_string())
}

fn split_flat_csv_row(line: &str) -> Result<Vec<String>, String> {
    if line.bytes().any(|b| b < 0x20 && b != b'\t' && b != b'\r') {
        return Err("control character in CSV line".to_owned());
    }
    let trimmed = line.strip_suffix('\r').unwrap_or(line);
    let mut fields = Vec::new();
    for raw in trimmed.split(',') {
        let s = raw.trim();
        let unquoted = if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
            let inner = &s[1..s.len() - 1];
            if inner.contains('"') {
                return Err("embedded quote unsupported in flat CSV".to_owned());
            }
            inner
        } else if s.contains('"') {
            return Err("unmatched quote in flat CSV".to_owned());
        } else {
            s
        };
        fields.push(unquoted.to_owned());
    }
    Ok(fields)
}

fn find_unique_col(headers: &[String], name: &str) -> Result<usize, String> {
    let mut found = None;
    for (idx, h) in headers.iter().enumerate() {
        if h == name {
            if found.is_some() {
                return Err(format!("duplicate column '{name}' in CSV header"));
            }
            found = Some(idx);
        }
    }
    found.ok_or_else(|| format!("missing required column '{name}' in CSV header"))
}

fn resolve_explicit_unit(column_name: &str, explicit: Option<&str>) -> Option<String> {
    if let Some(u) = explicit.map(str::trim).filter(|s| !s.is_empty()) {
        return Some(u.to_owned());
    }
    // Check parenthesized unit like `p (mbar)` or `pressure (Pa)`
    if let Some(open) = column_name.rfind('(')
        && let Some(close) = column_name[open + 1..].find(')')
    {
        let u = column_name[open + 1..open + 1 + close].trim();
        if !u.is_empty() {
            return Some(u.to_owned());
        }
    }
    // Check known SI/planetary unit suffixes like `_pa`, `_k`, `_s`, `_sol`, `_hr`, `_mbar`, `_ms`, `_ml`, `_mm2`
    let lower = column_name.to_ascii_lowercase();
    for (suffix, canonical) in [
        ("_kpa", "kPa"),
        ("_mbar", "mbar"),
        ("_pa", "Pa"),
        ("_sol", "sol"),
        ("_hr", "hr"),
        ("_ms", "ms"),
        ("_ml", "mL"),
        ("_mm2", "mm^2"),
        ("_k", "K"),
        ("_s", "s"),
        ("_m", "m"),
    ] {
        if lower.ends_with(suffix) && lower.len() > suffix.len() {
            return Some(canonical.to_owned());
        }
    }
    None
}

fn decode_f64_vec(val: &Value, expected_len: usize) -> Result<Vec<f64>, String> {
    let arr = val
        .as_array()
        .ok_or_else(|| "checkpoint array field missing or malformed".to_owned())?;
    if arr.len() != expected_len {
        return Err("checkpoint vector length mismatch".to_owned());
    }
    let mut out = Vec::with_capacity(expected_len);
    for item in arr {
        let v = item
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| "checkpoint contains non-finite number".to_owned())?;
        out.push(v);
    }
    Ok(out)
}

fn canonical_digest(val: &Value) -> String {
    match to_canonical_json(val) {
        Ok(s) => sha256_hex(s.as_bytes()),
        Err(_) => sha256_hex(val.to_string().as_bytes()),
    }
}
