//! Versioned multi-component ideal-gas + humid mixture thermodynamics (`gas.flatus-mixture/v1`).
//!
//! Computes temperature-dependent mixture molar mass `M_bar`, gas constant
//! `R_mix = R_u / M_bar`, heat capacity `c_p(T)`, heat-capacity ratio
//! `gamma(T)`, frozen sound speed `a = sqrt(gamma * R_mix * T)`, Wilke-mixed
//! dynamic viscosity `mu(T)`, Buck water-vapor saturation pressure
//! `p_sat(T)`, isothermal discharge clock scaling `1 / sqrt(R_mix * T)`, and
//! expansion condensation/frost flags (`H2O` dew point and `CO2` sublimation).
//!
//! Literature references & scope:
//! - Suarez, Springfield, Furne & Levitt (1997), Am J Physiol 272:G1028
//!   (about 74% intraluminal fermentation gases H2, CO2, CH4 across passages).
//! - Tomlin, Lowis & Read (1991), Gut 32:665 (24 h median volume teaching
//!   ratios H2 361 mL, CO2 68 mL, unidentified/N2 213 mL — teaching default
//!   only, not individual physiological calibration).
//! - Sensors (2022) 22:838 GC-TCD measurement uncertainties (O2 0.8%, N2 0.9%,
//!   CO2 0.14%, CH4 0.11%, H2 0.26%).
//! - Gordon & McBride, NASA RP-1311 (NASA Glenn 7-term polynomials).
//! - Arden Buck (1981) saturation vapor pressure equation for moist air.
//! - Frozen reference RP-1 (`crate::rp1`, `"ref:rp1:v1"`) remains separate and
//!   unchanged. Trace species (`fart expand chemistry`) stay orthogonal and do
//!   not alter bulk thermodynamic properties.

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use crate::prng::{Philox4x32, Seed256};
use crate::propulsion::UNIVERSAL_GAS_CONSTANT_J_MOL_K;
use crate::realgas::{RealGasSpecies, find_real_gas_species};
use crate::roots::brent_dekker;

/// Versioned profile schema identifier for the multi-component humid mixture.
pub const FLATUS_MIXTURE_PROFILE_ID: &str = "gas.flatus-mixture/v1";

/// Versioned profile schema identifier for the dry-air reference surrogate.
pub const DRY_AIR_PROFILE_ID: &str = "gas.dry-air/v1";

/// Explicit warning stating that built-in mixtures are teaching defaults, never clinical measurements.
pub const NON_CALIBRATED_COMPOSITION_SCOPE: &str = "Teaching default composition derived from published group medians/protocols; individual physiological calibration is out of scope, and trace species remain in chemistry layer without modifying bulk properties.";

/// Reported 1-sigma GC-TCD measurement uncertainties from Sensors (2022) 22:838.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GcTcdUncertaintySpec {
    /// Standard RMS error for O2 mole fraction (0.8% = 0.008).
    pub o2_sigma: f64,
    /// Standard RMS error for N2 mole fraction (0.9% = 0.009).
    pub n2_sigma: f64,
    /// Standard RMS error for CO2 mole fraction (0.14% = 0.0014).
    pub co2_sigma: f64,
    /// Standard RMS error for CH4 mole fraction (0.11% = 0.0011).
    pub ch4_sigma: f64,
    /// Standard RMS error for H2 mole fraction (0.26% = 0.0026).
    pub h2_sigma: f64,
}

impl Default for GcTcdUncertaintySpec {
    fn default() -> Self {
        Self {
            o2_sigma: 0.008,
            n2_sigma: 0.009,
            co2_sigma: 0.0014,
            ch4_sigma: 0.0011,
            h2_sigma: 0.0026,
        }
    }
}

/// Editable composition, temperature, pressure, and humidity inputs for a gas mixture.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatusMixtureSpec {
    /// Stable profile identifier (`"gas.flatus-mixture/v1"`, `"gas.dry-air/v1"`, or `"gas.pure/<id>"`).
    pub profile_id: String,
    /// Explicit scientific citation / non-calibration provenance string.
    pub provenance: String,
    /// Dry-basis nitrogen (N2) weight before normalization.
    pub n2_mole_fraction: f64,
    /// Dry-basis carbon dioxide (CO2) weight before normalization.
    pub co2_mole_fraction: f64,
    /// Dry-basis hydrogen (H2) weight before normalization.
    pub h2_mole_fraction: f64,
    /// Dry-basis methane (CH4) weight before normalization.
    pub ch4_mole_fraction: f64,
    /// Dry-basis oxygen (O2) weight before normalization.
    pub o2_mole_fraction: f64,
    /// Optional pure-species pass-through id (reproduces `realgas.rs` species identically when set).
    pub pure_species_id: Option<String>,
    /// Source / manifold temperature (K).
    pub temperature_k: f64,
    /// Source / manifold total static pressure (Pa).
    pub pressure_pa: f64,
    /// Relative humidity `phi in [0, 1]` determining equilibrium H2O vapor fraction.
    pub relative_humidity: f64,
}

