//! Wave 6 offline field time-series analysis, uneven-timestamp harmonic
//! weighted least squares, held-out residual correlation checks, channel-matched
//! planetary binning, and read-only hidden-trace prediction puzzles.
//!
//! Pure Rust (`#![forbid(unsafe_code)]`, zero external crates). All models
//! report explicit gap counts, rank/condition diagnostics, and withhold finite
//! marginal error bars whenever the normal equations are rank-deficient.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

/// Maximum harmonic order supported in linear multi-harmonic regression.
pub const MAX_HARMONIC_ORDER: usize = 6;
/// Maximum parameter count (`offset + drift + 2 * MAX_HARMONIC_ORDER`).
pub const MAX_HARMONIC_PARAMS: usize = 2 + 2 * MAX_HARMONIC_ORDER;
/// Maximum distinct `(terrain_class, local_time_bin)` groups retained in memory.
pub const MAX_CHANNEL_BINS: usize = 4_096;

/// One quality-screened time-series observation with explicit uncertainty.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSeriesSample {
    /// Zero-based source row index (excluding header).
    pub row_index: usize,
    /// Sample timestamp in declared time units (e.g. seconds or sols).
    pub time: f64,
    /// Observed scalar value in declared value units (e.g. Pa, K).
    pub value: f64,
    /// Per-sample standard uncertainty (`> 0`).
    pub sigma: f64,
    /// Whether sensor quality screening passed.
    pub quality_ok: bool,
}

/// Configuration for uneven-timestamp multi-harmonic weighted least squares.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicFitConfig {
    /// Fundamental period `P > 0` in the same units as sample timestamps.
    pub period: f64,
    /// Number of harmonic orders `1..=6` (`cos/sin(2*pi*k*t/P)`).
    pub harmonics: usize,
    /// Include linear drift term `c1 * (t - t_ref)` alongside mean offset `c0`.
    pub include_linear_drift: bool,
    /// Optional time threshold splitting training (`t < cutoff`) vs held-out (`t >= cutoff`).
    pub holdout_start_time: Option<f64>,
    /// Gap threshold (`dt > gap_threshold` increments `gap_count`).
    pub gap_threshold: f64,
}

/// One fitted harmonic component at order `k`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HarmonicComponent {
    /// Harmonic order `k >= 1`.
    pub order: usize,
    /// Cosine coefficient `a_k`.
    pub cos_coeff: f64,
    /// Sine coefficient `b_k`.
    pub sin_coeff: f64,
    /// Combined amplitude `sqrt(a_k^2 + b_k^2)`.
    pub amplitude: f64,
    /// Phase `atan2(b_k, a_k)` in radians.
    pub phase_rad: f64,
}

/// Streaming/mergeable normal-equation accumulator for multi-harmonic WLS.
///
/// Exact algebraic addition across arbitrary row partitions enables resumable
/// checkpointing and bounded-memory streaming fits without retaining all rows.
#[derive(Debug, Clone, PartialEq)]
pub struct HarmonicNormalAccumulator {
    /// Fundamental period `P`.
    pub period: f64,
    /// Number of harmonic orders `H`.
    pub harmonics: usize,
    /// Whether linear drift `c1 * (t - t_ref)` is included.
    pub include_linear_drift: bool,
    /// Reference timestamp `t_ref` for numerical centering of linear drift.
    pub t_ref: f64,
    /// Number of parameters `p = (1 + drift) + 2*H`.
    pub param_count: usize,
    /// Row-major symmetric `p x p` normal matrix `X^T W X`.
    pub xtx: Vec<f64>,
    /// Length-`p` weighted right-hand side `X^T W y`.
    pub xty: Vec<f64>,
    /// Weighted sum of squared observations `sum w_i y_i^2`.
    pub ywy: f64,
    /// Count of accumulated observations.
    pub count: u64,
}

