//! Wave 6 offline field data services:
//! - Unit-bearing CSV ingestion with explicit counters for accepted, rejected,
//!   duplicated, flagged, and missing rows (never mutates original files).
//! - Uneven-timestamp harmonic weighted least-squares analysis (`fart.field-harmonic/v1`)
//!   with held-out fold cross-validation, gap reporting, and lag-1 residual correlation.
//! - Atomic verified checkpoints (`fart.field-checkpoint/v1`) bound to input SHA-256
//!   and every analysis parameter, read safely via bounded regular-file/no-symlink I/O.
//! - Planetary radiometer channel comparison (`fart.field-channels/v1`) keeping
//!   brightness temperature distinct from inferred surface temperature and gating
//!   interpretation on per-bin sampling coverage.
//! - Read-only hidden-trace prediction puzzle scoring (`fart.field-puzzle/v1`).

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::Path;

use fart_core::timeseries::{
    HarmonicFitConfig, HarmonicNormalAccumulator, HarmonicNormalSolution, MAX_CHANNEL_BINS,
    TimeSeriesSample, fit_uneven_harmonic, score_hidden_trace_prediction,
};
use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::artifact::{privacy_lint, write_artifact_atomic};
use crate::json::{Limits, document};
use crate::profiles::{has_unsafe_text_char, sanitize_token};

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
const MAX_FIELD_COLUMNS: usize = 256;
const MAX_FIELD_ROWS: usize = 500_000;
const MAX_CHECKPOINT_BYTES: usize = 256 * 1024;
const MAX_CHECKPOINT_WRITES: usize = 64;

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
    /// Rows with duplicate timestamps (`t == prev_t` after stable time ordering).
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
///
/// Deduplicates identical timestamps after sorting by `(time, row_index)` so
/// peak memory stays strictly bounded without an auxiliary `HashSet`.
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
                sanitize_token(&req.time_column)
            )
        })?;
    let value_unit = resolve_explicit_unit(&req.value_column, req.value_unit.as_deref())
        .ok_or_else(|| {
            format!(
                "missing explicit value unit for column '{}' (supply --value-unit or unit suffix like _pa/_k/_mbar/(Pa))",
                sanitize_token(&req.value_column)
            )
        })?;

    let mut counts = IngestionCounts::default();
    let mut samples = Vec::new();

    for (row_idx, raw_line) in lines.enumerate() {
        if raw_line.trim().is_empty() {
            continue;
        }
        if counts.total_rows >= MAX_FIELD_ROWS {
            return Err(format!("field CSV exceeds {MAX_FIELD_ROWS} row limit"));
        }
        counts.total_rows += 1;
        if raw_line.len() > MAX_FIELD_LINE_BYTES {
            counts.rejected_rows += 1;
            continue;
        }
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
        samples.push(TimeSeriesSample {
            row_index: row_idx,
            time: norm_t,
            value,
            sigma,
            quality_ok: true,
        });
    }

    // Sort by `(time, row_index)` and deduplicate identical timestamps keeping the first row.
    samples.sort_by(|a, b| {
        a.time
            .total_cmp(&b.time)
            .then_with(|| a.row_index.cmp(&b.row_index))
    });
    let mut write_idx = 0usize;
    let mut prev_bits: Option<u64> = None;
    for read_idx in 0..samples.len() {
        let bits = samples[read_idx].time.to_bits();
        if prev_bits == Some(bits) {
            counts.duplicate_timestamps += 1;
            continue;
        }
        prev_bits = Some(bits);
        if write_idx != read_idx {
            samples[write_idx] = samples[read_idx];
        }
        write_idx += 1;
    }
    samples.truncate(write_idx);
    counts.accepted_rows = samples.len();

    Ok((time_unit, value_unit, samples, counts))
}

