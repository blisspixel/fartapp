//! Deterministic parallel batch solve engine (`#117`) and bounded caller-carried
//! MCP study continuation (`#119`), sharing one typed row evaluator & row-ordered
//! digest fold across `fart batch`, worker `eval_batch`, and MCP `study_eval`.

use std::collections::HashMap;
use std::fmt::Write as _;

use fart_core::prng::{Philox4x32, Seed256};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::bench::{BenchScalarRow, bench_input_digest, capture_with_options, solve_bench_scalars};
use crate::json::{Limits, document};
use crate::worker::validate_bench_inputs;

/// Maximum rows allowed in one explicit `fart batch` invocation.
pub const MAX_BATCH_COUNT: usize = 100_000;
/// Maximum blocks declared in an MCP `study_eval` design.
pub const MAX_STUDY_TOTAL_BLOCKS: usize = 64;
/// Maximum rows per declared block in `study_eval`.
pub const MAX_STUDY_BLOCK_SIZE: usize = 4_096;
/// Maximum blocks executed in a single bounded `study_eval` call.
pub const MAX_STUDY_CALL_BLOCKS: usize = 8;
/// Initial hash chain state before folding row 0.
const GENESIS_DIGEST: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// Exact warning emitted with carried study continuation state.
pub const UNVERIFIED_CARRY_NOTICE: &str =
    "Carried state is caller-supplied and unverified until replayed offline with replay_command.";

/// Quasi-random or PRNG sample sequence generator over the verified 4D bench domain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchSampler {
    /// Random-access low-discrepancy Cranley-Patterson shifted Halton-4 sequence.
    Sobol,
    /// Counter-based O(1) Philox4x32-10 PRNG stream.
    Philox,
}

impl BatchSampler {
    /// Parse sampler name (`sobol` | `halton` | `philox`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sobol" | "halton" | "qmc" => Ok(Self::Sobol),
            "philox" | "prng" => Ok(Self::Philox),
            other => Err(format!("unknown sampler `{other}`; use sobol or philox")),
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Sobol => "sobol",
            Self::Philox => "philox",
        }
    }
}

/// Target scalar observable summarized by batch and study estimators.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchObservable {
    /// 99% excess-mass blowdown duration `t99_s`.
    T99S,
    /// 90% excess-mass blowdown duration `t90_s`.
    T90S,
    /// Full blowdown duration `elapsed_s`.
    ElapsedS,
    /// Recoil impulse `impulse_ns`.
    ImpulseNs,
    /// Natural log of `t99_s`.
    LogT99,
}

impl BatchObservable {
    /// Parse observable name.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "t99" | "t99_s" => Ok(Self::T99S),
            "t90" | "t90_s" => Ok(Self::T90S),
            "elapsed" | "elapsed_s" | "clock" => Ok(Self::ElapsedS),
            "impulse" | "impulse_ns" | "recoil" => Ok(Self::ImpulseNs),
            "log_t99" | "log_t99_s" | "clock-log" => Ok(Self::LogT99),
            other => Err(format!(
                "unknown observable `{other}`; use t99_s, t90_s, elapsed_s, impulse_ns, or log_t99_s"
            )),
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::T99S => "t99_s",
            Self::T90S => "t90_s",
            Self::ElapsedS => "elapsed_s",
            Self::ImpulseNs => "impulse_ns",
            Self::LogT99 => "log_t99_s",
        }
    }

    /// Extract observable scalar from one solved bench row.
    pub fn extract(self, row: &BenchScalarRow) -> f64 {
        match self {
            Self::T99S => row.t99_s,
            Self::T90S => row.t90_s,
            Self::ElapsedS => row.elapsed_s,
            Self::ImpulseNs => row.impulse_ns,
            Self::LogT99 => row.t99_s.max(1e-12).ln(),
        }
    }
}

/// Evaluation detail mode per row in `fart batch`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchMode {
    /// Fast physics-only scalar path (default; skips WAV/spectrogram synthesis).
    PhysicsScalars,
    /// Full capture without spectrogram (projection-on-read).
    FullBenchNoSpectrum,
}