impl HarmonicNormalAccumulator {
    /// Construct an empty accumulator for `(period, harmonics, include_linear_drift, t_ref)`.
    pub fn new(
        period: f64,
        harmonics: usize,
        include_linear_drift: bool,
        t_ref: f64,
    ) -> Result<Self, &'static str> {
        if !period.is_finite() || period <= 0.0 {
            return Err("harmonic_period_must_be_positive_finite");
        }
        if harmonics == 0 || harmonics > MAX_HARMONIC_ORDER {
            return Err("harmonic_order_out_of_range");
        }
        if !t_ref.is_finite() {
            return Err("reference_time_must_be_finite");
        }
        let param_count = 1 + usize::from(include_linear_drift) + 2 * harmonics;
        Ok(Self {
            period,
            harmonics,
            include_linear_drift,
            t_ref,
            param_count,
            xtx: vec![0.0; param_count * param_count],
            xty: vec![0.0; param_count],
            ywy: 0.0,
            count: 0,
        })
    }

    /// Evaluate the design row `phi(t)` of length `param_count`.
    pub fn basis(&self, t: f64) -> Vec<f64> {
        let mut row = Vec::with_capacity(self.param_count);
        row.push(1.0);
        if self.include_linear_drift {
            row.push(t - self.t_ref);
        }
        let base = TAU * (t - self.t_ref) / self.period;
        for k in 1..=self.harmonics {
            let ang = base * (k as f64);
            row.push(ang.cos());
            row.push(ang.sin());
        }
        row
    }

    /// Accumulate one finite observation `(t, y, sigma)` without mutating `self` on overflow.
    pub fn push(&mut self, t: f64, y: f64, sigma: f64) -> Result<(), &'static str> {
        if !t.is_finite() || !y.is_finite() || !sigma.is_finite() || sigma <= 0.0 {
            return Err("nonfinite_or_nonpositive_observation");
        }
        let dt = t - self.t_ref;
        let base = TAU * dt / self.period;
        if !dt.is_finite() || !base.is_finite() || !(base * (self.harmonics as f64)).is_finite() {
            return Err("normal_equation_overflow");
        }
        let w = 1.0 / (sigma * sigma);
        if !w.is_finite() {
            return Err("weight_overflow");
        }
        let phi = self.basis(t);
        if phi.iter().any(|v| !v.is_finite()) {
            return Err("normal_equation_overflow");
        }
        let p = self.param_count;
        let new_ywy = self.ywy + w * y * y;
        if !new_ywy.is_finite() {
            return Err("normal_equation_overflow");
        }
        let mut new_xty = self.xty.clone();
        let mut new_xtx = self.xtx.clone();
        for i in 0..p {
            let wi = w * phi[i];
            let rhs = new_xty[i] + wi * y;
            if !wi.is_finite() || !rhs.is_finite() {
                return Err("normal_equation_overflow");
            }
            new_xty[i] = rhs;
            for j in i..p {
                let prod = wi * phi[j];
                let entry = new_xtx[i * p + j] + prod;
                if !entry.is_finite() {
                    return Err("normal_equation_overflow");
                }
                new_xtx[i * p + j] = entry;
                if j != i {
                    new_xtx[j * p + i] = entry;
                }
            }
        }
        self.xtx = new_xtx;
        self.xty = new_xty;
        self.ywy = new_ywy;
        self.count += 1;
        Ok(())
    }

    /// Merge another compatible accumulator into `self` (exact linear additivity).
    pub fn merge(&mut self, other: &Self) -> Result<(), &'static str> {
        let tref_tol = 1e-12 * self.period.min(self.t_ref.abs().max(1.0));
        if self.param_count != other.param_count
            || self.harmonics != other.harmonics
            || self.include_linear_drift != other.include_linear_drift
            || (self.period - other.period).abs() > 1e-12 * self.period
            || (self.t_ref - other.t_ref).abs() > tref_tol
        {
            return Err("incompatible_harmonic_accumulators");
        }
        if self.xtx.len() != other.xtx.len() || self.xty.len() != other.xty.len() {
            return Err("incompatible_harmonic_accumulators");
        }
        let mut merged_xtx = self.xtx.clone();
        for (dst, &src) in merged_xtx.iter_mut().zip(&other.xtx) {
            let v = *dst + src;
            if !v.is_finite() {
                return Err("normal_equation_overflow");
            }
            *dst = v;
        }
        let mut merged_xty = self.xty.clone();
        for (dst, &src) in merged_xty.iter_mut().zip(&other.xty) {
            let v = *dst + src;
            if !v.is_finite() {
                return Err("normal_equation_overflow");
            }
            *dst = v;
        }
        let merged_ywy = self.ywy + other.ywy;
        if !merged_ywy.is_finite() {
            return Err("normal_equation_overflow");
        }
        self.xtx = merged_xtx;
        self.xty = merged_xty;
        self.ywy = merged_ywy;
        self.count = self.count.saturating_add(other.count);
        Ok(())
    }

    /// Solve the accumulated normal equations via symmetric Jacobi eigendecomposition,
    /// diagnosing rank, condition number, and parameter covariance.
    pub fn solve(&self) -> Result<HarmonicNormalSolution, &'static str> {
        let p = self.param_count;
        if (self.count as usize) < p {
            return Err("insufficient_samples_for_harmonic_model");
        }
        if self.xtx.iter().any(|v| !v.is_finite()) || self.xty.iter().any(|v| !v.is_finite()) {
            return Err("normal_equation_overflow");
        }
        let (eigvals, eigvecs) = symmetric_jacobi_eigen(&self.xtx, p)?;
        if eigvals.iter().any(|v| !v.is_finite()) || eigvecs.iter().any(|v| !v.is_finite()) {
            return Err("nonfinite_eigendecomposition");
        }
        let s_max = eigvals.iter().copied().fold(0.0_f64, f64::max);
        if s_max <= 0.0 || !s_max.is_finite() {
            return Err("degenerate_normal_matrix");
        }
        let tol = 1e-10 * s_max;
        let mut rank = 0usize;
        let mut s_min_pos = f64::INFINITY;
        for &lam in &eigvals {
            if lam > tol {
                rank += 1;
                if lam < s_min_pos {
                    s_min_pos = lam;
                }
            }
        }
        let rank_deficient = rank < p;
        let condition_number = if rank_deficient || !s_min_pos.is_finite() || s_min_pos <= 0.0 {
            f64::INFINITY
        } else {
            (s_max / s_min_pos).sqrt()
        };

        // Minimum-norm pseudoinverse solution theta = V * Lambda^+ * V^T * xty
        let mut vt_b = vec![0.0; p];
        for k in 0..p {
            let mut acc = 0.0;
            for i in 0..p {
                acc += eigvecs[i * p + k] * self.xty[i];
            }
            vt_b[k] = acc;
        }
        let mut params = vec![0.0; p];
        for i in 0..p {
            let mut acc = 0.0;
            for k in 0..p {
                if eigvals[k] > tol {
                    acc += eigvecs[i * p + k] * (vt_b[k] / eigvals[k]);
                }
            }
            if !acc.is_finite() {
                return Err("normal_equation_overflow");
            }
            params[i] = acc;
        }

        // Marginal parameter standard errors — withheld (None) when rank-deficient.
        let param_std_errors: Vec<Option<f64>> = if rank_deficient {
            vec![None; p]
        } else {
            (0..p)
                .map(|i| {
                    let mut var_i = 0.0;
                    for k in 0..p {
                        let v = eigvecs[i * p + k];
                        var_i += (v * v) / eigvals[k];
                    }
                    if var_i >= 0.0 && var_i.is_finite() {
                        Some(var_i.sqrt())
                    } else {
                        None
                    }
                })
                .collect()
        };

        let offset = params[0];
        let linear_drift = if self.include_linear_drift {
            params[1]
        } else {
            0.0
        };
        let base_idx = 1 + usize::from(self.include_linear_drift);
        let mut components = Vec::with_capacity(self.harmonics);
        for k in 0..self.harmonics {
            let a = params[base_idx + 2 * k];
            let b = params[base_idx + 2 * k + 1];
            components.push(HarmonicComponent {
                order: k + 1,
                cos_coeff: a,
                sin_coeff: b,
                amplitude: a.hypot(b),
                phase_rad: b.atan2(a),
            });
        }
        Ok(HarmonicNormalSolution {
            t_ref: self.t_ref,
            period: self.period,
            include_linear_drift: self.include_linear_drift,
            offset,
            linear_drift,
            components,
            params,
            param_std_errors,
            rank,
            param_count: p,
            rank_deficient,
            condition_number,
        })
    }
}

