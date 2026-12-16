//! Aerospace De Laval converging-diverging nozzle, Rankine-Hugoniot normal shock,
//! Prandtl-Meyer expansion, Redlich-Kwong real-gas compressibility, and
//! Tsiolkovsky / Hohmann orbital mechanics solver (`#![forbid(unsafe_code)]`,
//! zero external crates).
//!
//! All solvers report explicit assumptions (quasi-1D calorically perfect ideal
//! gas with adiabatic normal-shock jumps, Redlich-Kwong cubic EOS departure
//! audit, Keplerian two-body orbital transfers), conservation/entropy residuals,
//! and explicit simulation-only nonclaims (no empirical hardware or biological
//! validation).

use std::f64::consts::PI;

use crate::multiverse::{CODATA_KB_J_K, CODATA_NA_PER_MOL};
use crate::roots::{
    brent_dekker, isentropic_area_ratio, isentropic_pressure_ratio, isentropic_temperature_ratio,
    solve_mach_area,
};

/// Standard Earth gravity `g_0` used in the SI definition of specific impulse `I_sp = v_eff / g_0`.
pub const STANDARD_GRAVITY_M_S2: f64 = 9.806_65;
/// Exact CODATA molar gas constant `R_univ = N_A * k_B` in J/(mol*K).
pub const UNIVERSAL_GAS_CONSTANT_J_MOL_K: f64 = CODATA_NA_PER_MOL * CODATA_KB_J_K;

/// Reference gas critical properties for Redlich-Kwong compressibility audits.
#[derive(Clone, Debug, PartialEq)]
pub struct GasSpecies {
    /// Stable wire identifier (e.g., `"air"`, `"methane-ch4"`, `"helium-he"`).
    pub id: String,
    /// Human-readable label.
    pub display_name: String,
    /// Molar mass in kg/mol.
    pub molar_mass_kg_mol: f64,
    /// Reference heat-capacity ratio `gamma = c_p / c_v`.
    pub gamma: f64,
    /// Critical temperature `T_c` in kelvin.
    pub critical_temperature_k: f64,
    /// Critical pressure `P_c` in pascals.
    pub critical_pressure_pa: f64,
}

/// Curated catalog of 8 aerospace, cryogenic, and laboratory gases.
pub fn builtin_gas_species() -> Vec<GasSpecies> {
    vec![
        GasSpecies {
            id: "air".to_owned(),
            display_name: "Dry Earth Air (N2/O2/Ar)".to_owned(),
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.40,
            critical_temperature_k: 132.53,
            critical_pressure_pa: 3_786_000.0,
        },
        GasSpecies {
            id: "nitrogen-n2".to_owned(),
            display_name: "Nitrogen (N2 cold-gas RCS)".to_owned(),
            molar_mass_kg_mol: 0.028_013_4,
            gamma: 1.40,
            critical_temperature_k: 126.19,
            critical_pressure_pa: 3_395_800.0,
        },
        GasSpecies {
            id: "helium-he".to_owned(),
            display_name: "Helium-4 (Cryogenic / Pressurant)".to_owned(),
            molar_mass_kg_mol: 0.004_002_6,
            gamma: 1.667,
            critical_temperature_k: 5.1953,
            critical_pressure_pa: 227_460.0,
        },
        GasSpecies {
            id: "methane-ch4".to_owned(),
            display_name: "Methane (CH4 / Methalox fuel)".to_owned(),
            molar_mass_kg_mol: 0.016_042_5,
            gamma: 1.305,
            critical_temperature_k: 190.564,
            critical_pressure_pa: 4_599_200.0,
        },
        GasSpecies {
            id: "hydrogen-h2".to_owned(),
            display_name: "Hydrogen (H2 / Nuclear Thermal / Hydrolox)".to_owned(),
            molar_mass_kg_mol: 0.002_015_88,
            gamma: 1.405,
            critical_temperature_k: 33.145,
            critical_pressure_pa: 1_296_400.0,
        },
        GasSpecies {
            id: "co2".to_owned(),
            display_name: "Carbon Dioxide (Mars ISRU / CO2)".to_owned(),
            molar_mass_kg_mol: 0.044_009_5,
            gamma: 1.289,
            critical_temperature_k: 304.128,
            critical_pressure_pa: 7_377_300.0,
        },
        GasSpecies {
            id: "lox-o2".to_owned(),
            display_name: "Oxygen (O2 oxidizer)".to_owned(),
            molar_mass_kg_mol: 0.031_998_8,
            gamma: 1.395,
            critical_temperature_k: 154.581,
            critical_pressure_pa: 5_043_000.0,
        },
        GasSpecies {
            id: "methalox-exhaust".to_owned(),
            display_name: "Methalox Combustion Gas (Effective ~21 g/mol)".to_owned(),
            molar_mass_kg_mol: 0.021_0,
            gamma: 1.22,
            critical_temperature_k: 420.0,
            critical_pressure_pa: 12_000_000.0,
        },
    ]
}

/// Look up a built-in gas species by identifier.
pub fn find_gas_species(id: &str) -> Option<GasSpecies> {
    builtin_gas_species().into_iter().find(|g| g.id == id)
}

/// Exact Rankine-Hugoniot normal shock jump relations for calorically perfect gas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalShockResult {
    /// Upstream supersonic Mach number `M_1 >= 1`.
    pub upstream_mach: f64,
    /// Downstream subsonic Mach number `M_2 <= 1`.
    pub downstream_mach: f64,
    /// Static pressure jump `P_2 / P_1 >= 1`.
    pub p2_over_p1: f64,
    /// Static density jump `rho_2 / rho_1 >= 1`.
    pub rho2_over_rho1: f64,
    /// Static temperature jump `T_2 / T_1 >= 1`.
    pub t2_over_t1: f64,
    /// Stagnation pressure recovery `P_02 / P_01 <= 1`.
    pub p02_over_p01: f64,
    /// Dimensionless entropy jump `Delta s / R_s = -ln(P_02 / P_01) >= 0`.
    pub entropy_jump_over_r: f64,
}

/// Evaluate exact Rankine-Hugoniot normal shock jumps for `m1 >= 1.0` and `gamma in [1.05, 2.0]`.
pub fn normal_shock(m1: f64, gamma: f64) -> Result<NormalShockResult, String> {
    if !m1.is_finite() || m1 < 1.0 || m1 > 100.0 {
        return Err("normal shock upstream Mach m1 must be finite in [1.0, 100.0]".to_owned());
    }
    if !gamma.is_finite() || !(1.05..=2.0).contains(&gamma) {
        return Err("gamma must be finite in [1.05, 2.0]".to_owned());
    }
    let m1_sq = m1 * m1;
    let gp1 = gamma + 1.0;
    let gm1 = gamma - 1.0;

    let m2_sq = (1.0 + 0.5 * gm1 * m1_sq) / (gamma * m1_sq - 0.5 * gm1);
    let m2 = m2_sq.max(0.0).sqrt();
    let p2_over_p1 = 1.0 + (2.0 * gamma / gp1) * (m1_sq - 1.0);
    let rho2_over_rho1 = (gp1 * m1_sq) / (2.0 + gm1 * m1_sq);
    let t2_over_t1 = p2_over_p1 / rho2_over_rho1;

    // Evaluate stagnation pressure ratio in log-space for high-Mach stability.
    let term1 = (gp1 * m1_sq) / (gm1 * m1_sq + 2.0);
    let term2 = gp1 / (2.0 * gamma * m1_sq - gm1);
    let ln_p0_ratio = (gamma / gm1) * term1.ln() + (1.0 / gm1) * term2.ln();
    let p02_over_p01 = ln_p0_ratio.exp().clamp(0.0, 1.0);
    let entropy_jump_over_r = (-ln_p0_ratio).max(0.0);

    Ok(NormalShockResult {
        upstream_mach: m1,
        downstream_mach: m2,
        p2_over_p1,
        rho2_over_rho1,
        t2_over_t1,
        p02_over_p01,
        entropy_jump_over_r,
    })
}