impl BatchMode {
    /// Parse batch mode (`physics` | `full`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "physics" | "scalars" | "physics-only" => Ok(Self::PhysicsScalars),
            "full" | "bench" => Ok(Self::FullBenchNoSpectrum),
            other => Err(format!("unknown mode `{other}`; use physics or full")),
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PhysicsScalars => "physics",
            Self::FullBenchNoSpectrum => "full",
        }
    }
}

fn van_der_corput(mut n: u64, base: u64) -> f64 {
    let mut inv = 1.0_f64 / base as f64;
    let mut f = 0.0_f64;
    while n > 0 {
        f += (n % base) as f64 * inv;
        n /= base;
        inv /= base as f64;
    }
    f
}

/// Deterministically generate `[volume_ml, area_mm2, cd, overpressure_pa]` for `row_index`
/// in strict verified bench bounds using an O(1) random-access sequence.
pub fn sample_bench_inputs(sampler: BatchSampler, seed: u64, row_index: usize) -> [f64; 4] {
    let rng = Philox4x32::from_seed_and_tag(Seed256::from_u64(seed), "fart.batch.sample/v1");
    let u = match sampler {
        BatchSampler::Philox => {
            let b = rng.block(row_index as u64);
            let hi = (u64::from(b[0]) << 32) | u64::from(b[1]);
            let lo = (u64::from(b[2]) << 32) | u64::from(b[3]);
            [
                ((hi >> 11) as f64) / ((1u64 << 53) as f64),
                ((lo >> 11) as f64) / ((1u64 << 53) as f64),
                rng.unit_f64((row_index as u64).wrapping_mul(2).wrapping_add(1)),
                rng.unit_f64((row_index as u64).wrapping_mul(2).wrapping_add(2)),
            ]
        }
        BatchSampler::Sobol => {
            let shift = [
                rng.unit_f64(0),
                rng.unit_f64(1),
                rng.unit_f64(2),
                rng.unit_f64(3),
            ];
            let bases = [2_u64, 3, 5, 7];
            let mut out = [0.0_f64; 4];
            for d in 0..4 {
                out[d] = (van_der_corput((row_index + 1) as u64, bases[d]) + shift[d]).fract();
            }
            out
        }
    };
    [
        50.0 + u[0] * 150.0,
        0.5 + u[1] * 1.5,
        0.6 + u[2] * 0.3,
        350.0 + u[3] * 3_850.0,
    ]
}

/// Request parameters for deterministic parallel batch solves.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchRequest {
    /// Total rows to evaluate (`1..=100_000`) when `explicit_rows` is empty.
    pub count: usize,
    /// Sampler kind.
    pub sampler: BatchSampler,
    /// Target observable summarized in output.
    pub observable: BatchObservable,
    /// Row evaluation detail mode.
    pub mode: BatchMode,
    /// Deterministic sample seed.
    pub seed: u64,
    /// Worker threads via `std::thread::scope` (`1..=32`).
    pub threads: usize,
    /// Optional fixed stopping relative 95% CI half-width (e.g. `0.02` = 2%).
    pub tolerance_rel: Option<f64>,
    /// Block size used for tolerance checking and cache checkpoints (`>= 1`).
    pub block_size: usize,
    /// Explicit `[volume_ml, area_mm2, cd, overpressure_pa]` rows overriding sampler generation.
    pub explicit_rows: Vec<[f64; 4]>,
}

impl Default for BatchRequest {
    fn default() -> Self {
        Self {
            count: 256,
            sampler: BatchSampler::Sobol,
            observable: BatchObservable::T99S,
            mode: BatchMode::PhysicsScalars,
            seed: 42,
            threads: 4,
            tolerance_rel: None,
            block_size: 256,
            explicit_rows: Vec::new(),
        }
    }
}

/// Quantitative statistical summary across evaluated rows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BatchStats {
    /// Rows evaluated cleanly.
    pub rows_evaluated: usize,
    /// Arithmetic mean of selected observable.
    pub mean: f64,
    /// Sample standard deviation.
    pub std_dev: f64,
    /// Lower normal-approx 95% confidence interval of mean.
    pub ci95_low: f64,
    /// Upper normal-approx 95% confidence interval of mean.
    pub ci95_high: f64,
    /// Minimum value observed.
    pub min: f64,
    /// Maximum value observed.
    pub max: f64,
}

