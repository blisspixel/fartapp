//! Wave 5 native workbench services:
//! - Built-in and custom World Profiles (`fart.world-profile/v1`) covering
//!   Earth sea level, Everest, Mars Jezero, Titan surface, Venus cloud deck,
//!   Moon vacuum (observerless/silent), and ISS microgravity cabin.
//! - Saved Character Profiles (`fart.character-profile/v1`) with strict
//!   fictional-starting-point labeling, privacy linting, and atomic saves.
//! - Three-depth experiment projection (`Explorer`, `Lab`, `Research`) over one
//!   immutable `evidence_digest` and selected sample index.
//! - Missions-to-Freestyle handoff ("Trade a mystery" & "Play the pair as a
//!   duet") without mutating original pinned runs.
//! - Searchable offline equation reference (`fart.equation-reference/v1`).

use std::path::Path;

use fart_core::acoustics::SourceMorphology;
use fart_core::blowdown::{simulate_accurate, simulate_legacy};
use fart_core::diagnostics::compute_physical_milestones;
use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};
use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::artifact::{privacy_lint, write_artifact_atomic};
use crate::bench::capture;
use crate::json::{Limits, document};

/// Schema for saved world atmosphere/gravity profiles.
pub const WORLD_PROFILE_SCHEMA: &str = "fart.world-profile/v1";
/// Schema for saved character starting-point profiles.
pub const CHARACTER_PROFILE_SCHEMA: &str = "fart.character-profile/v1";
/// Schema for invariant-digest three-depth experiment projections.
pub const DEPTH_PROJECTION_SCHEMA: &str = "fart.depth-projection/v1";
/// Schema for read-only "Trade a mystery" challenge recipes.
pub const MYSTERY_RECIPE_SCHEMA: &str = "fart.mystery-recipe/v1";
/// Schema for A-B-B-A duet sequencer exports.
pub const DUET_SCORE_SCHEMA: &str = "fart.duet-score/v1";
/// Schema for the searchable offline equation reference.
pub const EQUATION_REF_SCHEMA: &str = "fart.equation-reference/v1";

const MAX_PROFILE_BYTES: usize = 32_768;

/// Validated planetary or ambient world profile for continuum simulations.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldProfile {
    /// Stable lowercase identifier (e.g. `"earth-sea-level"`, `"mars-jezero"`).
    pub id: String,
    /// Human-readable display title.
    pub display_name: String,
    /// Explicit classification (`earth-reference`, `earth-altitude`,
    /// `extraterrestrial-continuum`, `vacuum-observerless`, `microgravity-cabin`,
    /// `custom-continuum`).
    pub classification: String,
    /// Ambient static pressure in Pa (`0.0` for vacuum).
    pub ambient_pressure_pa: f64,
    /// Ambient temperature in K (`20..=2000`).
    pub ambient_temperature_k: f64,
    /// Specific gas constant `R` in J/(kg*K) (`50..=5000`).
    pub gas_constant_j_kg_k: f64,
    /// Ratio of specific heats `gamma` (`1.05..=1.67`).
    pub gamma: f64,
    /// Gravitational acceleration in m/s^2 (`0..=100`).
    pub gravity_m_s2: f64,
    /// Whether an external continuum acoustic medium exists (`false` in vacuum).
    pub acoustic_medium: bool,
    /// Short description of the modeled ambient gas mixture.
    pub gas_label: String,
    /// Explicit scientific scope and nonclaim.
    pub nonclaim: String,
}

impl WorldProfile {
    /// Ideal-gas ambient sound speed `sqrt(gamma * R * T)` in m/s (`0.0` in vacuum).
    pub fn sound_speed_m_s(&self) -> f64 {
        if !self.acoustic_medium || self.ambient_pressure_pa <= 0.0 {
            0.0
        } else {
            (self.gamma * self.gas_constant_j_kg_k * self.ambient_temperature_k).sqrt()
        }
    }

    /// Ideal-gas ambient density `P / (R * T)` in kg/m^3 (`0.0` in vacuum).
    pub fn ambient_density_kg_m3(&self) -> f64 {
        if self.ambient_pressure_pa <= 0.0 {
            0.0
        } else {
            self.ambient_pressure_pa / (self.gas_constant_j_kg_k * self.ambient_temperature_k)
        }
    }

    /// Serialize this world profile as a structured JSON value with canonical digest.
    pub fn to_json_value(&self) -> Value {
        let mut core = json!({
            "schema": WORLD_PROFILE_SCHEMA,
            "id": self.id,
            "display_name": self.display_name,
            "classification": self.classification,
            "ambient_pressure_pa": self.ambient_pressure_pa,
            "ambient_temperature_k": self.ambient_temperature_k,
            "gas_constant_j_kg_k": self.gas_constant_j_kg_k,
            "gamma": self.gamma,
            "gravity_m_s2": self.gravity_m_s2,
            "ambient_density_kg_m3": self.ambient_density_kg_m3(),
            "sound_speed_m_s": self.sound_speed_m_s(),
            "acoustic_medium": self.acoustic_medium,
            "gas_label": self.gas_label,
            "nonclaim": self.nonclaim
        });
        let digest = canonical_digest(&core);
        if let Some(obj) = core.as_object_mut() {
            obj.insert("profile_sha256".to_owned(), json!(digest));
        }
        core
    }
}

/// Saved fictional character starting-point configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct CharacterProfile {
    /// Stable lowercase identifier (e.g. `"mika"`, `"tomas"`).
    pub id: String,
    /// Human-readable display name.
    pub display_name: String,
    /// Brief descriptive role note.
    pub tagline: String,
    /// Default world profile ID.
    pub world_id: String,
    /// Chamber volume in mL (`50..=400`).
    pub volume_ml: f64,
    /// Aperture area in mm^2 (`0.5..=2.0`).
    pub area_mm2: f64,
    /// Discharge coefficient (`0.6..=0.9`).
    pub cd: f64,
    /// Initial gauge overpressure in Pa (`350..=4200`).
    pub overpressure_pa: f64,
    /// Valve moving mass in mg (`50..=350`).
    pub valve_mass_mg: f64,
    /// Valve stiffness in N/m (`30..=150`).
    pub stiffness_n_m: f64,
    /// Modal damping ratio (`0.015..=0.2`).
    pub damping_ratio: f64,
}

impl CharacterProfile {
    /// Serialize as canonical JSON with explicit fictional-starting-point nonclaim.
    pub fn to_json_value(&self) -> Value {
        let mut core = json!({
            "schema": CHARACTER_PROFILE_SCHEMA,
            "id": self.id,
            "display_name": self.display_name,
            "tagline": self.tagline,
            "world_id": self.world_id,
            "volume_ml": self.volume_ml,
            "area_mm2": self.area_mm2,
            "cd": self.cd,
            "overpressure_pa": self.overpressure_pa,
            "valve_mass_mg": self.valve_mass_mg,
            "stiffness_n_m": self.stiffness_n_m,
            "damping_ratio": self.damping_ratio,
            "fictional_starting_point": true,
            "nonclaim": "Fictional parameter starting point for continuum bench exploration; no biological or anatomical calibration."
        });
        let digest = canonical_digest(&core);
        if let Some(obj) = core.as_object_mut() {
            obj.insert("profile_sha256".to_owned(), json!(digest));
        }
        core
    }
}

/// Three depths over the same immutable physical experiment (`WORKBENCH.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewDepth {
    /// Large-target intuitive comparison; no arithmetic required.
    Explorer,
    /// Linked plots, signed deltas, units, and sample scrubber.
    Lab,
    /// Raw samples, equations, tolerances, residuals, covariance, and CLI/worksheet export.
    Research,
}