/// Exact Prandtl-Meyer expansion angle `nu(M)` in radians for `M >= 1.0`.
pub fn prandtl_meyer_rad(mach: f64, gamma: f64) -> Result<f64, String> {
    if !mach.is_finite() || mach < 1.0 {
        return Err("Prandtl-Meyer Mach must be finite and >= 1.0".to_owned());
    }
    if !gamma.is_finite() || !(1.05..=2.0).contains(&gamma) {
        return Err("gamma must be finite in [1.05, 2.0]".to_owned());
    }
    let ratio = (gamma + 1.0) / (gamma - 1.0);
    let root = (mach * mach - 1.0).max(0.0).sqrt();
    let nu = ratio.sqrt() * (root / ratio.sqrt()).atan() - root.atan();
    Ok(nu)
}

/// Maximum Prandtl-Meyer turning angle `nu_max` in radians as `M -> infinity`.
pub fn prandtl_meyer_max_rad(gamma: f64) -> f64 {
    0.5 * PI * (((gamma + 1.0) / (gamma - 1.0)).sqrt() - 1.0)
}

/// Redlich-Kwong (1949) cubic EOS real-gas compressibility factor audit.
#[derive(Clone, Debug, PartialEq)]
pub struct RealGasAudit {
    /// Compressibility factor `Z = P v / (R T)` (ideal gas = `1.0`).
    pub compressibility_z: f64,
    /// Percentage departure from ideal gas `100 * (Z - 1)`.
    pub ideal_departure_pct: f64,
    /// Reduced temperature `T / T_c`.
    pub reduced_temperature: f64,
    /// Reduced pressure `P / P_c`.
    pub reduced_pressure: f64,
    /// Cubic equation residual `|Z^3 - Z^2 + (A - B - B^2) Z - A B|`.
    pub cubic_residual: f64,
    /// True when `|Z - 1| > 0.02` (real-gas correction significant).
    pub real_gas_warning: bool,
    /// Explicit physical regime note.
    pub regime_note: String,
}

/// Solve the Redlich-Kwong cubic EOS analytically + Newton polish for thermodynamically stable `Z`.
///
/// In the subcritical three-real-root region, selects the lower-fugacity phase root
/// (`ln phi(Z) = Z - 1 - ln(Z - B) - (A / B) * ln(1 + B / Z)`), preventing metastable
/// vapor-branch selection and spinodal jump discontinuities.
pub fn redlich_kwong_compressibility(
    temperature_k: f64,
    pressure_pa: f64,
    tc_k: f64,
    pc_pa: f64,
) -> Result<RealGasAudit, String> {
    if !temperature_k.is_finite() || !(1.0..=1e6).contains(&temperature_k) {
        return Err("temperature_k must be finite in [1, 1e6] K".to_owned());
    }
    if !pressure_pa.is_finite() || !(0.0..=1e11).contains(&pressure_pa) {
        return Err("pressure_pa must be finite in [0, 1e11] Pa".to_owned());
    }
    if !tc_k.is_finite()
        || !(1.0..=1e5).contains(&tc_k)
        || !pc_pa.is_finite()
        || !(1e3..=1e10).contains(&pc_pa)
    {
        return Err(
            "critical properties T_c in [1, 1e5] K and P_c in [1e3, 1e10] Pa required".to_owned(),
        );
    }

    let tr = temperature_k / tc_k;
    let pr = pressure_pa / pc_pa;

    if pressure_pa == 0.0 {
        return Ok(RealGasAudit {
            compressibility_z: 1.0,
            ideal_departure_pct: 0.0,
            reduced_temperature: tr,
            reduced_pressure: 0.0,
            cubic_residual: 0.0,
            real_gas_warning: false,
            regime_note: "zero-pressure ideal limit (Z = 1.0000)".to_owned(),
        });
    }

    // Dimensionless Redlich-Kwong coefficients.
    let a_rk = 0.427_48 * pr / tr.powf(2.5);
    let b_rk = 0.086_64 * pr / tr;
    if !a_rk.is_finite() || !b_rk.is_finite() {
        return Err("Redlich-Kwong reduced parameters overflowed finite bounds".to_owned());
    }

    // Cubic: Z^3 + c2*Z^2 + c1*Z + c0 = 0
    let c2 = -1.0;
    let c1 = a_rk - b_rk - b_rk * b_rk;
    let c0 = -a_rk * b_rk;

    // Depressed cubic t^3 + p*t + q = 0 with Z = t - c2/3 = t + 1/3
    let p = c1 - (c2 * c2) / 3.0;
    let q = (2.0 * c2 * c2 * c2) / 27.0 - (c2 * c1) / 3.0 + c0;
    let disc = 0.25 * q * q + (p * p * p) / 27.0;
    if !p.is_finite() || !q.is_finite() || !disc.is_finite() {
        return Err("Redlich-Kwong cubic discriminant overflowed finite bounds".to_owned());
    }

    let f = |x: f64| ((x + c2) * x + c1) * x + c0;
    let df = |x: f64| (3.0 * x + 2.0 * c2) * x + c1;
    let polish = |mut root: f64| -> f64 {
        if !root.is_finite() || root <= b_rk {
            return root;
        }
        for _ in 0..10 {
            let fx = f(root);
            let dfx = df(root);
            if !fx.is_finite() || !dfx.is_finite() || dfx.abs() < 1e-18 || fx.abs() < 1e-15 {
                break;
            }
            let next = root - fx / dfx;
            if next.is_finite() && next > b_rk && f(next).abs() <= fx.abs() {
                root = next;
            } else {
                break;
            }
        }
        root
    };

    let mut z = if disc >= 0.0 {
        let s = disc.sqrt();
        let u = (-0.5 * q + s).cbrt();
        let v = (-0.5 * q - s).cbrt();
        polish(u + v - c2 / 3.0)
    } else {
        // Three distinct real roots: select the thermodynamically stable phase (minimum fugacity).
        let r = (-p / 3.0).max(0.0).sqrt();
        let cos_arg = (-0.5 * q / (r * r * r)).clamp(-1.0, 1.0);
        let phi = cos_arg.acos();
        let mut roots = [
            2.0 * r * (phi / 3.0).cos() - c2 / 3.0,
            2.0 * r * ((phi + 2.0 * PI) / 3.0).cos() - c2 / 3.0,
            2.0 * r * ((phi + 4.0 * PI) / 3.0).cos() - c2 / 3.0,
        ];
        roots.sort_by(|a, b| a.total_cmp(b));
        let z_lo = polish(roots[0]);
        let z_hi = polish(roots[2]);
        if z_lo.is_finite() && z_hi.is_finite() && z_lo > b_rk && z_hi > b_rk && b_rk > 0.0 {
            let ln_phi =
                |zv: f64| zv - 1.0 - (zv - b_rk).ln() - (a_rk / b_rk) * (1.0 + b_rk / zv).ln();
            let lp_lo = ln_phi(z_lo);
            let lp_hi = ln_phi(z_hi);
            if lp_lo.is_finite() && lp_hi.is_finite() && lp_lo < lp_hi {
                z_lo
            } else {
                z_hi
            }
        } else {
            z_hi
        }
    };

    // Guard physical covolume bound Z > b_rk and polish if single-root fallback needed.
    if !z.is_finite() || z <= b_rk {
        z = polish((b_rk + 1.0).max(1.0));
    }
    let residual = f(z).abs();
    let tol = 1e-6 * z.abs().powi(3).max(1.0);
    if !z.is_finite() || z <= b_rk || !residual.is_finite() || residual > tol {
        return Err(
            "Redlich-Kwong cubic solver failed to converge within finite physical bounds"
                .to_owned(),
        );
    }
    let ideal_departure_pct = (z - 1.0) * 100.0;
    let near_dome = tr < 1.0 && pr > 0.1;
    let real_gas_warning = (z - 1.0).abs() > 0.02 || near_dome;
    let regime_note = if near_dome {
        format!(
            "subcritical_high_pressure_warning: T_r = {tr:.2} < 1, P_r = {pr:.2} (near two-phase dome; ideal-gas nozzle assumptions require real-fluid EOS)"
        )
    } else if (z - 1.0).abs() > 0.02 {
        format!(
            "real_gas_departure: Z = {z:.4} ({ideal_departure_pct:+.2}% from ideal gas at T_r = {tr:.2}, P_r = {pr:.2})"
        )
    } else {
        format!("ideal_gas_accurate: Z = {z:.4} ({ideal_departure_pct:+.2}% departure)")
    };

    Ok(RealGasAudit {
        compressibility_z: z,
        ideal_departure_pct,
        reduced_temperature: tr,
        reduced_pressure: pr,
        cubic_residual: residual,
        real_gas_warning,
        regime_note,
    })
}

