//! Pure Rust biology-neutral Reference Pfft (`ref:rp1:v1`) exact SI
//! defining-constant coordinate chain and deterministic definition event.

use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig, BlowdownError, MAX_BLOWDOWN_STEPS};
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

use crate::blowdown::{AccuracyEvidence, BlowdownResult, simulate_accurate};

/// Frozen Reference Pfft profile identifier.
pub const RP1_PROFILE_ID: &str = "ref:rp1:v1";
/// BIPM SI Brochure reference revision.
pub const SI_BROCHURE_VERSION: &str = "BIPM SI Brochure 9th edition, version 4.01";
/// Caesium-133 hyperfine transition frequency in Hz.
pub const DELTA_NU_CS_HZ: f64 = 9_192_631_770.0;
/// Exact speed of light in vacuum in m/s.
pub const SPEED_OF_LIGHT_M_PER_S: f64 = 299_792_458.0;
/// Exact Planck constant in J s.
pub const PLANCK_J_S: f64 = 6.626_070_15e-34;
/// Exact Boltzmann constant in J/K.
pub const BOLTZMANN_J_PER_K: f64 = 1.380_649e-23;
/// Exact Avogadro constant in 1/mol.
pub const AVOGADRO_PER_MOL: f64 = 6.022_140_76e23;
/// Conventional Earth reference ambient pressure in Pa.
pub const RP1_AMBIENT_PRESSURE_PA: f64 = 101_325.0;
/// Conventional Earth reference ambient temperature in K (20 °C).
pub const RP1_AMBIENT_TEMP_K: f64 = 293.15;

/// Exact dimensionless SI defining-constant coordinates (`docs/METROLOGY.md`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DimensionlessSICoordinates {
    /// `t * delta_nu_Cs`
    pub time: f64,
    /// `x * delta_nu_Cs / c`
    pub length: f64,
    /// `m * c^2 / (h * delta_nu_Cs)`
    pub mass: f64,
    /// `E / (h * delta_nu_Cs)`
    pub energy: f64,
    /// `k * T / (h * delta_nu_Cs)`
    pub temperature: f64,
    /// `p * c^3 / (h * delta_nu_Cs^4)`
    pub pressure: f64,
}

/// Map practical SI values to exact SI defining-constant coordinates.
pub fn compute_si_coordinates(
    time_s: f64,
    length_m: f64,
    mass_kg: f64,
    energy_j: f64,
    temp_k: f64,
    pressure_pa: f64,
) -> DimensionlessSICoordinates {
    let h_nu = PLANCK_J_S * DELTA_NU_CS_HZ;
    DimensionlessSICoordinates {
        time: time_s * DELTA_NU_CS_HZ,
        length: length_m * DELTA_NU_CS_HZ / SPEED_OF_LIGHT_M_PER_S,
        mass: mass_kg * SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S / h_nu,
        energy: energy_j / h_nu,
        temperature: BOLTZMANN_J_PER_K * temp_k / h_nu,
        pressure: pressure_pa * SPEED_OF_LIGHT_M_PER_S.powi(3)
            / (PLANCK_J_S * DELTA_NU_CS_HZ.powi(4)),
    }
}

/// Build the frozen biology-neutral `ref:rp1:v1` coupled blowdown configuration.
pub fn rp1_definition_config() -> Result<BlowdownConfig, BlowdownError> {
    let components = vec![
        Component::new(
            "carrier.n2",
            Mass::new(9.479_978_676_885_288e-5)?,
            SpecificGasConstant::new(296.80)?,
            IsochoricHeatCapacity::new(743.0)?,
        )?,
        Component::new(
            "carrier.o2",
            Mass::new(2.552_301_951_469_116e-5)?,
            SpecificGasConstant::new(259.83)?,
            IsochoricHeatCapacity::new(658.0)?,
        )?,
        Component::new(
            "carrier.co2",
            Mass::new(1.215_381_881_651_96e-6)?,
            SpecificGasConstant::new(188.92)?,
            IsochoricHeatCapacity::new(655.0)?,
        )?,
    ];
    let reservoir = ReservoirState::new(
        components,
        Volume::new(1e-4)?,
        Temperature::new(RP1_AMBIENT_TEMP_K)?,
    )?;
    BlowdownConfig::new(
        reservoir,
        Closure::RigidIsothermal,
        Pressure::new(RP1_AMBIENT_PRESSURE_PA)?,
        AreaLaw::prescribed(Area::new(1e-6)?),
        DischargeCoefficient::new(0.8)?,
        0.005,
        MAX_BLOWDOWN_STEPS,
        0.0,
    )
}

/// Evaluate the deterministic `RP-1 definition event` with controlled adaptive
/// quadrature (`relTol = 1e-10`).
pub fn evaluate_rp1_definition()
-> Result<(BlowdownResult, AccuracyEvidence, DimensionlessSICoordinates), BlowdownError> {
    let cfg = rp1_definition_config()?;
    let opts = AccuracyOptions::new(1e-10, 0.0, 100_000)?;
    let (res, ev) = simulate_accurate(&cfg, opts)?;
    let coords = compute_si_coordinates(
        res.elapsed_s,
        res.signature.equivalent_diameter_m,
        res.mass_out_kg,
        res.enthalpy_out_j,
        RP1_AMBIENT_TEMP_K,
        RP1_AMBIENT_PRESSURE_PA,
    );
    Ok((res, ev, coords))
}