/// Run offline uneven-timestamp harmonic analysis on unit-bearing CSV bytes.
pub fn analyze_harmonic_csv(
    bytes: &[u8],
    source_label: &str,
    req: &HarmonicCsvRequest,
) -> Result<String, String> {
    let safe_label = safe_source_label(source_label);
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

    Ok(build_harmonic_report_json(
        &safe_label,
        &source_sha256,
        bytes.len(),
        &time_unit,
        &value_unit,
        counts,
        req.period,
        &fit.solution,
        fit.training_count,
        fit.holdout_count,
        fit.gap_count,
        fit.max_gap,
        fit.mean_step,
        fit.train_rmse,
        fit.train_reduced_chi2,
        fit.train_lag1_autocorr,
        fit.holdout_rmse,
        fit.holdout_mae,
        fit.holdout_lag1_autocorr,
        None,
    ))
}

/// Resumable chunked harmonic analysis supporting mid-run interruption and
/// verified checkpoint restoration (`WORKBENCH.md` Offline field test).
///
/// Checkpoints are read via bounded non-blocking regular-file/no-symlink I/O,
/// bind every model/column/holdout parameter under `checkpoint_sha256`, cap
/// disk `fsync` flushes to `MAX_CHECKPOINT_WRITES`, and emit the complete
/// `fart.field-harmonic/v1` schema on completion.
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
    if !req.period.is_finite() || req.period <= 0.0 {
        return Err("period must be positive and finite".to_owned());
    }
    if req.harmonics == 0 || req.harmonics > 6 {
        return Err("harmonics must be in 1..=6".to_owned());
    }
    if !req.gap_threshold.is_finite() || req.gap_threshold <= 0.0 {
        return Err("gap_threshold must be positive and finite".to_owned());
    }
    if let Some(h) = req.holdout_start_time
        && !h.is_finite()
    {
        return Err("holdout_start_time must be finite".to_owned());
    }

    let safe_label = safe_source_label(source_label);
    let source_sha256 = sha256_hex(bytes);
    let (time_unit, value_unit, samples, counts) = parse_harmonic_csv_bytes(bytes, req)?;

    let (gap_count, max_gap, mean_step) = compute_gap_stats(&samples, req.gap_threshold);
    let (train_slice, holdout_slice): (&[TimeSeriesSample], &[TimeSeriesSample]) =
        if let Some(cutoff) = req.holdout_start_time {
            let split = samples.partition_point(|s| s.time < cutoff);
            (&samples[..split], &samples[split..])
        } else {
            (&samples[..], &samples[0..0])
        };
    if train_slice.is_empty() {
        return Err("no training samples available for checkpointed harmonic fit".to_owned());
    }
    let t_ref = train_slice[0].time;

    // Load and strictly verify existing checkpoint via bounded regular-file/no-symlink read.
    let (mut cursor, mut acc, resumed_from_checkpoint) = if let Some(raw_cp) =
        read_regular_checkpoint_bounded(checkpoint_path)?
    {
        let cp = document(&raw_cp, Limits::RESERVOIR)
            .map_err(|e| format!("corrupt checkpoint JSON: {}", e.reason_code))?;
        let obj = cp
            .as_object()
            .ok_or_else(|| "corrupt checkpoint: expected JSON object".to_owned())?;
        check_checkpoint_keys(obj)?;
        if obj.get("schema").and_then(Value::as_str) != Some(FIELD_CHECKPOINT_SCHEMA) {
            return Err("checkpoint schema mismatch".to_owned());
        }
        if obj.get("source_sha256").and_then(Value::as_str) != Some(source_sha256.as_str()) {
            return Err(
                "checkpoint source_sha256 does not match current input (refusing stale checkpoint)"
                    .to_owned(),
            );
        }
        let claimed = obj
            .get("checkpoint_sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| "checkpoint missing checkpoint_sha256".to_owned())?
            .to_owned();
        let mut without_hash = cp.clone();
        if let Some(m) = without_hash.as_object_mut() {
            m.remove("checkpoint_sha256");
        }
        if canonical_digest(&without_hash) != claimed {
            return Err(
                "checkpoint digest verification failed (tampered or truncated checkpoint)"
                    .to_owned(),
            );
        }

        // Strictly verify every bound model, column, unit, and holdout parameter.
        if obj.get("time_column").and_then(Value::as_str) != Some(req.time_column.as_str())
            || obj.get("value_column").and_then(Value::as_str) != Some(req.value_column.as_str())
            || opt_json_str(obj.get("sigma_column"))? != req.sigma_column.as_deref()
            || opt_json_str(obj.get("quality_column"))? != req.quality_column.as_deref()
            || obj.get("time_unit").and_then(Value::as_str) != Some(time_unit.as_str())
            || obj.get("value_unit").and_then(Value::as_str) != Some(value_unit.as_str())
        {
            return Err(
                "checkpoint column or unit configuration differs from current request".to_owned(),
            );
        }
        let cp_holdout = match obj.get("holdout_start_time") {
            Some(Value::Null) | None => None,
            Some(v) => Some(
                v.as_f64()
                    .filter(|x| x.is_finite())
                    .ok_or_else(|| "checkpoint invalid holdout_start_time".to_owned())?,
            ),
        };
        if cp_holdout.map(f64::to_bits) != req.holdout_start_time.map(f64::to_bits) {
            return Err("checkpoint holdout_start_time differs from current request".to_owned());
        }
        let cp_period = obj
            .get("period")
            .and_then(Value::as_f64)
            .ok_or_else(|| "checkpoint invalid period".to_owned())?;
        let cp_harmonics = obj
            .get("harmonics")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or_else(|| "checkpoint invalid harmonics".to_owned())?;
        let cp_drift = obj
            .get("include_linear_drift")
            .and_then(Value::as_bool)
            .ok_or_else(|| "checkpoint invalid include_linear_drift".to_owned())?;
        let cp_tref = obj
            .get("t_ref")
            .and_then(Value::as_f64)
            .ok_or_else(|| "checkpoint invalid t_ref".to_owned())?;
        let cp_total_train = obj
            .get("total_train_rows")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or_else(|| "checkpoint invalid total_train_rows".to_owned())?;
        if cp_period.to_bits() != req.period.to_bits()
            || cp_harmonics != req.harmonics
            || cp_drift != req.include_linear_drift
            || cp_tref.to_bits() != t_ref.to_bits()
            || cp_total_train != train_slice.len()
        {
            return Err(
                "checkpoint model parameters or training length differ from current request"
                    .to_owned(),
            );
        }

        let saved_cursor = obj
            .get("processed_train_rows")
            .and_then(Value::as_u64)
            .and_then(|v| usize::try_from(v).ok())
            .ok_or_else(|| "checkpoint invalid processed_train_rows".to_owned())?;
        if saved_cursor > train_slice.len() {
            return Err("checkpoint cursor exceeds training sample count".to_owned());
        }
        let saved_count = obj
            .get("count")
            .and_then(Value::as_u64)
            .ok_or_else(|| "checkpoint invalid count".to_owned())?;
        if usize::try_from(saved_count).ok() != Some(saved_cursor) {
            return Err("checkpoint count disagrees with cursor".to_owned());
        }

        let mut restored = HarmonicNormalAccumulator::new(
            req.period,
            req.harmonics,
            req.include_linear_drift,
            t_ref,
        )
        .map_err(|e| e.to_owned())?;
        let p = restored.param_count;
        let xtx = decode_f64_vec(&cp["xtx"], p * p)?;
        let xty = decode_f64_vec(&cp["xty"], p)?;
        let ywy = obj
            .get("ywy")
            .and_then(Value::as_f64)
            .filter(|v| v.is_finite() && *v >= 0.0)
            .ok_or_else(|| "checkpoint invalid ywy".to_owned())?;
        // Validate normal matrix symmetry, non-negative diagonal, and zero state when cursor == 0.
        for i in 0..p {
            if xtx[i * p + i] < 0.0 {
                return Err("checkpoint normal matrix has negative diagonal".to_owned());
            }
            for j in (i + 1)..p {
                let diff = (xtx[i * p + j] - xtx[j * p + i]).abs();
                let scale = xtx[i * p + j].abs().max(xtx[j * p + i].abs()).max(1.0);
                if diff > 1e-12 * scale {
                    return Err("checkpoint normal matrix is not symmetric".to_owned());
                }
            }
        }
        if saved_cursor == 0
            && (xtx.iter().any(|&v| v != 0.0) || xty.iter().any(|&v| v != 0.0) || ywy != 0.0)
        {
            return Err("checkpoint has non-zero accumulators at cursor 0".to_owned());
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

    // Cap total fsync/rename disk flushes per invocation while always flushing on
    // interrupt and on final completion.
    let remaining_rows = train_slice.len().saturating_sub(cursor);
    let remaining_chunks = remaining_rows.div_ceil(chunk_rows).max(1);
    let persist_stride = remaining_chunks.div_ceil(MAX_CHECKPOINT_WRITES).max(1);

    let mut chunks_this_call = 0usize;
    while cursor < train_slice.len() {
        let end = (cursor + chunk_rows).min(train_slice.len());
        for s in &train_slice[cursor..end] {
            acc.push(s.time, s.value, s.sigma)
                .map_err(|e| e.to_owned())?;
        }
        cursor = end;
        chunks_this_call += 1;

        let interrupting_now = interrupt_after_chunks
            .is_some_and(|limit| chunks_this_call >= limit && cursor < train_slice.len());
        let should_persist = interrupting_now
            || cursor >= train_slice.len()
            || chunks_this_call.is_multiple_of(persist_stride);

        if should_persist {
            let cp_sha = persist_checkpoint_atomic(
                checkpoint_path,
                &safe_label,
                &source_sha256,
                req,
                &time_unit,
                &value_unit,
                t_ref,
                cursor,
                train_slice.len(),
                &acc,
            )?;
            if interrupting_now {
                return Ok((
                    json!({
                        "schema": FIELD_CHECKPOINT_SCHEMA,
                        "status": "interrupted",
                        "resumed_from_checkpoint": resumed_from_checkpoint,
                        "source_sha256": source_sha256,
                        "processed_train_rows": cursor,
                        "total_train_rows": train_slice.len(),
                        "checkpoint_sha256": cp_sha
                    })
                    .to_string(),
                    false,
                ));
            }
        }
    }

    let solution = acc
        .solve()
        .map_err(|e| format!("harmonic solve failed: {e}"))?;
    let (train_rmse, train_reduced_chi2, train_lag1_autocorr) =
        eval_residuals(train_slice, &solution, true)?;
    let (holdout_rmse, holdout_mae, holdout_lag1_autocorr) = if holdout_slice.is_empty() {
        (None, None, None)
    } else {
        let (h_rmse, _, h_lag1) = eval_residuals(holdout_slice, &solution, false)?;
        let h_mae = holdout_slice
            .iter()
            .map(|s| (s.value - solution.predict(s.time)).abs())
            .sum::<f64>()
            / (holdout_slice.len() as f64);
        if !h_mae.is_finite() {
            return Err("holdout MAE overflow".to_owned());
        }
        (Some(h_rmse), Some(h_mae), h_lag1)
    };

    let out = build_harmonic_report_json(
        &safe_label,
        &source_sha256,
        bytes.len(),
        &time_unit,
        &value_unit,
        counts,
        req.period,
        &solution,
        train_slice.len(),
        holdout_slice.len(),
        gap_count,
        max_gap,
        mean_step,
        train_rmse,
        train_reduced_chi2,
        train_lag1_autocorr,
        holdout_rmse,
        holdout_mae,
        holdout_lag1_autocorr,
        Some(resumed_from_checkpoint),
    );
    Ok((out, true))
}

/// Compare planetary radiometer channels from CSV keeping `brightness_temperature_k`
/// distinct from `inferred_surface_temperature_k` and reporting bin coverage.
///
/// Accumulates directly into bounded `(terrain_class, bin)` buckets without
/// materializing every CSV row in memory.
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
    if bin_width_hr == 0 || !24u32.is_multiple_of(bin_width_hr) {
        return Err("bin_width_hr must evenly divide 24".to_owned());
    }
    if expected_samples_per_bin == 0 {
        return Err("expected_samples_per_bin must be positive".to_owned());
    }
    if !min_coverage_fraction.is_finite() || !(0.0..=1.0).contains(&min_coverage_fraction) {
        return Err("min_coverage_fraction must be finite in [0, 1]".to_owned());
    }
    let safe_label = safe_source_label(source_label);
    let source_sha256 = sha256_hex(bytes);
    let text = std::str::from_utf8(bytes)
        .map_err(|_| "planetary channel CSV must be valid UTF-8".to_owned())?;
    let mut lines = text.lines();
    let header_line = lines
        .next()
        .ok_or_else(|| "planetary channel CSV is empty".to_owned())?;
    if header_line.len() > MAX_FIELD_LINE_BYTES {
        return Err("planetary channel CSV header exceeds 64 KiB".to_owned());
    }
    let headers = split_flat_csv_row(header_line)?;
    let terrain_idx = find_unique_col(&headers, "terrain_class")?;
    let lt_idx = find_unique_col(&headers, "local_time_hr")?;
    let bright_idx = find_unique_col(&headers, "brightness_temperature_k")?;
    let surf_idx = find_unique_col(&headers, "inferred_surface_temperature_k")?;
    let quality_idx = if headers.iter().any(|h| h == "quality_flag") {
        Some(find_unique_col(&headers, "quality_flag")?)
    } else {
        None
    };

    let mut bins: BTreeMap<(String, u32), (usize, f64, f64)> = BTreeMap::new();
    let mut counts = IngestionCounts::default();
    for raw_line in lines {
        if raw_line.trim().is_empty() {
            continue;
        }
        if counts.total_rows >= MAX_FIELD_ROWS {
            return Err(format!(
                "planetary channel CSV exceeds {MAX_FIELD_ROWS} row limit"
            ));
        }
        counts.total_rows += 1;
        if raw_line.len() > MAX_FIELD_LINE_BYTES {
            counts.rejected_rows += 1;
            continue;
        }
        let Ok(cols) = split_flat_csv_row(raw_line) else {
            counts.rejected_rows += 1;
            continue;
        };
        if cols.len() != headers.len() {
            counts.rejected_rows += 1;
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
        let terrain = cols[terrain_idx].trim();
        let lt_s = cols[lt_idx].trim();
        let tb_s = cols[bright_idx].trim();
        let ts_s = cols[surf_idx].trim();
        if terrain.is_empty() || lt_s.is_empty() || tb_s.is_empty() || ts_s.is_empty() {
            counts.missing_rows += 1;
            continue;
        }
        if terrain.len() > 64 || terrain.chars().any(has_unsafe_text_char) {
            counts.rejected_rows += 1;
            continue;
        }
        let (Ok(lt), Ok(tb), Ok(ts)) = (
            lt_s.parse::<f64>(),
            tb_s.parse::<f64>(),
            ts_s.parse::<f64>(),
        ) else {
            counts.rejected_rows += 1;
            continue;
        };
        if !lt.is_finite() || !tb.is_finite() || tb <= 0.0 || !ts.is_finite() || ts <= 0.0 {
            counts.rejected_rows += 1;
            continue;
        }
        let hr = lt.rem_euclid(24.0);
        let bin_start =
            (((hr / (bin_width_hr as f64)).floor() as u32) * bin_width_hr).min(24 - bin_width_hr);
        let key = (terrain.to_owned(), bin_start);
        if !bins.contains_key(&key) && bins.len() >= MAX_CHANNEL_BINS {
            return Err(format!(
                "planetary channel CSV exceeds {MAX_CHANNEL_BINS} distinct (terrain, bin) groups"
            ));
        }
        let entry = bins.entry(key).or_insert((0, 0.0, 0.0));
        let nb = entry.1 + tb;
        let ni = entry.2 + ts;
        if !nb.is_finite() || !ni.is_finite() {
            return Err("planetary channel temperature sum overflow".to_owned());
        }
        entry.0 += 1;
        entry.1 = nb;
        entry.2 = ni;
        counts.accepted_rows += 1;
    }
    if bins.is_empty() {
        return Err("no valid planetary channel samples".to_owned());
    }

    let mut sufficient_bins = 0usize;
    let mut bin_json = Vec::with_capacity(bins.len());
    for ((terrain_class, bin_start), (n, b_sum, i_sum)) in &bins {
        let b_mean = *b_sum / (*n as f64);
        let i_mean = *i_sum / (*n as f64);
        let cov = (*n as f64 / expected_samples_per_bin as f64).min(1.0);
        let sufficient = cov >= min_coverage_fraction;
        if sufficient {
            sufficient_bins += 1;
        }
        bin_json.push(json!({
            "terrain_class": terrain_class,
            "local_time_bin_start_hr": bin_start,
            "local_time_bin_width_hr": bin_width_hr,
            "sample_count": n,
            "expected_samples_per_bin": expected_samples_per_bin,
            "sampling_coverage_fraction": cov,
            "sufficient_coverage": sufficient,
            "brightness_mean_k": b_mean,
            "inferred_surface_mean_k": i_mean,
            "mean_diff_inferred_minus_brightness_k": i_mean - b_mean
        }));
    }
    let mut payload = json!({
        "schema": FIELD_CHANNELS_SCHEMA,
        "source_label": safe_label,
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
    if !cutoff_time.is_finite() {
        return Err("cutoff_time must be finite".to_owned());
    }
    let source_sha256 = sha256_hex(bytes);
    let (time_unit, value_unit, samples, _) = parse_harmonic_csv_bytes(bytes, req)?;

    let split = samples.partition_point(|s| s.time < cutoff_time);
    let visible = &samples[..split];
    let hidden = &samples[split..];
    if visible.is_empty() || hidden.is_empty() {
        return Err("cutoff_time must leave non-empty visible prefix and hidden tail".to_owned());
    }
    let preds: Vec<f64> = if let Some(user_preds) = predicted_values {
        user_preds.to_vec()
    } else {
        let fit = fit_uneven_harmonic(
            visible,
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

#[allow(clippy::too_many_arguments)]
fn build_harmonic_report_json(
    source_label: &str,
    source_sha256: &str,
    source_bytes: usize,
    time_unit: &str,
    value_unit: &str,
    counts: IngestionCounts,
    period: f64,
    solution: &HarmonicNormalSolution,
    training_count: usize,
    holdout_count: usize,
    gap_count: usize,
    max_gap: f64,
    mean_step: f64,
    train_rmse: f64,
    train_reduced_chi2: Option<f64>,
    train_lag1_autocorr: Option<f64>,
    holdout_rmse: Option<f64>,
    holdout_mae: Option<f64>,
    holdout_lag1_autocorr: Option<f64>,
    resumed_from_checkpoint: Option<bool>,
) -> String {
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
    let mut payload = json!({
        "schema": FIELD_HARMONIC_SCHEMA,
        "source_label": source_label,
        "source_sha256": source_sha256,
        "source_bytes": source_bytes,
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
            "training_count": training_count,
            "holdout_count": holdout_count,
            "gap_count": gap_count,
            "max_gap": max_gap,
            "mean_step": mean_step
        },
        "fit": {
            "period": period,
            "t_ref": solution.t_ref,
            "offset": solution.offset,
            "linear_drift": solution.linear_drift,
            "harmonics": components,
            "rank": solution.rank,
            "param_count": solution.param_count,
            "rank_deficient": solution.rank_deficient,
            "condition_number": cond,
            "param_std_errors": solution.param_std_errors,
            "train_rmse": train_rmse,
            "train_reduced_chi2": train_reduced_chi2,
            "train_lag1_autocorr": train_lag1_autocorr,
            "holdout_rmse": holdout_rmse,
            "holdout_mae": holdout_mae,
            "holdout_lag1_autocorr": holdout_lag1_autocorr
        },
        "nonclaim": "Offline time-series analysis exercise; retains source digest and residual diagnostics without validating vent physics or qualifying flight operations."
    });
    if let Some(resumed) = resumed_from_checkpoint
        && let Some(obj) = payload.as_object_mut()
    {
        obj.insert("status".to_owned(), json!("completed"));
        obj.insert("resumed_from_checkpoint".to_owned(), json!(resumed));
    }
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    payload.to_string()
}

#[allow(clippy::too_many_arguments)]
fn persist_checkpoint_atomic(
    checkpoint_path: &Path,
    safe_label: &str,
    source_sha256: &str,
    req: &HarmonicCsvRequest,
    time_unit: &str,
    value_unit: &str,
    t_ref: f64,
    cursor: usize,
    total_train_rows: usize,
    acc: &HarmonicNormalAccumulator,
) -> Result<String, String> {
    let mut cp_doc = json!({
        "schema": FIELD_CHECKPOINT_SCHEMA,
        "source_label": safe_label,
        "source_sha256": source_sha256,
        "time_column": req.time_column,
        "value_column": req.value_column,
        "sigma_column": req.sigma_column,
        "quality_column": req.quality_column,
        "time_unit": time_unit,
        "value_unit": value_unit,
        "holdout_start_time": req.holdout_start_time,
        "processed_train_rows": cursor,
        "total_train_rows": total_train_rows,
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
    if cp_bytes.len() > MAX_CHECKPOINT_BYTES {
        return Err("serialized checkpoint exceeds 256 KiB limit".to_owned());
    }
    if !privacy_lint(&cp_bytes) {
        return Err(
            "checkpoint failed privacy_lint (contains host path or secret token)".to_owned(),
        );
    }
    write_artifact_atomic(checkpoint_path, cp_bytes.as_bytes(), true)?;
    Ok(cp_sha)
}

/// Safely read an existing regular checkpoint file without following symlinks,
/// blocking on FIFOs, or allocating unbounded memory.
fn read_regular_checkpoint_bounded(path: &Path) -> Result<Option<Vec<u8>>, String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot inspect checkpoint path: {e}")),
    };
    if meta.file_type().is_symlink() || !meta.file_type().is_file() {
        return Err("checkpoint path must be a regular non-symlink file".to_owned());
    }
    if meta.len() > MAX_CHECKPOINT_BYTES as u64 {
        return Err("checkpoint exceeds 256 KiB limit".to_owned());
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0004) | O_NOFOLLOW (0x0100) on Darwin
        opts.custom_flags(0x0004 | 0x0100);
    }
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "x86")))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0800) | O_NOFOLLOW (0x20000) on Linux x86/x86_64
        opts.custom_flags(0x0800 | 0x20000);
    }
    #[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0800) | O_NOFOLLOW (0x10000) on Linux arm/aarch64
        opts.custom_flags(0x0800 | 0x10000);
    }
    let file = opts
        .open(path)
        .map_err(|e| format!("cannot open regular checkpoint file: {e}"))?;
    let fd_meta = file
        .metadata()
        .map_err(|e| format!("cannot stat opened checkpoint file: {e}"))?;
    if !fd_meta.is_file() {
        return Err("checkpoint path is not a regular file".to_owned());
    }
    let mut buf = Vec::new();
    file.take(MAX_CHECKPOINT_BYTES as u64 + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read checkpoint file: {e}"))?;
    if buf.len() > MAX_CHECKPOINT_BYTES {
        return Err("checkpoint exceeds 256 KiB limit".to_owned());
    }
    Ok(Some(buf))
}