/// Operating regime of a converging-diverging De Laval nozzle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NozzleRegime {
    /// Back pressure `>=` chamber stagnation pressure: zero forward flow.
    NoFlow,
    /// Unchoked subsonic Venturi flow throughout converging and diverging sections.
    SubsonicVenturi,
    /// Choked throat with a stationary normal shock inside the diverging section.
    ShockInsideNozzle,
    /// Supersonic nozzle exit with `P_e < P_b` (external oblique compression shocks).
    OverexpandedExternalOblique,
    /// Supersonic design point `P_e == P_b` (maximum `C_F` for given pressure ratio).
    PerfectlyExpanded,
    /// Supersonic nozzle exit with `P_e > P_b` (external Prandtl-Meyer expansion fans).
    UnderexpandedPrandtlMeyer,
}

impl NozzleRegime {
    /// Wire-stable regime token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoFlow => "no-flow",
            Self::SubsonicVenturi => "subsonic-venturi",
            Self::ShockInsideNozzle => "shock-inside-nozzle",
            Self::OverexpandedExternalOblique => "overexpanded-external-oblique",
            Self::PerfectlyExpanded => "perfectly-expanded",
            Self::UnderexpandedPrandtlMeyer => "underexpanded-prandtl-meyer",
        }
    }
}

/// Validated De Laval nozzle operating point specification.
#[derive(Clone, Debug, PartialEq)]
pub struct NozzleSpec {
    /// Human-readable scenario identifier.
    pub id: String,
    /// Display title.
    pub display_name: String,
    /// Gas species identifier (used for real-gas critical properties when known).
    pub gas_id: String,
    /// Molar mass in kg/mol.
    pub molar_mass_kg_mol: f64,
    /// Heat-capacity ratio `gamma`.
    pub gamma: f64,
    /// Optional critical temperature `T_c` (K) for Redlich-Kwong audit.
    pub critical_temperature_k: Option<f64>,
    /// Optional critical pressure `P_c` (Pa) for Redlich-Kwong audit.
    pub critical_pressure_pa: Option<f64>,
    /// Chamber stagnation pressure `P_0` (Pa).
    pub chamber_pressure_pa: f64,
    /// Chamber stagnation temperature `T_0` (K).
    pub chamber_temperature_k: f64,
    /// Exterior ambient back pressure `P_b` (Pa, `0.0` for vacuum).
    pub ambient_pressure_pa: f64,
    /// Throat cross-sectional area `A_t` (m^2).
    pub throat_area_m2: f64,
    /// Expansion area ratio `epsilon = A_e / A_t >= 1.0`.
    pub area_ratio: f64,
}

impl NozzleSpec {
    /// Validate all physical inputs within finite safe bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !self.molar_mass_kg_mol.is_finite() || !(0.001..=0.5).contains(&self.molar_mass_kg_mol) {
            return Err("molar_mass_kg_mol must be finite in [0.001, 0.5] kg/mol".to_owned());
        }
        if !self.gamma.is_finite() || !(1.05..=1.8).contains(&self.gamma) {
            return Err("gamma must be finite in [1.05, 1.8]".to_owned());
        }
        if !self.chamber_pressure_pa.is_finite()
            || !(100.0..=1e9).contains(&self.chamber_pressure_pa)
        {
            return Err("chamber_pressure_pa must be finite in [100, 1e9] Pa".to_owned());
        }
        if !self.chamber_temperature_k.is_finite()
            || !(20.0..=10_000.0).contains(&self.chamber_temperature_k)
        {
            return Err("chamber_temperature_k must be finite in [20, 10000] K".to_owned());
        }
        if !self.ambient_pressure_pa.is_finite()
            || self.ambient_pressure_pa < 0.0
            || self.ambient_pressure_pa > 1e9
        {
            return Err("ambient_pressure_pa must be finite in [0, 1e9] Pa".to_owned());
        }
        if !self.throat_area_m2.is_finite() || !(1e-8..=100.0).contains(&self.throat_area_m2) {
            return Err("throat_area_m2 must be finite in [1e-8, 100] m^2".to_owned());
        }
        if !self.area_ratio.is_finite() || !(1.0..=500.0).contains(&self.area_ratio) {
            return Err("area_ratio must be finite in [1.0, 500.0]".to_owned());
        }
        Ok(())
    }
}

/// One axial station along the De Laval nozzle centerline (used for CLI tables and desktop flowfield plots).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NozzleStation {
    /// Normalized axial coordinate `x in [0, 1]` (exact throat at station index `10`, `x = 10/32 = 0.3125`).
    pub x_norm: f64,
    /// Local area ratio `A(x) / A_t >= 1.0`.
    pub area_ratio: f64,
    /// Local Mach number.
    pub mach: f64,
    /// Local static-to-chamber-stagnation pressure ratio `P(x) / P_01`.
    pub p_over_p0: f64,
    /// Local static-to-chamber-stagnation temperature ratio `T(x) / T_0`.
    pub t_over_t0: f64,
}

