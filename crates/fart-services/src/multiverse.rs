//! Multiverse and fundamental-constants service (`fart universe`) plus the
//! real-physics soundboard synthesizer (`soundboard_bundle_json`).
//!
//! Defaults to exact CODATA 2018/2022 SI Earth Sea Level (`earth-standard`) while
//! supporting arbitrary fundamental constant overrides (`c`, `k_B`, `h`, `G`, `N_A`),
//! planetary / cryogenic / CERN UHV / slow-light universes, and transparent physics-backed
//! soundboard synthesis with zero fabricated claims.

use fart_core::acoustics::{AcousticPreset, AudioRenderMode, DEFAULT_SAMPLE_RATE_HZ};
use fart_core::multiverse::{
    UniverseConstants, UniverseEvaluation, UniverseSpec, builtin_universes, evaluate_universe,
    find_universe,
};
use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::go_compat::base64_encode;
use crate::profiles::sanitize_token;
use crate::quick::{QuickRunRequest, run_quick};

/// Schema identifier for `fart universe list`.
pub const UNIVERSE_LIST_SCHEMA: &str = "fart.universe-list/v1";
/// Schema identifier for `fart universe eval`.
pub const UNIVERSE_EVAL_SCHEMA: &str = "fart.universe-eval/v1";
/// Schema identifier for `fart universe compare`.
pub const UNIVERSE_COMPARE_SCHEMA: &str = "fart.universe-compare/v1";
/// Schema identifier for the real-physics soundboard bundle.
pub const SOUNDBOARD_BUNDLE_SCHEMA: &str = "fart.soundboard-bundle/v1";
/// Schema identifier for the 5-world planetary acoustic voice comparison bundle.
pub const WORLD_VOICES_SCHEMA: &str = "fart.world-voices/v1";

/// Optional fundamental constant and environment overrides on top of a base universe preset.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct UniverseOverrides {
    /// Override speed of light `c` (m/s).
    pub speed_of_light_m_s: Option<f64>,
    /// Override Boltzmann constant `k_B` (J/K).
    pub boltzmann_j_k: Option<f64>,
    /// Override Planck constant `h` (J*s).
    pub planck_j_s: Option<f64>,
    /// Override gravitational constant `G` (m^3/(kg*s^2)).
    pub gravitational_const_m3_kg_s2: Option<f64>,
    /// Override Avogadro constant `N_A` (mol^-1).
    pub avogadro_per_mol: Option<f64>,
    /// Override ambient pressure (Pa).
    pub ambient_pressure_pa: Option<f64>,
    /// Override ambient temperature (K).
    pub ambient_temperature_k: Option<f64>,
    /// Override molar mass (kg/mol).
    pub molar_mass_kg_mol: Option<f64>,
    /// Override heat-capacity ratio `gamma`.
    pub gamma: Option<f64>,
    /// Override local gravity `g` (m/s^2).
    pub gravity_m_s2: Option<f64>,
    /// Override kinetic molecular diameter `d` (m).
    pub molecular_diameter_m: Option<f64>,
}

impl UniverseOverrides {
    /// True if any constant or ambient override is set.
    pub fn any_set(&self) -> bool {
        self.speed_of_light_m_s.is_some()
            || self.boltzmann_j_k.is_some()
            || self.planck_j_s.is_some()
            || self.gravitational_const_m3_kg_s2.is_some()
            || self.avogadro_per_mol.is_some()
            || self.ambient_pressure_pa.is_some()
            || self.ambient_temperature_k.is_some()
            || self.molar_mass_kg_mol.is_some()
            || self.gamma.is_some()
            || self.gravity_m_s2.is_some()
            || self.molecular_diameter_m.is_some()
    }

    /// Apply overrides to a cloned `UniverseSpec`, tagging custom universes honestly.
    pub fn apply_to(&self, base: &UniverseSpec) -> UniverseSpec {
        let mut spec = base.clone();
        if let Some(v) = self.speed_of_light_m_s {
            spec.constants.speed_of_light_m_s = v;
        }
        if let Some(v) = self.boltzmann_j_k {
            spec.constants.boltzmann_j_k = v;
        }
        if let Some(v) = self.planck_j_s {
            spec.constants.planck_j_s = v;
        }
        if let Some(v) = self.gravitational_const_m3_kg_s2 {
            spec.constants.gravitational_const_m3_kg_s2 = v;
        }
        if let Some(v) = self.avogadro_per_mol {
            spec.constants.avogadro_per_mol = v;
        }
        if let Some(v) = self.ambient_pressure_pa {
            spec.ambient_pressure_pa = v;
        }
        if let Some(v) = self.ambient_temperature_k {
            spec.ambient_temperature_k = v;
        }
        if let Some(v) = self.molar_mass_kg_mol {
            spec.molar_mass_kg_mol = v;
        }
        if let Some(v) = self.gamma {
            spec.gamma = v;
        }
        if let Some(v) = self.gravity_m_s2 {
            spec.gravity_m_s2 = v;
        }
        if let Some(v) = self.molecular_diameter_m {
            spec.molecular_diameter_m = v;
        }
        if self.any_set() {
            spec.classification = "multiverse-custom".to_owned();
            spec.display_name = format!("{} (Custom Constants)", base.display_name);
            spec.nonclaim = "Custom fundamental-constant / ambient continuum probe; validity gates apply strictly and no empirical calibration is claimed.".to_owned();
            if self.molar_mass_kg_mol.is_some() || self.gamma.is_some() {
                spec.gas_label = format!(
                    "Custom ideal gas (gamma = {:.3}, M = {:.5} kg/mol)",
                    spec.gamma, spec.molar_mass_kg_mol
                );
            }
        }
        spec
    }
}

