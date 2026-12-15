//! Native Rust coupled-blowdown (`walk`) and Reference Pfft (`reference`)
//! service adapters supporting text, JSON, JSONL, and CSV output formats.

use fart_core::blowdown::{AccuracyEvidence, BlowdownResult, simulate_accurate, simulate_legacy};
use fart_core::rp1::{
    AVOGADRO_PER_MOL, BOLTZMANN_J_PER_K, DELTA_NU_CS_HZ, PLANCK_J_S, RP1_AMBIENT_PRESSURE_PA,
    RP1_AMBIENT_TEMP_K, RP1_PROFILE_ID, SI_BROCHURE_VERSION, SPEED_OF_LIGHT_M_PER_S,
    evaluate_rp1_definition,
};
pub use fart_domain::blowdown::AccuracyOptions;
use fart_domain::blowdown::{BlowdownConfig, BlowdownError};
use fart_domain::restriction::{Area, AreaCompliance, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};
use serde_json::{Map, Value, json};

use crate::json::{Limits, document};
use crate::presentation::human_number;
use crate::{Diagnostic, MAX_INPUT_BYTES};

/// Walk request schema shared with the Go oracle.
pub const WALK_REQUEST_SCHEMA: &str = "fart.walk-case/v0alpha1";
/// Walk report schema shared with the Go oracle.
pub const WALK_REPORT_SCHEMA: &str = "fart.walk-report/v0alpha1";
/// Native coupled-blowdown implementation revision.
pub const WALK_SIMULATE_REVISION: &str = "rust-walk/v0alpha1";
/// Native adaptive coupled-blowdown implementation revision.
pub const WALK_REFINE_REVISION: &str = "rust-walk-refine/v0alpha1";

/// Typed coupled-blowdown service report.
#[derive(Clone, Debug)]
pub struct WalkReport {
    operation: &'static str,
    revision: &'static str,
    outcome: Result<(Box<BlowdownResult>, Option<AccuracyEvidence>), Diagnostic>,
}

impl WalkReport {
    /// Whether the blowdown calculation succeeded.
    pub fn is_predicted(&self) -> bool {
        self.outcome.is_ok()
    }

    /// Inspect the computed result or refusal.
    pub fn outcome(&self) -> Result<(&BlowdownResult, Option<&AccuracyEvidence>), &Diagnostic> {
        match &self.outcome {
            Ok((res, acc)) => Ok((res.as_ref(), acc.as_ref())),
            Err(diag) => Err(diag),
        }
    }