/// Fitted linear parameters and rank/covariance diagnostics from normal equations.
#[derive(Debug, Clone, PartialEq)]
pub struct HarmonicNormalSolution {
    /// Reference timestamp `t_ref`.
    pub t_ref: f64,
    /// Fundamental period `P`.
    pub period: f64,
    /// Whether linear drift was fitted.
    pub include_linear_drift: bool,
    /// Fitted mean offset `c0` at `t_ref`.
    pub offset: f64,
    /// Fitted linear drift `c1` (0.0 when disabled).
    pub linear_drift: f64,
    /// Harmonic components `k = 1..=H`.
    pub components: Vec<HarmonicComponent>,
    /// Raw parameter vector `[c0, (c1), a1, b1, ...]`.
    pub params: Vec<f64>,
    /// Marginal standard errors (`None` when `rank_deficient`).
    pub param_std_errors: Vec<Option<f64>>,
    /// Numerical rank of `X^T W X`.
    pub rank: usize,
    /// Total parameter count.
    pub param_count: usize,
    /// True when `rank < param_count` (finite error bars withheld).
    pub rank_deficient: bool,
    /// Estimated design-matrix condition number `sqrt(lam_max / lam_min)`.
    pub condition_number: f64,
}

impl HarmonicNormalSolution {
    /// Evaluate the fitted harmonic model at timestamp `t`.
    pub fn predict(&self, t: f64) -> f64 {
        let mut y = self.offset;
        if self.include_linear_drift {
            y += self.linear_drift * (t - self.t_ref);
        }
        let base = TAU * (t - self.t_ref) / self.period;
        for c in &self.components {
            let ang = base * (c.order as f64);
            y += c.cos_coeff * ang.cos() + c.sin_coeff * ang.sin();
        }
        y
    }
}