impl FlatusMixtureSpec {
    /// Tomlin, Lowis & Read (1991) median daily volume teaching ratios (`H2:CO2:N2 = 361:68:213`,
    /// ~`0.5623 : 0.1059 : 0.3318`) at body temperature `310.15 K`, `101_325 Pa`, saturated `RH = 1.0`.
    pub fn tomlin_teaching_default() -> Self {
        Self::tomlin_with_humidity(1.0)
    }

    /// Tomlin, Lowis & Read (1991) median teaching composition on a dry basis (`RH = 0.0`).
    pub fn tomlin_dry() -> Self {
        Self::tomlin_with_humidity(0.0)
    }

    /// Tomlin (1991) teaching default with configurable relative humidity `phi in [0, 1]`.
    pub fn tomlin_with_humidity(relative_humidity: f64) -> Self {
        let total = 361.0 + 68.0 + 213.0;
        Self {
            profile_id: FLATUS_MIXTURE_PROFILE_ID.to_owned(),
            provenance: "Tomlin, Lowis & Read (1991) Gut 32:665 24 h median volume breakdown normalized as teaching composition (H2 361/642, CO2 68/642, N2 213/642); daily volume != per-event measurement".to_owned(),
            n2_mole_fraction: 213.0 / total,
            co2_mole_fraction: 68.0 / total,
            h2_mole_fraction: 361.0 / total,
            ch4_mole_fraction: 0.0,
            o2_mole_fraction: 0.0,
            pure_species_id: None,
            temperature_k: 310.15,
            pressure_pa: 101_325.0,
            relative_humidity,
        }
    }

    /// Suarez, Springfield, Furne & Levitt (1997) intraluminal-rich teaching composition
    /// (~74% H2 + CO2 + CH4, ~26% N2 + O2) at 310.15 K and saturated humidity.
    pub fn suarez_teaching_default() -> Self {
        Self {
            profile_id: FLATUS_MIXTURE_PROFILE_ID.to_owned(),
            provenance: "Suarez, Springfield, Furne & Levitt (1997) Am J Physiol 272:G1028 teaching mix (~74% intraluminal H2/CO2/CH4 + 26% N2/O2); not an individual measurement".to_owned(),
            n2_mole_fraction: 0.24,
            co2_mole_fraction: 0.22,
            h2_mole_fraction: 0.37,
            ch4_mole_fraction: 0.15,
            o2_mole_fraction: 0.02,
            pure_species_id: None,
            temperature_k: 310.15,
            pressure_pa: 101_325.0,
            relative_humidity: 1.0,
        }
    }

    /// Dry N2/O2 laboratory reference air (`0.79 N2 + 0.21 O2`) at `310.15 K`, `101_325 Pa`.
    pub fn dry_air_310k() -> Self {
        Self {
            profile_id: DRY_AIR_PROFILE_ID.to_owned(),
            provenance: "Dry binary N2/O2 air reference (79% N2, 21% O2) at 310.15 K, 1 atm"
                .to_owned(),
            n2_mole_fraction: 0.79,
            co2_mole_fraction: 0.0,
            h2_mole_fraction: 0.0,
            ch4_mole_fraction: 0.0,
            o2_mole_fraction: 0.21,
            pure_species_id: None,
            temperature_k: 310.15,
            pressure_pa: 101_325.0,
            relative_humidity: 0.0,
        }
    }

    /// Standard dry ambient air surrogate matching `realgas::find_real_gas_species("air")`
    /// at `293.15 K`, `101_325 Pa`.
    pub fn dry_air_ambient() -> Self {
        Self::from_real_gas_species("air", 293.15, 101_325.0)
            .unwrap_or_else(|_| Self::dry_air_310k())
    }

