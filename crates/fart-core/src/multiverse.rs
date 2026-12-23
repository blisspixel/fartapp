//! Multiverse & Fundamental Constants physics engine (`#![forbid(unsafe_code)]`, zero external crates).
//!
//! Defaults to exact CODATA 2018/2022 SI Earth Sea Level constants (`c`, `k_B`, `h`, `G`, `N_A`),
//! while allowing users and researchers to tune fundamental constants, molecular gas properties,
//! ambient pressure/temperature, and gravity across planetary, cryogenic/UHV accelerator, and
//! alternative-universe regimes.
//!
//! Computes exact derived physical scales (Planck length/time/mass/temperature, universal &
//! specific gas constants, thermal de Broglie wavelength, quantum degeneracy `n * lambda_th^3`,
//! hard-sphere mean free path & Chapman-Enskog dynamic viscosity), full dimensionless groups
//! (`Ma`, `Kn`, `Re`, `St`, `Fr`, `beta = v/c`, Lorentz `gamma_L`), and explicit continuum /
//! classical / relativistic-causality validity boundaries (`a_class < c / sqrt(3)`). When the
//! classical continuum assumptions hold, integrates the coupled adaptive blowdown solver using
//! the universe's derived gas state; when they break down (e.g., ultra-high vacuum free-molecular
//! CERN LHC beamlines, Lunar vacuum, quantum degeneracy, or slow-light relativistic violation),
//! reports explicit diagnostics without fabricating continuum predictions.

use std::f64::consts::PI;

use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

use crate::blowdown::simulate_accurate;
use crate::diagnostics::compute_physical_milestones;

/// Exact CODATA 2018/2022 speed of light in vacuum `c` (m/s).
pub const CODATA_C_M_S: f64 = 299_792_458.0;
/// Exact CODATA 2018/2022 Boltzmann constant `k_B` (J/K).
pub const CODATA_KB_J_K: f64 = 1.380_649e-23;
/// Exact CODATA 2018/2022 Planck constant `h` (J*s).
pub const CODATA_H_J_S: f64 = 6.626_070_15e-34;
/// CODATA 2018/2022 Newtonian constant of gravitation `G` (m^3 / (kg * s^2)).
pub const CODATA_G_M3_KG_S2: f64 = 6.674_30e-11;
/// Exact CODATA 2018/2022 Avogadro constant `N_A` (1/mol).
pub const CODATA_NA_PER_MOL: f64 = 6.022_140_76e23;

/// Tunable set of five fundamental physical constants defining a universe's mechanics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UniverseConstants {
    /// Speed of light in vacuum `c` (m/s), valid in `[50.0, 1e12]`.
    pub speed_of_light_m_s: f64,
    /// Boltzmann constant `k_B` (J/K), valid in `[1e-26, 1e-20]`.
    pub boltzmann_j_k: f64,
    /// Planck constant `h` (J*s), valid in `[1e-37, 1e-30]`.
    pub planck_j_s: f64,
    /// Newtonian gravitational constant `G` (m^3 / (kg * s^2)), valid in `[1e-14, 1e-7]`.
    pub gravitational_const_m3_kg_s2: f64,
    /// Avogadro constant `N_A` (1/mol), valid in `[1e20, 1e27]`.
    pub avogadro_per_mol: f64,
}

impl Default for UniverseConstants {
    fn default() -> Self {
        Self::standard_si()
    }
}

impl UniverseConstants {
    /// Exact CODATA 2018/2022 SI fundamental constants of our universe.
    pub const fn standard_si() -> Self {
        Self {
            speed_of_light_m_s: CODATA_C_M_S,
            boltzmann_j_k: CODATA_KB_J_K,
            planck_j_s: CODATA_H_J_S,
            gravitational_const_m3_kg_s2: CODATA_G_M3_KG_S2,
            avogadro_per_mol: CODATA_NA_PER_MOL,
        }
    }

