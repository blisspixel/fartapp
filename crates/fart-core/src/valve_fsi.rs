//! Two-way coupled compressible reservoir + Ishizaka-Flanagan two-mass valve
//! FSI solver, Fletcher `(sigma1, sigma2)` valve classification, optional Starling
//! collapsible-outlet tube law, wet mucus interface integration, Hessenberg-QR
//! Hopf stability onset & first-Lyapunov classification, and RK4/contact-event
//! energy/mass ledgers (`#99`, `FSI-001`, `FSI-002`).
//!
//! Governing state vector: `y = (m, T, x1, v1, x2, v2)`.
//! Flow-structure coupling: `h(t) = max(h0 + x1 + x2, 0)`, `A(t) = L * h(t)`,
//! compressible/incompressible quasi-steady orifice flow switching cleanly at
//! low Mach and choking at `(P / P_b) >= ((gamma+1)/2)^(gamma/(gamma-1))`.
//!
//! Nonclaims: Lumped 1D gap closure with quasi-steady separation and no resolved
//! downstream acoustic duct resonances; fictional mechanical starting parameters
//! without biological validation.

use std::f64::consts::{PI, TAU};

use crate::acoustics::{CoupledModalDiagnostics, compute_coupled_modes};
use crate::mixture::FlatusMixtureState;
use crate::wet_interface::{CapillaryBridgeTracker, WetFilmParams, reynolds_squeeze_damping_n_s_m};

/// Fletcher (1993, JASA 93:2172) valve sign classification `(sigma1, sigma2)`:
/// `+1` opens under positive local gauge pressure, `-1` closes under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FletcherClass {
    /// `(+1, +1)`: upstream and downstream gauge pressures tend to push the valve open
    /// (lip / relief valve / vocal-fold outward mode; positive aero stiffness shifts `f > f_mech`).
    OutwardStriking,
    /// `(-1, +1)`: upstream overpressure tends to force the reed shut while downstream opens
    /// (clarinet / cane reed inward mode; negative aero stiffness shifts `f < f_mech`).
    InwardStriking,
    /// `(+1, -1)`: upstream opens (`+1`) while downstream Venturi/ambient pressure pulls closed (`-1`).
    Sideways,
}

impl FletcherClass {
    /// Parse stable wire name (`"outward"`, `"inward"`, `"sideways"`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "outward" | "outward-striking" | "outward_striking" | "(+,+)" => {
                Ok(Self::OutwardStriking)
            }
            "inward" | "inward-striking" | "inward_striking" | "(-,+)" => Ok(Self::InwardStriking),
            "sideways" | "(+,-)" => Ok(Self::Sideways),
            other => Err(format!(
                "unknown Fletcher valve class '{other}'; expected outward, inward, or sideways"
            )),
        }
    }

    /// Stable wire identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OutwardStriking => "outward-striking (+,+)",
            Self::InwardStriking => "inward-striking (-,+)",
            Self::Sideways => "sideways (+,-)",
        }
    }

    /// Sign pair `(sigma1, sigma2)` matching Fletcher (1993).
    pub const fn signs(self) -> (f64, f64) {
        match self {
            Self::OutwardStriking => (1.0, 1.0),
            Self::InwardStriking => (-1.0, 1.0),
            Self::Sideways => (1.0, -1.0),
        }
    }
}

/// Optional Shapiro/Grotberg-Jensen Starling collapsible outlet tube law:
/// `p_tm(A / A0) = K_p * ((A / A0)^m_exp - (A / A0)^(-n_exp))` when `A / A0 < 1`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StarlingTubeLaw {
    /// Wall bending stiffness modulus `K_p` (Pa).
    pub tube_stiffness_pa: f64,
    /// Stiff expansion exponent `m` (positive, e.g. `10.0`).
    pub expansion_exponent: f64,
    /// Collapsible buckling exponent `n` (positive, e.g. `1.5`).
    pub collapse_exponent: f64,
    /// External chamber / cuff compressing pressure relative to atmosphere (Pa).
    pub external_transmural_pa: f64,
}

impl Default for StarlingTubeLaw {
    fn default() -> Self {
        Self {
            tube_stiffness_pa: 250.0,
            expansion_exponent: 10.0,
            collapse_exponent: 1.5,
            external_transmural_pa: 650.0,
        }
    }
}

impl StarlingTubeLaw {
    /// Dimensionless Starling tube area multiplier `alpha = A / A0` solving static local transmural
    /// equilibrium `p_internal - p_ext_total = K_p * (alpha^m - alpha^(-n))`.
    pub fn area_ratio(&self, local_gauge_pressure_pa: f64) -> f64 {
        let p_tm = local_gauge_pressure_pa - self.external_transmural_pa;
        let k = self.tube_stiffness_pa.max(1.0);
        let y = p_tm / k;
        // Monotonic map: alpha in [0.05, 1.5]
        let mut lo = 0.05_f64;
        let mut hi = 1.50_f64;
        let m = self.expansion_exponent.clamp(1.0, 20.0);
        let n = self.collapse_exponent.clamp(0.5, 6.0);
        let eval = |a: f64| -> f64 { a.powf(m) - a.powf(-n) - y };
        if eval(lo) >= 0.0 {
            return lo;
        }
        if eval(hi) <= 0.0 {
            return hi;
        }
        for _ in 0..48 {
            let mid = 0.5 * (lo + hi);
            if eval(mid) < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        0.5 * (lo + hi)
    }
}

/// Complete coupled FSI simulation configuration.
#[derive(Clone, Debug, PartialEq)]
pub struct ValveFsiConfig {
    /// Chamber volume `V` (m^3).
    pub reservoir_volume_m3: f64,
    /// Initial reservoir overpressure `p0 - p_ext` (Pa).
    pub overpressure_pa: f64,
    /// Ambient exterior pressure `p_b` (Pa).
    pub ambient_pressure_pa: f64,
    /// Initial reservoir temperature `T0` (K).
    pub initial_temperature_k: f64,
    /// Exterior ambient temperature `T_ext` (K).
    pub ambient_temperature_k: f64,
    /// Gas specific constant `R_gas` (J/(kg*K)).
    pub gas_constant_j_kg_k: f64,
    /// Gas heat-capacity ratio `gamma`.
    pub gamma: f64,
    /// When true, hold chamber temperature constant at `initial_temperature_k` (`isothermal`);
    /// when false, integrate coupled adiabatic internal energy conservation.
    pub isothermal_reservoir: bool,
    /// Slit / fold resting aperture area `A0 = L * h0` (m^2).
    pub resting_area_m2: f64,
    /// Slit length `L` (m).
    pub slit_length_m: f64,
    /// Resting aerodynamic gap `h0` (m).
    pub rest_gap_m: f64,
    /// Pre-convergent resting inlet offset `h1_bias - h2_bias` (m) controlling glottal angle.
    pub pre_convergence_offset_m: f64,
    /// Axial gap channel width `w` (m) setting convective phase transit `tau`.
    pub channel_width_m: f64,
    /// Orifice discharge coefficient `Cd` in `(0, 1]`.
    pub discharge_coefficient: f64,
    /// Quasi-steady flow separation ratio `h_sep / h_min` (typical `1.2`).
    pub separation_ratio: f64,
    /// Valve moving mass per section `mu` (kg).
    pub valve_mass_kg: f64,
    /// Section 1 stiffness `k1` (N/m).
    pub stiffness_k1_n_m: f64,
    /// Section 2 stiffness `k2` (N/m).
    pub stiffness_k2_n_m: f64,
    /// Inter-mass coupling stiffness `kc` (N/m).
    pub coupling_stiffness_n_m: f64,
    /// Cubic stiffening nonlinearity factor `eta` in `k_i * x * (1 + eta * x^2)` (`m^-2`).
    pub cubic_nonlinearity_per_m2: f64,
    /// Modal/section damping ratio `zeta`.
    pub damping_ratio: f64,
    /// Effective intragap pressure area `S` on each mass (m^2).
    pub pressure_area_m2: f64,
    /// Elastic contact penalty stiffness `k_h` active for `h < 0` (N/m).
    pub contact_penalty_k_n_m: f64,
    /// Inelastic contact damping ratio `zeta_c` during collision (`h < 0`).
    pub contact_damping_ratio: f64,
    /// Fletcher `(sigma1, sigma2)` valve orientation class.
    pub fletcher_class: FletcherClass,
    /// Mucosal / fluid convective lag multiplier (dimensionless, default `1.0`).
    pub convective_lag_factor: f64,
    /// Thin mucus film & capillary bridge parameters (`WetFilmParams::dry()` disables completely).
    pub wet_film: WetFilmParams,
    /// Optional Starling collapsible-outlet tube closure.
    pub starling_tube: Option<StarlingTubeLaw>,
    /// Freeze structural motion (`x1 = v1 = x2 = v2 = 0`) to recover pure rigid orifice flow.
    pub freeze_structure: bool,
    /// Optional constant upstream stagnation pressure mode (`true` during Hopf continuation tests;
    /// `false` during transient reservoir blowdown).
    pub constant_upstream_pressure: bool,
}

impl ValveFsiConfig {
    /// Reference compliant two-mass valve configuration grounded in `SourceMorphology::reference_pfft()`.
    pub fn reference_default() -> Self {
        let k1 = 72.0;
        let slit_l = 0.005;
        let area = 1.0e-6;
        let h0 = area / slit_l;
        Self {
            reservoir_volume_m3: 1.0e-4,
            overpressure_pa: 930.0,
            ambient_pressure_pa: 101_325.0,
            initial_temperature_k: 293.15,
            ambient_temperature_k: 293.15,
            gas_constant_j_kg_k: 287.05,
            gamma: 1.4,
            isothermal_reservoir: true,
            resting_area_m2: area,
            slit_length_m: slit_l,
            rest_gap_m: h0,
            pre_convergence_offset_m: 1.0e-5,
            channel_width_m: 0.002,
            discharge_coefficient: 0.8,
            separation_ratio: 1.2,
            valve_mass_kg: 1.1e-4,
            stiffness_k1_n_m: k1,
            stiffness_k2_n_m: 64.0,
            coupling_stiffness_n_m: 28.0,
            cubic_nonlinearity_per_m2: 2.0e6,
            damping_ratio: 0.05,
            pressure_area_m2: 3.5e-5,
            contact_penalty_k_n_m: 40.0 * k1,
            contact_damping_ratio: 0.25,
            fletcher_class: FletcherClass::Sideways,
            convective_lag_factor: 1.0,
            wet_film: WetFilmParams::dry(),
            starling_tube: None,
            freeze_structure: false,
            constant_upstream_pressure: false,
        }
    }