/// Output report from deterministic batch execution.
#[derive(Clone, Debug, PartialEq)]
pub struct BatchReport {
    /// Wire schema ID (`"fart.batch-report/v1"`).
    pub schema: &'static str,
    /// Sampler identifier.
    pub sampler: &'static str,
    /// Mode identifier.
    pub mode: &'static str,
    /// Observable identifier.
    pub observable: &'static str,
    /// Declared seed.
    pub seed: u64,
    /// Threads requested.
    pub threads: usize,
    /// Number of rows served from cache.
    pub cache_hits: usize,
    /// Whether early tolerance stopping triggered.
    pub stopped_on_tolerance: bool,
    /// Final statistical summary.
    pub stats: BatchStats,
    /// Order-invariant chained SHA-256 digest matching `1` vs `N` threads bit-for-bit.
    pub batch_digest: String,
    /// Wall-clock evaluation time (microseconds).
    pub elapsed_us: u64,
}

#[derive(Clone, Debug)]
struct FoldState {
    rows_done: usize,
    sum: f64,
    sum_sq: f64,
    min: f64,
    max: f64,
    chained_digest: String,
}

impl Default for FoldState {
    fn default() -> Self {
        Self {
            rows_done: 0,
            sum: 0.0,
            sum_sq: 0.0,
            min: f64::INFINITY,
            max: f64::NEG_INFINITY,
            chained_digest: GENESIS_DIGEST.to_owned(),
        }
    }
}

impl FoldState {
    fn push(&mut self, row_index: usize, obs_val: f64, input_digest: &str) {
        self.rows_done += 1;
        self.sum += obs_val;
        self.sum_sq += obs_val * obs_val;
        if obs_val < self.min {
            self.min = obs_val;
        }
        if obs_val > self.max {
            self.max = obs_val;
        }
        let step_line = format!(
            "{}|{row_index}|{obs_val:.17e}|{input_digest}",
            self.chained_digest
        );
        self.chained_digest = sha256_hex(step_line.as_bytes());
    }

    fn stats(&self) -> BatchStats {
        let n = self.rows_done;
        if n == 0 {
            return BatchStats {
                rows_evaluated: 0,
                mean: 0.0,
                std_dev: 0.0,
                ci95_low: 0.0,
                ci95_high: 0.0,
                min: 0.0,
                max: 0.0,
            };
        }
        let nf = n as f64;
        let mean = self.sum / nf;
        let var = if n > 1 {
            ((self.sum_sq - (self.sum * self.sum) / nf) / ((n - 1) as f64)).max(0.0)
        } else {
            0.0
        };
        let std_dev = var.sqrt();
        let half = 1.96 * std_dev / nf.sqrt();
        BatchStats {
            rows_evaluated: n,
            mean,
            std_dev,
            ci95_low: mean - half,
            ci95_high: mean + half,
            min: self.min,
            max: self.max,
        }
    }
}

fn solve_single_row(inputs: [f64; 4], mode: BatchMode) -> Result<BenchScalarRow, String> {
    let row = solve_bench_scalars(inputs)?;
    if mode == BatchMode::FullBenchNoSpectrum {
        let _ = capture_with_options(inputs, None, false, None)?;
    }
    Ok(row)
}

