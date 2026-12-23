//! Strong gravity & astrophysical scale models (#108):
//! - Static Schwarzschild observer time/audio redshift (`sqrt(1 - r_s / r)`), horizon
//!   refusal (`r/r_s <= 1.0`), and radial tidal disruption check (`2 G M l / r^3`).
//! - Isothermal Parker (1958) coronal wind as an exact gravitational De Laval nozzle
//!   (`r_c = G M / (2 a^2)`), solved across subsonic, sonic, and supersonic branches.
//! - Special-relativistic sound-speed bound `c / sqrt(3)`.
//!
//! No claim is made for horizon interior physics or quantum gravity.
//! `#![forbid(unsafe_code)]`, zero external crates.

use std::f64::consts::PI;

use crate::multiverse::{CODATA_C_M_S, CODATA_G_M3_KG_S2, CODATA_KB_J_K};

/// Standard solar mass `M_sun` (kg).
pub const SOLAR_MASS_KG: f64 = 1.988_47e30;
/// Proton mass `m_p` (kg).
pub const PROTON_MASS_KG: f64 = 1.672_621_923_69e-27;
/// Ultra-relativistic gas sound-speed bound `c / sqrt(3)` (m/s).
pub const ULTRARELATIVISTIC_SOUND_LIMIT_M_S: f64 = 173_085_251.559_278_4; // CODATA c / sqrt(3)

/// Static observer request near a non-rotating Schwarzschild mass `M`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrongGravityRequest {
    /// Central mass in solar masses (`> 0`).
    pub mass_solar: f64,
    /// Dimensionless radial coordinate `r / r_s` (`> 1.0` required for static observer).
    pub r_over_rs: f64,
    /// Characteristic physical source span `ell` (m).
    pub source_length_m: f64,
    /// Containment structural/hydrostatic acceleration ceiling (m/s^2).
    pub containment_accel_limit_m_s2: f64,
    /// Local proper frequency of emitted audio peak (Hz).
    pub local_freq_hz: f64,
    /// Local proper event duration (s).
    pub local_duration_s: f64,
}

impl Default for StrongGravityRequest {
    fn default() -> Self {
        Self {
            mass_solar: 4.3e6, // Sgr A* scale
            r_over_rs: 10.0,
            source_length_m: 0.1,
            containment_accel_limit_m_s2: 1.0e5,
            local_freq_hz: 200.0,
            local_duration_s: 0.5,
        }
    }
}

/// Schwarzschild observer transform and tidal validity verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct StrongGravityReport {
    /// Schwarzschild horizon radius `r_s = 2 G M / c^2` (m).
    pub schwarzschild_radius_m: f64,
    /// Radial coordinate `r` (m).
    pub radial_distance_m: f64,
    /// Dimensionless `r / r_s`.
    pub r_over_rs: f64,
    /// Gravitational redshift lapse `alpha = sqrt(1 - r_s / r) in (0, 1)`.
    pub redshift_alpha: f64,
    /// Gravitational redshift `z = 1/alpha - 1`.
    pub gravitational_redshift_z: f64,
    /// Distant observer frequency `local_freq_hz * alpha` (Hz).
    pub distant_freq_hz: f64,
    /// Distant observer event duration `local_duration_s / alpha` (s).
    pub distant_duration_s: f64,
    /// Radial tidal acceleration across source span `delta_a = 2 G M ell / r^3` (m/s^2).
    pub tidal_acceleration_m_s2: f64,
    /// True when `tidal_acceleration_m_s2 > containment_accel_limit_m_s2`.
    pub tidal_refused: bool,
    /// Verdict (`"static-observer-valid"` or `"refused-tidal-disruption"`).
    pub status: &'static str,
    /// Explicit equivalence-principle & non-quantum boundary note.
    pub boundary_note: &'static str,
}

