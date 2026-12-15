//! Wave 4: Four-clock identifiability, Cholesky covariance whitening, Householder
//! QR least-squares, Jacobi SVD null-space detection, JCGM 100:2008 (GUM)
//! uncertainty propagation, and likelihood-ratio contrast diagnostics.
//!
//! Pure Rust, zero external crates, `#![forbid(unsafe_code)]`.
//! See `docs/research/EXPERIMENT_DESIGN.md` and `docs/research/WORKBENCH.md`.

use crate::acoustics::SourceMorphology;
use crate::blowdown::simulate_accurate;
use crate::diagnostics::compute_physical_milestones;
use fart_domain::blowdown::AccuracyOptions;

/// Parameter names for the full 4-parameter blowdown sensitivity basis.
pub const FULL_PARAM_NAMES: [&str; 4] = ["volume_m3", "area_m2", "cd", "overpressure_pa"];
/// Parameter names for the conductance-reduced 3-parameter identifiable basis.
pub const REDUCED_PARAM_NAMES: [&str; 3] = ["volume_m3", "conductance_cd_a_m2", "overpressure_pa"];

/// Lower-triangular Cholesky factorization `S = L * L^T` for symmetric positive-definite `S`.
pub fn cholesky_lower(s: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
    let n = s.len();
    if n == 0 || n > 64 {
        return Err("covariance dimension must be in 1..=64".to_owned());
    }
    if !s.iter().all(|row| row.len() == n) {
        return Err("covariance matrix must be square".to_owned());
    }
    for i in 0..n {
        for j in 0..n {
            if !s[i][j].is_finite() {
                return Err("covariance matrix contains non-finite entry".to_owned());
            }
            let scale = s[i][j].abs().max(s[j][i].abs()).max(1.0);
            if (s[i][j] - s[j][i]).abs() > 1e-10 * scale {
                return Err("covariance matrix must be symmetric".to_owned());
            }
        }
    }
    let mut l = vec![vec![0.0_f64; n]; n];
    for i in 0..n {
        for j in 0..=i {
            let mut sum = s[i][j];
            for k in 0..j {
                sum -= l[i][k] * l[j][k];
            }
            if i == j {
                if sum <= 0.0 || !sum.is_finite() {
                    return Err("covariance matrix is not positive definite".to_owned());
                }
                l[i][j] = sum.sqrt();
            } else {
                l[i][j] = sum / l[j][j];
            }
        }
    }
    Ok(l)
}

