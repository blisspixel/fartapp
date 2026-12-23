//! Reduced starting-jet/puff exterior, neutral source morphology, forced
//! two-mass interface, monopole radiation, diagnostic sonification and PCM16.
//! See docs/research/MODEL_REVIEW.md for the limits of these approximations.
//! The historical H.872 names refer to local digital sample peak and RMS
//! checks only. They establish neither standards conformance nor exposure.

use std::collections::BTreeMap;

use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

use crate::blowdown::{BlowdownSample, simulate_accurate};
use crate::restriction::Regime;
use crate::valve_fsi::{FletcherClass, StarlingTubeLaw, ValveFsiConfig, simulate_valve_fsi};
use crate::wet_interface::WetFilmParams;

/// Default audio sample rate (48 kHz).
pub const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
/// Local discrete sample peak ceiling (`-1.0 dBFS`).
pub const SAFE_PEAK_CEILING_DBFS: f64 = -1.0;
/// Local whole-buffer RMS ceiling (`-18.0 dBFS`).
pub const SAFE_RMS_CEILING_DBFS: f64 = -18.0;

/// Audio synthesis kind — physical acoustics and diagnostic sonification are
/// never conflated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioRenderMode {
    /// Procedural physical acoustics from the coupled two-mass valve oscillator
    /// and compact monopole radiator `p(t) = rho * (dQ/dt) / (4*pi*r)`.
    PhysicalAcoustics,
    /// Diagnostic mapping (`diagnostic.flow-pitch/v1`) with normalized log-pressure
    /// pitch sweep, resampling across the recorded history, and PolyBLEP antialiased square timbre.
    DiagnosticSonification,
}

impl AudioRenderMode {
    /// Wire-stable string identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::PhysicalAcoustics => "physical_acoustics",
            Self::DiagnosticSonification => "diagnostic_sonification",
        }
    }
}

/// Neutral physical parameters for a reservoir-valve-exterior acoustic event.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMorphology {
    /// Reservoir volume (m^3).
    pub reservoir_volume_m3: f64,
    /// Initial gauge overpressure `P0 - Pb` (Pa).
    pub overpressure_pa: f64,
    /// Ambient back pressure `Pb` (Pa); `0.0` denotes vacuum.
    pub ambient_pressure_pa: f64,
    /// Ambient gas temperature (K).
    pub ambient_temperature_k: f64,
    /// Ambient medium density (kg/m^3); `0.0` denotes vacuum (no acoustic medium).
    pub ambient_density_kg_m3: f64,
    /// Rest aperture area `A0` (m^2).
    pub aperture_area_m2: f64,
    /// Discharge coefficient `Cd`.
    pub discharge_coefficient: f64,
    /// Effective single-lobe valve mass `mu` (kg) in the two-mass interface model.
    pub valve_mass_kg: f64,
    /// Primary structural stiffness `k1` (N/m).
    pub stiffness_k1_n_m: f64,
    /// Downstream structural stiffness `k2` (N/m).
    pub stiffness_k2_n_m: f64,
    /// Inter-mass coupling stiffness `kc` (N/m).
    pub coupling_stiffness_n_m: f64,
    /// Structural damping ratio `zeta`.
    pub damping_ratio: f64,
    /// Effective pressure-bearing area `S1` (m^2) driving valve mass 1.
    pub pressure_area_m2: f64,
    /// Observer distance `r` (m) for monopole radiation.
    pub observer_distance_m: f64,
    /// Specific gas constant `R` of the gas & ambient medium in J/(kg*K) (Earth dry air: `287.05`).
    pub gas_constant_j_kg_k: f64,
    /// Ratio of specific heats `gamma = cp / cv` (Earth dry air: `1.4`).
    pub gamma: f64,
    /// Dynamic viscosity `mu` in Pa*s for classical Stokes-Kirchhoff attenuation (Earth air: `1.81e-5`).
    pub dynamic_viscosity_pa_s: f64,
}

/// Transparent record of every physical parameter altered by a named comic
/// preset relative to the biology-neutral Reference Pfft (`ref:rp1:v1`) baseline.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetPatch {
    /// Preset identifier (`reference`, `big-butt`, `small-butt`, `intensity-1`..`intensity-5`).
    pub preset_id: String,
    /// Reference baseline (`ref:rp1:v1`).
    pub base_reference: String,
    /// Explicit numeric overrides applied to `SourceMorphology`.
    pub parameter_overrides: BTreeMap<String, f64>,
    /// Honest declaration that comic presets are transparent parameter patches only.
    pub transparency_note: String,
}

/// Named comic presets & 5-level logarithmic jet kinetic-energy intensity ladder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcousticPreset {
    /// Biology-neutral Reference Pfft (`ref:rp1:v1`) baseline.
    ReferencePfft,
    /// Larger volume, heavier compliant valve, lower fundamental flutter frequency.
    BigButt,
    /// Tighter aperture, stiffer lighter valve, higher fundamental flutter frequency.
    SmallButt,
    /// Playful high-chirp tight-valve preset (40 mL, 0.45 mm^2, stiff light valve).
    Squeaker,
    /// Classic wide floppy membrane preset (260 mL, 2.2 mm^2, deep low rumble).
    Whoopee,
    /// Dramatic pitch-dropping brassy sweep (200 mL, 2600 Pa overpressure).
    Trombone,
    /// Heavy damped low-frequency wobble (220 mL, 1.8 mm^2, heavy valve mass).
    BubbleTuba,
    /// High-overpressure energetic subsonic jet + snappy recoil impulse (120 mL, 3800 Pa).
    RocketPfft,
    /// Gentle whispery subsonic puff (65 mL, 380 Pa soft overpressure).
    StealthPoot,
    /// Intensity ladder level `1..=5` spaced logarithmically in jet kinetic energy.
    Intensity(u8),
}

impl AcousticPreset {
    /// Parse a CLI preset identifier.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "reference" | "rp1" => Some(Self::ReferencePfft),
            "big-butt" | "big_butt" => Some(Self::BigButt),
            "small-butt" | "small_butt" => Some(Self::SmallButt),
            "squeaker" => Some(Self::Squeaker),
            "whoopee" => Some(Self::Whoopee),
            "trombone" => Some(Self::Trombone),
            "bubble-tuba" | "bubble_tuba" => Some(Self::BubbleTuba),
            "rocket-pfft" | "rocket_pfft" => Some(Self::RocketPfft),
            "stealth-poot" | "stealth_poot" => Some(Self::StealthPoot),
            "1" | "intensity-1" => Some(Self::Intensity(1)),
            "2" | "intensity-2" => Some(Self::Intensity(2)),
            "3" | "intensity-3" => Some(Self::Intensity(3)),
            "4" | "intensity-4" => Some(Self::Intensity(4)),
            "5" | "intensity-5" => Some(Self::Intensity(5)),
            _ => None,
        }
    }

    /// Build the neutral `SourceMorphology` and its transparent `PresetPatch`.
    pub fn build(self) -> (SourceMorphology, PresetPatch) {
        let mut m = SourceMorphology::reference_pfft();
        let mut overrides = BTreeMap::new();
        let preset_id = match self {
            Self::ReferencePfft => "reference".to_owned(),
            Self::BigButt => {
                m.reservoir_volume_m3 = 2.4e-4;
                m.overpressure_pa = 1_350.0;
                m.aperture_area_m2 = 1.6e-6;
                m.valve_mass_kg = 2.2e-4;
                m.stiffness_k1_n_m = 42.0;
                m.stiffness_k2_n_m = 36.0;
                m.damping_ratio = 0.045;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "big-butt".to_owned()
            }
            Self::SmallButt => {
                m.reservoir_volume_m3 = 5.0e-5;
                m.overpressure_pa = 1_600.0;
                m.aperture_area_m2 = 6.0e-7;
                m.valve_mass_kg = 4.5e-5;
                m.stiffness_k1_n_m = 135.0;
                m.stiffness_k2_n_m = 120.0;
                m.damping_ratio = 0.04;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "small-butt".to_owned()
            }
            Self::Squeaker => {
                m.reservoir_volume_m3 = 4.0e-5;
                m.overpressure_pa = 1_450.0;
                m.aperture_area_m2 = 4.5e-7;
                m.valve_mass_kg = 3.2e-5;
                m.stiffness_k1_n_m = 168.0;
                m.stiffness_k2_n_m = 152.0;
                m.damping_ratio = 0.035;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "squeaker".to_owned()
            }
            Self::Whoopee => {
                m.reservoir_volume_m3 = 2.6e-4;
                m.overpressure_pa = 1_550.0;
                m.aperture_area_m2 = 2.2e-6;
                m.valve_mass_kg = 2.8e-4;
                m.stiffness_k1_n_m = 34.0;
                m.stiffness_k2_n_m = 29.0;
                m.damping_ratio = 0.042;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "whoopee".to_owned()
            }
            Self::Trombone => {
                m.reservoir_volume_m3 = 2.0e-4;
                m.overpressure_pa = 2_600.0;
                m.aperture_area_m2 = 1.35e-6;
                m.valve_mass_kg = 1.9e-4;
                m.stiffness_k1_n_m = 56.0;
                m.stiffness_k2_n_m = 44.0;
                m.damping_ratio = 0.038;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "trombone".to_owned()
            }
            Self::BubbleTuba => {
                m.reservoir_volume_m3 = 2.2e-4;
                m.overpressure_pa = 1_100.0;
                m.aperture_area_m2 = 1.8e-6;
                m.valve_mass_kg = 3.2e-4;
                m.stiffness_k1_n_m = 30.0;
                m.stiffness_k2_n_m = 25.0;
                m.damping_ratio = 0.085;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "bubble-tuba".to_owned()
            }
            Self::RocketPfft => {
                m.reservoir_volume_m3 = 1.2e-4;
                m.overpressure_pa = 3_800.0;
                m.aperture_area_m2 = 9.0e-7;
                m.valve_mass_kg = 9.0e-5;
                m.stiffness_k1_n_m = 92.0;
                m.stiffness_k2_n_m = 80.0;
                m.damping_ratio = 0.048;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "rocket-pfft".to_owned()
            }
            Self::StealthPoot => {
                m.reservoir_volume_m3 = 6.5e-5;
                m.overpressure_pa = 380.0;
                m.aperture_area_m2 = 7.5e-7;
                m.valve_mass_kg = 7.5e-5;
                m.stiffness_k1_n_m = 88.0;
                m.stiffness_k2_n_m = 76.0;
                m.damping_ratio = 0.075;
                overrides.insert("reservoir_volume_m3".into(), m.reservoir_volume_m3);
                overrides.insert("overpressure_pa".into(), m.overpressure_pa);
                overrides.insert("aperture_area_m2".into(), m.aperture_area_m2);
                overrides.insert("valve_mass_kg".into(), m.valve_mass_kg);
                overrides.insert("stiffness_k1_n_m".into(), m.stiffness_k1_n_m);
                overrides.insert("stiffness_k2_n_m".into(), m.stiffness_k2_n_m);
                overrides.insert("damping_ratio".into(), m.damping_ratio);
                "stealth-poot".to_owned()
            }
            Self::Intensity(level) => {
                // Five presets with increasing jet kinetic energy. Level 5
                // starts choked and crosses into subsonic discharge.
                let clamped = level.clamp(1, 5);
                let (vol, dp, area, mass, k1, k2) = match clamped {
                    1 => (4.0e-5, 350.0, 5.5e-7, 9.0e-5, 95.0, 85.0),
                    2 => (7.5e-5, 650.0, 8.0e-7, 1.0e-4, 82.0, 72.0),
                    3 => (1.0e-4, 930.0, 1.0e-6, 1.1e-4, 72.0, 64.0),
                    4 => (2.5e-4, 4_200.0, 2.0e-6, 1.6e-4, 58.0, 50.0),
                    _ => (6.0e-4, 110_000.0, 4.0e-6, 2.4e-4, 48.0, 42.0),
                };
                m.reservoir_volume_m3 = vol;
                m.overpressure_pa = dp;
                m.aperture_area_m2 = area;
                m.valve_mass_kg = mass;
                m.stiffness_k1_n_m = k1;
                m.stiffness_k2_n_m = k2;
                overrides.insert("reservoir_volume_m3".into(), vol);
                overrides.insert("overpressure_pa".into(), dp);
                overrides.insert("aperture_area_m2".into(), area);
                overrides.insert("valve_mass_kg".into(), mass);
                overrides.insert("stiffness_k1_n_m".into(), k1);
                overrides.insert("stiffness_k2_n_m".into(), k2);
                format!("intensity-{clamped}")
            }
        };
        (
            m,
            PresetPatch {
                preset_id,
                base_reference: "ref:rp1:v1".to_owned(),
                parameter_overrides: overrides,
                transparency_note: "comic presets are inspectable parameter patches over ref:rp1:v1 with zero hidden physics mutation".to_owned(),
            },
        )
    }
}

