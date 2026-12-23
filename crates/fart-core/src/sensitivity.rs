//! Global variance-based Sobol sensitivity indices (Saltelli first-order `S_i`,
//! Jansen total-order `S_Ti`), deterministic XOR-scrambled Sobol sequences
//! (Joe-Kuo primitive polynomials + `Philox4x32`), seeded bootstrap 95%
//! confidence intervals, and Kucherenko-Song derivative-based screening (`#102`).
//!
//! References:
//! - Saltelli et al. (2010), Computer Physics Communications,
//!   doi:10.1016/j.cpc.2009.09.018.
//! - Kucherenko & Song (2016), arXiv:1605.07830.
//! - MODEL_REVIEW.md identifiability invariant: `Cd` and `A` enter isothermal
//!   and choked discharge solely as the product `Cd * A`, so pressure traces
//!   cannot separate them.

use std::f64::consts::PI;

use crate::mixture::{FlatusMixtureSpec, evaluate_flatus_mixture};
use crate::prng::{Philox4x32, Seed256};
use crate::valve_fsi::{ValveFsiConfig, analyze_hopf_onset, simulate_valve_fsi};

/// Target observable supported by the built-in global Sobol analyzer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SobolObservable {
    /// Additive log isothermal discharge clock `ln(t) = ln(V) - ln(Cd) - ln(A) - 0.5*ln(T) + c`.
    ClockLog,
    /// Nonlinear physical isothermal discharge clock `t = c * V / (Cd * A * sqrt(R * T))` (positive interactions).
    Clock,
    /// Coupled two-mass valve Hopf onset pressure `p_th` (Pa).
    OnsetPressure,
    /// Coupled two-mass valve peak SPL estimate (dB SPL at 1 m).
    PeakSpl,
    /// Multi-component flatus mixture sound speed `a` (m/s).
    FlatusSoundSpeed,
}

impl SobolObservable {
    /// Parse stable wire name.
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "clock-log" | "clock_log" | "ln-clock" => Ok(Self::ClockLog),
            "clock" | "t99" | "discharge-clock" => Ok(Self::Clock),
            "onset" | "onset-pressure" | "hopf" => Ok(Self::OnsetPressure),
            "spl" | "peak-spl" => Ok(Self::PeakSpl),
            "flatus-sound-speed" | "sound-speed" | "mixture" => Ok(Self::FlatusSoundSpeed),
            other => Err(format!(
                "unknown Sobol observable '{other}'; expected clock-log, clock, onset, spl, or flatus-sound-speed"
            )),
        }
    }

    /// Stable wire identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ClockLog => "clock-log",
            Self::Clock => "clock",
            Self::OnsetPressure => "onset",
            Self::PeakSpl => "spl",
            Self::FlatusSoundSpeed => "flatus-sound-speed",
        }
    }

    /// Physical unit of the output observable.
    pub const fn unit(self) -> &'static str {
        match self {
            Self::ClockLog => "ln(s)",
            Self::Clock => "s",
            Self::OnsetPressure => "Pa",
            Self::PeakSpl => "dB_SPL",
            Self::FlatusSoundSpeed => "m/s",
        }
    }
}

/// Marginal distribution for one uncertain input parameter.
#[derive(Clone, Debug, PartialEq)]
pub enum InputMarginal {
    /// Uniform over `[low, high]`.
    Uniform {
        /// Lower bound.
        low: f64,
        /// Upper bound.
        high: f64,
    },
    /// Lognormal `exp(ln(median) + sigma_ln * Z)`.
    LogNormal {
        /// Median value (`> 0`).
        median: f64,
        /// Standard deviation in natural-log space (`> 0`).
        log_sigma: f64,
    },
}

impl InputMarginal {
    /// Inverse CDF mapping `u in (0, 1)` onto physical parameter value.
    pub fn transform(&self, u: f64) -> f64 {
        let u_c = u.clamp(1.0e-12, 1.0 - 1.0e-12);
        match *self {
            Self::Uniform { low, high } => low + u_c * (high - low),
            Self::LogNormal { median, log_sigma } => median * (log_sigma * inv_norm_cdf(u_c)).exp(),
        }
    }
}

