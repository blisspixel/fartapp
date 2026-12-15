//! Bounded multi-branch root finding (`FindRoot`) and constrained feasible-interval
//! enclosure (`Reduce`) for nonlinear gas-dynamics and bench equations.
//!
//! Never silently chooses one branch when multiple physical solutions exist (such as
//! the subsonic and supersonic branches of the isentropic Mach-area relation).
//! Pure Rust, zero external crates, `#![forbid(unsafe_code)]`.

use crate::acoustics::SourceMorphology;
use crate::blowdown::simulate_accurate;
use crate::diagnostics::compute_physical_milestones;
use fart_domain::blowdown::AccuracyOptions;

/// Classification of a bounded root or constraint problem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RootClassification {
    /// Exactly one verified root in the search domain.
    Unique,
    /// Two or more distinct verified roots (e.g., subsonic and supersonic branches).
    Multiple,
    /// Tangent / double root at an exact boundary threshold (e.g., `Ma = 1` at `A/A* = 1`).
    BoundaryCritical,
    /// No real solution exists in the declared domain.
    Infeasible,
}

impl RootClassification {
    /// Wire-stable classification token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unique => "unique",
            Self::Multiple => "multiple",
            Self::BoundaryCritical => "boundary-critical",
            Self::Infeasible => "infeasible",
        }
    }
}

/// One certified root found by Brent-Dekker refinement.
#[derive(Clone, Debug, PartialEq)]
pub struct CertifiedRoot {
    /// Human-readable branch label (e.g., `"subsonic"`, `"supersonic"`, `"sonic"`).
    pub branch: String,
    /// Root coordinate `x*`.
    pub x: f64,
    /// Certified residual `f(x*)`.
    pub residual: f64,
    /// Final bracket width enclosing `x*`.
    pub bracket_width: f64,
    /// Iterations consumed by Brent-Dekker.
    pub iterations: usize,
}

/// Brent-Dekker root finder on a sign-changing bracket `[a, b]` with `f(a) * f(b) <= 0`.
pub fn brent_dekker<F: Fn(f64) -> f64>(
    f: &F,
    mut a: f64,
    mut b: f64,
    tol: f64,
    max_iter: usize,
) -> Result<(f64, f64, f64, usize), String> {
    if !a.is_finite() || !b.is_finite() || a >= b || !tol.is_finite() || tol < 0.0 || max_iter == 0
    {
        return Err(
            "brent_dekker requires finite bracket a < b, finite tol >= 0, max_iter > 0".to_owned(),
        );
    }
    let mut fa = f(a);
    let mut fb = f(b);
    if !fa.is_finite() || !fb.is_finite() {
        return Err("function returned non-finite value at bracket endpoint".to_owned());
    }
    if fa == 0.0 {
        return Ok((a, 0.0, 0.0, 0));
    }
    if fb == 0.0 {
        return Ok((b, 0.0, 0.0, 0));
    }
    if (fa > 0.0 && fb > 0.0) || (fa < 0.0 && fb < 0.0) {
        return Err("bracket endpoints do not straddle zero".to_owned());
    }

    let mut c = a;
    let mut fc = fa;
    let mut d = b - a;
    let mut e = d;

    for iter in 1..=max_iter {
        if (fb > 0.0 && fc > 0.0) || (fb < 0.0 && fc < 0.0) {
            c = a;
            fc = fa;
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            a = b;
            b = c;
            c = a;
            fa = fb;
            fb = fc;
            fc = fa;
        }
        let tol1 = 2.0 * f64::EPSILON * b.abs() + 0.5 * tol.max(1e-15);
        let xm = 0.5 * (c - b);
        if xm.abs() <= tol1 || fb == 0.0 {
            return Ok((b, fb, (c - b).abs(), iter));
        }
        if e.abs() >= tol1 && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if (a - c).abs() <= f64::EPSILON {
                (2.0 * xm * s, 1.0 - s)
            } else {
                let q0 = fa / fc;
                let r = fb / fc;
                (
                    s * (2.0 * xm * q0 * (q0 - r) - (b - a) * (r - 1.0)),
                    (q0 - 1.0) * (r - 1.0) * (s - 1.0),
                )
            };
            if p > 0.0 {
                q = -q;
            }
            p = p.abs();
            let min1 = 3.0 * xm * q - (tol1 * q).abs();
            let min2 = (e * q).abs();
            if 2.0 * p < min1.min(min2) {
                e = d;
                d = p / q;
            } else {
                d = xm;
                e = d;
            }
        } else {
            d = xm;
            e = d;
        }
        a = b;
        fa = fb;
        if d.abs() > tol1 {
            b += d;
        } else if xm >= 0.0 {
            b += tol1;
        } else {
            b -= tol1;
        }
        fb = f(b);
        if !fb.is_finite() {
            return Err("function returned non-finite value during Brent iteration".to_owned());
        }
    }
    Err("brent_dekker did not converge within max_iter".to_owned())
}

