//! Wave 4: Bounded declarative scientific worksheet DAG engine (`fart.worksheet/v1`).
//!
//! Evaluates reproducible chains of typed physical quantities, bench runs,
//! inverse solves, moving-boundary bellows, valve designs, spectral analyses,
//! four-clock identifiability fits, and numeric assertions in deterministic
//! topological order — with zero arbitrary code execution, zero filesystem
//! writes, zero network I/O, and canonical RFC 8785 SHA-256 provenance.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::bench::{
    BellowsRequest, bellows_report, capture, fit_four_clock_json, spectrum_from_wav,
};
use crate::bench_solve::solve_with_uncertainty;
use crate::designer;

/// Canonical schema identifier for scientific worksheets.
pub const WORKSHEET_SCHEMA: &str = "fart.worksheet/v1";
/// Maximum worksheet input size in bytes.
pub const MAX_WORKSHEET_BYTES: usize = 65_536;
/// Maximum number of cells permitted in a single worksheet.
pub const MAX_WORKSHEET_CELLS: usize = 64;

fn is_valid_cell_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn normalize_unit(value: f64, unit: &str) -> Result<(f64, &'static str), String> {
    let (scale, si) = match unit {
        "mL" => (1e-6, "m3"),
        "L" => (1e-3, "m3"),
        "m3" => (1.0, "m3"),
        "mm2" => (1e-6, "m2"),
        "cm2" => (1e-4, "m2"),
        "m2" => (1.0, "m2"),
        "Pa" => (1.0, "Pa"),
        "kPa" => (1e3, "Pa"),
        "K" => (1.0, "K"),
        "s" => (1.0, "s"),
        "ms" => (1e-3, "s"),
        "Hz" => (1.0, "Hz"),
        "kg" => (1.0, "kg"),
        "mg" => (1e-6, "kg"),
        "J" => (1.0, "J"),
        "N/m" => (1.0, "N/m"),
        "1" | "" => (1.0, "1"),
        other => return Err(format!("unsupported unit '{other}'")),
    };
    let si_val = value * scale;
    if !si_val.is_finite() {
        return Err("non-finite quantity value".to_owned());
    }
    Ok((si_val, si))
}

/// Extract referenced cell IDs from a JSON cell specification.
fn collect_deps(cell: &Value, deps: &mut BTreeSet<String>) {
    match cell {
        Value::String(s) => {
            if let Some(rest) = s.strip_prefix('@')
                && let Some((target, _path)) = rest.split_once('.')
                && !target.is_empty()
            {
                deps.insert(target.to_owned());
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_deps(item, deps);
            }
        }
        Value::Object(map) => {
            if let Some(kind) = map.get("kind").and_then(Value::as_str)
                && kind == "spectrum"
                && let Some(src) = map.get("source").and_then(Value::as_str)
            {
                deps.insert(src.to_owned());
            }
            for (k, v) in map {
                if k != "id" && k != "kind" {
                    collect_deps(v, deps);
                }
            }
        }
        _ => {}
    }
}

fn lookup_ref<'a>(
    reference: &str,
    outputs: &'a BTreeMap<String, Value>,
) -> Result<&'a Value, String> {
    let rest = reference
        .strip_prefix('@')
        .ok_or_else(|| format!("invalid reference '{reference}'"))?;
    let (cell_id, path) = rest
        .split_once('.')
        .ok_or_else(|| format!("reference '{reference}' must have '@cell.field' form"))?;
    let mut cur = outputs
        .get(cell_id)
        .ok_or_else(|| format!("referenced cell '{cell_id}' has not been evaluated"))?;
    for seg in path.split('.') {
        cur = cur
            .get(seg)
            .ok_or_else(|| format!("missing field '{seg}' in reference '{reference}'"))?;
    }
    Ok(cur)
}

fn resolve_f64(
    cell: &Map<String, Value>,
    field: &str,
    outputs: &BTreeMap<String, Value>,
) -> Result<f64, String> {
    let v = cell
        .get(field)
        .ok_or_else(|| format!("missing field '{field}'"))?;
    resolve_value_f64(v, outputs).map_err(|e| format!("field '{field}': {e}"))
}

fn resolve_f64_or(
    cell: &Map<String, Value>,
    field: &str,
    default: f64,
    outputs: &BTreeMap<String, Value>,
) -> Result<f64, String> {
    match cell.get(field) {
        Some(v) => resolve_value_f64(v, outputs).map_err(|e| format!("field '{field}': {e}")),
        None => Ok(default),
    }
}