    /// Validate all five fundamental constants against safe finite physical bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !self.speed_of_light_m_s.is_finite() || !(50.0..=1e12).contains(&self.speed_of_light_m_s)
        {
            return Err("speed_of_light_m_s must be finite in [50, 1e12] m/s".to_owned());
        }
        if !self.boltzmann_j_k.is_finite() || !(1e-26..=1e-20).contains(&self.boltzmann_j_k) {
            return Err("boltzmann_j_k must be finite in [1e-26, 1e-20] J/K".to_owned());
        }
        if !self.planck_j_s.is_finite() || !(1e-37..=1e-30).contains(&self.planck_j_s) {
            return Err("planck_j_s must be finite in [1e-37, 1e-30] J*s".to_owned());
        }
        if !self.gravitational_const_m3_kg_s2.is_finite()
            || !(1e-14..=1e-7).contains(&self.gravitational_const_m3_kg_s2)
        {
            return Err(
                "gravitational_const_m3_kg_s2 must be finite in [1e-14, 1e-7] m^3/(kg*s^2)"
                    .to_owned(),
            );
        }
        if !self.avogadro_per_mol.is_finite() || !(1e20..=1e27).contains(&self.avogadro_per_mol) {
            return Err("avogadro_per_mol must be finite in [1e20, 1e27] mol^-1".to_owned());
        }
        Ok(())
    }

    /// Derived molar gas constant `R_univ = N_A * k_B` in J/(mol*K).
    pub fn universal_gas_constant_j_mol_k(&self) -> f64 {
        self.avogadro_per_mol * self.boltzmann_j_k
    }

    /// Reduced Planck constant `hbar = h / (2 * pi)` in J*s.
    pub fn hbar_j_s(&self) -> f64 {
        self.planck_j_s / (2.0 * PI)
    }

    /// Derived Planck scales computed stably in log-space to avoid intermediate overflow/underflow.
    pub fn planck_scales(&self) -> PlanckScales {
        let ln_hbar = self.hbar_j_s().ln();
        let ln_g = self.gravitational_const_m3_kg_s2.ln();
        let ln_c = self.speed_of_light_m_s.ln();
        let ln_kb = self.boltzmann_j_k.ln();

        let ln_lp = 0.5 * (ln_hbar + ln_g - 3.0 * ln_c);
        let ln_tp = 0.5 * (ln_hbar + ln_g - 5.0 * ln_c);
        let ln_mp = 0.5 * (ln_hbar + ln_c - ln_g);
        let ln_temp_p = ln_mp + 2.0 * ln_c - ln_kb;

        PlanckScales {
            planck_length_m: ln_lp.exp(),
            planck_time_s: ln_tp.exp(),
            planck_mass_kg: ln_mp.exp(),
            planck_temperature_k: ln_temp_p.exp(),
        }
    }
}

/// Natural Planck units derived from `(h, G, c, k_B)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanckScales {
    /// Planck length `sqrt(hbar * G / c^3)` (m).
    pub planck_length_m: f64,
    /// Planck time `sqrt(hbar * G / c^5)` (s).
    pub planck_time_s: f64,
    /// Planck mass `sqrt(hbar * c / G)` (kg).
    pub planck_mass_kg: f64,
    /// Planck temperature `m_P * c^2 / k_B` (K).
    pub planck_temperature_k: f64,
}

/// Rarefaction flow regime classified by the Knudsen number `Kn = lambda_mfp / D`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnudsenRegime {
    /// `Kn < 0.01`: standard Navier-Stokes / Euler continuum holds.
    Continuum,
    /// `0.01 <= Kn < 0.1`: wall velocity-slip / temperature-jump boundary layer regime.
    SlipFlow,
    /// `0.1 <= Kn < 10.0`: transitional rarefied gas dynamics (Boltzmann / DSMC required).
    Transitional,
    /// `Kn >= 10.0` or vacuum: collisionless free-molecular effusion (no acoustic propagation).
    FreeMolecular,
}

impl KnudsenRegime {
    /// Wire-stable token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Continuum => "continuum",
            Self::SlipFlow => "slip-flow",
            Self::Transitional => "transitional-rarefied",
            Self::FreeMolecular => "free-molecular",
        }
    }
}

/// Relativistic classification of the discharge speed relative to the universe's `c`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RelativisticRegime {
    /// `beta = v/c <= 0.05` and `a_class < c / sqrt(3)`: classical non-relativistic limit holds.
    Classical,
    /// `0.05 < beta < 0.99` and `a_class < c / sqrt(3)`: measurable Lorentz corrections required.
    RelativisticCorrectionRequired,
    /// `a_class >= c / sqrt(3)` or `v_class >= c`: exceeds causal relativistic ideal-gas ceiling.
    CausalityViolation,
}

impl RelativisticRegime {
    /// Wire-stable token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Classical => "classical",
            Self::RelativisticCorrectionRequired => "relativistic-correction-required",
            Self::CausalityViolation => "causality-violation",
        }
    }
}