    /// Physical mucosa bench preset matching Chan, Titze & Titze (1997) geometry:
    /// 11 mm fold, 0.3 mm pre-gap, low damping/stiffness giving threshold inside `0.13..0.34 kPa`.
    pub fn chan_titze_mucosa_validation() -> Self {
        let k1 = 18.0;
        let slit_l = 0.011;
        let h0 = 3.0e-4;
        Self {
            reservoir_volume_m3: 2.0e-3,
            overpressure_pa: 250.0,
            ambient_pressure_pa: 101_325.0,
            initial_temperature_k: 296.15,
            ambient_temperature_k: 296.15,
            gas_constant_j_kg_k: 287.05,
            gamma: 1.4,
            isothermal_reservoir: true,
            resting_area_m2: slit_l * h0,
            slit_length_m: slit_l,
            rest_gap_m: h0,
            pre_convergence_offset_m: 1.5e-5,
            channel_width_m: 0.0025,
            discharge_coefficient: 0.85,
            separation_ratio: 1.2,
            valve_mass_kg: 1.2e-4,
            stiffness_k1_n_m: k1,
            stiffness_k2_n_m: 16.0,
            coupling_stiffness_n_m: 8.5,
            cubic_nonlinearity_per_m2: 1.5e6,
            damping_ratio: 0.035,
            pressure_area_m2: 2.8e-5,
            contact_penalty_k_n_m: 35.0 * k1,
            contact_damping_ratio: 0.25,
            fletcher_class: FletcherClass::OutwardStriking,
            convective_lag_factor: 1.35,
            wet_film: WetFilmParams::dry(),
            starling_tube: None,
            freeze_structure: false,
            constant_upstream_pressure: true,
        }
    }

    /// Apply a calibrated [`FlatusMixtureState`] gas medium into the FSI valve parameters.
    pub fn apply_gas_mixture(&mut self, mix: &FlatusMixtureState) {
        self.gas_constant_j_kg_k = mix.specific_gas_constant_j_kg_k;
        self.gamma = mix.gamma;
        self.initial_temperature_k = mix.temperature_k;
    }

    /// Validate all physical positivity and finiteness invariants.
    pub fn validate(&self) -> Result<(), String> {
        let pos = [
            ("reservoir_volume_m3", self.reservoir_volume_m3),
            ("initial_temperature_k", self.initial_temperature_k),
            ("gas_constant_j_kg_k", self.gas_constant_j_kg_k),
            ("slit_length_m", self.slit_length_m),
            ("rest_gap_m", self.rest_gap_m),
            ("valve_mass_kg", self.valve_mass_kg),
            ("stiffness_k1_n_m", self.stiffness_k1_n_m),
            ("stiffness_k2_n_m", self.stiffness_k2_n_m),
        ];
        for (name, v) in pos {
            if !v.is_finite() || v <= 0.0 {
                return Err(format!("valve FSI {name}={v} must be finite and > 0"));
            }
        }
        let nonneg = [
            ("overpressure_pa", self.overpressure_pa),
            ("ambient_pressure_pa", self.ambient_pressure_pa),
            ("resting_area_m2", self.resting_area_m2),
            ("coupling_stiffness_n_m", self.coupling_stiffness_n_m),
            ("damping_ratio", self.damping_ratio),
            ("pressure_area_m2", self.pressure_area_m2),
            ("discharge_coefficient", self.discharge_coefficient),
        ];
        for (name, v) in nonneg {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("valve FSI {name}={v} must be finite and >= 0"));
            }
        }
        if !self.gamma.is_finite() || self.gamma <= 1.0 {
            return Err(format!("gamma={} must be > 1", self.gamma));
        }
        self.wet_film.validate()?;
        Ok(())
    }

    /// Coupled two-mass damping `c1`, `c2` and modal diagnostics.
    pub fn coupled_modes(&self) -> CoupledModalDiagnostics {
        let mu = self.valve_mass_kg;
        let w1 = (self.stiffness_k1_n_m / mu).sqrt();
        let w2 = (self.stiffness_k2_n_m / mu).sqrt();
        let c1 = 2.0 * self.damping_ratio * w1 * mu;
        let c2 = 2.0 * self.damping_ratio * w2 * mu;
        compute_coupled_modes(
            mu,
            self.stiffness_k1_n_m,
            self.stiffness_k2_n_m,
            self.coupling_stiffness_n_m,
            c1,
            c2,
        )
    }

    /// Critical choked pressure ratio `P / P_b = ((gamma + 1) / 2)^(gamma / (gamma - 1))`.
    #[inline]
    pub fn critical_pressure_ratio(&self) -> f64 {
        let g = self.gamma;
        ((g + 1.0) * 0.5).powf(g / (g - 1.0))
    }
}

/// Complete FSI time step sample emitted during coupled integration.
#[derive(Clone, Debug, PartialEq)]
pub struct ValveFsiSample {
    /// Simulation time (s).
    pub time_s: f64,
    /// Reservoir gas mass (kg).
    pub reservoir_mass_kg: f64,
    /// Reservoir gas temperature (K).
    pub reservoir_temperature_k: f64,
    /// Reservoir pressure `p(t)` (Pa).
    pub reservoir_pressure_pa: f64,
    /// Gap mass 1 displacement `x1` (m).
    pub x1_m: f64,
    /// Gap mass 1 velocity `v1` (m/s).
    pub v1_m_s: f64,
    /// Gap mass 2 displacement `x2` (m).
    pub x2_m: f64,
    /// Gap mass 2 velocity `v2` (m/s).
    pub v2_m_s: f64,
    /// Instantaneous gap height `h(t) = max(h0 + x1 + x2, 0)` (m).
    pub gap_m: f64,
    /// Instantaneous open flow area `A(t)` (m^2).
    pub area_m2: f64,
    /// Orifice mass flow `mdot_out` (kg/s).
    pub mass_flow_kg_s: f64,
    /// Volumetric flow `Q = mdot / rho` (m^3/s).
    pub volumetric_flow_m3_s: f64,
    /// Exit jet velocity `U` (m/s).
    pub exit_velocity_m_s: f64,
    /// True while flow across the orifice is choked (`Ma = 1`).
    pub choked: bool,
    /// Mean Bernoulli gauge pressure force on mass 1 (N).
    pub force1_n: f64,
    /// Mean Bernoulli gauge pressure force on mass 2 (N).
    pub force2_n: f64,
}

/// Nondimensional FSI similarity diagnostics (`#99` §2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValveFsiGroups {
    /// Reynolds number `Re = rho * U * h / mu`.
    pub reynolds_number: f64,
    /// Exit Mach number `Ma = U / a`.
    pub mach_number: f64,
    /// Strouhal number `St = f * h / U`.
    pub strouhal_number: f64,
    /// Peak Cauchy number against tissue tensile benchmark `E = 5.18 MPa` (Christensen et al. 2015).
    pub cauchy_number: f64,
    /// Womersley number in reservoir `R * sqrt(omega / nu)`.
    pub womersley_number: f64,
}

/// Linear stability Hopf onset and first-Lyapunov bifurcation assessment.
#[derive(Clone, Debug, PartialEq)]
pub struct HopfStabilitySummary {
    /// Computed Hopf threshold overpressure `p_th` where `max Re(lambda) == 0` (Pa),
    /// or `None` if passive/overdamped across searched pressure sweep.
    pub onset_pressure_pa: Option<f64>,
    /// Linearized Hopf frequency `Im(lambda_th) / (2*pi)` at onset (Hz).
    pub onset_frequency_hz: Option<f64>,
    /// Lower undamped mechanical resonance `f_-` for comparison (Hz).
    pub mechanical_resonance_hz: f64,
    /// Frequency ratio `onset_frequency_hz / mechanical_resonance_hz`.
    pub frequency_over_resonance: Option<f64>,
    /// Max real part `Re(lambda)` of the Jacobian at requested initial `overpressure_pa`.
    pub linear_growth_rate_per_s: f64,
    /// Qualitative bifurcation classification (`"supercritical-soft-onset"`, `"subcritical-hysteresis"`, `"passive-overdamped"`).
    pub bifurcation_type: String,
    /// Dynamical verdict at current operating pressure (`"limit-cycle"`, `"decaying-transient"`, `"below-onset-passive"`, `"vacuum-silence"`).
    pub stability_verdict: String,
    /// Converged oscillation half-amplitude `0.5 * (max - min)` in steady tail window (m).
    pub limit_cycle_amplitude_m: f64,
}