impl ViewDepth {
    /// Parse a depth name (`explorer`, `lab`, `research`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "explorer" => Some(Self::Explorer),
            "lab" => Some(Self::Lab),
            "research" => Some(Self::Research),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Explorer => "explorer",
            Self::Lab => "lab",
            Self::Research => "research",
        }
    }
}

/// Shared selection preserved identically across Explorer, Lab, and Research switches.
#[derive(Debug, Clone, PartialEq)]
pub struct DepthSelection {
    /// Primary bench setting `[volume_ml, area_mm2, cd, overpressure_pa]`.
    pub primary: [f64; 4],
    /// Optional pinned comparison setting `[volume_ml, area_mm2, cd, overpressure_pa]`.
    pub pinned: Option<[f64; 4]>,
    /// Selected sample index preserved across view switches.
    pub selected_sample_idx: usize,
    /// Optional player prediction (`"primary"`, `"pinned"`, `"tie"`).
    pub prediction: Option<String>,
    /// Sensors explicitly released at the current step (`"clock"`, `"flow"`, `"spectrum"`).
    pub revealed_sensors: Vec<String>,
}

/// Built-in curated world profiles.
pub fn builtin_world_profiles() -> Vec<WorldProfile> {
    vec![
        WorldProfile {
            id: "earth-sea-level".to_owned(),
            display_name: "Earth Sea Level (ISA)".to_owned(),
            classification: "earth-reference".to_owned(),
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 293.15,
            gas_constant_j_kg_k: 287.058,
            gamma: 1.40,
            gravity_m_s2: 9.80665,
            acoustic_medium: true,
            gas_label: "Dry air surrogate (N2/O2)".to_owned(),
            nonclaim: "Standard continuum ideal-gas reference; no biological calibration."
                .to_owned(),
        },
        WorldProfile {
            id: "everest-8849m".to_owned(),
            display_name: "Mount Everest Summit (8,849 m)".to_owned(),
            classification: "earth-altitude".to_owned(),
            ambient_pressure_pa: 31_427.0,
            ambient_temperature_k: 230.6,
            gas_constant_j_kg_k: 287.058,
            gamma: 1.40,
            gravity_m_s2: 9.779,
            acoustic_medium: true,
            gas_label: "High-altitude dry air surrogate".to_owned(),
            nonclaim: "Standard-atmosphere altitude pressure surrogate; no field flight validation."
                .to_owned(),
        },
        WorldProfile {
            id: "mars-jezero".to_owned(),
            display_name: "Mars Jezero Crater (~610 Pa CO2)".to_owned(),
            classification: "extraterrestrial-continuum".to_owned(),
            ambient_pressure_pa: 610.0,
            ambient_temperature_k: 214.0,
            gas_constant_j_kg_k: 188.92,
            gamma: 1.29,
            gravity_m_s2: 3.721,
            acoustic_medium: true,
            gas_label: "CO2 continuum surrogate (gamma=1.29)".to_owned(),
            nonclaim: "Simulated continuum CO2 discharge; does not model rarefied Knudsen slip or Martian molecular vibrational relaxation.".to_owned(),
        },
        WorldProfile {
            id: "titan-surface".to_owned(),
            display_name: "Titan Surface (146.7 kPa N2/CH4)".to_owned(),
            classification: "extraterrestrial-continuum".to_owned(),
            ambient_pressure_pa: 146_700.0,
            ambient_temperature_k: 93.7,
            gas_constant_j_kg_k: 290.1,
            gamma: 1.40,
            gravity_m_s2: 1.352,
            acoustic_medium: true,
            gas_label: "Cold dense N2/CH4 ideal-gas surrogate".to_owned(),
            nonclaim: "Ideal-gas continuum surrogate; real-gas compressibility at 94 K is omitted."
                .to_owned(),
        },
        WorldProfile {
            id: "venus-55km".to_owned(),
            display_name: "Venus Cloud Deck (~55 km, 50 kPa CO2)".to_owned(),
            classification: "extraterrestrial-continuum".to_owned(),
            ambient_pressure_pa: 50_000.0,
            ambient_temperature_k: 300.0,
            gas_constant_j_kg_k: 188.92,
            gamma: 1.29,
            gravity_m_s2: 8.87,
            acoustic_medium: true,
            gas_label: "Temperate CO2 cloud-deck surrogate".to_owned(),
            nonclaim: "Ideal-gas CO2 surrogate; excludes sulfuric-acid aerosol chemistry."
                .to_owned(),
        },
        WorldProfile {
            id: "moon-vacuum".to_owned(),
            display_name: "Lunar Surface (Hard Vacuum)".to_owned(),
            classification: "vacuum-observerless".to_owned(),
            ambient_pressure_pa: 0.0,
            ambient_temperature_k: 250.0,
            gas_constant_j_kg_k: 287.058,
            gamma: 1.40,
            gravity_m_s2: 1.625,
            acoustic_medium: false,
            gas_label: "Vacuum exterior (no acoustic propagation)".to_owned(),
            nonclaim: "Continuum choked discharge truncated at 1 Pa floor; zero airborne sound is emitted in vacuum.".to_owned(),
        },
        WorldProfile {
            id: "iss-cabin".to_owned(),
            display_name: "Orbital Cabin (101.3 kPa, Microgravity)".to_owned(),
            classification: "microgravity-cabin".to_owned(),
            ambient_pressure_pa: 101_325.0,
            ambient_temperature_k: 295.15,
            gas_constant_j_kg_k: 287.058,
            gamma: 1.40,
            gravity_m_s2: 0.0,
            acoustic_medium: true,
            gas_label: "Shirt-sleeve N2/O2 cabin air".to_owned(),
            nonclaim: "Continuum zero-buoyancy cabin surrogate; not flight-qualified for spacecraft ECS.".to_owned(),
        },
    ]
}

/// Look up a built-in world profile by ID.
pub fn find_world_profile(id: &str) -> Option<WorldProfile> {
    let needle = id.trim().to_ascii_lowercase();
    builtin_world_profiles()
        .into_iter()
        .find(|w| w.id == needle)
}

/// Built-in fictional character starting-point profiles.
pub fn builtin_character_profiles() -> Vec<CharacterProfile> {
    vec![
        CharacterProfile {
            id: "mika".to_owned(),
            display_name: "Mika".to_owned(),
            tagline: "Balanced 100 mL bench reference starting point".to_owned(),
            world_id: "earth-sea-level".to_owned(),
            volume_ml: 100.0,
            area_mm2: 1.0,
            cd: 0.80,
            overpressure_pa: 930.0,
            valve_mass_mg: 150.0,
            stiffness_n_m: 72.0,
            damping_ratio: 0.025,
        },
        CharacterProfile {
            id: "tomas".to_owned(),
            display_name: "Tomas".to_owned(),
            tagline: "Larger compliant 175 mL low-baritone chamber".to_owned(),
            world_id: "earth-sea-level".to_owned(),
            volume_ml: 175.0,
            area_mm2: 1.4,
            cd: 0.78,
            overpressure_pa: 1_200.0,
            valve_mass_mg: 240.0,
            stiffness_n_m: 58.0,
            damping_ratio: 0.035,
        },
        CharacterProfile {
            id: "priya".to_owned(),
            display_name: "Priya".to_owned(),
            tagline: "Compact high-stiffness 75 mL precision orifice".to_owned(),
            world_id: "everest-8849m".to_owned(),
            volume_ml: 75.0,
            area_mm2: 0.65,
            cd: 0.84,
            overpressure_pa: 1_450.0,
            valve_mass_mg: 95.0,
            stiffness_n_m: 120.0,
            damping_ratio: 0.020,
        },
        CharacterProfile {
            id: "kofi".to_owned(),
            display_name: "Kofi".to_owned(),
            tagline: "High-pressure 150 mL planetary test rig".to_owned(),
            world_id: "mars-jezero".to_owned(),
            volume_ml: 150.0,
            area_mm2: 1.0,
            cd: 0.80,
            overpressure_pa: 2_200.0,
            valve_mass_mg: 165.0,
            stiffness_n_m: 96.0,
            damping_ratio: 0.030,
        },
    ]
}