/// Forward substitution solving `L * y = b` for lower-triangular `L`.
pub fn solve_lower_triangular(l: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, String> {
    let n = l.len();
    if n == 0 || b.len() != n || !l.iter().all(|row| row.len() == n) {
        return Err("lower-triangular system dimension mismatch".to_owned());
    }
    let mut y = vec![0.0_f64; n];
    for i in 0..n {
        if !b[i].is_finite() || !l[i][i].is_finite() || l[i][i].abs() <= 1e-300 {
            return Err("singular or non-finite lower-triangular matrix".to_owned());
        }
        let mut sum = b[i];
        for j in 0..i {
            sum -= l[i][j] * y[j];
        }
        y[i] = sum / l[i][i];
    }
    Ok(y)
}

/// Cyclic Jacobi eigendecomposition of a real symmetric `p x p` matrix (`p <= 16`).
/// Returns `(eigenvalues_desc, eigenvectors_by_col)` where `eigenvectors_by_col[k]`
/// is the unit-length eigenvector for `eigenvalues_desc[k]`.
pub fn jacobi_symmetric_eigen(a: &[Vec<f64>]) -> Result<(Vec<f64>, Vec<Vec<f64>>), String> {
    let p = a.len();
    if p == 0 || p > 16 || !a.iter().all(|r| r.len() == p) {
        return Err("symmetric eigen matrix must be square with dimension 1..=16".to_owned());
    }
    let mut m = vec![vec![0.0_f64; p]; p];
    for i in 0..p {
        for j in 0..p {
            if !a[i][j].is_finite() {
                return Err("symmetric matrix contains non-finite value".to_owned());
            }
            m[i][j] = 0.5 * (a[i][j] + a[j][i]);
        }
    }
    let mut v = vec![vec![0.0_f64; p]; p];
    for (i, row) in v.iter_mut().enumerate() {
        row[i] = 1.0;
    }

    for _sweep in 0..100 {
        let mut diag_scale = 0.0_f64;
        for (i, row) in m.iter().enumerate() {
            diag_scale = diag_scale.max(row[i].abs());
        }
        let mut max_off = 0.0_f64;
        for (i, row) in m.iter().enumerate() {
            for &val in &row[(i + 1)..] {
                max_off = max_off.max(val.abs());
            }
        }
        let scale = diag_scale.max(max_off).max(1e-300);
        if max_off <= 1e-15 * scale {
            break;
        }
        for i in 0..p {
            for j in (i + 1)..p {
                let aij = m[i][j];
                if aij.abs() <= 1e-16 * scale {
                    continue;
                }
                let tau = (m[j][j] - m[i][i]) / (2.0 * aij);
                let t = if tau >= 0.0 {
                    1.0 / (tau + (1.0 + tau * tau).sqrt())
                } else {
                    -1.0 / (-tau + (1.0 + tau * tau).sqrt())
                };
                let c = 1.0 / (1.0 + t * t).sqrt();
                let s = t * c;

                let mii = m[i][i];
                let mjj = m[j][j];
                m[i][i] = mii - t * aij;
                m[j][j] = mjj + t * aij;
                m[i][j] = 0.0;
                m[j][i] = 0.0;
                for k in 0..p {
                    if k == i || k == j {
                        continue;
                    }
                    let mki = m[k][i];
                    let mkj = m[k][j];
                    m[k][i] = c * mki - s * mkj;
                    m[i][k] = m[k][i];
                    m[k][j] = s * mki + c * mkj;
                    m[j][k] = m[k][j];
                }
                for row in &mut v {
                    let vi = row[i];
                    let vj = row[j];
                    row[i] = c * vi - s * vj;
                    row[j] = s * vi + c * vj;
                }
            }
        }
    }

    let mut pairs: Vec<(f64, Vec<f64>)> = (0..p)
        .map(|k| {
            let mut col: Vec<f64> = (0..p).map(|r| v[r][k]).collect();
            let norm = col.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-300);
            for x in &mut col {
                *x /= norm;
            }
            // Deterministic sign convention: first entry with |x| > 1e-6 is positive.
            if let Some(&first) = col.iter().find(|x| x.abs() > 1e-6)
                && first < 0.0
            {
                for x in &mut col {
                    *x = -*x;
                }
            }
            (m[k][k], col)
        })
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    let vals = pairs.iter().map(|(val, _)| *val).collect();
    let vecs = pairs.into_iter().map(|(_, col)| col).collect();
    Ok((vals, vecs))
}

/// Result of a Householder QR least-squares solve `min_x ||A x - b||_2`.
#[derive(Debug, Clone, PartialEq)]
pub struct QrLeastSquares {
    /// Minimum-norm or full-rank least-squares parameter vector `x`.
    pub solution: Vec<f64>,
    /// Residual 2-norm `||A x - b||_2`.
    pub residual_norm: f64,
    /// Numerical rank of `R`.
    pub numerical_rank: usize,
    /// Absolute diagonal entries `|R_{ii}|`.
    pub r_diagonal: Vec<f64>,
}