/// Complete verified quasi-1D De Laval nozzle solution with shock, expansion, thrust, and real-gas ledgers.
#[derive(Clone, Debug, PartialEq)]
pub struct NozzleEvaluation {
    /// Validated input specification.
    pub spec: NozzleSpec,
    /// Derived specific gas constant `R_s` in J/(kg*K).
    pub specific_gas_constant_j_kg_k: f64,
    /// Chamber stagnation sound speed `a_0 = sqrt(gamma * R_s * T_0)` in m/s.
    pub chamber_sound_speed_m_s: f64,
    /// Classified physical nozzle operating regime.
    pub regime: NozzleRegime,
    /// True if the throat is sonically choked (`M_t == 1`).
    pub choked: bool,
    /// Throat Mach number.
    pub throat_mach: f64,
    /// Exit plane Mach number.
    pub exit_mach: f64,
    /// Exit static pressure `P_e` in pascals.
    pub exit_pressure_pa: f64,
    /// Exit static temperature `T_e` in kelvin.
    pub exit_temperature_k: f64,
    /// Exit flow speed `v_e` in m/s.
    pub exit_velocity_m_s: f64,
    /// Mass flow rate `mdot` in kg/s.
    pub mass_flow_kg_s: f64,
    /// Total thrust `F = mdot * v_e + (P_e - P_b) * A_e` in newtons.
    pub thrust_n: f64,
    /// Momentum thrust component `mdot * v_e` in newtons.
    pub momentum_thrust_n: f64,
    /// Pressure thrust component `(P_e - P_b) * A_e` in newtons.
    pub pressure_thrust_n: f64,
    /// Effective exhaust velocity `v_eff = F / mdot` in m/s (0 when no-flow).
    pub effective_exhaust_velocity_m_s: f64,
    /// Specific impulse `I_sp = v_eff / g_0` in seconds.
    pub specific_impulse_s: f64,
    /// Ideal choked characteristic velocity `c* = P_0 * A_t / mdot_choked` in m/s.
    pub characteristic_velocity_c_star_m_s: f64,
    /// Dimensionless thrust coefficient `C_F = F / (P_0 * A_t)`.
    pub thrust_coefficient_cf: f64,
    /// Exact design supersonic Mach at `epsilon` (`1.0` when `epsilon == 1`).
    pub design_exit_mach: f64,
    /// Exact design exit pressure `P_design` in pascals.
    pub design_exit_pressure_pa: f64,
    /// Subsonic throat-choking threshold pressure `P_sub` in pascals.
    pub subsonic_choke_pressure_pa: f64,
    /// Exit-plane normal shock threshold pressure `P_shock_exit` in pascals.
    pub exit_shock_pressure_pa: f64,
    /// Standing normal shock location `A_s / A_t` inside diverging nozzle (if `ShockInsideNozzle`).
    pub shock_area_ratio: Option<f64>,
    /// Normal shock details (if `ShockInsideNozzle`).
    pub shock: Option<NormalShockResult>,
    /// External Prandtl-Meyer plume expansion turning angle in degrees (if `UnderexpandedPrandtlMeyer`).
    pub prandtl_meyer_turn_deg: Option<f64>,
    /// True when overexpanded `P_e / P_b < 0.35` (Summerfield flow separation risk).
    pub summerfield_separation_warning: bool,
    /// Relative continuity residual `|mdot_throat - mdot_exit| / max(mdot, 1e-30)`.
    pub mass_continuity_residual_rel: f64,
    /// Dimensionless entropy production `Delta s / R_s >= 0`.
    pub entropy_jump_over_r: f64,
    /// Optional Redlich-Kwong real-gas compressibility audit at chamber state `(P_0, T_0)`.
    pub real_gas_chamber: Option<RealGasAudit>,
    /// 33 axial centerline stations from inlet (`x=0`) through throat (`x=0.30`) to exit (`x=1.0`).
    pub axial_profile: Vec<NozzleStation>,
    /// Diagnostic warnings and nonclaim notices.
    pub notes: Vec<String>,
}

/// Curated aerospace, cryogenic, and KSP-style De Laval nozzle showcase scenarios.
pub fn builtin_nozzle_scenarios() -> Vec<NozzleSpec> {
    let air = find_gas_species("air").expect("air");
    let n2 = find_gas_species("nitrogen-n2").expect("nitrogen-n2");
    let methalox = find_gas_species("methalox-exhaust").expect("methalox-exhaust");
    let he = find_gas_species("helium-he").expect("helium-he");
    let h2 = find_gas_species("hydrogen-h2").expect("hydrogen-h2");
    let co2 = find_gas_species("co2").expect("co2");

    vec![
        NozzleSpec {
            id: "earth-bench-de-laval".to_owned(),
            display_name: "Earth Lab Cold-Air Micro-Nozzle (Perfectly Expanded)".to_owned(),
            gas_id: air.id.clone(),
            molar_mass_kg_mol: air.molar_mass_kg_mol,
            gamma: air.gamma,
            critical_temperature_k: Some(air.critical_temperature_k),
            critical_pressure_pa: Some(air.critical_pressure_pa),
            chamber_pressure_pa: 792_800.0, // ~7.824 * 101325 -> near design for eps=1.6875 (Ma=2.0)
            chamber_temperature_k: 293.15,
            ambient_pressure_pa: 101_325.0,
            throat_area_m2: 1.0e-6, // 1 mm^2 bench throat
            area_ratio: 1.687_5,    // Exact Ma=2.0 area ratio for gamma=1.4!
        },
        NozzleSpec {
            id: "shock-inside-bell".to_owned(),
            display_name: "Overexpanded Bell with Standing Normal Shock Inside Nozzle".to_owned(),
            gas_id: air.id.clone(),
            molar_mass_kg_mol: air.molar_mass_kg_mol,
            gamma: air.gamma,
            critical_temperature_k: Some(air.critical_temperature_k),
            critical_pressure_pa: Some(air.critical_pressure_pa),
            chamber_pressure_pa: 160_000.0, // P_b/P0 = 0.633 squarely between P_shock_exit/P0 (0.437) and P_sub/P0 (0.961)
            chamber_temperature_k: 300.0,
            ambient_pressure_pa: 101_325.0,
            throat_area_m2: 1.0e-4,
            area_ratio: 2.5,
        },
        NozzleSpec {
            id: "sea-level-methalox-booster".to_owned(),
            display_name: "Sea-Level Methalox Booster (30 MPa, eps=35)".to_owned(),
            gas_id: methalox.id.clone(),
            molar_mass_kg_mol: methalox.molar_mass_kg_mol,
            gamma: methalox.gamma,
            critical_temperature_k: Some(methalox.critical_temperature_k),
            critical_pressure_pa: Some(methalox.critical_pressure_pa),
            chamber_pressure_pa: 30_000_000.0,
            chamber_temperature_k: 3_550.0,
            ambient_pressure_pa: 101_325.0,
            throat_area_m2: 0.045,
            area_ratio: 35.0,
        },
        NozzleSpec {
            id: "vacuum-methalox-upper".to_owned(),
            display_name: "Vacuum Methalox Upper Stage (25 MPa, eps=120, Vacuum)".to_owned(),
            gas_id: methalox.id,
            molar_mass_kg_mol: methalox.molar_mass_kg_mol,
            gamma: methalox.gamma,
            critical_temperature_k: Some(methalox.critical_temperature_k),
            critical_pressure_pa: Some(methalox.critical_pressure_pa),
            chamber_pressure_pa: 25_000_000.0,
            chamber_temperature_k: 3_500.0,
            ambient_pressure_pa: 0.0,
            throat_area_m2: 0.032,
            area_ratio: 120.0,
        },
        NozzleSpec {
            id: "iss-cold-gas-rcs".to_owned(),
            display_name: "Orbital Cold-Gas N2 Thruster (Vacuum RCS, eps=50)".to_owned(),
            gas_id: n2.id,
            molar_mass_kg_mol: n2.molar_mass_kg_mol,
            gamma: n2.gamma,
            critical_temperature_k: Some(n2.critical_temperature_k),
            critical_pressure_pa: Some(n2.critical_pressure_pa),
            chamber_pressure_pa: 2_000_000.0,
            chamber_temperature_k: 293.15,
            ambient_pressure_pa: 0.0,
            throat_area_m2: 1.5e-5,
            area_ratio: 50.0,
        },
        NozzleSpec {
            id: "mars-isru-co2-jet".to_owned(),
            display_name: "Mars Jezero Underexpanded CO2 Thruster (610 Pa Ambient)".to_owned(),
            gas_id: co2.id,
            molar_mass_kg_mol: co2.molar_mass_kg_mol,
            gamma: co2.gamma,
            critical_temperature_k: Some(co2.critical_temperature_k),
            critical_pressure_pa: Some(co2.critical_pressure_pa),
            chamber_pressure_pa: 600_000.0,
            chamber_temperature_k: 800.0,
            ambient_pressure_pa: 610.0,
            throat_area_m2: 2.0e-4,
            area_ratio: 12.0,
        },
        NozzleSpec {
            id: "nuclear-thermal-h2".to_owned(),
            display_name: "Nuclear Thermal H2 Engine (Vacuum, 2800 K, eps=100)".to_owned(),
            gas_id: h2.id,
            molar_mass_kg_mol: h2.molar_mass_kg_mol,
            gamma: h2.gamma,
            critical_temperature_k: Some(h2.critical_temperature_k),
            critical_pressure_pa: Some(h2.critical_pressure_pa),
            chamber_pressure_pa: 6_500_000.0,
            chamber_temperature_k: 2_800.0,
            ambient_pressure_pa: 0.0,
            throat_area_m2: 0.012,
            area_ratio: 100.0,
        },
        NozzleSpec {
            id: "cern-cryo-he-venturi".to_owned(),
            display_name: "Cryogenic Helium Subsonic Venturi Relief (High-Z Real-Gas Check)"
                .to_owned(),
            gas_id: he.id,
            molar_mass_kg_mol: he.molar_mass_kg_mol,
            gamma: he.gamma,
            critical_temperature_k: Some(he.critical_temperature_k),
            critical_pressure_pa: Some(he.critical_pressure_pa),
            chamber_pressure_pa: 300_000.0,
            chamber_temperature_k: 25.0,
            ambient_pressure_pa: 285_000.0,
            throat_area_m2: 5.0e-5,
            area_ratio: 2.0,
        },
    ]
}

