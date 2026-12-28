//! Offline start-time delay sensitivity worksheet (#142). Run with --nocapture.
//! Fixed 10-reading uniform schedule, fixed V and Cd, known synthetic noise scale,
//! and common start-time delay grid from 0 to 0.4 ms across 40 frozen traces.

use fart_core::fit::{
    TraceFitConfig, TraceObservable, TraceObservation, evaluate_blowdown_trace, fit_blowdown_trace,
};

const STEP: f64 = 0.00075;
const SIGMA: f64 = 2.0;
const BASE_GRID_MS: [f64; 9] = [0.0, 0.05, 0.10, 0.15, 0.20, 0.25, 0.30, 0.35, 0.40];
const DOUBLED_GRID_MS: [f64; 17] = [
    0.0, 0.025, 0.05, 0.075, 0.10, 0.125, 0.15, 0.175, 0.20, 0.225, 0.25, 0.275, 0.30, 0.325, 0.35,
    0.375, 0.40,
];

// Four frozen chamber regimes with fixed V = 100 mL and Cd = 0.8, spanning
// active blowdown transients across the locked 0..74.25 ms uniform schedule.
const REGIMES: [(&str, f64, f64); 4] = [
    ("baseline", 1.10, 1050.0),
    ("high_p0", 0.75, 1600.0),
    ("mid_vent", 0.85, 1250.0),
    ("reference", 1.00, 930.0),
];

// Ten nonzero delays per pair of regimes: includes off-grid delays strictly between
// both base (0.05 ms) and doubled (0.025 ms) grid points, plus on-grid endpoints.
const DELAYS_GROUP_A_MS: [f64; 5] = [0.06, 0.13, 0.21, 0.29, 0.37];
const DELAYS_GROUP_B_MS: [f64; 5] = [0.08, 0.15, 0.24, 0.32, 0.40];

const CALIBRATION_SEED: u64 = 0x5EED_CA11;
const CALIBRATION_DRAWS: usize = 4000;

fn uniform10_times() -> Vec<f64> {
    (0..10).map(|i| STEP * (11 * i) as f64).collect()
}

fn holdout_times() -> Vec<f64> {
    (0..20)
        .map(|i| STEP * (5 * i) as f64 + STEP / 2.0)
        .collect()
}

// Deterministic uniform draw from high bits of an LCG, matching the synthetic
// noise generator in pressure_schedule.rs.
fn draw(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*state >> 32) as f64 / 4294967296.0
}

fn uniform_noise_unit(state: &mut u64) -> f64 {
    3.0_f64.sqrt() * (2.0 * draw(state) - 1.0)
}

fn obs(time_s: f64, value: f64) -> TraceObservation {
    TraceObservation {
        time_s,
        value,
        sigma: SIGMA,
    }
}

#[derive(Clone, Copy, Debug)]
struct ResidualTolerances {
    /// Predeclared 99th percentile of null fitted chi^2 (dof = 8) from independent noise simulations.
    chi2_abs_tol: f64,
    /// Predeclared 95th percentile of 1-dof profile residual delta chi^2 from independent noise simulations.
    delta_chi2_tol: f64,
}