/// Look up a built-in character profile by ID.
pub fn find_character_profile(id: &str) -> Option<CharacterProfile> {
    let needle = id.trim().to_ascii_lowercase();
    builtin_character_profiles()
        .into_iter()
        .find(|c| c.id == needle)
}

/// Parse and strictly validate a custom `fart.world-profile/v1` JSON document.
pub fn parse_world_profile_json(raw: &str) -> Result<WorldProfile, String> {
    if raw.len() > MAX_PROFILE_BYTES {
        return Err("world profile exceeds 32 KiB limit".to_owned());
    }
    let val = parse_strict_json(raw)?;
    let obj = val
        .as_object()
        .ok_or_else(|| "world profile must be a JSON object".to_owned())?;
    check_allowed_keys(
        obj,
        &[
            "schema",
            "id",
            "display_name",
            "classification",
            "ambient_pressure_pa",
            "ambient_temperature_k",
            "gas_constant_j_kg_k",
            "gamma",
            "gravity_m_s2",
            "acoustic_medium",
            "gas_label",
            "nonclaim",
            "profile_sha256",
            "ambient_density_kg_m3",
            "sound_speed_m_s",
        ],
    )?;
    let schema = req_str(obj, "schema")?;
    if schema != WORLD_PROFILE_SCHEMA {
        return Err(format!(
            "unsupported world profile schema; expected '{WORLD_PROFILE_SCHEMA}'"
        ));
    }
    let id = req_safe_id(obj, "id")?;
    let display_name = req_bounded_str(obj, "display_name", 120)?;
    let classification = match obj.get("classification") {
        Some(v) => {
            let s = v
                .as_str()
                .filter(|s| !s.is_empty() && s.len() <= 64 && !s.chars().any(has_unsafe_text_char))
                .ok_or_else(|| {
                    "classification must be a non-empty safe string <= 64 bytes".to_owned()
                })?;
            s.to_owned()
        }
        None => "custom-continuum".to_owned(),
    };
    let ambient_pressure_pa = req_f64_in(obj, "ambient_pressure_pa", 0.0, 1.0e7)?;
    if ambient_pressure_pa > 0.0 && ambient_pressure_pa < 1.0 {
        return Err(
            "ambient_pressure_pa must be 0 (hard vacuum) or >= 1.0 Pa (continuum floor)".to_owned(),
        );
    }
    let ambient_temperature_k = req_f64_in(obj, "ambient_temperature_k", 20.0, 2_000.0)?;
    let gas_constant_j_kg_k = req_f64_in(obj, "gas_constant_j_kg_k", 50.0, 5_000.0)?;
    let gamma = req_f64_in(obj, "gamma", 1.05, 1.67)?;
    let gravity_m_s2 = req_f64_in(obj, "gravity_m_s2", 0.0, 100.0)?;
    let acoustic_medium = match obj.get("acoustic_medium") {
        Some(Value::Bool(b)) => *b,
        Some(_) => return Err("acoustic_medium must be boolean".to_owned()),
        None => ambient_pressure_pa > 0.0,
    };
    if ambient_pressure_pa == 0.0 && acoustic_medium {
        return Err(
            "vacuum world (ambient_pressure_pa == 0) cannot claim acoustic_medium = true"
                .to_owned(),
        );
    }
    let gas_label = match obj.get("gas_label") {
        Some(v) => v
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 120 && !s.chars().any(has_unsafe_text_char))
            .ok_or_else(|| "gas_label must be a non-empty safe string <= 120 bytes".to_owned())?
            .to_owned(),
        None => "Custom ideal gas".to_owned(),
    };
    let nonclaim = match obj.get("nonclaim") {
        Some(v) => v
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 300 && !s.chars().any(has_unsafe_text_char))
            .ok_or_else(|| "nonclaim must be a non-empty safe string <= 300 bytes".to_owned())?
            .to_owned(),
        None => "Custom continuum world profile; no empirical flight or biological validation."
            .to_owned(),
    };
    let profile = WorldProfile {
        id,
        display_name,
        classification,
        ambient_pressure_pa,
        ambient_temperature_k,
        gas_constant_j_kg_k,
        gamma,
        gravity_m_s2,
        acoustic_medium,
        gas_label,
        nonclaim,
    };
    if let Some(d_val) = obj.get("ambient_density_kg_m3") {
        let d = d_val
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| "ambient_density_kg_m3 must be a finite number".to_owned())?;
        let expected = profile.ambient_density_kg_m3();
        if (d - expected).abs() > 1e-9 * expected.abs().max(1.0) {
            return Err("ambient_density_kg_m3 does not match ideal-gas state".to_owned());
        }
    }
    if let Some(c_val) = obj.get("sound_speed_m_s") {
        let c = c_val
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or_else(|| "sound_speed_m_s must be a finite number".to_owned())?;
        let expected = profile.sound_speed_m_s();
        if (c - expected).abs() > 1e-9 * expected.abs().max(1.0) {
            return Err("sound_speed_m_s does not match ideal-gas state".to_owned());
        }
    }
    if let Some(claimed) = obj.get("profile_sha256") {
        let claimed_str = claimed
            .as_str()
            .ok_or_else(|| "profile_sha256 must be a 64-char hex string".to_owned())?;
        let expected = profile.to_json_value()["profile_sha256"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        if claimed_str != expected {
            return Err("world profile_sha256 mismatch (tampered or stale digest)".to_owned());
        }
    }
    Ok(profile)
}

/// Parse and strictly validate a custom `fart.character-profile/v1` JSON document.
pub fn parse_character_profile_json(raw: &str) -> Result<CharacterProfile, String> {
    if raw.len() > MAX_PROFILE_BYTES {
        return Err("character profile exceeds 32 KiB limit".to_owned());
    }
    let val = parse_strict_json(raw)?;
    let obj = val
        .as_object()
        .ok_or_else(|| "character profile must be a JSON object".to_owned())?;
    check_allowed_keys(
        obj,
        &[
            "schema",
            "id",
            "display_name",
            "tagline",
            "world_id",
            "volume_ml",
            "area_mm2",
            "cd",
            "overpressure_pa",
            "valve_mass_mg",
            "stiffness_n_m",
            "damping_ratio",
            "fictional_starting_point",
            "nonclaim",
            "profile_sha256",
        ],
    )?;
    let schema = req_str(obj, "schema")?;
    if schema != CHARACTER_PROFILE_SCHEMA {
        return Err(format!(
            "unsupported character profile schema; expected '{CHARACTER_PROFILE_SCHEMA}'"
        ));
    }
    if let Some(v) = obj.get("fictional_starting_point")
        && v.as_bool() != Some(true)
    {
        return Err(
            "fictional_starting_point must be true (character profiles are not biological norms)"
                .to_owned(),
        );
    }
    let id = req_safe_id(obj, "id")?;
    let display_name = req_bounded_str(obj, "display_name", 80)?;
    let tagline = match obj.get("tagline") {
        Some(v) => v
            .as_str()
            .filter(|s| !s.is_empty() && s.len() <= 200 && !s.chars().any(has_unsafe_text_char))
            .ok_or_else(|| "tagline must be a non-empty safe string <= 200 bytes".to_owned())?
            .to_owned(),
        None => "Custom fictional starting point".to_owned(),
    };
    if let Some(nc) = obj.get("nonclaim")
        && nc
            .as_str()
            .is_none_or(|s| s.is_empty() || s.len() > 300 || s.chars().any(has_unsafe_text_char))
    {
        return Err("nonclaim must be a non-empty safe string <= 300 bytes".to_owned());
    }
    let world_id = req_safe_id(obj, "world_id")?;
    let volume_ml = req_f64_in(obj, "volume_ml", 50.0, 400.0)?;
    let area_mm2 = req_f64_in(obj, "area_mm2", 0.5, 2.0)?;
    let cd = req_f64_in(obj, "cd", 0.6, 0.9)?;
    let overpressure_pa = req_f64_in(obj, "overpressure_pa", 350.0, 4_200.0)?;
    let valve_mass_mg = req_f64_in(obj, "valve_mass_mg", 50.0, 350.0)?;
    let stiffness_n_m = req_f64_in(obj, "stiffness_n_m", 30.0, 150.0)?;
    let damping_ratio = req_f64_in(obj, "damping_ratio", 0.015, 0.2)?;
    let profile = CharacterProfile {
        id,
        display_name,
        tagline,
        world_id,
        volume_ml,
        area_mm2,
        cd,
        overpressure_pa,
        valve_mass_mg,
        stiffness_n_m,
        damping_ratio,
    };
    if let Some(claimed) = obj.get("profile_sha256") {
        let claimed_str = claimed
            .as_str()
            .ok_or_else(|| "profile_sha256 must be a 64-char hex string".to_owned())?;
        let expected = profile.to_json_value()["profile_sha256"]
            .as_str()
            .unwrap_or("")
            .to_owned();
        if claimed_str != expected {
            return Err("character profile_sha256 mismatch (tampered or stale digest)".to_owned());
        }
    }
    Ok(profile)
}

