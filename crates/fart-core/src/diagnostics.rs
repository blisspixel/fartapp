//! Independent physics verification checks, Hurwitz zeta legacy clock error
//! law, physical discharge duration milestones (`t_0.90`, `t_0.99`, `t_0.999`),
//! flow-regime dimensionless numbers, and closure/`Cd` uncertainty brackets.

use fart_domain::Closure;
use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig, StopReason};
use fart_domain::restriction::DischargeCoefficient;

use crate::blowdown::{BlowdownResult, BlowdownSample, simulate_accurate};
use crate::restriction::Regime;
use crate::summarize;

/// Evaluate the Hurwitz zeta function `zeta(1/2, a)` for `a > 0` via the
/// Euler-Maclaurin expansion shifted by `N = 24` terms (accurate to ~1e-13).
pub fn hurwitz_zeta_half(a: f64) -> f64 {
    if !a.is_finite() || a <= 0.0 {
        return f64::NAN;
    }
    const SHIFT: usize = 24;
    let mut sum = 0.0;
    for k in 0..SHIFT {
        sum += (a + k as f64).powf(-0.5);
    }
    let x = a + SHIFT as f64;
    let inv_sqrt_x = x.sqrt().recip();
    let inv_x2 = (x * x).recip();
    let t0 = -2.0 * x.sqrt();
    let t1 = 0.5 * inv_sqrt_x;
    let t2 = (1.0 / 24.0) * inv_sqrt_x / x;
    let t3 = -(1.0 / 384.0) * inv_sqrt_x / (x * x * x);
    let t4 = (1.0 / 1024.0) * inv_sqrt_x / (x * x * x * x * x);
    let t5 = -(143.0 / 163_840.0) * inv_sqrt_x * inv_x2 * inv_x2 * inv_x2 / x;
    sum + t0 + t1 + t2 + t3 + t4 + t5
}

/// Navot / Lyness-Ninham endpoint singularity function
/// `g(theta) = zeta(1/2, theta + 1) + sqrt(theta)` for `theta in [0, 1)`.
pub fn hurwitz_g(theta: f64) -> f64 {
    let t = theta.rem_euclid(1.0);
    hurwitz_zeta_half(t + 1.0) + t.sqrt()
}

/// Richardson extrapolation in `sqrt(h)` for two aligned-grid legacy runs
/// whose step fractions differ by a factor of 4 (`t_e = 2*t(h/4) - t(h)`).
pub fn richardson_sqrt_extrapolate(t_coarse: f64, t_fine_quarter: f64) -> f64 {
    2.0 * t_fine_quarter - t_coarse
}

/// Analytical prediction of the legacy left-endpoint blowdown clock error near
/// equalization via the Hurwitz zeta law.
#[derive(Debug, Clone, PartialEq)]
pub struct LegacyClockDiagnostic {
    /// Grid offset `theta = frac(ln(xe) / ln(1 - f))` in `[0, 1)`.
    pub theta: f64,
    /// `g(theta) = zeta(1/2, theta + 1) + sqrt(theta)`.
    pub g_theta: f64,
    /// Near-equalization mass step width `h = f * m_e` (kg).
    pub endpoint_mass_step_kg: f64,
    /// Near-equalization flow prefactor `c` in `q ≈ c * sqrt(m - m_e)`.
    pub flow_prefactor_c: f64,
    /// Predicted absolute clock error `t_L - t_e ≈ (sqrt(h)/c) * g(theta)` (s).
    pub predicted_error_s: f64,
    /// Predicted relative clock error `(t_L - t_e) / t_e`.
    pub predicted_relative_error: f64,
    /// Amplification ratio `xe / (1 - xe)` showing sensitivity at small overpressure.
    pub retained_to_ejected_ratio: f64,
}