/// Named parameter input for global sensitivity analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct SensitivityInput {
    /// Parameter wire name.
    pub name: String,
    /// Marginal distribution specification.
    pub distribution: InputMarginal,
}

/// Acklam's rational approximation to the inverse standard normal CDF `Phi^-1(p)`.
fn inv_norm_cdf(p: f64) -> f64 {
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239e0,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838e0,
        -2.549_732_539_343_734e0,
        4.374_664_141_464_968e0,
        2.938_163_982_698_783e0,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996e0,
        3.754_408_661_907_416e0,
    ];
    let p_low = 0.02425;
    let p_high = 1.0 - p_low;
    if p < p_low {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= p_high {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    }
}

/// Deterministic scrambled Sobol point generator up to 12 dimensions using primitive polynomials over GF(2).
struct ScrambledSobol {
    dim: usize,
    dir: Vec<[u32; 32]>,
    masks: Vec<u32>,
}

impl ScrambledSobol {
    fn new(dim: usize, seed: u64) -> Result<Self, String> {
        if dim == 0 || dim > 12 {
            return Err(format!("Sobol dimension must be in 1..=12, got {dim}"));
        }
        // Primitive polynomials & direction numbers (s, a, initial m_i) for dims 2..=12
        const TABLE: [(usize, u32, &[u32]); 11] = [
            (1, 0, &[1]),
            (2, 1, &[1, 3]),
            (3, 1, &[1, 3, 1]),
            (3, 2, &[1, 1, 1]),
            (4, 1, &[1, 1, 3, 3]),
            (4, 4, &[1, 3, 5, 13]),
            (5, 2, &[1, 1, 5, 5, 17]),
            (5, 4, &[1, 1, 5, 5, 5]),
            (5, 7, &[1, 1, 7, 11, 19]),
            (5, 11, &[1, 1, 5, 1, 1]),
            (5, 13, &[1, 3, 5, 9, 27]),
        ];

        let mut dir = Vec::with_capacity(dim);
        // Dim 1: Van der Corput
        let mut d0 = [0_u32; 32];
        for (j, slot) in d0.iter_mut().enumerate() {
            *slot = 1_u32 << (31 - j);
        }
        dir.push(d0);

        for k in 1..dim {
            let (s, a, m_init) = TABLE[k - 1];
            let mut v = [0_u32; 32];
            for j in 0..s {
                v[j] = m_init[j] << (31 - j);
            }
            for j in s..32 {
                let mut nxt = v[j - s] ^ (v[j - s] >> s);
                for l in 1..s {
                    if ((a >> (s - 1 - l)) & 1) == 1 {
                        nxt ^= v[j - l];
                    }
                }
                v[j] = nxt;
            }
            dir.push(v);
        }

        let rng = Philox4x32::from_seed_and_tag(Seed256::from_u64(seed), "fart.sobol.scramble/v1");
        let mut masks = Vec::with_capacity(dim);
        for d in 0..dim {
            let blk = rng.block(d as u64);
            masks.push(blk[0]);
        }
        Ok(Self { dim, dir, masks })
    }

    fn point(&self, index_1based: usize) -> Vec<f64> {
        let mut out = Vec::with_capacity(self.dim);
        for d in 0..self.dim {
            let mut x = 0_u32;
            let mut idx = index_1based;
            let mut bit = 0;
            while idx > 0 && bit < 32 {
                if (idx & 1) == 1 {
                    x ^= self.dir[d][bit];
                }
                idx >>= 1;
                bit += 1;
            }
            let scrambled = x ^ self.masks[d];
            // Center bin avoiding exact 0.0 and 1.0 endpoints
            out.push((f64::from(scrambled) + 0.5) / 4_294_967_296.0);
        }
        out
    }
}