    /// Render the structured JSON report without a trailing newline.
    pub fn to_json(&self) -> String {
        match &self.outcome {
            Ok((res, acc)) => {
                let sig = &res.signature;
                let mut report = json!({
                    "schema": WALK_REPORT_SCHEMA,
                    "status": "predicted",
                    "operation": self.operation,
                    "implementation_revision": self.revision,
                    "stop": res.stop.as_str(),
                    "elapsed_s": res.elapsed_s,
                    "steps": res.steps,
                    "mass_out_kg": res.mass_out_kg,
                    "enthalpy_out_j": res.enthalpy_out_j,
                    "heat_in_j": res.heat_in_j,
                    "impulse_n_s": res.impulse_n_s,
                    "recoil_impulse_n_s": res.recoil_impulse_n_s,
                    "initial": {
                        "mass_kg": res.initial.total_mass_kg,
                        "pressure_pa": res.initial.pressure_pa,
                        "temperature_k": res.initial.temperature_k,
                        "internal_energy_j": res.initial.internal_energy_j
                    },
                    "final": {
                        "mass_kg": res.final_summary.total_mass_kg,
                        "pressure_pa": res.final_summary.pressure_pa,
                        "temperature_k": res.final_summary.temperature_k,
                        "internal_energy_j": res.final_summary.internal_energy_j
                    },
                    "signature": {
                        "equivalent_diameter_m": sig.equivalent_diameter_m,
                        "stroke_length_m": sig.stroke_length_m,
                        "formation_number": sig.formation_number,
                        "choked_occurred": sig.choked_occurred,
                        "initial_pressure_ratio": sig.initial_pressure_ratio,
                        "critical_pressure_ratio": sig.critical_pressure_ratio,
                        "peak_exit_mach": sig.peak_exit_mach,
                        "heat_capacity_ratio": sig.heat_capacity_ratio,
                        "discharge_coefficient": sig.discharge_coefficient,
                        "compliance_number": sig.compliance_number,
                        "area_expansion_ratio": sig.area_expansion_ratio,
                        "dimensionless_duration": sig.dimensionless_duration
                    },
                    "ledgers": {
                        "mass_residual_kg": res.ledgers.mass_residual_kg,
                        "energy_residual_j": res.ledgers.energy_residual_j,
                        "impulse_residual_n_s": res.ledgers.impulse_residual_n_s
                    }
                });
                if let Some(ev) = acc {
                    report["accuracy"] = json!({
                        "evaluations": ev.evaluations,
                        "accepted_intervals": ev.accepted_intervals,
                        "refinements": ev.refinements,
                        "tolerance_satisfied": ev.tolerance_satisfied,
                        "discharge_complete": ev.discharge_complete,
                        "estimates": {
                            "time_error_s": ev.estimated_time_error_s,
                            "impulse_error_n_s": ev.estimated_impulse_error_n_s,
                            "stroke_error_m": ev.estimated_stroke_error_m,
                            "requested_time_tolerance_s": ev.requested_time_tolerance_s
                        }
                    });
                }
                report.to_string()
            }
            Err(diag) => json!({
                "schema": WALK_REPORT_SCHEMA,
                "status": "invalid",
                "operation": self.operation,
                "implementation_revision": self.revision,
                "diagnostics": [{
                    "code": diag.code,
                    "stage": diag.stage,
                    "path": diag.path,
                    "reason_code": diag.reason_code
                }]
            })
            .to_string(),
        }
    }

    /// Render the history samples as CSV (or refusal text on failure).
    pub fn to_csv(&self) -> String {
        match &self.outcome {
            Ok((res, _)) => {
                let mut out = String::from(
                    "time_s,mass_kg,pressure_pa,temperature_k,mass_flow_kg_per_s,exit_speed_m_per_s,thrust_n,regime\n",
                );
                for s in &res.samples {
                    out.push_str(&format!(
                        "{},{},{},{},{},{},{},{}\n",
                        s.time_s,
                        s.mass_kg,
                        s.pressure_pa,
                        s.temperature_k,
                        s.mass_flow_kg_per_s,
                        s.exit_speed_m_per_s,
                        s.thrust_n,
                        s.regime.name()
                    ));
                }
                out
            }
            Err(diag) => format!(
                "walk {} failed: {} {} at {}\n",
                self.operation,
                diag.code,
                diag.reason_code,
                sanitize_diag_path(&diag.path)
            ),
        }
    }

    /// Render one JSONL line per history sample (or a single refusal JSON line).
    pub fn to_jsonl(&self) -> String {
        match &self.outcome {
            Ok((res, _)) => {
                let mut out = String::new();
                for s in &res.samples {
                    out.push_str(
                        &json!({
                            "time_s": s.time_s,
                            "mass_kg": s.mass_kg,
                            "pressure_pa": s.pressure_pa,
                            "temperature_k": s.temperature_k,
                            "mass_flow_kg_per_s": s.mass_flow_kg_per_s,
                            "exit_speed_m_per_s": s.exit_speed_m_per_s,
                            "thrust_n": s.thrust_n,
                            "regime": s.regime.name()
                        })
                        .to_string(),
                    );
                    out.push('\n');
                }
                out
            }
            Err(_) => self.to_json() + "\n",
        }
    }

