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
            && self.discharge_coefficient <= 1.0)
        {
            return Err("invalid_source_morphology_parameters".to_owned());
        }
        let r_air = 287.05;
        let cv_air = 717.625;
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
        let m0 = p0 * self.reservoir_volume_m3 / (r_air * self.ambient_temperature_k);
        let comp = Component::new(
            "n2_air_surrogate",
            Mass::new(m0).map_err(|e| e.reason().to_owned())?,
            SpecificGasConstant::new(r_air).map_err(|e| e.reason().to_owned())?,
            IsochoricHeatCapacity::new(cv_air).map_err(|e| e.reason().to_owned())?,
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
            5e-4,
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

/// Clip-integrated diagnostics and radiation summary from a forced two-mass model.
#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceOscillatorSummary {
    /// Oscillator model identifier.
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
    /// At least four displacement sign crossings and RMS above one micropascal.
    pub self_oscillation_detected: bool,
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

/// Digital sample peak and whole-clip RMS checks before PCM quantization.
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
    /// Sample peak level after limiting (dBFS). No intersample reconstruction.
    pub true_peak_dbfs: f64,
    /// Measured RMS level after limiting (dBFS).
    pub rms_dbfs: f64,
    /// True if the limiter applied gain reduction for either local ceiling.
    pub limiter_engaged: bool,
    /// True when `true_peak_dbfs <= -1.0` and `rms_dbfs <= -18.0`.
    pub compliant: bool,
    /// Explicit acoustic nonclaim.
    pub nonclaim: String,
}

