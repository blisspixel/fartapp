//! Multiverse & Fundamental Constants service (`fart universe`) plus real-physics
//! kid-friendly Soundboard synthesizer (`soundboard_bundle_json`).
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

/// Synthesize all 6 playful, all-ages, 100% real-physics soundboard presets (`48 kHz` PCM16)
/// with both kid-friendly comedy labels (for Humor ON) and biology-neutral scientific labels
/// (for Humor OFF), ready for desktop packaging or CLI inspection.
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
            fun_title: "Tiny Squeaker",
            science_title: "High-Stiffness Micro-Aperture",
            character_style: "cheek-balloon",
            fun_caption: "SQUEAK! Tiny 40 mL balloon + stiff nozzle = turbo high-pitched chirp!",
            science_caption: "40 mL cavity, 0.45 mm^2 aperture, k1 = 168 N/m high-frequency modal peak.",
        },
        EntryMeta {
            preset: AcousticPreset::Whoopee,
            id: "whoopee",
            fun_title: "Classic Whoopee",
            science_title: "Low-Stiffness Wide Membrane",
            character_style: "whoopee-cushion",
            fun_caption: "BRAAAP! Giant floppy rubber lips flapping at low rumble frequency!",
            science_caption: "260 mL cavity, 2.20 mm^2 aperture, k1 = 34 N/m low-frequency flutter.",
        },
        EntryMeta {
            preset: AcousticPreset::Trombone,
            id: "trombone",
            fun_title: "Slide Trombone",
            science_title: "High-Overpressure Pitch Sweep",
            character_style: "brass-cheek",
            fun_caption: "BWAAA-OOMP! High starting pressure drops fast like a cartoon slide trombone!",
            science_caption: "200 mL cavity, 2600 Pa initial gauge pressure, fast isothermal pressure decay.",
        },
        EntryMeta {
            preset: AcousticPreset::BubbleTuba,
            id: "bubble-tuba",
            fun_title: "Bubble Tuba",
            science_title: "Heavy-Mass Damped Oscillator",
            character_style: "bubble-cloud",
            fun_caption: "BLUB-BLUB-BOOMP! Heavy wobbly valve making underwater tuba bubbles!",
            science_caption: "220 mL cavity, 0.32 g valve mass, zeta = 0.085 heavily damped rumble.",
        },
        EntryMeta {
            preset: AcousticPreset::RocketPfft,
            id: "rocket-pfft",
            fun_title: "Space Rocket Pfft",
            science_title: "High-Pressure Recoil Impulse",
            character_style: "astro-butt",
            fun_caption: "PSHHHHH-ZOOM! 3800 Pa turbo jet blasting our cartoon astronaut across the room!",
            science_caption: "120 mL cavity, 3800 Pa overpressure, elevated jet momentum and recoil impulse.",
        },
        EntryMeta {
            preset: AcousticPreset::StealthPoot,
            id: "stealth-poot",
            fun_title: "Ninja Stealth Poot",
            science_title: "Low-Pressure Subsonic Whisper",
            character_style: "ninja-puff",
            fun_caption: "pfft... So tiny and polite nobody in the room even looked up!",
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
