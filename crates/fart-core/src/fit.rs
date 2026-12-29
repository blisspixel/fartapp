//! Nonlinear weighted least-squares trace fitting (`NonlinearModelFit`) with
//! Levenberg-Marquardt optimization, finite-difference Jacobian step-size check,
//! Jacobi-eigen rank diagnostics (withholding unidentified `Cd * A` error bars),
//! held-out residual evaluation, and linearized 1-sigma / 2-sigma prediction bands.
//!
//! Pure Rust, zero external crates, `#![forbid(unsafe_code)]`.
//! See `docs/research/WORKBENCH.md` and `docs/research/EXPERIMENT_DESIGN.md`.

use crate::acoustics::SourceMorphology;
use crate::blowdown::{BlowdownResult, simulate_accurate};
use crate::identifiability::jacobi_symmetric_eigen;
use fart_domain::blowdown::AccuracyOptions;

/// Observable channel of a blowdown trace being fitted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TraceObservable {
    /// Reservoir gauge pressure `P(t) - P_ambient` in pascals.
    GaugePressurePa,
    /// Instantaneous orifice mass flow `dm/dt` in kg/s.
    MassFlowKgPerS,
}

impl TraceObservable {
    /// Parse stable wire name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "gauge_pressure_pa" | "pressure" | "gauge" => Some(Self::GaugePressurePa),
            "mass_flow_kg_s" | "flow" | "mdot" => Some(Self::MassFlowKgPerS),
            _ => None,
        }
    }

    /// Wire-stable name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::GaugePressurePa => "gauge_pressure_pa",
            Self::MassFlowKgPerS => "mass_flow_kg_s",
        }
    }

    /// Physical SI unit.
    pub const fn unit(self) -> &'static str {
        match self {
            Self::GaugePressurePa => "Pa_g",
            Self::MassFlowKgPerS => "kg/s",
        }
    }
}

/// One measured trace sample `(t_s, value, sigma)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TraceObservation {
    /// Sample timestamp in seconds (`>= 0`).
    pub time_s: f64,
    /// Observed quantity in the channel's SI unit.
    pub value: f64,
    /// Declared 1-sigma measurement noise (`> 0`).
    pub sigma: f64,
}

/// Configuration for Levenberg-Marquardt nonlinear trace fitting.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceFitConfig {
    /// Channel being fitted (`GaugePressurePa` or `MassFlowKgPerS`).
    pub observable: TraceObservable,
    /// Initial guess `[volume_ml, area_mm2, cd, overpressure_pa]`.
    pub initial_guess: [f64; 4],
    /// Which of `[volume_ml, area_mm2, cd, overpressure_pa]` are free to optimize.
    pub free_mask: [bool; 4],
    /// Maximum Levenberg-Marquardt iterations (`1..=60`).
    pub max_iterations: usize,
    /// Relative singular-value threshold below which a direction is declared unidentified.
    pub rank_tol: f64,
}

impl Default for TraceFitConfig {
    fn default() -> Self {
        Self {
            observable: TraceObservable::GaugePressurePa,
            initial_guess: [100.0, 1.0, 0.80, 930.0],
            free_mask: [false, true, false, true],
            max_iterations: 30,
            rank_tol: 1e-4,
        }
    }
}

/// Jacobian step-size consistency audit across `h in {1e-3, 1e-4, 1e-5, 1e-6}`.
#[derive(Clone, Debug, PartialEq)]
pub struct JacobianStepAudit {
    /// Relative perturbation step sizes tested.
    pub step_sizes: [f64; 4],
    /// Maximum relative Frobenius drift between adjacent step sizes.
    pub max_relative_drift: f64,
    /// Whether sensitivity derivatives are numerically stable (`<= 1e-2`).
    pub stable: bool,
}

/// One fitted parameter entry (error bar withheld when collinear / rank-deficient).
#[derive(Clone, Debug, PartialEq)]
pub struct FittedParameter {
    /// Parameter name.
    pub name: &'static str,
    /// Unit symbol.
    pub unit: &'static str,
    /// Fitted or fixed value.
    pub value: f64,
    /// Whether the parameter was free during fitting.
    pub free: bool,
    /// 1-sigma linearized standard error (`None` if fixed or rank-deficient / unidentified).
    pub sigma_1: Option<f64>,
    /// True when the parameter is part of a rank-deficient subspace (`Cd * A` flat manifold).
    pub uncertainty_withheld: bool,
}