fn check_checkpoint_keys(obj: &Map<String, Value>) -> Result<(), String> {
    const ALLOWED: &[&str] = &[
        "schema",
        "source_label",
        "source_sha256",
        "time_column",
        "value_column",
        "sigma_column",
        "quality_column",
        "time_unit",
        "value_unit",
        "holdout_start_time",
        "processed_train_rows",
        "total_train_rows",
        "period",
        "harmonics",
        "include_linear_drift",
        "t_ref",
        "count",
        "xtx",
        "xty",
        "ywy",
        "checkpoint_sha256",
    ];
    for k in obj.keys() {
        if !ALLOWED.contains(&k.as_str()) {
            return Err(format!("unknown checkpoint field '{}'", sanitize_token(k)));
        }
    }
    Ok(())
}

fn opt_json_str(val: Option<&Value>) -> Result<Option<&str>, String> {
    match val {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err("checkpoint optional string field has invalid type".to_owned()),
    }
}

fn compute_gap_stats(samples: &[TimeSeriesSample], gap_threshold: f64) -> (usize, f64, f64) {
    let mut gap_count = 0usize;
    let mut max_gap = 0.0_f64;
    let mut step_sum = 0.0_f64;
    let mut step_count = 0usize;
    for pair in samples.windows(2) {
        let dt = pair[1].time - pair[0].time;
        if dt > 0.0 {
            step_sum += dt;
            step_count += 1;
            if dt > max_gap {
                max_gap = dt;
            }
            if dt > gap_threshold {
                gap_count += 1;
            }
        }
    }
    let mean_step = if step_count > 0 {
        step_sum / (step_count as f64)
    } else {
        0.0
    };
    (gap_count, max_gap, mean_step)
}