impl SourceMorphology {
    /// Biology-neutral Reference Pfft (`ref:rp1:v1`) baseline morphology.
    pub fn reference_pfft() -> Self {
        Self {
            reservoir_volume_m3: 1.0e-4,
            overpressure_pa: 930.0,
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 293.15,
            ambient_density_kg_m3: 1.2041,
            aperture_area_m2: 1.0e-6,
            discharge_coefficient: 0.8,
            valve_mass_kg: 1.1e-4,
            stiffness_k1_n_m: 72.0,
            stiffness_k2_n_m: 64.0,
            coupling_stiffness_n_m: 28.0,
            damping_ratio: 0.05,
            pressure_area_m2: 3.5e-5,
            observer_distance_m: 1.0,
            gas_constant_j_kg_k: 287.05,
            gamma: 1.4,
            dynamic_viscosity_pa_s: 1.81e-5,
        }
    }

    /// Build the corresponding validated `BlowdownConfig` for this morphology.
    pub fn to_blowdown_config(&self) -> Result<BlowdownConfig, String> {
        if !(self.ambient_pressure_pa.is_finite()
            && self.ambient_pressure_pa >= 0.0
            && self.overpressure_pa.is_finite()
            && self.overpressure_pa > 0.0
            && self.reservoir_volume_m3.is_finite()
            && self.reservoir_volume_m3 > 0.0
            && self.ambient_temperature_k.is_finite()
            && self.ambient_temperature_k > 0.0
            && self.aperture_area_m2.is_finite()
            && self.aperture_area_m2 > 0.0
            && self.discharge_coefficient.is_finite()
            && self.discharge_coefficient > 0.0
            && self.discharge_coefficient <= 1.0
            && self.gas_constant_j_kg_k.is_finite()
            && self.gas_constant_j_kg_k > 0.0
            && self.gamma.is_finite()
            && self.gamma > 1.0
            && self.gamma <= 2.0
            && self.dynamic_viscosity_pa_s.is_finite()
            && self.dynamic_viscosity_pa_s > 0.0)
        {
            return Err("invalid_source_morphology_parameters".to_owned());
        }
        let r_gas = self.gas_constant_j_kg_k;
        let cv_gas = r_gas / (self.gamma - 1.0);
        // Preserve full internal reservoir pressure even when exterior ambient_pressure_pa == 0
        // (vacuum discharge uses a 1 Pa continuum back-pressure floor without collapsing m0).
        let pb = if self.ambient_pressure_pa > 0.0 {
            self.ambient_pressure_pa
        } else {
            1.0
        };
        let p_ref = if self.ambient_pressure_pa > 0.0 {
            self.ambient_pressure_pa
        } else {
            101_325.0
        };
        let p0 = p_ref + self.overpressure_pa;
        let m0 = p0 * self.reservoir_volume_m3 / (r_gas * self.ambient_temperature_k);
        // Keep 5e-4 step fraction for ordinary & level 1..5 cases, but scale up
        // automatically for very high pressure ratios (non-vacuum) so 2048 steps
        // never silently truncate the discharge.
        let frac_step = if self.ambient_pressure_pa > 0.0 && p0 > pb {
            let needed = (p0 / pb).ln() / 5e-4;
            if needed > 1800.0 {
                (1.0 - (pb / p0).powf(1.0 / 1800.0)).clamp(5e-4, 0.05)
            } else {
                5e-4
            }
        } else {
            5e-4
        };
        let comp = Component::new(
            "gas_surrogate",
            Mass::new(m0).map_err(|e| e.reason().to_owned())?,
            SpecificGasConstant::new(r_gas).map_err(|e| e.reason().to_owned())?,
            IsochoricHeatCapacity::new(cv_gas).map_err(|e| e.reason().to_owned())?,
        )
        .map_err(|e| e.reason().to_owned())?;
        let state = ReservoirState::new(
            vec![comp],
            Volume::new(self.reservoir_volume_m3).map_err(|e| e.reason().to_owned())?,
            Temperature::new(self.ambient_temperature_k).map_err(|e| e.reason().to_owned())?,
        )
        .map_err(|e| e.reason().to_owned())?;
        BlowdownConfig::new(
            state,
            Closure::RigidIsothermal,
            Pressure::new(pb).map_err(|e| e.reason().to_owned())?,
            AreaLaw::prescribed(
                Area::new(self.aperture_area_m2).map_err(|e| e.reason().to_owned())?,
            ),
            DischargeCoefficient::new(self.discharge_coefficient)
                .map_err(|e| e.reason().to_owned())?,
            frac_step,
            2048,
            0.0,
        )
        .map_err(|e| e.reason().to_owned())
    }
}

/// Reduced starting-jet / puff exterior summary (declared reduced model).
#[derive(Debug, Clone, PartialEq)]
pub struct ReducedExteriorPlume {
    /// Model identifier (`reduced.starting-jet-puff/v1`).
    pub model_id: String,
    /// Equivalent exit diameter `D = sqrt(4 A / pi)` (m).
    pub exit_diameter_m: f64,
    /// Stroke ratio `L / D`.
    pub stroke_ratio_l_d: f64,
    /// Gharib pinch-off leading vortex-ring fraction `min(1, 4 / (L/D))`.
    pub ring_fraction: f64,
    /// Slug-model shed circulation `Gamma = integral (u^2/2) dt` (m^2/s).
    pub slug_circulation_m2_s: f64,
    /// Initial jet kinetic power `0.5 * q * u^2` (W).
    pub initial_jet_power_w: f64,
    /// Integrated jet kinetic energy `integral 0.5 * u^2 dm` (J).
    pub jet_kinetic_energy_j: f64,
    /// Estimated centerline momentum-decay distance where `u(x) <= 0.1 * u0` (m).
    pub tenth_velocity_reach_m: f64,
    /// Explicit nonclaim noting this is a reduced exterior model, not resolved 3D CFD.
    pub nonclaim: String,
}