/// Look up a built-in De Laval nozzle scenario by identifier.
pub fn find_nozzle_scenario(id: &str) -> Option<NozzleSpec> {
    builtin_nozzle_scenarios().into_iter().find(|s| s.id == id)
}

/// Solve a quasi-1D De Laval nozzle exactly across all 5 physical flow regimes.
pub fn solve_de_laval_nozzle(spec: &NozzleSpec) -> Result<NozzleEvaluation, String> {
    spec.validate()?;

    let g = spec.gamma;
    let gp1 = g + 1.0;
    let gm1 = g - 1.0;
    let r_s = UNIVERSAL_GAS_CONSTANT_J_MOL_K / spec.molar_mass_kg_mol;
    let p0 = spec.chamber_pressure_pa;
    let t0 = spec.chamber_temperature_k;
    let pb = spec.ambient_pressure_pa;
    let a_t = spec.throat_area_m2;
    let eps = spec.area_ratio;
    let a_e = a_t * eps;
    let a0 = (g * r_s * t0).sqrt();

    let gamma_factor = (2.0 / gp1).powf(gp1 / (2.0 * gm1));
    let c_star_ideal = (r_s * t0 / g).sqrt() / gamma_factor;
    let mdot_choked = (p0 * a_t / (r_s * t0).sqrt()) * g.sqrt() * gamma_factor;

    // Exact design & regime threshold pressures at exit area ratio `eps`.
    let (m_sub_exit, m_sup_exit) = if (eps - 1.0).abs() <= 1e-12 {
        (1.0, 1.0)
    } else {
        let sol = solve_mach_area(eps, g)?;
        let m_sub = sol
            .branches
            .iter()
            .find(|b| b.branch == "subsonic")
            .map(|b| b.mach)
            .ok_or_else(|| "missing subsonic Mach-area branch".to_owned())?;
        let m_sup = sol
            .branches
            .iter()
            .find(|b| b.branch == "supersonic")
            .map(|b| b.mach)
            .ok_or_else(|| "missing supersonic Mach-area branch".to_owned())?;
        (m_sub, m_sup)
    };

    let p_sub = p0 * isentropic_pressure_ratio(m_sub_exit, g);
    let p_design = p0 * isentropic_pressure_ratio(m_sup_exit, g);
    let ns_at_exit = normal_shock(m_sup_exit, g)?;
    let p_shock_exit = p_design * ns_at_exit.p2_over_p1;

    // Real-gas Redlich-Kwong compressibility audit at chamber state (if critical constants provided).
    let real_gas_chamber = match (spec.critical_temperature_k, spec.critical_pressure_pa) {
        (Some(tc), Some(pc)) => Some(redlich_kwong_compressibility(t0, p0, tc, pc)?),
        _ => None,
    };

    let mut notes = Vec::new();
    if let Some(ref rg) = real_gas_chamber
        && rg.real_gas_warning
    {
        notes.push(rg.regime_note.clone());
    }

    let (
        regime,
        choked,
        throat_mach,
        exit_mach,
        exit_pressure_pa,
        p0_exit,
        shock_area_ratio,
        shock_opt,
        pm_turn_deg,
        summerfield_warn,
    ) = if pb >= p0 {
        notes.push("ambient_back_pressure >= chamber_pressure: zero forward discharge".to_owned());
        (
            NozzleRegime::NoFlow,
            false,
            0.0,
            0.0,
            pb,
            p0,
            None,
            None,
            None,
            false,
        )
    } else if pb > p_sub * (1.0 + 1e-12) {
        // Strictly unchoked subsonic Venturi throughout.
        let pr = pb / p0;
        let m_e = ((2.0 / gm1) * (pr.powf(-gm1 / g) - 1.0)).max(0.0).sqrt();
        let m_t = if (eps - 1.0).abs() <= 1e-12 || m_e <= 1e-12 {
            m_e
        } else {
            let a_e_over_astar = isentropic_area_ratio(m_e, g);
            let a_t_over_astar = (a_e_over_astar / eps).max(1.0);
            if a_t_over_astar <= 1.0 + 1e-12 {
                1.0
            } else {
                let s = solve_mach_area(a_t_over_astar, g)?;
                s.branches
                    .iter()
                    .find(|b| b.branch == "subsonic")
                    .map(|b| b.mach)
                    .unwrap_or(m_e)
            }
        };
        (
            NozzleRegime::SubsonicVenturi,
            false,
            m_t,
            m_e,
            pb,
            p0,
            None,
            None,
            None,
            false,
        )
    } else if eps > 1.0 + 1e-12 && pb > p_shock_exit * (1.0 + 1e-12) {
        // Stationary normal shock inside the diverging section!
        // Closed-form exact subsonic exit Mach from P_b * A_e / (P_01 * A_t) = (P_e/P_02)*(A_e/A_2*).
        let phi = (pb * eps) / p0;
        let c_val = gamma_factor / phi;
        let m_e_sq = (-1.0 + (1.0 + 2.0 * gm1 * c_val * c_val).sqrt()) / gm1;
        let m_e = m_e_sq.max(0.0).sqrt();
        let target_p0_ratio = ((pb / p0) / isentropic_pressure_ratio(m_e, g)).clamp(0.0, 1.0);

        let shock_m1 = if target_p0_ratio >= 1.0 - 1e-13 {
            1.0
        } else if target_p0_ratio <= ns_at_exit.p02_over_p01 + 1e-13 {
            m_sup_exit
        } else {
            let (m1_root, _, _, _) = brent_dekker(
                &|m1| {
                    normal_shock(m1, g)
                        .map(|ns| ns.p02_over_p01 - target_p0_ratio)
                        .unwrap_or(f64::NAN)
                },
                1.0,
                m_sup_exit,
                1e-13,
                128,
            )?;
            m1_root
        };
        let ns = normal_shock(shock_m1, g)?;
        let a_s_ratio = isentropic_area_ratio(shock_m1, g).clamp(1.0, eps);
        notes.push(format!(
            "standing_normal_shock: M1 = {shock_m1:.3} -> M2 = {:.3} at A_s/A_t = {a_s_ratio:.3} (P02/P01 = {:.4}, Delta s/R = {:.4})",
            ns.downstream_mach, ns.p02_over_p01, ns.entropy_jump_over_r
        ));
        (
            NozzleRegime::ShockInsideNozzle,
            true,
            1.0,
            m_e,
            pb,
            p0 * ns.p02_over_p01,
            Some(a_s_ratio),
            Some(ns),
            None,
            false,
        )
    } else if pb > 0.0 && (pb - p_design).abs() <= p_design * 1e-4 {
        (
            NozzleRegime::PerfectlyExpanded,
            true,
            1.0,
            m_sup_exit,
            p_design,
            p0,
            None,
            None,
            None,
            false,
        )
    } else if pb > p_design {
        let sep = p_design / pb < 0.35;
        if sep {
            notes.push(format!(
                "summerfield_separation_warning: P_e/P_b = {:.3} < 0.35 (real nozzle boundary layer likely separates before exit)",
                p_design / pb
            ));
        }
        (
            NozzleRegime::OverexpandedExternalOblique,
            true,
            1.0,
            m_sup_exit,
            p_design,
            p0,
            None,
            None,
            None,
            sep,
        )
    } else {
        // Underexpanded (including vacuum pb == 0): external Prandtl-Meyer expansion fan.
        let nu_e = prandtl_meyer_rad(m_sup_exit, g)?;
        let nu_jet = if pb <= 0.0 {
            prandtl_meyer_max_rad(g)
        } else {
            let ln_term = (p0.ln() - pb.ln()) * (gm1 / g);
            if !ln_term.is_finite() || ln_term > 150.0 {
                prandtl_meyer_max_rad(g)
            } else {
                let m_jet_sq = (2.0 / gm1) * (ln_term.exp() - 1.0);
                if !m_jet_sq.is_finite() {
                    prandtl_meyer_max_rad(g)
                } else {
                    prandtl_meyer_rad(m_jet_sq.max(1.0).sqrt(), g)?
                }
            }
        };
        let turn_deg = (nu_jet - nu_e).max(0.0).to_degrees();
        (
            NozzleRegime::UnderexpandedPrandtlMeyer,
            true,
            1.0,
            m_sup_exit,
            p_design,
            p0,
            None,
            None,
            Some(turn_deg),
            false,
        )
    };

    let exit_temperature_k = t0 * isentropic_temperature_ratio(exit_mach, g);
    let a_exit = (g * r_s * exit_temperature_k).sqrt();
    let exit_velocity_m_s = exit_mach * a_exit;

    // Independent exit-plane mass flow vs throat mass flow continuity verification.
    let rho_exit = if exit_pressure_pa > 0.0 {
        exit_pressure_pa / (r_s * exit_temperature_k)
    } else {
        0.0
    };
    let mdot_exit = rho_exit * a_e * exit_velocity_m_s;
    let mass_flow_kg_s = if regime == NozzleRegime::NoFlow {
        0.0
    } else if choked {
        mdot_choked
    } else {
        // Subsonic throat mass flow independently from throat Mach.
        let t_t = t0 * isentropic_temperature_ratio(throat_mach, g);
        let p_t = p0 * isentropic_pressure_ratio(throat_mach, g);
        let rho_t = p_t / (r_s * t_t);
        rho_t * a_t * throat_mach * (g * r_s * t_t).sqrt()
    };
    let mass_continuity_residual_rel = if mass_flow_kg_s > 0.0 {
        (mass_flow_kg_s - mdot_exit).abs() / mass_flow_kg_s
    } else {
        0.0
    };

    let momentum_thrust_n = mass_flow_kg_s * exit_velocity_m_s;
    let pressure_thrust_n = if regime == NozzleRegime::NoFlow {
        0.0
    } else {
        (exit_pressure_pa - pb) * a_e
    };
    let thrust_n = momentum_thrust_n + pressure_thrust_n;
    let effective_exhaust_velocity_m_s = if mass_flow_kg_s > 0.0 {
        thrust_n / mass_flow_kg_s
    } else {
        0.0
    };
    let specific_impulse_s = effective_exhaust_velocity_m_s / STANDARD_GRAVITY_M_S2;
    let thrust_coefficient_cf = thrust_n / (p0 * a_t);
    let entropy_jump_over_r = shock_opt.map(|s| s.entropy_jump_over_r).unwrap_or(0.0);

    if ![
        exit_mach,
        exit_pressure_pa,
        exit_temperature_k,
        exit_velocity_m_s,
        mass_flow_kg_s,
        thrust_n,
        momentum_thrust_n,
        pressure_thrust_n,
        effective_exhaust_velocity_m_s,
        specific_impulse_s,
        c_star_ideal,
        thrust_coefficient_cf,
        mass_continuity_residual_rel,
        entropy_jump_over_r,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err("nozzle solution produced non-finite physical output".to_owned());
    }

    // Build 33-station axial centerline profile (converging inlet x in [0, 0.3125], diverging x in [0.3125, 1.0]).
    // Exact throat station occurs at index 10 (10 / 32 = 0.3125).
    let axial_profile = build_axial_profile(
        g,
        eps,
        regime,
        throat_mach,
        exit_mach,
        p0_exit / p0,
        shock_area_ratio,
    );

    Ok(NozzleEvaluation {
        spec: spec.clone(),
        specific_gas_constant_j_kg_k: r_s,
        chamber_sound_speed_m_s: a0,
        regime,
        choked,
        throat_mach,
        exit_mach,
        exit_pressure_pa,
        exit_temperature_k,
        exit_velocity_m_s,
        mass_flow_kg_s,
        thrust_n,
        momentum_thrust_n,
        pressure_thrust_n,
        effective_exhaust_velocity_m_s,
        specific_impulse_s,
        characteristic_velocity_c_star_m_s: c_star_ideal,
        thrust_coefficient_cf,
        design_exit_mach: m_sup_exit,
        design_exit_pressure_pa: p_design,
        subsonic_choke_pressure_pa: p_sub,
        exit_shock_pressure_pa: p_shock_exit,
        shock_area_ratio,
        shock: shock_opt,
        prandtl_meyer_turn_deg: pm_turn_deg,
        summerfield_separation_warning: summerfield_warn,
        mass_continuity_residual_rel,
        entropy_jump_over_r,
        real_gas_chamber,
        axial_profile,
        notes,
    })
}