    /// Construct a pure-species mixture profile matching `realgas::builtin_real_gas_species()`.
    pub fn from_real_gas_species(
        species_id: &str,
        temperature_k: f64,
        pressure_pa: f64,
    ) -> Result<Self, String> {
        let key = species_id.trim().to_ascii_lowercase();
        let sp = find_real_gas_species(&key)
            .ok_or_else(|| format!("unknown real-gas species '{species_id}'"))?;
        let mut spec = Self {
            profile_id: format!("gas.pure/{key}/v1"),
            provenance: format!(
                "Pure-species limit reproducing realgas.rs entry '{}'",
                sp.display_name
            ),
            n2_mole_fraction: 0.0,
            co2_mole_fraction: 0.0,
            h2_mole_fraction: 0.0,
            ch4_mole_fraction: 0.0,
            o2_mole_fraction: 0.0,
            pure_species_id: Some(key.clone()),
            temperature_k,
            pressure_pa,
            relative_humidity: 0.0,
        };
        match key.as_str() {
            "nitrogen-n2" => spec.n2_mole_fraction = 1.0,
            "co2" => spec.co2_mole_fraction = 1.0,
            "hydrogen-h2" => spec.h2_mole_fraction = 1.0,
            "methane-ch4" => spec.ch4_mole_fraction = 1.0,
            "lox-o2" => spec.o2_mole_fraction = 1.0,
            _ => {}
        }
        Ok(spec)
    }

    /// Lookup a named preset (`"flatus-mixture"` / `"tomlin"`, `"flatus-dry"`, `"suarez"`,
    /// `"dry-air"`, `"air"`, or any species id in `realgas.rs`).
    pub fn from_preset_name(name: &str) -> Result<Self, String> {
        let norm = name.trim().to_ascii_lowercase();
        match norm.as_str() {
            "" | "default" | "air" | "dry-air-ambient" => Ok(Self::dry_air_ambient()),
            "dry-air" | "dry-air-310k" => Ok(Self::dry_air_310k()),
            "flatus-mixture" | "flatus" | "tomlin" | "tomlin-saturated" => {
                Ok(Self::tomlin_teaching_default())
            }
            "flatus-dry" | "tomlin-dry" => Ok(Self::tomlin_dry()),
            "suarez" | "flatus-suarez" => Ok(Self::suarez_teaching_default()),
            other => Self::from_real_gas_species(other, 310.15, 101_325.0),
        }
    }
}

/// Wet-basis normalized species mole fractions (summing to 1.0).
#[derive(Clone, Debug, PartialEq)]
pub struct NormalizedMoleFractions {
    /// Nitrogen (N2) mole fraction.
    pub n2: f64,
    /// Carbon dioxide (CO2) mole fraction.
    pub co2: f64,
    /// Hydrogen (H2) mole fraction.
    pub h2: f64,
    /// Methane (CH4) mole fraction.
    pub ch4: f64,
    /// Oxygen (O2) mole fraction.
    pub o2: f64,
    /// Water vapor (H2O) mole fraction.
    pub h2o: f64,
    /// Non-standard pure species fraction (e.g. `air`, `helium-he`, `sf6`, `methalox-exhaust`).
    pub pure_override: Option<(String, f64)>,
}

impl NormalizedMoleFractions {
    /// Return a deterministic map of non-zero component mole fractions.
    pub fn as_map(&self) -> BTreeMap<String, f64> {
        let mut out = BTreeMap::new();
        if let Some((ref id, val)) = self.pure_override {
            out.insert(id.clone(), val);
            if self.h2o > 0.0 {
                out.insert("h2o".to_owned(), self.h2o);
            }
            return out;
        }
        for (k, v) in [
            ("nitrogen-n2", self.n2),
            ("co2", self.co2),
            ("hydrogen-h2", self.h2),
            ("methane-ch4", self.ch4),
            ("lox-o2", self.o2),
            ("h2o", self.h2o),
        ] {
            if v > 0.0 {
                out.insert(k.to_owned(), v);
            }
        }
        out
    }
}

/// Condensation / frost phase-change assessment on isentropic expansion.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpansionCondensationCheck {
    /// Target downstream expansion pressure (Pa).
    pub exit_pressure_pa: f64,
    /// Isentropic single-phase exit temperature using NASA7 mixture entropy balance (K).
    pub isentropic_exit_temperature_k: f64,
    /// H2O saturation vapor pressure at exit temperature (Pa).
    pub h2o_saturation_pressure_exit_pa: f64,
    /// Partial pressure of H2O at exit pressure (Pa).
    pub h2o_partial_pressure_exit_pa: f64,
    /// True if exit state lies below H2O dew/frost saturation curve.
    pub h2o_condensation_flagged: bool,
    /// Estimated CO2 sublimation/frost vapor pressure at exit temperature (Pa).
    pub co2_sublimation_pressure_exit_pa: f64,
    /// Partial pressure of CO2 at exit pressure (Pa).
    pub co2_partial_pressure_exit_pa: f64,
    /// True if exit state lies below CO2 frost curve (`T < 216.59 K` and `p_CO2 > p_sub`).
    pub co2_frost_flagged: bool,
    /// False if either H2O condensation or CO2 frost occurs (caller must refuse silent single-phase gas or route to `#101` wet branch).
    pub single_phase_valid: bool,
    /// Human-readable regime classification and recommended solver branch.
    pub regime_notice: String,
}