/// Clip-integrated diagnostics and radiation summary from the two-mass interface model.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceOscillatorSummary {
    /// Oscillator model identifier (`"valve.two-mass-fsi/v1"` or opt-in `"designer.driven-reed/v1"`).
    pub model_id: String,
    /// Uncoupled natural frequency of mass 1 (Hz), prior to forcing and damping.
    pub fundamental_flutter_hz: f64,
    /// Work performed by reservoir overpressure on the valve walls (J).
    pub fluid_work_j: f64,
    /// Structural viscous dissipation inside the two-mass valve (J).
    pub structural_dissipation_j: f64,
    /// Empirical loss proxy based on modulated volume flow (J).
    pub fluid_dissipation_j: f64,
    /// Whole-clip difference `fluid_work - structural_dissipation - fluid_dissipation` (J).
    pub net_cycle_energy_j: f64,
    /// Linearized Hopf threshold overpressure `p_th` (Pa), if an oscillatory instability crossing exists.
    pub onset_pressure_pa: Option<f64>,
    /// Linearized Hopf frequency `Im(lambda_th)/(2*pi)` at onset (Hz).
    pub onset_frequency_hz: Option<f64>,
    /// Dynamical verdict (`"limit-cycle"`, `"decaying-transient"`, `"below-onset-passive"`, `"vacuum-silence"`, `"legacy-forced-sine"`).
    pub stability_verdict: String,
    /// Converged steady-tail oscillation half-amplitude (m).
    pub limit_cycle_amplitude_m: f64,
    /// Bifurcation classification (`"supercritical-soft-onset"`, `"subcritical-hysteresis"`, `"passive-overdamped"`, `"forced-sine"`).
    pub bifurcation_type: String,
    /// Fletcher `(sigma1, sigma2)` valve orientation classification.
    pub fletcher_class: String,
    /// True when ambient medium is vacuum (`Pb == 0` or `rho == 0`) — zero radiated audio.
    pub vacuum_silence: bool,
    /// Explicit silence reason when `vacuum_silence` is true.
    pub silence_reason: Option<String>,
    /// Observer distance (m).
    pub observer_distance_m: f64,
    /// Radiated RMS acoustic pressure at observer distance (Pa); `0.0` in vacuum.
    pub radiated_rms_pa: f64,
    /// Estimated sound pressure level (dB SPL re 20 uPa) at observer distance; `None` in vacuum.
    pub estimated_spl_db: Option<f64>,
}

/// Exact mechanical energy conservation ledger for the two-mass valve ODE:
/// `E = 0.5*m*(v1^2 + v2^2) + 0.5*k1*x1^2 + 0.5*k2*x2^2 + 0.5*kc*(x1 - x2)^2 + PE_contact`.
#[derive(Debug, Clone, PartialEq)]
pub struct MechanicalEnergyLedger {
    /// Initial mechanical energy `E(0)` (J).
    pub initial_energy_j: f64,
    /// Final mechanical energy `E(T)` (J).
    pub final_energy_j: f64,
    /// Integrated external pressure driving work `W_drive` (J).
    pub drive_work_j: f64,
    /// Integrated viscous damping dissipation `D_viscous >= 0` (J).
    pub viscous_dissipation_j: f64,
    /// Exact inelastic contact/projection energy loss `D_contact >= 0` (J).
    pub contact_dissipation_j: f64,
    /// Wet mucus squeeze-film viscous dissipation `D_film >= 0` (J).
    pub film_dissipation_j: f64,
    /// Capillary liquid-bridge adhesion hysteresis work `W_adhesion` (J).
    pub adhesion_work_j: f64,
    /// Energy conservation residual `(E_end - E_0) - (W_drive - D_viscous - D_contact - D_film - W_adhesion)` (J).
    pub energy_balance_residual_j: f64,
}

/// Configuration for coupled FSI vs explicit opt-in legacy forced-sine synthesis.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupledSynthesisOptions {
    /// Fletcher `(sigma1, sigma2)` valve class (default `Sideways`).
    pub fletcher_class: FletcherClass,
    /// Wet mucus thin-film parameters (`WetFilmParams::dry()` by default).
    pub wet_film: WetFilmParams,
    /// Optional Starling collapsible-outlet tube closure.
    pub starling_tube: Option<StarlingTubeLaw>,
    /// Explicit opt-in legacy sinusoidal forcing frequency (`Some(hz)` selects `"designer.driven-reed/v1"`).
    pub legacy_sine_hz: Option<f64>,
    /// Slit length `L` determining rest gap `h0 = A0 / L` (default `5 mm` = `0.005 m`).
    pub slit_length_m: f64,
    /// Hold upstream pressure constant during fixed-reservoir diagnostics (default `false` for transient blowdown).
    pub constant_upstream_pressure: bool,
}

impl Default for CoupledSynthesisOptions {
    fn default() -> Self {
        Self {
            fletcher_class: FletcherClass::Sideways,
            wet_film: WetFilmParams::dry(),
            starling_tube: None,
            legacy_sine_hz: None,
            slit_length_m: 0.005,
            constant_upstream_pressure: false,
        }
    }
}

/// Exact coupled undamped normal modes and damped modal diagnostics for the
/// two-mass oscillator `(m, k1, k2, kc, c1, c2)`.
#[derive(Debug, Clone, PartialEq)]
pub struct CoupledModalDiagnostics {
    /// Lower undamped normal-mode frequency `f_-` (Hz).
    pub lower_undamped_hz: f64,
    /// Upper undamped normal-mode frequency `f_+` (Hz).
    pub upper_undamped_hz: f64,
    /// Lower damped natural frequency `f_{d,-}` (Hz; `0.0` if overdamped).
    pub lower_damped_hz: f64,
    /// Upper damped natural frequency `f_{d,+}` (Hz; `0.0` if overdamped).
    pub upper_damped_hz: f64,
    /// Modal damping ratio of the lower mode.
    pub lower_modal_damping_ratio: f64,
    /// Modal damping ratio of the upper mode.
    pub upper_modal_damping_ratio: f64,
    /// Eigenvector amplitude ratio `v2 / v1` for the lower (in-phase) normal mode.
    pub lower_mode_ratio_v2_over_v1: f64,
    /// Eigenvector amplitude ratio `v2 / v1` for the upper (anti-phase) normal mode.
    pub upper_mode_ratio_v2_over_v1: f64,
}

/// Multi-mechanism aeroacoustic decomposition at observer distance `r`.
#[derive(Debug, Clone, PartialEq)]
pub struct AeroacousticDecomposition {
    /// Local speed of sound `c0 = sqrt(gamma * R * T_inf)` (m/s).
    pub sound_speed_m_s: f64,
    /// Retarded propagation delay `tau = r / c0` (s).
    pub retarded_delay_s: f64,
    /// Helmholtz compactness parameter `k * a = 2*pi*f_-*a / c0`.
    pub helmholtz_ka: f64,
    /// Classical Stokes-Kirchhoff thermoviscous atmospheric attenuation at `f_-` (dB/m).
    pub classical_absorption_db_per_m: f64,
    /// Compact monopole volume-flow radiation RMS at `r` (Pa).
    pub monopole_rms_pa: f64,
    /// Curle aerodynamic dipole force-derivative radiation RMS at `r` (Pa).
    pub dipole_rms_pa: f64,
    /// Lighthill jet-mixing quadrupole scaling RMS estimate at `r` (Pa).
    pub quadrupole_scale_rms_pa: f64,
}

/// Compute exact coupled undamped and Rayleigh/modal damped eigenfrequencies
/// for the symmetric two-mass valve `(m, k1, k2, kc, c1, c2)`.
pub fn compute_coupled_modes(
    mass_kg: f64,
    k1: f64,
    k2: f64,
    kc: f64,
    c1: f64,
    c2: f64,
) -> CoupledModalDiagnostics {
    let m = mass_kg.max(1e-12);
    let center = 0.5 * (k1 + k2) + kc;
    let split = (0.5 * (k1 - k2)).hypot(kc);
    let lam_lo = (center - split).max(0.0);
    let lam_hi = (center + split).max(0.0);
    let w_lo = (lam_lo / m).sqrt();
    let w_hi = (lam_hi / m).sqrt();
    let (z_lo, z_hi, ratio_lo, ratio_hi) = if kc.abs() > 1e-15 {
        let r_lo = (k1 + kc - lam_lo) / kc;
        let r_hi = (k1 + kc - lam_hi) / kc;
        let modal_zeta = |ratio: f64, w: f64| -> f64 {
            if w <= 1e-12 {
                return 0.0;
            }
            let c_eff = (c1 + c2 * ratio * ratio) / (1.0 + ratio * ratio);
            c_eff / (2.0 * m * w)
        };
        (modal_zeta(r_lo, w_lo), modal_zeta(r_hi, w_hi), r_lo, r_hi)
    } else if k1 <= k2 {
        // Uncoupled: lower mode is mass 1 ([1, 0]), upper mode is mass 2 ([0, 1]).
        let zl = if w_lo > 1e-12 {
            c1 / (2.0 * m * w_lo)
        } else {
            0.0
        };
        let zh = if w_hi > 1e-12 {
            c2 / (2.0 * m * w_hi)
        } else {
            0.0
        };
        (zl, zh, 0.0, 0.0)
    } else {
        // Uncoupled: lower mode is mass 2 ([0, 1]), upper mode is mass 1 ([1, 0]).
        let zl = if w_lo > 1e-12 {
            c2 / (2.0 * m * w_lo)
        } else {
            0.0
        };
        let zh = if w_hi > 1e-12 {
            c1 / (2.0 * m * w_hi)
        } else {
            0.0
        };
        (zl, zh, 0.0, 0.0)
    };
    let wd_lo = if z_lo < 1.0 {
        w_lo * (1.0 - z_lo * z_lo).sqrt()
    } else {
        0.0
    };
    let wd_hi = if z_hi < 1.0 {
        w_hi * (1.0 - z_hi * z_hi).sqrt()
    } else {
        0.0
    };
    CoupledModalDiagnostics {
        lower_undamped_hz: w_lo / std::f64::consts::TAU,
        upper_undamped_hz: w_hi / std::f64::consts::TAU,
        lower_damped_hz: wd_lo / std::f64::consts::TAU,
        upper_damped_hz: wd_hi / std::f64::consts::TAU,
        lower_modal_damping_ratio: z_lo,
        upper_modal_damping_ratio: z_hi,
        lower_mode_ratio_v2_over_v1: ratio_lo,
        upper_mode_ratio_v2_over_v1: ratio_hi,
    }
}