/// Number of curated built-in universes.
pub fn builtin_universe_count() -> usize {
    builtin_universes().len()
}

/// Format a concise one-line TUI summary for built-in universe `index`.
pub fn universe_overlay_line(
    index: usize,
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
) -> Option<String> {
    let list = builtin_universes();
    let u = list.get(index)?;
    let ev = evaluate_universe(
        u,
        volume_ml.clamp(1.0, 10_000.0),
        area_mm2.clamp(0.05, 100.0),
        cd.clamp(0.1, 1.0),
        overpressure_pa.clamp(10.0, 500_000.0),
    )
    .ok()?;
    Some(format!(
        "{} [{} | {} | continuum={}] a={:.1} m/s  l_P={:.2e} m  beta={:.2e}",
        u.id,
        ev.knudsen_regime.as_str(),
        ev.relativistic_regime.as_str(),
        ev.continuum_solver_valid,
        ev.classical_sound_speed_m_s,
        ev.planck.planck_length_m,
        ev.relativistic_beta
    ))
}

fn constants_json(c: &UniverseConstants) -> Value {
    json!({
        "speed_of_light_m_s": c.speed_of_light_m_s,
        "boltzmann_j_k": c.boltzmann_j_k,
        "planck_j_s": c.planck_j_s,
        "gravitational_const_m3_kg_s2": c.gravitational_const_m3_kg_s2,
        "avogadro_per_mol": c.avogadro_per_mol
    })
}

fn spec_json(s: &UniverseSpec) -> Value {
    json!({
        "id": s.id,
        "display_name": s.display_name,
        "classification": s.classification,
        "constants": constants_json(&s.constants),
        "ambient_pressure_pa": s.ambient_pressure_pa,
        "ambient_temperature_k": s.ambient_temperature_k,
        "molar_mass_kg_mol": s.molar_mass_kg_mol,
        "gamma": s.gamma,
        "gravity_m_s2": s.gravity_m_s2,
        "molecular_diameter_m": s.molecular_diameter_m,
        "gas_label": s.gas_label,
        "nonclaim": s.nonclaim
    })
}