/// Predict the legacy clock error for a constant-area blowdown that runs to
/// equalization with step withdrawal fraction `f`.
pub fn predict_legacy_clock_error(
    cfg: &BlowdownConfig,
    f_step: f64,
) -> Option<LegacyClockDiagnostic> {
    if !(f_step > 0.0 && f_step < 1.0) || cfg.area_law().compliance().get() > 0.0 {
        return None;
    }
    let summary = summarize(cfg.reservoir()).ok()?;
    let m0 = summary.total_mass_kg;
    let p0 = summary.pressure_pa;
    let pb = cfg.back_pressure().get();
    let area = cfg.area_law().prescribed_area().get();
    let cd = cfg.discharge_coefficient().get();
    let gamma = summary.gamma;
    if !(p0 > pb && pb > 0.0 && area > 0.0 && cd > 0.0) {
        return None;
    }
    let n = match cfg.closure() {
        Closure::RigidIsothermal => 1.0,
        Closure::RigidAdiabatic => gamma,
    };
    let xe = (pb / p0).powf(1.0 / n);
    if !(xe > 0.0 && xe < 1.0) {
        return None;
    }
    let me = xe * m0;
    let excess_y = m0 - me;
    if excess_y <= 0.0 {
        return None;
    }
    let h = f_step * me;
    let theta = (xe.ln() / (-f_step).ln_1p()).rem_euclid(1.0);
    let g_theta = hurwitz_g(theta);
    let c = match cfg.closure() {
        Closure::RigidIsothermal => cd * area * (2.0 * pb / summary.volume_m3).sqrt(),
        Closure::RigidAdiabatic => cd * area * (2.0 * gamma * pb / summary.volume_m3).sqrt(),
    };
    if c <= 0.0 {
        return None;
    }
    let predicted_error_s = (h.sqrt() / c) * g_theta;
    let te_small = 2.0 * excess_y.sqrt() / c;
    let predicted_relative_error = predicted_error_s / te_small;
    Some(LegacyClockDiagnostic {
        theta,
        g_theta,
        endpoint_mass_step_kg: h,
        flow_prefactor_c: c,
        predicted_error_s,
        predicted_relative_error,
        retained_to_ejected_ratio: xe / (1.0 - xe),
    })
}

/// Physically meaningful discharge milestones (`t_0.90`, `t_0.99`, `t_0.999`)
/// and optional closed-form asymptotic tail for zero-rest-area compliant vents.
#[derive(Debug, Clone, PartialEq)]
pub struct PhysicalMilestones {
    /// Total releasable excess mass `Y = m0 - m_e` (kg).
    pub releasable_excess_mass_kg: f64,
    /// Time at which 90% of `Y` has exited (s), if reached.
    pub t_90_s: Option<f64>,
    /// Time at which 99% of `Y` has exited (s), if reached.
    pub t_99_s: Option<f64>,
    /// Time at which 99.9% of `Y` has exited (s), if reached.
    pub t_999_s: Option<f64>,
    /// Closed-form asymptotic time to 99.9% release for `A0 = 0, C > 0` (s).
    pub zero_rest_area_asymptotic_t999_s: Option<f64>,
    /// Explicit note separating physical discharge duration from floating-point stops.
    pub duration_note: String,
}

/// Dimensionless time remaining to equalization for a fixed-area, isothermal
/// gas with gamma = 7/5. Integrate dp/(p Phi) using y² = (p/pb)^(2/7) - 1.
/// Below choking the integrand becomes sqrt(7) (1 + y²)² dy. Above it,
/// Phi is constant. See docs/research/MODEL_REVIEW.md for the derivation.
fn air_clock(excess_ratio: f64) -> f64 {
    let log_ratio = excess_ratio.ln_1p();
    let choke = 3.5 * 1.2_f64.ln();
    let y2 = (log_ratio.min(choke) * (2.0 / 7.0)).exp_m1();
    let subsonic = 7.0_f64.sqrt() * y2.sqrt() * (1.0 + y2 * (2.0 / 3.0 + y2 / 5.0));
    let sonic_flux = 1.4_f64.sqrt() * (5.0_f64 / 6.0).powi(3);
    subsonic + (log_ratio - choke).max(0.0) / sonic_flux
}