/// One prediction-band point at timestamp `time_s`.
#[derive(Clone, Debug, PartialEq)]
pub struct PredictionBandPoint {
    /// Timestamp in seconds.
    pub time_s: f64,
    /// Observed value (when present).
    pub observed: Option<f64>,
    /// Fitted model prediction.
    pub predicted: f64,
    /// Residual `observed - predicted` (when observed).
    pub residual: Option<f64>,
    /// Linearized 1-sigma model prediction standard error (propagated on identifiable subspace).
    pub prediction_sigma_1: f64,
    /// 1-sigma lower and upper prediction band `[pred - sigma, pred + sigma]`.
    pub band_1sigma: [f64; 2],
    /// 2-sigma lower and upper prediction band `[pred - 2*sigma, pred + 2*sigma]`.
    pub band_2sigma: [f64; 2],
}

/// Complete nonlinear trace fit result with rank diagnostics, sensitivity audit, and prediction bands.
#[derive(Clone, Debug, PartialEq)]
pub struct TraceFitResult {
    /// Channel fitted.
    pub observable: TraceObservable,
    /// Four parameters `[volume_ml, area_mm2, cd, overpressure_pa]` with honest uncertainty reporting.
    pub parameters: [FittedParameter; 4],
    /// Identifiable conductance product `Cd * A` in mm^2.
    pub conductance_cd_a_mm2: f64,
    /// 1-sigma uncertainty of `Cd * A` in mm^2 (computed even when individual `Cd` and `A` are collinear!).
    pub conductance_sigma_mm2: Option<f64>,
    /// Number of Levenberg-Marquardt iterations taken.
    pub iterations: usize,
    /// Total internal forward blowdown evaluations performed during this fit.
    pub forward_evaluations: usize,
    /// Whether any free parameter ended at its lower or upper domain bound.
    pub boundary_hit: bool,
    /// Whether the optimizer met the step/gradient convergence criterion.
    pub converged: bool,
    /// Weighted sum of squared residuals `chi^2 = sum ((y_i - yhat_i)/sigma_i)^2`.
    pub chi2: f64,
    /// Degrees of freedom `n_train - numerical_rank` (None if `<= 0`).
    pub dof: usize,
    /// Reduced `chi^2 / dof` when `dof > 0`.
    pub reduced_chi2: Option<f64>,
    /// Training RMSE in channel SI units.
    pub train_rmse: f64,
    /// Held-out validation RMSE in channel SI units (when holdout samples were supplied).
    pub holdout_rmse: Option<f64>,
    /// Held-out weighted `chi^2` (when holdout samples were supplied).
    pub holdout_chi2: Option<f64>,
    /// Number of free parameters.
    pub free_count: usize,
    /// Numerical rank of the scaled whitened Jacobian.
    pub numerical_rank: usize,
    /// Singular values of the whitened Jacobian (descending).
    pub singular_values: Vec<f64>,
    /// Condition number `s_max / s_min` (None if `s_min == 0`).
    pub condition_number: Option<f64>,
    /// True when `numerical_rank < free_count` (unidentified flat manifold detected).
    pub rank_deficient: bool,
    /// Unit null-space eigenvector (in free-parameter log coordinates) when rank-deficient.
    pub null_direction: Option<Vec<f64>>,
    /// Finite-difference step-size stability check at the solution.
    pub jacobian_audit: JacobianStepAudit,
    /// Training prediction bands.
    pub train_bands: Vec<PredictionBandPoint>,
    /// Held-out prediction bands.
    pub holdout_bands: Vec<PredictionBandPoint>,
}

const PARAM_NAMES: [&str; 4] = ["volume_ml", "area_mm2", "cd", "overpressure_pa"];
const PARAM_UNITS: [&str; 4] = ["mL", "mm2", "1", "Pa_g"];
const PARAM_BOUNDS: [(f64, f64); 4] = [(10.0, 2000.0), (0.05, 50.0), (0.10, 1.0), (50.0, 50000.0)];