fn evaluate_inputs_parallel(
    items: &[(usize, [f64; 4])],
    mode: BatchMode,
    threads: usize,
    cache: &mut HashMap<String, BenchScalarRow>,
) -> Result<(Vec<BenchScalarRow>, usize), String> {
    let mut out: Vec<Option<BenchScalarRow>> = vec![None; items.len()];
    let mut missing: Vec<(usize, [f64; 4])> = Vec::new();
    let mut hits = 0usize;

    if cache.is_empty() {
        for (pos, &(_row_idx, inputs)) in items.iter().enumerate() {
            missing.push((pos, inputs));
        }
    } else {
        for (pos, &(_row_idx, inputs)) in items.iter().enumerate() {
            let key = bench_input_digest(inputs)?;
            if let Some(cached) = cache.get(&key) {
                out[pos] = Some(cached.clone());
                hits += 1;
            } else {
                missing.push((pos, inputs));
            }
        }
    }

    let n_threads = threads.clamp(1, 32).min(missing.len().max(1));
    let mut solved_missing: Vec<Result<(usize, BenchScalarRow), String>> = Vec::new();
    if n_threads <= 1 {
        for &(pos, inputs) in &missing {
            solved_missing.push(solve_single_row(inputs, mode).map(|r| (pos, r)));
        }
    } else {
        let chunk_sz = missing.len().div_ceil(n_threads);
        let chunk_results: Vec<Result<Vec<(usize, BenchScalarRow)>, String>> =
            std::thread::scope(|s| {
                let mut handles = Vec::new();
                for chunk in missing.chunks(chunk_sz) {
                    handles.push(s.spawn(move || {
                        let mut local = Vec::with_capacity(chunk.len());
                        for &(pos, inputs) in chunk {
                            local.push((pos, solve_single_row(inputs, mode)?));
                        }
                        Ok::<_, String>(local)
                    }));
                }
                handles
                    .into_iter()
                    .map(|h| {
                        h.join()
                            .map_err(|_| "batch worker thread panicked".to_owned())?
                    })
                    .collect()
            });
        for chunk_res in chunk_results {
            for item in chunk_res? {
                solved_missing.push(Ok(item));
            }
        }
    }

    for res in solved_missing {
        let (pos, row) = res?;
        if cache.len() < 200_000 {
            cache.insert(row.input_digest.clone(), row.clone());
        }
        out[pos] = Some(row);
    }

    let finished = out
        .into_iter()
        .map(|o| o.ok_or_else(|| "missing batch result slot".to_owned()))
        .collect::<Result<Vec<_>, _>>()?;
    Ok((finished, hits))
}

/// Serialize a row cache in compact JSON-lines keyed by `input_digest`.
pub fn serialize_row_cache(cache: &HashMap<String, BenchScalarRow>) -> String {
    let mut keys: Vec<&String> = cache.keys().collect();
    keys.sort();
    let mut out = String::new();
    for k in keys {
        let r = &cache[k];
        let _ = writeln!(
            out,
            "{}",
            json!({
                "input_digest": r.input_digest,
                "volume_ml": r.volume_ml,
                "area_mm2": r.area_mm2,
                "cd": r.cd,
                "overpressure_pa": r.overpressure_pa,
                "t90_s": r.t90_s,
                "t99_s": r.t99_s,
                "elapsed_s": r.elapsed_s,
                "excess_kg": r.excess_kg,
                "impulse_ns": r.impulse_ns,
                "mass_residual_kg": r.mass_residual_kg,
                "lower_damped_hz": r.lower_damped_hz
            })
        );
    }
    out
}