/// Compute physical mass-release milestones `t_0.90`, `t_0.99`, `t_0.999` from
/// a blowdown history. Within a sampled interval, use the analytical clock
/// shape for fixed-area isothermal air and linear mass interpolation otherwise.
/// This preserves the supplied clock and never extends a truncated history.
pub fn compute_physical_milestones(
    cfg: &BlowdownConfig,
    samples: &[BlowdownSample],
) -> Option<PhysicalMilestones> {
    let summary = summarize(cfg.reservoir()).ok()?;
    let m0 = summary.total_mass_kg;
    let p0 = summary.pressure_pa;
    let pb = cfg.back_pressure().get();
    if !(p0 > pb && pb > 0.0) || samples.is_empty() {
        return None;
    }
    let n = match cfg.closure() {
        Closure::RigidIsothermal => 1.0,
        Closure::RigidAdiabatic => summary.gamma,
    };
    let xe = (pb / p0).powf(1.0 / n);
    let me = xe * m0;
    let excess_y = m0 - me;
    if excess_y <= 0.0 {
        return None;
    }
    let use_air_clock = cfg.closure() == Closure::RigidIsothermal
        && cfg.area_law().compliance().get() == 0.0
        && (summary.gamma - 1.4).abs() <= 4.0 * f64::EPSILON
        && me > 0.0;
    let find_fraction_time = |p_frac: f64| -> Option<f64> {
        let target_mass = m0 - p_frac * excess_y;
        for pair in samples.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            if left.mass_kg >= target_mass && right.mass_kg <= target_mass {
                let dm = left.mass_kg - right.mass_kg;
                if dm <= 0.0 {
                    return Some(right.time_s);
                }
                let mut frac = (left.mass_kg - target_mass) / dm;
                if use_air_clock && frac > 0.0 && frac < 1.0 {
                    // A sample at equalization can retain a few ulps of mass.
                    // Taking their square root would amplify the roundoff.
                    let start = air_clock((left.mass_kg - me) / me);
                    let end = if right.pressure_pa - pb <= crate::blowdown::pressure_tolerance(pb) {
                        0.0
                    } else {
                        air_clock(((right.mass_kg - me) / me).max(0.0))
                    };
                    let target = air_clock((1.0 - p_frac) * excess_y / me);
                    if start.is_finite() && start > target && target > end {
                        frac = (start - target) / (start - end);
                    }
                }
                return Some(left.time_s + frac * (right.time_s - left.time_s));
            }
        }
        None
    };

    let rest_area = cfg.area_law().prescribed_area().get();
    let compliance = cfg.area_law().compliance().get();
    let zero_rest_t999 = if rest_area == 0.0
        && compliance > 0.0
        && cfg.area_law().maximum().get() > 0.0
    {
        let kappa = match cfg.closure() {
            Closure::RigidIsothermal => {
                summary.gas_constant * summary.temperature_k / summary.volume_m3
            }
            Closure::RigidAdiabatic => summary.gamma * pb / me,
        };
        let rho_e = me / summary.volume_m3;
        let k_tail =
            cfg.discharge_coefficient().get() * compliance * kappa * (2.0 * rho_e * kappa).sqrt();
        if k_tail > 0.0 {
            Some((2.0 / (k_tail * excess_y.sqrt())) * ((1.0 - 0.999_f64).sqrt().recip() - 1.0))
        } else {
            None
        }
    } else {
        None
    };

    let duration_note = if zero_rest_t999.is_some() {
        "zero-rest-area compliant opening approaches equalization asymptotically (y ~ t^-2); use t_99/t_999 rather than 16*eps pressure-tolerance stop time".to_owned()
    } else {
        "physical discharge milestones measure time to release 90%, 99%, and 99.9% of releasable excess mass".to_owned()
    };

    Some(PhysicalMilestones {
        releasable_excess_mass_kg: excess_y,
        t_90_s: find_fraction_time(0.90),
        t_99_s: find_fraction_time(0.99),
        t_999_s: find_fraction_time(0.999),
        zero_rest_area_asymptotic_t999_s: zero_rest_t999,
        duration_note,
    })
}

/// Analytical critical pressure ratio `(2/(gamma+1))^(gamma/(gamma-1))`.
pub fn critical_pressure_ratio(gamma: f64) -> f64 {
    (2.0 / (gamma + 1.0)).powf(gamma / (gamma - 1.0))
}

/// Independent textbook converging-nozzle mass flow `Cd * A * P0 / sqrt(R*T0) * Phi(r)`
/// computed on a separate code path from the production `restriction` module so
/// it can detect physics bugs that arithmetic-identity residuals miss.
pub fn independent_textbook_mass_flow(
    p0_pa: f64,
    t0_k: f64,
    pb_pa: f64,
    r_gas: f64,
    gamma: f64,
    area_m2: f64,
    cd: f64,
) -> f64 {
    if !(p0_pa > pb_pa && t0_k > 0.0 && r_gas > 0.0 && gamma > 1.0 && area_m2 > 0.0 && cd > 0.0) {
        return 0.0;
    }
    let r = pb_pa / p0_pa;
    let alpha = critical_pressure_ratio(gamma);
    let phi = if r <= alpha {
        gamma.sqrt() * (2.0 / (gamma + 1.0)).powf((gamma + 1.0) / (2.0 * (gamma - 1.0)))
    } else {
        let term = r.powf(2.0 / gamma) - r.powf((gamma + 1.0) / gamma);
        if term <= 0.0 {
            0.0
        } else {
            (2.0 * gamma / (gamma - 1.0) * term).sqrt()
        }
    };
    cd * area_m2 * p0_pa / (r_gas * t0_k).sqrt() * phi
}