fn eval_to_value(ev: &UniverseEvaluation) -> Result<Value, String> {
    let bd = ev.blowdown.as_ref().map(|b| {
        json!({
            "t99_s": b.t99_s,
            "elapsed_s": b.elapsed_s,
            "emitted_mass_kg": b.emitted_mass_kg,
            "recoil_impulse_n_s": b.recoil_impulse_n_s,
            "initial_mass_flow_kg_s": b.initial_mass_flow_kg_s,
            "initial_jet_speed_m_s": b.initial_jet_speed_m_s,
            "initial_mach": b.initial_mach,
            "helmholtz_hz": b.helmholtz_hz,
            "initially_choked": b.initially_choked,
            "mass_residual_kg": b.mass_residual_kg
        })
    });
    let mut obj = Map::new();
    obj.insert("schema".into(), json!(UNIVERSE_EVAL_SCHEMA));
    obj.insert("universe".into(), spec_json(&ev.universe));
    obj.insert(
        "bench_inputs".into(),
        json!({
            "volume_ml": ev.bench_inputs[0],
            "area_mm2": ev.bench_inputs[1],
            "cd": ev.bench_inputs[2],
            "overpressure_pa": ev.bench_inputs[3]
        }),
    );
    obj.insert(
        "planck_scales".into(),
        json!({
            "planck_length_m": ev.planck.planck_length_m,
            "planck_time_s": ev.planck.planck_time_s,
            "planck_mass_kg": ev.planck.planck_mass_kg,
            "planck_temperature_k": ev.planck.planck_temperature_k
        }),
    );
    obj.insert(
        "derived_thermodynamics".into(),
        json!({
            "universal_gas_constant_j_mol_k": ev.universal_gas_constant_j_mol_k,
            "specific_gas_constant_j_kg_k": ev.specific_gas_constant_j_kg_k,
            "classical_sound_speed_m_s": ev.classical_sound_speed_m_s,
            "relativistic_sound_ceiling_m_s": ev.relativistic_sound_ceiling_m_s,
            "ambient_density_kg_m3": ev.ambient_density_kg_m3,
            "thermal_de_broglie_m": ev.thermal_de_broglie_m,
            "quantum_degeneracy": ev.quantum_degeneracy,
            "mean_free_path_m": ev.mean_free_path_m,
            "dynamic_viscosity_pa_s": ev.dynamic_viscosity_pa_s,
            "orifice_diameter_m": ev.orifice_diameter_m
        }),
    );
    obj.insert(
        "dimensionless_groups".into(),
        json!({
            "knudsen_number": ev.knudsen_number,
            "knudsen_regime": ev.knudsen_regime.as_str(),
            "relativistic_beta": ev.relativistic_beta,
            "lorentz_gamma": ev.lorentz_gamma,
            "relativistic_regime": ev.relativistic_regime.as_str(),
            "reynolds_number": ev.reynolds_number,
            "froude_number": ev.froude_number,
            "strouhal_number": ev.strouhal_number
        }),
    );
    obj.insert(
        "validity".into(),
        json!({
            "acoustic_medium_valid": ev.acoustic_medium_valid,
            "continuum_solver_valid": ev.continuum_solver_valid,
            "notes": ev.validity_notes
        }),
    );
    obj.insert("blowdown".into(), bd.unwrap_or(Value::Null));
    let canon = to_canonical_json(&Value::Object(obj.clone()))
        .map_err(|e| format!("canonicalize universe report failed: {e}"))?;
    obj.insert("record_sha256".into(), json!(sha256_hex(canon.as_bytes())));
    Ok(Value::Object(obj))
}

/// List all 8 curated universe presets (defaulting to `earth-standard` CODATA SI).
pub fn universe_list_json() -> String {
    let presets = builtin_universes();
    let entries: Vec<Value> = presets
        .iter()
        .map(|s| {
            let p = s.constants.planck_scales();
            json!({
                "id": s.id,
                "display_name": s.display_name,
                "classification": s.classification,
                "ambient_pressure_pa": s.ambient_pressure_pa,
                "ambient_temperature_k": s.ambient_temperature_k,
                "classical_sound_speed_m_s": s.classical_sound_speed_m_s(),
                "constants": constants_json(&s.constants),
                "planck_length_m": p.planck_length_m,
                "gas_label": s.gas_label
            })
        })
        .collect();
    json!({
        "schema": UNIVERSE_LIST_SCHEMA,
        "default_universe": "earth-standard",
        "count": entries.len(),
        "universes": entries
    })
    .to_string()
}

/// Evaluate one curated or custom-constant universe in JSON.
pub fn universe_eval_json(
    preset_id: &str,
    overrides: &UniverseOverrides,
    bench: [f64; 4],
) -> Result<String, String> {
    let base = find_universe(preset_id).ok_or_else(|| {
        format!(
            "unknown universe preset '{}'; run `fart universe list`",
            sanitize_token(preset_id)
        )
    })?;
    let spec = overrides.apply_to(&base);
    let ev = evaluate_universe(&spec, bench[0], bench[1], bench[2], bench[3])?;
    Ok(eval_to_value(&ev)?.to_string())
}

/// Compare two universes side-by-side with exact dimensionless & scale ratios.
pub fn universe_compare_json(id_a: &str, id_b: &str, bench: [f64; 4]) -> Result<String, String> {
    let a_spec = find_universe(id_a).ok_or_else(|| {
        format!(
            "unknown universe preset '{}'; run `fart universe list`",
            sanitize_token(id_a)
        )
    })?;
    let b_spec = find_universe(id_b).ok_or_else(|| {
        format!(
            "unknown universe preset '{}'; run `fart universe list`",
            sanitize_token(id_b)
        )
    })?;
    let ev_a = evaluate_universe(&a_spec, bench[0], bench[1], bench[2], bench[3])?;
    let ev_b = evaluate_universe(&b_spec, bench[0], bench[1], bench[2], bench[3])?;

    let ratio = |num: f64, den: f64| -> Value {
        if den.abs() > 0.0 && (num / den).is_finite() {
            json!(num / den)
        } else {
            Value::Null
        }
    };
    let t99_ratio = match (
        ev_a.blowdown.as_ref().and_then(|x| x.t99_s),
        ev_b.blowdown.as_ref().and_then(|x| x.t99_s),
    ) {
        (Some(ta), Some(tb)) if ta > 0.0 => json!(tb / ta),
        _ => Value::Null,
    };

    Ok(json!({
        "schema": UNIVERSE_COMPARE_SCHEMA,
        "a": eval_to_value(&ev_a)?,
        "b": eval_to_value(&ev_b)?,
        "ratios_b_over_a": {
            "sound_speed": ratio(ev_b.classical_sound_speed_m_s, ev_a.classical_sound_speed_m_s),
            "universal_gas_constant": ratio(ev_b.universal_gas_constant_j_mol_k, ev_a.universal_gas_constant_j_mol_k),
            "planck_length": ratio(ev_b.planck.planck_length_m, ev_a.planck.planck_length_m),
            "reynolds": ratio(ev_b.reynolds_number, ev_a.reynolds_number),
            "t99": t99_ratio
        }
    })
    .to_string())
}

