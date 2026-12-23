//! Persistent, bounded, cancellable JSON-lines local Rust worker protocol
//! (`fart worker`) for headless research clients, latency benchmarks, and
//! live Godot desktop off-grid integration.
//!
//! Pure stdlib + serde_json + strict JSON grammar (`crate::json::document`),
//! zero network, zero filesystem mutation, `#![forbid(unsafe_code)]`.

use crate::bench::capture_with_options;
use crate::calc::calc_mach_area_json;
use crate::json::{Limits, document};
use crate::profiles::{
    evaluate_world_puff, find_world_profile, has_unsafe_text_char, sanitize_token,
};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

/// Versioned worker request schema.
pub const WORKER_REQUEST_SCHEMA: &str = "fart.worker-request/v1";
/// Versioned worker response schema.
pub const WORKER_RESPONSE_SCHEMA: &str = "fart.worker-response/v1";
/// Maximum single JSON-line request length in bytes.
pub const MAX_WORKER_LINE_BYTES: usize = 65_536;
/// Maximum requests processed in one bounded worker session.
pub const MAX_WORKER_REQUESTS: usize = 4_096;
/// Maximum cancelled IDs tracked in one session.
const MAX_CANCEL_SET: usize = 4_096;
/// Maximum cumulative batch rows evaluated across a worker session.
const MAX_WORKER_BATCH_ROWS: usize = 262_144;

/// Stateful bounded session for the local JSON-lines Rust worker.
#[derive(Debug, Default)]
pub struct WorkerSession {
    processed: usize,
    batch_rows_processed: usize,
    cancelled_ids: HashSet<u64>,
}

/// Structured result of validating bench inputs with field-level explanations.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldValidationIssue {
    /// Field name (`volume_ml`, `area_mm2`, `cd`, `overpressure_pa`).
    pub field: &'static str,
    /// Human-readable reason explaining the valid domain.
    pub reason: String,
}

/// Validate off-grid bench parameters and return ALL field-level invalid-input explanations.
pub fn validate_bench_inputs(
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
) -> Vec<FieldValidationIssue> {
    let mut issues = Vec::new();
    if !volume_ml.is_finite() || !(50.0..=200.0).contains(&volume_ml) {
        issues.push(FieldValidationIssue {
            field: "volume_ml",
            reason: "volume_ml must be finite and within [50, 200] mL".to_owned(),
        });
    }
    if !area_mm2.is_finite() || !(0.5..=2.0).contains(&area_mm2) {
        issues.push(FieldValidationIssue {
            field: "area_mm2",
            reason: "area_mm2 must be finite and within [0.5, 2.0] mm^2".to_owned(),
        });
    }
    if !cd.is_finite() || !(0.6..=0.9).contains(&cd) {
        issues.push(FieldValidationIssue {
            field: "cd",
            reason: "cd must be finite and within [0.6, 0.9]".to_owned(),
        });
    }
    if !overpressure_pa.is_finite() || !(350.0..=4200.0).contains(&overpressure_pa) {
        issues.push(FieldValidationIssue {
            field: "overpressure_pa",
            reason: "overpressure_pa must be finite and within [350, 4200] Pa (gauge)".to_owned(),
        });
    }
    issues
}

impl WorkerSession {
    /// Create a fresh bounded worker session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of requests/frames processed so far.
    pub fn processed_count(&self) -> usize {
        self.processed
    }

    /// Account for a rejected transport frame (e.g. invalid UTF-8) against the session request budget.
    pub fn record_rejected_frame(&mut self) -> Result<(), String> {
        if self.processed >= MAX_WORKER_REQUESTS {
            return Err("worker session request limit (4096) exceeded".to_owned());
        }
        self.processed += 1;
        Ok(())
    }

    /// Process one bounded JSON line without an enclosure renderer hook.
    pub fn handle_line(&mut self, line: &str) -> Result<Option<String>, String> {
        self.handle_line_with(line, |_| {
            Err("enclosure_frame renderer is not attached to this worker instance".to_owned())
        })
    }