fn resolve_value_f64(v: &Value, outputs: &BTreeMap<String, Value>) -> Result<f64, String> {
    match v {
        Value::Number(n) => {
            let x = n.as_f64().ok_or("non-representable number")?;
            if !x.is_finite() {
                return Err("non-finite number".to_owned());
            }
            Ok(x)
        }
        Value::String(s) if s.starts_with('@') => {
            let target = lookup_ref(s, outputs)?;
            let x = target
                .as_f64()
                .ok_or_else(|| format!("reference '{s}' did not resolve to a number"))?;
            if !x.is_finite() {
                return Err(format!("reference '{s}' resolved to non-finite number"));
            }
            Ok(x)
        }
        _ => Err("expected finite number or '@cell.field' reference".to_owned()),
    }
}

fn resolve_deep(v: &Value, outputs: &BTreeMap<String, Value>) -> Result<Value, String> {
    match v {
        Value::String(s) if s.starts_with('@') => Ok(lookup_ref(s, outputs)?.clone()),
        Value::Array(arr) => {
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(resolve_deep(item, outputs)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            let mut out = Map::new();
            for (k, val) in map {
                out.insert(k.clone(), resolve_deep(val, outputs)?);
            }
            Ok(Value::Object(out))
        }
        other => Ok(other.clone()),
    }
}

/// Evaluate a bounded declarative scientific worksheet JSON document in
/// deterministic topological order and return a canonical JSON report with
/// SHA-256 provenance.
pub fn evaluate_worksheet(raw_json: &str) -> Result<String, String> {
    evaluate_worksheet_checked(raw_json).map(|(doc, _)| doc)
}

/// Evaluate a bounded declarative scientific worksheet JSON document and return
/// `(canonical_json_report, all_assertions_passed)`.
pub fn evaluate_worksheet_checked(raw_json: &str) -> Result<(String, bool), String> {
    if raw_json.len() > MAX_WORKSHEET_BYTES {
        return Err(format!(
            "worksheet exceeds {} byte limit",
            MAX_WORKSHEET_BYTES
        ));
    }
    let root: Value =
        serde_json::from_str(raw_json).map_err(|e| format!("invalid worksheet JSON: {e}"))?;
    let schema = root
        .get("schema")
        .and_then(Value::as_str)
        .ok_or("missing worksheet 'schema'")?;
    if schema != WORKSHEET_SCHEMA {
        return Err(format!(
            "unsupported worksheet schema '{schema}'; expected '{WORKSHEET_SCHEMA}'"
        ));
    }
    let title = root
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Untitled F.A.R.T. Lab Worksheet");
    if title.len() > 128 || title.chars().any(char::is_control) {
        return Err("invalid worksheet title".to_owned());
    }
    let cells_arr = root
        .get("cells")
        .and_then(Value::as_array)
        .ok_or("missing worksheet 'cells' array")?;
    if cells_arr.is_empty() || cells_arr.len() > MAX_WORKSHEET_CELLS {
        return Err(format!(
            "worksheet cell count must be in 1..={MAX_WORKSHEET_CELLS}"
        ));
    }

    // Parse cell map & dependency graph while checking uniqueness.
    let mut cell_order = Vec::with_capacity(cells_arr.len());
    let mut cell_map: BTreeMap<String, &Map<String, Value>> = BTreeMap::new();
    let mut deps_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (idx, item) in cells_arr.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("cells[{idx}] must be a JSON object"))?;
        let id = obj
            .get("id")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("cells[{idx}] missing string 'id'"))?;
        if !is_valid_cell_id(id) {
            return Err(format!("invalid cell id '{id}'"));
        }
        if cell_map.contains_key(id) {
            return Err(format!("duplicate cell id '{id}'"));
        }
        let mut deps = BTreeSet::new();
        collect_deps(item, &mut deps);
        if deps.contains(id) {
            return Err(format!("cell '{id}' cannot reference itself"));
        }
        cell_order.push(id.to_owned());
        cell_map.insert(id.to_owned(), obj);
        deps_map.insert(id.to_owned(), deps);
    }

    // Verify all referenced cells exist and construct Kahn's topological order.
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in &cell_order {
        in_degree.insert(id.clone(), 0);
        dependents.insert(id.clone(), Vec::new());
    }
    for (id, deps) in &deps_map {
        for dep in deps {
            if !cell_map.contains_key(dep) {
                return Err(format!("cell '{id}' references unknown cell '{dep}'"));
            }
            *in_degree.get_mut(id).unwrap() += 1;
            dependents.get_mut(dep).unwrap().push(id.clone());
        }
    }

    let mut ready: BTreeSet<(usize, String)> = BTreeSet::new();
    let index_of: BTreeMap<String, usize> = cell_order
        .iter()
        .enumerate()
        .map(|(i, id)| (id.clone(), i))
        .collect();
    for id in &cell_order {
        if in_degree[id] == 0 {
            ready.insert((index_of[id], id.clone()));
        }
    }
    let mut exec_order = Vec::with_capacity(cell_order.len());
    while let Some((_, id)) = ready.pop_first() {
        exec_order.push(id.clone());
        for next in &dependents[&id] {
            let deg = in_degree.get_mut(next).unwrap();
            *deg -= 1;
            if *deg == 0 {
                ready.insert((index_of[next], next.clone()));
            }
        }
    }
    if exec_order.len() != cell_order.len() {
        let cycle_nodes: Vec<String> = in_degree
            .into_iter()
            .filter_map(|(id, deg)| (deg > 0).then_some(id))
            .collect();
        return Err(format!(
            "worksheet dependency cycle involving: {}",
            cycle_nodes.join(", ")
        ));
    }

    // Execute cells in deterministic topological order.
    let mut outputs: BTreeMap<String, Value> = BTreeMap::new();
    let mut wav_cache: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut assertions_passed = 0usize;
    let mut assertions_failed = 0usize;

    for id in &exec_order {
        let cell = cell_map[id];
        let kind = cell
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("cell '{id}' missing string 'kind'"))?;
        let out_val = match kind {
            "quantity" => {
                let value = resolve_f64(cell, "value", &outputs)?;
                let unit = cell.get("unit").and_then(Value::as_str).unwrap_or("1");
                let (si_value, si_unit) =
                    normalize_unit(value, unit).map_err(|e| format!("cell '{id}': {e}"))?;
                let uncertainty = match cell.get("uncertainty") {
                    Some(v) => {
                        let u = resolve_value_f64(v, &outputs)
                            .map_err(|e| format!("cell '{id}' uncertainty: {e}"))?;
                        if u < 0.0 {
                            return Err(format!("cell '{id}': uncertainty must be non-negative"));
                        }
                        Some(u)
                    }
                    None => None,
                };
                json!({
                    "kind": "quantity",
                    "value": value,
                    "unit": unit,
                    "si_value": si_value,
                    "si_unit": si_unit,
                    "uncertainty": uncertainty
                })
            }
            "bench" => {
                let v = resolve_f64(cell, "volume_ml", &outputs)?;
                let a = resolve_f64(cell, "area_mm2", &outputs)?;
                let cd = resolve_f64(cell, "cd", &outputs)?;
                let p = resolve_f64(cell, "overpressure_pa", &outputs)?;
                let cap = capture([v, a, cd, p]).map_err(|e| format!("cell '{id}': {e}"))?;
                wav_cache.insert(id.clone(), cap.wav);
                serde_json::from_str::<Value>(&cap.report)
                    .map_err(|e| format!("cell '{id}' report parse: {e}"))?
            }
            "design" => {
                let settings = [
                    resolve_f64(cell, "volume_ml", &outputs)?,
                    resolve_f64(cell, "area_mm2", &outputs)?,
                    resolve_f64(cell, "overpressure_pa", &outputs)?,
                    resolve_f64_or(cell, "mass_mg", 180.0, &outputs)?,
                    resolve_f64_or(cell, "stiffness_n_m", 180.0, &outputs)?,
                    resolve_f64_or(cell, "damping_ratio", 0.04, &outputs)?,
                    resolve_f64_or(cell, "altitude_m", 0.0, &outputs)?,
                ];
                let cap = designer::capture(settings).map_err(|e| format!("cell '{id}': {e}"))?;
                wav_cache.insert(id.clone(), cap.wav);
                serde_json::from_str::<Value>(&cap.report)
                    .map_err(|e| format!("cell '{id}' design parse: {e}"))?
            }
            "solve" => {
                let raw_inputs = cell
                    .get("inputs")
                    .and_then(Value::as_array)
                    .ok_or_else(|| {
                        format!("cell '{id}': solve requires 5-element 'inputs' array")
                    })?;
                if raw_inputs.len() != 5 {
                    return Err(format!("cell '{id}': solve 'inputs' must have length 5"));
                }
                const DEFAULT_SUFFIXES: [&str; 5] = ["mL", "mm2", "", "Pa", "s"];
                let mut resolved_strs = Vec::with_capacity(5);
                for (slot, item) in raw_inputs.iter().enumerate() {
                    match item {
                        Value::String(s) if s == "auto" => resolved_strs.push("auto".to_owned()),
                        Value::String(s) if s.starts_with('@') => {
                            let num = resolve_value_f64(item, &outputs)
                                .map_err(|e| format!("cell '{id}' inputs[{slot}]: {e}"))?;
                            resolved_strs.push(format!("{num}{}", DEFAULT_SUFFIXES[slot]));
                        }
                        Value::String(s) => resolved_strs.push(s.clone()),
                        Value::Number(n) => {
                            let num = n.as_f64().ok_or("non-representable number")?;
                            resolved_strs.push(format!("{num}{}", DEFAULT_SUFFIXES[slot]));
                        }
                        _ => return Err(format!("cell '{id}' inputs[{slot}]: invalid token")),
                    }
                }
                let refs: Vec<&str> = resolved_strs.iter().map(String::as_str).collect();
                let unc = cell.get("uncertainty").and_then(Value::as_str);
                let raw =
                    solve_with_uncertainty(&refs, unc).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' solve parse: {e}"))?
            }
            "bellows" => {
                let v0 = resolve_f64(cell, "volume_ml", &outputs)?;
                let vf = resolve_f64_or(cell, "final_volume_ml", v0, &outputs)?;
                let area = resolve_f64(cell, "area_mm2", &outputs)?;
                let req = BellowsRequest {
                    initial_volume_ml: v0,
                    final_volume_ml: vf,
                    squeeze_duration_s: resolve_f64_or(cell, "squeeze_s", 0.08, &outputs)?,
                    area_mm2: area,
                    compliance_mm2_per_kpa: resolve_f64_or(
                        cell,
                        "compliance_mm2_per_kpa",
                        0.0,
                        &outputs,
                    )?,
                    max_area_mm2: resolve_f64_or(cell, "max_area_mm2", area, &outputs)?,
                    cd: resolve_f64_or(cell, "cd", 0.8, &outputs)?,
                    overpressure_pa: resolve_f64(cell, "overpressure_pa", &outputs)?,
                    closure: cell
                        .get("closure")
                        .and_then(Value::as_str)
                        .unwrap_or("isothermal")
                        .to_owned(),
                    trajectory: cell
                        .get("trajectory")
                        .and_then(Value::as_str)
                        .unwrap_or("cosine")
                        .to_owned(),
                    max_duration_s: resolve_f64_or(cell, "max_duration_s", 2.0, &outputs)?,
                    steps: cell.get("steps").and_then(Value::as_u64).unwrap_or(2000) as usize,
                    verify: cell.get("verify").and_then(Value::as_bool).unwrap_or(false),
                };
                let raw = bellows_report(&req).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' bellows parse: {e}"))?
            }
            "spectrum" => {
                let src = cell
                    .get("source")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("cell '{id}': spectrum requires 'source' cell id"))?;
                let wav = wav_cache.get(src).ok_or_else(|| {
                    format!("cell '{id}': source cell '{src}' did not synthesize audio WAV")
                })?;
                let raw = spectrum_from_wav(wav).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' spectrum parse: {e}"))?
            }
            "fit" => {
                let resolved_cell = resolve_deep(&Value::Object(cell.clone()), &outputs)
                    .map_err(|e| format!("cell '{id}': {e}"))?;
                let raw = fit_four_clock_json(&resolved_cell.to_string())
                    .map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' fit parse: {e}"))?
            }
            "assert" => {
                let actual = resolve_f64(cell, "actual", &outputs)?;
                let expected = resolve_f64(cell, "expected", &outputs)?;
                let op = cell
                    .get("op")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("cell '{id}': assert requires string 'op'"))?;
                let tol = resolve_f64_or(cell, "tolerance", 1e-9, &outputs)?;
                if tol < 0.0 {
                    return Err(format!(
                        "cell '{id}': assert tolerance must be non-negative"
                    ));
                }
                let passed = match op {
                    "lt" => actual < expected,
                    "le" => actual <= expected,
                    "gt" => actual > expected,
                    "ge" => actual >= expected,
                    "approx" => (actual - expected).abs() <= tol,
                    other => {
                        return Err(format!(
                            "cell '{id}': unsupported assert op '{other}' (expected lt|le|gt|ge|approx)"
                        ));
                    }
                };
                if passed {
                    assertions_passed += 1;
                } else {
                    assertions_failed += 1;
                }
                json!({
                    "kind": "assert",
                    "op": op,
                    "actual": actual,
                    "expected": expected,
                    "tolerance": tol,
                    "delta": actual - expected,
                    "passed": passed
                })
            }
            other => {
                return Err(format!("cell '{id}': unsupported cell kind '{other}'"));
            }
        };
        outputs.insert(id.clone(), out_val);
    }

    let cells_out: Map<String, Value> = outputs.into_iter().collect();
    let body = json!({
        "schema": WORKSHEET_SCHEMA,
        "title": title,
        "cell_count": exec_order.len(),
        "execution_order": exec_order,
        "assertions_passed": assertions_passed,
        "assertions_failed": assertions_failed,
        "all_assertions_passed": assertions_failed == 0,
        "cells": cells_out
    });
    let canonical = to_canonical_json(&body)
        .map_err(|_| "failed to canonicalize worksheet output".to_owned())?;
    let hash = sha256_hex(canonical.as_bytes());
    let mut final_doc = body;
    final_doc["worksheet_sha256"] = json!(hash);
    Ok((final_doc.to_string(), assertions_failed == 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scientific_worksheet_executes_topologically_and_closes_assertions() {
        let sheet = json!({
            "schema": "fart.worksheet/v1",
            "title": "Roundtrip + Bellows + Spectral Parseval Notebook",
            "cells": [
                { "id": "check_v", "kind": "assert", "actual": "@inv.value", "op": "approx", "expected": "@vol.value", "tolerance": 1e-4 },
                { "id": "check_parseval", "kind": "assert", "actual": "@spec.parseval_relative_error", "op": "lt", "expected": 1e-10 },
                { "id": "check_bellows", "kind": "assert", "actual": "@sqz.boundary_work_j", "op": "lt", "expected": 0.0 },
                { "id": "vol", "kind": "quantity", "value": 120.0, "unit": "mL", "uncertainty": 1.0 },
                { "id": "run1", "kind": "bench", "volume_ml": "@vol.value", "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0 },
                { "id": "spec", "kind": "spectrum", "source": "run1" },
                { "id": "inv", "kind": "solve", "inputs": ["auto", "1mm2", "0.8", "930Pa", "@run1.t99_s"], "uncertainty": "0.5ms" },
                { "id": "sqz", "kind": "bellows", "volume_ml": 200.0, "final_volume_ml": 100.0, "squeeze_s": 0.08, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0, "closure": "isothermal", "trajectory": "cosine", "verify": true }
            ]
        });
        let raw = evaluate_worksheet(&sheet.to_string()).expect("worksheet");
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["all_assertions_passed"], true);
        assert_eq!(parsed["assertions_passed"], 3);
        assert_eq!(parsed["assertions_failed"], 0);
        // Verify topological reordering placed 'vol' before 'run1' before 'inv' before 'check_v'.
        let order: Vec<&str> = parsed["execution_order"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        let pos = |name: &str| order.iter().position(|&x| x == name).unwrap();
        assert!(pos("vol") < pos("run1"));
        assert!(pos("run1") < pos("inv"));
        assert!(pos("inv") < pos("check_v"));
        assert!(pos("run1") < pos("spec"));
        assert!(pos("spec") < pos("check_parseval"));
        assert!(parsed["worksheet_sha256"].as_str().unwrap().len() == 64);
    }

    #[test]
    fn worksheet_rejects_cycles_and_unknown_references() {
        let cycle = json!({
            "schema": "fart.worksheet/v1",
            "cells": [
                { "id": "a", "kind": "quantity", "value": "@b.value", "unit": "1" },
                { "id": "b", "kind": "quantity", "value": "@a.value", "unit": "1" }
            ]
        });
        assert!(
            evaluate_worksheet(&cycle.to_string())
                .unwrap_err()
                .contains("cycle")
        );

        let missing = json!({
            "schema": "fart.worksheet/v1",
            "cells": [
                { "id": "a", "kind": "quantity", "value": "@ghost.value", "unit": "1" }
            ]
        });
        assert!(
            evaluate_worksheet(&missing.to_string())
                .unwrap_err()
                .contains("unknown cell")
        );
    }
}