/// Complete specification of a universe's fundamental constants and local environment.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseSpec {
    /// Stable lowercase identifier (e.g. `"earth-standard"`, `"cern-lhc-beamline"`, `"gamow-low-c"`).
    pub id: String,
    /// Human-readable title.
    pub display_name: String,
    /// Category (`"earth-default"`, `"planetary"`, `"accelerator-cryo"`, `"multiverse-custom"`).
    pub classification: String,
    /// Five tunable fundamental constants.
    pub constants: UniverseConstants,
    /// Ambient exterior pressure in Pa (`0.0` = hard vacuum).
    pub ambient_pressure_pa: f64,
    /// Ambient / gas temperature in K (`[0.5, 5000.0]`).
    pub ambient_temperature_k: f64,
    /// Gas molar mass in kg/mol (`[0.001, 0.350]`, e.g. `0.0289647` for dry air).
    pub molar_mass_kg_mol: f64,
    /// Ratio of specific heats `gamma = cp / cv` (`[1.05, 1.67]`).
    pub gamma: f64,
    /// Local gravitational acceleration `g` in m/s^2 (`[0.0, 500.0]`).
    pub gravity_m_s2: f64,
    /// Kinetic molecular collision diameter `d` in metres (`[1e-10, 1e-9]`).
    pub molecular_diameter_m: f64,
    /// Descriptive gas label (e.g., `"Dry air (N2/O2)"`, `"Cryogenic Helium-4"`).
    pub gas_label: String,
    /// Explicit scientific scope and nonclaim.
    pub nonclaim: String,
}

impl UniverseSpec {
    /// Validate all constants and ambient gas properties.
    pub fn validate(&self) -> Result<(), String> {
        self.constants.validate()?;
        if !self.ambient_pressure_pa.is_finite() || !(0.0..=1e8).contains(&self.ambient_pressure_pa)
        {
            return Err("ambient_pressure_pa must be finite in [0, 1e8] Pa".to_owned());
        }
        if !self.ambient_temperature_k.is_finite()
            || !(0.5..=5000.0).contains(&self.ambient_temperature_k)
        {
            return Err("ambient_temperature_k must be finite in [0.5, 5000] K".to_owned());
        }
        if !self.molar_mass_kg_mol.is_finite() || !(0.001..=0.350).contains(&self.molar_mass_kg_mol)
        {
            return Err("molar_mass_kg_mol must be finite in [0.001, 0.350] kg/mol".to_owned());
        }
        if !self.gamma.is_finite() || !(1.05..=1.67).contains(&self.gamma) {
            return Err("gamma must be finite in [1.05, 1.67]".to_owned());
        }
        if !self.gravity_m_s2.is_finite() || !(0.0..=500.0).contains(&self.gravity_m_s2) {
            return Err("gravity_m_s2 must be finite in [0, 500] m/s^2".to_owned());
        }
        if !self.molecular_diameter_m.is_finite()
            || !(1e-10..=1e-9).contains(&self.molecular_diameter_m)
        {
            return Err("molecular_diameter_m must be finite in [1e-10, 1e-9] m".to_owned());
        }
        Ok(())
    }

    /// Derived specific gas constant `R_s = (N_A * k_B) / M` in J/(kg*K).
    pub fn specific_gas_constant_j_kg_k(&self) -> f64 {
        self.constants.universal_gas_constant_j_mol_k() / self.molar_mass_kg_mol
    }

    /// Derived isochoric specific heat `c_v = R_s / (gamma - 1)` in J/(kg*K).
    pub fn cv_j_kg_k(&self) -> f64 {
        self.specific_gas_constant_j_kg_k() / (self.gamma - 1.0)
    }

    /// Classical ideal-gas acoustic sound speed `sqrt(gamma * R_s * T)` in m/s.
    pub fn classical_sound_speed_m_s(&self) -> f64 {
        (self.gamma * self.specific_gas_constant_j_kg_k() * self.ambient_temperature_k).sqrt()
    }
}