/// Complete physical + acoustic synthesis bundle.
#[derive(Debug, Clone)]
pub struct ProceduralAudioBundle {
    /// Reduced exterior starting-jet/puff summary.
    pub exterior: ReducedExteriorPlume,
    /// Two-mass valve oscillator + monopole radiation summary.
    pub oscillator: InterfaceOscillatorSummary,
    /// Local digital level checks.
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
/// `SourceMorphology`.
pub fn synthesize_procedural_audio(
    morphology: &SourceMorphology,
    mode: AudioRenderMode,
    sample_rate_hz: u32,
) -> Result<ProceduralAudioBundle, String> {
    synthesize_traced(morphology, mode, sample_rate_hz, None, |_, _, _| {})
}

/// Observe the two displacements in metres after each audio sample's mechanical
/// substeps. A supplied frequency applies the Designer's explicit sinusoidal
/// drive and 30 micrometre static deflection cap to the acoustic path only.
/// The sample index is zero-based. Vacuum emits no motion callbacks.
pub fn synthesize_traced(
    morphology: &SourceMorphology,
    mode: AudioRenderMode,
    sample_rate_hz: u32,
    drive_hz: Option<f64>,
    mut observe: impl FnMut(usize, f64, f64),
) -> Result<ProceduralAudioBundle, String> {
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

    if is_vacuum {
        let samples = vec![0.0; count];
        let listening = SafeListeningReceipt {
            standard: "ITU-T H.872".to_owned(),
            audio_mode: mode,
            sample_rate_hz: fs,
            duration_s: count as f64 / fs as f64,
            true_peak_dbfs: -144.0,
            rms_dbfs: -144.0,
            limiter_engaged: false,
            compliant: true,
            nonclaim: "vacuum has no acoustic propagation medium; zero radiated sound".to_owned(),
        };
        let oscillator = InterfaceOscillatorSummary {
            model_id: "fletcher-ishizaka-flanagan.two-mass/v1".to_owned(),
            fundamental_flutter_hz: fundamental_hz,
            fluid_work_j: 0.0,
            structural_dissipation_j: 0.0,
            fluid_dissipation_j: 0.0,
            net_cycle_energy_j: 0.0,
            self_oscillation_detected: false,
            vacuum_silence: true,
            silence_reason: Some("vacuum_no_acoustic_medium".to_owned()),
            observer_distance_m: dist,
            radiated_rms_pa: 0.0,
            estimated_spl_db: None,
        };
        let wav_bytes = encode_wav_pcm16(&samples, fs);
        return Ok(ProceduralAudioBundle {
            exterior,
            oscillator,
            listening,
            samples,
            wav_bytes,
        });
    }

    let mut x1 = 1.5e-5_f64;
    let mut v1 = 0.0_f64;
    let mut x2 = 1.0e-5_f64;
    let mut v2 = 0.0_f64;
    let c1 = 2.0 * morphology.damping_ratio * w1 * mu;
    let c2 = 2.0 * morphology.damping_ratio * w2 * mu;
    let kc = morphology.coupling_stiffness_n_m;
    let rho = morphology.ambient_density_kg_m3;
    let span = acct.elapsed_s.max(1e-6);

    let w_max = ((morphology.stiffness_k1_n_m.max(morphology.stiffness_k2_n_m) + 2.0 * kc) / mu)
        .sqrt()
        * (1.0 + 2.0 * morphology.damping_ratio);
    if !w_max.is_finite() {
        return Err("invalid_oscillator_morphology_parameters".to_owned());
    }
    let substeps = ((w_max * dt / 0.25).ceil() as usize).clamp(1, 64);
    let sub_dt = dt / substeps as f64;
    if w_max * sub_dt > 0.5 {
        return Err("unstable_oscillator_timestep_refused".to_owned());
    }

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
    let mut raw_pressure_pa = vec![0.0_f64; count];
    let mut prev_q_vol = 0.0_f64;
    let mut fluid_work = 0.0_f64;
    let mut struct_diss = 0.0_f64;
    let mut fluid_diss = 0.0_f64;
    let mut zero_crossings = 0usize;
    let mut prev_x1 = x1;
    let mut cursor = 0usize;
    let time_scale = if span > duration_s {
        span / duration_s
    } else {
        1.0
    };

    for (i, slot) in raw_pressure_pa.iter_mut().enumerate() {
        let hist_t = (i as f64) * dt * time_scale;
        let (p_res, q_mass) = if hist_t <= span {
            let (p, q, _u_exit, _choked) = sample_history(&acct.samples, hist_t, &mut cursor);
            (p, q)
        } else {
            (morphology.ambient_pressure_pa, 0.0)
        };
        let dp = (p_res - morphology.ambient_pressure_pa).max(0.0);

        let dp = if let Some((omega, gain)) = drive {
            dp * gain * (1. + 0.35 * (omega * i as f64 * dt).sin())
        } else {
            dp
        };
        for _ in 0..substeps {
            let gap = (x1.min(x2) + 4.0e-5).max(1.0e-6);
            let p2_eff = dp * (x1 - x2).clamp(-2.0e-4, 2.0e-4) / gap;
            let f1 = dp * morphology.pressure_area_m2
                - morphology.stiffness_k1_n_m * x1
                - kc * (x1 - x2)
                - c1 * v1;
            let f2 = (0.35 * dp + 0.65 * p2_eff) * morphology.pressure_area_m2
                - morphology.stiffness_k2_n_m * x2
                - kc * (x2 - x1)
                - c2 * v2;

            v1 += (f1 / mu) * sub_dt;
            v2 += (f2 / mu) * sub_dt;
            x1 += v1 * sub_dt;
            x2 += v2 * sub_dt;
            if !(x1.is_finite() && v1.is_finite() && x2.is_finite() && v2.is_finite()) {
                return Err("unstable_oscillator_state_non_finite".to_owned());
            }
            if x1 < -8.0e-5 {
                x1 = -8.0e-5;
                v1 = v1.abs() * 0.3;
            }
            if x2 < -8.0e-5 {
                x2 = -8.0e-5;
                v2 = v2.abs() * 0.3;
            }
            fluid_work += (dp * morphology.pressure_area_m2 * v1
                + (0.35 * dp + 0.65 * p2_eff) * morphology.pressure_area_m2 * v2)
                * sub_dt;
            struct_diss += (c1 * v1 * v1 + c2 * v2 * v2) * sub_dt;
        }
        if (prev_x1 <= 0.0 && x1 > 0.0) || (prev_x1 >= 0.0 && x1 < 0.0) {
            zero_crossings += 1;
        }
        prev_x1 = x1;
        observe(i, x1, x2);

        let mod_factor = (1.0 + 0.55 * (x1 / 6.0e-5).clamp(-0.9, 1.5)).max(0.05);
        let q_vol = (q_mass / rho) * mod_factor;
        let phys_dt = dt * time_scale;
        let dq_dt = if i == 0 {
            0.0
        } else {
            (q_vol - prev_q_vol) / phys_dt
        };
        prev_q_vol = q_vol;

        let p_rad = rho * dq_dt / (4.0 * std::f64::consts::PI * dist);
        if !p_rad.is_finite() {
            return Err("unstable_oscillator_radiation_non_finite".to_owned());
        }
        *slot = p_rad;

        fluid_diss +=
            (0.5 * q_mass * (q_vol / morphology.aperture_area_m2.max(1e-9)).powi(2) * 1e-4) * dt;
    }

    if !(fluid_work.is_finite() && struct_diss.is_finite() && fluid_diss.is_finite()) {
        return Err("unstable_oscillator_energy_non_finite".to_owned());
    }

    let peak_pa = raw_pressure_pa
        .iter()
        .map(|p| p.abs())
        .fold(0.0_f64, f64::max);
    let rms_pa = if peak_pa > 0.0 {
        peak_pa
            * (raw_pressure_pa
                .iter()
                .map(|p| {
                    let s = p / peak_pa;
                    s * s
                })
                .sum::<f64>()
                / count as f64)
                .sqrt()
    } else {
        0.0
    };
    let spl_db = if rms_pa > 0.0 {
        Some(20.0 * (rms_pa / 20.0e-6).log10())
    } else {
        None
    };

    let oscillator = InterfaceOscillatorSummary {
        model_id: if drive.is_some() {
            "designer.driven-reed/v1"
        } else {
            "fletcher-ishizaka-flanagan.two-mass/v1"
        }
        .to_owned(),
        fundamental_flutter_hz: fundamental_hz,
        fluid_work_j: fluid_work,
        structural_dissipation_j: struct_diss,
        fluid_dissipation_j: fluid_diss,
        net_cycle_energy_j: fluid_work - struct_diss - fluid_diss,
        self_oscillation_detected: drive.is_none() && zero_crossings >= 4 && rms_pa > 1e-6,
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
        listening,
        samples,
        wav_bytes,
    })
}