/// Digital sample peak, 4x oversampled intersample true peak, and whole-clip
/// RMS checks before PCM quantization.
#[derive(Debug, Clone, PartialEq)]
pub struct SafeListeningReceipt {
    /// Legacy reference string retained for wire compatibility.
    pub standard: String,
    /// Rendered audio mode.
    pub audio_mode: AudioRenderMode,
    /// Sample rate (Hz).
    pub sample_rate_hz: u32,
    /// Output duration (s).
    pub duration_s: f64,
    /// Discrete sample peak level after limiting (dBFS).
    pub true_peak_dbfs: f64,
    /// 4x oversampled polyphase FIR intersample true peak (ITU-R BS.1770-5 Annex 2, dBFS).
    pub intersample_true_peak_dbfs: f64,
    /// Measured RMS level after limiting (dBFS).
    pub rms_dbfs: f64,
    /// True if the limiter applied gain reduction for any local ceiling.
    pub limiter_engaged: bool,
    /// True when discrete peak, 4x intersample peak <= -1.0 dBFS and RMS <= -18.0 dBFS.
    pub compliant: bool,
    /// Explicit acoustic nonclaim.
    pub nonclaim: String,
}

/// Complete physical + acoustic synthesis bundle.
#[derive(Debug, Clone)]
pub struct ProceduralAudioBundle {
    /// Reduced exterior starting-jet/puff summary.
    pub exterior: ReducedExteriorPlume,
    /// Two-mass valve oscillator + radiation summary.
    pub oscillator: InterfaceOscillatorSummary,
    /// Exact RK4 mechanical energy conservation ledger.
    pub mechanical_ledger: MechanicalEnergyLedger,
    /// Exact coupled undamped and damped modal diagnostics.
    pub modes: CoupledModalDiagnostics,
    /// Multi-mechanism aeroacoustic radiation decomposition (monopole/Curle dipole/Lighthill).
    pub aeroacoustics: AeroacousticDecomposition,
    /// Local digital level checks (including 4x intersample true peak).
    pub listening: SafeListeningReceipt,
    /// Normalized floating-point mono PCM samples in `[-1.0, 1.0]`.
    pub samples: Vec<f64>,
    /// Encoded RIFF/WAVE 16-bit mono PCM bytes.
    pub wav_bytes: Vec<u8>,
}

/// Compute the reduced starting-jet/puff exterior summary from a blowdown history.
pub fn compute_reduced_exterior(
    morphology: &SourceMorphology,
    samples: &[BlowdownSample],
    stroke_m: f64,
) -> ReducedExteriorPlume {
    let d_exit = (4.0 * morphology.aperture_area_m2 / std::f64::consts::PI).sqrt();
    let l_d = if d_exit > 0.0 { stroke_m / d_exit } else { 0.0 };
    let ring_fraction = if l_d > 0.0 { (4.0 / l_d).min(1.0) } else { 1.0 };
    let first = samples.first();
    let initial_power = first
        .map(|s| 0.5 * s.mass_flow_kg_per_s * s.exit_speed_m_per_s * s.exit_speed_m_per_s)
        .unwrap_or(0.0);
    let mut circulation = 0.0;
    let mut kinetic_energy = 0.0;
    for pair in samples.windows(2) {
        let dt = (pair[1].time_s - pair[0].time_s).max(0.0);
        let dm = (pair[0].mass_kg - pair[1].mass_kg).max(0.0);
        let u2 = 0.5
            * (pair[0].exit_speed_m_per_s * pair[0].exit_speed_m_per_s
                + pair[1].exit_speed_m_per_s * pair[1].exit_speed_m_per_s);
        circulation += 0.5 * u2 * dt;
        kinetic_energy += 0.5 * u2 * dm;
    }
    let reach = (62.0 * d_exit).min(stroke_m.max(d_exit));
    ReducedExteriorPlume {
        model_id: "reduced.starting-jet-puff/v1".to_owned(),
        exit_diameter_m: d_exit,
        stroke_ratio_l_d: l_d,
        ring_fraction,
        slug_circulation_m2_s: circulation,
        initial_jet_power_w: initial_power,
        jet_kinetic_energy_j: kinetic_energy,
        tenth_velocity_reach_m: reach,
        nonclaim: "reduced starting-jet/puff exterior model; does not resolve 3D turbulent eddies or room acoustics".to_owned(),
    }
}