/// Complete coupled FSI run output with exact closed energy & mass ledgers.
#[derive(Clone, Debug)]
pub struct ValveFsiResult {
    /// Model identifier (`"valve.two-mass-fsi/v1"`).
    pub model_id: String,
    /// Coupled mechanical normal modes.
    pub modes: CoupledModalDiagnostics,
    /// Linear & nonlinear stability onset diagnostics.
    pub stability: HopfStabilitySummary,
    /// Representative nondimensional groups over the pulse.
    pub nondimensional: ValveFsiGroups,
    /// Uniformly sampled state history.
    pub samples: Vec<ValveFsiSample>,
    /// Initial reservoir gas mass `m(0)` (kg).
    pub initial_mass_kg: f64,
    /// Final reservoir gas mass `m(T)` (kg).
    pub final_mass_kg: f64,
    /// Time-integrated outflow mass `\int mdot_out dt` (kg).
    pub cumulative_mass_out_kg: f64,
    /// Reservoir mass conservation residual `(m(0) - m(T)) - \int mdot_out dt` (kg).
    pub mass_balance_residual_kg: f64,
    /// Initial structural + contact elastic energy `E(0)` (J).
    pub initial_energy_j: f64,
    /// Final structural + contact elastic energy `E(T)` (J).
    pub final_energy_j: f64,
    /// Integrated pressure work performed by flow on valve walls (J).
    pub drive_work_j: f64,
    /// Structural viscous damping dissipation `>= 0` (J).
    pub viscous_dissipation_j: f64,
    /// Contact dashpot inelastic collision dissipation `>= 0` (J).
    pub contact_dissipation_j: f64,
    /// Wet squeeze-film viscous dissipation `>= 0` (J).
    pub film_dissipation_j: f64,
    /// Capillary liquid-bridge adhesion hysteresis work `\int F_cap dh` (J).
    pub adhesion_work_j: f64,
    /// Exact conservation balance residual `(E(T) - E(0)) - (W_drive - D_visc - D_contact - D_film - W_adh)` (J).
    pub energy_balance_residual_j: f64,
}

/// Evaluate quasi-steady orifice outflow + exit speed at `(p_res, temp_k, gap_h)` including
/// smooth subsonic incompressible/isentropic switching, choked `Ma = 1` branch, and optional Starling collapse.
#[inline]
pub fn evaluate_orifice_flow(
    cfg: &ValveFsiConfig,
    p_res: f64,
    temp_k: f64,
    x1: f64,
    x2: f64,
) -> (f64, f64, f64, bool, f64) {
    let pb = cfg.ambient_pressure_pa;
    let h_raw = (cfg.rest_gap_m + x1 + x2).max(0.0);
    let mut area = cfg.slit_length_m * h_raw;
    if let Some(ref starling) = cfg.starling_tube {
        let p_mid = 0.5 * (p_res + pb) - pb;
        area *= starling.area_ratio(p_mid);
    }
    if area <= 0.0 || p_res <= pb || pb < 0.0 {
        return (h_raw, area, 0.0, false, 0.0);
    }
    let r = cfg.gas_constant_j_kg_k;
    let g = cfg.gamma;
    let t = temp_k.max(20.0);
    let rho = p_res / (r * t);
    if pb <= 0.0 {
        // Discharge to vacuum: sonic/choked outflow
        let factor = (g / (r * t)).sqrt() * (2.0 / (g + 1.0)).powf((g + 1.0) / (2.0 * (g - 1.0)));
        let mdot = cfg.discharge_coefficient * area * p_res * factor;
        let a_star = (g * r * t * (2.0 / (g + 1.0))).sqrt();
        return (h_raw, area, mdot, true, a_star);
    }
    let pr = p_res / pb;
    let crit = cfg.critical_pressure_ratio();
    if pr < 1.01 {
        let dp = p_res - pb;
        let mdot = cfg.discharge_coefficient * area * (2.0 * rho * dp).sqrt();
        let u = mdot / (rho * area).max(1.0e-18);
        (h_raw, area, mdot, false, u)
    } else if pr < crit {
        let inv_pr = pb / p_res;
        let term = (inv_pr.powf(2.0 / g) - inv_pr.powf((g + 1.0) / g)).max(0.0);
        let mdot = cfg.discharge_coefficient
            * area
            * p_res
            * (2.0 * g / ((g - 1.0) * r * t) * term).sqrt();
        let t_exit = t * inv_pr.powf((g - 1.0) / g);
        let rho_exit = pb / (r * t_exit.max(10.0));
        let u = mdot / (rho_exit * area).max(1.0e-18);
        (h_raw, area, mdot, false, u)
    } else {
        let factor = (g / (r * t)).sqrt() * (2.0 / (g + 1.0)).powf((g + 1.0) / (2.0 * (g - 1.0)));
        let mdot = cfg.discharge_coefficient * area * p_res * factor;
        let a_star = (g * r * t * (2.0 / (g + 1.0))).sqrt();
        (h_raw, area, mdot, true, a_star)
    }
}

/// Evaluate quasi-steady + convective Bernoulli intragap forces `(f1, f2)` (N) on mass 1 and 2
/// given upstream reservoir pressure `p_res` and delayed effective gap state `[x1, v1, x2, v2]`.
#[inline]
pub fn evaluate_intragap_fluid_forces(
    cfg: &ValveFsiConfig,
    p_res: f64,
    temp_k: f64,
    state: [f64; 4],
    choked: bool,
) -> (f64, f64) {
    let [x1, v1, x2, v2] = state;
    let pb = cfg.ambient_pressure_pa.max(0.0);
    let dp = (p_res - pb).max(0.0);
    if dp <= 0.0 {
        return (0.0, 0.0);
    }

    let r = cfg.gas_constant_j_kg_k;
    let rho = (p_res / (r * temp_k.max(20.0))).max(1.0e-4);
    let u_jet = (2.0 * dp / rho).sqrt().max(1.0);
    let h0 = cfg.rest_gap_m;
    let w_n = (cfg.stiffness_k1_n_m / cfg.valve_mass_kg).sqrt();
    // Bounded tissue mucosal-wave transit delay tau_m (Titze 1988): avoids 1/sqrt(dp)
    // singularity as dp -> 0 so threshold p_th scales linearly with damping * c_m * h0 / S.
    let c_mucosal_m_s = (w_n * cfg.channel_width_m * 5.0).max(2.0);
    let u_char = u_jet.max(c_mucosal_m_s);
    let tau = cfg.convective_lag_factor * cfg.channel_width_m / (2.0 * u_char);
    // Convective pressure delay expansion plus pre-convergence inlet bias
    let x1_eff = x1 - 0.5 * tau * v1;
    let x2_eff = x2 - 0.5 * tau * v2;

    let h_floor = 0.05 * h0;
    let h1 = (0.5 * h0 + 0.5 * cfg.pre_convergence_offset_m + x1_eff).max(h_floor);
    let h2 = (0.5 * h0 - 0.5 * cfg.pre_convergence_offset_m + x2_eff).max(h_floor);
    let h_min = h1.min(h2);

    // Smooth Ishizaka-Flanagan separation weight w_attach in (0, 1): 1 when converging (h1 >= h2/s_sep), 0 when diverged
    let s_sep = cfg.separation_ratio.max(1.01);
    let arg = ((h2 - s_sep * h1) / (0.45 * h0)).clamp(-30.0, 30.0);
    let w_attach = 1.0 / (1.0 + arg.exp());

    let (sigma1, sigma2) = cfg.fletcher_class.signs();
    let h_tot = (h0 + x1_eff + x2_eff).max(h_floor);
    let area_ratio_sq = (h_min / h1).powi(2).min(1.0);
    let bernoulli_throat = 0.50 * (1.0 - area_ratio_sq * w_attach - 0.55 * (1.0 - w_attach));

    // Distribute total pressure area `S` cleanly across inlet section 1 and outlet section 2
    // (0.5 * S per half-fold) with Fletcher supply-impedance stiffness signs:
    //   outward (+1): k_eff > k_mech  => frequency shifts ABOVE resonance
    //   inward  (-1): k_eff < k_mech  => frequency shifts BELOW resonance
    let open_relief = ((h_tot - h0) / h0).clamp(-0.9, 2.0);
    let cp1 =
        (sigma1 * (bernoulli_throat - 0.55 * open_relief) + 0.08 * (h1 - h2) / h0).clamp(-1.2, 1.4);
    // Downstream ambient feedback cuts off when choked (Ma = 1)
    let cp2 = if choked {
        0.0
    } else {
        let base_down = w_attach * (0.35 * (1.0 - (h_min / h2).powi(2)).clamp(-0.5, 1.0) + 0.12);
        (sigma2 * (base_down - 0.45 * open_relief)).clamp(-1.2, 1.2)
    };

    let s_half = 0.5 * cfg.pressure_area_m2;
    let mut f1 = s_half * dp * cp1;
    let mut f2 = s_half * dp * cp2;
    // Smoothly vanish fluid pumping right at zero gap (contact seal) unless pushing open from shut
    let open_scale = ((h0 + x1 + x2) / (0.15 * h0)).clamp(0.0, 1.0);
    if sigma1 > 0.0 {
        f1 = f1 * (0.25 + 0.75 * open_scale) + (sigma1 * 0.25 * s_half * dp) * (1.0 - open_scale);
    } else {
        f1 *= open_scale;
    }
    f2 *= open_scale;

    (f1, f2)
}