/// Independent physics verification audit, explicitly separate from
/// arithmetic-consistency residuals.
#[derive(Debug, Clone, PartialEq)]
pub struct IndependentPhysicsAudit {
    /// Always `"independent_physics_cross_check"` (not arithmetic identity).
    pub verification_kind: String,
    /// Relative discrepancy between reported initial mass flow and textbook `Phi(r)`.
    pub textbook_mass_flow_rel_err: f64,
    /// Relative discrepancy between reported time and small-overpressure closed form.
    pub small_overpressure_clock_rel_err: Option<f64>,
    /// Relative clock error against the accurate Gauss-Kronrod integrator (if run).
    pub accurate_clock_rel_err: Option<f64>,
    /// Relative discrepancy between subsonic stroke and ejected-volume law `Y/(Cd*A*rho_b)`.
    pub subsonic_volume_stroke_rel_err: Option<f64>,
    /// Relative discrepancy between subsonic impulse and independent path integral `int u dm`.
    pub subsonic_path_impulse_rel_err: Option<f64>,
    /// True when the independent textbook mass-flow check passes within tolerance.
    pub textbook_mass_flow_passed: bool,
}

/// Run independent physics cross-checks on a blowdown result.
pub fn run_independent_physics_audit(
    cfg: &BlowdownConfig,
    result: &BlowdownResult,
    accurate_ref: Option<&BlowdownResult>,
) -> Option<IndependentPhysicsAudit> {
    let summary = result.initial;
    let p0 = summary.pressure_pa;
    let pb = cfg.back_pressure().get();
    let first = result.samples.first()?;
    let a0 = first.effective_area_m2;
    let cd = cfg.discharge_coefficient().get();
    let q_textbook = independent_textbook_mass_flow(
        p0,
        summary.temperature_k,
        pb,
        summary.gas_constant,
        summary.gamma,
        a0,
        cd,
    );
    let q_err = if q_textbook > 0.0 {
        ((first.mass_flow_kg_per_s - q_textbook) / q_textbook).abs()
    } else {
        0.0
    };
    let r0 = pb / p0;
    let tol = if r0 < 0.999 { 1e-9 } else { 1e-5 };
    let is_constant_area = cfg.area_law().compliance().get() == 0.0;

    let small_clock_err = if is_constant_area && p0 > pb && r0 > 0.9 {
        let b_scale =
            summary.volume_m3 / (cd * a0 * (summary.gas_constant * summary.temperature_k).sqrt());
        let te_iso = b_scale * (2.0 * (1.0 - r0) / r0).sqrt();
        let te_approx = match cfg.closure() {
            Closure::RigidIsothermal => te_iso,
            Closure::RigidAdiabatic => te_iso / summary.gamma,
        };
        if te_approx > 0.0 {
            Some((result.elapsed_s - te_approx) / te_approx)
        } else {
            None
        }
    } else {
        None
    };

    let accurate_clock_err = accurate_ref.and_then(|acc| {
        if acc.elapsed_s > 0.0 {
            Some((result.elapsed_s - acc.elapsed_s) / acc.elapsed_s)
        } else {
            None
        }
    });

    let all_subsonic = result.samples.iter().all(|s| s.regime != Regime::Choked);
    let subsonic_stroke_err = if all_subsonic && is_constant_area && a0 > 0.0 {
        let rho_b = pb / (summary.gas_constant * summary.temperature_k);
        let vol_stroke = result.mass_out_kg / (cd * a0 * rho_b);
        if vol_stroke > 0.0 {
            Some((result.signature.stroke_length_m - vol_stroke) / vol_stroke)
        } else {
            None
        }
    } else {
        None
    };

    let subsonic_impulse_err = if all_subsonic && result.samples.len() >= 2 {
        let mut path_impulse = 0.0;
        for pair in result.samples.windows(2) {
            let dm = (pair[0].mass_kg - pair[1].mass_kg).max(0.0);
            let u_mid = 0.5 * (pair[0].exit_speed_m_per_s + pair[1].exit_speed_m_per_s);
            path_impulse += u_mid * dm;
        }
        if path_impulse > 0.0 {
            Some((result.impulse_n_s - path_impulse) / path_impulse)
        } else {
            None
        }
    } else {
        None
    };

    Some(IndependentPhysicsAudit {
        verification_kind: "independent_physics_cross_check".to_owned(),
        textbook_mass_flow_rel_err: q_err,
        small_overpressure_clock_rel_err: small_clock_err,
        accurate_clock_rel_err: accurate_clock_err,
        subsonic_volume_stroke_rel_err: subsonic_stroke_err,
        subsonic_path_impulse_rel_err: subsonic_impulse_err,
        textbook_mass_flow_passed: q_err <= tol,
    })
}