/// First-order, total-order, bootstrap 95% confidence interval, and Kucherenko-Song screening per input.
#[derive(Clone, Debug, PartialEq)]
pub struct SobolIndexEntry {
    /// Input parameter name.
    pub parameter: String,
    /// First-order Saltelli sensitivity index `S_i`.
    pub first_order_s: f64,
    /// Bootstrap 95% confidence interval `[low, high]` for `S_i`.
    pub first_order_ci_95: (f64, f64),
    /// Total-order Jansen sensitivity index `S_{T_i}`.
    pub total_order_st: f64,
    /// Bootstrap 95% confidence interval `[low, high]` for `S_{T_i}`.
    pub total_order_ci_95: (f64, f64),
    /// Interaction strength `S_{T_i} - S_i`.
    pub interaction_st_minus_s: f64,
    /// Kucherenko-Song unit-cube derivative measure `nu_i = E[(df / du_i)^2]`.
    pub dgsm_nu: f64,
    /// Kucherenko-Song uniform-space total-order bound ratio `nu_i / (pi^2 * V(Y))`.
    pub dgsm_upper_bound: f64,
}

/// Complete Sobol global sensitivity report.
#[derive(Clone, Debug, PartialEq)]
pub struct SobolReport {
    /// Observable identifier.
    pub observable: String,
    /// Output unit.
    pub unit: String,
    /// Base Sobol sample count `N` (`N*(k+2)` total Saltelli evaluations).
    pub base_samples_n: usize,
    /// Total model evaluations executed.
    pub total_evaluations: usize,
    /// Deterministic PRNG seed controlling Sobol scrambling and bootstrap resampling.
    pub seed: u64,
    /// Sample mean of `Y` across pooled `A` and `B`.
    pub mean: f64,
    /// Sample variance `V(Y)` across pooled `A` and `B`.
    pub variance: f64,
    /// Sum of first-order indices `sum(S_i)`.
    pub sum_first_order: f64,
    /// Sum of total-order indices `sum(S_{T_i})`.
    pub sum_total_order: f64,
    /// Per-parameter Saltelli/Jansen/DGSM sensitivity table.
    pub indices: Vec<SobolIndexEntry>,
    /// Structural identifiability warning noting parameters entering only via products/ratios.
    pub identifiability_note: String,
}

