//! Service facades for Escape-Earth (`#103`) and What-If missions (`#104`)
//! emitting deterministic JSON, plain text, and screen-reader formats with
//! strict read-only `--no-joke` invariance.

pub use fart_core::missions::EscapeEarthConfig;
use fart_core::missions::{
    ComparisonRung, ContainmentRequest, FifteenKilotonRequest, PlanetBindingRequest,
    evaluate_containment_limit, evaluate_escape_earth, evaluate_fifteen_kiloton_gap,
    evaluate_planet_binding_budget,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Output format selector for mission CLI surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissionFormat {
    /// Machine-readable JSON (`fart.mission.../v1`).
    Json,
    /// Structured plain-text lab summary.
    Text,
    /// Single-line screen-reader accessible summary without box drawing.
    ScreenReader,
}

fn ladder_json(ladder: &[ComparisonRung]) -> Vec<Value> {
    ladder
        .iter()
        .map(|r| json!({"label": r.label, "value": r.value, "citation": r.citation}))
        .collect()
}

fn canonical_sha(val: &Value) -> String {
    let mut h = Sha256::new();
    h.update(val.to_string().as_bytes());
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// List available missions (`escape-earth`, `containment`, `15kt`, `planet-binding`).
pub fn mission_list(fmt: MissionFormat) -> String {
    match fmt {
        MissionFormat::Json => json!({
            "schema": "fart.mission-catalog/v1",
            "missions": [
                {"id": "escape-earth", "model_id": "mission.escape-earth-by-nozzle/v1", "summary": "Could a human with a nozzle fart into orbit or escape? (#103)"},
                {"id": "containment", "model_id": "mission.containment-limit/v1", "summary": "At what pressure does thin-wall containment fail? (#104)"},
                {"id": "15kt", "model_id": "mission.fifteen-kiloton-gap/v1", "summary": "Matching a 15-kiloton yield with expansion work (#104)"},
                {"id": "planet-binding", "model_id": "mission.planet-binding-budget/v1", "summary": "Gravitational binding energy vs Newtonian & relativistic nozzles (#104)"}
            ]
        })
        .to_string(),
        MissionFormat::Text => "\
F.A.R.T. Lab Mission Series (#103, #104):
  1. escape-earth   - Flagship nozzle orbital/escape sizing & gravity-turn ascent (#103)
  2. containment    - Thin-wall hoop stress & container burst boundary (#104)
  3. 15kt           - Stored isothermal expansion energy vs 15 kilotons TNT (#104)
  4. planet-binding - Planet gravitational binding energy & Lorentz gamma (#104)\n"
            .to_owned(),
        MissionFormat::ScreenReader => "Available missions: escape-earth (#103), containment, 15kt, planet-binding (#104).".to_owned(),
    }
}

/// Evaluate and format `mission.escape-earth-by-nozzle/v1` (#103).
pub fn render_escape_earth(
    cfg: &EscapeEarthConfig,
    fmt: MissionFormat,
    no_joke: bool,
) -> Result<String, String> {
    let rep = evaluate_escape_earth(cfg)?;
    let caption = if no_joke {
        None
    } else {
        Some(rep.humor_caption.clone())
    };
    let mut doc = json!({
        "schema": "fart.mission.escape-earth/v1",
        "model_id": rep.model_id,
        "origin": rep.config.origin,
        "target_mode": rep.config.target_mode,
        "composition": rep.config.composition,
        "payload_mass_kg": rep.config.payload_mass_kg,
        "source_temperature_k": rep.config.source_temperature_k,
        "source_pressure_pa": rep.config.source_pressure_pa,
        "ambient_pressure_pa": rep.config.ambient_pressure_pa,
        "nozzle_area_ratio": rep.config.nozzle_area_ratio,
        "stages": rep.config.stages,
        "structural_ratio_eps": rep.config.structural_ratio_eps,
        "molar_mass_kg_mol": rep.molar_mass_kg_mol,
        "gas_constant_j_kg_k": rep.gas_constant_j_kg_k,
        "gamma": rep.gamma,
        "cp_j_kg_k": rep.cp_j_kg_k,
        "ideal_exhaust_speed_m_s": rep.ideal_exhaust_speed_m_s,
        "ideal_isp_s": rep.ideal_isp_s,
        "nozzle_ve_m_s": rep.nozzle_ve_m_s,
        "nozzle_thrust_n": rep.nozzle_thrust_n,
        "nozzle_mass_flow_kg_s": rep.nozzle_mass_flow_kg_s,
        "payload_only_twr": rep.payload_only_twr,
        "nominal_delta_v_m_s": rep.nominal_delta_v_m_s,
        "ideal_ln_mass_ratio": rep.ideal_ln_mass_ratio,
        "ideal_log10_mass_ratio": rep.ideal_log10_mass_ratio,
        "single_stage_cutoff_ratio": rep.single_stage_cutoff_ratio,
        "staged_payload_ratio": rep.staged_payload_ratio,
        "required_gas_mass_kg": rep.required_gas_mass_kg,
        "log10_required_gas_mass_kg": rep.log10_required_gas_mass_kg,
        "ascent_gravity_loss_m_s": rep.ascent_gravity_loss_m_s,
        "ascent_drag_loss_m_s": rep.ascent_drag_loss_m_s,
        "ascent_max_q_pa": rep.ascent_max_q_pa,
        "ascent_orbit_achieved": rep.ascent_orbit_achieved,
        "verdict": rep.verdict,
        "prediction_log10_error": rep.prediction_log10_error,
        "comparison_ladder": ladder_json(&rep.comparison_ladder),
        "assumptions": rep.assumptions,
        "nonclaim": rep.nonclaim
    });
    let sha = canonical_sha(&doc);
    doc["physics_sha256"] = json!(sha);
    doc["humor_off"] = json!(no_joke);
    if let Some(c) = caption {
        doc["humor_caption"] = json!(c);
    }

    Ok(match fmt {
        MissionFormat::Json => doc.to_string(),
        MissionFormat::Text => {
            let mut s = format!(
                "MISSION: ESCAPE {} ({}, {})\n  v_e (ideal) = {:.2} m/s (Isp = {:.2} s), Thrust = {:.4} N, TWR = {:.4}\n  delta_v = {:.1} m/s, log10(MR) = {:.2}, Verdict: {}\n  Assumptions: {}\n",
                rep.config.origin.to_ascii_uppercase(),
                rep.config.composition,
                rep.config.target_mode,
                rep.ideal_exhaust_speed_m_s,
                rep.ideal_isp_s,
                rep.nozzle_thrust_n,
                rep.payload_only_twr,
                rep.nominal_delta_v_m_s,
                rep.ideal_log10_mass_ratio,
                rep.verdict,
                rep.assumptions,
            );
            if let Some(m) = rep.required_gas_mass_kg {
                s.push_str(&format!("  Required propellant mass: {:.3e} kg\n", m));
            }
            if !no_joke {
                s.push_str(&format!("  Note: {}\n", rep.humor_caption));
            }
            s.push_str(&format!("  Nonclaim: {}\n", rep.nonclaim));
            s
        }
        MissionFormat::ScreenReader => {
            let mut base = format!(
                "Escape {} mission with {} targeting {}: ideal exhaust speed {:.1} metres per second, specific impulse {:.1} seconds, thrust {:.3} newtons, log10 mass ratio {:.2}, verdict {}. Assumptions: {}.",
                rep.config.origin,
                rep.config.composition,
                rep.config.target_mode,
                rep.ideal_exhaust_speed_m_s,
                rep.ideal_isp_s,
                rep.nozzle_thrust_n,
                rep.ideal_log10_mass_ratio,
                rep.verdict,
                rep.assumptions
            );
            if !no_joke {
                base.push(' ');
                base.push_str(&rep.humor_caption);
            }
            base
        }
    })
}

/// Evaluate and format one of the What-If missions (`containment`, `15kt`, `planet-binding`).
pub fn render_what_if(
    id: &str,
    fmt: MissionFormat,
    no_joke: bool,
    predict: Option<f64>,
    body_override: Option<&str>,
    pressure_override: Option<f64>,
) -> Result<String, String> {
    match id {
        "containment" => {
            let mut req = ContainmentRequest {
                predict_stress_pa: predict,
                ..ContainmentRequest::default()
            };
            if let Some(p) = pressure_override {
                req.internal_pressure_pa = p;
            }
            let r = evaluate_containment_limit(&req)?;
            let mut doc = json!({
                "schema": "fart.mission.what-if/v1",
                "mission": "containment",
                "model_id": r.model_id,
                "hoop_stress_pa": r.hoop_stress_pa,
                "axial_stress_pa": r.axial_stress_pa,
                "burst_overpressure_pa": r.burst_overpressure_pa,
                "safety_factor": r.safety_factor,
                "verdict": r.verdict,
                "prediction_log10_error": r.prediction_log10_error,
                "comparison_ladder": ladder_json(&r.comparison_ladder),
                "nonclaim": r.nonclaim
            });
            let sha = canonical_sha(&doc);
            doc["physics_sha256"] = json!(sha);
            doc["humor_off"] = json!(no_joke);
            if !no_joke {
                doc["humor_caption"] = json!(r.humor_caption);
            }
            Ok(match fmt {
                MissionFormat::Json => doc.to_string(),
                MissionFormat::Text => format!(
                    "WHAT-IF CONTAINMENT LIMIT: hoop={:.1} Pa, burst={:.1} Pa, SF={:.2}, verdict={}{}\n",
                    r.hoop_stress_pa,
                    r.burst_overpressure_pa,
                    r.safety_factor,
                    r.verdict,
                    if no_joke {
                        String::new()
                    } else {
                        format!("\n  {}", r.humor_caption)
                    }
                ),
                MissionFormat::ScreenReader => format!(
                    "Containment mission: hoop stress {:.1} pascals, burst pressure {:.1} pascals, safety factor {:.2}, verdict {}.",
                    r.hoop_stress_pa, r.burst_overpressure_pa, r.safety_factor, r.verdict
                ),
            })
        }
        "15kt" => {
            let mut req = FifteenKilotonRequest {
                predict_energy_j: predict,
                ..FifteenKilotonRequest::default()
            };
            if let Some(p) = pressure_override {
                req.overpressure_pa = p;
            }
            let r = evaluate_fifteen_kiloton_gap(&req)?;
            let mut doc = json!({
                "schema": "fart.mission.what-if/v1",
                "mission": "15kt",
                "model_id": r.model_id,
                "expansion_work_j": r.expansion_work_j,
                "target_energy_j": r.target_energy_j,
                "gap_decades": r.gap_decades,
                "volume_needed_at_300bar_m3": r.volume_needed_at_300bar_m3,
                "redlich_kwong_z": r.redlich_kwong_z,
                "verdict": r.verdict,
                "prediction_log10_error": r.prediction_log10_error,
                "comparison_ladder": ladder_json(&r.comparison_ladder),
                "nonclaim": r.nonclaim
            });
            let sha = canonical_sha(&doc);
            doc["physics_sha256"] = json!(sha);
            doc["humor_off"] = json!(no_joke);
            if !no_joke {
                doc["humor_caption"] = json!(r.humor_caption);
            }
            Ok(match fmt {
                MissionFormat::Json => doc.to_string(),
                MissionFormat::Text => format!(
                    "WHAT-IF 15 KT YIELD GAP: work={:.3e} J, target={:.3e} J, gap={:.2} decades, 300-bar vol={:.1} m^3, Z={:.5}{}\n",
                    r.expansion_work_j,
                    r.target_energy_j,
                    r.gap_decades,
                    r.volume_needed_at_300bar_m3,
                    r.redlich_kwong_z,
                    if no_joke {
                        String::new()
                    } else {
                        format!("\n  {}", r.humor_caption)
                    }
                ),
                MissionFormat::ScreenReader => format!(
                    "Fifteen kiloton gap mission: expansion work {:.3e} joules versus {:.3e} joules, {:.2} orders of magnitude gap, required 300 bar volume {:.0} cubic metres.",
                    r.expansion_work_j,
                    r.target_energy_j,
                    r.gap_decades,
                    r.volume_needed_at_300bar_m3
                ),
            })
        }
        "planet-binding" => {
            let req = PlanetBindingRequest {
                target_body: body_override.unwrap_or("earth").to_owned(),
                ..PlanetBindingRequest::default()
            };
            let r = evaluate_planet_binding_budget(&req)?;
            let mut doc = json!({
                "schema": "fart.mission.what-if/v1",
                "mission": "planet-binding",
                "model_id": r.model_id,
                "binding_energy_j": r.binding_energy_j,
                "naive_newtonian_speed_m_s": r.naive_newtonian_speed_m_s,
                "newtonian_beta_ratio": r.newtonian_beta_ratio,
                "required_lorentz_gamma": r.required_lorentz_gamma,
                "ordinary_kinetic_energy_j": r.ordinary_kinetic_energy_j,
                "gap_decades": r.gap_decades,
                "verdict": r.verdict,
                "comparison_ladder": ladder_json(&r.comparison_ladder),
                "nonclaim": r.nonclaim
            });
            let sha = canonical_sha(&doc);
            doc["physics_sha256"] = json!(sha);
            doc["humor_off"] = json!(no_joke);
            if !no_joke {
                doc["humor_caption"] = json!(r.humor_caption);
            }
            Ok(match fmt {
                MissionFormat::Json => doc.to_string(),
                MissionFormat::Text => format!(
                    "WHAT-IF PLANET BINDING: U={:.3e} J, v_newton/c={:.3e}, gamma={:.3e}, gap={:.2} decades, verdict={}{}\n",
                    r.binding_energy_j,
                    r.newtonian_beta_ratio,
                    r.required_lorentz_gamma,
                    r.gap_decades,
                    r.verdict,
                    if no_joke {
                        String::new()
                    } else {
                        format!("\n  {}", r.humor_caption)
                    }
                ),
                MissionFormat::ScreenReader => format!(
                    "Planet binding budget mission: binding energy {:.3e} joules, Newtonian speed {:.3e} c, relativistic Lorentz gamma {:.3e}, verdict {}.",
                    r.binding_energy_j, r.newtonian_beta_ratio, r.required_lorentz_gamma, r.verdict
                ),
            })
        }
        other => Err(format!(
            "unknown what-if mission `{other}`; use containment, 15kt, or planet-binding"
        )),
    }
}

const ESCAPE_OVERLAY_PRESETS: [&str; 5] =
    ["cold-gas", "methalox", "ntr-h2", "lunar", "silt-moonlet"];
const WHATIF_OVERLAY_PRESETS: [&str; 3] = ["containment", "15kt", "planet-binding"];

/// Number of built-in Escape-Earth overlay entries for interactive terminals.
pub fn builtin_escape_overlay_count() -> usize {
    ESCAPE_OVERLAY_PRESETS.len()
}

/// Number of built-in What-If overlay entries for interactive terminals.
pub fn builtin_whatif_overlay_count() -> usize {
    WHATIF_OVERLAY_PRESETS.len()
}

/// Format a concise single-line Escape-Earth summary for TUI overlay `index`.
pub fn escape_overlay_line(index: usize) -> Option<String> {
    let preset = ESCAPE_OVERLAY_PRESETS.get(index)?;
    let cfg = EscapeEarthConfig::from_variant(preset).ok()?;
    let rep = evaluate_escape_earth(&cfg).ok()?;
    let gas_str = rep
        .required_gas_mass_kg
        .map(|m| format!("{m:.2e} kg"))
        .unwrap_or_else(|| "unbounded".to_owned());
    Some(format!(
        "{preset} ({}/{}) Isp={:.1} s  TWR={:.3}  prop={gas_str}  [{}]",
        rep.config.origin,
        rep.config.target_mode,
        rep.ideal_isp_s,
        rep.payload_only_twr,
        rep.verdict
    ))
}

/// Format a concise single-line What-If summary for TUI overlay `index`.
pub fn whatif_overlay_line(index: usize) -> Option<String> {
    match *WHATIF_OVERLAY_PRESETS.get(index)? {
        "containment" => {
            let r = evaluate_containment_limit(&ContainmentRequest::default()).ok()?;
            Some(format!(
                "containment: hoop={:.1} Pa  burst={:.0} Pa  SF={:.2}x  [{}]",
                r.hoop_stress_pa, r.burst_overpressure_pa, r.safety_factor, r.verdict
            ))
        }
        "15kt" => {
            let r = evaluate_fifteen_kiloton_gap(&FifteenKilotonRequest::default()).ok()?;
            Some(format!(
                "15kt: work={:.2e} J  gap={:.2} decades  300bar={:.1} m3  Z={:.4}",
                r.expansion_work_j, r.gap_decades, r.volume_needed_at_300bar_m3, r.redlich_kwong_z
            ))
        }
        "planet-binding" => {
            let r = evaluate_planet_binding_budget(&PlanetBindingRequest::default()).ok()?;
            Some(format!(
                "planet-binding: U={:.2e} J  v_N/c={:.2e}  gamma={:.2e}  [{}]",
                r.binding_energy_j, r.newtonian_beta_ratio, r.required_lorentz_gamma, r.verdict
            ))
        }
        _ => None,
    }
}