/// Evaluated thermodynamic and transport state of a multi-component humid mixture.
#[derive(Clone, Debug, PartialEq)]
pub struct FlatusMixtureState {
    /// Profile identifier (e.g. `"gas.flatus-mixture/v1"`).
    pub profile_id: String,
    /// Citation / non-calibration scope string.
    pub provenance: String,
    /// Non-individual calibration reminder.
    pub scope_notice: String,
    /// Temperature (K).
    pub temperature_k: f64,
    /// Pressure (Pa).
    pub pressure_pa: f64,
    /// Relative humidity `phi` applied (`0..=1`).
    pub relative_humidity: f64,
    /// Buck water-vapor saturation pressure at `temperature_k` (Pa).
    pub h2o_saturation_pressure_pa: f64,
    /// Wet-basis normalized species mole fractions (sum = 1.0).
    pub mole_fractions: NormalizedMoleFractions,
    /// Mixture mean molar mass `M_bar` (kg/mol).
    pub molar_mass_kg_mol: f64,
    /// Mixture mean molar mass in g/mol (convenient display/comparison field).
    pub molar_mass_g_mol: f64,
    /// Mixture specific gas constant `R_mix = R_u / M_bar` (J/(kg*K)).
    pub specific_gas_constant_j_kg_k: f64,
    /// Mixture constant-pressure specific heat `c_p(T)` (J/(kg*K)).
    pub cp_j_kg_k: f64,
    /// Mixture constant-volume specific heat `c_v(T)` (J/(kg*K)).
    pub cv_j_kg_k: f64,
    /// Mixture heat-capacity ratio `gamma(T) = c_p / c_v`.
    pub gamma: f64,
    /// Frozen ideal-gas speed of sound `a = sqrt(gamma * R_mix * T)` (m/s).
    pub sound_speed_m_s: f64,
    /// Ideal-gas density `rho = P / (R_mix * T)` (kg/m^3).
    pub density_kg_m3: f64,
    /// Wilke-mixed dynamic viscosity `mu(T)` (Pa*s).
    pub dynamic_viscosity_pa_s: f64,
    /// Estimated mole-fraction-weighted compressibility departure `|Z - 1|`.
    pub compressibility_departure_z_minus_1: f64,
    /// Isothermal discharge clock factor `1 / sqrt(R_mix * T)` (`s/m`), proportional to `t_99` at fixed `(V, Cd, A)`.
    pub isothermal_clock_factor_s_m: f64,
    /// Relative isothermal discharge time ratio `t_mix / t_dry_air_310k` at fixed `(V, Cd, A)`.
    pub relative_clock_vs_dry_air_310k: f64,
}

/// Separate source + exterior medium specification ensuring jet/acoustics decouple exit and room gas.
#[derive(Clone, Debug, PartialEq)]
pub struct DecoupledGasMedia {
    /// Internal/source manifold mixture at source temperature/pressure/humidity.
    pub source: FlatusMixtureState,
    /// Exterior ambient atmosphere (e.g. room air or altitude-specific atmosphere).
    pub exterior: FlatusMixtureState,
    /// Optional isentropic expansion condensation check from source to exterior pressure.
    pub expansion_check: ExpansionCondensationCheck,
}

/// Arden Buck (1981) saturation vapor pressure of pure water (Pa) over liquid (>= 273.15 K)
/// or ice (< 273.15 K), clamped cleanly at positive physical temperatures.
pub fn buck_saturation_vapor_pressure_pa(temperature_k: f64) -> f64 {
    let t_k = temperature_k.clamp(120.0, 647.0);
    let t_c = t_k - 273.15;
    if t_c >= 0.0 {
        611.21 * ((18.678 - t_c / 234.5) * (t_c / (257.14 + t_c))).exp()
    } else {
        611.15 * ((23.036 - t_c / 333.7) * (t_c / (279.82 + t_c))).exp()
    }
}

/// Approximate CO2 solid-vapor sublimation pressure (Pa) for `T <= 216.59 K`
/// anchored to `101_325 Pa` at the 1 atm sublimation point (`194.685 K`).
pub fn co2_sublimation_pressure_pa(temperature_k: f64) -> f64 {
    if temperature_k >= 216.59 {
        return 1.0e9;
    }
    let t_pos = temperature_k.max(40.0);
    101_325.0 * (-3_110.0 * (1.0 / t_pos - 1.0 / 194.685)).exp()
}