/// Full report for uneven-timestamp harmonic fitting with gap and holdout diagnostics.
#[derive(Debug, Clone, PartialEq)]
pub struct HarmonicFitReport {
    /// Fitted normal-equation solution.
    pub solution: HarmonicNormalSolution,
    /// Total quality-accepted observations.
    pub accepted_count: usize,
    /// Training observation count.
    pub training_count: usize,
    /// Held-out observation count (`0` when no holdout cutoff is supplied).
    pub holdout_count: usize,
    /// Number of timestamp intervals exceeding `gap_threshold`.
    pub gap_count: usize,
    /// Largest consecutive timestamp gap among accepted observations.
    pub max_gap: f64,
    /// Median/mean consecutive step among accepted observations.
    pub mean_step: f64,
    /// Training root-mean-square residual.
    pub train_rmse: f64,
    /// Reduced chi-squared on training samples (`None` when dof == 0).
    pub train_reduced_chi2: Option<f64>,
    /// Lag-1 residual autocorrelation on ordered training samples.
    pub train_lag1_autocorr: Option<f64>,
    /// Held-out root-mean-square residual (`None` when `holdout_count == 0`).
    pub holdout_rmse: Option<f64>,
    /// Held-out mean absolute residual (`None` when `holdout_count == 0`).
    pub holdout_mae: Option<f64>,
    /// Lag-1 residual autocorrelation on ordered held-out samples.
    pub holdout_lag1_autocorr: Option<f64>,
}