fn simulate_trace(params: [f64; 4]) -> Result<BlowdownResult, String> {
    let morph = SourceMorphology {
        reservoir_volume_m3: params[0] * 1e-6,
        aperture_area_m2: params[1] * 1e-6,
        discharge_coefficient: params[2],
        overpressure_pa: params[3],
        ..SourceMorphology::reference_pfft()
    };
    let cfg = morph.to_blowdown_config()?;
    let acc = AccuracyOptions::new(1e-8, 0.0, 20_000).map_err(|e| e.reason().to_owned())?;
    let (res, _) = simulate_accurate(&cfg, acc).map_err(|e| format!("blowdown failed: {e}"))?;
    Ok(res)
}

/// Evaluate the physical blowdown model at arbitrary timestamps `times_s`.
pub fn evaluate_blowdown_trace(
    params: [f64; 4],
    observable: TraceObservable,
    times_s: &[f64],
) -> Result<Vec<f64>, String> {
    let res = simulate_trace(params)?;
    let p_amb = 101_325.0_f64;
    let samples = &res.samples;
    if samples.is_empty() {
        return Err("blowdown produced empty sample history".to_owned());
    }
    let mut out = Vec::with_capacity(times_s.len());
    for &t in times_s {
        if !t.is_finite() || t < 0.0 {
            return Err("observation timestamp must be finite and >= 0".to_owned());
        }
        let val = interpolate_sample(samples, p_amb, observable, t);
        out.push(val);
    }
    Ok(out)
}

fn interpolate_sample(
    samples: &[crate::blowdown::BlowdownSample],
    p_amb: f64,
    observable: TraceObservable,
    t: f64,
) -> f64 {
    let first = &samples[0];
    let last = &samples[samples.len() - 1];
    if t <= first.time_s {
        return match observable {
            TraceObservable::GaugePressurePa => (first.pressure_pa - p_amb).max(0.0),
            TraceObservable::MassFlowKgPerS => first.mass_flow_kg_per_s.max(0.0),
        };
    }
    if t >= last.time_s {
        return match observable {
            TraceObservable::GaugePressurePa => (last.pressure_pa - p_amb).max(0.0),
            TraceObservable::MassFlowKgPerS => last.mass_flow_kg_per_s.max(0.0),
        };
    }
    // Binary search for bracketing interval.
    let idx = samples.partition_point(|s| s.time_s <= t);
    let a = &samples[idx.saturating_sub(1)];
    let b = &samples[idx.min(samples.len() - 1)];
    let dt = (b.time_s - a.time_s).max(1e-18);
    let u = ((t - a.time_s) / dt).clamp(0.0, 1.0);
    match observable {
        TraceObservable::GaugePressurePa => {
            // Interpolate sqrt(gauge) which is nearly linear near equalization.
            let ga = (a.pressure_pa - p_amb).max(0.0).sqrt();
            let gb = (b.pressure_pa - p_amb).max(0.0).sqrt();
            let g = ga + u * (gb - ga);
            g * g
        }
        TraceObservable::MassFlowKgPerS => {
            let qa = a.mass_flow_kg_per_s.max(0.0);
            let qb = b.mass_flow_kg_per_s.max(0.0);
            qa + u * (qb - qa)
        }
    }
}

fn compute_log_jacobian(
    params: [f64; 4],
    free_indices: &[usize],
    observable: TraceObservable,
    times_s: &[f64],
    rel_h: f64,
) -> Result<Vec<Vec<f64>>, String> {
    let n = times_s.len();
    let p = free_indices.len();
    let mut jac = vec![vec![0.0_f64; p]; n];
    for (col, &idx) in free_indices.iter().enumerate() {
        let mut p_plus = params;
        let mut p_minus = params;
        let step_plus = (params[idx] * (1.0 + rel_h)).min(PARAM_BOUNDS[idx].1);
        let step_minus = (params[idx] * (1.0 - rel_h)).max(PARAM_BOUNDS[idx].0);
        let d_log = (step_plus / step_minus).ln();
        if d_log <= 1e-15 {
            return Err("parameter pinned against domain bound; cannot differentiate".to_owned());
        }
        p_plus[idx] = step_plus;
        p_minus[idx] = step_minus;
        let y_plus = evaluate_blowdown_trace(p_plus, observable, times_s)?;
        let y_minus = evaluate_blowdown_trace(p_minus, observable, times_s)?;
        for i in 0..n {
            jac[i][col] = (y_plus[i] - y_minus[i]) / d_log;
        }
    }
    Ok(jac)
}