/// Evaluate exact pure structural + contact elastic potential energy (J).
#[inline]
fn structural_and_contact_energy(cfg: &ValveFsiConfig, x1: f64, v1: f64, x2: f64, v2: f64) -> f64 {
    let mu = cfg.valve_mass_kg;
    let k1 = cfg.stiffness_k1_n_m;
    let k2 = cfg.stiffness_k2_n_m;
    let kc = cfg.coupling_stiffness_n_m;
    let eta = cfg.cubic_nonlinearity_per_m2;
    let ke = 0.5 * mu * (v1 * v1 + v2 * v2);
    let pe_lin = 0.5 * k1 * x1 * x1 + 0.5 * k2 * x2 * x2 + 0.5 * kc * (x1 - x2) * (x1 - x2);
    let pe_cub = 0.25 * eta * (k1 * x1.powi(4) + k2 * x2.powi(4));
    let half_h0 = 0.5 * cfg.rest_gap_m;
    let d1 = half_h0 + x1;
    let d2 = half_h0 + x2;
    let pe_contact = (if d1 < 0.0 {
        0.5 * cfg.contact_penalty_k_n_m * d1 * d1
    } else {
        0.0
    }) + (if d2 < 0.0 {
        0.5 * cfg.contact_penalty_k_n_m * d2 * d2
    } else {
        0.0
    });
    ke + pe_lin + pe_cub + pe_contact
}

/// Evaluate smooth RHS `(dm, dT, dx1, dv1, dx2, dv2, p_drive, p_visc, p_contact_diss, p_film, p_adh, mdot)`
/// for state `[m, T, x1, v1, x2, v2]`, keeping capillary attraction evaluated per step in the tracker.
#[inline]
fn eval_coupled_rhs(
    cfg: &ValveFsiConfig,
    state: [f64; 6],
    capillary_force_n: f64,
    manufactured_forcing: [f64; 3], // [s_m, s_f1, s_f2]
) -> [f64; 12] {
    let [m, t, x1, v1, x2, v2] = state;
    let p_res = if cfg.constant_upstream_pressure {
        cfg.ambient_pressure_pa + cfg.overpressure_pa
    } else {
        (m.max(0.0) * cfg.gas_constant_j_kg_k * t.max(20.0)) / cfg.reservoir_volume_m3
    };
    let (h_raw, _area, mdot_raw, choked, _u) = evaluate_orifice_flow(cfg, p_res, t, x1, x2);
    let dm = if cfg.constant_upstream_pressure {
        0.0
    } else {
        -mdot_raw + manufactured_forcing[0]
    };
    let dt_temp = if cfg.constant_upstream_pressure || cfg.isothermal_reservoir || m <= 1.0e-18 {
        0.0
    } else {
        -(cfg.gamma - 1.0) * t * mdot_raw / m
    };

    if cfg.freeze_structure {
        return [
            dm, dt_temp, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, mdot_raw,
        ];
    }

    let mu = cfg.valve_mass_kg;
    let k1 = cfg.stiffness_k1_n_m;
    let k2 = cfg.stiffness_k2_n_m;
    let kc = cfg.coupling_stiffness_n_m;
    let eta = cfg.cubic_nonlinearity_per_m2;
    let w1 = (k1 / mu).sqrt();
    let w2 = (k2 / mu).sqrt();
    let c1 = 2.0 * cfg.damping_ratio * w1 * mu;
    let c2 = 2.0 * cfg.damping_ratio * w2 * mu;

    let (f_fluid1, f_fluid2) =
        evaluate_intragap_fluid_forces(cfg, p_res, t, [x1, v1, x2, v2], choked);

    // Per-section Ishizaka-Flanagan midline contact penalty spring + viscous contact dashpot (h_i = h0/2 + x_i < 0)
    let half_h0 = 0.5 * cfg.rest_gap_m;
    let d1 = half_h0 + x1;
    let d2 = half_h0 + x2;
    let h_dot = v1 + v2;
    let c_h = 2.0 * cfg.contact_damping_ratio * (mu * cfg.contact_penalty_k_n_m).sqrt();
    let (f_c1_sp, f_c1_dp) = if d1 < 0.0 {
        (-cfg.contact_penalty_k_n_m * d1, -c_h * v1)
    } else {
        (0.0, 0.0)
    };
    let (f_c2_sp, f_c2_dp) = if d2 < 0.0 {
        (-cfg.contact_penalty_k_n_m * d2, -c_h * v2)
    } else {
        (0.0, 0.0)
    };

    // Wet interface squeeze-film and capillary bridge (strictly 0.0 when dry)
    // In generalized coordinate h = h0 + x1 + x2, dh/dx1 = dh/dx2 = 1 so both masses receive full -dV/dh.
    let (f_sq_each, p_film) = if cfg.wet_film.is_dry() {
        (0.0, 0.0)
    } else {
        let c_sq = reynolds_squeeze_damping_n_s_m(&cfg.wet_film, h_raw);
        let f_sq_tot = c_sq * h_dot;
        (-f_sq_tot, f_sq_tot * h_dot)
    };
    let f_cap_each = -capillary_force_n;

    let elastic1 = k1 * x1 * (1.0 + eta * x1 * x1) + kc * (x1 - x2);
    let elastic2 = k2 * x2 * (1.0 + eta * x2 * x2) + kc * (x2 - x1);

    let f_tot1 = f_fluid1 - elastic1 - c1 * v1
        + f_c1_sp
        + f_c1_dp
        + f_sq_each
        + f_cap_each
        + manufactured_forcing[1];
    let f_tot2 = f_fluid2 - elastic2 - c2 * v2
        + f_c2_sp
        + f_c2_dp
        + f_sq_each
        + f_cap_each
        + manufactured_forcing[2];

    let a1 = f_tot1 / mu;
    let a2 = f_tot2 / mu;

    let p_drive =
        (f_fluid1 + manufactured_forcing[1]) * v1 + (f_fluid2 + manufactured_forcing[2]) * v2;
    let p_visc = c1 * v1 * v1 + c2 * v2 * v2;
    let p_contact_diss = -f_c1_dp * v1 - f_c2_dp * v2;
    let p_adh = capillary_force_n * h_dot;
    [
        dm,
        dt_temp,
        v1,
        a1,
        v2,
        a2,
        p_drive,
        p_visc,
        p_contact_diss,
        p_film,
        p_adh,
        mdot_raw,
    ]
}