/// Log-area-ratio `ln(A/A*(exp(u), gamma))` evaluated stably for all real `u = ln(Ma)`.
fn ln_isentropic_area_ratio_u(u: f64, gamma: f64) -> f64 {
    let gp1 = gamma + 1.0;
    let gm1 = gamma - 1.0;
    // ln(1 + 0.5*(gamma-1)*exp(2u)): avoid overflow for large u via log-sum-exp trick.
    let two_u = 2.0 * u;
    let log_half_gm1 = (0.5 * gm1).ln();
    let x = log_half_gm1 + two_u;
    let ln_bracket = if x > 36.0 {
        x + (-x).exp().ln_1p()
    } else {
        x.exp().ln_1p()
    };
    -u + (gp1 / (2.0 * gm1)) * ((2.0 / gp1).ln() + ln_bracket)
}

/// Exact isentropic area-Mach relation `A / A*(Ma, gamma)`.
pub fn isentropic_area_ratio(mach: f64, gamma: f64) -> f64 {
    let gp1 = gamma + 1.0;
    let gm1 = gamma - 1.0;
    let term = (2.0 / gp1) * (1.0 + 0.5 * gm1 * mach * mach);
    (1.0 / mach) * term.powf(gp1 / (2.0 * gm1))
}

/// Isentropic static-to-stagnation pressure ratio `P / P0`.
pub fn isentropic_pressure_ratio(mach: f64, gamma: f64) -> f64 {
    (1.0 + 0.5 * (gamma - 1.0) * mach * mach).powf(-gamma / (gamma - 1.0))
}

/// Isentropic static-to-stagnation temperature ratio `T / T0`.
pub fn isentropic_temperature_ratio(mach: f64, gamma: f64) -> f64 {
    1.0 / (1.0 + 0.5 * (gamma - 1.0) * mach * mach)
}

/// One physical branch of the isentropic Mach-area equation.
#[derive(Clone, Debug, PartialEq)]
pub struct MachAreaBranch {
    /// Branch name (`"subsonic"`, `"sonic"`, or `"supersonic"`).
    pub branch: String,
    /// Verified Mach number.
    pub mach: f64,
    /// Static-to-stagnation pressure ratio `P / P0`.
    pub p_over_p0: f64,
    /// Static-to-stagnation temperature ratio `T / T0`.
    pub t_over_t0: f64,
    /// Certified area-ratio residual `A/A*(Ma) - target`.
    pub residual: f64,
    /// Enclosing bracket width.
    pub bracket_width: f64,
    /// Solver iterations.
    pub iterations: usize,
}

/// Complete multi-branch solution of the isentropic Mach-area relation.
#[derive(Clone, Debug, PartialEq)]
pub struct MachAreaSolution {
    /// Requested area ratio `A / A*`.
    pub area_ratio: f64,
    /// Heat-capacity ratio `gamma`.
    pub gamma: f64,
    /// Solution classification (`Multiple`, `BoundaryCritical`, or `Infeasible`).
    pub classification: RootClassification,
    /// All physical branches found (empty if infeasible, 1 at `A/A* == 1`, 2 for `A/A* > 1`).
    pub branches: Vec<MachAreaBranch>,
    /// Explicit physical explanation of branch multiplicity or infeasibility.
    pub explanation: String,
}