/// Atomically save a privacy-linted profile JSON document to `dest`.
pub fn save_profile_atomic(dest: &Path, json_value: &Value, force: bool) -> Result<String, String> {
    let encoded = to_canonical_json(json_value)
        .map_err(|_| "failed to canonicalize profile JSON".to_owned())?;
    if encoded.len() > MAX_PROFILE_BYTES {
        return Err("serialized profile exceeds 32 KiB limit".to_owned());
    }
    if !privacy_lint(&encoded) {
        return Err("profile failed privacy_lint (contains host path or secret token)".to_owned());
    }
    let mut bytes = encoded.into_bytes();
    bytes.push(b'\n');
    write_artifact_atomic(dest, &bytes, force)?;
    Ok(sha256_hex(&bytes))
}

/// Evaluate a chamber discharge on any validated `WorldProfile` using the exact
/// adaptive continuum blowdown solver (or vacuum 1 Pa floor in observerless vacuum).
pub fn evaluate_world_puff(
    world: &WorldProfile,
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
) -> Result<String, String> {
    if !volume_ml.is_finite() || !(50.0..=400.0).contains(&volume_ml) {
        return Err("volume_ml must be finite in 50..=400 mL".to_owned());
    }
    if !area_mm2.is_finite() || !(0.5..=2.0).contains(&area_mm2) {
        return Err("area_mm2 must be finite in 0.5..=2.0 mm^2".to_owned());
    }
    if !cd.is_finite() || !(0.6..=0.9).contains(&cd) {
        return Err("cd must be finite in 0.6..=0.9".to_owned());
    }
    if !overpressure_pa.is_finite() || !(350.0..=4_200.0).contains(&overpressure_pa) {
        return Err("overpressure_pa must be finite in 350..=4200 Pa".to_owned());
    }
    if world.ambient_pressure_pa > 0.0 && world.ambient_pressure_pa < 1.0 {
        return Err(
            "world ambient_pressure_pa must be 0 (vacuum) or >= 1.0 Pa (continuum floor)"
                .to_owned(),
        );
    }
    let volume_m3 = volume_ml * 1e-6;
    let area_m2 = area_mm2 * 1e-6;
    let vacuum_silence = !world.acoustic_medium || world.ambient_pressure_pa <= 0.0;
    let pb = if world.ambient_pressure_pa >= 1.0 {
        world.ambient_pressure_pa
    } else {
        1.0
    };
    let p_ref = if world.ambient_pressure_pa >= 1.0 {
        world.ambient_pressure_pa
    } else {
        101_325.0
    };
    let p_initial = p_ref + overpressure_pa;
    let initial_mass =
        (p_initial * volume_m3) / (world.gas_constant_j_kg_k * world.ambient_temperature_k);
    let cv = world.gas_constant_j_kg_k / (world.gamma - 1.0);
    let comp = Component::new(
        "world_gas_surrogate",
        Mass::new(initial_mass).map_err(|e| e.reason().to_owned())?,
        SpecificGasConstant::new(world.gas_constant_j_kg_k).map_err(|e| e.reason().to_owned())?,
        IsochoricHeatCapacity::new(cv).map_err(|e| e.reason().to_owned())?,
    )
    .map_err(|e| e.reason().to_owned())?;
    let state = ReservoirState::new(
        vec![comp],
        Volume::new(volume_m3).map_err(|e| e.reason().to_owned())?,
        Temperature::new(world.ambient_temperature_k).map_err(|e| e.reason().to_owned())?,
    )
    .map_err(|e| e.reason().to_owned())?;
    // Scale mass-step fraction both down (for tiny fractional excess on high-pressure worlds
    // so non-air milestones resolve accurately) and up (for very high pressure ratios so
    // discharge finishes cleanly within 2048 steps).
    let excess_frac = (1.0 - pb / p_initial).clamp(1e-9, 1.0);
    let frac_step = if p_initial > pb {
        let ratio_log = (p_initial / pb).ln();
        if ratio_log / 5e-4 > 1800.0 {
            (1.0 - (pb / p_initial).powf(1.0 / 1800.0)).clamp(5e-4, 0.05)
        } else {
            (excess_frac / 250.0).clamp(1e-7, 5e-4)
        }
    } else {
        5e-4
    };
    let area = Area::new(area_m2).map_err(|e| e.reason().to_owned())?;
    let coeff = DischargeCoefficient::new(cd).map_err(|e| e.reason().to_owned())?;
    let cfg = BlowdownConfig::new(
        state,
        Closure::RigidIsothermal,
        Pressure::new(pb).map_err(|e| e.reason().to_owned())?,
        AreaLaw::prescribed(area),
        coeff,
        frac_step,
        2_048,
        0.0,
    )
    .map_err(|e| e.reason().to_owned())?;
    let opts = AccuracyOptions::new(1e-8, 0.0, 40_000).map_err(|e| e.reason().to_owned())?;
    let (acc, evidence) = simulate_accurate(&cfg, opts).map_err(|e| e.to_string())?;
    if !evidence.tolerance_satisfied || !evidence.discharge_complete {
        return Err(
            "world blowdown did not achieve complete accurate convergence within step budget"
                .to_owned(),
        );
    }
    let legacy = simulate_legacy(&cfg).map_err(|e| e.to_string())?;
    let milestones = compute_physical_milestones(&cfg, &acc.samples);
    let critical_ratio = (2.0 / (world.gamma + 1.0)).powf(world.gamma / (world.gamma - 1.0));
    let pressure_ratio = if p_initial > 0.0 { pb / p_initial } else { 1.0 };
    let initially_choked = pressure_ratio <= critical_ratio;
    let initial_flow_kg_s = acc
        .samples
        .first()
        .map(|s| s.mass_flow_kg_per_s)
        .unwrap_or(0.0);
    let helmholtz_hz = if vacuum_silence {
        None
    } else {
        let d_eq = (4.0 * area_m2 / std::f64::consts::PI).sqrt();
        let l_eff = 0.85 * d_eq;
        Some(
            (world.sound_speed_m_s() / (2.0 * std::f64::consts::PI))
                * (area_m2 / (volume_m3 * l_eff)).sqrt(),
        )
    };
    let mut payload = json!({
        "schema": "fart.world-evaluation/v1",
        "world": world.to_json_value(),
        "inputs": {
            "volume_ml": volume_ml,
            "area_mm2": area_mm2,
            "cd": cd,
            "overpressure_pa": overpressure_pa
        },
        "physics": {
            "initial_pressure_pa": p_initial,
            "modeled_back_pressure_pa": pb,
            "pressure_ratio_pb_over_p0": pressure_ratio,
            "critical_pressure_ratio": critical_ratio,
            "initially_choked": initially_choked,
            "initial_mass_kg": initial_mass,
            "emitted_mass_kg": acc.mass_out_kg,
            "initial_mass_flow_kg_s": initial_flow_kg_s,
            "accurate_elapsed_s": acc.elapsed_s,
            "legacy_elapsed_s": legacy.elapsed_s,
            "t_90_s": milestones.as_ref().map(|m| m.t_90_s),
            "t_99_s": milestones.as_ref().map(|m| m.t_99_s),
            "t_999_s": milestones.as_ref().map(|m| m.t_999_s),
            "recoil_impulse_n_s": acc.recoil_impulse_n_s,
            "mass_residual_kg": acc.ledgers.mass_residual_kg,
            "stop_reason": acc.stop.as_str(),
            "discharge_complete": evidence.discharge_complete,
            "adaptive_steps": evidence.evaluations,
            "vacuum_silence": vacuum_silence,
            "helmholtz_hz": helmholtz_hz
        },
        "nonclaim": world.nonclaim
    });
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    Ok(payload.to_string())
}