/// Apply a cosine fade and local sample peak and RMS caps.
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
            standard: "ITU-T H.872".to_owned(),
            audio_mode: mode,
            sample_rate_hz,
            duration_s: if sample_rate_hz > 0 {
                n as f64 / sample_rate_hz as f64
            } else {
                0.0
            },
            true_peak_dbfs: -144.0,
            rms_dbfs: -144.0,
            limiter_engaged: true,
            compliant: false,
            nonclaim: "invalid non-finite sample buffer or zero sample rate refused by ITU-T H.872 limiter".to_owned(),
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
    let mut peak = samples.iter().map(|s| s.abs()).fold(0.0_f64, f64::max);
    // Peak-scaled RMS avoids s*s overflow for huge finite samples (> 1e154).
    let mut rms = if n > 0 && peak > 0.0 {
        (samples.iter().map(|s| (*s / peak).powi(2)).sum::<f64>() / n as f64).sqrt() * peak
    } else {
        0.0
    };
    let mut engaged = false;
    if rms > rms_limit && rms > 0.0 {
        let g = rms_limit / rms;
        for s in samples.iter_mut() {
            *s *= g;
        }
        peak *= g;
        rms = rms_limit;
        engaged = true;
    }
    if peak > peak_limit && peak > 0.0 {
        let g = peak_limit / peak;
        for s in samples.iter_mut() {
            *s *= g;
        }
        rms *= g;
        peak = peak_limit;
        engaged = true;
    }
    let true_peak_dbfs = if peak > 0.0 {
        20.0 * peak.log10()
    } else {
        -144.0
    };
    let rms_dbfs = if rms > 0.0 {
        20.0 * rms.log10()
    } else {
        -144.0
    };
    let nonclaim = match mode {
        AudioRenderMode::PhysicalAcoustics => {
            "procedural reduced physical acoustics (two-mass valve + monopole); not empirical human audio"
        }
        AudioRenderMode::DiagnosticSonification => {
            "diagnostic flow-pitch sonification with PolyBLEP antialiasing; not physical acoustics"
        }
    };
    SafeListeningReceipt {
        standard: "ITU-T H.872".to_owned(),
        audio_mode: mode,
        sample_rate_hz,
        duration_s: n as f64 / sample_rate_hz as f64,
        true_peak_dbfs,
        rms_dbfs,
        limiter_engaged: engaged,
        compliant: true_peak_dbfs <= SAFE_PEAK_CEILING_DBFS + 1e-6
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