/// Compute `bins` normalized peak-amplitude envelope bars in `[0.0, 1.0]` directly from PCM16 bytes.
fn pcm16_waveform_peaks(pcm_bytes: &[u8], bins: usize) -> Vec<f64> {
    let total_samples = pcm_bytes.len() / 2;
    if total_samples == 0 || bins == 0 {
        return vec![0.0; bins];
    }
    let mut out = Vec::with_capacity(bins);
    for b in 0..bins {
        let lo = b * total_samples / bins;
        let hi = ((b + 1) * total_samples / bins)
            .max(lo + 1)
            .min(total_samples);
        let mut peak = 0.0_f64;
        for s in lo..hi {
            let idx = s * 2;
            let raw = i16::from_le_bytes([pcm_bytes[idx], pcm_bytes[idx + 1]]);
            let mag = (raw as f64 / 32_768.0).abs();
            if mag > peak {
                peak = mag;
            }
        }
        out.push((peak * 10_000.0).round() / 10_000.0);
    }
    out
}

/// Synthesize all 6 real-physics soundboard presets (`48 kHz` PCM16)
/// with a short bench caption (Humor on) and a scientific label (Humor off),
/// ready for desktop packaging or CLI inspection.
pub fn soundboard_bundle_json() -> Result<String, String> {
    struct EntryMeta {
        preset: AcousticPreset,
        id: &'static str,
        fun_title: &'static str,
        science_title: &'static str,
        character_style: &'static str,
        fun_caption: &'static str,
        science_caption: &'static str,
    }
    let items = [
        EntryMeta {
            preset: AcousticPreset::Squeaker,
            id: "squeaker",
            fun_title: "40 mL Squeaker",
            science_title: "High-Stiffness Micro-Aperture",
            character_style: "cheek-balloon",
            fun_caption: "40 mL, stiff aperture. The high mode is the whole event.",
            science_caption: "40 mL cavity, 0.45 mm^2 aperture, k1 = 168 N/m high-frequency modal peak.",
        },
        EntryMeta {
            preset: AcousticPreset::Whoopee,
            id: "whoopee",
            fun_title: "Soft Membrane",
            science_title: "Low-Stiffness Wide Membrane",
            character_style: "whoopee-cushion",
            fun_caption: "260 mL, soft membrane. Low flutter, long envelope.",
            science_caption: "260 mL cavity, 2.20 mm^2 aperture, k1 = 34 N/m low-frequency flutter.",
        },
        EntryMeta {
            preset: AcousticPreset::Trombone,
            id: "trombone",
            fun_title: "Falling Pitch",
            science_title: "High-Overpressure Pitch Sweep",
            character_style: "brass-cheek",
            fun_caption: "2600 Pa drops quickly. Pitch follows the pressure, not a slide.",
            science_caption: "200 mL cavity, 2600 Pa initial gauge pressure, fast isothermal pressure decay.",
        },
        EntryMeta {
            preset: AcousticPreset::BubbleTuba,
            id: "bubble-tuba",
            fun_title: "Heavy Valve",
            science_title: "Heavy-Mass Damped Oscillator",
            character_style: "bubble-cloud",
            fun_caption: "0.32 g valve, heavily damped. The rumble is the mass.",
            science_caption: "220 mL cavity, 0.32 g valve mass, zeta = 0.085 heavily damped rumble.",
        },
        EntryMeta {
            preset: AcousticPreset::RocketPfft,
            id: "rocket-pfft",
            fun_title: "Recoil Check",
            science_title: "High-Pressure Recoil Impulse",
            character_style: "astro-butt",
            fun_caption: "3800 Pa. The recoil is real. The room is not a launch pad.",
            science_caption: "120 mL cavity, 3800 Pa overpressure, elevated jet momentum and recoil impulse.",
        },
        EntryMeta {
            preset: AcousticPreset::StealthPoot,
            id: "stealth-poot",
            fun_title: "Quiet Release",
            science_title: "Low-Pressure Subsonic Whisper",
            character_style: "ninja-puff",
            fun_caption: "380 Pa. Below the level that turns a head.",
            science_caption: "65 mL cavity, 380 Pa gentle subsonic release, minimal acoustic radiation.",
        },
    ];

    let mut out_presets = Vec::with_capacity(items.len());
    for item in &items {
        let req = QuickRunRequest {
            preset: item.preset,
            audio_mode: AudioRenderMode::PhysicalAcoustics,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            observer_distance_m: 1.0,
            vacuum: false,
            no_joke: false,
            ..QuickRunRequest::default()
        };
        let rep = run_quick(&req)?;
        let pcm_bytes = if rep.wav_bytes.len() > 44 {
            &rep.wav_bytes[44..]
        } else {
            &[][..]
        };
        let sample_count = pcm_bytes.len() / 2;
        out_presets.push(json!({
            "id": item.id,
            "fun_title": item.fun_title,
            "science_title": item.science_title,
            "character_style": item.character_style,
            "fun_caption": item.fun_caption,
            "science_caption": item.science_caption,
            "volume_ml": rep.morphology.reservoir_volume_m3 * 1e6,
            "area_mm2": rep.morphology.aperture_area_m2 * 1e6,
            "overpressure_pa": rep.morphology.overpressure_pa,
            "stiffness_k1_n_m": rep.morphology.stiffness_k1_n_m,
            "valve_mass_mg": rep.morphology.valve_mass_kg * 1e6,
            "fundamental_hz": rep.oscillator.fundamental_flutter_hz,
            "elapsed_s": rep.accurate_elapsed_s,
            "jet_kinetic_energy_j": rep.exterior.jet_kinetic_energy_j,
            "true_peak_dbfs": rep.listening.true_peak_dbfs,
            "intersample_true_peak_dbfs": rep.listening.intersample_true_peak_dbfs,
            "sample_rate_hz": rep.listening.sample_rate_hz,
            "samples": sample_count,
            "waveform_peaks": pcm16_waveform_peaks(pcm_bytes, 64),
            "pcm_base64": base64_encode(pcm_bytes),
            "parameter_overrides": rep.preset_patch.parameter_overrides,
            "record_sha256": rep.physics_audio_digest
        }));
    }

    Ok(json!({
        "schema": SOUNDBOARD_BUNDLE_SCHEMA,
        "count": out_presets.len(),
        "physics_note": "Every soundboard clip is synthesized offline by the coupled Rust two-mass valve oscillator and monopole radiator with safety peak/RMS limiting — zero pre-recorded audio.",
        "presets": out_presets
    })
    .to_string())
}