/// PolyBLEP antialiasing residual (Valimaki & Huovilainen 2007) for a phase
/// discontinuity at `t = 0` or `t = 1`, given normalized frequency `dt = f / fs`.
pub fn polyblep(t: f64, dt: f64) -> f64 {
    if dt <= 0.0 {
        return 0.0;
    }
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Band-limited square wave using PolyBLEP corrections at both phase transitions.
pub fn polyblep_square(phase: f64, dt: f64) -> f64 {
    let naive = if phase < 0.5 { 1.0 } else { -1.0 };
    let half = (phase + 0.5).rem_euclid(1.0);
    naive + polyblep(phase, dt) - polyblep(half, dt)
}

/// Synthesize a complete physical or diagnostic audio bundle from a neutral
/// `SourceMorphology` using the two-way coupled FSI solver by default.
pub fn synthesize_procedural_audio(
    morphology: &SourceMorphology,
    mode: AudioRenderMode,
    sample_rate_hz: u32,
) -> Result<ProceduralAudioBundle, String> {
    synthesize_traced(morphology, mode, sample_rate_hz, None, |_, _, _| {})
}

/// Observe the two displacements in metres after each audio sample's mechanical
/// substeps. Uses the two-way coupled FSI solver (`valve.two-mass-fsi/v1`) when
/// `drive_hz` is `None`; a supplied frequency applies the opt-in legacy sinusoidal
/// drive (`designer.driven-reed/v1`).
pub fn synthesize_traced(
    morphology: &SourceMorphology,
    mode: AudioRenderMode,
    sample_rate_hz: u32,
    drive_hz: Option<f64>,
    observe: impl FnMut(usize, f64, f64),
) -> Result<ProceduralAudioBundle, String> {
    let opts = CoupledSynthesisOptions {
        legacy_sine_hz: drive_hz,
        ..Default::default()
    };
    synthesize_coupled_traced(morphology, mode, sample_rate_hz, &opts, observe)
}

/// Synthesize a complete physical or diagnostic audio bundle with explicit coupled FSI,
/// Fletcher valve class, wet mucus interface, optional Starling outlet, or opt-in legacy sine drive.
pub fn synthesize_coupled_traced(
    morphology: &SourceMorphology,
    mode: AudioRenderMode,
    sample_rate_hz: u32,
    coupled_opts: &CoupledSynthesisOptions,
    mut observe: impl FnMut(usize, f64, f64),
) -> Result<ProceduralAudioBundle, String> {
    coupled_opts.wet_film.validate()?;
    let drive_hz = coupled_opts.legacy_sine_hz;
    let fs = sample_rate_hz.clamp(8_000, 96_000);
    let cfg = morphology.to_blowdown_config()?;
    // The choked and vacuum presets need more than 20k quadrature evaluations.
    let opts = AccuracyOptions::new(1e-8, 0.0, 40_000).map_err(|e| e.reason().to_owned())?;
    let acct = simulate_accurate(&cfg, opts)
        .map(|(r, _)| r)
        .map_err(|e| format!("blowdown failed: {e}"))?;
    let exterior =
        compute_reduced_exterior(morphology, &acct.samples, acct.signature.stroke_length_m);

    // Vacuum check: zero acoustic medium guarantees exact silence with zero fabricated audio.
    let is_vacuum =
        morphology.ambient_pressure_pa <= 0.0 || morphology.ambient_density_kg_m3 <= 0.0;
    let duration_s = acct.elapsed_s.clamp(0.08, 4.0);
    let count = ((duration_s * fs as f64).round() as usize).clamp(64, (fs as usize) * 4);
    let dt = 1.0 / fs as f64;
    let dist = morphology.observer_distance_m.max(0.05);

    if !(morphology.valve_mass_kg.is_finite()
        && morphology.valve_mass_kg > 0.0
        && morphology.stiffness_k1_n_m.is_finite()
        && morphology.stiffness_k1_n_m > 0.0
        && morphology.stiffness_k2_n_m.is_finite()
        && morphology.stiffness_k2_n_m > 0.0
        && morphology.coupling_stiffness_n_m.is_finite()
        && morphology.coupling_stiffness_n_m >= 0.0
        && morphology.damping_ratio.is_finite()
        && morphology.damping_ratio >= 0.0
        && morphology.pressure_area_m2.is_finite()
        && morphology.pressure_area_m2 >= 0.0
        && morphology.observer_distance_m.is_finite()
        && morphology.observer_distance_m > 0.0
        && morphology.ambient_pressure_pa.is_finite()
        && morphology.ambient_pressure_pa >= 0.0
        && morphology.ambient_density_kg_m3.is_finite()
        && morphology.ambient_density_kg_m3 >= 0.0)
    {
        return Err("invalid_oscillator_morphology_parameters".to_owned());
    }
    let mu = morphology.valve_mass_kg.max(1e-7);
    let w1 = (morphology.stiffness_k1_n_m / mu).sqrt();
    let w2 = (morphology.stiffness_k2_n_m / mu).sqrt();
    let fundamental_hz = w1 / (2.0 * std::f64::consts::PI);
    let c1 = 2.0 * morphology.damping_ratio * w1 * mu;
    let c2 = 2.0 * morphology.damping_ratio * w2 * mu;
    let kc = morphology.coupling_stiffness_n_m;
    let modes = compute_coupled_modes(
        mu,
        morphology.stiffness_k1_n_m,
        morphology.stiffness_k2_n_m,
        kc,
        c1,
        c2,
    );
    let sound_speed =
        (morphology.gamma * morphology.gas_constant_j_kg_k * morphology.ambient_temperature_k)
            .sqrt();
    let a_eq = (morphology.aperture_area_m2 / std::f64::consts::PI).sqrt();

    if is_vacuum {
        let samples = vec![0.0; count];
        let listening = SafeListeningReceipt {
            standard: "BS.1770-5 digital ceiling (not ITU-T H.872 ear exposure)".to_owned(),
            audio_mode: mode,
            sample_rate_hz: fs,
            duration_s: count as f64 / fs as f64,
            true_peak_dbfs: -144.0,
            intersample_true_peak_dbfs: -144.0,
            rms_dbfs: -144.0,
            limiter_engaged: false,
            compliant: true,
            nonclaim: "vacuum has no acoustic propagation medium; zero radiated sound".to_owned(),
        };
        let oscillator = InterfaceOscillatorSummary {
            model_id: if drive_hz.is_some() {
                "designer.driven-reed/v1"
            } else {
                "valve.two-mass-fsi/v1"
            }
            .to_owned(),
            fundamental_flutter_hz: fundamental_hz,
            fluid_work_j: 0.0,
            structural_dissipation_j: 0.0,
            fluid_dissipation_j: 0.0,
            net_cycle_energy_j: 0.0,
            onset_pressure_pa: None,
            onset_frequency_hz: None,
            stability_verdict: "vacuum-silence".to_owned(),
            limit_cycle_amplitude_m: 0.0,
            bifurcation_type: "vacuum-no-medium".to_owned(),
            fletcher_class: coupled_opts.fletcher_class.as_str().to_owned(),
            vacuum_silence: true,
            silence_reason: Some("vacuum_no_acoustic_medium".to_owned()),
            observer_distance_m: dist,
            radiated_rms_pa: 0.0,
            estimated_spl_db: None,
        };
        let mechanical_ledger = MechanicalEnergyLedger {
            initial_energy_j: 0.0,
            final_energy_j: 0.0,
            drive_work_j: 0.0,
            viscous_dissipation_j: 0.0,
            contact_dissipation_j: 0.0,
            film_dissipation_j: 0.0,
            adhesion_work_j: 0.0,
            energy_balance_residual_j: 0.0,
        };
        let aeroacoustics = AeroacousticDecomposition {
            sound_speed_m_s: 0.0,
            retarded_delay_s: 0.0,
            helmholtz_ka: 0.0,
            classical_absorption_db_per_m: 0.0,
            monopole_rms_pa: 0.0,
            dipole_rms_pa: 0.0,
            quadrupole_scale_rms_pa: 0.0,
        };
        let wav_bytes = encode_wav_pcm16(&samples, fs);
        return Ok(ProceduralAudioBundle {
            exterior,
            oscillator,
            mechanical_ledger,
            modes,
            aeroacoustics,
            listening,
            samples,
            wav_bytes,
        });
    }

    // Two-way coupled FSI solver default (`drive_hz == None`) vs explicit opt-in legacy sine (`Some(hz)`).
    if drive_hz.is_none() {
        let rho = morphology.ambient_density_kg_m3;
        let slit_l = coupled_opts.slit_length_m.max(1.0e-4);
        let h0 = (morphology.aperture_area_m2 / slit_l).max(1.0e-6);
        let fsi_cfg = ValveFsiConfig {
            reservoir_volume_m3: morphology.reservoir_volume_m3,
            overpressure_pa: morphology.overpressure_pa,
            ambient_pressure_pa: morphology.ambient_pressure_pa,
            initial_temperature_k: morphology.ambient_temperature_k,
            ambient_temperature_k: morphology.ambient_temperature_k,
            gas_constant_j_kg_k: morphology.gas_constant_j_kg_k,
            gamma: morphology.gamma,
            isothermal_reservoir: true,
            resting_area_m2: morphology.aperture_area_m2,
            slit_length_m: slit_l,
            rest_gap_m: h0,
            pre_convergence_offset_m: (0.05 * h0).min(2.0e-5),
            channel_width_m: 0.002,
            discharge_coefficient: morphology.discharge_coefficient,
            separation_ratio: 1.2,
            valve_mass_kg: mu,
            stiffness_k1_n_m: morphology.stiffness_k1_n_m,
            stiffness_k2_n_m: morphology.stiffness_k2_n_m,
            coupling_stiffness_n_m: kc,
            cubic_nonlinearity_per_m2: 2.0e6,
            damping_ratio: morphology.damping_ratio,
            pressure_area_m2: morphology.pressure_area_m2,
            contact_penalty_k_n_m: 40.0 * morphology.stiffness_k1_n_m,
            contact_damping_ratio: 0.25,
            fletcher_class: coupled_opts.fletcher_class,
            convective_lag_factor: 1.0,
            wet_film: coupled_opts.wet_film,
            starling_tube: coupled_opts.starling_tube,
            freeze_structure: false,
            constant_upstream_pressure: coupled_opts.constant_upstream_pressure,
        };
        let span = acct.elapsed_s.max(1e-6);
        let time_scale = if span > duration_s {
            span / duration_s
        } else {
            1.0
        };
        let sim_duration = duration_s * time_scale;
        let sim_fs = ((count as f64 / sim_duration).ceil() as u32).clamp(1_000, 96_000);
        let fsi = simulate_valve_fsi(&fsi_cfg, sim_duration, sim_fs, [2.0e-6, 0.0, 1.0e-6, 0.0])?;
        let n_out = count.min(fsi.samples.len().saturating_sub(1)).max(2);
        let phys_dt = sim_duration / n_out as f64;

        let mut monopole_pa = vec![0.0_f64; n_out];
        let mut dipole_pa = vec![0.0_f64; n_out];
        let mut quadrupole_pa = vec![0.0_f64; n_out];
        let mut raw_pressure_pa = vec![0.0_f64; n_out];
        let d_exit = exterior.exit_diameter_m;
        let mut fluid_diss = 0.0_f64;

        for i in 0..n_out {
            let s = &fsi.samples[i];
            observe(i, s.x1_m, s.x2_m);
            let mach_e = (s.exit_velocity_m_s / sound_speed).max(0.0);
            quadrupole_pa[i] = 1e-2
                * rho
                * s.exit_velocity_m_s
                * s.exit_velocity_m_s
                * mach_e
                * mach_e
                * (d_exit / dist);
            fluid_diss += (0.5
                * s.mass_flow_kg_s
                * (s.volumetric_flow_m3_s / morphology.aperture_area_m2.max(1e-9)).powi(2)
                * 1e-4)
                * phys_dt;
        }
        // Emit zero callbacks for any trailing audio padding beyond sim grid if n_out < count
        for i in n_out..count {
            let last = fsi.samples.last().expect("non-empty FSI samples");
            observe(i, last.x1_m, last.x2_m);
        }

        for i in 0..n_out {
            let dq_dt = if i == 0 {
                0.0
            } else if i + 1 < n_out {
                (fsi.samples[i + 1].volumetric_flow_m3_s - fsi.samples[i - 1].volumetric_flow_m3_s)
                    / (2.0 * phys_dt)
            } else {
                (fsi.samples[i].volumetric_flow_m3_s - fsi.samples[i - 1].volumetric_flow_m3_s)
                    / phys_dt
            };
            let f_prev = if i > 0 {
                fsi.samples[i - 1].force1_n + fsi.samples[i - 1].force2_n
            } else {
                0.0
            };
            let f_curr = fsi.samples[i].force1_n + fsi.samples[i].force2_n;
            let f_next = if i + 1 < n_out {
                fsi.samples[i + 1].force1_n + fsi.samples[i + 1].force2_n
            } else {
                f_curr
            };
            let df_dt = if i == 0 {
                0.0
            } else if i + 1 < n_out {
                (f_next - f_prev) / (2.0 * phys_dt)
            } else {
                (f_curr - f_prev) / phys_dt
            };
            let p_mono = rho * dq_dt / (4.0 * std::f64::consts::PI * dist);
            let p_dip = df_dt / (4.0 * std::f64::consts::PI * sound_speed * dist);
            monopole_pa[i] = p_mono;
            dipole_pa[i] = p_dip;
            raw_pressure_pa[i] = p_mono + p_dip;
        }
        if raw_pressure_pa.len() < count {
            raw_pressure_pa.resize(count, 0.0);
        }

        let rms_of = |series: &[f64]| -> f64 {
            let peak = series.iter().map(|p| p.abs()).fold(0.0_f64, f64::max);
            if peak > 0.0 {
                peak * (series.iter().map(|p| (p / peak).powi(2)).sum::<f64>()
                    / series.len() as f64)
                    .sqrt()
            } else {
                0.0
            }
        };
        let rms_pa = rms_of(&raw_pressure_pa);
        let mono_rms = rms_of(&monopole_pa);
        let dip_rms = rms_of(&dipole_pa);
        let quad_rms = rms_of(&quadrupole_pa);
        let spl_db = if rms_pa > 0.0 {
            Some(20.0 * (rms_pa / 20.0e-6).log10())
        } else {
            None
        };

        let f_ref = modes.lower_undamped_hz.max(1.0);
        let mu_gas = morphology.dynamic_viscosity_pa_s;
        let alpha_np = (2.0 * std::f64::consts::PI.powi(2) * f_ref * f_ref)
            / (rho * sound_speed.powi(3))
            * (mu_gas * (4.0 / 3.0 + (morphology.gamma - 1.0) / 0.71));
        let aeroacoustics = AeroacousticDecomposition {
            sound_speed_m_s: sound_speed,
            retarded_delay_s: dist / sound_speed,
            helmholtz_ka: std::f64::consts::TAU * f_ref * a_eq / sound_speed,
            classical_absorption_db_per_m: alpha_np * 8.685_889_638,
            monopole_rms_pa: mono_rms,
            dipole_rms_pa: dip_rms,
            quadrupole_scale_rms_pa: quad_rms,
        };
        let oscillator = InterfaceOscillatorSummary {
            model_id: fsi.model_id,
            fundamental_flutter_hz: fundamental_hz,
            fluid_work_j: fsi.drive_work_j,
            structural_dissipation_j: fsi.viscous_dissipation_j,
            fluid_dissipation_j: fluid_diss,
            net_cycle_energy_j: fsi.drive_work_j - fsi.viscous_dissipation_j - fluid_diss,
            onset_pressure_pa: fsi.stability.onset_pressure_pa,
            onset_frequency_hz: fsi.stability.onset_frequency_hz,
            stability_verdict: fsi.stability.stability_verdict,
            limit_cycle_amplitude_m: fsi.stability.limit_cycle_amplitude_m,
            bifurcation_type: fsi.stability.bifurcation_type,
            fletcher_class: coupled_opts.fletcher_class.as_str().to_owned(),
            vacuum_silence: false,
            silence_reason: None,
            observer_distance_m: dist,
            radiated_rms_pa: rms_pa,
            estimated_spl_db: spl_db,
        };
        let mechanical_ledger = MechanicalEnergyLedger {
            initial_energy_j: fsi.initial_energy_j,
            final_energy_j: fsi.final_energy_j,
            drive_work_j: fsi.drive_work_j,
            viscous_dissipation_j: fsi.viscous_dissipation_j,
            contact_dissipation_j: fsi.contact_dissipation_j,
            film_dissipation_j: fsi.film_dissipation_j,
            adhesion_work_j: fsi.adhesion_work_j,
            energy_balance_residual_j: fsi.energy_balance_residual_j,
        };
        let mut samples = match mode {
            AudioRenderMode::PhysicalAcoustics => {
                // Soften the first ~1 ms start transient before peak-normalization so a
                // step-release click cannot squash sustained blowdown audio into sub-LSB silence.
                let ramp = (raw_pressure_pa.len() / 20)
                    .clamp(4, 64)
                    .min(raw_pressure_pa.len());
                for (k, val) in raw_pressure_pa.iter_mut().take(ramp).enumerate() {
                    let w = 0.5 * (1.0 - (std::f64::consts::PI * k as f64 / ramp as f64).cos());
                    *val *= w;
                }
                let peak = raw_pressure_pa
                    .iter()
                    .map(|v| v.abs())
                    .fold(0.0_f64, f64::max);
                if peak > 0.0 {
                    raw_pressure_pa.iter().map(|v| v / peak).collect()
                } else {
                    vec![0.0; count]
                }
            }
            AudioRenderMode::DiagnosticSonification => {
                let p0 = morphology.ambient_pressure_pa + morphology.overpressure_pa;
                let pb = morphology.ambient_pressure_pa;
                let log_span = (p0 / pb).ln().max(1e-12);
                let max_flow = acct
                    .samples
                    .iter()
                    .map(|s| s.mass_flow_kg_per_s)
                    .fold(0.0_f64, f64::max)
                    .max(1e-18);
                let mut out = vec![0.0_f64; count];
                let mut phase = 0.0_f64;
                let mut cur = 0usize;
                for (i, slot) in out.iter_mut().enumerate() {
                    let hist_t = (i as f64 / (count.saturating_sub(1).max(1)) as f64) * span;
                    let (p_res, q_mass, _u, choked) =
                        sample_history(&acct.samples, hist_t, &mut cur);
                    let norm_pitch = ((p_res / pb).max(1.0).ln() / log_span).clamp(0.0, 1.0);
                    let freq = 110.0 + 440.0 * norm_pitch;
                    let dphi = freq / fs as f64;
                    let tri = 1.0 - 4.0 * (phase - 0.5).abs();
                    let wave = if choked {
                        0.7 * tri + 0.3 * polyblep_square(phase, dphi)
                    } else {
                        tri
                    };
                    *slot = wave * (q_mass / max_flow);
                    phase = (phase + dphi).rem_euclid(1.0);
                }
                out
            }
        };
        let listening = apply_itu_t_h872_limiter(&mut samples, mode, fs);
        let wav_bytes = encode_wav_pcm16(&samples, fs);
        return Ok(ProceduralAudioBundle {
            exterior,
            oscillator,
            mechanical_ledger,
            modes,
            aeroacoustics,
            listening,
            samples,
            wav_bytes,
        });
    }

    let mut x1 = 1.5e-5_f64;
    let mut v1 = 0.0_f64;
    let mut x2 = 1.0e-5_f64;
    let mut v2 = 0.0_f64;
    let rho = morphology.ambient_density_kg_m3;
    let span = acct.elapsed_s.max(1e-6);
    let time_scale = if span > duration_s {
        span / duration_s
    } else {
        1.0
    };
    let phys_dt = dt * time_scale;

    let w_max = ((morphology.stiffness_k1_n_m.max(morphology.stiffness_k2_n_m) + 2.0 * kc) / mu)
        .sqrt()
        * (1.0 + 2.0 * morphology.damping_ratio);
    if !w_max.is_finite() {
        return Err("invalid_oscillator_morphology_parameters".to_owned());
    }
    let substeps = ((w_max * phys_dt / 0.25).ceil() as usize).clamp(1, 128);
    let phys_sub_dt = phys_dt / substeps as f64;
    if w_max * phys_sub_dt > 0.5 {
        return Err("unstable_oscillator_timestep_refused".to_owned());
    }

    let mech_energy = |xa: f64, va: f64, xb: f64, vb: f64| -> f64 {
        0.5 * mu * (va * va + vb * vb)
            + 0.5 * morphology.stiffness_k1_n_m * xa * xa
            + 0.5 * morphology.stiffness_k2_n_m * xb * xb
            + 0.5 * kc * (xa - xb) * (xa - xb)
    };
    let initial_mech_e = mech_energy(x1, v1, x2, v2);

    let drive = if let Some(hz) = drive_hz {
        if !(20.0..=500.).contains(&hz) {
            return Err("invalid reed drive frequency".into());
        }
        let force = morphology.pressure_area_m2 * morphology.overpressure_pa;
        let limit = 30e-6 * morphology.stiffness_k1_n_m;
        Some((
            std::f64::consts::TAU * hz,
            if force > limit { limit / force } else { 1. },
        ))
    } else {
        None
    };
    let mut monopole_pa = vec![0.0_f64; count];
    let mut dipole_pa = vec![0.0_f64; count];
    let mut quadrupole_pa = vec![0.0_f64; count];
    let mut raw_pressure_pa = vec![0.0_f64; count];
    let mut q_vol_series = vec![0.0_f64; count];
    let mut force_series = vec![0.0_f64; count];
    let mut fluid_work = 0.0_f64;
    let mut struct_diss = 0.0_f64;
    let mut contact_diss = 0.0_f64;
    let mut fluid_diss = 0.0_f64;
    let mut cursor = 0usize;

    let k1 = morphology.stiffness_k1_n_m;
    let k2 = morphology.stiffness_k2_n_m;
    let s_area = morphology.pressure_area_m2;
    let d_exit = exterior.exit_diameter_m;

    let rhs = |xa: f64, va: f64, xb: f64, vb: f64, dp_eff: f64| -> [f64; 6] {
        let gap = (xa.min(xb) + 4.0e-5).max(1.0e-6);
        let p2_eff = dp_eff * (xa - xb).clamp(-2.0e-4, 2.0e-4) / gap;
        let f_ext1 = dp_eff * s_area;
        let f_ext2 = (0.35 * dp_eff + 0.65 * p2_eff) * s_area;
        let a1 = (f_ext1 - k1 * xa - kc * (xa - xb) - c1 * va) / mu;
        let a2 = (f_ext2 - k2 * xb - kc * (xb - xa) - c2 * vb) / mu;
        let p_drive = f_ext1 * va + f_ext2 * vb;
        let p_visc = c1 * va * va + c2 * vb * vb;
        [va, a1, vb, a2, p_drive, p_visc]
    };

    for i in 0..count {
        let hist_t = (i as f64) * phys_dt;
        let (p_res, q_mass, u_exit) = if hist_t <= span {
            let (p, q, u, _choked) = sample_history(&acct.samples, hist_t, &mut cursor);
            (p, q, u)
        } else {
            (morphology.ambient_pressure_pa, 0.0, 0.0)
        };
        let dp_raw = (p_res - morphology.ambient_pressure_pa).max(0.0);

        let dp = if let Some((omega, gain)) = drive {
            dp_raw * gain * (1. + 0.35 * (omega * hist_t).sin())
        } else {
            dp_raw
        };
        for _ in 0..substeps {
            let s1 = rhs(x1, v1, x2, v2, dp);
            let s2 = rhs(
                x1 + 0.5 * phys_sub_dt * s1[0],
                v1 + 0.5 * phys_sub_dt * s1[1],
                x2 + 0.5 * phys_sub_dt * s1[2],
                v2 + 0.5 * phys_sub_dt * s1[3],
                dp,
            );
            let s3 = rhs(
                x1 + 0.5 * phys_sub_dt * s2[0],
                v1 + 0.5 * phys_sub_dt * s2[1],
                x2 + 0.5 * phys_sub_dt * s2[2],
                v2 + 0.5 * phys_sub_dt * s2[3],
                dp,
            );
            let s4 = rhs(
                x1 + phys_sub_dt * s3[0],
                v1 + phys_sub_dt * s3[1],
                x2 + phys_sub_dt * s3[2],
                v2 + phys_sub_dt * s3[3],
                dp,
            );
            x1 += (phys_sub_dt / 6.0) * (s1[0] + 2.0 * s2[0] + 2.0 * s3[0] + s4[0]);
            v1 += (phys_sub_dt / 6.0) * (s1[1] + 2.0 * s2[1] + 2.0 * s3[1] + s4[1]);
            x2 += (phys_sub_dt / 6.0) * (s1[2] + 2.0 * s2[2] + 2.0 * s3[2] + s4[2]);
            v2 += (phys_sub_dt / 6.0) * (s1[3] + 2.0 * s2[3] + 2.0 * s3[3] + s4[3]);
            fluid_work += (phys_sub_dt / 6.0) * (s1[4] + 2.0 * s2[4] + 2.0 * s3[4] + s4[4]);
            struct_diss += (phys_sub_dt / 6.0) * (s1[5] + 2.0 * s2[5] + 2.0 * s3[5] + s4[5]);
            if !(x1.is_finite() && v1.is_finite() && x2.is_finite() && v2.is_finite()) {
                return Err("unstable_oscillator_state_non_finite".to_owned());
            }
            if x1 < -8.0e-5 || x2 < -8.0e-5 {
                let e_before = mech_energy(x1, v1, x2, v2);
                if x1 < -8.0e-5 {
                    x1 = -8.0e-5;
                    v1 = v1.abs() * 0.3;
                }
                if x2 < -8.0e-5 {
                    x2 = -8.0e-5;
                    v2 = v2.abs() * 0.3;
                }
                let e_after = mech_energy(x1, v1, x2, v2);
                contact_diss += e_before - e_after;
            }
        }
        observe(i, x1, x2);

        let mod_factor = (1.0 + 0.55 * (x1 / 6.0e-5).clamp(-0.9, 1.5)).max(0.05);
        let q_vol = (q_mass / rho) * mod_factor;
        q_vol_series[i] = q_vol;
        // Aerodynamic axial force on the compliant restriction (Curle dipole source):
        let gap = (x1.min(x2) + 4.0e-5).max(1.0e-6);
        let p2_eff = dp * (x1 - x2).clamp(-2.0e-4, 2.0e-4) / gap;
        force_series[i] = (1.35 * dp + 0.65 * p2_eff) * s_area;

        // Lighthill jet-mixing quadrupole scaling envelope rho * u^2 * Ma^2 * (D / r).
        let mach_e = (u_exit / sound_speed).max(0.0);
        quadrupole_pa[i] = 1e-2 * rho * u_exit * u_exit * mach_e * mach_e * (d_exit / dist);

        fluid_diss +=
            (0.5 * q_mass * (q_vol / morphology.aperture_area_m2.max(1e-9)).powi(2) * 1e-4)
                * phys_dt;
    }

    // Second-order centered acoustic time derivatives for monopole and Curle dipole
    // radiation (exact zero at i = 0, centered on interior samples).
    for i in 0..count {
        let dq_dt = if i == 0 || count < 2 {
            0.0
        } else if i + 1 < count {
            (q_vol_series[i + 1] - q_vol_series[i - 1]) / (2.0 * phys_dt)
        } else {
            (q_vol_series[i] - q_vol_series[i - 1]) / phys_dt
        };
        let df_dt = if i == 0 || count < 2 {
            0.0
        } else if i + 1 < count {
            (force_series[i + 1] - force_series[i - 1]) / (2.0 * phys_dt)
        } else {
            (force_series[i] - force_series[i - 1]) / phys_dt
        };
        let p_mono = rho * dq_dt / (4.0 * std::f64::consts::PI * dist);
        let p_dip = df_dt / (4.0 * std::f64::consts::PI * sound_speed * dist);
        let p_tot = p_mono + p_dip;
        if !(p_mono.is_finite() && p_dip.is_finite() && p_tot.is_finite()) {
            return Err("unstable_oscillator_radiation_non_finite".to_owned());
        }
        monopole_pa[i] = p_mono;
        dipole_pa[i] = p_dip;
        raw_pressure_pa[i] = p_tot;
    }

    if !(fluid_work.is_finite()
        && struct_diss.is_finite()
        && contact_diss.is_finite()
        && fluid_diss.is_finite())
    {
        return Err("unstable_oscillator_energy_non_finite".to_owned());
    }

    let final_mech_e = mech_energy(x1, v1, x2, v2);
    let mechanical_ledger = MechanicalEnergyLedger {
        initial_energy_j: initial_mech_e,
        final_energy_j: final_mech_e,
        drive_work_j: fluid_work,
        viscous_dissipation_j: struct_diss,
        contact_dissipation_j: contact_diss,
        film_dissipation_j: 0.0,
        adhesion_work_j: 0.0,
        energy_balance_residual_j: (final_mech_e - initial_mech_e)
            - (fluid_work - struct_diss - contact_diss),
    };

    let rms_of = |series: &[f64]| -> f64 {
        let peak = series.iter().map(|p| p.abs()).fold(0.0_f64, f64::max);
        if peak > 0.0 {
            peak * (series.iter().map(|p| (p / peak).powi(2)).sum::<f64>() / series.len() as f64)
                .sqrt()
        } else {
            0.0
        }
    };
    let rms_pa = rms_of(&raw_pressure_pa);
    let mono_rms = rms_of(&monopole_pa);
    let dip_rms = rms_of(&dipole_pa);
    let quad_rms = rms_of(&quadrupole_pa);
    let spl_db = if rms_pa > 0.0 {
        Some(20.0 * (rms_pa / 20.0e-6).log10())
    } else {
        None
    };

    // Classical Stokes-Kirchhoff thermoviscous attenuation in the active gas medium at f_lo:
    // alpha_np = (2 * pi^2 * f^2) / (rho * c^3) * (4/3 * mu + (gamma - 1) * kappa / cp)
    // Converted to dB/m via 8.685889638.
    let f_ref = modes.lower_undamped_hz.max(1.0);
    let mu_gas = morphology.dynamic_viscosity_pa_s;
    let prandtl = 0.71_f64;
    let alpha_np = (2.0 * std::f64::consts::PI.powi(2) * f_ref * f_ref)
        / (rho * sound_speed.powi(3))
        * (mu_gas * (4.0 / 3.0 + (morphology.gamma - 1.0) / prandtl));
    let aeroacoustics = AeroacousticDecomposition {
        sound_speed_m_s: sound_speed,
        retarded_delay_s: dist / sound_speed,
        helmholtz_ka: std::f64::consts::TAU * f_ref * a_eq / sound_speed,
        classical_absorption_db_per_m: alpha_np * 8.685_889_638,
        monopole_rms_pa: mono_rms,
        dipole_rms_pa: dip_rms,
        quadrupole_scale_rms_pa: quad_rms,
    };

    let oscillator = InterfaceOscillatorSummary {
        model_id: "designer.driven-reed/v1".to_owned(),
        fundamental_flutter_hz: fundamental_hz,
        fluid_work_j: fluid_work,
        structural_dissipation_j: struct_diss,
        fluid_dissipation_j: fluid_diss,
        net_cycle_energy_j: fluid_work - struct_diss - fluid_diss,
        onset_pressure_pa: None,
        onset_frequency_hz: None,
        stability_verdict: "legacy-forced-sine".to_owned(),
        limit_cycle_amplitude_m: 0.0,
        bifurcation_type: "forced-sine".to_owned(),
        fletcher_class: "forced-sine".to_owned(),
        vacuum_silence: false,
        silence_reason: None,
        observer_distance_m: dist,
        radiated_rms_pa: rms_pa,
        estimated_spl_db: spl_db,
    };

    let mut samples = match mode {
        AudioRenderMode::PhysicalAcoustics => {
            let peak = raw_pressure_pa
                .iter()
                .map(|v| v.abs())
                .fold(0.0_f64, f64::max);
            if peak > 0.0 {
                raw_pressure_pa.iter().map(|v| v / peak).collect()
            } else {
                vec![0.0; count]
            }
        }
        AudioRenderMode::DiagnosticSonification => {
            let p0 = morphology.ambient_pressure_pa + morphology.overpressure_pa;
            let pb = morphology.ambient_pressure_pa;
            let log_span = (p0 / pb).ln().max(1e-12);
            let max_flow = acct
                .samples
                .iter()
                .map(|s| s.mass_flow_kg_per_s)
                .fold(0.0_f64, f64::max)
                .max(1e-18);
            let mut out = vec![0.0_f64; count];
            let mut phase = 0.0_f64;
            let mut cur = 0usize;
            for (i, slot) in out.iter_mut().enumerate() {
                let hist_t = (i as f64 / (count.saturating_sub(1).max(1)) as f64) * span;
                let (p_res, q_mass, _u, choked) = sample_history(&acct.samples, hist_t, &mut cur);
                let norm_pitch = ((p_res / pb).max(1.0).ln() / log_span).clamp(0.0, 1.0);
                let freq = 110.0 + 440.0 * norm_pitch;
                let dphi = freq / fs as f64;
                let tri = 1.0 - 4.0 * (phase - 0.5).abs();
                let wave = if choked {
                    0.7 * tri + 0.3 * polyblep_square(phase, dphi)
                } else {
                    tri
                };
                *slot = wave * (q_mass / max_flow);
                phase = (phase + dphi).rem_euclid(1.0);
            }
            out
        }
    };

    let listening = apply_itu_t_h872_limiter(&mut samples, mode, fs);
    let wav_bytes = encode_wav_pcm16(&samples, fs);

    Ok(ProceduralAudioBundle {
        exterior,
        oscillator,
        mechanical_ledger,
        modes,
        aeroacoustics,
        listening,
        samples,
        wav_bytes,
    })
}

/// Apply a cosine fade and enforce discrete sample peak, 4x oversampled
/// ITU-R BS.1770-5 Annex 2 intersample true peak, and whole-clip RMS caps.
pub fn apply_itu_t_h872_limiter(
    samples: &mut [f64],
    mode: AudioRenderMode,
    sample_rate_hz: u32,
) -> SafeListeningReceipt {
    let n = samples.len();
    if sample_rate_hz == 0 || !samples.iter().all(|s| s.is_finite()) {
        for s in samples.iter_mut() {
            if !s.is_finite() {
                *s = 0.0;
            }
        }
        return SafeListeningReceipt {
            standard: "BS.1770-5 digital ceiling (not ITU-T H.872 ear exposure)".to_owned(),
            audio_mode: mode,
            sample_rate_hz,
            duration_s: if sample_rate_hz > 0 {
                n as f64 / sample_rate_hz as f64
            } else {
                0.0
            },
            true_peak_dbfs: -144.0,
            intersample_true_peak_dbfs: -144.0,
            rms_dbfs: -144.0,
            limiter_engaged: true,
            compliant: false,
            nonclaim:
                "invalid non-finite sample buffer or zero sample rate refused by digital limiter"
                    .to_owned(),
        };
    }
    let fade = (n / 10).min(128);
    if fade > 0 {
        for i in 0..fade {
            let w = 0.5 * (1.0 - (std::f64::consts::PI * i as f64 / fade as f64).cos());
            samples[i] *= w;
            samples[n - 1 - i] *= w;
        }
    }
    let peak_limit = 10.0_f64.powf(SAFE_PEAK_CEILING_DBFS / 20.0);
    let rms_limit = 10.0_f64.powf(SAFE_RMS_CEILING_DBFS / 20.0);
    let mut engaged = false;
    // Pre-normalize extreme finite buffers (> 1e100) before 4x FIR/RMS measurement
    // so intermediate gains never overflow or multiply inf * 0 into NaN.
    let raw_max = samples
        .iter()
        .copied()
        .map(f64::abs)
        .fold(0.0_f64, f64::max);
    if raw_max > 1e100 {
        let g = peak_limit / raw_max;
        for s in samples.iter_mut() {
            *s *= g;
        }
        engaged = true;
    }
    let (mut peak, mut true_peak_4x) = crate::spectrum::measure_peaks_4x_linear(samples);
    // Peak-scaled RMS avoids s*s overflow for huge finite samples (> 1e154).
    let mut rms = if n > 0 && peak > 0.0 {
        (samples.iter().map(|s| (*s / peak).powi(2)).sum::<f64>() / n as f64).sqrt() * peak
    } else {
        0.0
    };
    if rms > rms_limit && rms > 0.0 {
        let g = rms_limit / rms;
        for s in samples.iter_mut() {
            *s *= g;
        }
        peak *= g;
        true_peak_4x *= g;
        rms = rms_limit;
        engaged = true;
    }
    let controlling_peak = peak.max(true_peak_4x);
    if controlling_peak > peak_limit && controlling_peak > 0.0 {
        let g = peak_limit / controlling_peak;
        for s in samples.iter_mut() {
            *s *= g;
        }
        rms *= g;
        peak *= g;
        true_peak_4x *= g;
        engaged = true;
    }
    let true_peak_dbfs = crate::spectrum::linear_to_dbfs(peak);
    let intersample_true_peak_dbfs = crate::spectrum::linear_to_dbfs(true_peak_4x);
    let rms_dbfs = crate::spectrum::linear_to_dbfs(rms);
    let nonclaim = match mode {
        AudioRenderMode::PhysicalAcoustics => {
            "procedural reduced physical acoustics (RK4 two-mass valve + monopole + Curle dipole, 4x BS.1770-5 intersample true-peak metered); not empirical human audio or calibrated ear exposure"
        }
        AudioRenderMode::DiagnosticSonification => {
            "diagnostic flow-pitch sonification with PolyBLEP antialiasing and 4x intersample true-peak metering; not physical acoustics or calibrated ear exposure"
        }
    };
    SafeListeningReceipt {
        standard: "BS.1770-5 digital ceiling (not ITU-T H.872 ear exposure)".to_owned(),
        audio_mode: mode,
        sample_rate_hz,
        duration_s: n as f64 / sample_rate_hz as f64,
        true_peak_dbfs,
        intersample_true_peak_dbfs,
        rms_dbfs,
        limiter_engaged: engaged,
        compliant: true_peak_dbfs <= SAFE_PEAK_CEILING_DBFS + 1e-6
            && intersample_true_peak_dbfs <= SAFE_PEAK_CEILING_DBFS + 1e-6
            && rms_dbfs <= SAFE_RMS_CEILING_DBFS + 1e-6,
        nonclaim: nonclaim.to_owned(),
    }
}

/// Pure-Rust deterministic 16-bit mono RIFF/WAVE encoder (zero external crates).
pub fn encode_wav_pcm16(samples: &[f64], sample_rate_hz: u32) -> Vec<u8> {
    let max_samples = (u32::MAX as usize - 44) / 2;
    let clamped_len = samples.len().min(max_samples);
    let data_bytes = u32::try_from(clamped_len * 2).unwrap_or(0);
    let riff_size = 36u32.saturating_add(data_bytes);
    let byte_rate = sample_rate_hz.saturating_mul(2);
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&riff_size.to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sample_rate_hz.to_le_bytes());
    buf.extend_from_slice(&byte_rate.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    for &s in &samples[..clamped_len] {
        let clamped = if s.is_finite() {
            s.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let q = (clamped * 32767.0).round() as i16;
        buf.extend_from_slice(&q.to_le_bytes());
    }
    buf
}

fn sample_history(samples: &[BlowdownSample], t: f64, cursor: &mut usize) -> (f64, f64, f64, bool) {
    if samples.is_empty() {
        return (101_325.0, 0.0, 0.0, false);
    }
    let mut idx = (*cursor).min(samples.len() - 1);
    while idx + 1 < samples.len() && samples[idx + 1].time_s <= t {
        idx += 1;
    }
    *cursor = idx;
    let left = &samples[idx];
    if idx + 1 < samples.len() {
        let right = &samples[idx + 1];
        let span = right.time_s - left.time_s;
        if span > 0.0 && t > left.time_s {
            let frac = ((t - left.time_s) / span).clamp(0.0, 1.0);
            let p = left.pressure_pa + frac * (right.pressure_pa - left.pressure_pa);
            let q = left.mass_flow_kg_per_s
                + frac * (right.mass_flow_kg_per_s - left.mass_flow_kg_per_s);
            let u = left.exit_speed_m_per_s
                + frac * (right.exit_speed_m_per_s - left.exit_speed_m_per_s);
            return (p, q, u, left.regime == Regime::Choked);
        }
    }
    (
        left.pressure_pa,
        left.mass_flow_kg_per_s,
        left.exit_speed_m_per_s,
        left.regime == Regime::Choked,
    )
}