struct BenchPointMetrics {
    t99_s: f64,
    elapsed_s: f64,
    initial_flow_kg_s: f64,
    excess_mass_kg: f64,
    mass_residual_kg: f64,
    elapsed_error_estimate_s: f64,
    fundamental_flutter_hz: f64,
    record_sha256: String,
    trace: Vec<[f64; 4]>,
}

fn eval_bench_point(values: [f64; 4]) -> Result<BenchPointMetrics, String> {
    let cap = capture(values)?;
    let doc: Value = serde_json::from_str(&cap.report).map_err(|e| e.to_string())?;
    let t99_s = doc["t99_s"].as_f64().ok_or("missing t99_s")?;
    let elapsed_s = doc["elapsed_s"].as_f64().ok_or("missing elapsed_s")?;
    let record_sha256 = doc["record_sha256"]
        .as_str()
        .ok_or("missing record_sha256")?
        .to_owned();
    let ref_m = SourceMorphology::reference_pfft();
    let fundamental_flutter_hz =
        (ref_m.stiffness_k1_n_m / ref_m.valve_mass_kg).sqrt() / std::f64::consts::TAU;
    let trace_raw = doc["trace"].as_array().cloned().unwrap_or_default();
    let mut trace = Vec::with_capacity(trace_raw.len());
    for row in &trace_raw {
        if let Some(arr) = row.as_array()
            && arr.len() >= 4
        {
            trace.push([
                arr[0].as_f64().unwrap_or(0.0),
                arr[1].as_f64().unwrap_or(0.0),
                arr[2].as_f64().unwrap_or(0.0),
                arr[3].as_f64().unwrap_or(0.0),
            ]);
        }
    }
    let initial_flow_kg_s = trace.first().map(|r| r[2]).unwrap_or(0.0);
    Ok(BenchPointMetrics {
        t99_s,
        elapsed_s,
        initial_flow_kg_s,
        excess_mass_kg: doc["excess_kg"].as_f64().unwrap_or(0.0),
        mass_residual_kg: doc["mass_residual_kg"].as_f64().unwrap_or(0.0),
        elapsed_error_estimate_s: doc["elapsed_error_estimate_s"].as_f64().unwrap_or(0.0),
        fundamental_flutter_hz,
        record_sha256,
        trace,
    })
}

/// Project one committed bench experiment across `Explorer`, `Lab`, or `Research`
/// while preserving `evidence_digest`, `selected_sample_idx`, `primary`, and `pinned`
/// identically across all three views.
pub fn project_depth_view(selection: &DepthSelection, depth: ViewDepth) -> Result<String, String> {
    let primary_summary = eval_bench_point(selection.primary)?;
    let pinned_summary = selection.pinned.map(eval_bench_point).transpose()?;

    // Authoritative invariant core digest (completely independent of `depth`).
    let evidence_core = json!({
        "primary": {
            "settings": selection.primary,
            "t99_s": primary_summary.t99_s,
            "elapsed_s": primary_summary.elapsed_s,
            "initial_flow_kg_s": primary_summary.initial_flow_kg_s,
            "excess_mass_kg": primary_summary.excess_mass_kg,
            "record_sha256": primary_summary.record_sha256
        },
        "pinned": pinned_summary.as_ref().map(|p| json!({
            "settings": selection.pinned,
            "t99_s": p.t99_s,
            "elapsed_s": p.elapsed_s,
            "initial_flow_kg_s": p.initial_flow_kg_s,
            "excess_mass_kg": p.excess_mass_kg,
            "record_sha256": p.record_sha256
        }))
    });
    let evidence_digest = canonical_digest(&evidence_core);

    let sample_count = primary_summary.trace.len();
    let clamped_idx = if sample_count == 0 {
        0
    } else {
        selection.selected_sample_idx.min(sample_count - 1)
    };
    let selected_sample = if sample_count > 0 {
        let row = primary_summary.trace[clamped_idx];
        json!({
            "index": clamped_idx,
            "time_ms": row[0] * 1000.0,
            "gauge_pressure_pa": row[1],
            "mass_flow_mg_s": row[2] * 1e6,
            "thrust_mn": row[3] * 1000.0
        })
    } else {
        Value::Null
    };

    let delta_block = pinned_summary.as_ref().map(|p| {
        let dt_ms = (primary_summary.t99_s - p.t99_s) * 1000.0;
        let df_mg_s = (primary_summary.initial_flow_kg_s - p.initial_flow_kg_s) * 1e6;
        let dm_mg = (primary_summary.excess_mass_kg - p.excess_mass_kg) * 1e6;
        let tie = dt_ms.abs() <= 1.0;
        json!({
            "delta_t99_ms": dt_ms,
            "delta_initial_flow_mg_s": df_mg_s,
            "delta_excess_mass_mg": dm_mg,
            "clock_tie_within_1ms": tie
        })
    });

    let view_payload = match depth {
        ViewDepth::Explorer => {
            let hint = if let Some(ref p) = pinned_summary {
                let dt_ms = (primary_summary.t99_s - p.t99_s) * 1000.0;
                let flow_ratio = primary_summary.initial_flow_kg_s / p.initial_flow_kg_s.max(1e-18);
                if dt_ms.abs() <= 1.0 && (flow_ratio - 1.0).abs() >= 0.25 {
                    "Photo finish! Both clocks arrived together, yet one chamber moved far more gas — tap the flow meter to see why."
                } else if dt_ms.abs() <= 1.0 {
                    "Neck-and-neck finish on the stopwatch."
                } else if dt_ms < 0.0 {
                    "The Circle chamber finished earlier than the pinned Square chamber."
                } else {
                    "The pinned Square chamber finished earlier than the Circle chamber."
                }
            } else {
                "Tap Pin to lock Square, then change chamber volume or opening to race Circle."
            };
            let max_flow = pinned_summary
                .as_ref()
                .map(|p| p.initial_flow_kg_s.max(primary_summary.initial_flow_kg_s))
                .unwrap_or(primary_summary.initial_flow_kg_s)
                .max(1e-18);
            json!({
                "mode": "explorer",
                "requires_reading": false,
                "requires_arithmetic": false,
                "circle_finish_ms": primary_summary.t99_s * 1000.0,
                "square_finish_ms": pinned_summary.as_ref().map(|p| p.t99_s * 1000.0),
                "circle_flow_bar_fraction": primary_summary.initial_flow_kg_s / max_flow,
                "square_flow_bar_fraction": pinned_summary.as_ref().map(|p| p.initial_flow_kg_s / max_flow),
                "hint": hint
            })
        }
        ViewDepth::Lab => {
            json!({
                "mode": "lab",
                "primary": {
                    "volume_ml": selection.primary[0],
                    "area_mm2": selection.primary[1],
                    "cd": selection.primary[2],
                    "overpressure_pa": selection.primary[3],
                    "t99_ms": primary_summary.t99_s * 1000.0,
                    "initial_flow_mg_s": primary_summary.initial_flow_kg_s * 1e6,
                    "excess_mass_mg": primary_summary.excess_mass_kg * 1e6
                },
                "pinned": pinned_summary.as_ref().map(|p| json!({
                    "volume_ml": selection.pinned.unwrap()[0],
                    "area_mm2": selection.pinned.unwrap()[1],
                    "cd": selection.pinned.unwrap()[2],
                    "overpressure_pa": selection.pinned.unwrap()[3],
                    "t99_ms": p.t99_s * 1000.0,
                    "initial_flow_mg_s": p.initial_flow_kg_s * 1e6,
                    "excess_mass_mg": p.excess_mass_kg * 1e6
                })),
                "signed_deltas": delta_block,
                "selected_sample": selected_sample
            })
        }
        ViewDepth::Research => {
            let mut table = Vec::with_capacity(sample_count);
            for (i, row) in primary_summary.trace.iter().enumerate() {
                table.push(json!({
                    "row": i,
                    "time_ms": row[0] * 1000.0,
                    "gauge_pressure_pa": row[1],
                    "mass_flow_mg_s": row[2] * 1e6,
                    "thrust_mn": row[3] * 1000.0
                }));
            }
            let effective_area_mm2 = selection.primary[1] * selection.primary[2];
            let replay_cmd = format!(
                "fart bench {} {} {} {}",
                selection.primary[0],
                selection.primary[1],
                selection.primary[2],
                selection.primary[3]
            );
            let worksheet_recipe = json!({
                "schema": "fart.worksheet/v1",
                "title": "research-view-export",
                "cells": [
                    {
                        "id": "primary",
                        "kind": "bench",
                        "volume_ml": selection.primary[0],
                        "area_mm2": selection.primary[1],
                        "cd": selection.primary[2],
                        "overpressure_pa": selection.primary[3]
                    }
                ]
            });
            json!({
                "mode": "research",
                "model_id": "continuum.rigid-isothermal-blowdown/v1",
                "solver": "adaptive 7/15 Gauss-Kronrod quadrature (QUADPACK DQK15, rtol=1e-8)",
                "mass_residual_kg": primary_summary.mass_residual_kg,
                "elapsed_error_estimate_s": primary_summary.elapsed_error_estimate_s,
                "identifiable_conductance_cd_a_mm2": effective_area_mm2,
                "primary_record_sha256": primary_summary.record_sha256,
                "pinned_record_sha256": pinned_summary.as_ref().map(|p| &p.record_sha256),
                "signed_deltas": delta_block,
                "selected_sample": selected_sample,
                "sample_table_rows": table,
                "reproduction_cli": replay_cmd,
                "worksheet_export": worksheet_recipe
            })
        }
    };

    Ok(json!({
        "schema": DEPTH_PROJECTION_SCHEMA,
        "depth": depth.as_str(),
        "evidence_digest": evidence_digest,
        "selected_sample_idx": clamped_idx,
        "prediction": selection.prediction,
        "revealed_sensors": selection.revealed_sensors,
        "view": view_payload,
        "invariant_contract": "Switching between explorer, lab, and research preserves evidence_digest, selected_sample_idx, primary, and pinned without rerunning physics."
    })
    .to_string())
}