/// Solve `min_x ||A x - b||_2` via Householder reflections (`m >= n >= 1`).
pub fn householder_qr_solve(a: &[Vec<f64>], b: &[f64]) -> Result<QrLeastSquares, String> {
    let m = a.len();
    if m == 0 || b.len() != m {
        return Err("QR matrix row count mismatch".to_owned());
    }
    let n = a[0].len();
    if n == 0 || n > m || !a.iter().all(|row| row.len() == n) {
        return Err("QR requires m >= n >= 1 rectangular matrix".to_owned());
    }
    let mut r = a.to_vec();
    let mut rhs = b.to_vec();
    for row in &r {
        if !row.iter().all(|v| v.is_finite()) {
            return Err("QR matrix contains non-finite entry".to_owned());
        }
    }
    if !rhs.iter().all(|v| v.is_finite()) {
        return Err("QR right-hand side contains non-finite entry".to_owned());
    }

    for k in 0..n {
        let mut norm_sq = 0.0_f64;
        for row in r.iter().skip(k) {
            norm_sq += row[k] * row[k];
        }
        let norm = norm_sq.sqrt();
        if norm <= 1e-300 {
            continue;
        }
        let sign = if r[k][k] >= 0.0 { 1.0 } else { -1.0 };
        let alpha = -sign * norm;
        let mut v = vec![0.0_f64; m - k];
        v[0] = r[k][k] - alpha;
        for i in (k + 1)..m {
            v[i - k] = r[i][k];
        }
        let v_norm_sq: f64 = v.iter().map(|x| x * x).sum();
        if v_norm_sq <= 1e-300 {
            continue;
        }
        let beta = 2.0 / v_norm_sq;
        for j in k..n {
            let mut dot = 0.0_f64;
            for i in k..m {
                dot += v[i - k] * r[i][j];
            }
            for i in k..m {
                r[i][j] -= beta * dot * v[i - k];
            }
        }
        let mut dot_b = 0.0_f64;
        for i in k..m {
            dot_b += v[i - k] * rhs[i];
        }
        for i in k..m {
            rhs[i] -= beta * dot_b * v[i - k];
        }
    }

    let r_diag: Vec<f64> = (0..n).map(|i| r[i][i].abs()).collect();
    let max_r = r_diag.iter().copied().fold(0.0_f64, f64::max);
    let tol = (m.max(n) as f64) * 1e-12 * max_r.max(1e-300);
    let numerical_rank = r_diag.iter().filter(|&&d| d > tol).count();

    let mut x = vec![0.0_f64; n];
    for i in (0..n).rev() {
        if r[i][i].abs() <= tol {
            x[i] = 0.0;
            continue;
        }
        let mut sum = rhs[i];
        for j in (i + 1)..n {
            sum -= r[i][j] * x[j];
        }
        x[i] = sum / r[i][i];
    }

    let mut res_sq = 0.0_f64;
    for i in 0..m {
        let pred: f64 = (0..n).map(|j| a[i][j] * x[j]).sum();
        let d = pred - b[i];
        res_sq += d * d;
    }

    Ok(QrLeastSquares {
        solution: x,
        residual_norm: res_sq.sqrt(),
        numerical_rank,
        r_diagonal: r_diag,
    })
}

/// One experimental blowdown observation for four-clock identifiability analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct FourClockObservation {
    /// Chamber volume `V0` (m^3).
    pub volume_m3: f64,
    /// Orifice area `A` (m^2).
    pub area_m2: f64,
    /// Discharge coefficient `Cd` in `(0, 1]`.
    pub cd: f64,
    /// Initial gauge overpressure `dp0` (Pa).
    pub overpressure_pa: f64,
    /// Ambient pressure `Pb` (Pa).
    pub ambient_pressure_pa: f64,
    /// Ambient temperature `T0` (K).
    pub temperature_k: f64,
    /// Measured 99% blowdown time `t99_obs` (s).
    pub observed_t99_s: f64,
    /// 1-sigma timing uncertainty `sigma_t99` (s, strictly positive).
    pub sigma_t99_s: f64,
}

/// Request for four-clock identifiability, whitening, and GUM uncertainty analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentifiabilityRequest {
    /// 1..=32 experimental observations.
    pub observations: Vec<FourClockObservation>,
    /// Optional explicit positive-definite covariance matrix `S` in log-time coordinates
    /// (`m x m`). When `None`, uses diagonal `S_{ii} = (sigma_t99_i / observed_t99_i)^2`.
    pub covariance_log_t: Option<Vec<Vec<f64>>>,
    /// Optional relative 1-sigma input uncertainties `[dV/V, dA/A, dCd/Cd, d(dp)/dp]`
    /// for JCGM 100:2008 (GUM) forward propagation `J Sigma_x J^T`.
    pub rel_input_sigma: [f64; 4],
    /// Optional likelihood-ratio contrast vector `h` of length `m` for
    /// `Delta chi^2 = (h^T r)^2 / (h^T S h)`.
    pub contrast_vector: Option<Vec<f64>>,
}