    /// Render concise human-readable text output.
    pub fn to_text(&self) -> String {
        match &self.outcome {
            Ok((res, acc)) => {
                let mut out = format!(
                    "Coupled blowdown ({})\n\nStop: {}\nElapsed: {} s\nSteps: {}\nMass out: {} kg\nImpulse: {} N s\nChoked occurred: {}\n",
                    self.operation,
                    res.stop.as_str(),
                    human_number(res.elapsed_s),
                    res.steps,
                    human_number(res.mass_out_kg),
                    human_number(res.impulse_n_s),
                    res.signature.choked_occurred,
                );
                if let Some(ld) = res.signature.formation_number {
                    out.push_str(&format!("L/D: {}\n", human_number(ld)));
                }
                if let Some(ev) = acc {
                    out.push_str(&format!(
                        "Estimated time error: {} s\nDischarge complete: {}\nEvaluations: {}\n",
                        human_number(ev.estimated_time_error_s),
                        ev.discharge_complete,
                        ev.evaluations
                    ));
                }
                out
            }
            Err(diag) => format!(
                "walk {} failed: {} {} at {}\n",
                self.operation,
                diag.code,
                diag.reason_code,
                sanitize_diag_path(&diag.path)
            ),
        }
    }
}

/// Run the native Rust legacy coupled-blowdown simulator on a `fart.walk-case/v0alpha1` JSON document.
pub fn simulate_walk(data: &[u8]) -> WalkReport {
    let outcome = parse_walk_config(data).and_then(|cfg| {
        simulate_legacy(&cfg)
            .map(|r| (Box::new(r), None))
            .map_err(blowdown_diag)
    });
    WalkReport {
        operation: "simulate",
        revision: WALK_SIMULATE_REVISION,
        outcome,
    }
}

/// Run the native Rust regularized adaptive coupled-blowdown integrator (`walk refine`).
pub fn refine_walk(data: &[u8], options: AccuracyOptions) -> WalkReport {
    let outcome = parse_walk_config(data).and_then(|cfg| {
        simulate_accurate(&cfg, options)
            .map(|(r, ev)| (Box::new(r), Some(ev)))
            .map_err(blowdown_diag)
    });
    WalkReport {
        operation: "refine",
        revision: WALK_REFINE_REVISION,
        outcome,
    }
}

/// Inspect the biology-neutral `ref:rp1:v1` Reference Pfft definition event.
pub fn inspect_reference_pfft_json() -> Result<Value, BlowdownError> {
    let (res, ev, coords) = evaluate_rp1_definition()?;
    Ok(json!({
        "schema": "fart.reference-pfft-profile/v1",
        "profile_id": RP1_PROFILE_ID,
        "record_kind": "definition-event",
        "non_normative": true,
        "si_constants": {
            "source": SI_BROCHURE_VERSION,
            "delta_nu_cs_hz": DELTA_NU_CS_HZ,
            "speed_of_light_m_per_s": SPEED_OF_LIGHT_M_PER_S,
            "planck_j_s": PLANCK_J_S,
            "boltzmann_j_per_k": BOLTZMANN_J_PER_K,
            "avogadro_per_mol": AVOGADRO_PER_MOL
        },
        "conventional_exterior": {
            "ambient_pressure_pa": RP1_AMBIENT_PRESSURE_PA,
            "ambient_temperature_k": RP1_AMBIENT_TEMP_K
        },
        "definition_account": {
            "elapsed_s": res.elapsed_s,
            "mass_out_kg": res.mass_out_kg,
            "impulse_n_s": res.impulse_n_s,
            "enthalpy_out_j": res.enthalpy_out_j,
            "formation_number": res.signature.formation_number,
            "tolerance_satisfied": ev.tolerance_satisfied,
            "discharge_complete": ev.discharge_complete
        },
        "si_coordinates": {
            "time_coordinate": coords.time,
            "length_coordinate": coords.length,
            "mass_coordinate": coords.mass,
            "energy_coordinate": coords.energy,
            "temperature_coordinate": coords.temperature,
            "pressure_coordinate": coords.pressure
        }
    }))
}

fn blowdown_diag(err: BlowdownError) -> Diagnostic {
    Diagnostic::new("model", "/", err.reason())
}