/// Solve the isentropic Mach-area relation `A / A* = f(Ma, gamma)` for ALL physical branches.
pub fn solve_mach_area(area_ratio: f64, gamma: f64) -> Result<MachAreaSolution, String> {
    if !area_ratio.is_finite() || !gamma.is_finite() {
        return Err("area_ratio and gamma must be finite".to_owned());
    }
    if !(1.01..=5.0).contains(&gamma) {
        return Err("gamma must be in [1.01, 5.0] for ideal-gas isentropic flow".to_owned());
    }
    if area_ratio <= 0.0 {
        return Err("area_ratio must be > 0".to_owned());
    }
    if area_ratio > 1e8 {
        return Err("area_ratio must be <= 1e8".to_owned());
    }

    if area_ratio < 1.0 - 1e-12 {
        return Ok(MachAreaSolution {
            area_ratio,
            gamma,
            classification: RootClassification::Infeasible,
            branches: Vec::new(),
            explanation: format!(
                "No real isentropic Mach solution exists for A/A* = {area_ratio:.6} < 1: sonic throat area A* is the minimum possible cross-section."
            ),
        });
    }

    if (area_ratio - 1.0).abs() <= 1e-12 {
        return Ok(MachAreaSolution {
            area_ratio,
            gamma,
            classification: RootClassification::BoundaryCritical,
            branches: vec![MachAreaBranch {
                branch: "sonic".to_owned(),
                mach: 1.0,
                p_over_p0: isentropic_pressure_ratio(1.0, gamma),
                t_over_t0: isentropic_temperature_ratio(1.0, gamma),
                residual: isentropic_area_ratio(1.0, gamma) - area_ratio,
                bracket_width: 0.0,
                iterations: 0,
            }],
            explanation: "Exact choking threshold A/A* = 1: subsonic and supersonic branches coalesce at the double root Ma = 1.".to_owned(),
        });
    }

    let ln_target = area_ratio.ln();
    let g_u = |u: f64| ln_isentropic_area_ratio_u(u, gamma) - ln_target;

    // Bracket subsonic branch u in (-inf, 0): as u -> -inf, ln(A/A*) ~ -u -> +inf.
    let mut u_sub_lo = -1.0_f64;
    while g_u(u_sub_lo) <= 0.0 && u_sub_lo > -100.0 {
        u_sub_lo *= 2.0;
    }
    if g_u(u_sub_lo) <= 0.0 {
        return Err("failed to bracket subsonic branch".to_owned());
    }
    let (u_sub, _, w_u_sub, it_sub) = brent_dekker(&g_u, u_sub_lo, 0.0, 1e-14, 128)?;
    let m_sub = u_sub.exp();
    let r_sub = isentropic_area_ratio(m_sub, gamma) - area_ratio;
    let w_sub = m_sub * w_u_sub;

    // Bracket supersonic branch u in (0, +inf): as u -> +inf, ln(A/A*) ~ (2/(gamma-1))*u -> +inf.
    let mut u_sup_hi = 1.0_f64;
    while g_u(u_sup_hi) <= 0.0 && u_sup_hi < 120.0 {
        u_sup_hi *= 2.0;
    }
    if g_u(u_sup_hi) <= 0.0 {
        return Err("failed to bracket supersonic branch".to_owned());
    }
    let (u_sup, _, w_u_sup, it_sup) = brent_dekker(&g_u, 0.0, u_sup_hi, 1e-14, 128)?;
    let m_sup = u_sup.exp();
    let r_sup = isentropic_area_ratio(m_sup, gamma) - area_ratio;
    let w_sup = m_sup * w_u_sup;

    Ok(MachAreaSolution {
        area_ratio,
        gamma,
        classification: RootClassification::Multiple,
        branches: vec![
            MachAreaBranch {
                branch: "subsonic".to_owned(),
                mach: m_sub,
                p_over_p0: isentropic_pressure_ratio(m_sub, gamma),
                t_over_t0: isentropic_temperature_ratio(m_sub, gamma),
                residual: r_sub,
                bracket_width: w_sub,
                iterations: it_sub,
            },
            MachAreaBranch {
                branch: "supersonic".to_owned(),
                mach: m_sup,
                p_over_p0: isentropic_pressure_ratio(m_sup, gamma),
                t_over_t0: isentropic_temperature_ratio(m_sup, gamma),
                residual: r_sup,
                bracket_width: w_sup,
                iterations: it_sup,
            },
        ],
        explanation: format!(
            "Two distinct physical branches satisfy A/A* = {area_ratio:.6} (gamma = {gamma:.3}): subsonic Ma = {m_sub:.6} and supersonic Ma = {m_sup:.6}. Back-pressure boundary conditions determine which branch occurs; neither is chosen silently."
        ),
    })
}

/// Unknown parameter selector for bounded `t99` feasible-interval enclosure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BenchUnknown {
    /// Reservoir volume in mL.
    VolumeMl,
    /// Orifice area in mm^2.
    AreaMm2,
    /// Discharge coefficient `Cd`.
    Cd,
    /// Initial gauge overpressure in Pa.
    OverpressurePa,
}