/// Sutherland / Chapman-Enskog pure-species gas dynamic viscosity (Pa*s) at `temperature_k`.
fn pure_species_viscosity_pa_s(species_id: &str, temperature_k: f64) -> f64 {
    let t = temperature_k.max(50.0);
    let sutherland =
        |mu0: f64, t0: f64, s: f64| -> f64 { mu0 * (t / t0).powf(1.5) * (t0 + s) / (t + s) };
    match species_id {
        "nitrogen-n2" => sutherland(1.763e-5, 293.15, 111.0),
        "lox-o2" => sutherland(2.04e-5, 293.15, 127.0),
        "co2" => sutherland(1.48e-5, 293.15, 240.0),
        "methane-ch4" => sutherland(1.10e-5, 293.15, 198.0),
        "hydrogen-h2" => sutherland(8.80e-6, 293.15, 72.0),
        "h2o" => sutherland(9.73e-6, 293.15, 650.0),
        "helium-he" => sutherland(1.96e-5, 293.15, 79.4),
        "sf6" => sutherland(1.51e-5, 293.15, 220.0),
        "methalox-exhaust" => sutherland(1.65e-5, 293.15, 170.0),
        _ => sutherland(1.81e-5, 293.15, 110.4),
    }
}

/// Wilke's (1950) semiempirical viscosity mixing formula for multi-component ideal gases.
fn wilke_mixture_viscosity(components: &[(RealGasSpecies, f64)], temperature_k: f64) -> f64 {
    let n = components.len();
    if n == 0 {
        return 1.81e-5;
    }
    if n == 1 {
        return pure_species_viscosity_pa_s(&components[0].0.id, temperature_k);
    }
    let mus: Vec<f64> = components
        .iter()
        .map(|(sp, _)| pure_species_viscosity_pa_s(&sp.id, temperature_k))
        .collect();
    let mut sum_mu = 0.0;
    for i in 0..n {
        let mut denom = 0.0;
        let mi = components[i].0.molar_mass_kg_mol;
        for j in 0..n {
            let xj = components[j].1;
            if xj <= 0.0 {
                continue;
            }
            let mj = components[j].0.molar_mass_kg_mol;
            let phi_ij = (1.0 + (mus[i] / mus[j]).sqrt() * (mj / mi).powf(0.25)).powi(2)
                / (8.0 * (1.0 + mi / mj)).sqrt();
            denom += xj * phi_ij;
        }
        if denom > 0.0 {
            sum_mu += components[i].1 * mus[i] / denom;
        }
    }
    sum_mu.max(1.0e-7)
}

type ResolvedMixture = (Vec<(RealGasSpecies, f64)>, NormalizedMoleFractions, f64);