fn eval_residuals(
    slice: &[TimeSeriesSample],
    solution: &HarmonicNormalSolution,
    with_chi2: bool,
) -> Result<(f64, Option<f64>, Option<f64>), String> {
    let res: Vec<f64> = slice
        .iter()
        .map(|s| s.value - solution.predict(s.time))
        .collect();
    let max_abs = res
        .iter()
        .map(|r| r.abs())
        .fold(0.0_f64, |a, v| if v.is_nan() { v } else { a.max(v) });
    if !max_abs.is_finite() {
        return Err("residual overflow".to_owned());
    }
    let rmse = if max_abs == 0.0 || res.is_empty() {
        0.0
    } else {
        let sq: f64 = res.iter().map(|&r| (r / max_abs).powi(2)).sum();
        max_abs * (sq / (res.len() as f64)).sqrt()
    };
    let reduced_chi2 = if with_chi2 && slice.len() > solution.param_count {
        let chi2: f64 = slice
            .iter()
            .zip(&res)
            .map(|(s, &r)| (r / s.sigma).powi(2))
            .sum();
        if chi2.is_finite() {
            Some(chi2 / ((slice.len() - solution.param_count) as f64))
        } else {
            None
        }
    } else {
        None
    };
    let lag1 = if res.len() < 3 {
        None
    } else {
        let mean = res.iter().sum::<f64>() / (res.len() as f64);
        let dmax = res
            .iter()
            .map(|&r| (r - mean).abs())
            .fold(0.0_f64, f64::max);
        if !dmax.is_finite() || dmax == 0.0 {
            None
        } else {
            let den: f64 = res.iter().map(|&r| ((r - mean) / dmax).powi(2)).sum();
            let num: f64 = res
                .windows(2)
                .map(|w| ((w[0] - mean) / dmax) * ((w[1] - mean) / dmax))
                .sum();
            let rho = num / den;
            if rho.is_finite() {
                Some(rho.clamp(-1.0, 1.0))
            } else {
                None
            }
        }
    };
    Ok((rmse, reduced_chi2, lag1))
}