    /// Process one bounded JSON line using strict JSON parsing, enforcing session
    /// budgets, schema/type/unknown-key validation, and centralized cancellation
    /// across ALL operations (including `enclosure_frame` via `render_enclosure`).
    /// Returns `Ok(None)` when the client explicitly sends `{"op":"shutdown"}`.
    pub fn handle_line_with<F>(
        &mut self,
        line: &str,
        render_enclosure: F,
    ) -> Result<Option<String>, String>
    where
        F: FnOnce(&str) -> Result<String, String>,
    {
        if self.processed >= MAX_WORKER_REQUESTS {
            return Err("worker session request limit (4096) exceeded".to_owned());
        }
        self.processed += 1;
        let started = Instant::now();

        if line.len() > MAX_WORKER_LINE_BYTES {
            return Ok(Some(error_response(
                0,
                "line_too_long",
                "request line exceeds 64 KiB limit",
                Vec::new(),
            )));
        }

        let doc: Value = match document(line.as_bytes(), Limits::COMMAND) {
            Ok(v) => v,
            Err(d) => {
                return Ok(Some(error_response(
                    0,
                    "invalid_json",
                    &format!(
                        "malformed or non-strict JSON request: {} at {}",
                        d.reason_code, d.path
                    ),
                    Vec::new(),
                )));
            }
        };
        let Some(obj) = doc.as_object() else {
            return Ok(Some(error_response(
                0,
                "invalid_request",
                "request must be a JSON object",
                Vec::new(),
            )));
        };

        let seq = match obj.get("seq") {
            None => 0,
            Some(v) => match v.as_u64() {
                Some(n) => n,
                None => {
                    return Ok(Some(error_response(
                        0,
                        "invalid_input",
                        "'seq' must be a non-negative integer",
                        Vec::new(),
                    )));
                }
            },
        };

        if let Some(schema_val) = obj.get("schema") {
            match schema_val.as_str() {
                Some(s) if s == WORKER_REQUEST_SCHEMA => {}
                _ => {
                    return Ok(Some(error_response(
                        seq,
                        "unsupported_schema",
                        &format!("expected string schema '{WORKER_REQUEST_SCHEMA}'"),
                        Vec::new(),
                    )));
                }
            }
        }

        let Some(op) = obj.get("op").and_then(Value::as_str) else {
            return Ok(Some(error_response(
                seq,
                "missing_op",
                "request requires string field 'op'",
                Vec::new(),
            )));
        };
        if op.chars().any(has_unsafe_text_char) || op.len() > 32 {
            return Ok(Some(error_response(
                seq,
                "invalid_op",
                "invalid operation identifier",
                Vec::new(),
            )));
        }

        match op {
            "shutdown" => {
                if let Some(bad) = check_keys(obj, &["schema", "seq", "op"]) {
                    return Ok(Some(error_response(
                        seq,
                        "unknown_field",
                        &format!("unknown field '{}' for shutdown", sanitize_token(bad)),
                        Vec::new(),
                    )));
                }
                Ok(None)
            }
            "ping" => {
                if let Some(bad) = check_keys(obj, &["schema", "seq", "op"]) {
                    return Ok(Some(error_response(
                        seq,
                        "unknown_field",
                        &format!("unknown field '{}' for ping", sanitize_token(bad)),
                        Vec::new(),
                    )));
                }
                Ok(Some(
                    json!({
                        "schema": WORKER_RESPONSE_SCHEMA,
                        "seq": seq,
                        "op": "ping",
                        "status": "ok",
                        "elapsed_us": started.elapsed().as_micros() as u64,
                        "result": {
                            "protocol": WORKER_REQUEST_SCHEMA,
                            "max_line_bytes": MAX_WORKER_LINE_BYTES,
                            "max_requests": MAX_WORKER_REQUESTS,
                            "operations": ["ping", "eval_bench", "eval_batch", "eval_world", "eval_universe", "eval_nozzle", "eval_mission", "eval_launch", "eval_transfer", "enclosure_frame", "calc_mach_area", "cancel", "shutdown"]
                        }
                    })
                    .to_string(),
                ))
            }
            "cancel" => {
                if let Some(bad) = check_keys(obj, &["schema", "seq", "op", "target_seq"]) {
                    return Ok(Some(error_response(
                        seq,
                        "unknown_field",
                        &format!("unknown field '{}' for cancel", sanitize_token(bad)),
                        Vec::new(),
                    )));
                }
                let target_seq = match obj.get("target_seq") {
                    None => seq,
                    Some(v) => match v.as_u64() {
                        Some(n) => n,
                        None => {
                            return Ok(Some(error_response(
                                seq,
                                "invalid_input",
                                "'target_seq' must be a non-negative integer",
                                Vec::new(),
                            )));
                        }
                    },
                };
                if !self.cancelled_ids.contains(&target_seq)
                    && self.cancelled_ids.len() >= MAX_CANCEL_SET
                {
                    return Ok(Some(error_response(
                        seq,
                        "cancel_budget_exceeded",
                        "maximum pending cancel entries (4096) reached",
                        Vec::new(),
                    )));
                }
                self.cancelled_ids.insert(target_seq);
                Ok(Some(
                    json!({
                        "schema": WORKER_RESPONSE_SCHEMA,
                        "seq": seq,
                        "op": "cancel",
                        "status": "cancelled",
                        "target_seq": target_seq,
                        "elapsed_us": started.elapsed().as_micros() as u64
                    })
                    .to_string(),
                ))
            }
            "eval_bench" | "eval_batch" | "eval_world" | "eval_universe" | "eval_nozzle"
            | "eval_mission" | "eval_launch" | "eval_transfer" | "calc_mach_area"
            | "enclosure_frame" => {
                if self.cancelled_ids.remove(&seq) {
                    return Ok(Some(
                        json!({
                            "schema": WORKER_RESPONSE_SCHEMA,
                            "seq": seq,
                            "op": op,
                            "status": "cancelled",
                            "elapsed_us": started.elapsed().as_micros() as u64
                        })
                        .to_string(),
                    ));
                }
                let resp = match op {
                    "eval_bench" => self.handle_eval_bench(seq, obj, started),
                    "eval_batch" => self.handle_eval_batch(seq, obj, started),
                    "eval_world" => self.handle_eval_world(seq, obj, started),
                    "eval_universe" => self.handle_eval_universe(seq, obj, started),
                    "eval_nozzle" => self.handle_eval_nozzle(seq, obj, started),
                    "eval_mission" => self.handle_eval_mission(seq, obj, started),
                    "eval_launch" => self.handle_eval_launch(seq, obj, started),
                    "eval_transfer" => self.handle_eval_transfer(seq, obj, started),
                    "calc_mach_area" => self.handle_calc_mach_area(seq, obj, started),
                    _ => self.handle_enclosure_frame(seq, obj, started, render_enclosure),
                };
                Ok(Some(resp))
            }
            _ => Ok(Some(error_response(
                seq,
                "unknown_op",
                &format!("unknown worker op '{}'", sanitize_token(op)),
                Vec::new(),
            ))),
        }
    }