/// Synthesize the same reference 100 mL / 930 Pa chamber across 5 planetary ambient conditions
/// (Earth sea level, Mt. Everest 8849 m, Mars Jezero 610 Pa, Titan dense 94 K, and Moon vacuum =
/// exact digital silence) through the coupled Rust two-mass oscillator and monopole radiator.
pub fn world_voices_bundle_json() -> Result<String, String> {
    use fart_core::acoustics::{SourceMorphology, synthesize_procedural_audio};

    struct WorldVoiceSpec {
        id: &'static str,
        fun_title: &'static str,
        science_title: &'static str,
        ambient_pa: f64,
        ambient_k: f64,
        ambient_rho: f64,
        gas_r: f64,
        gamma: f64,
        viscosity_pa_s: f64,
        overpressure_pa: f64,
        character_style: &'static str,
        fun_caption: &'static str,
        science_caption: &'static str,
    }

    let specs = [
        WorldVoiceSpec {
            id: "earth-sea-level",
            fun_title: "Earth Bench",
            science_title: "Earth ISA Air (101.3 kPa, 293 K)",
            ambient_pa: 101_325.0,
            ambient_k: 293.15,
            ambient_rho: 1.204,
            gas_r: 287.05,
            gamma: 1.40,
            viscosity_pa_s: 1.81e-5,
            overpressure_pa: 930.0,
            character_style: "cheek-balloon",
            fun_caption: "101.3 kPa, 293 K. The reference clip for dry air.",
            science_caption: "101.3 kPa, 293.15 K, dry air (R=287.05, gamma=1.40, rho=1.204 kg/m^3); subsonic monopole radiator.",
        },
        WorldVoiceSpec {
            id: "everest-8849m",
            fun_title: "Everest Bench",
            science_title: "Everest 8849 m Air (31.4 kPa, 231 K)",
            ambient_pa: 31_400.0,
            ambient_k: 230.6,
            ambient_rho: 0.475,
            gas_r: 287.05,
            gamma: 1.40,
            viscosity_pa_s: 1.50e-5,
            overpressure_pa: 930.0,
            character_style: "whoopee-cushion",
            fun_caption: "31.4 kPa. Faster jet, longer discharge, less acoustic mass.",
            science_caption: "31.4 kPa, 230.6 K, dry air (R=287.05, gamma=1.40, rho=0.475 kg/m^3); lower sound speed & mass flux.",
        },
        WorldVoiceSpec {
            id: "mars-jezero",
            fun_title: "Mars Choke",
            science_title: "Mars CO2 (610 Pa, 210 K)",
            ambient_pa: 610.0,
            ambient_k: 210.0,
            ambient_rho: 0.0154,
            gas_r: 188.92,
            gamma: 1.289,
            viscosity_pa_s: 1.07e-5,
            overpressure_pa: 930.0,
            character_style: "astro-butt",
            fun_caption: "610 Pa of CO2. The throat is choked. c = 226 m/s.",
            science_caption: "610 Pa choked CO2 (R=188.92, gamma=1.289, c=226 m/s, rho=0.0154 kg/m^3); peak-normalized playback.",
        },
        WorldVoiceSpec {
            id: "titan-surface",
            fun_title: "Titan Column",
            science_title: "Titan Cryo N2 (146.7 kPa, 94 K)",
            ambient_pa: 146_700.0,
            ambient_k: 94.0,
            ambient_rho: 5.26,
            gas_r: 296.80,
            gamma: 1.40,
            viscosity_pa_s: 6.5e-6,
            overpressure_pa: 930.0,
            character_style: "bubble-cloud",
            fun_caption: "94 K nitrogen, about 4.4 times Earth's density. c = 198 m/s.",
            science_caption: "146.7 kPa, 94 K cryo N2 (R=296.80, gamma=1.40, c=198 m/s, rho=5.26 kg/m^3); high mass-flux radiation.",
        },
        WorldVoiceSpec {
            id: "moon-vacuum",
            fun_title: "Exact Silence",
            science_title: "Lunar Vacuum (0 Pa — Exact Silence)",
            ambient_pa: 0.0,
            ambient_k: 250.0,
            ambient_rho: 0.0,
            gas_r: 287.05,
            gamma: 1.40,
            viscosity_pa_s: 1.81e-5,
            overpressure_pa: 930.0,
            character_style: "ninja-puff",
            fun_caption: "No medium. Radiated pressure is 0. The clip is exact silence.",
            science_caption: "0 Pa, rho = 0 kg/m^3; vacuum_silence = true, -144.0 dBFS exact zero radiation.",
        },
    ];

    let mut voices = Vec::with_capacity(specs.len());
    for sp in &specs {
        let mut morph = SourceMorphology::reference_pfft();
        morph.ambient_pressure_pa = sp.ambient_pa;
        morph.ambient_temperature_k = sp.ambient_k;
        morph.ambient_density_kg_m3 = sp.ambient_rho;
        morph.gas_constant_j_kg_k = sp.gas_r;
        morph.gamma = sp.gamma;
        morph.dynamic_viscosity_pa_s = sp.viscosity_pa_s;
        morph.overpressure_pa = sp.overpressure_pa;
        let synth = synthesize_procedural_audio(
            &morph,
            AudioRenderMode::PhysicalAcoustics,
            DEFAULT_SAMPLE_RATE_HZ,
        )?;
        let pcm_bytes = if synth.wav_bytes.len() > 44 {
            &synth.wav_bytes[44..]
        } else {
            &[][..]
        };
        let wav_sha = sha256_hex(&synth.wav_bytes);
        let prop_low =
            fart_core::acoustics_lab::evaluate_planetary_propagation(sp.id, 100.0, 10.0)?;
        let prop_hi =
            fart_core::acoustics_lab::evaluate_planetary_propagation(sp.id, 1_000.0, 10.0)?;
        voices.push(json!({
            "id": sp.id,
            "fun_title": sp.fun_title,
            "science_title": sp.science_title,
            "character_style": sp.character_style,
            "fun_caption": sp.fun_caption,
            "science_caption": sp.science_caption,
            "ambient_pressure_pa": sp.ambient_pa,
            "ambient_temperature_k": sp.ambient_k,
            "ambient_density_kg_m3": sp.ambient_rho,
            "gas_constant_j_kg_k": sp.gas_r,
            "gamma": sp.gamma,
            "vacuum_silence": synth.oscillator.vacuum_silence,
            "fundamental_hz": synth.oscillator.fundamental_flutter_hz,
            "sound_speed_m_s": synth.aeroacoustics.sound_speed_m_s,
            "propagation": {
                "low_freq_speed_m_s": prop_low.low_freq_speed_m_s,
                "high_freq_speed_m_s": prop_hi.high_freq_speed_m_s,
                "relaxation_freq_hz": prop_low.relaxation_freq_hz,
                "attenuation_1khz_db_per_m": if prop_hi.attenuation_db_per_m.is_finite() { json!(prop_hi.attenuation_db_per_m) } else { json!(null) },
                "citation": prop_low.citation
            },
            "radiated_rms_pa": synth.oscillator.radiated_rms_pa,
            "estimated_spl_db": synth.oscillator.estimated_spl_db,
            "playback_normalized": !synth.oscillator.vacuum_silence,
            "intersample_true_peak_dbfs": synth.listening.intersample_true_peak_dbfs,
            "sample_rate_hz": synth.listening.sample_rate_hz,
            "samples": pcm_bytes.len() / 2,
            "waveform_peaks": pcm16_waveform_peaks(pcm_bytes, 64),
            "pcm_base64": base64_encode(pcm_bytes),
            "wav_sha256": wav_sha
        }));
    }

    Ok(json!({
        "schema": WORLD_VOICES_SCHEMA,
        "count": voices.len(),
        "physics_note": "Same 100 mL / 930 Pa chamber synthesized with planet-specific R, gamma, viscosity, P, T, and rho; non-vacuum playback is peak-normalized while radiated_rms_pa retains physical pressure; Moon vacuum enforces exact zero radiated pressure.",
        "voices": voices
    })
    .to_string())
}