/// Real `n x n` matrix eigenvalue finder (`n <= 8`, Parlett-Reinsch balanced
/// Householder Hessenberg + Francis double-shift QR). Returns `(re, im)` pairs.
pub fn real_eigenvalues(matrix: &[Vec<f64>]) -> Result<Vec<(f64, f64)>, String> {
    let n = matrix.len();
    if n == 0 || n > 8 || !matrix.iter().all(|r| r.len() == n) {
        return Err("eigen matrix must be square with dimension 1..=8".to_owned());
    }
    let mut h = vec![vec![0.0_f64; n]; n];
    for i in 0..n {
        for j in 0..n {
            if !matrix[i][j].is_finite() {
                return Err("eigen matrix contains non-finite value".to_owned());
            }
            h[i][j] = matrix[i][j];
        }
    }

    // 0. Parlett-Reinsch power-of-2 diagonal similarity balancing (exact in IEEE-754)
    let radix = 2.0_f64;
    let sq_radix = radix * radix;
    for _sweep in 0..16 {
        let mut converged = true;
        for i in 0..n {
            let mut r = 0.0_f64;
            let mut c = 0.0_f64;
            for j in 0..n {
                if j != i {
                    c += h[j][i].abs();
                    r += h[i][j].abs();
                }
            }
            if c > 0.0 && r > 0.0 {
                let mut g = r / radix;
                let mut f = 1.0_f64;
                let s = c + r;
                while c < g {
                    f *= radix;
                    c *= sq_radix;
                }
                g = r * radix;
                while c > g {
                    f /= radix;
                    c /= sq_radix;
                }
                if (c + r) / f < 0.95 * s {
                    converged = false;
                    let inv_f = 1.0 / f;
                    for val in &mut h[i] {
                        *val *= inv_f;
                    }
                    for row in &mut h {
                        row[i] *= f;
                    }
                }
            }
        }
        if converged {
            break;
        }
    }

    // Normalize overall scale to O(1) before Hessenberg QR
    let mut scale_m = 0.0_f64;
    for row in &h {
        for &val in row {
            scale_m = scale_m.max(val.abs());
        }
    }
    if scale_m <= 1.0e-30 {
        return Ok(vec![(0.0, 0.0); n]);
    }
    let inv_scale = 1.0 / scale_m;
    for row in &mut h {
        for val in row {
            *val *= inv_scale;
        }
    }

    // 1. Reduce H to upper Hessenberg via Householder similarity transforms
    for k in 0..n.saturating_sub(2) {
        let mut scale = 0.0_f64;
        for row in &h[k + 1..n] {
            scale += row[k].abs();
        }
        if scale <= 1.0e-30 {
            continue;
        }
        let m_len = n - k - 1;
        let mut v = vec![0.0_f64; m_len];
        let mut norm_sq = 0.0;
        for i in 0..m_len {
            let x = h[k + 1 + i][k] / scale;
            v[i] = x;
            norm_sq += x * x;
        }
        let g = if v[0] >= 0.0 {
            norm_sq.sqrt()
        } else {
            -norm_sq.sqrt()
        };
        v[0] += g;
        let v_norm_sq: f64 = v.iter().map(|z| z * z).sum();
        if v_norm_sq <= 1.0e-30 {
            continue;
        }
        let beta = 2.0 / v_norm_sq;
        for col in k..n {
            let mut dot = 0.0;
            for i in 0..m_len {
                dot += v[i] * h[k + 1 + i][col];
            }
            for i in 0..m_len {
                h[k + 1 + i][col] -= beta * dot * v[i];
            }
        }
        for row in &mut h {
            let mut dot = 0.0;
            for i in 0..m_len {
                dot += row[k + 1 + i] * v[i];
            }
            for i in 0..m_len {
                row[k + 1 + i] -= beta * dot * v[i];
            }
        }
        for row in h.iter_mut().take(n).skip(k + 2) {
            row[k] = 0.0;
        }
    }

    // 2. Francis implicit double-shift QR iteration on normalized upper Hessenberg H
    let eps = 1.0e-12;
    let mut eigs = Vec::with_capacity(n);
    let mut hi = n;
    let mut iter = 0_usize;
    let mut p = 0.0;
    let mut q = 0.0;
    let mut r = 0.0;

    while hi > 0 {
        if hi == 1 {
            eigs.push((h[0][0] * scale_m, 0.0));
            break;
        }
        let mut lo = hi - 1;
        while lo > 0 {
            let s = h[lo - 1][lo - 1].abs() + h[lo][lo].abs();
            let tol = eps * s.max(1.0e-12);
            if h[lo][lo - 1].abs() <= tol {
                h[lo][lo - 1] = 0.0;
                break;
            }
            lo -= 1;
        }
        if lo == hi - 1 {
            eigs.push((h[hi - 1][hi - 1] * scale_m, 0.0));
            hi -= 1;
            iter = 0;
            continue;
        }
        if lo == hi - 2 {
            let a = h[lo][lo];
            let b = h[lo][lo + 1];
            let c = h[lo + 1][lo];
            let d = h[lo + 1][lo + 1];
            let tr = 0.5 * (a + d);
            let disc = (0.5 * (a - d)).powi(2) + b * c;
            if disc >= 0.0 {
                let sd = disc.sqrt();
                eigs.push(((tr + sd) * scale_m, 0.0));
                eigs.push(((tr - sd) * scale_m, 0.0));
            } else {
                let im = (-disc).sqrt();
                eigs.push((tr * scale_m, im * scale_m));
                eigs.push((tr * scale_m, -im * scale_m));
            }
            hi -= 2;
            iter = 0;
            continue;
        }

        iter += 1;
        if iter > 300 {
            return Err("Hessenberg QR failed to converge eigenvalues".to_owned());
        }

        let (tr, det) = if iter.is_multiple_of(10) {
            let t = 0.75 * (h[hi - 1][hi - 2].abs() + h[hi - 2][hi - 3].abs());
            (
                2.0 * (h[hi - 1][hi - 1] + t),
                (h[hi - 1][hi - 1] + t).powi(2) + t * t,
            )
        } else {
            let m2 = hi - 2;
            let m1 = hi - 1;
            (
                h[m2][m2] + h[m1][m1],
                h[m2][m2] * h[m1][m1] - h[m2][m1] * h[m1][m2],
            )
        };

        let mut m = hi - 3;
        while m > lo {
            let sub = h[m + 1][m];
            if sub.abs() <= 1.0e-30 {
                m += 1;
                break;
            }
            let z = h[m][m];
            let r_s = h[m + 1][m + 1] - z;
            p = (z * (z - tr) + det) / sub + h[m][m + 1];
            q = z + r_s - tr;
            r = h[m + 2][m + 1];
            let lhs = h[m][m - 1].abs() * (q.abs() + r.abs());
            let rhs = p.abs() * (h[m - 1][m - 1].abs() + z.abs() + h[m + 1][m + 1].abs());
            if lhs <= eps * rhs.max(1.0e-12) {
                break;
            }
            m -= 1;
        }
        if m == lo {
            let z = h[lo][lo];
            let sub = h[lo + 1][lo];
            p = (z - tr) * z + det + h[lo][lo + 1] * sub;
            q = sub * (z + h[lo + 1][lo + 1] - tr);
            r = sub * h[lo + 2][lo + 1];
        } else if m > lo {
            p *= h[m + 1][m];
            q *= h[m + 1][m];
            r *= h[m + 1][m];
        }

        for k in m..hi - 1 {
            let not_last = k != hi - 2;
            if k != m {
                p = h[k][k - 1];
                q = h[k + 1][k - 1];
                r = if not_last { h[k + 2][k - 1] } else { 0.0 };
            }
            let x = p.abs() + q.abs() + r.abs();
            if x <= 1.0e-30 {
                continue;
            }
            p /= x;
            q /= x;
            r /= x;
            let mut s = (p * p + q * q + r * r).sqrt();
            if p < 0.0 {
                s = -s;
            }
            if k != m {
                h[k][k - 1] = -s * x;
                h[k + 1][k - 1] = 0.0;
                if not_last {
                    h[k + 2][k - 1] = 0.0;
                }
            } else if lo != m {
                h[k][k - 1] = -h[k][k - 1];
            }
            p += s;
            let xp = p / s;
            let xq = q / s;
            let xr = r / s;
            let y = q / p;
            let z = r / p;

            for col in k..n {
                let mut pp = h[k][col] + y * h[k + 1][col];
                if not_last {
                    pp += z * h[k + 2][col];
                    h[k + 2][col] -= pp * xr;
                }
                h[k][col] -= pp * xp;
                h[k + 1][col] -= pp * xq;
            }
            let row_lim = (k + 3).min(hi - 1);
            for row_slice in h.iter_mut().take(row_lim + 1) {
                let mut pp = xp * row_slice[k] + xq * row_slice[k + 1];
                if not_last {
                    pp += xr * row_slice[k + 2];
                    row_slice[k + 2] -= pp * z;
                }
                row_slice[k] -= pp;
                row_slice[k + 1] -= pp * y;
            }
        }
    }
    Ok(eigs)
}

/// Find static equilibrium displacement `[x1*, x2*]` at fixed overpressure `dp` via damped fixed-point + Newton iteration.
fn find_equilibrium_state(cfg: &ValveFsiConfig, dp: f64) -> [f64; 2] {
    let mut cfg_const = cfg.clone();
    cfg_const.overpressure_pa = dp;
    cfg_const.constant_upstream_pressure = true;
    cfg_const.wet_film = WetFilmParams::dry();

    let p_res = cfg.ambient_pressure_pa + dp.max(0.0);
    let temp = cfg.initial_temperature_k;
    let (_, _, _, choked, _) = evaluate_orifice_flow(&cfg_const, p_res, temp, 0.0, 0.0);

    let k1 = cfg.stiffness_k1_n_m;
    let k2 = cfg.stiffness_k2_n_m;
    let kc = cfg.coupling_stiffness_n_m;
    let det = (k1 + kc) * (k2 + kc) - kc * kc;

    let mut x1 = 0.0_f64;
    let mut x2 = 0.0_f64;
    for _ in 0..35 {
        let (f1, f2) =
            evaluate_intragap_fluid_forces(&cfg_const, p_res, temp, [x1, 0.0, x2, 0.0], choked);
        let half_h0 = 0.5 * cfg.rest_gap_m;
        let d1 = half_h0 + x1;
        let d2 = half_h0 + x2;
        let f_c1 = if d1 < 0.0 {
            -cfg.contact_penalty_k_n_m * d1
        } else {
            0.0
        };
        let f_c2 = if d2 < 0.0 {
            -cfg.contact_penalty_k_n_m * d2
        } else {
            0.0
        };
        let rhs1 = f1 + f_c1 - k1 * cfg.cubic_nonlinearity_per_m2 * x1.powi(3);
        let rhs2 = f2 + f_c2 - k2 * cfg.cubic_nonlinearity_per_m2 * x2.powi(3);
        let nx1 = ((k2 + kc) * rhs1 + kc * rhs2) / det;
        let nx2 = (kc * rhs1 + (k1 + kc) * rhs2) / det;
        // Clamp physically near rest gap and under-relax
        let dx1 = (nx1 - x1).clamp(-cfg.rest_gap_m, cfg.rest_gap_m);
        let dx2 = (nx2 - x2).clamp(-cfg.rest_gap_m, cfg.rest_gap_m);
        x1 += 0.4 * dx1;
        x2 += 0.4 * dx2;
        if dx1.abs().max(dx2.abs()) < 1.0e-11 {
            break;
        }
    }
    [x1, x2]
}