/// Calibrate residual acceptance thresholds strictly from independent synthetic noise
/// simulations at the fixed nominal reference geometry before seeing any test trace.
fn predeclare_residual_tolerances() -> ResidualTolerances {
    let ref_params = [100.0, 1.0, 0.8, 930.0];
    let times = uniform10_times();
    let h = 1e-4_f64;
    let mut cols = Vec::with_capacity(2);
    for idx in [1usize, 3usize] {
        let mut p_plus = ref_params;
        let mut p_minus = ref_params;
        p_plus[idx] *= 1.0 + h;
        p_minus[idx] *= 1.0 - h;
        let y_plus =
            evaluate_blowdown_trace(p_plus, TraceObservable::GaugePressurePa, &times).unwrap();
        let y_minus =
            evaluate_blowdown_trace(p_minus, TraceObservable::GaugePressurePa, &times).unwrap();
        let d_log = (p_plus[idx] / p_minus[idx]).ln();
        let col: Vec<f64> = y_plus
            .iter()
            .zip(y_minus.iter())
            .map(|(a, b)| (a - b) / (d_log * SIGMA))
            .collect();
        cols.push(col);
    }

    // Orthonormal basis Q = [q0, q1] for the 2D whitened tangent space at the reference.
    let norm0 = cols[0].iter().map(|v| v * v).sum::<f64>().sqrt();
    let q0: Vec<f64> = cols[0].iter().map(|v| v / norm0).collect();
    let dot01: f64 = cols[1].iter().zip(q0.iter()).map(|(a, b)| a * b).sum();
    let r1: Vec<f64> = cols[1]
        .iter()
        .zip(q0.iter())
        .map(|(a, b)| a - dot01 * b)
        .collect();
    let norm1 = r1.iter().map(|v| v * v).sum::<f64>().sqrt();
    let q1: Vec<f64> = r1.iter().map(|v| v / norm1).collect();

    // Unit vector u orthogonal to [q0, q1] for 1-dof profile residual contrast.
    let mut u = vec![0.0_f64; times.len()];
    u[0] = 1.0;
    let du0: f64 = u.iter().zip(q0.iter()).map(|(a, b)| a * b).sum();
    let du1: f64 = u.iter().zip(q1.iter()).map(|(a, b)| a * b).sum();
    for i in 0..u.len() {
        u[i] -= du0 * q0[i] + du1 * q1[i];
    }
    let norm_u = u.iter().map(|v| v * v).sum::<f64>().sqrt();
    for v in &mut u {
        *v /= norm_u;
    }

    let mut rng = CALIBRATION_SEED;
    let mut chi2_samples = Vec::with_capacity(CALIBRATION_DRAWS);
    let mut delta_samples = Vec::with_capacity(CALIBRATION_DRAWS);
    for _ in 0..CALIBRATION_DRAWS {
        let w: Vec<f64> = (0..times.len())
            .map(|_| uniform_noise_unit(&mut rng))
            .collect();
        let p0: f64 = w.iter().zip(q0.iter()).map(|(a, b)| a * b).sum();
        let p1: f64 = w.iter().zip(q1.iter()).map(|(a, b)| a * b).sum();
        let mut resid_sq = 0.0;
        for i in 0..w.len() {
            let r = w[i] - p0 * q0[i] - p1 * q1[i];
            resid_sq += r * r;
        }
        let proj_u: f64 = w.iter().zip(u.iter()).map(|(a, b)| a * b).sum();
        chi2_samples.push(resid_sq);
        delta_samples.push(proj_u * proj_u);
    }
    chi2_samples.sort_by(f64::total_cmp);
    delta_samples.sort_by(f64::total_cmp);

    let chi2_abs_tol = chi2_samples[(CALIBRATION_DRAWS * 99) / 100];
    let delta_chi2_tol = delta_samples[(CALIBRATION_DRAWS * 95) / 100];
    ResidualTolerances {
        chi2_abs_tol,
        delta_chi2_tol,
    }
}

#[derive(Clone, Debug)]
struct CandidateFit {
    delay_s: f64,
    chi2: f64,
    converged: bool,
    numerical_rank: usize,
    rank_deficient: bool,
    boundary_hit: bool,
    jacobian_stable: bool,
    area_mm2: f64,
    p0_pa: f64,
    p0_sigma_1: Option<f64>,
    holdout_rmse: f64,
    holdout_bands_2sigma: Vec<[f64; 2]>,
    forward_evaluations: usize,
}

impl CandidateFit {
    fn structurally_valid(&self) -> bool {
        self.converged
            && !self.rank_deficient
            && !self.boundary_hit
            && self.jacobian_stable
            && self.p0_sigma_1.is_some()
            && self.chi2.is_finite()
    }

    fn p0_band_2sigma(&self) -> Option<[f64; 2]> {
        let s = self.p0_sigma_1?;
        Some([self.p0_pa - 2.0 * s, self.p0_pa + 2.0 * s])
    }
}