/// Export a shareable, read-only "Trade a mystery" challenge comparing two runs
/// without mutating either original run (`docs/research/MISSIONS.md`).
pub fn create_mystery_recipe(
    run_a: [f64; 4],
    run_b: [f64; 4],
    released_sensor: &str,
) -> Result<String, String> {
    let sensor = match released_sensor.trim().to_ascii_lowercase().as_str() {
        "clock" | "flow" | "both" => released_sensor.trim().to_ascii_lowercase(),
        _ => return Err("released_sensor must be 'clock', 'flow', or 'both'".to_owned()),
    };
    let a = eval_bench_point(run_a)?;
    let b = eval_bench_point(run_b)?;
    let dt_ms = (a.t99_s - b.t99_s).abs() * 1000.0;
    let flow_rel = (a.initial_flow_kg_s - b.initial_flow_kg_s).abs()
        / a.initial_flow_kg_s.max(b.initial_flow_kg_s).max(1e-18);
    let cond_a = run_a[1] * run_a[2];
    let cond_b = run_b[1] * run_b[2];
    let geometry_differs = (run_a[1] - run_b[1]).abs() > 1e-6 || (run_a[2] - run_b[2]).abs() > 1e-6;
    let clock_tie = dt_ms <= 0.5;
    let both_tie_different_parts =
        clock_tie && flow_rel <= 1e-4 && geometry_differs && (cond_a - cond_b).abs() <= 1e-4;
    let ambiguous_under_sensor = match sensor.as_str() {
        "clock" => (clock_tie && flow_rel > 0.05) || both_tie_different_parts,
        "flow" => (flow_rel <= 1e-4 && dt_ms > 0.5) || both_tie_different_parts,
        "both" => both_tie_different_parts,
        _ => false,
    };
    let public_observations = match sensor.as_str() {
        "clock" => json!({
            "run_a_t99_ms": a.t99_s * 1000.0,
            "run_b_t99_ms": b.t99_s * 1000.0
        }),
        "flow" => json!({
            "run_a_initial_flow_mg_s": a.initial_flow_kg_s * 1e6,
            "run_b_initial_flow_mg_s": b.initial_flow_kg_s * 1e6
        }),
        _ => json!({
            "run_a_t99_ms": a.t99_s * 1000.0,
            "run_b_t99_ms": b.t99_s * 1000.0,
            "run_a_initial_flow_mg_s": a.initial_flow_kg_s * 1e6,
            "run_b_initial_flow_mg_s": b.initial_flow_kg_s * 1e6
        }),
    };
    let hidden_commitment = canonical_digest(&json!({
        "run_a": run_a,
        "run_b": run_b,
        "record_a": a.record_sha256,
        "record_b": b.record_sha256
    }));
    let mut recipe = json!({
        "schema": MYSTERY_RECIPE_SCHEMA,
        "released_sensor": sensor,
        "public_observations": public_observations,
        "need_another_instrument_valid": ambiguous_under_sensor,
        "hidden_commitment_sha256": hidden_commitment,
        "original_runs_mutated": false,
        "reveal_bundle": {
            "run_a": run_a,
            "run_b": run_b,
            "run_a_record_sha256": a.record_sha256,
            "run_b_record_sha256": b.record_sha256,
            "run_a_conductance_mm2": cond_a,
            "run_b_conductance_mm2": cond_b
        },
        "replay_instructions": "Pass this recipe offline to a partner; accept 'need_another_instrument' whenever need_another_instrument_valid is true."
    });
    let digest = canonical_digest(&recipe);
    if let Some(obj) = recipe.as_object_mut() {
        obj.insert("recipe_sha256".to_owned(), json!(digest));
    }
    Ok(recipe.to_string())
}