fn build_axial_profile(
    gamma: f64,
    eps: f64,
    regime: NozzleRegime,
    throat_mach: f64,
    exit_mach: f64,
    p02_over_p01: f64,
    shock_area_ratio: Option<f64>,
) -> Vec<NozzleStation> {
    const N: usize = 33;
    const X_THROAT: f64 = 10.0 / 32.0;
    let inlet_ar = 2.5_f64.max(eps.min(4.0));
    let mut stations = Vec::with_capacity(N);

    let sub_a_star_over_at = if regime == NozzleRegime::SubsonicVenturi && throat_mach > 1e-9 {
        1.0 / isentropic_area_ratio(throat_mach, gamma)
    } else {
        1.0
    };

    for i in 0..N {
        let x = (i as f64) / ((N - 1) as f64);
        let ar = if x <= X_THROAT {
            let u = 1.0 - x / X_THROAT;
            1.0 + (inlet_ar - 1.0) * u * u
        } else {
            let u = (x - X_THROAT) / (1.0 - X_THROAT);
            // Smooth parabolic bell contour A/A_t from 1.0 to eps.
            let r_e = eps.sqrt();
            let r = 1.0 + (r_e - 1.0) * (1.5 * u - 0.5 * u * u);
            (r * r).clamp(1.0, eps)
        };

        let (mach, p0_scale) = match regime {
            NozzleRegime::NoFlow => (0.0, 1.0),
            NozzleRegime::SubsonicVenturi => {
                if throat_mach <= 1e-9 {
                    (0.0, 1.0)
                } else {
                    let target = (ar / sub_a_star_over_at).max(1.0);
                    let m = if target <= 1.0 + 1e-12 {
                        1.0
                    } else {
                        solve_mach_area(target, gamma)
                            .ok()
                            .and_then(|s| s.branches.into_iter().find(|b| b.branch == "subsonic"))
                            .map(|b| b.mach)
                            .unwrap_or(throat_mach)
                    };
                    (m, 1.0)
                }
            }
            NozzleRegime::ShockInsideNozzle => {
                if x <= X_THROAT {
                    let m = if ar <= 1.0 + 1e-12 {
                        1.0
                    } else {
                        solve_mach_area(ar, gamma)
                            .ok()
                            .and_then(|s| s.branches.into_iter().find(|b| b.branch == "subsonic"))
                            .map(|b| b.mach)
                            .unwrap_or(1.0)
                    };
                    (m, 1.0)
                } else {
                    let s_ar = shock_area_ratio.unwrap_or(eps);
                    if ar < s_ar {
                        let m = solve_mach_area(ar.max(1.0), gamma)
                            .ok()
                            .and_then(|s| s.branches.into_iter().find(|b| b.branch == "supersonic"))
                            .map(|b| b.mach)
                            .unwrap_or(1.0);
                        (m, 1.0)
                    } else {
                        // Downstream of shock: A2* = A_t / (P02/P01) => A / A2* = ar * (P02/P01).
                        let target = (ar * p02_over_p01).max(1.0);
                        let m = if target <= 1.0 + 1e-12 {
                            1.0
                        } else {
                            solve_mach_area(target, gamma)
                                .ok()
                                .and_then(|s| {
                                    s.branches.into_iter().find(|b| b.branch == "subsonic")
                                })
                                .map(|b| b.mach)
                                .unwrap_or(exit_mach)
                        };
                        (m, p02_over_p01)
                    }
                }
            }
            NozzleRegime::OverexpandedExternalOblique
            | NozzleRegime::PerfectlyExpanded
            | NozzleRegime::UnderexpandedPrandtlMeyer => {
                if ar <= 1.0 + 1e-12 {
                    (1.0, 1.0)
                } else {
                    let want = if x < X_THROAT {
                        "subsonic"
                    } else {
                        "supersonic"
                    };
                    let m = solve_mach_area(ar, gamma)
                        .ok()
                        .and_then(|s| s.branches.into_iter().find(|b| b.branch == want))
                        .map(|b| b.mach)
                        .unwrap_or(1.0);
                    (m, 1.0)
                }
            }
        };

        let p_over_p0 = p0_scale * isentropic_pressure_ratio(mach, gamma);
        let t_over_t0 = isentropic_temperature_ratio(mach, gamma);
        stations.push(NozzleStation {
            x_norm: x,
            area_ratio: ar,
            mach,
            p_over_p0,
            t_over_t0,
        });
    }
    stations
}

