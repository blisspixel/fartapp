//! Persistent, bounded, cancellable JSON-lines local Rust worker protocol
//! (`fart worker`) for headless research clients, latency benchmarks, and
//! live Godot desktop off-grid integration.
//!
//! Pure stdlib + serde_json, zero network, zero filesystem mutation,
//! `#![forbid(unsafe_code)]`.

use crate::bench::{BenchRequest, capture_cancellable};
use crate::calc::calc_mach_area_json;
use crate::profiles::{evaluate_world_puff, find_world_profile, has_unsafe_text_char};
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

/// Stateful bounded session for the local JSON-lines Rust worker.
#[derive(Debug, Default)]
pub struct WorkerSession {
    processed: usize,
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

    /// Number of requests processed so far.
    pub fn processed_count(&self) -> usize {
        self.processed
    }

    /// Process one bounded JSON line and return a compact single-line JSON response.
    /// Returns `Ok(None)` when the client explicitly sends `{"op":"shutdown"}`.
    pub fn handle_line(&mut self, line: &str) -> Result<Option<String>, String> {
        if line.len() > MAX_WORKER_LINE_BYTES {
            return Ok(Some(error_response(
                0,
                "invalid_request",
                "request line exceeds 64 KiB limit",
                Vec::new(),
            )));
        }
        if self.processed >= MAX_WORKER_REQUESTS {
            return Err("worker session request limit (4096) exceeded".to_owned());
        }
        self.processed += 1;
        let started = Instant::now();

        let doc: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => {
                return Ok(Some(error_response(
                    0,
                    "invalid_json",
                    &format!("malformed JSON request: {e}"),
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

        let seq = obj.get("seq").and_then(Value::as_u64).unwrap_or(0);
        if let Some(schema) = obj.get("schema").and_then(Value::as_str)
            && schema != WORKER_REQUEST_SCHEMA
        {
            return Ok(Some(error_response(
                seq,
                "unsupported_schema",
                &format!("expected schema '{WORKER_REQUEST_SCHEMA}'"),
                Vec::new(),
            )));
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
            "shutdown" => Ok(None),
            "ping" => Ok(Some(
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
                        "operations": ["ping", "eval_bench", "eval_world", "calc_mach_area", "cancel", "shutdown"]
                    }
                })
                .to_string(),
            )),
            "cancel" => {
                let target_seq = obj.get("target_seq").and_then(Value::as_u64).unwrap_or(seq);
                if self.cancelled_ids.len() < MAX_CANCEL_SET {
                    self.cancelled_ids.insert(target_seq);
                }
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
            "eval_bench" => Ok(Some(self.handle_eval_bench(seq, obj, started))),
            "eval_world" => Ok(Some(self.handle_eval_world(seq, obj, started))),
            "calc_mach_area" => Ok(Some(self.handle_calc_mach_area(seq, obj, started))),
            _ => Ok(Some(error_response(
                seq,
                "unknown_op",
                &format!("unknown worker op '{op}'"),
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
        if self.cancelled_ids.contains(&seq) {
            return json!({
                "schema": WORKER_RESPONSE_SCHEMA,
                "seq": seq,
                "op": "eval_bench",
                "status": "cancelled",
                "elapsed_us": started.elapsed().as_micros() as u64
            })
            .to_string();
        }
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

        let req = BenchRequest {
            run_id: seq,
            volume_ml,
            area_mm2,
            cd,
            overpressure_pa,
        };
        let cancel = AtomicBool::new(self.cancelled_ids.contains(&seq));
        match capture_cancellable(&req, Some(&cancel)) {
            Ok(cap) => match serde_json::from_str::<Value>(&cap.report) {
                Ok(mut doc) => {
                    // Omit heavy 6144-byte spectrum array over JSON-lines unless explicitly requested.
                    let include_spectrum = obj
                        .get("include_spectrum")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if !include_spectrum && let Some(m) = doc.as_object_mut() {
                        m.remove("spectrum_dbfs_plus_80");
                    }
                    json!({
                        "schema": WORKER_RESPONSE_SCHEMA,
                        "seq": seq,
                        "op": "eval_bench",
                        "status": "ok",
                        "elapsed_us": started.elapsed().as_micros() as u64,
                        "result": doc
                    })
                    .to_string()
                }
                Err(e) => error_response(seq, "internal_error", &e.to_string(), Vec::new()),
            },
            Err(e) => error_response(seq, "solver_error", &e, Vec::new()),
        }
    }

    fn handle_eval_world(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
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
                &format!("unknown world profile '{world_id}'"),
                Vec::new(),
            );
        };
        let v = obj
            .get("volume_ml")
            .and_then(Value::as_f64)
            .unwrap_or(100.0);
        let a = obj.get("area_mm2").and_then(Value::as_f64).unwrap_or(1.0);
        let cd = obj.get("cd").and_then(Value::as_f64).unwrap_or(0.80);
        let pa = obj
            .get("overpressure_pa")
            .and_then(Value::as_f64)
            .unwrap_or(930.0);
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
            Err(e) => error_response(seq, "solver_error", &e, Vec::new()),
        }
    }

    fn handle_calc_mach_area(
        &self,
        seq: u64,
        obj: &serde_json::Map<String, Value>,
        started: Instant,
    ) -> String {
        let Some(area_ratio) = obj.get("area_ratio").and_then(Value::as_f64) else {
            return error_response(
                seq,
                "invalid_input",
                "missing numeric field 'area_ratio'",
                Vec::new(),
            );
        };
        let gamma = obj.get("gamma").and_then(Value::as_f64).unwrap_or(1.4);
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
            Err(e) => error_response(seq, "invalid_input", &e, Vec::new()),
        }
    }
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