impl BenchUnknown {
    /// Parse stable token.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "volume" | "volume_ml" => Some(Self::VolumeMl),
            "area" | "area_mm2" => Some(Self::AreaMm2),
            "cd" => Some(Self::Cd),
            "pressure" | "overpressure_pa" => Some(Self::OverpressurePa),
            _ => None,
        }
    }

    /// Stable token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VolumeMl => "volume_ml",
            Self::AreaMm2 => "area_mm2",
            Self::Cd => "cd",
            Self::OverpressurePa => "overpressure_pa",
        }
    }

    /// Unit of this parameter.
    pub const fn unit(self) -> &'static str {
        match self {
            Self::VolumeMl => "mL",
            Self::AreaMm2 => "mm2",
            Self::Cd => "1",
            Self::OverpressurePa => "Pa_g",
        }
    }
}

/// Feasible interval `[x_min, x_max]` solving `t99(x) in [target - half_width, target + half_width]`
/// over a bounded parameter domain (`Reduce` / rounded-reading enclosure).
#[derive(Clone, Debug, PartialEq)]
pub struct FeasibleIntervalResult {
    /// Unknown parameter solved.
    pub unknown: BenchUnknown,
    /// Target `t99` in seconds.
    pub target_t99_s: f64,
    /// Measurement half-width `delta_t` in seconds (`>= 0`).
    pub half_width_s: f64,
    /// Search domain `[domain_lo, domain_hi]`.
    pub domain: [f64; 2],
    /// Classification (`Unique`, `BoundaryCritical`, `Infeasible`).
    pub classification: RootClassification,
    /// Point solution at `target_t99_s`, if within domain.
    pub nominal_x: Option<f64>,
    /// Feasible interval `[x_min, x_max]` matching `[target - half_width, target + half_width]`.
    pub feasible_interval: Option<[f64; 2]>,
    /// Whether the interval clipped against the lower or upper domain bound.
    pub clipped_lower: bool,
    /// Whether the interval clipped against the upper domain bound.
    pub clipped_upper: bool,
    /// Observable `t99` at `[domain_lo, domain_hi]`.
    pub domain_t99_range_s: [f64; 2],
    /// Explanation of monotonicity, feasibility, or clipping.
    pub explanation: String,
}

/// Evaluate exact `t99` (seconds) for the bench rigid-isothermal Earth-air model.
pub fn eval_bench_t99_s(
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
) -> Result<f64, String> {
    let morph = SourceMorphology {
        reservoir_volume_m3: volume_ml * 1e-6,
        aperture_area_m2: area_mm2 * 1e-6,
        discharge_coefficient: cd,
        overpressure_pa,
        ..SourceMorphology::reference_pfft()
    };
    let cfg = morph.to_blowdown_config()?;
    let acc = AccuracyOptions::new(1e-9, 0.0, 40_000).map_err(|e| e.reason().to_owned())?;
    let (res, ev) = simulate_accurate(&cfg, acc).map_err(|e| format!("blowdown failed: {e}"))?;
    if !ev.discharge_complete {
        return Err("blowdown did not complete equalization".to_owned());
    }
    compute_physical_milestones(&cfg, &res.samples)
        .and_then(|ms| ms.t_99_s)
        .ok_or_else(|| "could not extract t99 milestone".to_owned())
}