fn safe_source_label(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(raw);
    let clean = sanitize_token(base);
    if clean.is_empty() {
        "input.csv".to_owned()
    } else {
        clean
    }
}

fn split_flat_csv_row(line: &str) -> Result<Vec<String>, String> {
    let trimmed = line.strip_suffix('\r').unwrap_or(line);
    if trimmed
        .chars()
        .any(|c| c != '\t' && has_unsafe_text_char(c))
    {
        return Err("control or BiDi character in CSV line".to_owned());
    }
    let mut fields = Vec::new();
    for raw in trimmed.split(',') {
        if fields.len() >= MAX_FIELD_COLUMNS {
            return Err(format!("CSV row exceeds {MAX_FIELD_COLUMNS} column limit"));
        }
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
                return Err(format!(
                    "duplicate column '{}' in CSV header",
                    sanitize_token(name)
                ));
            }
            found = Some(idx);
        }
    }
    found.ok_or_else(|| {
        format!(
            "missing required column '{}' in CSV header",
            sanitize_token(name)
        )
    })
}

fn resolve_explicit_unit(column_name: &str, explicit: Option<&str>) -> Option<String> {
    if let Some(u) = explicit
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 32 && !s.chars().any(has_unsafe_text_char))
    {
        return Some(u.to_owned());
    }
    if let Some(open) = column_name.rfind('(')
        && let Some(close) = column_name[open + 1..].find(')')
    {
        let u = column_name[open + 1..open + 1 + close].trim();
        if !u.is_empty() && u.len() <= 32 && !u.chars().any(has_unsafe_text_char) {
            return Some(u.to_owned());
        }
    }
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