fn parse_walk_config(data: &[u8]) -> Result<BlowdownConfig, Diagnostic> {
    if data.len() > MAX_INPUT_BYTES {
        return Err(Diagnostic::new("input", "/", "input_too_large"));
    }
    let doc = document(data, Limits::RESERVOIR)?;
    let root = doc
        .as_object()
        .ok_or_else(|| Diagnostic::new("schema", "/", "document_shape_invalid"))?;
    reject_unknown_keys(
        root,
        &[
            "schema",
            "model",
            "quantity_system",
            "law_context",
            "closure",
            "reservoir",
            "restriction",
            "step",
            "branch",
            "expected_witness",
        ],
        "",
    )?;
    let schema = req_str(root, "schema", "/schema")?;
    if schema != WALK_REQUEST_SCHEMA {
        return Err(Diagnostic::new("schema", "/schema", "unsupported_schema"));
    }
    let model_obj = req_obj(root, "model", "/model")?;
    reject_unknown_keys(model_obj, &["id", "version"], "/model")?;
    let mid = req_str(model_obj, "id", "/model/id")?;
    let mver = req_str(model_obj, "version", "/model/version")?;
    if mid != "continuum.quasi-steady-coupled-blowdown" || mver != "v0alpha1" {
        return Err(Diagnostic::new(
            "model",
            "/model",
            "unsupported_model_revision",
        ));
    }
    let qs = req_str(root, "quantity_system", "/quantity_system")?;
    if qs != "si" {
        return Err(Diagnostic::new(
            "schema",
            "/quantity_system",
            "unsupported_quantity_system",
        ));
    }
    if let Some(branch_val) = root.get("branch") {
        let branch_obj = branch_val
            .as_object()
            .ok_or_else(|| Diagnostic::new("schema", "/branch", "invalid_type"))?;
        reject_unknown_keys(branch_obj, &["prescribed_area_m2"], "/branch")?;
        let area_val = branch_obj.get("prescribed_area_m2").ok_or_else(|| {
            Diagnostic::new("schema", "/branch/prescribed_area_m2", "missing_member")
        })?;
        let area = area_val.as_f64().ok_or_else(|| {
            Diagnostic::new("schema", "/branch/prescribed_area_m2", "invalid_type")
        })?;
        Area::new(area)
            .map_err(|_| Diagnostic::new("model", "/branch/prescribed_area_m2", "invalid_area"))?;
    }
    if let Some(witness_val) = root.get("expected_witness") {
        let witness = witness_val
            .as_str()
            .ok_or_else(|| Diagnostic::new("schema", "/expected_witness", "invalid_type"))?;
        if witness.len() != 64
            || !witness
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Diagnostic::new(
                "schema",
                "/expected_witness",
                "invalid_expected_witness",
            ));
        }
    }
    if let Some(law_val) = root.get("law_context") {
        let law_obj = law_val
            .as_object()
            .ok_or_else(|| Diagnostic::new("schema", "/law_context", "invalid_type"))?;
        reject_unknown_keys(law_obj, &["id", "version"], "/law_context")?;
        let law_id = req_str(law_obj, "id", "/law_context/id")?;
        let law_ver = req_str(law_obj, "version", "/law_context/version")?;
        if law_ver.is_empty() {
            return Err(Diagnostic::new(
                "schema",
                "/law_context/version",
                "exact_law_revision_required",
            ));
        }
        if law_id != "earth.continuum.si" || law_ver != "v0alpha1" {
            let known_non_earth = matches!(
                (law_id, law_ver),
                ("conformance.relation.atemporal", "v0alpha1")
                    | ("conformance.observerless.minimal", "v0alpha1")
                    | ("conformance.nonconserving.minimal", "v0alpha1")
                    | ("conformance.recurrence-free.minimal", "v0alpha1")
                    | ("conformance.no-implicit-bridge.minimal", "v0alpha1")
            );
            return Err(if known_non_earth {
                Diagnostic::new("model", "/law_context", "incompatible_law_context")
            } else {
                Diagnostic::new("schema", "/law_context", "unresolved_law_context")
            });
        }
    }
    let closure = match req_str(root, "closure", "/closure")? {
        "rigid-adiabatic" => Closure::RigidAdiabatic,
        "rigid-isothermal" => Closure::RigidIsothermal,
        _ => return Err(Diagnostic::new("schema", "/closure", "unsupported_closure")),
    };
    let res_obj = req_obj(root, "reservoir", "/reservoir")?;
    reject_unknown_keys(
        res_obj,
        &["volume_m3", "temperature_k", "components"],
        "/reservoir",
    )?;
    let vol = Volume::new(req_f64(res_obj, "volume_m3", "/reservoir/volume_m3")?)
        .map_err(|e| Diagnostic::new("model", "/reservoir/volume_m3", e.reason()))?;
    let temp = Temperature::new(req_f64(
        res_obj,
        "temperature_k",
        "/reservoir/temperature_k",
    )?)
    .map_err(|e| Diagnostic::new("model", "/reservoir/temperature_k", e.reason()))?;
    let comps_val = res_obj
        .get("components")
        .and_then(Value::as_array)
        .ok_or_else(|| Diagnostic::new("schema", "/reservoir/components", "missing_member"))?;
    let mut comps = Vec::with_capacity(comps_val.len());
    for (idx, item) in comps_val.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| Diagnostic::new("schema", "/reservoir/components", "invalid_type"))?;
        reject_unknown_keys(
            obj,
            &[
                "id",
                "mass_kg",
                "specific_gas_constant_j_per_kg_k",
                "isochoric_heat_capacity_j_per_kg_k",
            ],
            &format!("/reservoir/components/{idx}"),
        )?;
        let id = req_str(obj, "id", "/reservoir/components")?;
        let m = Mass::new(req_f64(obj, "mass_kg", "/reservoir/components")?).map_err(|e| {
            Diagnostic::new("model", &format!("/reservoir/components/{idx}"), e.reason())
        })?;
        let r = SpecificGasConstant::new(req_f64(
            obj,
            "specific_gas_constant_j_per_kg_k",
            "/reservoir/components",
        )?)
        .map_err(|e| {
            Diagnostic::new("model", &format!("/reservoir/components/{idx}"), e.reason())
        })?;
        let cv = IsochoricHeatCapacity::new(req_f64(
            obj,
            "isochoric_heat_capacity_j_per_kg_k",
            "/reservoir/components",
        )?)
        .map_err(|e| {
            Diagnostic::new("model", &format!("/reservoir/components/{idx}"), e.reason())
        })?;
        comps.push(
            Component::new(id, m, r, cv)
                .map_err(|e| Diagnostic::new("model", "/reservoir/components", e.reason()))?,
        );
    }
    let state = ReservoirState::new(comps, vol, temp)
        .map_err(|e| Diagnostic::new("model", "/reservoir", e.reason()))?;

    let rest_obj = req_obj(root, "restriction", "/restriction")?;
    reject_unknown_keys(
        rest_obj,
        &["back_pressure_pa", "discharge_coefficient", "area"],
        "/restriction",
    )?;
    let back = Pressure::new(req_f64(
        rest_obj,
        "back_pressure_pa",
        "/restriction/back_pressure_pa",
    )?)
    .map_err(|e| Diagnostic::new("model", "/restriction/back_pressure_pa", e.reason()))?;
    let cd = DischargeCoefficient::new(req_f64(
        rest_obj,
        "discharge_coefficient",
        "/restriction/discharge_coefficient",
    )?)
    .map_err(|e| Diagnostic::new("model", "/restriction/discharge_coefficient", e.reason()))?;
    let area_obj = req_obj(rest_obj, "area", "/restriction/area")?;
    let area_law = match req_str(area_obj, "law", "/restriction/area/law")? {
        "prescribed" => {
            reject_unknown_keys(area_obj, &["law", "prescribed_m2"], "/restriction/area")?;
            let a = Area::new(req_f64(
                area_obj,
                "prescribed_m2",
                "/restriction/area/prescribed_m2",
            )?)
            .map_err(|e| Diagnostic::new("model", "/restriction/area/prescribed_m2", e.reason()))?;
            AreaLaw::prescribed(a)
        }
        "linear-compliance" => {
            reject_unknown_keys(
                area_obj,
                &["law", "prescribed_m2", "compliance_m2_per_pa", "maximum_m2"],
                "/restriction/area",
            )?;
            let a0 = Area::new(req_f64(
                area_obj,
                "prescribed_m2",
                "/restriction/area/prescribed_m2",
            )?)
            .map_err(|e| Diagnostic::new("model", "/restriction/area/prescribed_m2", e.reason()))?;
            let c = AreaCompliance::new(req_f64(
                area_obj,
                "compliance_m2_per_pa",
                "/restriction/area/compliance_m2_per_pa",
            )?)
            .map_err(|e| {
                Diagnostic::new(
                    "model",
                    "/restriction/area/compliance_m2_per_pa",
                    e.reason(),
                )
            })?;
            let amax = Area::new(req_f64(
                area_obj,
                "maximum_m2",
                "/restriction/area/maximum_m2",
            )?)
            .map_err(|e| Diagnostic::new("model", "/restriction/area/maximum_m2", e.reason()))?;
            AreaLaw::linear_compliance(a0, c, amax)
                .map_err(|e| Diagnostic::new("model", "/restriction/area", e.reason()))?
        }
        _ => {
            return Err(Diagnostic::new(
                "schema",
                "/restriction/area/law",
                "unsupported_area_law",
            ));
        }
    };

    let step_obj = req_obj(root, "step", "/step")?;
    reject_unknown_keys(
        step_obj,
        &[
            "max_withdrawal_fraction_per_step",
            "max_steps",
            "max_time_s",
        ],
        "/step",
    )?;
    let max_frac = req_f64(
        step_obj,
        "max_withdrawal_fraction_per_step",
        "/step/max_withdrawal_fraction_per_step",
    )?;
    let max_steps_u64 = step_obj
        .get("max_steps")
        .and_then(Value::as_u64)
        .ok_or_else(|| Diagnostic::new("schema", "/step/max_steps", "invalid_type"))?;
    let max_steps = usize::try_from(max_steps_u64)
        .map_err(|_| Diagnostic::new("model", "/step/max_steps", "invalid_step_policy"))?;
    let max_time = match step_obj.get("max_time_s") {
        None => 0.0,
        Some(v) => v
            .as_f64()
            .ok_or_else(|| Diagnostic::new("schema", "/step/max_time_s", "invalid_type"))?,
    };

    BlowdownConfig::new(
        state, closure, back, area_law, cd, max_frac, max_steps, max_time,
    )
    .map_err(blowdown_diag)
}