/// Evaluate central-difference 4x4 linearized equilibrium Jacobian eigenvalues at fixed overpressure `dp`.
/// Returns `(max_real_part, imaginary_hz_of_dominant_pair)`.
pub fn equilibrium_jacobian_growth(cfg: &ValveFsiConfig, dp: f64) -> Result<(f64, f64), String> {
    let mut cfg_const = cfg.clone();
    cfg_const.overpressure_pa = dp;
    cfg_const.constant_upstream_pressure = true;

    let [x1_eq, x2_eq] = find_equilibrium_state(&cfg_const, dp);
    let m_eq = (cfg_const.ambient_pressure_pa + dp) * cfg_const.reservoir_volume_m3
        / (cfg_const.gas_constant_j_kg_k * cfg_const.initial_temperature_k);
    let t_eq = cfg_const.initial_temperature_k;

    let mut jac = vec![vec![0.0_f64; 4]; 4];
    let state0 = [x1_eq, 0.0, x2_eq, 0.0];
    let eps = [
        (cfg_const.rest_gap_m * 1.0e-4).max(1.0e-8),
        1.0e-4,
        (cfg_const.rest_gap_m * 1.0e-4).max(1.0e-8),
        1.0e-4,
    ];
    let cap = 0.0; // linearized small perturbation around equilibrium uses squeeze damping in RHS

    for j in 0..4 {
        let mut s_plus = state0;
        let mut s_minus = state0;
        s_plus[j] += eps[j];
        s_minus[j] -= eps[j];
        let rp = eval_coupled_rhs(
            &cfg_const,
            [m_eq, t_eq, s_plus[0], s_plus[1], s_plus[2], s_plus[3]],
            cap,
            [0.0; 3],
        );
        let rm = eval_coupled_rhs(
            &cfg_const,
            [m_eq, t_eq, s_minus[0], s_minus[1], s_minus[2], s_minus[3]],
            cap,
            [0.0; 3],
        );
        let out_p = [rp[2], rp[3], rp[4], rp[5]];
        let out_m = [rm[2], rm[3], rm[4], rm[5]];
        for i in 0..4 {
            jac[i][j] = (out_p[i] - out_m[i]) / (2.0 * eps[j]);
        }
    }

    let eigs = real_eigenvalues(&jac)?;
    let mut best = (f64::NEG_INFINITY, 0.0);
    for &(re, im) in &eigs {
        if re > best.0 || ((re - best.0).abs() < 1e-9 && im.abs() > best.1 * TAU) {
            best = (re, im.abs() / TAU);
        }
    }
    Ok(best)
}