    fn handle_eval_bench(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "volume_ml",
                "area_mm2",
                "cd",
                "overpressure_pa",
                "include_spectrum",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_bench", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let include_spectrum = match obj.get("include_spectrum") {
            None => false,
            Some(v) => match v.as_bool() {
                Some(b) => b,
                None => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'include_spectrum' must be a boolean",
                        Vec::new(),
                    );
                }
            },
        };
        let mut issues = Vec::new();
        let read_num = |key: &'static str, issues: &mut Vec<FieldValidationIssue>| -> Option<f64> {
            match obj.get(key) {
                Some(v) if v.is_number() => v.as_f64(),
                Some(_) => {
                    issues.push(FieldValidationIssue {
                        field: key,
                        reason: format!("{key} must be a JSON number"),
                    });
                    None
                }
                None => {
                    issues.push(FieldValidationIssue {
                        field: key,
                        reason: format!("missing required numeric field '{key}'"),
                    });
                    None
                }
            }
        };
        let v = read_num("volume_ml", &mut issues);
        let a = read_num("area_mm2", &mut issues);
        let cd = read_num("cd", &mut issues);
        let pa = read_num("overpressure_pa", &mut issues);
        if !issues.is_empty() {
            return error_response(seq, "invalid_input", "invalid bench input types", issues);
        }
        let (volume_ml, area_mm2, cd, overpressure_pa) =
            (v.unwrap(), a.unwrap(), cd.unwrap(), pa.unwrap());
        let range_issues = validate_bench_inputs(volume_ml, area_mm2, cd, overpressure_pa);
        if !range_issues.is_empty() {
            return error_response(
                seq,
                "out_of_domain",
                "one or more bench inputs are outside the verified continuous domain",
                range_issues,
            );
        }

        let cancel = AtomicBool::new(false);
        match capture_with_options(
            [volume_ml, area_mm2, cd, overpressure_pa],
            Some(seq),
            include_spectrum,
            Some(&cancel),
        ) {
            Ok(cap) => match serde_json::from_str::<Value>(&cap.report) {
                Ok(doc) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_bench",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": doc
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "solver_error", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_world(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "world_id",
                "volume_ml",
                "area_mm2",
                "cd",
                "overpressure_pa",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_world", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let Some(world_id) = obj.get("world_id").and_then(Value::as_str) else {
            return error_response(
                seq,
                "invalid_input",
                "missing string field 'world_id'",
                Vec::new(),
            );
        };
        if world_id.len() > 64 || world_id.chars().any(has_unsafe_text_char) {
            return error_response(seq, "invalid_input", "invalid world_id", Vec::new());
        }
        let Some(world) = find_world_profile(world_id) else {
            return error_response(
                seq,
                "unknown_world",
                &format!("unknown world profile '{}'", sanitize_token(world_id)),
                Vec::new(),
            );
        };
        let opt_num = |key: &str, default: f64| -> Result<f64, String> {
            match obj.get(key) {
                None => Ok(default),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let (v, a, cd, pa) = match (
            opt_num("volume_ml", 100.0),
            opt_num("area_mm2", 1.0),
            opt_num("cd", 0.80),
            opt_num("overpressure_pa", 930.0),
        ) {
            (Ok(v), Ok(a), Ok(cd), Ok(pa)) => (v, a, cd, pa),
            (Err(e), _, _, _) | (_, Err(e), _, _) | (_, _, Err(e), _) | (_, _, _, Err(e)) => {
                return error_response(seq, "invalid_input", &e, Vec::new());
            }
        };
        match evaluate_world_puff(&world, v, a, cd, pa) {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_world",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "solver_error", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_calc_mach_area(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(obj, &["schema", "seq", "op", "area_ratio", "gamma"]) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for calc_mach_area", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let Some(area_ratio) = obj
            .get("area_ratio")
            .and_then(Value::as_f64)
            .filter(|x| x.is_finite())
        else {
            return error_response(
                seq,
                "invalid_input",
                "missing finite numeric field 'area_ratio'",
                Vec::new(),
            );
        };
        let gamma = match obj.get("gamma") {
            None => 1.4,
            Some(v) => match v.as_f64().filter(|x| x.is_finite()) {
                Some(g) => g,
                None => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'gamma' must be a finite number",
                        Vec::new(),
                    );
                }
            },
        };
        match calc_mach_area_json(area_ratio, gamma) {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "calc_mach_area",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_enclosure_frame<F>(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
        render_enclosure: F,
    ) -> String
    where
        F: FnOnce(&str) -> Result<String, String>,
    {
        if let Some(bad) = check_keys(obj, &["schema", "seq", "op", "mode"]) {
            return error_response(
                seq,
                "unknown_field",
                &format!(
                    "unknown field '{}' for enclosure_frame",
                    sanitize_token(bad)
                ),
                Vec::new(),
            );
        }
        let mode = match obj.get("mode") {
            None => "reference",
            Some(v) => match v.as_str() {
                Some(s) if s.len() <= 32 && !s.chars().any(has_unsafe_text_char) => s,
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'mode' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        match render_enclosure(mode) {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "enclosure_frame",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_universe(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "universe",
                "speed_of_light_m_s",
                "boltzmann_j_k",
                "planck_j_s",
                "gravitational_const_m3_kg_s2",
                "avogadro_per_mol",
                "ambient_pressure_pa",
                "ambient_temperature_k",
                "molar_mass_kg_mol",
                "gamma",
                "gravity_m_s2",
                "molecular_diameter_m",
                "volume_ml",
                "area_mm2",
                "cd",
                "overpressure_pa",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_universe", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let uid = match obj.get("universe") {
            None => "earth-standard",
            Some(v) => match v.as_str() {
                Some(s) if s.len() <= 64 && !s.chars().any(has_unsafe_text_char) => s,
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'universe' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        let opt_f64 = |key: &str| -> Result<Option<f64>, String> {
            match obj.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .map(Some)
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let res = (|| -> Result<String, String> {
            let ov = crate::multiverse::UniverseOverrides {
                speed_of_light_m_s: opt_f64("speed_of_light_m_s")?,
                boltzmann_j_k: opt_f64("boltzmann_j_k")?,
                planck_j_s: opt_f64("planck_j_s")?,
                gravitational_const_m3_kg_s2: opt_f64("gravitational_const_m3_kg_s2")?,
                avogadro_per_mol: opt_f64("avogadro_per_mol")?,
                ambient_pressure_pa: opt_f64("ambient_pressure_pa")?,
                ambient_temperature_k: opt_f64("ambient_temperature_k")?,
                molar_mass_kg_mol: opt_f64("molar_mass_kg_mol")?,
                gamma: opt_f64("gamma")?,
                gravity_m_s2: opt_f64("gravity_m_s2")?,
                molecular_diameter_m: opt_f64("molecular_diameter_m")?,
            };
            let bench = [
                opt_f64("volume_ml")?.unwrap_or(100.0),
                opt_f64("area_mm2")?.unwrap_or(1.0),
                opt_f64("cd")?.unwrap_or(0.8),
                opt_f64("overpressure_pa")?.unwrap_or(930.0),
            ];
            crate::multiverse::universe_eval_json(uid, &ov, bench)
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_universe",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_nozzle(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "scenario",
                "gas",
                "chamber_pressure_pa",
                "chamber_temperature_k",
                "ambient_pressure_pa",
                "throat_area_m2",
                "area_ratio",
                "molar_mass_kg_mol",
                "gamma",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_nozzle", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let sid = match obj.get("scenario") {
            None => "earth-bench-de-laval",
            Some(v) => match v.as_str() {
                Some(s) if s.len() <= 64 && !s.chars().any(has_unsafe_text_char) => s,
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'scenario' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        let gas_id = match obj.get("gas") {
            None => None,
            Some(v) => match v.as_str() {
                Some(s) if s.len() <= 64 && !s.chars().any(has_unsafe_text_char) => {
                    Some(s.to_owned())
                }
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'gas' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        let opt_f64 = |key: &str| -> Result<Option<f64>, String> {
            match obj.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .map(Some)
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let res = (|| -> Result<String, String> {
            let ov = crate::propulsion::NozzleOverrides {
                gas_id,
                chamber_pressure_pa: opt_f64("chamber_pressure_pa")?,
                chamber_temperature_k: opt_f64("chamber_temperature_k")?,
                ambient_pressure_pa: opt_f64("ambient_pressure_pa")?,
                throat_area_m2: opt_f64("throat_area_m2")?,
                area_ratio: opt_f64("area_ratio")?,
                molar_mass_kg_mol: opt_f64("molar_mass_kg_mol")?,
                gamma: opt_f64("gamma")?,
            };
            crate::propulsion::propulsion_nozzle_json(sid, &ov)
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_nozzle",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_mission(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "body",
                "dry_mass_kg",
                "propellant_mass_kg",
                "specific_impulse_s",
                "thrust_n",
                "start_altitude_m",
                "target_altitude_m",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_mission", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let body_id = match obj.get("body") {
            None => "earth",
            Some(v) => match v.as_str() {
                Some(s) if s.len() <= 64 && !s.chars().any(has_unsafe_text_char) => s,
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'body' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        let req_f64 = |key: &str| -> Result<f64, String> {
            obj.get(key)
                .and_then(Value::as_f64)
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("'{key}' must be a finite number"))
        };
        let opt_f64 = |key: &str| -> Result<Option<f64>, String> {
            match obj.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .map(Some)
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let res = (|| -> Result<String, String> {
            let body = fart_core::propulsion::find_orbital_body(body_id)
                .ok_or_else(|| format!("unknown orbital body '{}'", sanitize_token(body_id)))?;
            let spec = fart_core::propulsion::OrbitalMissionSpec {
                body_id: body.id.clone(),
                dry_mass_kg: req_f64("dry_mass_kg")?,
                propellant_mass_kg: req_f64("propellant_mass_kg")?,
                specific_impulse_s: req_f64("specific_impulse_s")?,
                thrust_n: opt_f64("thrust_n")?,
                start_altitude_m: opt_f64("start_altitude_m")?.unwrap_or(body.default_low_alt_m),
                target_altitude_m: opt_f64("target_altitude_m")?
                    .unwrap_or(body.default_target_alt_m),
            };
            crate::propulsion::propulsion_mission_json(&spec)
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_mission",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_launch(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "vehicle",
                "pitch_kick_deg",
                "target_altitude_m",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_launch", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let vehicle = match obj.get("vehicle") {
            None => "earth-leo-two-stage",
            Some(v) => match v.as_str() {
                Some(s)
                    if !s.is_empty() && s.len() <= 64 && !s.chars().any(has_unsafe_text_char) =>
                {
                    s
                }
                _ => {
                    return error_response(
                        seq,
                        "invalid_input",
                        "'vehicle' must be a safe string",
                        Vec::new(),
                    );
                }
            },
        };
        let opt_f64 = |key: &str| -> Result<Option<f64>, String> {
            match obj.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .map(Some)
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let res = (|| -> Result<String, String> {
            crate::propulsion::propulsion_launch_json(
                vehicle,
                opt_f64("pitch_kick_deg")?,
                opt_f64("target_altitude_m")?,
            )
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_launch",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_transfer(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "from",
                "to",
                "tof_days",
                "transfer_angle_deg",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_transfer", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let get_planet = |key: &str, def: &'static str| -> Result<&str, String> {
            match obj.get(key) {
                None => Ok(def),
                Some(v) => match v.as_str() {
                    Some(s)
                        if !s.is_empty()
                            && s.len() <= 32
                            && !s.chars().any(has_unsafe_text_char) =>
                    {
                        Ok(s)
                    }
                    _ => Err(format!("'{key}' must be a safe string")),
                },
            }
        };
        let opt_f64 = |key: &str| -> Result<Option<f64>, String> {
            match obj.get(key) {
                None => Ok(None),
                Some(v) => v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .map(Some)
                    .ok_or_else(|| format!("'{key}' must be a finite number")),
            }
        };
        let res = (|| -> Result<String, String> {
            crate::propulsion::propulsion_transfer_json(
                get_planet("from", "earth")?,
                get_planet("to", "mars")?,
                opt_f64("tof_days")?,
                opt_f64("transfer_angle_deg")?,
            )
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_transfer",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }

    fn handle_eval_batch(
        &mut self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        if let Some(bad) = check_keys(
            obj,
            &[
                "schema",
                "seq",
                "op",
                "count",
                "sampler",
                "observable",
                "seed",
                "threads",
                "tolerance_rel",
                "rows",
            ],
        ) {
            return error_response(
                seq,
                "unknown_field",
                &format!("unknown field '{}' for eval_batch", sanitize_token(bad)),
                Vec::new(),
            );
        }
        let res = (|| -> Result<String, String> {
            let mut explicit_rows = Vec::new();
            if let Some(arr) = obj.get("rows") {
                let items = arr
                    .as_array()
                    .ok_or_else(|| "'rows' must be a JSON array of [v,a,cd,p] arrays".to_owned())?;
                if items.is_empty() || items.len() > 4_096 {
                    return Err("'rows' length must lie in 1..=4096".to_owned());
                }
                for item in items {
                    let coords = item.as_array().filter(|c| c.len() == 4).ok_or_else(|| {
                        "each row must be [volume_ml, area_mm2, cd, overpressure_pa]".to_owned()
                    })?;
                    let v = coords[0]
                        .as_f64()
                        .ok_or_else(|| "non-numeric row volume".to_owned())?;
                    let a = coords[1]
                        .as_f64()
                        .ok_or_else(|| "non-numeric row area".to_owned())?;
                    let cd = coords[2]
                        .as_f64()
                        .ok_or_else(|| "non-numeric row cd".to_owned())?;
                    let p = coords[3]
                        .as_f64()
                        .ok_or_else(|| "non-numeric row overpressure".to_owned())?;
                    explicit_rows.push([v, a, cd, p]);
                }
            }
            let count = match obj.get("count") {
                None => explicit_rows.len().max(256),
                Some(v) => v
                    .as_u64()
                    .filter(|&n| (1..=65_536).contains(&n))
                    .map(|n| n as usize)
                    .ok_or_else(|| "'count' must be integer in 1..=65536".to_owned())?,
            };
            let sampler = match obj.get("sampler") {
                None => crate::batch::BatchSampler::Sobol,
                Some(v) => {
                    let s = v
                        .as_str()
                        .ok_or_else(|| "'sampler' must be string".to_owned())?;
                    crate::batch::BatchSampler::parse(s)?
                }
            };
            let observable = match obj.get("observable") {
                None => crate::batch::BatchObservable::T99S,
                Some(v) => {
                    let s = v
                        .as_str()
                        .ok_or_else(|| "'observable' must be string".to_owned())?;
                    crate::batch::BatchObservable::parse(s)?
                }
            };
            let seed = match obj.get("seed") {
                None => 42_u64,
                Some(v) => v.as_u64().ok_or_else(|| "'seed' must be u64".to_owned())?,
            };
            let threads = match obj.get("threads") {
                None => 4usize,
                Some(v) => v
                    .as_u64()
                    .filter(|&n| (1..=32).contains(&n))
                    .map(|n| n as usize)
                    .ok_or_else(|| "'threads' must be in 1..=32".to_owned())?,
            };
            let tolerance_rel = match obj.get("tolerance_rel") {
                None => None,
                Some(v) => Some(
                    v.as_f64()
                        .filter(|x| x.is_finite())
                        .ok_or_else(|| "'tolerance_rel' must be finite number".to_owned())?,
                ),
            };
            let req_rows = if explicit_rows.is_empty() {
                count
            } else {
                explicit_rows.len()
            };
            let next_total = self.batch_rows_processed.saturating_add(req_rows);
            if next_total > MAX_WORKER_BATCH_ROWS {
                return Err(format!(
                    "worker cumulative eval_batch row budget ({MAX_WORKER_BATCH_ROWS}) exceeded"
                ));
            }
            self.batch_rows_processed = next_total;
            let req = crate::batch::BatchRequest {
                count,
                sampler,
                observable,
                mode: crate::batch::BatchMode::PhysicsScalars,
                seed,
                threads,
                tolerance_rel,
                block_size: 256,
                explicit_rows,
            };
            let mut cache = std::collections::HashMap::new();
            let report = crate::batch::run_batch_design(&req, &mut cache)?;
            Ok(crate::batch::batch_report_json(&report))
        })();
        match res {
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(parsed) => json!({
                    "schema": WORKER_RESPONSE_SCHEMA,
                    "seq": seq,
                    "op": "eval_batch",
                    "status": "ok",
                    "elapsed_us": started.elapsed().as_micros() as u64,
                    "result": parsed
                })
                .to_string(),
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "invalid_input", &sanitize_token(&e), Vec::new()),
        }
    }
}

fn check_keys<'a>(obj: &'a serde_json::Map<String, Value>, allowed: &[&str]) -> Option<&'a str> {
    obj.keys()
        .find(|k| !allowed.contains(&k.as_str()))
        .map(String::as_str)
}

fn error_response(
    seq: u64,
    code: &str,
    message: &str,
    field_errors: Vec<FieldValidationIssue>,
) -> String {
    let issues: Vec<Value> = field_errors
        .iter()
        .map(|i| json!({"field": i.field, "reason": i.reason}))
        .collect();
    json!({
        "schema": WORKER_RESPONSE_SCHEMA,
        "seq": seq,
        "status": "error",
        "error": {
            "code": code,
            "message": message,
            "field_errors": issues
        }
    })
    .to_string()
}