/// Build an A-B-B-A Freestyle duet score keeping musical spacing strictly
/// separate from the physical discharge time axis (`docs/research/MISSIONS.md`).
pub fn build_duet_pattern(
    run_a: [f64; 4],
    run_b: [f64; 4],
    pattern: &str,
    step_spacing_s: f64,
    observerless: bool,
) -> Result<String, String> {
    if !step_spacing_s.is_finite() || !(0.05..=5.0).contains(&step_spacing_s) {
        return Err("step_spacing_s must be finite in 0.05..=5.0 s".to_owned());
    }
    let tokens: Vec<char> = pattern
        .chars()
        .filter(|c| !matches!(c, '-' | ' ' | ','))
        .collect();
    if tokens.is_empty() || tokens.len() > 16 {
        return Err("duet pattern must contain 1..=16 A/B steps (e.g. 'A-B-B-A')".to_owned());
    }
    for &ch in &tokens {
        if ch != 'A' && ch != 'B' {
            return Err(format!(
                "invalid duet token '{}'; use only 'A' and 'B'",
                sanitize_token(&ch.to_string())
            ));
        }
    }
    let a = eval_bench_point(run_a)?;
    let b = eval_bench_point(run_b)?;
    let mut events = Vec::with_capacity(tokens.len());
    for (idx, &ch) in tokens.iter().enumerate() {
        let (label, sum) = if ch == 'A' { ("A", &a) } else { ("B", &b) };
        events.push(json!({
            "step": idx,
            "voice": label,
            "musical_onset_s": idx as f64 * step_spacing_s,
            "physical_t99_s": sum.t99_s,
            "fundamental_flutter_hz": if observerless { Value::Null } else { json!(sum.fundamental_flutter_hz) },
            "audio_emitted": !observerless,
            "source_record_sha256": sum.record_sha256
        }));
    }
    let mut doc = json!({
        "schema": DUET_SCORE_SCHEMA,
        "pattern": tokens.iter().collect::<String>(),
        "musical_spacing_s": step_spacing_s,
        "observerless": observerless,
        "audio_active": !observerless,
        "events": events,
        "separation_note": "Musical onset spacing is presentation choreography only and is strictly separate from physical discharge duration t99_s. Observerless cases emit no sound."
    });
    let digest = canonical_digest(&doc);
    if let Some(obj) = doc.as_object_mut() {
        obj.insert("score_sha256".to_owned(), json!(digest));
    }
    Ok(doc.to_string())
}

/// Offline searchable equation reference covering every governing equation in F.A.R.T. Lab.
pub fn search_equations(query: Option<&str>) -> String {
    let entries = vec![
        json!({
            "id": "eq.saint_venant_wantzel",
            "title": "Quasi-steady isentropic orifice mass flow (Saint-Venant-Wantzel)",
            "domain": "compressible-fluid-mechanics",
            "latex": r"\dot{m} = C_d A p_0 \sqrt{\frac{\gamma}{R T_0}} \Phi(r), \quad r = \max\!\left(\frac{p_b}{p_0}, \left(\frac{2}{\gamma+1}\right)^{\gamma/(\gamma-1)}\right)",
            "ascii": "mdot = Cd * A * p0 * sqrt(gamma / (R * T0)) * Phi(r)",
            "variables": ["Cd (dimensionless)", "A (m^2)", "p0 (Pa)", "pb (Pa)", "gamma (dimensionless)", "R (J/(kg*K))", "T0 (K)"],
            "validity_limits": "1D quasi-steady isentropic calorically perfect ideal gas; neglects vena-contracta Reynolds dependence and rarefied Knudsen effects.",
            "verification_anchor": "crates/fart-core/src/restriction.rs"
        }),
        json!({
            "id": "eq.rigid_isothermal_blowdown",
            "title": "Rigid isothermal reservoir blowdown clock",
            "domain": "thermodynamics",
            "latex": r"t_{99} = \frac{V}{C_d A \sqrt{R T_0}} \int_{p_{99}}^{p_0} \frac{dp}{p\,\sqrt{\gamma}\,\Phi(p_b/p)}",
            "ascii": "t99 = (V / (Cd * A * sqrt(R * T0))) * integral(dp / (p * sqrt(gamma) * Phi(pb / p)))",
            "variables": ["V (m^3)", "Cd*A (m^2)", "p0 (Pa)", "pb (Pa)", "T0 (K)"],
            "validity_limits": "Rigid fixed volume, ideal thermostat at constant T0, fixed effective conductance Cd*A; scaling depends only on V/(Cd*A).",
            "verification_anchor": "crates/fart-core/src/blowdown.rs"
        }),
        json!({
            "id": "eq.moving_boundary_first_law",
            "title": "Moving-boundary bellows first law with explicit p dV work",
            "domain": "thermodynamics",
            "latex": r"\frac{dU}{dt} = \dot{Q}_{\text{in}} - p\frac{dV}{dt} - \dot{m}_{\text{out}} h_0, \quad U = m c_v T, \quad h_0 = c_p T",
            "ascii": "dU/dt = Qdot_in - p*(dV/dt) - mdot_out * cp * T",
            "variables": ["U (J)", "Qdot_in (W)", "p (Pa)", "V(t) (m^3)", "mdot_out (kg/s)", "cp, cv (J/(kg*K))"],
            "validity_limits": "Spatially uniform ideal gas inside prescribed V(t); adiabatic sets Qdot_in=0, isothermal solves Qdot_in for dT/dt=0.",
            "verification_anchor": "crates/fart-core/src/bellows.rs"
        }),
        json!({
            "id": "eq.two_mass_coupled_modes",
            "title": "Coupled two-mass damped valve normal modes",
            "domain": "structural-dynamics",
            "latex": r"M \ddot{\mathbf{x}} + C \dot{\mathbf{x}} + K \mathbf{x} = \mathbf{F}(t), \quad \omega_{\pm}^2 = \frac{k_1+k_2+2k_c \pm \sqrt{(k_1-k_2)^2 + 4k_c^2}}{2m}",
            "ascii": "M*x'' + C*x' + K*x = F(t); exact 2x2 symmetric modal frequencies and Rayleigh/modal damping ratios",
            "variables": ["m (kg)", "k1, k2, kc (N/m)", "zeta (dimensionless)", "F(t) (N)"],
            "validity_limits": "Linearized small-displacement elastic restoring force around equilibrium; no contact-impact plasticity.",
            "verification_anchor": "crates/fart-core/src/acoustics.rs"
        }),
        json!({
            "id": "eq.aeroacoustic_multipole",
            "title": "Compact monopole, Curle dipole, and Lighthill quadrupole scaling",
            "domain": "aeroacoustics",
            "latex": r"p_{\text{mono}}(r,t) = \frac{\ddot{m}_{\text{eff}}(t - r/c_0)}{4\pi r}, \quad p_{\text{dip}} \sim \frac{\dot{F}}{4\pi c_0 r}, \quad p_{\text{quad}} \sim \rho_0 \frac{U_j^4 D}{c_0^2 r}",
            "ascii": "p_mono = d(mdot)/dt / (4*pi*r); p_dip ~ dF/dt / (4*pi*c0*r); p_quad ~ rho0 * Uj^4 * D / (c0^2 * r)",
            "variables": ["r (m)", "c0 (m/s)", "mdot (kg/s)", "F (N)", "Uj (m/s)", "D (m)"],
            "validity_limits": "Compact acoustic source (k*a << 1), free-field observer in quiescent uniform medium; zero radiation in vacuum.",
            "verification_anchor": "crates/fart-core/src/acoustics.rs"
        }),
        json!({
            "id": "eq.gharib_vortex_ring",
            "title": "Starting-jet formation number and Gharib vortex-ring pinch-off",
            "domain": "vortex-dynamics",
            "latex": r"\frac{L}{D} = \frac{1}{D}\int_0^T u_j(t)\,dt, \quad \Gamma_{\text{slug}} = \frac{1}{2}\int_0^T u_j(t)^2\,dt, \quad F_{\text{ring}} = \min\!\left(1, \frac{4}{L/D}\right)",
            "ascii": "L/D = (1/D) * integral(uj dt); Gamma_slug = 0.5 * integral(uj^2 dt); pinch-off around L/D ~ 4",
            "variables": ["L/D (dimensionless)", "uj (m/s)", "D (m)", "Gamma_slug (m^2/s)"],
            "validity_limits": "Incompressible slug-model approximation for axisymmetric starting jets; empirical pinch-off constant ~4.",
            "verification_anchor": "crates/fart-core/src/diagnostics.rs"
        }),
        json!({
            "id": "eq.parseval_bs1770",
            "title": "Parseval energy identity & ITU-R BS.1770-5 4x intersample true peak",
            "domain": "signal-processing",
            "latex": r"\frac{1}{N}\sum_{n=0}^{N-1} |w[n]x[n]|^2 = \frac{1}{N^2}\sum_{k=0}^{N-1} |X[k]|^2, \quad \text{TP}_{4\times} = \max_m |(h_{48} * x_{\uparrow 4})[m]|",
            "ascii": "mean(|w*x|^2) == sum(|X|^2)/N^2; 4x 48-tap polyphase Blackman-Harris sinc intersample peak",
            "variables": ["x[n] (FS)", "w[n] (periodic Hann)", "X[k] (DFT)", "h_48 (polyphase FIR)"],
            "validity_limits": "Digital full-scale PCM16 audio metering only; carries no physical SPL or hearing-exposure claim.",
            "verification_anchor": "crates/fart-core/src/spectrum.rs"
        }),
        json!({
            "id": "eq.four_clock_identifiability",
            "title": "Whitened log-time Gauss-Newton Jacobian & GUM uncertainty propagation",
            "domain": "inverse-problems",
            "latex": r"\tilde{J} = L^{-1} J, \quad \Sigma_y = L L^T, \quad \text{Cov}(\hat{\theta}) = (\tilde{J}^T \tilde{J})^{-1}, \quad u_c^2(f) = \nabla f^T \Sigma_\theta \nabla f",
            "ascii": "Cholesky whitening L^-1 * J, Householder QR least squares, Jacobi SVD null space, JCGM 100:2008 GUM",
            "variables": ["Sigma_y (covariance)", "L (Cholesky factor)", "J (Jacobian)", "theta (log-parameters)"],
            "validity_limits": "Local linearization around the fit; rank-deficient directions (e.g., A*Cd flat manifold) withhold finite marginal error bars.",
            "verification_anchor": "crates/fart-core/src/identifiability.rs"
        }),
        json!({
            "id": "eq.uneven_harmonic_wls",
            "title": "Uneven-timestamp multi-harmonic weighted least squares",
            "domain": "time-series-analysis",
            "latex": r"y(t_i) = c_0 + c_1 (t_i - t_{\text{ref}}) + \sum_{k=1}^{H}\left[a_k \cos\!\left(\frac{2\pi k (t_i - t_{\text{ref}})}{P}\right) + b_k \sin\!\left(\frac{2\pi k (t_i - t_{\text{ref}})}{P}\right)\right] + \varepsilon_i",
            "ascii": "y(t) = c0 + c1*(t - t_ref) + sum_k [a_k*cos(2*pi*k*(t - t_ref)/P) + b_k*sin(2*pi*k*(t - t_ref)/P)] solved via symmetric Jacobi eigendecomposition of weighted normal equations",
            "variables": ["t_i, t_ref (s or sol)", "P (period)", "H (harmonics)", "a_k, b_k (amplitudes)"],
            "validity_limits": "Linear model for known base period P; report gaps, condition number, and held-out lag-1 residual correlation.",
            "verification_anchor": "crates/fart-core/src/timeseries.rs"
        }),
        json!({
            "id": "eq.chan_parallel_variance",
            "title": "Chan-Golub-LeVeque parallel mergeable mean and variance",
            "domain": "streaming-statistics",
            "latex": r"M_{2,AB} = M_{2,A} + M_{2,B} + \delta^2 \frac{n_A n_B}{n_A + n_B}, \quad \delta = \bar{x}_B - \bar{x}_A",
            "ascii": "M2_AB = M2_A + M2_B + (mean_B - mean_A)^2 * (n_A * n_B) / (n_A + n_B)",
            "variables": ["n_A, n_B (counts)", "mean_A, mean_B", "M2_A, M2_B (sum of squared deviations)"],
            "validity_limits": "Exact algebraic merge across arbitrary partition splits and worker counts; sample variance uses denominator n-1.",
            "verification_anchor": "crates/fart-core/src/streaming.rs"
        }),
    ];

    let needle = query
        .map(|q| sanitize_token(q.trim()).to_ascii_lowercase())
        .filter(|q| !q.is_empty());
    let filtered: Vec<Value> = if let Some(ref q) = needle {
        entries
            .into_iter()
            .filter(|e| {
                let hay = format!(
                    "{} {} {} {} {}",
                    e["id"].as_str().unwrap_or(""),
                    e["title"].as_str().unwrap_or(""),
                    e["domain"].as_str().unwrap_or(""),
                    e["ascii"].as_str().unwrap_or(""),
                    e["validity_limits"].as_str().unwrap_or("")
                )
                .to_ascii_lowercase();
                hay.contains(q)
            })
            .collect()
    } else {
        entries
    };

    json!({
        "schema": EQUATION_REF_SCHEMA,
        "query": needle,
        "match_count": filtered.len(),
        "equations": filtered
    })
    .to_string()
}