// ---------------------------------------------------------------------------
// Tsiolkovsky & Hohmann Orbital Mission Mechanics (KSP meets NASA JPL)
// ---------------------------------------------------------------------------

/// Gravitational body definition for Keplerian two-body orbital transfers.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalBody {
    /// Stable identifier.
    pub id: String,
    /// Display name.
    pub display_name: String,
    /// Standard gravitational parameter `mu = G * M` in m^3/s^2.
    pub mu_m3_s2: f64,
    /// Mean equatorial radius in metres.
    pub radius_m: f64,
    /// Default low-orbit starting altitude in metres.
    pub default_low_alt_m: f64,
    /// Default target orbit altitude in metres.
    pub default_target_alt_m: f64,
}

/// Curated catalog of 7 fictional-lab and Solar System orbital bodies.
pub fn builtin_orbital_bodies() -> Vec<OrbitalBody> {
    vec![
        OrbitalBody {
            id: "silt-moonlet".to_owned(),
            display_name: "Silt (F.A.R.T. Lab Fictional Micro-Moon)".to_owned(),
            // Matches Desktop Flight / docs/LAB.md exactly: mu = 0.001 m^3/s^2, R = 10 m,
            // circular speed at r = 20 m is sqrt(0.001 / 20) = 7.071 mm/s.
            mu_m3_s2: 1.0e-3,
            radius_m: 10.0,
            default_low_alt_m: 10.0,    // 20 m orbit radius
            default_target_alt_m: 30.0, // 40 m orbit radius
        },
        OrbitalBody {
            id: "phobos".to_owned(),
            display_name: "Phobos (Mars Inner Moon)".to_owned(),
            mu_m3_s2: 7.112e5,
            radius_m: 11_267.0,
            default_low_alt_m: 5_000.0,
            default_target_alt_m: 25_000.0,
        },
        OrbitalBody {
            id: "deimos".to_owned(),
            display_name: "Deimos (Mars Outer Moon)".to_owned(),
            mu_m3_s2: 9.85e4,
            radius_m: 6_200.0,
            default_low_alt_m: 3_000.0,
            default_target_alt_m: 15_000.0,
        },
        OrbitalBody {
            id: "ceres".to_owned(),
            display_name: "Ceres (Main-Belt Dwarf Planet)".to_owned(),
            mu_m3_s2: 6.263_25e10,
            radius_m: 469_730.0,
            default_low_alt_m: 100_000.0,
            default_target_alt_m: 500_000.0,
        },
        OrbitalBody {
            id: "moon".to_owned(),
            display_name: "Earth's Moon (LLO)".to_owned(),
            mu_m3_s2: 4.904_869_5e12,
            radius_m: 1_737_400.0,
            default_low_alt_m: 100_000.0,
            default_target_alt_m: 1_000_000.0,
        },
        OrbitalBody {
            id: "mars".to_owned(),
            display_name: "Mars (LMO -> Areostationary Transfer)".to_owned(),
            mu_m3_s2: 4.282_837e13,
            radius_m: 3_389_500.0,
            default_low_alt_m: 250_000.0,
            default_target_alt_m: 17_032_000.0,
        },
        OrbitalBody {
            id: "earth".to_owned(),
            display_name: "Earth (LEO -> GEO Transfer)".to_owned(),
            mu_m3_s2: 3.986_004_418e14,
            radius_m: 6_371_000.0,
            default_low_alt_m: 400_000.0,
            default_target_alt_m: 35_786_000.0,
        },
    ]
}

/// Look up an orbital body by identifier.
pub fn find_orbital_body(id: &str) -> Option<OrbitalBody> {
    builtin_orbital_bodies().into_iter().find(|b| b.id == id)
}

/// Input specification for a Tsiolkovsky + Hohmann orbital transfer evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalMissionSpec {
    /// Body identifier (e.g., `"silt-moonlet"`, `"earth"`, `"mars"`).
    pub body_id: String,
    /// Spacecraft dry mass `m_dry` in kg.
    pub dry_mass_kg: f64,
    /// Usable propellant mass `m_prop` in kg.
    pub propellant_mass_kg: f64,
    /// Specific impulse `I_sp` in seconds.
    pub specific_impulse_s: f64,
    /// Optional thrust `F` in newtons (computes TWR and burn time when provided).
    pub thrust_n: Option<f64>,
    /// Starting circular orbit altitude above body surface in metres.
    pub start_altitude_m: f64,
    /// Target circular orbit altitude above body surface in metres.
    pub target_altitude_m: f64,
}