/// Closure and discharge-coefficient uncertainty bracket on discharge duration.
#[derive(Debug, Clone, PartialEq)]
pub struct UncertaintyBracket {
    /// Declared `Cd` interval `[cd_min, cd_max]`.
    pub cd_range: [f64; 2],
    /// Shortest discharge time across `{adiabatic, isothermal} x [cd_min, cd_max]` (s).
    pub min_elapsed_s: f64,
    /// Central elapsed time for the requested closure & `Cd` (s).
    pub central_elapsed_s: f64,
    /// Longest discharge time across `{adiabatic, isothermal} x [cd_min, cd_max]` (s).
    pub max_elapsed_s: f64,
}

/// Flow-regime dimensionless diagnostics and quasi-steady validity indicators.
#[derive(Debug, Clone, PartialEq)]
pub struct FlowRegimeReport {
    /// Initial jet Reynolds number `Re_D = u * D / nu`.
    pub reynolds_d: f64,
    /// Initial exit Mach number.
    pub initial_mach: f64,
    /// Stroke ratio `L / D` using geometric diameter `D = sqrt(4 A / pi)`.
    pub formation_number_l_d: f64,
    /// Stroke ratio using vena-contracta jet diameter `sqrt(Cd) * D`.
    pub vena_contracta_l_d: f64,
    /// Gharib (1998) leading vortex-ring stroke fraction `min(1, 4 / (L/D))`.
    pub gharib_ring_fraction: f64,
    /// Slug-model shed circulation `Gamma = integral (u^2 / 2) dt` (m^2/s).
    pub slug_circulation_m2_s: f64,
    /// Ratio of reservoir acoustic transit time `V^(1/3) / a` to discharge time `t_e`.
    pub acoustic_transit_ratio: f64,
    /// Helmholtz cavity resonance frequency `f_H` (Hz).
    pub helmholtz_frequency_hz: f64,
    /// Number of Helmholtz periods `t_e * f_H` spanned by the discharge.
    pub helmholtz_periods: f64,
    /// True when `t_e * f_H < 3`, warning that quasi-steady orifice flow is near its edge.
    pub quasi_steady_edge_warning: bool,
    /// Share of choked thrust affected by the `(1 - Cd)(Pe - Pb) A` convention ambiguity.
    pub choked_pressure_thrust_ambiguity_share: f64,
    /// Uncertainty bracket across isothermal/adiabatic closures and `Cd` interval.
    pub uncertainty_bracket: Option<UncertaintyBracket>,
}