fn canonical_digest(val: &Value) -> String {
    match to_canonical_json(val) {
        Ok(s) => sha256_hex(s.as_bytes()),
        Err(_) => sha256_hex(val.to_string().as_bytes()),
    }
}

fn parse_strict_json(raw: &str) -> Result<Value, String> {
    document(raw.as_bytes(), Limits::COMMAND)
        .map_err(|e| format!("invalid profile JSON: {} ({})", e.reason_code, e.path))
}

pub(crate) fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
    )
}

pub(crate) fn has_unsafe_text_char(c: char) -> bool {
    c.is_control() || is_bidi_control(c)
}

/// Strips control and bidirectional override characters from an untrusted token and truncates to 128 chars.
pub fn sanitize_token(raw: &str) -> String {
    raw.chars()
        .filter(|&c| !has_unsafe_text_char(c))
        .take(128)
        .collect()
}

fn check_allowed_keys(obj: &Map<String, Value>, allowed: &[&str]) -> Result<(), String> {
    for k in obj.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!("unknown profile field '{}'", sanitize_token(k)));
        }
    }
    Ok(())
}

fn req_str<'a>(obj: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    obj.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("missing or non-string field '{key}'"))
}

fn req_bounded_str(obj: &Map<String, Value>, key: &str, max_len: usize) -> Result<String, String> {
    let s = req_str(obj, key)?;
    if s.len() > max_len {
        return Err(format!("field '{key}' exceeds {max_len} bytes"));
    }
    if s.chars().any(has_unsafe_text_char) {
        return Err(format!(
            "field '{key}' must not contain control or BiDi characters"
        ));
    }
    Ok(s.to_owned())
}

fn req_safe_id(obj: &Map<String, Value>, key: &str) -> Result<String, String> {
    let s = req_str(obj, key)?;
    if s.len() > 48
        || !s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(format!(
            "field '{key}' must be 1..=48 lowercase ASCII alphanumeric/-/_ chars"
        ));
    }
    Ok(s.to_owned())
}

fn req_f64_in(obj: &Map<String, Value>, key: &str, lo: f64, hi: f64) -> Result<f64, String> {
    let v = obj
        .get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| format!("missing or non-numeric field '{key}'"))?;
    if !v.is_finite() || v < lo || v > hi {
        return Err(format!("field '{key}' must be finite in [{lo}, {hi}]"));
    }
    Ok(v)
}