/// Evaluate Schwarzschild gravitational redshift, clock stretch, and tidal disruption check.
/// Explicitly refuses at or inside the horizon (`r_over_rs <= 1.0`).
pub fn evaluate_strong_gravity(req: &StrongGravityRequest) -> Result<StrongGravityReport, String> {
    if !req.mass_solar.is_finite() || req.mass_solar <= 0.0 || req.mass_solar > 1.0e12 {
        return Err("mass_solar must be finite in (0, 1e12]".to_owned());
    }
    if !req.r_over_rs.is_finite() || req.r_over_rs <= 1.0 {
        return Err(format!(
            "refused at or inside Schwarzschild horizon (r/r_s = {} <= 1.0): no static observer exists and no horizon-interior or quantum-gravity claim is made",
            req.r_over_rs
        ));
    }
    if !req.source_length_m.is_finite() || req.source_length_m <= 0.0 {
        return Err("source_length_m must be finite and > 0".to_owned());
    }
    if !req.containment_accel_limit_m_s2.is_finite() || req.containment_accel_limit_m_s2 <= 0.0 {
        return Err("containment_accel_limit_m_s2 must be finite and > 0".to_owned());
    }
    if !req.local_freq_hz.is_finite()
        || req.local_freq_hz <= 0.0
        || !req.local_duration_s.is_finite()
        || req.local_duration_s <= 0.0
    {
        return Err("local_freq_hz and local_duration_s must be finite and > 0".to_owned());
    }

    let mass_kg = req.mass_solar * SOLAR_MASS_KG;
    let rs = 2.0 * CODATA_G_M3_KG_S2 * mass_kg / (CODATA_C_M_S * CODATA_C_M_S);
    let r = req.r_over_rs * rs;
    let alpha = (1.0 - 1.0 / req.r_over_rs).sqrt();
    let z = 1.0 / alpha - 1.0;
    let tidal = 2.0 * CODATA_G_M3_KG_S2 * mass_kg * req.source_length_m / (r * r * r);
    let tidal_refused = tidal > req.containment_accel_limit_m_s2;

    Ok(StrongGravityReport {
        schwarzschild_radius_m: rs,
        radial_distance_m: r,
        r_over_rs: req.r_over_rs,
        redshift_alpha: alpha,
        gravitational_redshift_z: z,
        distant_freq_hz: req.local_freq_hz * alpha,
        distant_duration_s: req.local_duration_s / alpha,
        tidal_acceleration_m_s2: tidal,
        tidal_refused,
        status: if tidal_refused {
            "refused-tidal-disruption"
        } else {
            "static-observer-valid"
        },
        boundary_note: "equivalence-principle local continuum transformed by Schwarzschild lapse alpha=sqrt(1-rs/r); excludes horizon interior, Hawking radiation, and quantum gravity",
    })
}

/// Request for Parker (1958) isothermal stellar coronal wind solved as a gravity De Laval nozzle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkerWindRequest {
    /// Stellar mass in solar masses (`> 0`).
    pub mass_solar: f64,
    /// Isothermal coronal temperature (K).
    pub temperature_k: f64,
    /// Mean molecular weight `mu` (e.g., `0.6` for ionized solar corona).
    pub mean_molecular_weight: f64,
}

impl Default for ParkerWindRequest {
    fn default() -> Self {
        Self {
            mass_solar: 1.0,
            temperature_k: 1.5e6,
            mean_molecular_weight: 0.6,
        }
    }
}

/// One radial point along the transonic Parker wind solution.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParkerSample {
    /// Normalized radius `r / r_c`.
    pub r_over_rc: f64,
    /// Transonic Mach number `M(r) = v(r) / a`.
    pub mach: f64,
    /// Isothermal wind speed `v(r)` (m/s).
    pub speed_m_s: f64,
    /// Magnitude of Parker equation residual `|M^2 - ln(M^2) - (4*ln(r/rc) + 4*rc/r - 3)|`.
    pub eq_residual: f64,
}