/// Resolve component species & normalized wet mole fractions for a [`FlatusMixtureSpec`].
fn resolve_components(spec: &FlatusMixtureSpec) -> Result<ResolvedMixture, String> {
    if !spec.temperature_k.is_finite() || spec.temperature_k < 50.0 || spec.temperature_k > 6_000.0
    {
        return Err(format!(
            "mixture temperature_k={} must be finite within [50, 6000] K",
            spec.temperature_k
        ));
    }
    if !spec.pressure_pa.is_finite() || spec.pressure_pa <= 0.0 {
        return Err(format!(
            "mixture pressure_pa={} must be finite and > 0 Pa",
            spec.pressure_pa
        ));
    }
    if !spec.relative_humidity.is_finite() || !(0.0..=1.0).contains(&spec.relative_humidity) {
        return Err(format!(
            "relative_humidity={} must be within [0, 1]",
            spec.relative_humidity
        ));
    }

    let p_sat = buck_saturation_vapor_pressure_pa(spec.temperature_k);
    let x_w = if spec.relative_humidity > 0.0 {
        let ratio = spec.relative_humidity * p_sat / spec.pressure_pa;
        if ratio >= 0.999_999 {
            return Err(format!(
                "vapor saturation pressure {:.1} Pa at {:.2} K meets or exceeds total pressure {:.1} Pa",
                spec.relative_humidity * p_sat,
                spec.temperature_k,
                spec.pressure_pa
            ));
        }
        ratio
    } else {
        0.0
    };
    let dry_scale = 1.0 - x_w;

    if let Some(ref pure_id) = spec.pure_species_id {
        let sp = find_real_gas_species(pure_id)
            .ok_or_else(|| format!("unknown real-gas species '{pure_id}'"))?;
        let mut comps = vec![(sp.clone(), dry_scale)];
        if x_w > 0.0 {
            let h2o = find_real_gas_species("h2o")
                .ok_or_else(|| "missing built-in h2o species".to_owned())?;
            comps.push((h2o, x_w));
        }
        let norm = NormalizedMoleFractions {
            n2: if sp.id == "nitrogen-n2" {
                dry_scale
            } else {
                0.0
            },
            co2: if sp.id == "co2" { dry_scale } else { 0.0 },
            h2: if sp.id == "hydrogen-h2" {
                dry_scale
            } else {
                0.0
            },
            ch4: if sp.id == "methane-ch4" {
                dry_scale
            } else {
                0.0
            },
            o2: if sp.id == "lox-o2" { dry_scale } else { 0.0 },
            h2o: x_w,
            pure_override: Some((sp.id, dry_scale)),
        };
        return Ok((comps, norm, p_sat));
    }

    let raw = [
        ("nitrogen-n2", spec.n2_mole_fraction),
        ("co2", spec.co2_mole_fraction),
        ("hydrogen-h2", spec.h2_mole_fraction),
        ("methane-ch4", spec.ch4_mole_fraction),
        ("lox-o2", spec.o2_mole_fraction),
    ];
    for (name, val) in raw {
        if !val.is_finite() || val < 0.0 {
            return Err(format!("mole fraction for {name} must be finite and >= 0"));
        }
    }
    let dry_sum: f64 = raw.iter().map(|(_, v)| *v).sum();
    if dry_sum <= 0.0 {
        return Err("sum of dry-basis gas mole fractions must be positive".to_owned());
    }

    let n2 = dry_scale * spec.n2_mole_fraction / dry_sum;
    let co2 = dry_scale * spec.co2_mole_fraction / dry_sum;
    let h2 = dry_scale * spec.h2_mole_fraction / dry_sum;
    let ch4 = dry_scale * spec.ch4_mole_fraction / dry_sum;
    let o2 = dry_scale * spec.o2_mole_fraction / dry_sum;

    let mut comps = Vec::with_capacity(6);
    for (id, xk) in [
        ("nitrogen-n2", n2),
        ("co2", co2),
        ("hydrogen-h2", h2),
        ("methane-ch4", ch4),
        ("lox-o2", o2),
        ("h2o", x_w),
    ] {
        if xk > 0.0 {
            let sp = find_real_gas_species(id)
                .ok_or_else(|| format!("missing built-in species '{id}'"))?;
            comps.push((sp, xk));
        }
    }
    let norm = NormalizedMoleFractions {
        n2,
        co2,
        h2,
        ch4,
        o2,
        h2o: x_w,
        pure_override: None,
    };
    Ok((comps, norm, p_sat))
}

/// Evaluate exact NASA7 multi-component mixture properties at `(T, P, phi)`.
pub fn evaluate_flatus_mixture(spec: &FlatusMixtureSpec) -> Result<FlatusMixtureState, String> {
    let (comps, mole_fractions, p_sat) = resolve_components(spec)?;
    let t = spec.temperature_k;
    let p = spec.pressure_pa;

    let mut m_bar = 0.0;
    let mut cp_over_r_mix = 0.0;
    let mut z_minus_1_est = 0.0;
    for (sp, xk) in &comps {
        m_bar += xk * sp.molar_mass_kg_mol;
        cp_over_r_mix += xk * sp.ideal_cp_over_r(t);
        // Simple virial / Pitzer compressibility estimate |Z - 1| = |B*P/(RT)| scaling for diagnostic flag
        let tr = (t / sp.critical_temperature_k).max(0.2);
        let pr = p / sp.critical_pressure_pa;
        let b0 = 0.083 - 0.422 / tr.powf(1.6);
        let b1 = 0.139 - 0.172 / tr.powf(4.2);
        let dz = pr / tr * (b0 + sp.acentric_factor * b1);
        z_minus_1_est += xk * dz;
    }

    let r_mix = UNIVERSAL_GAS_CONSTANT_J_MOL_K / m_bar;
    let cp = r_mix * cp_over_r_mix;
    let cv = cp - r_mix;
    let gamma = cp / cv;
    let sound_speed = (gamma * r_mix * t).sqrt();
    let density = p / (r_mix * t);
    let mu = wilke_mixture_viscosity(&comps, t);
    let clock_factor = 1.0 / (r_mix * t).sqrt();

    // Baseline clock factor for dry binary air at 310.15 K (M = 0.02885033 kg/mol -> 1/sqrt(R*T))
    let r_dry_air = UNIVERSAL_GAS_CONSTANT_J_MOL_K / (0.79 * 0.028_013_4 + 0.21 * 0.031_998_8);
    let air_clock_factor_310k = 1.0 / (r_dry_air * 310.15).sqrt();

    Ok(FlatusMixtureState {
        profile_id: spec.profile_id.clone(),
        provenance: spec.provenance.clone(),
        scope_notice: NON_CALIBRATED_COMPOSITION_SCOPE.to_owned(),
        temperature_k: t,
        pressure_pa: p,
        relative_humidity: spec.relative_humidity,
        h2o_saturation_pressure_pa: p_sat,
        mole_fractions,
        molar_mass_kg_mol: m_bar,
        molar_mass_g_mol: m_bar * 1_000.0,
        specific_gas_constant_j_kg_k: r_mix,
        cp_j_kg_k: cp,
        cv_j_kg_k: cv,
        gamma,
        sound_speed_m_s: sound_speed,
        density_kg_m3: density,
        dynamic_viscosity_pa_s: mu,
        compressibility_departure_z_minus_1: z_minus_1_est.abs(),
        isothermal_clock_factor_s_m: clock_factor,
        relative_clock_vs_dry_air_310k: clock_factor / air_clock_factor_310k,
    })
}