/// Compute flow-regime numbers, quasi-steady validity indicators, and closure/`Cd`
/// uncertainty bracket for a blowdown run.
pub fn compute_flow_regime(
    cfg: &BlowdownConfig,
    result: &BlowdownResult,
    dynamic_viscosity_pa_s: f64,
    cd_range: [f64; 2],
) -> Option<FlowRegimeReport> {
    let summary = result.initial;
    let p0 = summary.pressure_pa;
    let first = result.samples.first()?;
    let a_eff = first
        .effective_area_m2
        .max(cfg.area_law().prescribed_area().get());
    if !(a_eff.is_finite()
        && a_eff > 0.0
        && dynamic_viscosity_pa_s.is_finite()
        && dynamic_viscosity_pa_s > 0.0)
    {
        return None;
    }
    let cd = cfg.discharge_coefficient().get();
    let d_geom = (4.0 * a_eff / std::f64::consts::PI).sqrt();
    let radius = 0.5 * d_geom;
    let rho0 = summary.total_mass_kg / summary.volume_m3;
    let nu = dynamic_viscosity_pa_s / rho0;
    let reynolds_d = first.exit_speed_m_per_s * d_geom / nu;
    let sound_speed = (summary.gamma * summary.gas_constant * summary.temperature_k).sqrt();
    let exit_sound_speed = (summary.gamma * summary.gas_constant * first.exit_temperature_k).sqrt();
    let initial_mach = if exit_sound_speed > 0.0 && exit_sound_speed.is_finite() {
        first.exit_speed_m_per_s / exit_sound_speed
    } else {
        0.0
    };
    let l_d = result.signature.stroke_length_m / d_geom;
    let vena_l_d = l_d / cd.sqrt().max(1e-12);
    let ring_fraction = if l_d > 0.0 { (4.0 / l_d).min(1.0) } else { 1.0 };

    let mut circulation = 0.0;
    for pair in result.samples.windows(2) {
        let dt = (pair[1].time_s - pair[0].time_s).max(0.0);
        let u_sq_avg = 0.5
            * (pair[0].exit_speed_m_per_s * pair[0].exit_speed_m_per_s
                + pair[1].exit_speed_m_per_s * pair[1].exit_speed_m_per_s);
        circulation += 0.5 * u_sq_avg * dt;
    }

    let t_e = result.elapsed_s.max(1e-15);
    let acoustic_transit = summary.volume_m3.cbrt() / sound_speed;
    let acoustic_transit_ratio = acoustic_transit / t_e;
    let l_eff = 1.7 * radius;
    let helmholtz_hz =
        (sound_speed / (2.0 * std::f64::consts::PI)) * (a_eff / (summary.volume_m3 * l_eff)).sqrt();
    let helmholtz_periods = t_e * helmholtz_hz;

    let ambiguity_share = if first.regime == Regime::Choked && cd < 1.0 {
        let alpha = critical_pressure_ratio(summary.gamma);
        let pe = alpha * p0;
        let pressure_term = (pe - cfg.back_pressure().get()).max(0.0) * a_eff;
        let total_thrust = first.mass_flow_kg_per_s * first.exit_speed_m_per_s + pressure_term;
        if total_thrust > 0.0 {
            ((1.0 - cd) * pressure_term) / total_thrust
        } else {
            0.0
        }
    } else {
        0.0
    };

    let is_constant_area = cfg.area_law().compliance().get() == 0.0;
    let bracket = if result.stop == StopReason::Equalized
        && is_constant_area
        && cfg.area_law().prescribed_area().get() > 0.0
        && cd_range[0] > 0.0
        && cd_range[1] >= cd_range[0]
    {
        let opts = AccuracyOptions::new(1e-6, 0.0, 20_000).ok();
        let mut times = Vec::with_capacity(4);
        if let Some(opts) = opts {
            for closure in [Closure::RigidAdiabatic, Closure::RigidIsothermal] {
                for cd_val in cd_range {
                    if let Ok(cd_dom) = DischargeCoefficient::new(cd_val)
                        && let Ok(probe_cfg) = BlowdownConfig::new(
                            cfg.reservoir().clone(),
                            closure,
                            cfg.back_pressure(),
                            cfg.area_law(),
                            cd_dom,
                            cfg.max_withdrawal_fraction_per_step().max(0.05),
                            cfg.max_steps(),
                            0.0,
                        )
                        && let Ok((acc, evidence)) = simulate_accurate(&probe_cfg, opts)
                        && evidence.discharge_complete
                    {
                        times.push(acc.elapsed_s);
                    }
                }
            }
        }
        // Partial discharges and missing corners cannot bound equalization time.
        if times.len() == 4 {
            let min_t = times.iter().copied().fold(f64::INFINITY, f64::min);
            let max_t = times.iter().copied().fold(0.0_f64, f64::max);
            Some(UncertaintyBracket {
                cd_range,
                min_elapsed_s: min_t,
                central_elapsed_s: result.elapsed_s,
                max_elapsed_s: max_t,
            })
        } else {
            None
        }
    } else {
        None
    };

    Some(FlowRegimeReport {
        reynolds_d,
        initial_mach,
        formation_number_l_d: l_d,
        vena_contracta_l_d: vena_l_d,
        gharib_ring_fraction: ring_fraction,
        slug_circulation_m2_s: circulation,
        acoustic_transit_ratio,
        helmholtz_frequency_hz: helmholtz_hz,
        helmholtz_periods,
        quasi_steady_edge_warning: helmholtz_periods < 3.0,
        choked_pressure_thrust_ambiguity_share: ambiguity_share,
        uncertainty_bracket: bracket,
    })
}