/// Singular-value and null-space summary for one parameterization basis.
#[derive(Debug, Clone, PartialEq)]
pub struct BasisIdentifiability {
    /// Parameter labels in order.
    pub parameter_names: Vec<String>,
    /// Singular values of whitened Jacobian `L^{-1} J` in descending order.
    pub singular_values: Vec<f64>,
    /// Condition number `sigma_max / sigma_min` (infinite if `sigma_min == 0`).
    pub condition_number: f64,
    /// Numerical rank at tolerance `1e-8 * sigma_max`.
    pub numerical_rank: usize,
    /// Right singular vectors corresponding to singular values `< 1e-6 * sigma_max`.
    pub null_space_vectors: Vec<Vec<f64>>,
}

/// Complete Wave 4 identifiability, GUM uncertainty, and conductance-fit report.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentifiabilityReport {
    /// Model and analysis identifier.
    pub analysis_id: &'static str,
    /// Number of experimental observations `m`.
    pub observation_count: usize,
    /// Forward-modeled `t99` per observation (s).
    pub modeled_t99_s: Vec<f64>,
    /// Log-time residuals `r_i = ln(t_obs_i / t_model_i)`.
    pub log_time_residuals: Vec<f64>,
    /// Whitened residual chi-squared `||L^{-1} r||_2^2`.
    pub whitened_chi2: f64,
    /// Full 4-parameter `(V0, A, Cd, dp0)` Jacobian `d ln(t99) / d ln(theta)`.
    pub full_log_jacobian: Vec<[f64; 4]>,
    /// Identifiability diagnostics in the full 4-parameter basis (exposes `Cd * A` collinearity).
    pub full_basis: BasisIdentifiability,
    /// Identifiability diagnostics in the conductance-reduced 3-parameter basis `(V0, Cd*A, dp0)`.
    pub reduced_basis: BasisIdentifiability,
    /// True when the full 4-parameter basis detects the structural `A * Cd` flat manifold.
    pub flat_conductance_manifold_detected: bool,
    /// GUM JCGM 100:2008 propagated 1-sigma timing uncertainty `sigma_t99` per observation (s).
    pub gum_propagated_t99_sigma_s: Vec<f64>,
    /// Best-fit scalar log-conductance multiplier `delta_ln_G` (`G_fit / G_nom = exp(delta_ln_G)`)
    /// estimated via whitened Householder QR over all observations.
    pub fitted_conductance_multiplier: f64,
    /// 1-sigma relative uncertainty on the fitted conductance multiplier.
    pub fitted_conductance_rel_sigma: f64,
    /// Post-fit whitened chi-squared after updating conductance `G = Cd * A`.
    pub post_fit_chi2: f64,
    /// Optional likelihood-ratio contrast `Delta chi^2 = (h^T r)^2 / (h^T S h)`.
    pub contrast_delta_chi2: Option<f64>,
    /// Honest scientific scope notice.
    pub scope_note: &'static str,
}

fn eval_t99_s(v: f64, a: f64, cd: f64, dp: f64, pb: f64, t0: f64) -> Result<f64, String> {
    if !(v.is_finite()
        && v > 0.0
        && a.is_finite()
        && a > 0.0
        && cd.is_finite()
        && cd > 0.0
        && cd <= 1.0
        && dp.is_finite()
        && dp > 0.0
        && pb.is_finite()
        && pb > 0.0
        && t0.is_finite()
        && t0 > 0.0)
    {
        return Err("non-positive or non-finite physical input".to_owned());
    }
    let m = SourceMorphology {
        reservoir_volume_m3: v,
        aperture_area_m2: a,
        discharge_coefficient: cd,
        overpressure_pa: dp,
        ambient_pressure_pa: pb,
        ambient_temperature_k: t0,
        ambient_density_kg_m3: pb / (287.05 * t0),
        ..SourceMorphology::reference_pfft()
    };
    let cfg = m.to_blowdown_config()?;
    let opts = AccuracyOptions::new(1e-9, 0.0, 40_000).map_err(|e| e.reason().to_owned())?;
    let (res, ev) = simulate_accurate(&cfg, opts).map_err(|e| e.to_string())?;
    if !ev.tolerance_satisfied || !ev.discharge_complete {
        return Err("blowdown did not complete within tolerance".to_owned());
    }
    compute_physical_milestones(&cfg, &res.samples)
        .and_then(|ms| ms.t_99_s)
        .ok_or_else(|| "missing t99 milestone".to_owned())
}