/// Evaluate isentropic expansion from `spec` (`P_0, T_0`) to `exit_pressure_pa`, flagging
/// whether H2O condensation or CO2 frost/sublimation invalidates silent single-phase ideal gas.
pub fn check_expansion_condensation(
    spec: &FlatusMixtureSpec,
    exit_pressure_pa: f64,
) -> Result<ExpansionCondensationCheck, String> {
    if !exit_pressure_pa.is_finite() || exit_pressure_pa <= 0.0 {
        return Err(format!(
            "exit_pressure_pa={exit_pressure_pa} must be finite and > 0 Pa"
        ));
    }
    let (comps, mole_fractions, _) = resolve_components(spec)?;
    let t0 = spec.temperature_k;
    let p0 = spec.pressure_pa;
    let pr = (exit_pressure_pa / p0).clamp(1.0e-6, 1.0e3);

    let s_mix_mol = |temp: f64| -> f64 {
        comps
            .iter()
            .map(|(sp, xk)| xk * sp.ideal_entropy_t_j_mol_k(temp))
            .sum::<f64>()
    };
    let s0 = s_mix_mol(t0);
    let target_ds = UNIVERSAL_GAS_CONSTANT_J_MOL_K * pr.ln();
    let f = |t_guess: f64| -> f64 { (s_mix_mol(t_guess) - s0) - target_ds };

    let t_exit = if (pr - 1.0).abs() < 1.0e-12 {
        t0
    } else {
        let hi = (t0 * pr.powf(-0.35)).clamp(t0 + 50.0, 6_000.0);
        brent_dekker(&f, 20.0, hi, 1.0e-6, 80)
            .map(|res| res.0)
            .unwrap_or_else(|_| t0 * pr.powf(0.28))
    };

    let p_sat_h2o = buck_saturation_vapor_pressure_pa(t_exit);
    let p_w_exit = mole_fractions.h2o * exit_pressure_pa;
    let h2o_flagged = mole_fractions.h2o > 0.0 && p_w_exit > p_sat_h2o;

    let p_sub_co2 = co2_sublimation_pressure_pa(t_exit);
    let p_co2_exit = mole_fractions.co2 * exit_pressure_pa;
    let co2_flagged = mole_fractions.co2 > 0.0 && t_exit < 216.59 && p_co2_exit > p_sub_co2;

    let valid = !(h2o_flagged || co2_flagged);
    let notice = if valid {
        "single-phase gas regime valid at expansion exit (above H2O dew and CO2 frost curves)"
            .to_owned()
    } else {
        let mut causes = Vec::new();
        if h2o_flagged {
            causes.push(format!(
                "H2O partial {:.1} Pa > p_sat({:.1} K)={:.1} Pa",
                p_w_exit, t_exit, p_sat_h2o
            ));
        }
        if co2_flagged {
            causes.push(format!(
                "CO2 partial {:.1} Pa > p_sub({:.1} K)={:.2e} Pa",
                p_co2_exit, t_exit, p_sub_co2
            ));
        }
        format!(
            "condensation/frost regime flagged ({}); refuse silent single-phase ideal gas or route to wet-interface (#101)",
            causes.join("; ")
        )
    };

    Ok(ExpansionCondensationCheck {
        exit_pressure_pa,
        isentropic_exit_temperature_k: t_exit,
        h2o_saturation_pressure_exit_pa: p_sat_h2o,
        h2o_partial_pressure_exit_pa: p_w_exit,
        h2o_condensation_flagged: h2o_flagged,
        co2_sublimation_pressure_exit_pa: p_sub_co2,
        co2_partial_pressure_exit_pa: p_co2_exit,
        co2_frost_flagged: co2_flagged,
        single_phase_valid: valid,
        regime_notice: notice,
    })
}