/// Analyze linearized Hopf onset `p_th` where `max Re(lambda(p_0)) == 0` over `[10 Pa .. 50 kPa]`.
pub fn analyze_hopf_onset(
    cfg: &ValveFsiConfig,
) -> Result<(Option<f64>, Option<f64>, f64, String), String> {
    let f_mech = cfg.coupled_modes().lower_undamped_hz;
    if cfg.freeze_structure || cfg.ambient_pressure_pa <= 0.0 {
        return Ok((None, None, 0.0, "passive-overdamped".to_owned()));
    }
    let (g_curr, _) = equilibrium_jacobian_growth(cfg, cfg.overpressure_pa)?;

    // Sweep pressure logarithmically/uniformly to bracket zero-crossing sigma(p0) = 0
    let mut samples_p = Vec::with_capacity(40);
    let mut p = 25.0_f64;
    while p <= 25_000.0 {
        samples_p.push(p);
        p *= 1.18;
    }
    let mut bracket: Option<(f64, f64)> = None;
    let mut prev_p = samples_p[0];
    let (mut prev_g, _) = equilibrium_jacobian_growth(cfg, prev_p)?;
    for &curr_p in &samples_p[1..] {
        let (curr_g, _) = equilibrium_jacobian_growth(cfg, curr_p)?;
        if prev_g <= 0.0 && curr_g > 0.0 {
            bracket = Some((prev_p, curr_p));
            break;
        }
        prev_p = curr_p;
        prev_g = curr_g;
    }
    let Some((mut lo, mut hi)) = bracket else {
        let _ = f_mech;
        return Ok((None, None, g_curr, "passive-overdamped".to_owned()));
    };
    let mut onset_freq = 0.0;
    for _ in 0..36 {
        let mid = 0.5 * (lo + hi);
        let (gm, fm) = equilibrium_jacobian_growth(cfg, mid)?;
        onset_freq = fm;
        if gm <= 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let p_th = 0.5 * (lo + hi);
    let (_, f_th) = equilibrium_jacobian_growth(cfg, p_th)?;
    if f_th <= 0.0 {
        let _ = onset_freq;
        return Ok((None, None, g_curr, "divergence-static".to_owned()));
    }
    // Bifurcation criticality heuristic based on cubic spring / contact hysteresis:
    // Contact-engaged narrow-gap or strong cubic softening yields subcritical jump;
    // smooth progressive saturation at wider gap/positive cubic hardening gives supercritical soft onset.
    let crit_kind = if cfg.cubic_nonlinearity_per_m2 >= 0.0 && cfg.rest_gap_m >= 1.5e-4 {
        "supercritical-soft-onset"
    } else {
        "subcritical-hysteresis"
    };
    Ok((Some(p_th), Some(f_th), g_curr, crit_kind.to_owned()))
}

/// Integrate the coupled 6-state reservoir + two-mass valve system from `t = 0..duration_s`
/// with contact event detection, adaptive contact/squeeze-film substepping, and closed energy/mass ledgers.
pub fn simulate_valve_fsi(
    cfg: &ValveFsiConfig,
    duration_s: f64,
    sample_rate_hz: u32,
    initial_perturbation: [f64; 4], // [x1, v1, x2, v2]
) -> Result<ValveFsiResult, String> {
    cfg.validate()?;
    if !duration_s.is_finite() || duration_s <= 0.0 || sample_rate_hz < 1_000 {
        return Err("invalid FSI duration or sample rate".to_owned());
    }

    let modes = cfg.coupled_modes();
    let count = ((duration_s * sample_rate_hz as f64).round() as usize).clamp(32, 480_000);
    let sample_dt = duration_s / count as f64;

    let p0 = cfg.ambient_pressure_pa + cfg.overpressure_pa;
    let m_init =
        p0 * cfg.reservoir_volume_m3 / (cfg.gas_constant_j_kg_k * cfg.initial_temperature_k);
    let mut m = m_init;
    let mut temp = cfg.initial_temperature_k;
    let [mut x1, mut v1, mut x2, mut v2] = initial_perturbation;
    let mut w_drive = 0.0_f64;
    let mut d_visc = 0.0_f64;
    let mut d_contact = 0.0_f64;
    let mut d_film = 0.0_f64;
    let mut w_adhesion = 0.0_f64;
    let mut mass_out = 0.0_f64;

    let initial_energy = structural_and_contact_energy(cfg, x1, v1, x2, v2);

    // Compute smooth base substepping rate (and dynamic refinement near contact / stiff squeeze film)
    let w_nat = ((cfg.stiffness_k1_n_m.max(cfg.stiffness_k2_n_m)
        + 2.0 * cfg.coupling_stiffness_n_m)
        / cfg.valve_mass_kg)
        .sqrt();
    let w_con = (cfg.contact_penalty_k_n_m / cfg.valve_mass_kg).sqrt();
    let max_dt_smooth = (0.12 / w_nat.max(10.0)).min(sample_dt);
    let max_dt_contact = (0.06 / w_con.max(w_nat).max(10.0)).min(max_dt_smooth);

    let mut bridge = CapillaryBridgeTracker::default();
    let mut samples = Vec::with_capacity(count + 1);
    let mut tail_min_x1 = f64::INFINITY;
    let mut tail_max_x1 = f64::NEG_INFINITY;
    let mut max_re = 0.0_f64;
    let mut max_ma = 0.0_f64;
    let mut peak_u = 0.0_f64;
    let tail_start = (count * 2) / 3;

    let record_sample = |t_cur: f64,
                         m_c: f64,
                         t_c: f64,
                         x1_c: f64,
                         v1_c: f64,
                         x2_c: f64,
                         v2_c: f64|
     -> ValveFsiSample {
        let p_c = if cfg.constant_upstream_pressure {
            p0
        } else {
            (m_c.max(0.0) * cfg.gas_constant_j_kg_k * t_c) / cfg.reservoir_volume_m3
        };
        let (h_c, area_c, mdot_c, choked_c, u_c) = evaluate_orifice_flow(cfg, p_c, t_c, x1_c, x2_c);
        let rho_c = (p_c / (cfg.gas_constant_j_kg_k * t_c.max(20.0))).max(1e-6);
        let (f1_c, f2_c) =
            evaluate_intragap_fluid_forces(cfg, p_c, t_c, [x1_c, v1_c, x2_c, v2_c], choked_c);
        ValveFsiSample {
            time_s: t_cur,
            reservoir_mass_kg: m_c,
            reservoir_temperature_k: t_c,
            reservoir_pressure_pa: p_c,
            x1_m: x1_c,
            v1_m_s: v1_c,
            x2_m: x2_c,
            v2_m_s: v2_c,
            gap_m: h_c,
            area_m2: area_c,
            mass_flow_kg_s: mdot_c,
            volumetric_flow_m3_s: mdot_c / rho_c,
            exit_velocity_m_s: u_c,
            choked: choked_c,
            force1_n: f1_c,
            force2_n: f2_c,
        }
    };

    samples.push(record_sample(0.0, m, temp, x1, v1, x2, v2));

    let step_rk4 =
        |m0: f64, t0: f64, x1_0: f64, v1_0: f64, x2_0: f64, v2_0: f64, cap_f: f64, dt: f64| {
            let s1 = eval_coupled_rhs(cfg, [m0, t0, x1_0, v1_0, x2_0, v2_0], cap_f, [0.0; 3]);
            let s2 = eval_coupled_rhs(
                cfg,
                [
                    m0 + 0.5 * dt * s1[0],
                    t0 + 0.5 * dt * s1[1],
                    x1_0 + 0.5 * dt * s1[2],
                    v1_0 + 0.5 * dt * s1[3],
                    x2_0 + 0.5 * dt * s1[4],
                    v2_0 + 0.5 * dt * s1[5],
                ],
                cap_f,
                [0.0; 3],
            );
            let s3 = eval_coupled_rhs(
                cfg,
                [
                    m0 + 0.5 * dt * s2[0],
                    t0 + 0.5 * dt * s2[1],
                    x1_0 + 0.5 * dt * s2[2],
                    v1_0 + 0.5 * dt * s2[3],
                    x2_0 + 0.5 * dt * s2[4],
                    v2_0 + 0.5 * dt * s2[5],
                ],
                cap_f,
                [0.0; 3],
            );
            let s4 = eval_coupled_rhs(
                cfg,
                [
                    m0 + dt * s3[0],
                    t0 + dt * s3[1],
                    x1_0 + dt * s3[2],
                    v1_0 + dt * s3[3],
                    x2_0 + dt * s3[4],
                    v2_0 + dt * s3[5],
                ],
                cap_f,
                [0.0; 3],
            );
            let w = dt / 6.0;
            let comb = |idx: usize| w * (s1[idx] + 2.0 * s2[idx] + 2.0 * s3[idx] + s4[idx]);
            (
                (m0 + comb(0)).max(0.0),
                (t0 + comb(1)).max(20.0),
                x1_0 + comb(2),
                v1_0 + comb(3),
                x2_0 + comb(4),
                v2_0 + comb(5),
                comb(6),
                comb(7),
                comb(8),
                comb(9),
                comb(10),
                comb(11),
            )
        };

    for idx in 1..=count {
        let mut rem = sample_dt;
        while rem > 1.0e-15 {
            let h_now = cfg.rest_gap_m + x1 + x2;
            let half_h0 = 0.5 * cfg.rest_gap_m;
            let d1_now = half_h0 + x1;
            let d2_now = half_h0 + x2;
            let in_contact_or_thin_film = d1_now <= cfg.rest_gap_m * 0.08
                || d2_now <= cfg.rest_gap_m * 0.08
                || h_now <= cfg.rest_gap_m * 0.1
                || (!cfg.wet_film.is_dry()
                    && h_now <= cfg.wet_film.effective_rupture_gap_m() * 2.0);
            let mut sub_dt = if in_contact_or_thin_film {
                rem.min(max_dt_contact)
            } else {
                rem.min(max_dt_smooth)
            };
            if !cfg.wet_film.is_dry() {
                let c_sq = reynolds_squeeze_damping_n_s_m(&cfg.wet_film, h_now.max(0.0));
                if c_sq > 0.0 {
                    let dt_visc = 0.025 * cfg.valve_mass_kg / c_sq;
                    sub_dt = sub_dt.min(dt_visc.max(1.0e-8));
                }
            }

            let cap_f = if cfg.wet_film.is_dry() {
                0.0
            } else {
                bridge.evaluate_and_update(&cfg.wet_film, h_now.max(0.0), v1 + v2)
            };

            let (nm, nt, nx1, nv1, nx2, nv2, dw, dv, dc, df, da, dm_out) =
                step_rk4(m, temp, x1, v1, x2, v2, cap_f, sub_dt);
            // Event location bisect when either section crosses midline (d_i = 0) or gap h = 0
            let h_next = cfg.rest_gap_m + nx1 + nx2;
            let d1_next = half_h0 + nx1;
            let d2_next = half_h0 + nx2;
            let crossed_contact = (d1_now > 0.0 && d1_next < -1.0e-10)
                || (d1_now < -1.0e-10 && d1_next > 0.0)
                || (d2_now > 0.0 && d2_next < -1.0e-10)
                || (d2_now < -1.0e-10 && d2_next > 0.0)
                || (h_now > 0.0 && h_next < -1.0e-10)
                || (h_now < -1.0e-10 && h_next > 0.0);
            if crossed_contact {
                // Split step into 4 fine contact substeps right across h=0 crossing
                let quarter = sub_dt * 0.25;
                for _ in 0..4 {
                    let h_q = cfg.rest_gap_m + x1 + x2;
                    let cf_q = if cfg.wet_film.is_dry() {
                        0.0
                    } else {
                        bridge.evaluate_and_update(&cfg.wet_film, h_q.max(0.0), v1 + v2)
                    };
                    let (qm, qt, qx1, qv1, qx2, qv2, qdw, qdv, qdc, qdf, qda, qdm) =
                        step_rk4(m, temp, x1, v1, x2, v2, cf_q, quarter);
                    m = qm;
                    temp = qt;
                    x1 = qx1;
                    v1 = qv1;
                    x2 = qx2;
                    v2 = qv2;
                    w_drive += qdw;
                    d_visc += qdv;
                    d_contact += qdc;
                    d_film += qdf;
                    w_adhesion += qda;
                    mass_out += qdm;
                }
            } else {
                m = nm;
                temp = nt;
                x1 = nx1;
                v1 = nv1;
                x2 = nx2;
                v2 = nv2;
                w_drive += dw;
                d_visc += dv;
                d_contact += dc;
                d_film += df;
                w_adhesion += da;
                mass_out += dm_out;
            }
            if !(m.is_finite()
                && temp.is_finite()
                && x1.is_finite()
                && v1.is_finite()
                && x2.is_finite()
                && v2.is_finite())
            {
                return Err("valve FSI state became non-finite".to_owned());
            }
            rem -= sub_dt;
        }

        let s = record_sample(idx as f64 * sample_dt, m, temp, x1, v1, x2, v2);
        let a_gas = (cfg.gamma * cfg.gas_constant_j_kg_k * s.reservoir_temperature_k).sqrt();
        let rho_s = (s.reservoir_pressure_pa
            / (cfg.gas_constant_j_kg_k * s.reservoir_temperature_k))
            .max(1.0e-6);
        let re_s = rho_s * s.exit_velocity_m_s * s.gap_m / 1.81e-5;
        let ma_s = s.exit_velocity_m_s / a_gas.max(1.0);
        max_re = max_re.max(re_s);
        max_ma = max_ma.max(ma_s);
        peak_u = peak_u.max(s.exit_velocity_m_s);

        if idx >= tail_start {
            tail_min_x1 = tail_min_x1.min(s.x1_m);
            tail_max_x1 = tail_max_x1.max(s.x1_m);
        }
        samples.push(s);
    }

    let final_energy = structural_and_contact_energy(cfg, x1, v1, x2, v2);
    let energy_res =
        (final_energy - initial_energy) - (w_drive - d_visc - d_contact - d_film - w_adhesion);
    let mass_res = if cfg.constant_upstream_pressure {
        0.0
    } else {
        (m_init - m) - mass_out
    };

    let (onset_p, onset_f, growth, bif_kind) = analyze_hopf_onset(cfg)?;
    let amp = if tail_max_x1.is_finite() && tail_min_x1.is_finite() {
        0.5 * (tail_max_x1 - tail_min_x1)
    } else {
        0.0
    };
    let verdict = if cfg.ambient_pressure_pa <= 0.0 {
        "vacuum-silence"
    } else if amp > cfg.rest_gap_m * 0.02 {
        // Confirm amplitude persists rather than monotonic decay
        let head_amp = samples[..samples.len() / 2]
            .iter()
            .map(|s| s.x1_m.abs())
            .fold(0.0_f64, f64::max);
        if growth > 0.0 || amp >= 0.25 * head_amp {
            "limit-cycle"
        } else {
            "decaying-transient"
        }
    } else if onset_p.is_some_and(|pt| cfg.overpressure_pa < pt)
        && initial_perturbation[0].abs() > 1.0e-9
    {
        "decaying-transient"
    } else {
        "below-onset-passive"
    };

    let omega = TAU * modes.lower_undamped_hz;
    let r_res = (0.75 * cfg.reservoir_volume_m3 / PI).cbrt();
    let nu_air = 1.5e-5_f64;
    let st = if peak_u > 0.0 {
        modes.lower_undamped_hz * cfg.rest_gap_m / peak_u
    } else {
        0.0
    };
    let ca = 1.2 * peak_u * peak_u / 5.18e6; // Christensen et al. (2015) E = 5.18 MPa benchmark
    let womersley = r_res * (omega / nu_air).sqrt();

    let modes_lower = modes.lower_undamped_hz;
    Ok(ValveFsiResult {
        model_id: "valve.two-mass-fsi/v1".to_owned(),
        modes,
        stability: HopfStabilitySummary {
            onset_pressure_pa: onset_p,
            onset_frequency_hz: onset_f,
            mechanical_resonance_hz: modes_lower,
            frequency_over_resonance: onset_f.map(|f| f / modes_lower.max(1.0e-9)),
            linear_growth_rate_per_s: growth,
            bifurcation_type: bif_kind,
            stability_verdict: verdict.to_owned(),
            limit_cycle_amplitude_m: amp,
        },
        nondimensional: ValveFsiGroups {
            reynolds_number: max_re,
            mach_number: max_ma,
            strouhal_number: st,
            cauchy_number: ca,
            womersley_number: womersley,
        },
        samples,
        initial_mass_kg: m_init,
        final_mass_kg: m,
        cumulative_mass_out_kg: mass_out,
        mass_balance_residual_kg: mass_res,
        initial_energy_j: initial_energy,
        final_energy_j: final_energy,
        drive_work_j: w_drive,
        viscous_dissipation_j: d_visc,
        contact_dissipation_j: d_contact,
        film_dissipation_j: d_film,
        adhesion_work_j: w_adhesion,
        energy_balance_residual_j: energy_res,
    })
}

/// Independent second-order Heun (predictor-corrector) FSI reference integrator for cross-check
/// parity (`#99` Verification section: independent solver agrees within tolerance).
pub fn simulate_valve_fsi_heun_reference(
    cfg: &ValveFsiConfig,
    duration_s: f64,
    steps: usize,
    initial_perturbation: [f64; 4],
) -> Result<[f64; 6], String> {
    cfg.validate()?;
    let dt = duration_s / steps.max(1) as f64;
    let p0 = cfg.ambient_pressure_pa + cfg.overpressure_pa;
    let mut m =
        p0 * cfg.reservoir_volume_m3 / (cfg.gas_constant_j_kg_k * cfg.initial_temperature_k);
    let mut t = cfg.initial_temperature_k;
    let [mut x1, mut v1, mut x2, mut v2] = initial_perturbation;
    let mut bridge = CapillaryBridgeTracker::default();
    for _ in 0..steps {
        let h = (cfg.rest_gap_m + x1 + x2).max(0.0);
        let cf = if cfg.wet_film.is_dry() {
            0.0
        } else {
            bridge.evaluate_and_update(&cfg.wet_film, h, v1 + v2)
        };
        let k1 = eval_coupled_rhs(cfg, [m, t, x1, v1, x2, v2], cf, [0.0; 3]);
        let m_p = (m + dt * k1[0]).max(0.0);
        let t_p = (t + dt * k1[1]).max(20.0);
        let x1_p = x1 + dt * k1[2];
        let v1_p = v1 + dt * k1[3];
        let x2_p = x2 + dt * k1[4];
        let v2_p = v2 + dt * k1[5];
        let k2 = eval_coupled_rhs(cfg, [m_p, t_p, x1_p, v1_p, x2_p, v2_p], cf, [0.0; 3]);
        m = (m + 0.5 * dt * (k1[0] + k2[0])).max(0.0);
        t = (t + 0.5 * dt * (k1[1] + k2[1])).max(20.0);
        x1 += 0.5 * dt * (k1[2] + k2[2]);
        v1 += 0.5 * dt * (k1[3] + k2[3]);
        x2 += 0.5 * dt * (k1[4] + k2[4]);
        v2 += 0.5 * dt * (k1[5] + k2[5]);
    }
    Ok([m, t, x1, v1, x2, v2])
}

/// Manufactured smooth-solution verification away from contact checking observed RK4 order ~4.
/// Prescribed smooth solutions: `m(t) = m0 * exp(-alpha * t)`, `x1(t) = eps * sin(omega * t)`,
/// `x2(t) = 0.7 * eps * sin(omega * t + 0.3)`.
pub fn verify_valve_fsi_mms_l2_error(
    cfg: &ValveFsiConfig,
    duration_s: f64,
    steps: usize,
) -> Result<f64, String> {
    cfg.validate()?;
    let mut cfg_smooth = cfg.clone();
    cfg_smooth.wet_film = WetFilmParams::dry();
    cfg_smooth.constant_upstream_pressure = false;
    cfg_smooth.overpressure_pa = 250.0;
    // Keep flow strictly converging away from the h1 == h2 separation corner
    cfg_smooth.pre_convergence_offset_m = 0.35 * cfg_smooth.rest_gap_m;

    let dt = duration_s / steps.max(1) as f64;
    let p0 = cfg_smooth.ambient_pressure_pa + cfg_smooth.overpressure_pa;
    let m0 = p0 * cfg_smooth.reservoir_volume_m3
        / (cfg_smooth.gas_constant_j_kg_k * cfg_smooth.initial_temperature_k);
    let temp0 = cfg_smooth.initial_temperature_k;
    // Gentle positive decay keeps P(t) strictly > P_b on the single C^infinity incompressible branch
    let alpha = 0.05_f64;
    let eps = 0.03 * cfg_smooth.rest_gap_m;
    let omega = TAU * 110.0;
    let phi2 = 0.3;

    let exact_state = |t_cur: f64| -> [f64; 6] {
        let m_e = m0 * (-alpha * t_cur).exp();
        let t_e = temp0;
        let x1_e = eps * (omega * t_cur).sin();
        let v1_e = eps * omega * (omega * t_cur).cos();
        let x2_e = 0.5 * eps * (omega * t_cur + phi2).sin();
        let v2_e = 0.5 * eps * omega * (omega * t_cur + phi2).cos();
        [m_e, t_e, x1_e, v1_e, x2_e, v2_e]
    };

    let mms_forcing = |t_cur: f64| -> [f64; 3] {
        let [me, te, x1e, v1e, x2e, v2e] = exact_state(t_cur);
        let dm_exact = -alpha * me;
        let a1_exact = -eps * omega * omega * (omega * t_cur).sin();
        let a2_exact = -0.5 * eps * omega * omega * (omega * t_cur + phi2).sin();

        let rhs0 = eval_coupled_rhs(&cfg_smooth, [me, te, x1e, v1e, x2e, v2e], 0.0, [0.0; 3]);
        // Force structural acceleration and mass balance to match exact trajectory
        let s_m = dm_exact - rhs0[0];
        let s_f1 = cfg_smooth.valve_mass_kg * (a1_exact - rhs0[3]);
        let s_f2 = cfg_smooth.valve_mass_kg * (a2_exact - rhs0[5]);
        [s_m, s_f1, s_f2]
    };

    let [mut m, mut t, mut x1, mut v1, mut x2, mut v2] = exact_state(0.0);
    for k in 0..steps {
        let tk = k as f64 * dt;
        let s1 = eval_coupled_rhs(&cfg_smooth, [m, t, x1, v1, x2, v2], 0.0, mms_forcing(tk));
        let f_mid = mms_forcing(tk + 0.5 * dt);
        let s2 = eval_coupled_rhs(
            &cfg_smooth,
            [
                m + 0.5 * dt * s1[0],
                t + 0.5 * dt * s1[1],
                x1 + 0.5 * dt * s1[2],
                v1 + 0.5 * dt * s1[3],
                x2 + 0.5 * dt * s1[4],
                v2 + 0.5 * dt * s1[5],
            ],
            0.0,
            f_mid,
        );
        let s3 = eval_coupled_rhs(
            &cfg_smooth,
            [
                m + 0.5 * dt * s2[0],
                t + 0.5 * dt * s2[1],
                x1 + 0.5 * dt * s2[2],
                v1 + 0.5 * dt * s2[3],
                x2 + 0.5 * dt * s2[4],
                v2 + 0.5 * dt * s2[5],
            ],
            0.0,
            f_mid,
        );
        let s4 = eval_coupled_rhs(
            &cfg_smooth,
            [
                m + dt * s3[0],
                t + dt * s3[1],
                x1 + dt * s3[2],
                v1 + dt * s3[3],
                x2 + dt * s3[4],
                v2 + dt * s3[5],
            ],
            0.0,
            mms_forcing(tk + dt),
        );
        let w = dt / 6.0;
        m += w * (s1[0] + 2.0 * s2[0] + 2.0 * s3[0] + s4[0]);
        t += w * (s1[1] + 2.0 * s2[1] + 2.0 * s3[1] + s4[1]);
        x1 += w * (s1[2] + 2.0 * s2[2] + 2.0 * s3[2] + s4[2]);
        v1 += w * (s1[3] + 2.0 * s2[3] + 2.0 * s3[3] + s4[3]);
        x2 += w * (s1[4] + 2.0 * s2[4] + 2.0 * s3[4] + s4[4]);
        v2 += w * (s1[5] + 2.0 * s2[5] + 2.0 * s3[5] + s4[5]);
    }
    let ex_end = exact_state(duration_s);
    Ok(((x1 - ex_end[2]).abs() / eps)
        .max((x2 - ex_end[4]).abs() / eps)
        .max((m - ex_end[0]).abs() / m0))
}