fn svd_basis(jw: &[Vec<f64>], names: &[&str]) -> Result<BasisIdentifiability, String> {
    let m = jw.len();
    let p = names.len();
    let mut gram = vec![vec![0.0_f64; p]; p];
    for i in 0..p {
        for j in 0..p {
            let mut s = 0.0;
            for row in jw.iter().take(m) {
                s += row[i] * row[j];
            }
            gram[i][j] = s;
        }
    }
    let (eigs, vecs) = jacobi_symmetric_eigen(&gram)?;
    let sigmas: Vec<f64> = eigs.iter().map(|&lam| lam.max(0.0).sqrt()).collect();
    let s_max = sigmas.first().copied().unwrap_or(0.0);
    let s_min = sigmas.last().copied().unwrap_or(0.0);
    let cond = if s_min > 1e-15 * s_max.max(1e-300) {
        s_max / s_min
    } else {
        f64::INFINITY
    };
    // Normal-equation Gram matrix J_w^T J_w has O(sqrt(eps) * s_max) floor (~1.5e-8 * s_max),
    // so classify rank and null-space at 1e-6 * s_max.
    let rank_tol = 1e-6 * s_max.max(1e-300);
    let rank = sigmas.iter().filter(|&&s| s > rank_tol).count();
    let null_tol = 1e-6 * s_max.max(1e-300);
    let mut null_vecs = Vec::new();
    for (s, v) in sigmas.iter().zip(vecs.iter()) {
        if *s <= null_tol {
            null_vecs.push(v.clone());
        }
    }
    Ok(BasisIdentifiability {
        parameter_names: names.iter().map(|s| (*s).to_owned()).collect(),
        singular_values: sigmas,
        condition_number: cond,
        numerical_rank: rank,
        null_space_vectors: null_vecs,
    })
}