/// Evaluate decoupled source gas and exterior medium properties together with exit condensation screening.
pub fn evaluate_decoupled_gas_media(
    source_spec: &FlatusMixtureSpec,
    exterior_spec: &FlatusMixtureSpec,
) -> Result<DecoupledGasMedia, String> {
    let source = evaluate_flatus_mixture(source_spec)?;
    let exterior = evaluate_flatus_mixture(exterior_spec)?;
    let expansion_check = check_expansion_condensation(source_spec, exterior.pressure_pa)?;
    Ok(DecoupledGasMedia {
        source,
        exterior,
        expansion_check,
    })
}

/// Sample a perturbed dry composition around `base` using a Dirichlet concentration factor `kappa`
/// plus optional additive Gaussian-clipped GC-TCD measurement noise (`Sensors 2022`), deterministic
/// with `seed` via [`Philox4x32`].
pub fn sample_flatus_compositions_dirichlet(
    base: &FlatusMixtureSpec,
    concentration_kappa: f64,
    include_gc_noise: bool,
    n_samples: usize,
    seed: u64,
) -> Result<Vec<FlatusMixtureState>, String> {
    if !concentration_kappa.is_finite() || concentration_kappa <= 0.0 {
        return Err("concentration_kappa must be finite and > 0".to_owned());
    }
    let rng = Philox4x32::from_seed_and_tag(Seed256::from_u64(seed), "fart.mixture.dirichlet/v1");
    let mut ctr = 0_u64;
    let next_unit = |c: &mut u64| -> f64 {
        let u = rng.unit_f64(*c);
        *c = c.wrapping_add(1);
        u
    };
    let next_normal = |c: &mut u64, sigma_val: f64| -> f64 {
        let u1 = next_unit(c).max(1.0e-12);
        let u2 = next_unit(c);
        sigma_val * (-2.0 * u1.ln()).sqrt() * (TAU * u2).cos()
    };
    let sigma = GcTcdUncertaintySpec::default();

    let mut base_vec = [
        base.n2_mole_fraction.max(0.0),
        base.co2_mole_fraction.max(0.0),
        base.h2_mole_fraction.max(0.0),
        base.ch4_mole_fraction.max(0.0),
        base.o2_mole_fraction.max(0.0),
    ];
    let s: f64 = base_vec.iter().sum();
    if s <= 0.0 {
        return Err("base dry mole fractions must have positive sum".to_owned());
    }
    for v in &mut base_vec {
        *v /= s;
    }

    let sample_gamma = |c_ctr: &mut u64, alpha: f64| -> f64 {
        if alpha <= 0.0 {
            return 0.0;
        }
        // Marsaglia & Tsang (2000) Gamma(alpha, 1) with shape boost for alpha < 1
        let (a_eff, boost) = if alpha < 1.0 {
            (alpha + 1.0, next_unit(c_ctr).max(1.0e-12).powf(1.0 / alpha))
        } else {
            (alpha, 1.0)
        };
        let d = a_eff - 1.0 / 3.0;
        let c = 1.0 / (9.0 * d).sqrt();
        loop {
            let x = next_normal(c_ctr, 1.0);
            let v = (1.0 + c * x).powi(3);
            if v <= 0.0 {
                continue;
            }
            let u = next_unit(c_ctr).max(1.0e-15);
            if u < 1.0 - 0.0331 * x.powi(4) || u.ln() < 0.5 * x * x + d * (1.0 - v + v.ln()) {
                return d * v * boost;
            }
        }
    };

    let mut out = Vec::with_capacity(n_samples);
    for _ in 0..n_samples {
        let mut draws = [0.0; 5];
        for i in 0..5 {
            // Small pseudo-count keeps absent components near zero unless positive
            let alpha = concentration_kappa * base_vec[i];
            draws[i] = if alpha > 0.0 {
                sample_gamma(&mut ctr, alpha.max(1.0e-4))
            } else {
                0.0
            };
        }
        let dsum: f64 = draws.iter().sum::<f64>().max(1.0e-12);
        for d in &mut draws {
            *d /= dsum;
        }
        if include_gc_noise {
            let sigs = [
                sigma.n2_sigma,
                sigma.co2_sigma,
                sigma.h2_sigma,
                sigma.ch4_sigma,
                sigma.o2_sigma,
            ];
            for i in 0..5 {
                if base_vec[i] > 0.0 {
                    draws[i] = (draws[i] + next_normal(&mut ctr, sigs[i])).max(0.0);
                }
            }
        }
        let mut s_spec = base.clone();
        s_spec.n2_mole_fraction = draws[0];
        s_spec.co2_mole_fraction = draws[1];
        s_spec.h2_mole_fraction = draws[2];
        s_spec.ch4_mole_fraction = draws[3];
        s_spec.o2_mole_fraction = draws[4];
        s_spec.pure_species_id = None;
        out.push(evaluate_flatus_mixture(&s_spec)?);
    }
    Ok(out)
}