/// Deserialize a bounded JSON-lines row cache produced by `serialize_row_cache`.
pub fn parse_row_cache(raw: &str) -> Result<HashMap<String, BenchScalarRow>, String> {
    let mut map = HashMap::new();
    for (idx, line) in raw.lines().enumerate() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        if idx >= 200_000 {
            return Err("batch cache exceeds 200000 row cap".to_owned());
        }
        let v = document(t.as_bytes(), Limits::COMMAND)
            .map_err(|d| format!("cache line {}: {} at {}", idx + 1, d.reason_code, d.path))?;
        let obj = v
            .as_object()
            .ok_or_else(|| format!("cache line {} must be JSON object", idx + 1))?;
        for k in obj.keys() {
            if !matches!(
                k.as_str(),
                "input_digest"
                    | "volume_ml"
                    | "area_mm2"
                    | "cd"
                    | "overpressure_pa"
                    | "t90_s"
                    | "t99_s"
                    | "elapsed_s"
                    | "excess_kg"
                    | "impulse_ns"
                    | "mass_residual_kg"
                    | "lower_damped_hz"
            ) {
                return Err(format!("cache line {} unknown field {k}", idx + 1));
            }
        }
        let digest = v["input_digest"]
            .as_str()
            .ok_or_else(|| format!("cache line {} missing input_digest", idx + 1))?
            .to_owned();
        let req_f = |name: &str| -> Result<f64, String> {
            v[name]
                .as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("cache line {} invalid {name}", idx + 1))
        };
        let volume_ml = req_f("volume_ml")?;
        let area_mm2 = req_f("area_mm2")?;
        let cd = req_f("cd")?;
        let overpressure_pa = req_f("overpressure_pa")?;
        if !validate_bench_inputs(volume_ml, area_mm2, cd, overpressure_pa).is_empty() {
            return Err(format!(
                "cache line {} inputs outside verified domain",
                idx + 1
            ));
        }
        let expected_digest = bench_input_digest([volume_ml, area_mm2, cd, overpressure_pa])?;
        if digest != expected_digest {
            return Err(format!(
                "cache line {} input_digest mismatch (expected {expected_digest})",
                idx + 1
            ));
        }
        let t90_s = req_f("t90_s")?;
        let t99_s = req_f("t99_s")?;
        let elapsed_s = req_f("elapsed_s")?;
        let excess_kg = req_f("excess_kg")?;
        let impulse_ns = req_f("impulse_ns")?;
        let mass_residual_kg = req_f("mass_residual_kg")?;
        let lower_damped_hz = req_f("lower_damped_hz")?;
        if t90_s <= 0.0
            || t99_s < t90_s
            || elapsed_s < t99_s
            || excess_kg <= 0.0
            || impulse_ns < 0.0
            || lower_damped_hz <= 0.0
        {
            return Err(format!(
                "cache line {} has physically invalid cached outputs",
                idx + 1
            ));
        }
        map.insert(
            digest.clone(),
            BenchScalarRow {
                volume_ml,
                area_mm2,
                cd,
                overpressure_pa,
                t90_s,
                t99_s,
                elapsed_s,
                excess_kg,
                impulse_ns,
                mass_residual_kg,
                lower_damped_hz,
                input_digest: digest,
            },
        );
    }
    Ok(map)
}

/// Run a deterministic parallel batch evaluation with canonical row cache & order-invariant fold (#117).
pub fn run_batch_design(
    req: &BatchRequest,
    cache: &mut HashMap<String, BenchScalarRow>,
) -> Result<BatchReport, String> {
    let total = if req.explicit_rows.is_empty() {
        req.count
    } else {
        req.explicit_rows.len()
    };
    if total == 0 || total > MAX_BATCH_COUNT {
        return Err(format!("batch count must lie in 1..={MAX_BATCH_COUNT}"));
    }
    if req.threads == 0 || req.threads > 32 {
        return Err("threads must lie in 1..=32".to_owned());
    }
    if let Some(tol) = req.tolerance_rel
        && (!tol.is_finite() || tol <= 0.0 || tol >= 1.0)
    {
        return Err("tolerance_rel must be finite in (0, 1)".to_owned());
    }
    let blk = req.block_size.max(1).min(total);
    let t0 = std::time::Instant::now();
    let mut fold = FoldState::default();
    let mut total_hits = 0usize;
    let mut stopped_on_tolerance = false;

    let mut start = 0usize;
    while start < total {
        let end = (start + blk).min(total);
        let items: Vec<(usize, [f64; 4])> = (start..end)
            .map(|idx| {
                let pt = if req.explicit_rows.is_empty() {
                    sample_bench_inputs(req.sampler, req.seed, idx)
                } else {
                    req.explicit_rows[idx]
                };
                (idx, pt)
            })
            .collect();
        let (rows, hits) = evaluate_inputs_parallel(&items, req.mode, req.threads, cache)?;
        total_hits += hits;
        for (idx, row) in (start..end).zip(rows.iter()) {
            let obs_val = req.observable.extract(row);
            fold.push(idx, obs_val, &row.input_digest);
        }
        start = end;

        if let Some(tol) = req.tolerance_rel
            && fold.rows_done >= 64
        {
            let st = fold.stats();
            let half = 0.5 * (st.ci95_high - st.ci95_low);
            let rel_err = half / st.mean.abs().max(1e-12);
            if rel_err <= tol {
                stopped_on_tolerance = true;
                break;
            }
        }
    }

    Ok(BatchReport {
        schema: "fart.batch-report/v1",
        sampler: req.sampler.as_str(),
        mode: req.mode.as_str(),
        observable: req.observable.as_str(),
        seed: req.seed,
        threads: req.threads,
        cache_hits: total_hits,
        stopped_on_tolerance,
        stats: fold.stats(),
        batch_digest: fold.chained_digest,
        elapsed_us: t0.elapsed().as_micros() as u64,
    })
}