fn sanitize_diag_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len().min(256));
    for ch in path.chars() {
        if out.len() >= 256 {
            out.push_str("...");
            break;
        }
        let code = ch as u32;
        let is_bidi = matches!(
            code,
            0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069
        );
        if ch.is_control() || is_bidi || !ch.is_ascii() {
            for esc in ch.escape_default() {
                out.push(esc);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn reject_unknown_keys(
    map: &Map<String, Value>,
    allowed: &[&str],
    prefix: &str,
) -> Result<(), Diagnostic> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            let escaped = key.replace('~', "~0").replace('/', "~1");
            let path = if prefix.is_empty() {
                format!("/{escaped}")
            } else {
                format!("{prefix}/{escaped}")
            };
            return Err(Diagnostic::new("schema", &path, "unknown_member"));
        }
    }
    Ok(())
}

fn req_obj<'a>(
    map: &'a Map<String, Value>,
    key: &str,
    path: &str,
) -> Result<&'a Map<String, Value>, Diagnostic> {
    map.get(key)
        .and_then(Value::as_object)
        .ok_or_else(|| Diagnostic::new("schema", path, "missing_member"))
}

fn req_str<'a>(map: &'a Map<String, Value>, key: &str, path: &str) -> Result<&'a str, Diagnostic> {
    map.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| Diagnostic::new("schema", path, "missing_member"))
}

fn req_f64(map: &Map<String, Value>, key: &str, path: &str) -> Result<f64, Diagnostic> {
    map.get(key)
        .and_then(Value::as_f64)
        .ok_or_else(|| Diagnostic::new("schema", path, "missing_member"))
}