fn fit_at_delay(
    nominal_train: &[TraceObservation],
    holdout_nominal: &[TraceObservation],
    delay_s: f64,
) -> Result<CandidateFit, String> {
    let shifted_train: Vec<TraceObservation> = nominal_train
        .iter()
        .map(|o| TraceObservation {
            time_s: o.time_s + delay_s,
            value: o.value,
            sigma: o.sigma,
        })
        .collect();
    let res = fit_blowdown_trace(&TraceFitConfig::default(), &shifted_train, holdout_nominal)?;
    Ok(CandidateFit {
        delay_s,
        chi2: res.chi2,
        converged: res.converged,
        numerical_rank: res.numerical_rank,
        rank_deficient: res.rank_deficient,
        boundary_hit: res.boundary_hit,
        jacobian_stable: res.jacobian_audit.stable,
        area_mm2: res.parameters[1].value,
        p0_pa: res.parameters[3].value,
        p0_sigma_1: res.parameters[3].sigma_1,
        holdout_rmse: res.holdout_rmse.unwrap_or(f64::NAN),
        holdout_bands_2sigma: res.holdout_bands.iter().map(|b| b.band_2sigma).collect(),
        forward_evaluations: res.forward_evaluations,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum UnresolvedReason {
    FitFailed,
    ResidualExceedsTolerance,
    GridTooCoarse,
}

#[derive(Clone, Debug)]
struct SensitivityEnvelope {
    /// Pure profile point-estimate spread `[min P0_hat, max P0_hat]` across acceptable delays.
    point_range_pa: [f64; 2],
    /// Combined sensitivity envelope `[min (P0_hat - 2s), max (P0_hat + 2s)]` across acceptable delays.
    /// This is a delay-grid sensitivity envelope, not a calibrated confidence interval.
    envelope_pa: [f64; 2],
    /// Per-timestamp union of 2-sigma bands on the common held-out nominal timestamps.
    holdout_envelope: Vec<[f64; 2]>,
    retained_count: usize,
    total_grid_points: usize,
}

fn build_sensitivity_envelope(
    candidates: &[CandidateFit],
    tol: ResidualTolerances,
) -> Result<SensitivityEnvelope, UnresolvedReason> {
    if candidates.is_empty() || candidates.iter().any(|c| !c.structurally_valid()) {
        return Err(UnresolvedReason::FitFailed);
    }
    let min_chi2 = candidates
        .iter()
        .map(|c| c.chi2)
        .fold(f64::INFINITY, f64::min);
    if !min_chi2.is_finite() || min_chi2 > tol.chi2_abs_tol {
        return Err(UnresolvedReason::ResidualExceedsTolerance);
    }
    let retained: Vec<&CandidateFit> = candidates
        .iter()
        .filter(|c| c.chi2 <= tol.chi2_abs_tol && c.chi2 <= min_chi2 + tol.delta_chi2_tol)
        .collect();
    if retained.len() < 2 {
        return Err(UnresolvedReason::GridTooCoarse);
    }
    // Check whether the retained grid is too coarse: if the predicted start pressure
    // jumps more than 2 local standard errors between adjacent retained grid points,
    // an unseen delay between grid points could fall in an unresolved gap.
    for pair in retained.windows(2) {
        let a = pair[0];
        let b = pair[1];
        let step_p0 = (b.p0_pa - a.p0_pa).abs();
        let min_sigma = a.p0_sigma_1.unwrap().min(b.p0_sigma_1.unwrap());
        if step_p0 > 2.0 * min_sigma {
            return Err(UnresolvedReason::GridTooCoarse);
        }
    }

    let mut min_pt = f64::INFINITY;
    let mut max_pt = f64::NEG_INFINITY;
    let mut min_env = f64::INFINITY;
    let mut max_env = f64::NEG_INFINITY;
    let n_holdout = retained[0].holdout_bands_2sigma.len();
    let mut holdout_env = vec![[f64::INFINITY, f64::NEG_INFINITY]; n_holdout];

    for c in &retained {
        min_pt = min_pt.min(c.p0_pa);
        max_pt = max_pt.max(c.p0_pa);
        let band = c.p0_band_2sigma().unwrap();
        min_env = min_env.min(band[0]);
        max_env = max_env.max(band[1]);
        for (j, hb) in c.holdout_bands_2sigma.iter().enumerate() {
            holdout_env[j][0] = holdout_env[j][0].min(hb[0]);
            holdout_env[j][1] = holdout_env[j][1].max(hb[1]);
        }
    }

    Ok(SensitivityEnvelope {
        point_range_pa: [min_pt, max_pt],
        envelope_pa: [min_env, max_env],
        holdout_envelope: holdout_env,
        retained_count: retained.len(),
        total_grid_points: candidates.len(),
    })
}

fn median(values: &[f64]) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    (sorted[(n - 1) / 2] + sorted[n / 2]) / 2.0
}

#[derive(Clone, Copy)]
struct FrozenTrace {
    id: usize,
    regime: &'static str,
    seed: u64,
    area_mm2: f64,
    p0_pa: f64,
    true_delay_ms: f64,
}

fn frozen_traces() -> Vec<FrozenTrace> {
    let mut traces = Vec::with_capacity(40);
    let mut id = 0usize;
    for (r_idx, &(regime, area_mm2, p0_pa)) in REGIMES.iter().enumerate() {
        // 5 undelayed controls per regime (20 total)
        for k in 0..5 {
            id += 1;
            traces.push(FrozenTrace {
                id,
                regime,
                seed: 1000 + (r_idx as u64) * 100 + (k as u64) * 7 + 1,
                area_mm2,
                p0_pa,
                true_delay_ms: 0.0,
            });
        }
        // 5 delayed traces per regime (20 total)
        let delays = if r_idx % 2 == 0 {
            DELAYS_GROUP_A_MS
        } else {
            DELAYS_GROUP_B_MS
        };
        for (k, &delay_ms) in delays.iter().enumerate() {
            id += 1;
            traces.push(FrozenTrace {
                id,
                regime,
                seed: 2000 + (r_idx as u64) * 100 + (k as u64) * 11 + 3,
                area_mm2,
                p0_pa,
                true_delay_ms: delay_ms,
            });
        }
    }
    traces
}

#[derive(Default)]
struct GridStats {
    resolved: usize,
    abstentions_fit_failed: usize,
    abstentions_residual: usize,
    abstentions_coarse: usize,
    misses_total: usize,
    misses_undelayed: usize,
    misses_delayed: usize,
    point_misses_total: usize,
    widths_undelayed: Vec<f64>,
    widths_delayed: Vec<f64>,
    point_spreads_undelayed: Vec<f64>,
    holdout_covered: usize,
    holdout_targets: usize,
    total_fit_calls: usize,
    total_forward_evals: usize,
}

#[test]
fn start_time_delay_sensitivity_worksheet() {
    let tol = predeclare_residual_tolerances();
    println!(
        "CALIBRATION draws={CALIBRATION_DRAWS} chi2_abs_tol={:.4} delta_chi2_tol={:.4}",
        tol.chi2_abs_tol, tol.delta_chi2_tol
    );
    assert!(tol.chi2_abs_tol > 8.0 && tol.chi2_abs_tol < 25.0);
    assert!(tol.delta_chi2_tol > 1.0 && tol.delta_chi2_tol < 8.0);

    let traces = frozen_traces();
    assert_eq!(traces.len(), 40);
    assert_eq!(traces.iter().filter(|t| t.true_delay_ms == 0.0).count(), 20);
    assert_eq!(traces.iter().filter(|t| t.true_delay_ms > 0.0).count(), 20);

    let nom_times = uniform10_times();
    let hold_times = holdout_times();

    let mut zero_misses_undelayed = 0usize;
    let mut zero_misses_delayed = 0usize;
    let mut zero_widths_undelayed = Vec::new();
    let mut zero_holdout_covered = 0usize;
    let mut zero_evals = 0usize;

    let mut oracle_misses_undelayed = 0usize;
    let mut oracle_misses_delayed = 0usize;
    let mut oracle_widths_undelayed = Vec::new();
    let mut oracle_holdout_covered = 0usize;
    let mut oracle_evals = 0usize;
    let mut oracle_failures = 0usize;

    let mut base_stats = GridStats::default();
    let mut doubled_stats = GridStats::default();

    for tr in &traces {
        let truth = [100.0, tr.area_mm2, 0.8, tr.p0_pa];
        let delay_s = tr.true_delay_ms * 1e-3;
        let shifted_true_times: Vec<f64> = nom_times.iter().map(|&t| t + delay_s).collect();
        let true_obs =
            evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &shifted_true_times)
                .unwrap();
        let mut rng = tr.seed;
        let train: Vec<TraceObservation> = nom_times
            .iter()
            .zip(true_obs.iter())
            .map(|(&t, &y)| obs(t, y + SIGMA * uniform_noise_unit(&mut rng)))
            .collect();

        let holdout_true =
            evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &hold_times).unwrap();
        let holdout: Vec<TraceObservation> = hold_times
            .iter()
            .zip(holdout_true.iter())
            .map(|(&t, &y)| obs(t, y))
            .collect();

        // Fit every point on the 17-point doubled grid once; the 9-point base grid is its even subset.
        let mut doubled_fits = Vec::with_capacity(DOUBLED_GRID_MS.len());
        for &d_ms in &DOUBLED_GRID_MS {
            let cand = fit_at_delay(&train, &holdout, d_ms * 1e-3).unwrap();
            if !cand.structurally_valid() {
                println!(
                    "GRID_FAIL id={} regime={} true_delay_ms={:.3} cand_delay_ms={:.3} conv={} rank={} bound={} stable={} chi2={:.4}",
                    tr.id,
                    tr.regime,
                    tr.true_delay_ms,
                    d_ms,
                    cand.converged,
                    cand.numerical_rank,
                    cand.boundary_hit,
                    cand.jacobian_stable,
                    cand.chi2
                );
            }
            doubled_fits.push(cand);
        }
        let base_fits: Vec<CandidateFit> = doubled_fits
            .iter()
            .enumerate()
            .filter(|(i, _)| i % 2 == 0)
            .map(|(_, c)| c.clone())
            .collect();
        assert_eq!(base_fits.len(), BASE_GRID_MS.len());

        // Zero-delay arm is candidate index 0 (delta = 0.0 ms).
        let zero = &base_fits[0];
        if !zero.structurally_valid() {
            println!(
                "ZERO_FAIL id={} regime={} delay_ms={:.3} conv={} rank={} bound={} stable={}",
                tr.id,
                tr.regime,
                tr.true_delay_ms,
                zero.converged,
                zero.numerical_rank,
                zero.boundary_hit,
                zero.jacobian_stable
            );
        }
        assert!(
            zero.structurally_valid(),
            "zero-delay fit failed on trace {} ({})",
            tr.id,
            tr.regime
        );
        let z_band = zero.p0_band_2sigma().unwrap();
        let z_miss = tr.p0_pa < z_band[0] || tr.p0_pa > z_band[1];
        if tr.true_delay_ms == 0.0 {
            zero_misses_undelayed += usize::from(z_miss);
            zero_widths_undelayed.push(z_band[1] - z_band[0]);
        } else {
            zero_misses_delayed += usize::from(z_miss);
        }
        zero_holdout_covered += zero
            .holdout_bands_2sigma
            .iter()
            .zip(holdout_true.iter())
            .filter(|(b, y)| b[0] <= **y && **y <= b[1])
            .count();
        zero_evals += zero.forward_evaluations;

        // Known-delay oracle arm.
        let oracle = if tr.true_delay_ms == 0.0 {
            zero.clone()
        } else {
            fit_at_delay(&train, &holdout, delay_s).unwrap()
        };
        if !oracle.structurally_valid() {
            oracle_failures += 1;
            println!(
                "ORACLE_FAIL id={} regime={} delay_ms={:.3} conv={} rank={} rank_def={} bound={} stable={} chi2={:.4} p0={:.3} area={:.5}",
                tr.id,
                tr.regime,
                tr.true_delay_ms,
                oracle.converged,
                oracle.numerical_rank,
                oracle.rank_deficient,
                oracle.boundary_hit,
                oracle.jacobian_stable,
                oracle.chi2,
                oracle.p0_pa,
                oracle.area_mm2
            );
        } else {
            let o_band = oracle.p0_band_2sigma().unwrap();
            let o_miss = tr.p0_pa < o_band[0] || tr.p0_pa > o_band[1];
            if tr.true_delay_ms == 0.0 {
                oracle_misses_undelayed += usize::from(o_miss);
                oracle_widths_undelayed.push(o_band[1] - o_band[0]);
            } else {
                oracle_misses_delayed += usize::from(o_miss);
            }
            oracle_holdout_covered += oracle
                .holdout_bands_2sigma
                .iter()
                .zip(holdout_true.iter())
                .filter(|(b, y)| b[0] <= **y && **y <= b[1])
                .count();
        }
        oracle_evals += oracle.forward_evaluations;

        for (stats, fits) in [
            (&mut base_stats, &base_fits),
            (&mut doubled_stats, &doubled_fits),
        ] {
            stats.total_fit_calls += fits.len();
            stats.total_forward_evals += fits.iter().map(|c| c.forward_evaluations).sum::<usize>();
            match build_sensitivity_envelope(fits, tol) {
                Ok(env) => {
                    assert!(env.retained_count >= 2 && env.retained_count <= env.total_grid_points);
                    stats.resolved += 1;
                    let miss = tr.p0_pa < env.envelope_pa[0] || tr.p0_pa > env.envelope_pa[1];
                    let pt_miss =
                        tr.p0_pa < env.point_range_pa[0] || tr.p0_pa > env.point_range_pa[1];
                    stats.misses_total += usize::from(miss);
                    stats.point_misses_total += usize::from(pt_miss);
                    let width = env.envelope_pa[1] - env.envelope_pa[0];
                    if tr.true_delay_ms == 0.0 {
                        stats.misses_undelayed += usize::from(miss);
                        stats.widths_undelayed.push(width);
                        stats
                            .point_spreads_undelayed
                            .push(env.point_range_pa[1] - env.point_range_pa[0]);
                    } else {
                        stats.misses_delayed += usize::from(miss);
                        stats.widths_delayed.push(width);
                    }
                    stats.holdout_targets += holdout_true.len();
                    stats.holdout_covered += env
                        .holdout_envelope
                        .iter()
                        .zip(holdout_true.iter())
                        .filter(|(b, y)| b[0] <= **y && **y <= b[1])
                        .count();
                }
                Err(UnresolvedReason::FitFailed) => stats.abstentions_fit_failed += 1,
                Err(UnresolvedReason::ResidualExceedsTolerance) => stats.abstentions_residual += 1,
                Err(UnresolvedReason::GridTooCoarse) => stats.abstentions_coarse += 1,
            }
        }

        if tr.id == 1 || tr.id == 6 {
            println!(
                "TRACE_PROFILE id={} regime={} true_p0={:.2} true_delay_ms={:.3} zero_p0={:.3} zero_chi2={:.4} oracle_p0={:.3} oracle_chi2={:.4}",
                tr.id,
                tr.regime,
                tr.p0_pa,
                tr.true_delay_ms,
                zero.p0_pa,
                zero.chi2,
                oracle.p0_pa,
                oracle.chi2
            );
            for c in &base_fits {
                println!(
                    "  GRID delay_ms={:.3} p0_pa={:.3} p0_sigma={:.3} area_mm2={:.5} chi2={:.5} rank={} conv={} bound={} holdout_rmse={:.4}",
                    c.delay_s * 1e3,
                    c.p0_pa,
                    c.p0_sigma_1.unwrap_or(f64::NAN),
                    c.area_mm2,
                    c.chi2,
                    c.numerical_rank,
                    c.converged,
                    c.boundary_hit,
                    c.holdout_rmse
                );
            }
        }
    }

    let zero_misses_total = zero_misses_undelayed + zero_misses_delayed;
    let oracle_misses_total = oracle_misses_undelayed + oracle_misses_delayed;
    let zero_med_w = median(&zero_widths_undelayed);
    let oracle_med_w = median(&oracle_widths_undelayed);
    let base_med_w = median(&base_stats.widths_undelayed);
    let doubled_med_w = median(&doubled_stats.widths_undelayed);
    let base_pt_med_w = median(&base_stats.point_spreads_undelayed);
    let doubled_pt_med_w = median(&doubled_stats.point_spreads_undelayed);

    println!(
        "SUMMARY zero_delay resolved=40/40 misses_total={zero_misses_total}/40 (undelayed={zero_misses_undelayed}/20 delayed={zero_misses_delayed}/20) med_width_undelayed_pa={zero_med_w:.4} holdout_cov={zero_holdout_covered}/800 fits=40 evals={zero_evals}"
    );
    println!(
        "SUMMARY oracle resolved={}/40 failures={oracle_failures} misses_total={oracle_misses_total}/{} (undelayed={oracle_misses_undelayed}/20 delayed={oracle_misses_delayed}/{}) med_width_undelayed_pa={oracle_med_w:.4} holdout_cov={oracle_holdout_covered}/800 fits=40 evals={oracle_evals}",
        40 - oracle_failures,
        40 - oracle_failures,
        20 - oracle_failures
    );
    for (label, stats, med_w, pt_med_w) in [
        ("grid9_0.05ms", &base_stats, base_med_w, base_pt_med_w),
        (
            "grid17_0.025ms",
            &doubled_stats,
            doubled_med_w,
            doubled_pt_med_w,
        ),
    ] {
        let abstentions =
            stats.abstentions_fit_failed + stats.abstentions_residual + stats.abstentions_coarse;
        println!(
            "SUMMARY {label} resolved={}/40 abstentions={abstentions} (fit_fail={} resid={} coarse={}) misses_total={}/{} (undelayed={} delayed={}) point_misses={} med_width_undelayed_pa={med_w:.4} width_ratio_vs_zero={:.3}x point_spread_med_pa={pt_med_w:.4} holdout_cov={}/{} fits={} evals={}",
            stats.resolved,
            stats.abstentions_fit_failed,
            stats.abstentions_residual,
            stats.abstentions_coarse,
            stats.misses_total,
            stats.resolved,
            stats.misses_undelayed,
            stats.misses_delayed,
            stats.point_misses_total,
            med_w / zero_med_w,
            stats.holdout_covered,
            stats.holdout_targets,
            stats.total_fit_calls,
            stats.total_forward_evals
        );
    }

    assert_eq!(
        oracle_failures, 0,
        "known-delay oracle failed on {oracle_failures} traces"
    );

    // Core invariants required by #142:
    // 1. Base grid resolves at least 90% of traces; report doubled-grid resolution explicitly.
    assert!(
        base_stats.resolved >= 36,
        "base grid resolved only {}/40 (< 90%)",
        base_stats.resolved
    );
    // 2. Zero-delay bands suffer heavy false precision on delayed traces, while the oracle succeeds.
    assert!(
        zero_misses_delayed >= 15,
        "expected strong false precision on delayed traces, got {zero_misses_delayed}/20"
    );
    assert!(
        oracle_misses_total <= 4,
        "known-delay oracle had too many misses: {oracle_misses_total}/40"
    );
    // 3. Sensitivity envelope achieves at least 10x fewer misses than zero-delay bands,
    //    at the cost of >2x median width on undelayed controls due to ODE time-shift autonomy.
    assert!(
        base_stats.misses_total * 10 <= zero_misses_total,
        "base envelope misses ({}) did not achieve 10x reduction vs zero-delay ({zero_misses_total})",
        base_stats.misses_total
    );
    assert!(
        doubled_stats.misses_total * 10 <= zero_misses_total,
        "doubled envelope misses ({}) did not achieve 10x reduction vs zero-delay ({zero_misses_total})",
        doubled_stats.misses_total
    );
    assert!(
        base_med_w > 2.0 * zero_med_w && doubled_med_w > 2.0 * zero_med_w,
        "expected autonomous delay sweep to exceed 2x undelayed control width"
    );
    // 4. Grid-doubling stability: doubling grid density preserves both the 0-miss outcome
    //    and the >2x undelayed width conclusion (within 5% relative median width).
    assert_eq!(base_stats.misses_total, doubled_stats.misses_total);
    assert!(
        ((doubled_med_w - base_med_w) / base_med_w).abs() < 0.05,
        "grid doubling shifted median width materially: base={base_med_w:.4} doubled={doubled_med_w:.4}"
    );
}