/// Curated set of 8 universes & worlds (Earth CODATA SI is always index 0 / default).
pub fn builtin_universes() -> Vec<UniverseSpec> {
    let std = UniverseConstants::standard_si();
    vec![
        UniverseSpec {
            id: "earth-standard".to_owned(),
            display_name: "Earth Sea Level (CODATA SI Default)".to_owned(),
            classification: "earth-default".to_owned(),
            constants: std,
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 293.15,
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.4,
            gravity_m_s2: 9.806_65,
            molecular_diameter_m: 3.7e-10,
            gas_label: "Dry air surrogate (N2/O2)".to_owned(),
            nonclaim: "Standard CODATA 2018/2022 SI continuum ideal-gas reference; no biological calibration.".to_owned(),
        },
        UniverseSpec {
            id: "mars-jezero".to_owned(),
            display_name: "Mars Jezero Crater (CO2 Continuum)".to_owned(),
            classification: "planetary".to_owned(),
            constants: std,
            ambient_pressure_pa: 610.0,
            ambient_temperature_k: 210.0,
            molar_mass_kg_mol: 0.044_01,
            gamma: 1.30,
            gravity_m_s2: 3.720_76,
            molecular_diameter_m: 3.3e-10,
            gas_label: "Martian CO2 surrogate".to_owned(),
            nonclaim: "Ideal-gas Martian continuum at 210 K; dispersion/attenuation via CO2 vibrational relaxation in acoustics_lab (Maurice et al. 2022).".to_owned(),
        },
        UniverseSpec {
            id: "moon-vacuum".to_owned(),
            display_name: "Lunar Surface Vacuum (Observerless)".to_owned(),
            classification: "planetary".to_owned(),
            constants: std,
            ambient_pressure_pa: 0.0,
            ambient_temperature_k: 250.0,
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.4,
            gravity_m_s2: 1.625,
            molecular_diameter_m: 3.7e-10,
            gas_label: "Vacuum exterior (zero acoustic medium)".to_owned(),
            nonclaim: "Free-molecular vacuum exterior; sound cannot propagate and continuum back-pressure is absent.".to_owned(),
        },
        UniverseSpec {
            id: "titan-cryo".to_owned(),
            display_name: "Titan Cryogenic N2 (94 K)".to_owned(),
            classification: "planetary".to_owned(),
            constants: std,
            ambient_pressure_pa: 146_700.0,
            ambient_temperature_k: 94.0,
            molar_mass_kg_mol: 0.028_013_4,
            gamma: 1.40,
            gravity_m_s2: 1.352,
            molecular_diameter_m: 3.64e-10,
            gas_label: "Dense cold N2/CH4 surrogate".to_owned(),
            nonclaim: "Ideal-gas cold-nitrogen surrogate; real-gas virial compressibility near saturation omitted.".to_owned(),
        },
        UniverseSpec {
            id: "cern-lhc-beamline".to_owned(),
            display_name: "CERN LHC Cryo-He UHV Beam Pipe (1.9 K)".to_owned(),
            classification: "accelerator-cryo".to_owned(),
            constants: std,
            ambient_pressure_pa: 1e-8,
            ambient_temperature_k: 1.9,
            molar_mass_kg_mol: 0.004_002_6,
            gamma: 1.667,
            gravity_m_s2: 9.806_65,
            molecular_diameter_m: 2.6e-10,
            gas_label: "Ultra-high-vacuum Helium-4 (1.9 K)".to_owned(),
            nonclaim: "Diagnostic rarefied/quantum boundary probe: Kn >> 10 free-molecular UHV regime where continuum blowdown is intentionally withheld.".to_owned(),
        },
        UniverseSpec {
            id: "gamow-low-c".to_owned(),
            display_name: "Gamow Slow-Light Universe (c = 1000 m/s)".to_owned(),
            classification: "multiverse-custom".to_owned(),
            constants: UniverseConstants {
                speed_of_light_m_s: 1_000.0,
                ..std
            },
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 293.15,
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.4,
            gravity_m_s2: 9.806_65,
            molecular_diameter_m: 3.7e-10,
            gas_label: "Relativistic-scale dry air (c = 1000 m/s)".to_owned(),
            nonclaim: "Alternative-constant thought experiment (Gamow Mr Tompkins regime); flags Lorentz beta = v/c and c/sqrt(3) relativistic sound bound.".to_owned(),
        },
        UniverseSpec {
            id: "heavy-gravity-super-earth".to_owned(),
            display_name: "High-G Dense Universe (10x G, 5 atm)".to_owned(),
            classification: "multiverse-custom".to_owned(),
            constants: UniverseConstants {
                gravitational_const_m3_kg_s2: CODATA_G_M3_KG_S2 * 10.0,
                ..std
            },
            ambient_pressure_pa: 506_625.0,
            ambient_temperature_k: 310.0,
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.4,
            gravity_m_s2: 98.066_5,
            molecular_diameter_m: 3.7e-10,
            gas_label: "High-density N2/O2 atmosphere".to_owned(),
            nonclaim: "Alternative gravitational constant (10x G) continuum experiment; shifts Planck scales and Froude buoyancy scaling.".to_owned(),
        },
        UniverseSpec {
            id: "hot-boltzmann-2x".to_owned(),
            display_name: "Hot-Boltzmann Universe (2x k_B)".to_owned(),
            classification: "multiverse-custom".to_owned(),
            constants: UniverseConstants {
                boltzmann_j_k: CODATA_KB_J_K * 2.0,
                ..std
            },
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 293.15,
            molar_mass_kg_mol: 0.028_964_7,
            gamma: 1.4,
            gravity_m_s2: 9.806_65,
            molecular_diameter_m: 3.7e-10,
            gas_label: "Doubled-k_B ideal gas (R_univ = 16.63 J/mol/K)".to_owned(),
            nonclaim: "Alternative Boltzmann constant (2x k_B); doubles specific gas constant R_s and increases sound speed by sqrt(2).".to_owned(),
        },
    ]
}