/// Run seeded Saltelli/Jansen Sobol global sensitivity analysis plus bootstrap 95% CIs
/// and Kucherenko-Song derivative screening on any arbitrary `k <= 6` vector function.
pub fn compute_sobol_sensitivity<F>(
    observable_name: &str,
    unit: &str,
    inputs: &[SensitivityInput],
    base_samples_n: usize,
    seed: u64,
    identifiability_note: &str,
    model: F,
) -> Result<SobolReport, String>
where
    F: Fn(&[f64]) -> Result<f64, String>,
{
    let k = inputs.len();
    if k == 0 || k > 6 {
        return Err(format!(
            "Sobol analyzer supports 1..=6 inputs cleanly, got {k}"
        ));
    }
    if base_samples_n < 16 {
        return Err("base_samples_n must be >= 16".to_owned());
    }
    let sobol = ScrambledSobol::new(2 * k, seed)?;
    let n = base_samples_n;

    let mut u_a = Vec::with_capacity(n);
    let mut u_b = Vec::with_capacity(n);
    for j in 1..=n {
        let row = sobol.point(j);
        u_a.push(row[..k].to_vec());
        u_b.push(row[k..].to_vec());
    }

    let map_row = |u: &[f64]| -> Vec<f64> {
        u.iter()
            .zip(inputs.iter())
            .map(|(&uj, spec)| spec.distribution.transform(uj))
            .collect()
    };

    let mut y_a = Vec::with_capacity(n);
    let mut y_b = Vec::with_capacity(n);
    for j in 0..n {
        y_a.push(model(&map_row(&u_a[j]))?);
        y_b.push(model(&map_row(&u_b[j]))?);
    }

    let mut y_ab = vec![Vec::with_capacity(n); k];
    for i in 0..k {
        for j in 0..n {
            let mut u_mix = u_a[j].clone();
            u_mix[i] = u_b[j][i];
            y_ab[i].push(model(&map_row(&u_mix))?);
        }
    }

    // Pooled mean & variance over A and B
    let pooled: Vec<f64> = y_a.iter().chain(y_b.iter()).copied().collect();
    let mean = pooled.iter().sum::<f64>() / pooled.len() as f64;
    let variance =
        pooled.iter().map(|y| (y - mean).powi(2)).sum::<f64>() / (pooled.len() - 1).max(1) as f64;
    let denom_v = variance.max(1.0e-30);

    let est_pair = |idxs: &[usize]| -> (Vec<f64>, Vec<f64>) {
        let m = idxs.len() as f64;
        let m_y: f64 = idxs.iter().map(|&j| y_a[j] + y_b[j]).sum::<f64>() / (2.0 * m);
        let v_y = (idxs
            .iter()
            .map(|&j| (y_a[j] - m_y).powi(2) + (y_b[j] - m_y).powi(2))
            .sum::<f64>()
            / (2.0 * m - 1.0).max(1.0))
        .max(1.0e-30);
        let mut s = Vec::with_capacity(k);
        let mut st = Vec::with_capacity(k);
        for y_row in y_ab.iter().take(k) {
            let v_i = idxs
                .iter()
                .map(|&j| y_b[j] * (y_row[j] - y_a[j]))
                .sum::<f64>()
                / m;
            let vt_i = idxs
                .iter()
                .map(|&j| (y_a[j] - y_row[j]).powi(2))
                .sum::<f64>()
                / (2.0 * m);
            s.push((v_i / v_y).clamp(-0.2, 1.2));
            st.push((vt_i / v_y).clamp(0.0, 1.5));
        }
        (s, st)
    };

    let all_idx: Vec<usize> = (0..n).collect();
    let (s_point, st_point) = est_pair(&all_idx);

    // Deterministic seeded bootstrap 95% confidence intervals
    let n_boot = 200_usize;
    let boot_rng =
        Philox4x32::from_seed_and_tag(Seed256::from_u64(seed), "fart.sobol.bootstrap/v1");
    let mut ctr = 0_u64;
    let mut s_boots = vec![Vec::with_capacity(n_boot); k];
    let mut st_boots = vec![Vec::with_capacity(n_boot); k];
    let mut draw_idx = vec![0_usize; n];
    for _ in 0..n_boot {
        for slot in &mut draw_idx {
            *slot = boot_rng.index(ctr, n);
            ctr = ctr.wrapping_add(1);
        }
        let (sb, stb) = est_pair(&draw_idx);
        for i in 0..k {
            s_boots[i].push(sb[i]);
            st_boots[i].push(stb[i]);
        }
    }

    // Kucherenko-Song derivative-based global sensitivity screening E[(df/du_i)^2]
    let n_dgsm = n.min(64);
    let h_fd = 1.0e-4;
    let mut dgsm_nu = vec![0.0_f64; k];
    for row in u_a.iter().take(n_dgsm) {
        for (i, slot) in dgsm_nu.iter_mut().enumerate() {
            let mut up = row.clone();
            let mut um = row.clone();
            let lo = (row[i] - h_fd).max(1.0e-6);
            let hi = (row[i] + h_fd).min(1.0 - 1.0e-6);
            up[i] = hi;
            um[i] = lo;
            let fp = model(&map_row(&up))?;
            let fm = model(&map_row(&um))?;
            let df = (fp - fm) / (hi - lo).max(1.0e-12);
            *slot += df * df;
        }
    }
    for val in &mut dgsm_nu {
        *val /= n_dgsm.max(1) as f64;
    }

    let quantile = |vals: &mut [f64], q: f64| -> f64 {
        vals.sort_by(|a, b| a.total_cmp(b));
        let pos = ((vals.len() - 1) as f64 * q).round() as usize;
        vals[pos.min(vals.len() - 1)]
    };

    let mut indices = Vec::with_capacity(k);
    for i in 0..k {
        let s_lo = quantile(&mut s_boots[i], 0.025);
        let s_hi = quantile(&mut s_boots[i], 0.975);
        let st_lo = quantile(&mut st_boots[i], 0.025);
        let st_hi = quantile(&mut st_boots[i], 0.975);
        indices.push(SobolIndexEntry {
            parameter: inputs[i].name.clone(),
            first_order_s: s_point[i],
            first_order_ci_95: (s_lo.min(s_hi), s_lo.max(s_hi)),
            total_order_st: st_point[i],
            total_order_ci_95: (st_lo.min(st_hi), st_lo.max(st_hi)),
            interaction_st_minus_s: st_point[i] - s_point[i],
            dgsm_nu: dgsm_nu[i],
            dgsm_upper_bound: dgsm_nu[i] / (PI * PI * denom_v),
        });
    }

    let sum_first_order: f64 = indices.iter().map(|e| e.first_order_s).sum();
    let sum_total_order: f64 = indices.iter().map(|e| e.total_order_st).sum();

    Ok(SobolReport {
        observable: observable_name.to_owned(),
        unit: unit.to_owned(),
        base_samples_n: n,
        total_evaluations: n * (k + 2),
        seed,
        mean,
        variance,
        sum_first_order,
        sum_total_order,
        indices,
        identifiability_note: identifiability_note.to_owned(),
    })
}