/// Fit an uneven-timestamp multi-harmonic model with explicit gap and holdout
/// residual autocorrelation checks.
pub fn fit_uneven_harmonic(
    samples: &[TimeSeriesSample],
    cfg: HarmonicFitConfig,
) -> Result<HarmonicFitReport, &'static str> {
    if !cfg.period.is_finite() || cfg.period <= 0.0 {
        return Err("harmonic_period_must_be_positive_finite");
    }
    if cfg.harmonics == 0 || cfg.harmonics > MAX_HARMONIC_ORDER {
        return Err("harmonic_order_out_of_range");
    }
    if !cfg.gap_threshold.is_finite() || cfg.gap_threshold <= 0.0 {
        return Err("gap_threshold_must_be_positive_finite");
    }

    let mut clean: Vec<TimeSeriesSample> = samples
        .iter()
        .copied()
        .filter(|s| {
            s.quality_ok
                && s.time.is_finite()
                && s.value.is_finite()
                && s.sigma.is_finite()
                && s.sigma > 0.0
        })
        .collect();
    if clean.is_empty() {
        return Err("no_quality_accepted_samples");
    }
    clean.sort_by(|a, b| a.time.total_cmp(&b.time));

    let mut gap_count = 0usize;
    let mut max_gap = 0.0_f64;
    let mut step_sum = 0.0_f64;
    let mut step_count = 0usize;
    for pair in clean.windows(2) {
        let dt = pair[1].time - pair[0].time;
        if dt > 0.0 {
            step_sum += dt;
            step_count += 1;
            if dt > max_gap {
                max_gap = dt;
            }
            if dt > cfg.gap_threshold {
                gap_count += 1;
            }
        }
    }
    let mean_step = if step_count > 0 {
        step_sum / (step_count as f64)
    } else {
        0.0
    };

    let (train_slice, holdout_slice): (&[TimeSeriesSample], &[TimeSeriesSample]) =
        if let Some(cutoff) = cfg.holdout_start_time {
            if !cutoff.is_finite() {
                return Err("holdout_cutoff_must_be_finite");
            }
            let split = clean.partition_point(|s| s.time < cutoff);
            (&clean[..split], &clean[split..])
        } else {
            (&clean[..], &clean[0..0])
        };

    let t_ref = train_slice.first().map(|s| s.time).unwrap_or(0.0);
    let mut acc =
        HarmonicNormalAccumulator::new(cfg.period, cfg.harmonics, cfg.include_linear_drift, t_ref)?;
    for s in train_slice {
        acc.push(s.time, s.value, s.sigma)?;
    }
    let solution = acc.solve()?;

    let train_res: Vec<f64> = train_slice
        .iter()
        .map(|s| s.value - solution.predict(s.time))
        .collect();
    let train_rmse = rmse(&train_res);
    if !train_rmse.is_finite() {
        return Err("residual_overflow");
    }
    let chi2: f64 = train_slice
        .iter()
        .zip(&train_res)
        .map(|(s, &r)| (r / s.sigma).powi(2))
        .sum();
    let train_reduced_chi2 = if train_slice.len() > solution.param_count && chi2.is_finite() {
        Some(chi2 / ((train_slice.len() - solution.param_count) as f64))
    } else {
        None
    };
    let train_lag1_autocorr = lag1_autocorrelation(&train_res);

    let (holdout_rmse, holdout_mae, holdout_lag1_autocorr) = if holdout_slice.is_empty() {
        (None, None, None)
    } else {
        let h_res: Vec<f64> = holdout_slice
            .iter()
            .map(|s| s.value - solution.predict(s.time))
            .collect();
        let h_rmse = rmse(&h_res);
        let h_mae = h_res.iter().map(|r| r.abs()).sum::<f64>() / (h_res.len() as f64);
        if !h_rmse.is_finite() || !h_mae.is_finite() {
            return Err("residual_overflow");
        }
        (Some(h_rmse), Some(h_mae), lag1_autocorrelation(&h_res))
    };

    Ok(HarmonicFitReport {
        solution,
        accepted_count: clean.len(),
        training_count: train_slice.len(),
        holdout_count: holdout_slice.len(),
        gap_count,
        max_gap,
        mean_step,
        train_rmse,
        train_reduced_chi2,
        train_lag1_autocorr,
        holdout_rmse,
        holdout_mae,
        holdout_lag1_autocorr,
    })
}