const GAS_VOICE_R_UNIV: f64 = 8.314_462_618;
const GAS_VOICE_P_AMB: f64 = 101_325.0;
const GAS_VOICE_T_AMB: f64 = 293.15;

struct GasVoiceSpec {
    id: &'static str,
    fun_title: &'static str,
    science_title: &'static str,
    molar_mass_kg_mol: f64,
    gamma: f64,
    viscosity_pa_s: f64,
    character_style: &'static str,
    fun_caption: &'static str,
    science_caption: &'static str,
}

const GAS_VOICE_SPECS: [GasVoiceSpec; 5] = [
    GasVoiceSpec {
        id: "air",
        fun_title: "Air Baseline",
        science_title: "Dry Air (28.96 g/mol, c = 343 m/s)",
        molar_mass_kg_mol: 0.028_964_7,
        gamma: 1.40,
        viscosity_pa_s: 1.81e-5,
        character_style: "cheek-balloon",
        fun_caption: "Dry air at 293 K. c = 343 m/s is the reference.",
        science_caption: "R = 287.05 J/(kg*K), gamma = 1.40, rho = 1.204 kg/m^3, c = 343.2 m/s.",
    },
    GasVoiceSpec {
        id: "helium-he",
        fun_title: "Fast Helium",
        science_title: "Helium-4 (4.00 g/mol, c = 1008 m/s)",
        molar_mass_kg_mol: 0.004_002_6,
        gamma: 1.667,
        viscosity_pa_s: 1.96e-5,
        character_style: "whoopee-cushion",
        fun_caption: "Helium-4 leaves nearly three times faster than air. c = 1008 m/s.",
        science_caption: "R = 2077.3 J/(kg*K), gamma = 1.667, rho = 0.166 kg/m^3, c = 1008 m/s; ultra-fast blowdown.",
    },
    GasVoiceSpec {
        id: "methane-ch4",
        fun_title: "Light Methane",
        science_title: "Methane CH4 (16.04 g/mol, c = 445 m/s)",
        molar_mass_kg_mol: 0.016_042_5,
        gamma: 1.305,
        viscosity_pa_s: 1.10e-5,
        character_style: "astro-butt",
        fun_caption: "Methane is lighter than air. c = 445 m/s.",
        science_caption: "R = 518.3 J/(kg*K), gamma = 1.305, rho = 0.667 kg/m^3, c = 445 m/s.",
    },
    GasVoiceSpec {
        id: "co2",
        fun_title: "Dense CO2",
        science_title: "Carbon Dioxide CO2 (44.01 g/mol, c = 267 m/s)",
        molar_mass_kg_mol: 0.044_009_5,
        gamma: 1.289,
        viscosity_pa_s: 1.47e-5,
        character_style: "bubble-cloud",
        fun_caption: "CO2 is heavier than air. c = 267 m/s.",
        science_caption: "R = 188.92 J/(kg*K), gamma = 1.289, rho = 1.829 kg/m^3, c = 267 m/s.",
    },
    GasVoiceSpec {
        id: "sf6",
        fun_title: "Slow SF6",
        science_title: "Sulfur Hexafluoride SF6 (146.1 g/mol, c = 135 m/s)",
        molar_mass_kg_mol: 0.146_055,
        gamma: 1.094,
        viscosity_pa_s: 1.52e-5,
        character_style: "ninja-puff",
        fun_caption: "SF6 is about five times heavier than air. c = 135 m/s.",
        science_caption: "R = 56.93 J/(kg*K), gamma = 1.094, rho = 6.07 kg/m^3, c = 135.1 m/s; slow dense monopole.",
    },
];