/// Exact Keplerian two-body Hohmann + Tsiolkovsky mission report.
#[derive(Clone, Debug, PartialEq)]
pub struct OrbitalMissionEvaluation {
    /// Gravitational body used.
    pub body: OrbitalBody,
    /// Spacecraft dry mass (kg).
    pub dry_mass_kg: f64,
    /// Spacecraft wet mass `m_dry + m_prop` (kg).
    pub wet_mass_kg: f64,
    /// Mass ratio `m_wet / m_dry`.
    pub mass_ratio: f64,
    /// Available Tsiolkovsky delta-v `I_sp * g_0 * ln(m_wet / m_dry)` (m/s).
    pub delta_v_available_m_s: f64,
    /// Starting circular orbit speed `v_c1` (m/s).
    pub start_circular_speed_m_s: f64,
    /// Target circular orbit speed `v_c2` (m/s).
    pub target_circular_speed_m_s: f64,
    /// Escape speed from starting orbit `v_esc1` (m/s).
    pub start_escape_speed_m_s: f64,
    /// First Hohmann burn `|Delta v_1|` (m/s).
    pub hohmann_dv1_m_s: f64,
    /// Second Hohmann burn `|Delta v_2|` (m/s).
    pub hohmann_dv2_m_s: f64,
    /// Total Hohmann transfer delta-v `dv1 + dv2` (m/s).
    pub hohmann_total_dv_m_s: f64,
    /// Transfer ellipse eccentricity `e_t`.
    pub transfer_eccentricity: f64,
    /// Transfer half-period duration `T_transfer` (s).
    pub transfer_time_s: f64,
    /// Delta-v margin `available - hohmann_total` (m/s).
    pub delta_v_margin_m_s: f64,
    /// True if available Tsiolkovsky delta-v covers the Hohmann transfer.
    pub transfer_feasible: bool,
    /// True if available Tsiolkovsky delta-v can reach escape velocity from the starting orbit.
    pub escape_feasible: bool,
    /// Initial surface-referenced thrust-to-weight ratio (when thrust provided).
    pub initial_twr_surface: Option<f64>,
    /// Full-propellant constant-thrust burn time in seconds (when thrust provided).
    pub full_burn_time_s: Option<f64>,
}

/// Evaluate a Tsiolkovsky rocket equation and two-burn Keplerian Hohmann transfer.
pub fn evaluate_orbital_mission(
    spec: &OrbitalMissionSpec,
) -> Result<OrbitalMissionEvaluation, String> {
    let body = find_orbital_body(&spec.body_id)
        .ok_or_else(|| format!("unknown orbital body '{}'", spec.body_id))?;
    if !spec.dry_mass_kg.is_finite() || !(1e-5..=1e9).contains(&spec.dry_mass_kg) {
        return Err("dry_mass_kg must be finite in [1e-5, 1e9] kg".to_owned());
    }
    if !spec.propellant_mass_kg.is_finite() || !(0.0..=1e10).contains(&spec.propellant_mass_kg) {
        return Err("propellant_mass_kg must be finite in [0, 1e10] kg".to_owned());
    }
    if !spec.specific_impulse_s.is_finite() || !(1.0..=100_000.0).contains(&spec.specific_impulse_s)
    {
        return Err("specific_impulse_s must be finite in [1, 100000] s".to_owned());
    }
    if !spec.start_altitude_m.is_finite() || !(0.0..=1e12).contains(&spec.start_altitude_m) {
        return Err("start_altitude_m must be finite in [0, 1e12] m".to_owned());
    }
    if !spec.target_altitude_m.is_finite() || !(0.0..=1e12).contains(&spec.target_altitude_m) {
        return Err("target_altitude_m must be finite in [0, 1e12] m".to_owned());
    }
    if let Some(f) = spec.thrust_n
        && (!f.is_finite() || !(1e-9..=1e12).contains(&f))
    {
        return Err("thrust_n must be finite in [1e-9, 1e12] N".to_owned());
    }

    let wet_mass_kg = spec.dry_mass_kg + spec.propellant_mass_kg;
    let mass_ratio = wet_mass_kg / spec.dry_mass_kg;
    let v_eff = spec.specific_impulse_s * STANDARD_GRAVITY_M_S2;
    let delta_v_available_m_s = v_eff * mass_ratio.ln();

    let r1 = body.radius_m + spec.start_altitude_m;
    let r2 = body.radius_m + spec.target_altitude_m;
    let mu = body.mu_m3_s2;

    let v_c1 = (mu / r1).sqrt();
    let v_c2 = (mu / r2).sqrt();
    let v_esc1 = (2.0 * mu / r1).sqrt();

    let (
        hohmann_dv1_m_s,
        hohmann_dv2_m_s,
        hohmann_total_dv_m_s,
        transfer_eccentricity,
        transfer_time_s,
    ) = if (r2 - r1).abs() == 0.0 {
        (0.0, 0.0, 0.0, 0.0, 0.0)
    } else {
        let a_t = 0.5 * (r1 + r2);
        let e_t = (r2 - r1).abs() / (r1 + r2);
        let v_t1 = (2.0 * mu * r2 / (r1 * (r1 + r2))).sqrt();
        let v_t2 = (2.0 * mu * r1 / (r2 * (r1 + r2))).sqrt();
        let dv1 = (v_t1 - v_c1).abs();
        let dv2 = (v_c2 - v_t2).abs();
        let t_t = PI * a_t * (a_t / mu).sqrt();
        (dv1, dv2, dv1 + dv2, e_t, t_t)
    };

    let delta_v_margin_m_s = delta_v_available_m_s - hohmann_total_dv_m_s;
    let transfer_feasible = delta_v_margin_m_s >= 0.0;
    let escape_feasible = delta_v_available_m_s >= (v_esc1 - v_c1);

    let g_surface = mu / (body.radius_m * body.radius_m);
    let (initial_twr_surface, full_burn_time_s) = if let Some(f) = spec.thrust_n {
        let twr = f / (wet_mass_kg * g_surface);
        let mdot = f / v_eff;
        let burn_s = spec.propellant_mass_kg / mdot;
        if !twr.is_finite() || !mdot.is_finite() || mdot <= 0.0 || !burn_s.is_finite() {
            return Err("orbital thrust/burn calculation overflowed finite bounds".to_owned());
        }
        (Some(twr), Some(burn_s))
    } else {
        (None, None)
    };

    if ![
        wet_mass_kg,
        mass_ratio,
        delta_v_available_m_s,
        v_c1,
        v_c2,
        v_esc1,
        hohmann_dv1_m_s,
        hohmann_dv2_m_s,
        hohmann_total_dv_m_s,
        transfer_eccentricity,
        transfer_time_s,
        delta_v_margin_m_s,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err("orbital mission calculation produced non-finite output".to_owned());
    }

    Ok(OrbitalMissionEvaluation {
        body,
        dry_mass_kg: spec.dry_mass_kg,
        wet_mass_kg,
        mass_ratio,
        delta_v_available_m_s,
        start_circular_speed_m_s: v_c1,
        target_circular_speed_m_s: v_c2,
        start_escape_speed_m_s: v_esc1,
        hohmann_dv1_m_s,
        hohmann_dv2_m_s,
        hohmann_total_dv_m_s,
        transfer_eccentricity,
        transfer_time_s,
        delta_v_margin_m_s,
        transfer_feasible,
        escape_feasible,
        initial_twr_surface,
        full_burn_time_s,
    })
}