fn solve_symmetric_damped(a: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, String> {
    let p = a.len();
    let (eigs, vecs) = jacobi_symmetric_eigen(a)?;
    let max_eig = eigs.iter().copied().fold(0.0_f64, f64::max);
    let cutoff = max_eig * 1e-13;
    let mut x = vec![0.0_f64; p];
    for (k, &lam) in eigs.iter().enumerate() {
        if lam <= cutoff {
            continue;
        }
        let mut dot = 0.0_f64;
        for i in 0..p {
            dot += vecs[k][i] * b[i];
        }
        let coeff = dot / lam;
        for i in 0..p {
            x[i] += coeff * vecs[k][i];
        }
    }
    Ok(x)
}

/// Fit a local blowdown pressure or mass-flow trace via damped Levenberg-Marquardt,
/// checking Jacobian step-size stability, diagnosing rank deficiency (`Cd * A`),
/// evaluating held-out residuals, and computing linearized 1-sigma / 2-sigma prediction bands.
pub fn fit_blowdown_trace(
    config: &TraceFitConfig,
    train: &[TraceObservation],
    holdout: &[TraceObservation],
) -> Result<TraceFitResult, String> {
    if train.len() < 3 || train.len() > 2048 {
        return Err("training trace requires 3..=2048 observations".to_owned());
    }
    if holdout.len() > 2048 {
        return Err("holdout trace must contain <= 2048 observations".to_owned());
    }
    for (idx, obs) in train.iter().chain(holdout.iter()).enumerate() {
        if !obs.time_s.is_finite()
            || obs.time_s < 0.0
            || !obs.value.is_finite()
            || !obs.sigma.is_finite()
            || obs.sigma <= 0.0
        {
            return Err(format!(
                "observation {idx} must have finite time >= 0, finite value, and sigma > 0"
            ));
        }
    }
    let free_indices: Vec<usize> = config
        .free_mask
        .iter()
        .enumerate()
        .filter_map(|(i, &f)| if f { Some(i) } else { None })
        .collect();
    let p = free_indices.len();
    if p == 0 {
        return Err("at least one parameter must be free for fitting".to_owned());
    }
    if train.len() < p {
        return Err("training observations must be >= number of free parameters".to_owned());
    }
    let max_iter = config.max_iterations.clamp(1, 60);
    let rank_tol = if config.rank_tol.is_finite() && config.rank_tol > 0.0 {
        config.rank_tol
    } else {
        1e-4
    };

    let mut params = config.initial_guess;
    for i in 0..4 {
        if !params[i].is_finite() || params[i] < PARAM_BOUNDS[i].0 || params[i] > PARAM_BOUNDS[i].1
        {
            return Err(format!(
                "initial_guess[{}] ({}) must lie in [{}, {}]",
                i, PARAM_NAMES[i], PARAM_BOUNDS[i].0, PARAM_BOUNDS[i].1
            ));
        }
    }

    let train_times: Vec<f64> = train.iter().map(|o| o.time_s).collect();
    let mut y_hat = evaluate_blowdown_trace(params, config.observable, &train_times)?;
    let chi2_of = |pred: &[f64]| -> f64 {
        train
            .iter()
            .zip(pred.iter())
            .map(|(o, &yp)| {
                let w = (o.value - yp) / o.sigma;
                w * w
            })
            .sum()
    };
    let mut chi2 = chi2_of(&y_hat);
    if !chi2.is_finite() {
        return Err("initial weighted chi2 overflowed finite f64 range".to_owned());
    }
    let mut lambda = 1e-2_f64;
    let mut converged = false;
    let mut iterations = 0usize;
    let mut total_evals = 1usize;
    const MAX_TOTAL_EVALS: usize = 360;

    for iter in 1..=max_iter {
        if total_evals + 2 * p >= MAX_TOTAL_EVALS {
            break;
        }
        iterations = iter;
        let jac =
            compute_log_jacobian(params, &free_indices, config.observable, &train_times, 1e-4)?;
        total_evals += 2 * p;
        let mut jtj = vec![vec![0.0_f64; p]; p];
        let mut jtr = vec![0.0_f64; p];
        for i in 0..train.len() {
            let s = train[i].sigma;
            let wr = (train[i].value - y_hat[i]) / s;
            for a in 0..p {
                let wa = jac[i][a] / s;
                jtr[a] += wa * wr;
                for b in a..p {
                    let wb = jac[i][b] / s;
                    jtj[a][b] += wa * wb;
                }
            }
        }
        for a in 0..p {
            for b in 0..a {
                jtj[a][b] = jtj[b][a];
            }
        }
        if jtr.iter().any(|g| !g.is_finite())
            || jtj.iter().any(|row| row.iter().any(|v| !v.is_finite()))
        {
            return Err(
                "weighted Jacobian normal equations overflowed finite f64 range".to_owned(),
            );
        }
        let max_abs_g = jtr.iter().map(|g| g.abs()).fold(0.0_f64, f64::max);
        let grad_norm = if max_abs_g == 0.0 {
            0.0
        } else {
            max_abs_g
                * jtr
                    .iter()
                    .map(|g| (g / max_abs_g).powi(2))
                    .sum::<f64>()
                    .sqrt()
        };
        if !grad_norm.is_finite() {
            return Err("weighted Jacobian gradient overflowed finite f64 range".to_owned());
        }
        if chi2 <= 1e-24 || grad_norm <= 1e-10 {
            converged = true;
            break;
        }

        let mut accepted = false;
        let mut first_step_norm = f64::INFINITY;
        let mut first_rel_change = f64::INFINITY;
        for attempt in 0..10 {
            if total_evals >= MAX_TOTAL_EVALS {
                break;
            }
            let mut damped = jtj.clone();
            for (a, row) in damped.iter_mut().enumerate().take(p) {
                let diag = row[a].max(1e-8);
                row[a] += lambda * diag;
            }
            let delta = solve_symmetric_damped(&damped, &jtr)?;
            let clamped_delta: Vec<f64> = delta.iter().map(|&d| d.clamp(-0.5, 0.5)).collect();
            let step_norm = clamped_delta.iter().map(|d| d * d).sum::<f64>().sqrt();
            let mut cand = params;
            for (k, &idx) in free_indices.iter().enumerate() {
                cand[idx] = (params[idx] * clamped_delta[k].exp())
                    .clamp(PARAM_BOUNDS[idx].0, PARAM_BOUNDS[idx].1);
            }
            total_evals += 1;
            let cand_pred = evaluate_blowdown_trace(cand, config.observable, &train_times)?;
            let cand_chi2 = chi2_of(&cand_pred);
            if attempt == 0 && cand_chi2.is_finite() {
                first_step_norm = step_norm;
                first_rel_change = (cand_chi2 - chi2).abs() / chi2.max(1e-18);
            }
            if cand_chi2.is_finite() && cand_chi2 < chi2 {
                let rel_drop = (chi2 - cand_chi2) / chi2.max(1e-18);
                params = cand;
                y_hat = cand_pred;
                chi2 = cand_chi2;
                lambda = (lambda * 0.3).max(1e-9);
                accepted = true;
                if step_norm < 1e-6 || rel_drop < 1e-10 {
                    converged = true;
                }
                break;
            }
            lambda = (lambda * 5.0).min(1e9);
        }
        // If no damped step lowers chi2 further and the undamped step is already
        // at the stationary xtol/ftol floor (finite-difference truncation at the
        // minimum across libm implementations), treat the point as converged.
        if !accepted
            && (first_step_norm < 1e-6 || (first_step_norm < 1e-4 && first_rel_change < 1e-10))
        {
            converged = true;
        }
        if converged || !accepted {
            break;
        }
    }

    // Step-size sensitivity audit at final parameters across h in {1e-3, 1e-4, 1e-5, 1e-6}.
    let mut forward_evaluations = total_evals;
    let step_sizes = [1e-3_f64, 1e-4, 1e-5, 1e-6];
    let mut jacs = Vec::with_capacity(4);
    for &h in &step_sizes {
        jacs.push(compute_log_jacobian(
            params,
            &free_indices,
            config.observable,
            &train_times,
            h,
        )?);
        forward_evaluations += 2 * p;
    }
    let mut max_rel_drift = 0.0_f64;
    for w in 0..3 {
        let mut diff_sq = 0.0_f64;
        let mut norm_sq = 0.0_f64;
        for i in 0..train.len() {
            for col in 0..p {
                let a = jacs[w][i][col];
                let b = jacs[w + 1][i][col];
                diff_sq += (a - b) * (a - b);
                norm_sq += b * b;
            }
        }
        if norm_sq > 0.0 {
            max_rel_drift = max_rel_drift.max((diff_sq / norm_sq).sqrt());
        }
    }
    let jacobian_audit = JacobianStepAudit {
        step_sizes,
        max_relative_drift: max_rel_drift,
        stable: max_rel_drift.is_finite() && max_rel_drift <= 1e-2,
    };

    // Whitened Jacobian Fisher information H = J^T W J in log-parameter coordinates.
    let jac_final = &jacs[1]; // h = 1e-4
    let mut fisher = vec![vec![0.0_f64; p]; p];
    for i in 0..train.len() {
        let s = train[i].sigma;
        for a in 0..p {
            let wa = jac_final[i][a] / s;
            for b in a..p {
                let wb = jac_final[i][b] / s;
                fisher[a][b] += wa * wb;
            }
        }
    }
    for a in 0..p {
        for b in 0..a {
            fisher[a][b] = fisher[b][a];
        }
    }
    if fisher.iter().any(|row| row.iter().any(|v| !v.is_finite())) {
        return Err("Fisher information matrix overflowed finite f64 range".to_owned());
    }
    let (eigs, vecs) = jacobi_symmetric_eigen(&fisher)?;
    let singular_values: Vec<f64> = eigs.iter().map(|&e| e.max(0.0).sqrt()).collect();
    let s_max = singular_values.first().copied().unwrap_or(0.0);
    let s_min = singular_values.last().copied().unwrap_or(0.0);
    let numerical_rank = singular_values
        .iter()
        .filter(|&&s| s > s_max * rank_tol)
        .count();
    let rank_deficient = numerical_rank < p;
    let condition_number = if s_min > 0.0 && (s_max / s_min).is_finite() {
        Some(s_max / s_min)
    } else {
        None
    };
    let null_direction = if rank_deficient {
        vecs.last().cloned()
    } else {
        None
    };

    // Pseudoinverse covariance on the identifiable subspace in log-parameter coordinates.
    let mut cov_log = vec![vec![0.0_f64; p]; p];
    for (k, &eig) in eigs.iter().enumerate() {
        if k < numerical_rank && eig > 0.0 {
            let inv = 1.0 / eig;
            for a in 0..p {
                for b in 0..p {
                    cov_log[a][b] += inv * vecs[k][a] * vecs[k][b];
                }
            }
        }
    }

    // Identify which individual free parameters have significant weight in the null space.
    let mut withheld_free = vec![false; p];
    if rank_deficient {
        for vec in vecs.iter().take(p).skip(numerical_rank) {
            for (a, wf) in withheld_free.iter_mut().enumerate() {
                if vec[a].abs() > 0.1 {
                    *wf = true;
                }
            }
        }
    }

    let parameters: [FittedParameter; 4] = std::array::from_fn(|idx| {
        if let Some(pos) = free_indices.iter().position(|&fi| fi == idx) {
            let withheld = withheld_free[pos];
            let sigma_1 = if withheld {
                None
            } else {
                Some(params[idx] * cov_log[pos][pos].max(0.0).sqrt())
            };
            FittedParameter {
                name: PARAM_NAMES[idx],
                unit: PARAM_UNITS[idx],
                value: params[idx],
                free: true,
                sigma_1,
                uncertainty_withheld: withheld,
            }
        } else {
            FittedParameter {
                name: PARAM_NAMES[idx],
                unit: PARAM_UNITS[idx],
                value: params[idx],
                free: false,
                sigma_1: None,
                uncertainty_withheld: false,
            }
        }
    });

    // Identifiable conductance Cd * A = exp(ln A + ln Cd): gradient in log coords is 1 on A and 1 on Cd!
    let conductance_cd_a_mm2 = params[1] * params[2];
    let mut g_cond = vec![0.0_f64; p];
    for (pos, &idx) in free_indices.iter().enumerate() {
        if idx == 1 || idx == 2 {
            g_cond[pos] = 1.0;
        }
    }
    let cond_in_null = if rank_deficient {
        (numerical_rank..p).any(|k| {
            let proj: f64 = (0..p).map(|a| g_cond[a] * vecs[k][a]).sum();
            proj.abs() > 1e-2
        })
    } else {
        false
    };
    let conductance_sigma_mm2 = if g_cond.iter().any(|&v| v != 0.0) && !cond_in_null {
        let mut var_log = 0.0_f64;
        for a in 0..p {
            for b in 0..p {
                var_log += g_cond[a] * cov_log[a][b] * g_cond[b];
            }
        }
        Some(conductance_cd_a_mm2 * var_log.max(0.0).sqrt())
    } else {
        None
    };

    let dof = train.len().saturating_sub(numerical_rank);
    let reduced_chi2 = if dof > 0 && (chi2 / (dof as f64)).is_finite() {
        Some(chi2 / (dof as f64))
    } else {
        None
    };
    let train_rmse = (train
        .iter()
        .zip(y_hat.iter())
        .map(|(o, &yp)| (o.value - yp) * (o.value - yp))
        .sum::<f64>()
        / (train.len() as f64))
        .sqrt();
    if !chi2.is_finite() || !train_rmse.is_finite() {
        return Err("fit goodness-of-fit metrics overflowed finite f64 range".to_owned());
    }

    let build_bands = |obs_slice: &[TraceObservation],
                       preds: &[f64],
                       j_mat: &[Vec<f64>]|
     -> Vec<PredictionBandPoint> {
        obs_slice
            .iter()
            .enumerate()
            .map(|(i, o)| {
                let mut var = 0.0_f64;
                for a in 0..p {
                    for b in 0..p {
                        var += j_mat[i][a] * cov_log[a][b] * j_mat[i][b];
                    }
                }
                let sig = var.max(0.0).sqrt();
                let pred = preds[i];
                PredictionBandPoint {
                    time_s: o.time_s,
                    observed: Some(o.value),
                    predicted: pred,
                    residual: Some(o.value - pred),
                    prediction_sigma_1: sig,
                    band_1sigma: [pred - sig, pred + sig],
                    band_2sigma: [pred - 2.0 * sig, pred + 2.0 * sig],
                }
            })
            .collect()
    };

    let train_bands = build_bands(train, &y_hat, jac_final);

    let (holdout_rmse, holdout_chi2, holdout_bands) = if holdout.is_empty() {
        (None, None, Vec::new())
    } else {
        let h_times: Vec<f64> = holdout.iter().map(|o| o.time_s).collect();
        let h_pred = evaluate_blowdown_trace(params, config.observable, &h_times)?;
        let h_jac = compute_log_jacobian(params, &free_indices, config.observable, &h_times, 1e-4)?;
        forward_evaluations += 1 + 2 * p;
        let h_rmse = (holdout
            .iter()
            .zip(h_pred.iter())
            .map(|(o, &yp)| (o.value - yp) * (o.value - yp))
            .sum::<f64>()
            / (holdout.len() as f64))
            .sqrt();
        let h_chi2: f64 = holdout
            .iter()
            .zip(h_pred.iter())
            .map(|(o, &yp)| {
                let w = (o.value - yp) / o.sigma;
                w * w
            })
            .sum();
        if !h_rmse.is_finite() || !h_chi2.is_finite() {
            return Err("holdout validation metrics overflowed finite f64 range".to_owned());
        }
        let bands = build_bands(holdout, &h_pred, &h_jac);
        (Some(h_rmse), Some(h_chi2), bands)
    };

    let boundary_hit = free_indices.iter().any(|&idx| {
        params[idx] <= PARAM_BOUNDS[idx].0 * (1.0 + 1e-9)
            || params[idx] >= PARAM_BOUNDS[idx].1 * (1.0 - 1e-9)
    });

    Ok(TraceFitResult {
        observable: config.observable,
        parameters,
        conductance_cd_a_mm2,
        conductance_sigma_mm2,
        iterations,
        forward_evaluations,
        boundary_hit,
        converged,
        chi2,
        dof,
        reduced_chi2,
        train_rmse,
        holdout_rmse,
        holdout_chi2,
        free_count: p,
        numerical_rank,
        singular_values,
        condition_number,
        rank_deficient,
        null_direction,
        jacobian_audit,
        train_bands,
        holdout_bands,
    })
}