/// Format `BatchReport` as compact JSON.
pub fn batch_report_json(rep: &BatchReport) -> String {
    json!({
        "schema": rep.schema,
        "sampler": rep.sampler,
        "mode": rep.mode,
        "observable": rep.observable,
        "seed": rep.seed,
        "threads": rep.threads,
        "cache_hits": rep.cache_hits,
        "stopped_on_tolerance": rep.stopped_on_tolerance,
        "rows_evaluated": rep.stats.rows_evaluated,
        "mean": rep.stats.mean,
        "std_dev": rep.stats.std_dev,
        "ci95": [rep.stats.ci95_low, rep.stats.ci95_high],
        "min": rep.stats.min,
        "max": rep.stats.max,
        "batch_digest": rep.batch_digest,
        "elapsed_us": rep.elapsed_us,
        "rows_per_sec": if rep.elapsed_us > 0 {
            (rep.stats.rows_evaluated as f64) * 1.0e6 / (rep.elapsed_us as f64)
        } else {
            rep.stats.rows_evaluated as f64
        }
    })
    .to_string()
}

/// Bounded study design for MCP `study_eval` continuation (#119).
#[derive(Clone, Debug, PartialEq)]
pub struct StudyDesign {
    /// Sample sequence generator.
    pub sampler: BatchSampler,
    /// Target observable.
    pub observable: BatchObservable,
    /// Declared number of blocks (`1..=64`).
    pub total_blocks: usize,
    /// Rows per block (`64..=4096`; included in `design_digest`).
    pub block_size: usize,
    /// Deterministic seed.
    pub seed: u64,
    /// Declared parallel thread count (`1..=16`).
    pub threads: usize,
}

impl StudyDesign {
    /// Canonical SHA-256 commitment to the exact design & block geometry.
    pub fn design_digest(&self) -> Result<String, String> {
        let canon = to_canonical_json(&json!({
            "schema": "fart.study-design/v1",
            "sampler": self.sampler.as_str(),
            "observable": self.observable.as_str(),
            "total_blocks": self.total_blocks,
            "block_size": self.block_size,
            "seed": self.seed,
        }))
        .map_err(|_| "canonicalize study design failed".to_owned())?;
        Ok(sha256_hex(canon.as_bytes()))
    }
}

/// Caller-supplied unverified continuation carrier between bounded MCP calls.
#[derive(Clone, Debug, PartialEq)]
pub struct StudyCarry {
    /// Design digest that the carrier belongs to.
    pub design_digest: String,
    /// Next block index expected (`from_block`).
    pub next_block: usize,
    /// Cumulative rows folded so far.
    pub rows_done: usize,
    /// Cumulative observable sum.
    pub sum: f64,
    /// Cumulative sum of squares.
    pub sum_sq: f64,
    /// Running minimum.
    pub min: f64,
    /// Running maximum.
    pub max: f64,
    /// Order-invariant running chain digest.
    pub chained_digest: String,
}