/// Solved isothermal Parker (1958) wind across subsonic, sonic (`r = r_c`), and supersonic zones.
#[derive(Clone, Debug, PartialEq)]
pub struct ParkerWindReport {
    /// Isothermal coronal sound speed `a = sqrt(k_B * T / (mu * m_p))` (m/s).
    pub isothermal_sound_speed_m_s: f64,
    /// Critical sonic point radius `r_c = G M / (2 a^2)` (m).
    pub critical_sonic_radius_m: f64,
    /// Ratio `r_c / R_sun` (with `R_sun = 6.957e8 m`).
    pub critical_radius_over_r_sun: f64,
    /// Radial profile across subsonic (`< 1`), sonic (`1`), and supersonic (`> 1`) regimes.
    pub samples: Vec<ParkerSample>,
    /// Maximum equation residual across all points.
    pub max_residual: f64,
    /// Analogy attribution linking Parker's sonic point to a De Laval throat.
    pub nozzle_analogy: &'static str,
}

/// Solve Parker's (1958) isothermal wind equation `M^2 - ln(M^2) = 4*ln(x) + 4/x - 3`
/// across subsonic, sonic (`x = 1`), and supersonic radii via safeguarded Newton-bisection.
pub fn solve_parker_wind(req: &ParkerWindRequest) -> Result<ParkerWindReport, String> {
    if !req.mass_solar.is_finite() || req.mass_solar <= 0.0 || req.mass_solar > 1.0e5 {
        return Err("mass_solar must be finite in (0, 1e5]".to_owned());
    }
    if !req.temperature_k.is_finite() || !(1.0e3..=1.0e9).contains(&req.temperature_k) {
        return Err("temperature_k must be finite in [1e3, 1e9] K".to_owned());
    }
    if !req.mean_molecular_weight.is_finite() || !(0.2..=4.0).contains(&req.mean_molecular_weight) {
        return Err("mean_molecular_weight must be finite in [0.2, 4.0]".to_owned());
    }

    let a =
        (CODATA_KB_J_K * req.temperature_k / (req.mean_molecular_weight * PROTON_MASS_KG)).sqrt();
    if a >= ULTRARELATIVISTIC_SOUND_LIMIT_M_S {
        return Err(
            "isothermal sound speed violates ultrarelativistic c/sqrt(3) ceiling".to_owned(),
        );
    }
    let m_kg = req.mass_solar * SOLAR_MASS_KG;
    let r_c = CODATA_G_M3_KG_S2 * m_kg / (2.0 * a * a);
    let r_sun = 6.957e8_f64;

    let x_grid = [0.35_f64, 0.5, 0.75, 1.0, 1.5, 2.5, 5.0];
    let mut samples = Vec::with_capacity(x_grid.len());
    let mut max_res = 0.0_f64;

    for &x in &x_grid {
        let rhs = 4.0 * x.ln() + 4.0 / x - 3.0;
        let m2 = if (x - 1.0).abs() < 1e-12 {
            1.0
        } else {
            let (mut lo, mut hi) = if x < 1.0 {
                (1.0e-12, 1.0 - 1.0e-12)
            } else {
                (1.0 + 1.0e-12, rhs + rhs.max(2.0).ln() + 4.0)
            };
            let mut z = 0.5 * (lo + hi);
            for _ in 0..80 {
                let f = z - z.ln() - rhs;
                let df = 1.0 - 1.0 / z;
                if f.abs() < 1e-14 {
                    break;
                }
                let f_lo = lo - lo.ln() - rhs;
                if f * f_lo <= 0.0 {
                    hi = z;
                } else {
                    lo = z;
                }
                let newton = z - f / df;
                z = if newton > lo && newton < hi {
                    newton
                } else {
                    0.5 * (lo + hi)
                };
            }
            z
        };
        let mach = m2.sqrt();
        let res = (m2 - m2.ln() - rhs).abs();
        max_res = max_res.max(res);
        samples.push(ParkerSample {
            r_over_rc: x,
            mach,
            speed_m_s: mach * a,
            eq_residual: res,
        });
    }

    let _ = PI;
    Ok(ParkerWindReport {
        isothermal_sound_speed_m_s: a,
        critical_sonic_radius_m: r_c,
        critical_radius_over_r_sun: r_c / r_sun,
        samples,
        max_residual: max_res,
        nozzle_analogy: "Parker (1958) gravitational throat: inward stellar gravity acts as converging section before r_c = GM/(2a^2) and spherical divergence accelerates supersonic flow beyond r_c.",
    })
}