/// Look up a built-in universe preset by exact lowercase ID.
pub fn find_universe(id: &str) -> Option<UniverseSpec> {
    builtin_universes().into_iter().find(|u| u.id == id)
}

/// Optional continuum blowdown metrics produced when the universe admits a valid continuum simulation.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseBlowdownMetrics {
    /// 99% pressure-drop milestone time `t99` (s).
    pub t99_s: Option<f64>,
    /// Accurate adaptive solver elapsed time (s).
    pub elapsed_s: f64,
    /// Total emitted mass (kg).
    pub emitted_mass_kg: f64,
    /// Net recoil impulse (N*s).
    pub recoil_impulse_n_s: f64,
    /// Initial mass flow rate (kg/s).
    pub initial_mass_flow_kg_s: f64,
    /// Peak initial orifice jet speed `v_jet` (m/s).
    pub initial_jet_speed_m_s: f64,
    /// Initial orifice Mach number `v_jet / a`.
    pub initial_mach: f64,
    /// Helmholtz cavity resonance estimate (Hz), or `None` in vacuum / no acoustic medium.
    pub helmholtz_hz: Option<f64>,
    /// True if initial discharge is sonically choked (`Pb/P0 <= P_crit/P0`).
    pub initially_choked: bool,
    /// Mass conservation ledger residual (kg).
    pub mass_residual_kg: f64,
}

/// Complete scientific evaluation of a universe and bench source inside it.
#[derive(Clone, Debug, PartialEq)]
pub struct UniverseEvaluation {
    /// Evaluated universe specification.
    pub universe: UniverseSpec,
    /// Bench source inputs `[volume_ml, area_mm2, cd, overpressure_pa]`.
    pub bench_inputs: [f64; 4],
    /// Derived Planck natural units from `(h, G, c, k_B)`.
    pub planck: PlanckScales,
    /// Derived molar gas constant `R_univ = N_A * k_B` (J/(mol*K)).
    pub universal_gas_constant_j_mol_k: f64,
    /// Derived specific gas constant `R_s = R_univ / M` (J/(kg*K)).
    pub specific_gas_constant_j_kg_k: f64,
    /// Classical ideal-gas sound speed `a = sqrt(gamma * R_s * T)` (m/s).
    pub classical_sound_speed_m_s: f64,
    /// Relativistic ideal-gas causal sound ceiling `c / sqrt(3)` (m/s).
    pub relativistic_sound_ceiling_m_s: f64,
    /// Ambient gas density `rho = P / (R_s * T)` (kg/m^3), `0.0` in vacuum.
    pub ambient_density_kg_m3: f64,
    /// Thermal de Broglie wavelength `lambda_th = h / sqrt(2*pi*m*k_B*T)` (m).
    pub thermal_de_broglie_m: f64,
    /// Quantum degeneracy parameter `n * lambda_th^3` (classical Boltzmann valid when `<< 1`).
    pub quantum_degeneracy: f64,
    /// Hard-sphere molecular mean free path `lambda_mfp` (m); `None` in exact vacuum.
    pub mean_free_path_m: Option<f64>,
    /// Chapman-Enskog hard-sphere dynamic viscosity `mu` (Pa*s).
    pub dynamic_viscosity_pa_s: f64,
    /// Orifice equivalent diameter `D = sqrt(4*A / pi)` (m).
    pub orifice_diameter_m: f64,
    /// Knudsen number `Kn = lambda_mfp / D`; `None` in exact vacuum (`Kn -> +inf`).
    pub knudsen_number: Option<f64>,
    /// Classified Knudsen rarefaction regime.
    pub knudsen_regime: KnudsenRegime,
    /// Relativistic speed ratio `beta = v_char / c`.
    pub relativistic_beta: f64,
    /// Lorentz factor `1 / sqrt(1 - beta^2)` when `beta < 1`.
    pub lorentz_gamma: Option<f64>,
    /// Relativistic classification.
    pub relativistic_regime: RelativisticRegime,
    /// Characteristic Reynolds number `Re = rho_0 * v_char * D / mu`.
    pub reynolds_number: f64,
    /// Characteristic Froude number `Fr = v_char / sqrt(g * D)` (None if `g == 0`).
    pub froude_number: Option<f64>,
    /// Characteristic Strouhal number `St = f_H * D / v_char` (None if no acoustic medium / `v == 0`).
    pub strouhal_number: Option<f64>,
    /// Whether an exterior acoustic continuum exists (`ambient_pressure_pa > 0` and `Kn < 0.1`).
    pub acoustic_medium_valid: bool,
    /// Whether the classical non-relativistic continuum blowdown model is physically valid here.
    pub continuum_solver_valid: bool,
    /// Explicit physical validity warnings or refusal reasons (never hidden!).
    pub validity_notes: Vec<String>,
    /// Continuum blowdown telemetry (`Some` only when `continuum_solver_valid` is true).
    pub blowdown: Option<UniverseBlowdownMetrics>,
}