#[test]
fn two_settings_fit_equally_well_with_different_start_pressures() {
    let truth = [100.0, 1.10, 0.8, 1050.0];
    let true_delay_s = 0.0002;
    let nom_times = uniform10_times();
    let shifted: Vec<f64> = nom_times.iter().map(|&t| t + true_delay_s).collect();
    let y = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &shifted).unwrap();
    let train: Vec<TraceObservation> = nom_times
        .iter()
        .zip(y.iter())
        .map(|(&t, &v)| obs(t, v))
        .collect();
    let hold_times = holdout_times();
    let hold_y =
        evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &hold_times).unwrap();
    let holdout: Vec<TraceObservation> = hold_times
        .iter()
        .zip(hold_y.iter())
        .map(|(&t, &v)| obs(t, v))
        .collect();

    let fit_0 = fit_at_delay(&train, &holdout, 0.0).unwrap();
    let fit_04 = fit_at_delay(&train, &holdout, 0.0004).unwrap();
    assert!(fit_0.structurally_valid() && fit_04.structurally_valid());
    // Both clock assumptions fit the visible trace with virtually identical zero residual.
    assert!(fit_0.chi2 < 1e-4, "fit_0 chi2={}", fit_0.chi2);
    assert!(fit_04.chi2 < 1e-4, "fit_04 chi2={}", fit_04.chi2);
    assert!((fit_0.chi2 - fit_04.chi2).abs() < 1e-4);
    // Yet their predicted start pressures disagree by more than 12 Pa (> 6 sigma).
    assert!(
        (fit_04.p0_pa - fit_0.p0_pa) > 12.0,
        "expected >12 Pa separation, got p0(0)={:.3} p0(0.4ms)={:.3}",
        fit_0.p0_pa,
        fit_04.p0_pa
    );
}