/// Evaluate one bounded slice `from_block..(from_block + blocks)` of a declared study (#119).
pub fn evaluate_study_block_json(
    design: &StudyDesign,
    from_block: usize,
    blocks: usize,
    carry: Option<StudyCarry>,
) -> Result<String, String> {
    if !(1..=MAX_STUDY_TOTAL_BLOCKS).contains(&design.total_blocks) {
        return Err(format!(
            "total_blocks must lie in 1..={MAX_STUDY_TOTAL_BLOCKS}"
        ));
    }
    if !(64..=MAX_STUDY_BLOCK_SIZE).contains(&design.block_size) {
        return Err(format!(
            "block_size must lie in 64..={MAX_STUDY_BLOCK_SIZE}"
        ));
    }
    if !(1..=MAX_STUDY_CALL_BLOCKS).contains(&blocks) {
        return Err(format!(
            "blocks per call must lie in 1..={MAX_STUDY_CALL_BLOCKS}"
        ));
    }
    if design.threads == 0 || design.threads > 16 {
        return Err("threads must lie in 1..=16".to_owned());
    }
    if from_block >= design.total_blocks {
        return Err("from_block exceeds total_blocks - 1".to_owned());
    }
    let design_digest = design.design_digest()?;
    let end_block = (from_block + blocks).min(design.total_blocks);

    let mut fold = match carry {
        None => {
            if from_block != 0 {
                return Err("carry is required when from_block > 0".to_owned());
            }
            FoldState::default()
        }
        Some(c) => {
            if c.design_digest != design_digest {
                return Err("carry.design_digest does not match design".to_owned());
            }
            if c.next_block != from_block {
                return Err("carry.next_block must equal from_block".to_owned());
            }
            if c.rows_done != from_block * design.block_size {
                return Err("carry.rows_done does not match from_block * block_size".to_owned());
            }
            if !(c.sum.is_finite()
                && c.sum_sq.is_finite()
                && c.min.is_finite()
                && c.max.is_finite())
                || c.chained_digest.len() != 64
                || !c
                    .chained_digest
                    .bytes()
                    .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
            {
                return Err("invalid numerical or digest state in carry".to_owned());
            }
            FoldState {
                rows_done: c.rows_done,
                sum: c.sum,
                sum_sq: c.sum_sq,
                min: c.min,
                max: c.max,
                chained_digest: c.chained_digest,
            }
        }
    };

    let start_row = from_block * design.block_size;
    let end_row = end_block * design.block_size;
    let items: Vec<(usize, [f64; 4])> = (start_row..end_row)
        .map(|idx| (idx, sample_bench_inputs(design.sampler, design.seed, idx)))
        .collect();
    let mut scratch_cache = HashMap::new();
    let (rows, _) = evaluate_inputs_parallel(
        &items,
        BatchMode::PhysicsScalars,
        design.threads,
        &mut scratch_cache,
    )?;
    for (idx, row) in (start_row..end_row).zip(rows.iter()) {
        fold.push(idx, design.observable.extract(row), &row.input_digest);
    }

    let total_rows = design.total_blocks * design.block_size;
    let rows_remaining = total_rows.saturating_sub(fold.rows_done);
    let completed = end_block >= design.total_blocks;
    let replay_command = format!(
        "fart batch --count {} --sampler {} --observable {} --seed {} --block-size {}",
        total_rows,
        design.sampler.as_str(),
        design.observable.as_str(),
        design.seed,
        design.block_size
    );

    let carry_out = json!({
        "design_digest": design_digest,
        "next_block": end_block,
        "rows_done": fold.rows_done,
        "sum": fold.sum,
        "sum_sq": fold.sum_sq,
        "min": fold.min,
        "max": fold.max,
        "chained_digest": fold.chained_digest
    });
    let next_call = if completed {
        Value::Null
    } else {
        json!({
            "design": {
                "sampler": design.sampler.as_str(),
                "observable": design.observable.as_str(),
                "total_blocks": design.total_blocks,
                "block_size": design.block_size,
                "seed": design.seed,
                "threads": design.threads
            },
            "from_block": end_block,
            "blocks": blocks.min(design.total_blocks - end_block),
            "carry": carry_out.clone()
        })
    };
    let estimate = if completed {
        let st = fold.stats();
        json!({
            "rows_evaluated": st.rows_evaluated,
            "mean": st.mean,
            "std_dev": st.std_dev,
            "ci95": [st.ci95_low, st.ci95_high],
            "min": st.min,
            "max": st.max
        })
    } else {
        Value::Null
    };

    Ok(json!({
        "schema": "fart.study-eval-reply/v1",
        "completed": completed,
        "rows_done": fold.rows_done,
        "rows_remaining": rows_remaining,
        "design_digest": design_digest,
        "study_digest": if completed { Value::String(fold.chained_digest.clone()) } else { Value::Null },
        "carry": carry_out,
        "next_call": next_call,
        "estimate": estimate,
        "replay_command": replay_command,
        "unverified_carry_notice": UNVERIFIED_CARRY_NOTICE
    })
    .to_string())
}