/// Run four-clock identifiability, Cholesky whitening, Householder QR conductance
/// estimation, Jacobi SVD null-space detection, GUM uncertainty propagation, and
/// optional likelihood-ratio contrast.
pub fn analyze_four_clock(req: &IdentifiabilityRequest) -> Result<IdentifiabilityReport, String> {
    let m = req.observations.len();
    if !(1..=32).contains(&m) {
        return Err("observation count must be in 1..=32".to_owned());
    }
    if !req
        .rel_input_sigma
        .iter()
        .all(|s| s.is_finite() && *s >= 0.0)
    {
        return Err("relative input uncertainties must be finite and non-negative".to_owned());
    }

    let mut modeled = Vec::with_capacity(m);
    let mut residuals = Vec::with_capacity(m);
    let mut jac4 = Vec::with_capacity(m);
    let mut jac3 = Vec::with_capacity(m);
    let mut gum_sigmas = Vec::with_capacity(m);

    for obs in &req.observations {
        if !(obs.observed_t99_s.is_finite()
            && obs.observed_t99_s > 0.0
            && obs.sigma_t99_s.is_finite()
            && obs.sigma_t99_s > 0.0)
        {
            return Err("observed_t99_s and sigma_t99_s must be finite and positive".to_owned());
        }
        let t_nom = eval_t99_s(
            obs.volume_m3,
            obs.area_m2,
            obs.cd,
            obs.overpressure_pa,
            obs.ambient_pressure_pa,
            obs.temperature_k,
        )?;
        let ln_nom = t_nom.ln();
        let eps = 1e-4_f64;
        let up = eps.exp();
        let dn = (-eps).exp();
        // Exact multiplicative log-step perturbations exp(±eps): exact d ln(t) / d ln(theta)
        // for power-law coordinates including one-sided backward difference at Cd = 1.0!
        let d_ln_v = (eval_t99_s(
            obs.volume_m3 * up,
            obs.area_m2,
            obs.cd,
            obs.overpressure_pa,
            obs.ambient_pressure_pa,
            obs.temperature_k,
        )?
        .ln()
            - eval_t99_s(
                obs.volume_m3 * dn,
                obs.area_m2,
                obs.cd,
                obs.overpressure_pa,
                obs.ambient_pressure_pa,
                obs.temperature_k,
            )?
            .ln())
            / (2.0 * eps);
        let d_ln_a = (eval_t99_s(
            obs.volume_m3,
            obs.area_m2 * up,
            obs.cd,
            obs.overpressure_pa,
            obs.ambient_pressure_pa,
            obs.temperature_k,
        )?
        .ln()
            - eval_t99_s(
                obs.volume_m3,
                obs.area_m2 * dn,
                obs.cd,
                obs.overpressure_pa,
                obs.ambient_pressure_pa,
                obs.temperature_k,
            )?
            .ln())
            / (2.0 * eps);
        let d_ln_cd = if obs.cd * up <= 1.0 {
            (eval_t99_s(
                obs.volume_m3,
                obs.area_m2,
                obs.cd * up,
                obs.overpressure_pa,
                obs.ambient_pressure_pa,
                obs.temperature_k,
            )?
            .ln()
                - eval_t99_s(
                    obs.volume_m3,
                    obs.area_m2,
                    obs.cd * dn,
                    obs.overpressure_pa,
                    obs.ambient_pressure_pa,
                    obs.temperature_k,
                )?
                .ln())
                / (2.0 * eps)
        } else {
            (ln_nom
                - eval_t99_s(
                    obs.volume_m3,
                    obs.area_m2,
                    obs.cd * dn,
                    obs.overpressure_pa,
                    obs.ambient_pressure_pa,
                    obs.temperature_k,
                )?
                .ln())
                / eps
        };
        let d_ln_dp = (eval_t99_s(
            obs.volume_m3,
            obs.area_m2,
            obs.cd,
            obs.overpressure_pa * up,
            obs.ambient_pressure_pa,
            obs.temperature_k,
        )?
        .ln()
            - eval_t99_s(
                obs.volume_m3,
                obs.area_m2,
                obs.cd,
                obs.overpressure_pa * dn,
                obs.ambient_pressure_pa,
                obs.temperature_k,
            )?
            .ln())
            / (2.0 * eps);

        let j_row = [d_ln_v, d_ln_a, d_ln_cd, d_ln_dp];
        let rel_var: f64 = j_row
            .iter()
            .zip(req.rel_input_sigma.iter())
            .map(|(j, s)| (j * s).powi(2))
            .sum();
        gum_sigmas.push(t_nom * rel_var.sqrt());
        modeled.push(t_nom);
        residuals.push((obs.observed_t99_s / t_nom).ln());
        jac4.push(j_row);
        // Conductance G = Cd * A -> d ln t / d ln G = d ln t / d ln A = -1.
        jac3.push(vec![d_ln_v, d_ln_a, d_ln_dp]);
    }

    // Build log-time covariance S and Cholesky factor L.
    let s_mat = if let Some(cov) = &req.covariance_log_t {
        if cov.len() != m {
            return Err("covariance_log_t dimension must match observation count".to_owned());
        }
        cov.clone()
    } else {
        let mut diag = vec![vec![0.0_f64; m]; m];
        for (i, obs) in req.observations.iter().enumerate() {
            let rel = obs.sigma_t99_s / obs.observed_t99_s;
            diag[i][i] = rel * rel;
        }
        diag
    };
    let l = cholesky_lower(&s_mat)?;

    // Whiten residuals r_w = L^{-1} r and both Jacobians J_w = L^{-1} J.
    let r_w = solve_lower_triangular(&l, &residuals)?;
    let whitened_chi2: f64 = r_w.iter().map(|x| x * x).sum();

    let mut j4_w = vec![vec![0.0_f64; 4]; m];
    for col in 0..4 {
        let col_vec: Vec<f64> = jac4.iter().map(|row| row[col]).collect();
        let w_col = solve_lower_triangular(&l, &col_vec)?;
        for i in 0..m {
            j4_w[i][col] = w_col[i];
        }
    }
    let mut j3_w = vec![vec![0.0_f64; 3]; m];
    for col in 0..3 {
        let col_vec: Vec<f64> = jac3.iter().map(|row| row[col]).collect();
        let w_col = solve_lower_triangular(&l, &col_vec)?;
        for i in 0..m {
            j3_w[i][col] = w_col[i];
        }
    }

    let full_basis = svd_basis(&j4_w, &FULL_PARAM_NAMES)?;
    let reduced_basis = svd_basis(&j3_w, &REDUCED_PARAM_NAMES)?;

    // Detect the structural flat conductance direction u_cond = [0, 1/sqrt(2), -1/sqrt(2), 0]
    // basis-invariantly (works even when the null space has dimension >= 2 due to V0/(Cd*A) scaling):
    // ||P_null u_cond||_2^2 = sum_k (v_k . u_cond)^2 == 1 iff u_cond lies in ker(J_w).
    let inv_s2 = std::f64::consts::FRAC_1_SQRT_2;
    let null_proj_sq: f64 = full_basis
        .null_space_vectors
        .iter()
        .map(|v| {
            let dot = v[1] * inv_s2 - v[2] * inv_s2;
            dot * dot
        })
        .sum();
    let flat_conductance = null_proj_sq > 0.999;

    // Estimate the best-fit scalar log-conductance shift delta_ln_G via Householder QR:
    // ln(t_obs / t_nom) ≈ (d ln t / d ln G) * delta_ln_G.
    let g_col: Vec<Vec<f64>> = j3_w.iter().map(|row| vec![row[1]]).collect();
    let qr_fit = householder_qr_solve(&g_col, &r_w)?;
    let delta_ln_g = qr_fit.solution[0];
    let fitted_mult = delta_ln_g.exp();
    let r_diag_0 = qr_fit.r_diagonal[0];
    let rel_sigma = if r_diag_0 > 1e-12 {
        1.0 / r_diag_0
    } else {
        f64::INFINITY
    };
    let post_fit_chi2 = qr_fit.residual_norm * qr_fit.residual_norm;

    // Optional likelihood-ratio contrast Delta chi^2 = (h^T r)^2 / (h^T S h).
    let contrast_delta_chi2 = if let Some(h) = &req.contrast_vector {
        if h.len() != m || !h.iter().all(|x| x.is_finite()) {
            return Err(
                "contrast_vector length must match observation count and be finite".to_owned(),
            );
        }
        let num: f64 = h.iter().zip(residuals.iter()).map(|(hi, ri)| hi * ri).sum();
        let mut denom = 0.0_f64;
        for i in 0..m {
            for j in 0..m {
                denom += h[i] * s_mat[i][j] * h[j];
            }
        }
        if denom <= 1e-300 {
            return Err("contrast_vector has zero variance under covariance S".to_owned());
        }
        Some((num * num) / denom)
    } else {
        None
    };

    Ok(IdentifiabilityReport {
        analysis_id: "identifiability.four-clock-gum/v1",
        observation_count: m,
        modeled_t99_s: modeled,
        log_time_residuals: residuals,
        whitened_chi2,
        full_log_jacobian: jac4,
        full_basis,
        reduced_basis,
        flat_conductance_manifold_detected: flat_conductance,
        gum_propagated_t99_sigma_s: gum_sigmas,
        fitted_conductance_multiplier: fitted_mult,
        fitted_conductance_rel_sigma: rel_sigma,
        post_fit_chi2,
        contrast_delta_chi2,
        scope_note: "Linearized log-clock sensitivity, Cholesky whitening, and JCGM 100:2008 GUM propagation over the verified rigid isothermal continuum model; timing alone cannot separate area A from discharge coefficient Cd.",
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_obs(
        v_ml: f64,
        a_mm2: f64,
        cd: f64,
        dp_pa: f64,
        scale_obs: f64,
    ) -> FourClockObservation {
        let t_true = eval_t99_s(v_ml * 1e-6, a_mm2 * 1e-6, cd, dp_pa, 101_325.0, 293.15).unwrap();
        FourClockObservation {
            volume_m3: v_ml * 1e-6,
            area_m2: a_mm2 * 1e-6,
            cd,
            overpressure_pa: dp_pa,
            ambient_pressure_pa: 101_325.0,
            temperature_k: 293.15,
            observed_t99_s: t_true * scale_obs,
            sigma_t99_s: t_true * 0.005,
        }
    }

    #[test]
    fn cholesky_qr_and_jacobi_eigen_satisfy_algebraic_identities() {
        let s = vec![
            vec![4.0, 2.0, 1.0],
            vec![2.0, 5.0, 2.0],
            vec![1.0, 2.0, 6.0],
        ];
        let l = cholesky_lower(&s).unwrap();
        for i in 0..3 {
            for j in 0..3 {
                let prod: f64 = (0..3).map(|k| l[i][k] * l[j][k]).sum();
                assert!((prod - s[i][j]).abs() < 1e-13);
            }
        }
        let (eigs, vecs) = jacobi_symmetric_eigen(&s).unwrap();
        // Trace = sum of eigenvalues = 4 + 5 + 6 = 15.
        assert!((eigs.iter().sum::<f64>() - 15.0).abs() < 1e-12);
        // Orthonormality + S*v = lam*v.
        for k in 0..3 {
            for i in 0..3 {
                let sv: f64 = (0..3).map(|j| s[i][j] * vecs[k][j]).sum();
                assert!((sv - eigs[k] * vecs[k][i]).abs() < 1e-12);
            }
        }
        // Overdetermined QR least squares.
        let a = vec![
            vec![1.0, 1.0],
            vec![1.0, 2.0],
            vec![1.0, 3.0],
            vec![1.0, 4.0],
        ];
        let b = vec![3.0, 5.0, 7.0, 9.0];
        let qr = householder_qr_solve(&a, &b).unwrap();
        assert_eq!(qr.numerical_rank, 2);
        assert!((qr.solution[0] - 1.0).abs() < 1e-12);
        assert!((qr.solution[1] - 2.0).abs() < 1e-12);
        assert!(qr.residual_norm < 1e-12);
    }

    #[test]
    fn four_clock_detects_flat_conductance_manifold_and_recovers_conductance_shift() {
        // True conductance is 1.10x nominal -> observed t99 is 1/1.10 = 0.90909x nominal!
        let req = IdentifiabilityRequest {
            observations: vec![
                sample_obs(100.0, 1.0, 0.8, 930.0, 1.0 / 1.10),
                sample_obs(150.0, 1.0, 0.8, 930.0, 1.0 / 1.10),
                sample_obs(100.0, 1.5, 0.8, 2000.0, 1.0 / 1.10),
                sample_obs(200.0, 0.8, 0.7, 4200.0, 1.0 / 1.10),
            ],
            covariance_log_t: None,
            rel_input_sigma: [0.01, 0.02, 0.05, 0.01],
            contrast_vector: Some(vec![1.0, -1.0, 0.0, 0.0]),
        };
        let rep = analyze_four_clock(&req).expect("four clock");
        assert!(rep.flat_conductance_manifold_detected);
        assert!(
            rep.full_basis.numerical_rank < 4,
            "full 4-param basis must be rank-deficient because A*Cd only enters as product"
        );
        // Conductance shift recovered to < 0.1% and post-fit chi2 collapses to ~0!
        assert!(
            (rep.fitted_conductance_multiplier - 1.10).abs() < 1e-3,
            "fitted G mult = {}",
            rep.fitted_conductance_multiplier
        );
        assert!(rep.post_fit_chi2 < 1e-6);
        assert!(rep.whitened_chi2 > 100.0);
        // Since all 4 observations share the same constant scale shift, [1, -1, 0, 0] contrast is ~0!
        assert!(rep.contrast_delta_chi2.unwrap() < 1e-8);
        // GUM uncertainty must be strictly positive for each observation.
        assert!(rep.gum_propagated_t99_sigma_s.iter().all(|&s| s > 0.0));
    }
}