/// Evaluate global Sobol sensitivity on one of the curated physical observables (`#102`).
pub fn analyze_builtin_sobol(
    observable: SobolObservable,
    base_samples_n: usize,
    seed: u64,
) -> Result<SobolReport, String> {
    match observable {
        SobolObservable::ClockLog | SobolObservable::Clock => {
            // Exact isothermal discharge benchmark from #102 section 2:
            // s_V = 0.2, s_Cd = 0.15, s_A = 0.3, s_T = 0.01 => exact ln-t S_i = 0.262, 0.148, 0.590, 0.0002
            let inputs = vec![
                SensitivityInput {
                    name: "volume_m3".to_owned(),
                    distribution: InputMarginal::LogNormal {
                        median: 1.0e-4,
                        log_sigma: 0.20,
                    },
                },
                SensitivityInput {
                    name: "cd".to_owned(),
                    distribution: InputMarginal::LogNormal {
                        median: 0.80,
                        log_sigma: 0.15,
                    },
                },
                SensitivityInput {
                    name: "area_m2".to_owned(),
                    distribution: InputMarginal::LogNormal {
                        median: 1.0e-6,
                        log_sigma: 0.30,
                    },
                },
                SensitivityInput {
                    name: "temperature_k".to_owned(),
                    distribution: InputMarginal::LogNormal {
                        median: 293.15,
                        log_sigma: 0.01,
                    },
                },
            ];
            let r_air = 287.05_f64;
            let geom_prefactor = 12.0_f64; // dimensionless pressure-ratio factor for fixed (P0/Pb)
            let take_log = observable == SobolObservable::ClockLog;
            compute_sobol_sensitivity(
                observable.as_str(),
                observable.unit(),
                &inputs,
                base_samples_n,
                seed,
                "Cd and A appear exclusively as the product Cd*A; individual pressure traces cannot separate Cd from A.",
                move |x| {
                    let t = geom_prefactor * x[0] / (x[1] * x[2] * (r_air * x[3]).sqrt());
                    Ok(if take_log { t.ln() } else { t })
                },
            )
        }
        SobolObservable::OnsetPressure => {
            let inputs = vec![
                SensitivityInput {
                    name: "stiffness_k1_n_m".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 12.0,
                        high: 36.0,
                    },
                },
                SensitivityInput {
                    name: "damping_ratio".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 0.02,
                        high: 0.08,
                    },
                },
                SensitivityInput {
                    name: "rest_gap_m".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 1.8e-4,
                        high: 4.5e-4,
                    },
                },
                SensitivityInput {
                    name: "pressure_area_m2".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 2.0e-5,
                        high: 4.5e-5,
                    },
                },
            ];
            compute_sobol_sensitivity(
                observable.as_str(),
                observable.unit(),
                &inputs,
                base_samples_n,
                seed,
                "Modal frequency ratios identify k/mu rather than stiffness and mass independently.",
                move |x| {
                    let mut cfg = ValveFsiConfig::chan_titze_mucosa_validation();
                    cfg.stiffness_k1_n_m = x[0];
                    cfg.stiffness_k2_n_m = x[0] * (8.0 / 9.0);
                    cfg.coupling_stiffness_n_m = x[0] * (7.0 / 18.0);
                    cfg.damping_ratio = x[1];
                    cfg.rest_gap_m = x[2];
                    cfg.resting_area_m2 = cfg.slit_length_m * x[2];
                    cfg.pressure_area_m2 = x[3];
                    let (p_th, _, _, _) = analyze_hopf_onset(&cfg)?;
                    Ok(p_th.unwrap_or(25_000.0))
                },
            )
        }
        SobolObservable::PeakSpl => {
            let inputs = vec![
                SensitivityInput {
                    name: "overpressure_pa".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 350.0,
                        high: 2_000.0,
                    },
                },
                SensitivityInput {
                    name: "rest_gap_m".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 1.2e-4,
                        high: 3.5e-4,
                    },
                },
                SensitivityInput {
                    name: "stiffness_k1_n_m".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 35.0,
                        high: 120.0,
                    },
                },
                SensitivityInput {
                    name: "damping_ratio".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 0.02,
                        high: 0.12,
                    },
                },
            ];
            compute_sobol_sensitivity(
                observable.as_str(),
                observable.unit(),
                &inputs,
                base_samples_n,
                seed,
                "Monopole radiation scales with time derivative of volume flux Cd*A(t)*U(t) at 1 m observer distance.",
                move |x| {
                    let mut cfg = ValveFsiConfig::reference_default();
                    cfg.overpressure_pa = x[0];
                    cfg.rest_gap_m = x[1];
                    cfg.resting_area_m2 = cfg.slit_length_m * x[1];
                    cfg.stiffness_k1_n_m = x[2];
                    cfg.stiffness_k2_n_m = x[2] * (8.0 / 9.0);
                    cfg.coupling_stiffness_n_m = x[2] * (7.0 / 18.0);
                    cfg.damping_ratio = x[3];
                    let res = simulate_valve_fsi(&cfg, 0.04, 8_000, [1.0e-5, 0.0, 5.0e-6, 0.0])?;
                    // Estimate acoustic RMS dB SPL at 1 m from volumetric flow rate derivative
                    let mut q_sq = 0.0;
                    let dt = 0.04 / res.samples.len().saturating_sub(1).max(1) as f64;
                    let rho = 1.2041_f64;
                    for w in res.samples.windows(2) {
                        let dq = (w[1].volumetric_flow_m3_s - w[0].volumetric_flow_m3_s) / dt;
                        let p_mono = rho * dq / (4.0 * PI);
                        q_sq += p_mono * p_mono;
                    }
                    let rms = (q_sq / res.samples.len().max(1) as f64).sqrt().max(20.0e-6);
                    Ok(20.0 * (rms / 20.0e-6).log10())
                },
            )
        }
        SobolObservable::FlatusSoundSpeed => {
            let inputs = vec![
                SensitivityInput {
                    name: "h2_weight".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 0.05,
                        high: 0.65,
                    },
                },
                SensitivityInput {
                    name: "co2_weight".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 0.05,
                        high: 0.35,
                    },
                },
                SensitivityInput {
                    name: "ch4_weight".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 0.0,
                        high: 0.25,
                    },
                },
                SensitivityInput {
                    name: "temperature_k".to_owned(),
                    distribution: InputMarginal::Uniform {
                        low: 308.15,
                        high: 312.15,
                    },
                },
            ];
            compute_sobol_sensitivity(
                observable.as_str(),
                observable.unit(),
                &inputs,
                base_samples_n,
                seed,
                "Bulk mole fractions normalize to 1; H2 dominates M_bar and frozen sound speed.",
                move |x| {
                    let mut spec = FlatusMixtureSpec::tomlin_teaching_default();
                    spec.h2_mole_fraction = x[0];
                    spec.co2_mole_fraction = x[1];
                    spec.ch4_mole_fraction = x[2];
                    spec.n2_mole_fraction = 0.25;
                    spec.o2_mole_fraction = 0.02;
                    spec.temperature_k = x[3];
                    Ok(evaluate_flatus_mixture(&spec)?.sound_speed_m_s)
                },
            )
        }
    }
}