/// One planetary radiometer observation keeping brightness temperature strictly
/// separate from inferred surface temperature (`WORKBENCH.md` LRO Diviner pattern).
#[derive(Debug, Clone, PartialEq)]
pub struct PlanetaryChannelSample {
    /// Terrain unit identifier (e.g. `"mare"`, `"highland"`).
    pub terrain_class: String,
    /// Local solar time in hours `[0, 24)`.
    pub local_time_hr: f64,
    /// Measured channel brightness temperature in K (`> 0`).
    pub brightness_temperature_k: f64,
    /// Separately inferred surface temperature in K (`> 0`).
    pub inferred_surface_temperature_k: f64,
    /// Sensor quality flag (`true` = valid).
    pub quality_ok: bool,
}

/// Aggregated statistics for one `(terrain_class, local_time_bin)` bin.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelBinSummary {
    /// Terrain class label.
    pub terrain_class: String,
    /// Starting hour of the local-time bin.
    pub local_time_bin_start_hr: u32,
    /// Width of the local-time bin in hours.
    pub local_time_bin_width_hr: u32,
    /// Valid sample count in this bin.
    pub sample_count: usize,
    /// Expected baseline samples per bin used to quantify coverage.
    pub expected_samples_per_bin: usize,
    /// Sampling coverage fraction `min(1.0, sample_count / expected_samples_per_bin)`.
    pub sampling_coverage_fraction: f64,
    /// True iff `sampling_coverage_fraction >= min_coverage_fraction`.
    pub sufficient_coverage: bool,
    /// Mean measured brightness temperature (K).
    pub brightness_mean_k: f64,
    /// Mean inferred surface temperature (K) — explicitly distinct from brightness temp.
    pub inferred_surface_mean_k: f64,
    /// Signed difference `inferred_surface_mean_k - brightness_mean_k` (K).
    pub mean_diff_inferred_minus_brightness_k: f64,
}

/// Compare brightness temperature vs inferred surface temperature across matched
/// `(terrain_class, local_time_bin)` cells, gating interpretation on coverage.
pub fn compare_planetary_channels(
    samples: &[PlanetaryChannelSample],
    bin_width_hr: u32,
    expected_samples_per_bin: usize,
    min_coverage_fraction: f64,
) -> Result<Vec<ChannelBinSummary>, &'static str> {
    if bin_width_hr == 0 || !24u32.is_multiple_of(bin_width_hr) {
        return Err("bin_width_hr_must_divide_24");
    }
    if expected_samples_per_bin == 0 {
        return Err("expected_samples_per_bin_must_be_positive");
    }
    if !min_coverage_fraction.is_finite() || !(0.0..=1.0).contains(&min_coverage_fraction) {
        return Err("min_coverage_fraction_must_be_in_0_1");
    }
    let mut bins: BTreeMap<(String, u32), (usize, f64, f64)> = BTreeMap::new();
    for s in samples {
        if !s.quality_ok
            || !s.local_time_hr.is_finite()
            || !s.brightness_temperature_k.is_finite()
            || s.brightness_temperature_k <= 0.0
            || !s.inferred_surface_temperature_k.is_finite()
            || s.inferred_surface_temperature_k <= 0.0
        {
            continue;
        }
        let hr = s.local_time_hr.rem_euclid(24.0);
        let bin_idx = ((hr / (bin_width_hr as f64)).floor() as u32) * bin_width_hr;
        let bin_start = bin_idx.min(24 - bin_width_hr);
        let key = (s.terrain_class.clone(), bin_start);
        if !bins.contains_key(&key) && bins.len() >= MAX_CHANNEL_BINS {
            return Err("too_many_distinct_planetary_bins");
        }
        let entry = bins.entry(key).or_insert((0, 0.0, 0.0));
        let nb = entry.1 + s.brightness_temperature_k;
        let ni = entry.2 + s.inferred_surface_temperature_k;
        if !nb.is_finite() || !ni.is_finite() {
            return Err("planetary_channel_sum_overflow");
        }
        entry.0 += 1;
        entry.1 = nb;
        entry.2 = ni;
    }
    if bins.is_empty() {
        return Err("no_valid_planetary_channel_samples");
    }
    let out = bins
        .into_iter()
        .map(|((terrain_class, bin_start), (n, b_sum, i_sum))| {
            let b_mean = b_sum / (n as f64);
            let i_mean = i_sum / (n as f64);
            let cov = (n as f64 / expected_samples_per_bin as f64).min(1.0);
            ChannelBinSummary {
                terrain_class,
                local_time_bin_start_hr: bin_start,
                local_time_bin_width_hr: bin_width_hr,
                sample_count: n,
                expected_samples_per_bin,
                sampling_coverage_fraction: cov,
                sufficient_coverage: cov >= min_coverage_fraction,
                brightness_mean_k: b_mean,
                inferred_surface_mean_k: i_mean,
                mean_diff_inferred_minus_brightness_k: i_mean - b_mean,
            }
        })
        .collect();
    Ok(out)
}