/// Compute the exact feasible interval for one bench parameter given a rounded/uncertain
/// `t99` reading `target_t99_s +/- half_width_s` on `[domain_lo, domain_hi]`.
pub fn solve_feasible_interval_t99(
    target_t99_s: f64,
    half_width_s: f64,
    unknown: BenchUnknown,
    fixed: [f64; 4],
    domain_lo: f64,
    domain_hi: f64,
) -> Result<FeasibleIntervalResult, String> {
    if !target_t99_s.is_finite()
        || target_t99_s <= 0.0
        || target_t99_s > 600.0
        || !half_width_s.is_finite()
        || half_width_s < 0.0
        || !domain_lo.is_finite()
        || !domain_hi.is_finite()
        || domain_lo <= 0.0
        || domain_lo >= domain_hi
    {
        return Err(
            "target_t99_s in (0, 600], half_width_s >= 0, and 0 < domain_lo < domain_hi are required"
                .to_owned(),
        );
    }
    let physical_bounds: [(f64, f64); 4] =
        [(10.0, 2000.0), (0.05, 50.0), (0.10, 1.0), (50.0, 50_000.0)];
    let unknown_idx = match unknown {
        BenchUnknown::VolumeMl => 0,
        BenchUnknown::AreaMm2 => 1,
        BenchUnknown::Cd => 2,
        BenchUnknown::OverpressurePa => 3,
    };
    for (i, &(lo, hi)) in physical_bounds.iter().enumerate() {
        if i != unknown_idx && (!fixed[i].is_finite() || fixed[i] < lo || fixed[i] > hi) {
            return Err(format!(
                "fixed parameter [{i}] outside physical bounds [{lo}, {hi}]"
            ));
        }
    }
    let (p_lo, p_hi) = physical_bounds[unknown_idx];
    if domain_lo < p_lo || domain_hi > p_hi {
        return Err(format!(
            "search domain [{domain_lo}, {domain_hi}] exceeds physical bounds [{p_lo}, {p_hi}] for {}",
            unknown.as_str()
        ));
    }
    let eval_at = |x: f64| -> Result<f64, String> {
        let mut p = fixed;
        match unknown {
            BenchUnknown::VolumeMl => p[0] = x,
            BenchUnknown::AreaMm2 => p[1] = x,
            BenchUnknown::Cd => p[2] = x,
            BenchUnknown::OverpressurePa => p[3] = x,
        }
        eval_bench_t99_s(p[0], p[1], p[2], p[3])
    };

    let t_lo_dom = eval_at(domain_lo)?;
    let t_hi_dom = eval_at(domain_hi)?;
    let increasing = t_hi_dom > t_lo_dom;
    let t_min = t_lo_dom.min(t_hi_dom);
    let t_max = t_lo_dom.max(t_hi_dom);

    let req_lo = (target_t99_s - half_width_s).max(0.0);
    let req_hi = target_t99_s + half_width_s;

    if req_hi < t_min || req_lo > t_max {
        return Ok(FeasibleIntervalResult {
            unknown,
            target_t99_s,
            half_width_s,
            domain: [domain_lo, domain_hi],
            classification: RootClassification::Infeasible,
            nominal_x: None,
            feasible_interval: None,
            clipped_lower: false,
            clipped_upper: false,
            domain_t99_range_s: [t_min, t_max],
            explanation: format!(
                "Requested t99 interval [{:.4}, {:.4}] ms lies outside the monotone domain range [{:.4}, {:.4}] ms for {} in [{domain_lo}, {domain_hi}] {}.",
                req_lo * 1e3,
                req_hi * 1e3,
                t_min * 1e3,
                t_max * 1e3,
                unknown.as_str(),
                unknown.unit()
            ),
        });
    }

    let solve_target = |t_val: f64| -> Result<Option<f64>, String> {
        if t_val < t_min || t_val > t_max {
            return Ok(None);
        }
        let f = |x: f64| match eval_at(x) {
            Ok(v) => v - t_val,
            Err(_) => f64::NAN,
        };
        let (x, _, _, _) = brent_dekker(&f, domain_lo, domain_hi, 1e-11 * domain_hi.max(1.0), 96)?;
        Ok(Some(x))
    };

    let nominal_x = solve_target(target_t99_s)?;
    let (x_a, clip_a) = match solve_target(req_lo)? {
        Some(x) => (x, false),
        None => (if increasing { domain_lo } else { domain_hi }, true),
    };
    let (x_b, clip_b) = match solve_target(req_hi)? {
        Some(x) => (x, false),
        None => (if increasing { domain_hi } else { domain_lo }, true),
    };
    let (x_min, x_max, clipped_lower, clipped_upper) = if increasing {
        (x_a, x_b, clip_a, clip_b)
    } else {
        (x_b, x_a, clip_b, clip_a)
    };

    let classification = if clipped_lower || clipped_upper {
        RootClassification::BoundaryCritical
    } else {
        RootClassification::Unique
    };
    let mono_dir = if increasing {
        "increasing"
    } else {
        "decreasing"
    };
    let explanation = format!(
        "t99 is strictly {mono_dir} with {} on [{domain_lo}, {domain_hi}] {}; feasible interval [{x_min:.6}, {x_max:.6}] {} (clipped_lower={clipped_lower}, clipped_upper={clipped_upper}).",
        unknown.as_str(),
        unknown.unit(),
        unknown.unit()
    );

    Ok(FeasibleIntervalResult {
        unknown,
        target_t99_s,
        half_width_s,
        domain: [domain_lo, domain_hi],
        classification,
        nominal_x,
        feasible_interval: Some([x_min, x_max]),
        clipped_lower,
        clipped_upper,
        domain_t99_range_s: [t_min, t_max],
        explanation,
    })
}