/// Evaluate a universe specification with a bench source `[volume_ml, area_mm2, cd, overpressure_pa]`.
pub fn evaluate_universe(
    spec: &UniverseSpec,
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
) -> Result<UniverseEvaluation, String> {
    spec.validate()?;
    if !volume_ml.is_finite() || !(1.0..=10_000.0).contains(&volume_ml) {
        return Err("volume_ml must be finite in [1, 10000] mL".to_owned());
    }
    if !area_mm2.is_finite() || !(0.05..=100.0).contains(&area_mm2) {
        return Err("area_mm2 must be finite in [0.05, 100] mm^2".to_owned());
    }
    if !cd.is_finite() || !(0.1..=1.0).contains(&cd) {
        return Err("cd must be finite in [0.1, 1.0]".to_owned());
    }
    if !overpressure_pa.is_finite() || !(10.0..=500_000.0).contains(&overpressure_pa) {
        return Err("overpressure_pa must be finite in [10, 500000] Pa".to_owned());
    }

    let c = spec.constants.speed_of_light_m_s;
    let kb = spec.constants.boltzmann_j_k;
    let h = spec.constants.planck_j_s;
    let na = spec.constants.avogadro_per_mol;
    let planck = spec.constants.planck_scales();

    let r_univ = spec.constants.universal_gas_constant_j_mol_k();
    let r_s = spec.specific_gas_constant_j_kg_k();
    let cv = spec.cv_j_kg_k();
    let t = spec.ambient_temperature_k;
    let p_amb = spec.ambient_pressure_pa;
    let d_mol = spec.molecular_diameter_m;
    let m_mol = spec.molar_mass_kg_mol / na;

    let a_class = spec.classical_sound_speed_m_s();
    let a_rel_max = c / 3.0_f64.sqrt();
    let rho_amb = if p_amb > 0.0 { p_amb / (r_s * t) } else { 0.0 };

    // Thermal de Broglie wavelength: lambda_th = h / sqrt(2 * pi * m_mol * k_B * T)
    let lambda_th = h / (2.0 * PI * m_mol * kb * t).sqrt();
    // Use reservoir pressure (p_amb + overpressure_pa) for interior quantum degeneracy, and p_amb for exterior rarefaction.
    let p0 = p_amb + overpressure_pa;
    let n_res = p0 / (kb * t);
    let quantum_degeneracy = n_res * lambda_th.powi(3);

    // Chapman-Enskog hard-sphere dynamic viscosity: mu = (5 / 16) * sqrt(m * k_B * T / pi) / d^2
    let mu_visc = (5.0 / 16.0) * (m_mol * kb * t / PI).sqrt() / (d_mol * d_mol);

    let area_m2 = area_mm2 * 1e-6;
    let vol_m3 = volume_ml * 1e-6;
    let d_orifice = (4.0 * area_m2 / PI).sqrt();

    let (mfp_ext, kn_ext, kn_regime) = if p_amb <= 0.0 {
        (None, None, KnudsenRegime::FreeMolecular)
    } else {
        let inv_n = (kb * t) / p_amb;
        let mfp = inv_n / (2.0_f64.sqrt() * PI * d_mol * d_mol);
        let kn = mfp / d_orifice;
        if !mfp.is_finite() || !kn.is_finite() {
            (None, None, KnudsenRegime::FreeMolecular)
        } else {
            let regime = if kn < 0.01 {
                KnudsenRegime::Continuum
            } else if kn < 0.1 {
                KnudsenRegime::SlipFlow
            } else if kn < 10.0 {
                KnudsenRegime::Transitional
            } else {
                KnudsenRegime::FreeMolecular
            };
            (Some(mfp), Some(kn), regime)
        }
    };

    // Characteristic isentropic discharge speed (capped at sonic throat speed a_star = a_class * sqrt(2/(gamma+1)))
    let p_crit_ratio = (2.0 / (spec.gamma + 1.0)).powf(spec.gamma / (spec.gamma - 1.0));
    let pr = if p0 > 0.0 { p_amb / p0 } else { 1.0 };
    let v_char = if pr <= p_crit_ratio {
        a_class * (2.0 / (spec.gamma + 1.0)).sqrt()
    } else {
        let gm1 = spec.gamma - 1.0;
        let term = (2.0 * spec.gamma / gm1) * r_s * t * (1.0 - pr.powf(gm1 / spec.gamma)).max(0.0);
        term.sqrt()
    };

    let beta = v_char / c;
    let a_beta = a_class / c;
    let (rel_regime, lorentz_gamma) = if a_class >= a_rel_max || beta >= 0.999_999 {
        (RelativisticRegime::CausalityViolation, None)
    } else if beta > 0.05 || a_beta > 0.05 {
        (
            RelativisticRegime::RelativisticCorrectionRequired,
            Some(1.0 / (1.0 - beta * beta).sqrt()),
        )
    } else {
        (
            RelativisticRegime::Classical,
            Some(1.0 / (1.0 - beta * beta).sqrt()),
        )
    };

    let mut validity_notes = Vec::new();
    let mut continuum_valid = true;

    if matches!(
        kn_regime,
        KnudsenRegime::Transitional | KnudsenRegime::FreeMolecular
    ) {
        continuum_valid = false;
        validity_notes.push(format!(
            "rarefied_breakdown: exterior Knudsen regime is {} (continuum Navier-Stokes/Euler blowdown withheld; DSMC or free-molecular effusion required)",
            kn_regime.as_str()
        ));
    } else if kn_regime == KnudsenRegime::SlipFlow {
        validity_notes.push(
            "slip_flow_warning: 0.01 <= Kn < 0.1 (wall-slip boundary effects apply in the slip-flow regime)"
                .to_owned(),
        );
    }

    if quantum_degeneracy >= 0.01 {
        continuum_valid = false;
        validity_notes.push(format!(
            "quantum_degeneracy_breakdown: n * lambda_th^3 = {quantum_degeneracy:.3e} >= 0.01 (Bose-Einstein / Fermi-Dirac statistics supersede classical ideal gas)"
        ));
    }

    match rel_regime {
        RelativisticRegime::CausalityViolation => {
            continuum_valid = false;
            validity_notes.push(format!(
                "relativistic_causality_violation: classical sound speed {a_class:.2} m/s or jet speed {v_char:.2} m/s exceeds causal ideal-gas ceiling c/sqrt(3) = {a_rel_max:.2} m/s"
            ));
        }
        RelativisticRegime::RelativisticCorrectionRequired => {
            validity_notes.push(format!(
                "relativistic_warning: max(v/c, a/c) = {:.4} > 0.05 (beta = {beta:.4}, a/c = {a_beta:.4}, Lorentz gamma = {:.5}; classical solver omits relativistic enthalpy corrections)",
                beta.max(a_beta),
                lorentz_gamma.unwrap_or(1.0)
            ));
        }
        RelativisticRegime::Classical => {}
    }

    let acoustic_medium_valid = p_amb > 0.0
        && matches!(
            kn_regime,
            KnudsenRegime::Continuum | KnudsenRegime::SlipFlow
        )
        && quantum_degeneracy < 0.01
        && rel_regime != RelativisticRegime::CausalityViolation;

    let rho0 = p0 / (r_s * t);
    let reynolds = if mu_visc > 0.0 {
        (rho0 * v_char * d_orifice) / mu_visc
    } else {
        0.0
    };
    let froude = if spec.gravity_m_s2 > 0.0 {
        let denom = spec.gravity_m_s2.sqrt() * d_orifice.sqrt();
        (denom > 0.0)
            .then_some(v_char / denom)
            .filter(|x| x.is_finite())
    } else {
        None
    };

    let blowdown = if continuum_valid {
        let m0 = rho0 * vol_m3;
        let comp = Component::new(
            "universe.ideal-gas",
            Mass::new(m0).map_err(|e| format!("mass error: {e:?}"))?,
            SpecificGasConstant::new(r_s).map_err(|e| format!("R_s error: {e:?}"))?,
            IsochoricHeatCapacity::new(cv).map_err(|e| format!("cv error: {e:?}"))?,
        )
        .map_err(|e| format!("component error: {e:?}"))?;
        let state = ReservoirState::new(
            vec![comp],
            Volume::new(vol_m3).map_err(|e| format!("volume error: {e:?}"))?,
            Temperature::new(t).map_err(|e| format!("temperature error: {e:?}"))?,
        )
        .map_err(|e| format!("reservoir error: {e:?}"))?;
        let frac_step = if p_amb > 0.0 && p0 > p_amb {
            let excess_frac = (1.0 - p_amb / p0).clamp(1e-9, 1.0);
            let needed = (p0 / p_amb).ln() / 5e-4;
            if needed > 1800.0 {
                (1.0 - (p_amb / p0).powf(1.0 / 1799.5)).clamp(5e-4, 0.05)
            } else {
                (excess_frac / 250.5).clamp(1e-10, 5e-4)
            }
        } else {
            5e-4
        };
        let cfg = BlowdownConfig::new(
            state,
            Closure::RigidIsothermal,
            Pressure::new(p_amb).map_err(|e| format!("back pressure error: {e:?}"))?,
            AreaLaw::prescribed(Area::new(area_m2).map_err(|e| format!("area error: {e:?}"))?),
            DischargeCoefficient::new(cd).map_err(|e| format!("cd error: {e:?}"))?,
            frac_step,
            2_048,
            0.0,
        )
        .map_err(|e| format!("blowdown config error: {e:?}"))?;
        let opts = AccuracyOptions::new(1e-6, 0.0, 40_000)
            .map_err(|e| format!("accuracy options error: {e:?}"))?;
        let (res, evidence) =
            simulate_accurate(&cfg, opts).map_err(|e| format!("simulate error: {e:?}"))?;
        if !evidence.tolerance_satisfied || !evidence.discharge_complete {
            return Err(format!(
                "coupled blowdown did not converge cleanly (tolerance_satisfied={}, discharge_complete={})",
                evidence.tolerance_satisfied, evidence.discharge_complete
            ));
        }
        let miles = compute_physical_milestones(&cfg, &res.samples);
        let init_mdot = res
            .samples
            .first()
            .map(|s| s.mass_flow_kg_per_s)
            .unwrap_or(0.0);
        let v_jet_init = res
            .samples
            .first()
            .map(|s| s.exit_speed_m_per_s)
            .unwrap_or(v_char);
        let helmholtz = if acoustic_medium_valid {
            // Thin-plate flanged orifice end correction (L_eff = 0.85 * D_orifice), consistent with diagnostics.rs.
            let l_eff = 0.85 * d_orifice;
            Some((a_class / (2.0 * PI)) * (area_m2 / (vol_m3 * l_eff)).sqrt())
        } else {
            None
        };
        let final_m = res.samples.last().map(|s| s.mass_kg).unwrap_or(m0);
        let mass_residual = (m0 - final_m - res.mass_out_kg).abs();
        Some(UniverseBlowdownMetrics {
            t99_s: miles.and_then(|m| m.t_99_s),
            elapsed_s: res.elapsed_s,
            emitted_mass_kg: res.mass_out_kg,
            recoil_impulse_n_s: res.recoil_impulse_n_s,
            initial_mass_flow_kg_s: init_mdot,
            initial_jet_speed_m_s: v_jet_init,
            initial_mach: res.initial_restriction.throat_mach,
            helmholtz_hz: helmholtz,
            initially_choked: pr <= p_crit_ratio,
            mass_residual_kg: mass_residual,
        })
    } else {
        None
    };

    let strouhal = blowdown
        .as_ref()
        .and_then(|b| b.helmholtz_hz)
        .filter(|_| v_char > 0.0)
        .map(|f_h| f_h * d_orifice / v_char);

    Ok(UniverseEvaluation {
        universe: spec.clone(),
        bench_inputs: [volume_ml, area_mm2, cd, overpressure_pa],
        planck,
        universal_gas_constant_j_mol_k: r_univ,
        specific_gas_constant_j_kg_k: r_s,
        classical_sound_speed_m_s: a_class,
        relativistic_sound_ceiling_m_s: a_rel_max,
        ambient_density_kg_m3: rho_amb,
        thermal_de_broglie_m: lambda_th,
        quantum_degeneracy,
        mean_free_path_m: mfp_ext,
        dynamic_viscosity_pa_s: mu_visc,
        orifice_diameter_m: d_orifice,
        knudsen_number: kn_ext,
        knudsen_regime: kn_regime,
        relativistic_beta: beta,
        lorentz_gamma,
        relativistic_regime: rel_regime,
        reynolds_number: reynolds,
        froude_number: froude,
        strouhal_number: strouhal,
        acoustic_medium_valid,
        continuum_solver_valid: continuum_valid,
        validity_notes,
        blowdown,
    })
}