/// Number of built-in 5-gas voice presets for terminal overlay cycling.
pub fn builtin_gas_overlay_count() -> usize {
    GAS_VOICE_SPECS.len()
}

/// Format a concise single-line real-gas summary for TUI overlay `index`.
pub fn gas_overlay_line(index: usize) -> Option<String> {
    let sp = GAS_VOICE_SPECS.get(index)?;
    let gas_r = GAS_VOICE_R_UNIV / sp.molar_mass_kg_mol;
    let rho = GAS_VOICE_P_AMB / (gas_r * GAS_VOICE_T_AMB);
    let c = (sp.gamma * gas_r * GAS_VOICE_T_AMB).sqrt();
    Some(format!(
        "{} ({:.2} g/mol): gamma={:.3}  R={:.1} J/(kg*K)  rho={:.3} kg/m3  c={:.1} m/s",
        sp.id,
        sp.molar_mass_kg_mol * 1_000.0,
        sp.gamma,
        gas_r,
        rho,
        c
    ))
}

/// Synthesize the same calibrated 100 mL / 930 Pa Earth sea-level chamber filled with 5 distinct
/// laboratory gases (Dry Air, Helium-4, Methane, CO2, and SF6) using exact gas R, gamma, density,
/// and viscosity through the coupled Rust two-mass oscillator and monopole radiator.
pub fn gas_voices_bundle_json() -> Result<String, String> {
    use fart_core::acoustics::{SourceMorphology, synthesize_procedural_audio};

    let mut out = Vec::with_capacity(GAS_VOICE_SPECS.len());
    for sp in &GAS_VOICE_SPECS {
        let gas_r = GAS_VOICE_R_UNIV / sp.molar_mass_kg_mol;
        let rho_amb = GAS_VOICE_P_AMB / (gas_r * GAS_VOICE_T_AMB);
        let mut morph = SourceMorphology::reference_pfft();
        morph.ambient_pressure_pa = GAS_VOICE_P_AMB;
        morph.ambient_temperature_k = GAS_VOICE_T_AMB;
        morph.ambient_density_kg_m3 = rho_amb;
        morph.gas_constant_j_kg_k = gas_r;
        morph.gamma = sp.gamma;
        morph.dynamic_viscosity_pa_s = sp.viscosity_pa_s;
        let synth = synthesize_procedural_audio(
            &morph,
            AudioRenderMode::PhysicalAcoustics,
            DEFAULT_SAMPLE_RATE_HZ,
        )?;
        let pcm_bytes = if synth.wav_bytes.len() > 44 {
            &synth.wav_bytes[44..]
        } else {
            &[][..]
        };
        let wav_sha = sha256_hex(&synth.wav_bytes);
        out.push(json!({
            "id": sp.id,
            "fun_title": sp.fun_title,
            "science_title": sp.science_title,
            "character_style": sp.character_style,
            "fun_caption": sp.fun_caption,
            "science_caption": sp.science_caption,
            "molar_mass_kg_mol": sp.molar_mass_kg_mol,
            "gas_constant_j_kg_k": gas_r,
            "gamma": sp.gamma,
            "ambient_density_kg_m3": rho_amb,
            "sound_speed_m_s": synth.aeroacoustics.sound_speed_m_s,
            "fundamental_hz": synth.oscillator.fundamental_flutter_hz,
            "radiated_rms_pa": synth.oscillator.radiated_rms_pa,
            "estimated_spl_db": synth.oscillator.estimated_spl_db,
            "intersample_true_peak_dbfs": synth.listening.intersample_true_peak_dbfs,
            "sample_rate_hz": synth.listening.sample_rate_hz,
            "samples": pcm_bytes.len() / 2,
            "waveform_peaks": pcm16_waveform_peaks(pcm_bytes, 64),
            "pcm_base64": base64_encode(pcm_bytes),
            "wav_sha256": wav_sha
        }));
    }

    Ok(json!({
        "schema": "fart.gas-voices/v1",
        "count": out.len(),
        "physics_note": "Same 100 mL / 1 mm^2 / 930 Pa chamber at 101.3 kPa, 293.15 K filled with 5 distinct gases (Air, Helium-4, Methane, CO2, SF6) using exact R, gamma, density, and viscosity. Playback clips are peak-normalized; inspect sound_speed_m_s and radiated_rms_pa for physical differences.",
        "gases": out
    })
    .to_string())
}