/// Evaluation of a user's prediction on the hidden tail of a read-only trace.
#[derive(Debug, Clone, PartialEq)]
pub struct HiddenTraceScore {
    /// Count of visible prefix samples shown before cutoff.
    pub visible_count: usize,
    /// Count of hidden tail samples scored.
    pub hidden_count: usize,
    /// Root-mean-square prediction error on the hidden tail.
    pub rmse: f64,
    /// Mean absolute standardized residual `|pred - obs| / sigma`.
    pub mean_abs_z: f64,
    /// Fraction of hidden samples predicted within `2 * sigma`.
    pub within_2sigma_fraction: f64,
}

/// Score predicted values against the hidden tail (`time >= cutoff_time`) of a
/// read-only series without mutating the source observations.
pub fn score_hidden_trace_prediction(
    samples: &[TimeSeriesSample],
    cutoff_time: f64,
    predicted_values: &[f64],
) -> Result<HiddenTraceScore, &'static str> {
    if !cutoff_time.is_finite() {
        return Err("cutoff_time_must_be_finite");
    }
    let mut clean: Vec<TimeSeriesSample> = samples
        .iter()
        .copied()
        .filter(|s| {
            s.quality_ok
                && s.time.is_finite()
                && s.value.is_finite()
                && s.sigma.is_finite()
                && s.sigma > 0.0
        })
        .collect();
    clean.sort_by(|a, b| a.time.total_cmp(&b.time));
    let (visible, hidden): (Vec<_>, Vec<_>) = clean.into_iter().partition(|s| s.time < cutoff_time);
    if visible.is_empty() || hidden.is_empty() {
        return Err("cutoff_must_split_nonempty_visible_and_hidden_tails");
    }
    if predicted_values.len() != hidden.len() {
        return Err("prediction_length_must_match_hidden_tail");
    }
    let mut sq_sum = 0.0;
    let mut abs_z_sum = 0.0;
    let mut within_2s = 0usize;
    for (obs, &pred) in hidden.iter().zip(predicted_values) {
        if !pred.is_finite() {
            return Err("nonfinite_prediction");
        }
        let err = pred - obs.value;
        sq_sum += err * err;
        let z = err.abs() / obs.sigma;
        abs_z_sum += z;
        if z <= 2.0 {
            within_2s += 1;
        }
    }
    let n = hidden.len() as f64;
    Ok(HiddenTraceScore {
        visible_count: visible.len(),
        hidden_count: hidden.len(),
        rmse: (sq_sum / n).sqrt(),
        mean_abs_z: abs_z_sum / n,
        within_2sigma_fraction: (within_2s as f64) / n,
    })
}

fn rmse(res: &[f64]) -> f64 {
    if res.is_empty() {
        return 0.0;
    }
    let scale = res
        .iter()
        .map(|r| r.abs())
        .fold(0.0_f64, |acc, v| if v.is_nan() { v } else { acc.max(v) });
    if !scale.is_finite() {
        return f64::INFINITY;
    }
    if scale == 0.0 {
        return 0.0;
    }
    let sq: f64 = res.iter().map(|&r| (r / scale).powi(2)).sum();
    scale * (sq / (res.len() as f64)).sqrt()
}