#[test]
fn coarse_grid_is_flagged_unresolved_and_boundary_hit_is_detected() {
    let tol = predeclare_residual_tolerances();
    let nom_times = uniform10_times();
    let hold_times = holdout_times();
    let truth = [100.0, 1.10, 0.8, 1050.0];
    let y = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &nom_times).unwrap();
    let train: Vec<TraceObservation> = nom_times
        .iter()
        .zip(y.iter())
        .map(|(&t, &v)| obs(t, v))
        .collect();
    let hold_y =
        evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &hold_times).unwrap();
    let holdout: Vec<TraceObservation> = hold_times
        .iter()
        .zip(hold_y.iter())
        .map(|(&t, &v)| obs(t, v))
        .collect();

    // A two-point grid [0.0, 0.4 ms] jumps ~14 Pa between grid points (> 2 sigma) -> unresolved.
    let coarse = vec![
        fit_at_delay(&train, &holdout, 0.0).unwrap(),
        fit_at_delay(&train, &holdout, 0.0004).unwrap(),
    ];
    assert_eq!(
        build_sensitivity_envelope(&coarse, tol).unwrap_err(),
        UnresolvedReason::GridTooCoarse
    );

    // Force a boundary hit by fitting an extreme-low-pressure synthetic trace (25 Pa < 50 Pa bound).
    let low_obs: Vec<TraceObservation> = nom_times.iter().map(|&t| obs(t, 25.0)).collect();
    let bounded_cfg = TraceFitConfig {
        observable: TraceObservable::GaugePressurePa,
        initial_guess: [100.0, 1.0, 0.8, 80.0],
        free_mask: [false, true, false, true],
        max_iterations: 30,
        rank_tol: 1e-4,
    };
    let bounded = fit_blowdown_trace(&bounded_cfg, &low_obs, &[]).unwrap();
    assert!(
        bounded.boundary_hit,
        "expected lower overpressure bound hit, got p0={}",
        bounded.parameters[3].value
    );
}