fn lag1_autocorrelation(res: &[f64]) -> Option<f64> {
    if res.len() < 3 || res.iter().any(|r| !r.is_finite()) {
        return None;
    }
    let mean = res.iter().sum::<f64>() / (res.len() as f64);
    if !mean.is_finite() {
        return None;
    }
    let max_abs = res
        .iter()
        .map(|&r| (r - mean).abs())
        .fold(0.0_f64, f64::max);
    if !max_abs.is_finite() || max_abs == 0.0 {
        return None;
    }
    let mut num = 0.0;
    let mut den = 0.0;
    for &r in res {
        let d = (r - mean) / max_abs;
        den += d * d;
    }
    if !den.is_finite() || den <= 0.0 {
        return None;
    }
    for w in res.windows(2) {
        num += ((w[0] - mean) / max_abs) * ((w[1] - mean) / max_abs);
    }
    let rho = num / den;
    if rho.is_finite() {
        Some(rho.clamp(-1.0, 1.0))
    } else {
        None
    }
}

/// Cyclic Jacobi eigendecomposition for small symmetric `n x n` normal matrices.
fn symmetric_jacobi_eigen(mat: &[f64], n: usize) -> Result<(Vec<f64>, Vec<f64>), &'static str> {
    if n == 0 || mat.len() != n * n {
        return Err("invalid_matrix_dimension");
    }
    if mat.iter().any(|v| !v.is_finite()) {
        return Err("nonfinite_matrix_entry");
    }
    let mut a = mat.to_vec();
    let mut v = vec![0.0; n * n];
    for i in 0..n {
        v[i * n + i] = 1.0;
    }
    let max_sweeps = 64 * n * n;
    for _ in 0..max_sweeps {
        let mut p_idx = 0usize;
        let mut q_idx = 1usize.min(n - 1);
        let mut max_off = 0.0_f64;
        for i in 0..n {
            for j in (i + 1)..n {
                let val = a[i * n + j].abs();
                if val > max_off {
                    max_off = val;
                    p_idx = i;
                    q_idx = j;
                }
            }
        }
        let diag_scale = (0..n).map(|i| a[i * n + i].abs()).fold(0.0_f64, f64::max);
        if max_off == 0.0 || max_off <= 1e-14 * diag_scale {
            break;
        }
        let app = a[p_idx * n + p_idx];
        let aqq = a[q_idx * n + q_idx];
        let apq = a[p_idx * n + q_idx];
        let tau = (aqq - app) / (2.0 * apq);
        let hypot_tau = tau.hypot(1.0);
        let t = if tau >= 0.0 {
            1.0 / (tau + hypot_tau)
        } else {
            -1.0 / (-tau + hypot_tau)
        };
        let c = 1.0 / t.hypot(1.0);
        let s = t * c;
        let rho = s / (1.0 + c);

        a[p_idx * n + p_idx] = app - t * apq;
        a[q_idx * n + q_idx] = aqq + t * apq;
        a[p_idx * n + q_idx] = 0.0;
        a[q_idx * n + p_idx] = 0.0;

        for k in 0..n {
            if k == p_idx || k == q_idx {
                continue;
            }
            let akp = a[k * n + p_idx];
            let akq = a[k * n + q_idx];
            let new_kp = akp - s * (akq + rho * akp);
            let new_kq = akq + s * (akp - rho * akq);
            a[k * n + p_idx] = new_kp;
            a[p_idx * n + k] = new_kp;
            a[k * n + q_idx] = new_kq;
            a[q_idx * n + k] = new_kq;
        }
        for k in 0..n {
            let vkp = v[k * n + p_idx];
            let vkq = v[k * n + q_idx];
            v[k * n + p_idx] = vkp - s * (vkq + rho * vkp);
            v[k * n + q_idx] = vkq + s * (vkp - rho * vkq);
        }
    }
    let eigvals: Vec<f64> = (0..n).map(|i| a[i * n + i]).collect();
    if eigvals.iter().any(|x| !x.is_finite()) || v.iter().any(|x| !x.is_finite()) {
        return Err("nonfinite_eigendecomposition");
    }
    Ok((eigvals, v))
}
