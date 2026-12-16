//! Wave 4: Bounded declarative scientific worksheet DAG engine (`fart.worksheet/v1`).
//!
//! Evaluates reproducible chains of typed physical quantities, bench runs,
//! inverse solves, moving-boundary bellows, valve designs, spectral analyses,
//! four-clock identifiability fits, and numeric assertions in deterministic
//! topological order — with strict duplicate-key JSON parsing, bounded compute
//! and memory budgets, zero arbitrary code execution, zero filesystem writes,
//! zero network I/O, and canonical RFC 8785 SHA-256 provenance.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;
use crate::bench::{
    BellowsRequest, bellows_report, capture, fit_four_clock_json, spectrum_from_wav,
};
use crate::bench_solve::solve_with_uncertainty;
use crate::designer;
use crate::json::{Limits, document as parse_strict_json};

/// Canonical schema identifier for scientific worksheets.
pub const WORKSHEET_SCHEMA: &str = "fart.worksheet/v1";
/// Maximum worksheet input size in bytes.
pub const MAX_WORKSHEET_BYTES: usize = 65_536;
/// Maximum number of cells permitted in a single worksheet.
pub const MAX_WORKSHEET_CELLS: usize = 64;
/// Maximum heavy solver cells (`bench`, `design`, `solve`, `bellows`, `fit`) per worksheet.
const MAX_HEAVY_CELLS: usize = 8;
/// Maximum total RK4 steps across all `bellows` cells (3x when `verify = true`).
const MAX_TOTAL_BELLOWS_STEPS: usize = 100_000;
/// Maximum cumulative retained WAV cache bytes during worksheet execution.
const MAX_WAV_CACHE_BYTES: usize = 8 * 1024 * 1024;
/// Maximum resolved JSON nodes during deep reference resolution (anti-amplification).
const MAX_RESOLVED_NODES: usize = 2_048;
/// Maximum output JSON size in bytes.
const MAX_WORKSHEET_OUTPUT_BYTES: usize = 2 * 1024 * 1024;

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{202A}'..='\u{202E}'
            | '\u{2066}'..='\u{2069}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{061C}'
    )
}

fn sanitize_token(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| !c.is_control() && !is_bidi_control(c))
        .take(48)
        .collect();
    if cleaned.is_empty() {
        "<empty>".to_owned()
    } else {
        cleaned
    }
}

fn is_valid_cell_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn check_allowed_keys(cell: &Map<String, Value>, id: &str, allowed: &[&str]) -> Result<(), String> {
    for k in cell.keys() {
        if !allowed.contains(&k.as_str()) {
            return Err(format!(
                "cell '{id}': unknown field '{}'",
                sanitize_token(k)
            ));
        }
    }
    Ok(())
}

fn opt_str<'a>(
    cell: &'a Map<String, Value>,
    field: &str,
    id: &str,
) -> Result<Option<&'a str>, String> {
    match cell.get(field) {
        None => Ok(None),
        Some(Value::String(s)) => Ok(Some(s.as_str())),
        Some(_) => Err(format!("cell '{id}': field '{field}' must be a string")),
    }
}

fn opt_bool(cell: &Map<String, Value>, field: &str, id: &str) -> Result<Option<bool>, String> {
    match cell.get(field) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(format!("cell '{id}': field '{field}' must be a boolean")),
    }
}

fn opt_usize(cell: &Map<String, Value>, field: &str, id: &str) -> Result<Option<usize>, String> {
    match cell.get(field) {
        None => Ok(None),
        Some(v) => {
            let n = v.as_u64().ok_or_else(|| {
                format!("cell '{id}': field '{field}' must be a non-negative integer")
            })?;
            usize::try_from(n)
                .map(Some)
                .map_err(|_| format!("cell '{id}': field '{field}' overflows integer bounds"))
        }
    }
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
        other => return Err(format!("unsupported unit '{}'", sanitize_token(other))),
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
        .ok_or_else(|| format!("invalid reference '{}'", sanitize_token(reference)))?;
    let (cell_id, path) = rest.split_once('.').ok_or_else(|| {
        format!(
            "reference '{}' must have '@cell.field' form",
            sanitize_token(reference)
        )
    })?;
    let mut cur = outputs.get(cell_id).ok_or_else(|| {
        format!(
            "referenced cell '{}' has not been evaluated",
            sanitize_token(cell_id)
        )
    })?;
    for seg in path.split('.') {
        if let Some(arr) = cur.as_array() {
            let idx = seg.parse::<usize>().map_err(|_| {
                format!(
                    "expected numeric index '{}' in reference '{}'",
                    sanitize_token(seg),
                    sanitize_token(reference)
                )
            })?;
            cur = arr.get(idx).ok_or_else(|| {
                format!(
                    "index {idx} out of bounds in reference '{}'",
                    sanitize_token(reference)
                )
            })?;
        } else {
            cur = cur.get(seg).ok_or_else(|| {
                format!(
                    "missing field '{}' in reference '{}'",
                    sanitize_token(seg),
                    sanitize_token(reference)
                )
            })?;
        }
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
            let x = target.as_f64().ok_or_else(|| {
                format!(
                    "reference '{}' did not resolve to a number",
                    sanitize_token(s)
                )
            })?;
            if !x.is_finite() {
                return Err(format!(
                    "reference '{}' resolved to non-finite number",
                    sanitize_token(s)
                ));
            }
            Ok(x)
        }
        _ => Err("expected finite number or '@cell.field' reference".to_owned()),
    }
}

fn count_nodes(v: &Value, budget: &mut usize) -> Result<(), String> {
    if *budget == 0 {
        return Err("resolved worksheet value exceeds node budget".to_owned());
    }
    *budget -= 1;
    match v {
        Value::Array(arr) => {
            for item in arr {
                count_nodes(item, budget)?;
            }
        }
        Value::Object(map) => {
            for val in map.values() {
                count_nodes(val, budget)?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn resolve_bounded(
    v: &Value,
    outputs: &BTreeMap<String, Value>,
    node_budget: &mut usize,
) -> Result<Value, String> {
    if *node_budget == 0 {
        return Err("resolved worksheet value exceeds node budget".to_owned());
    }
    match v {
        Value::String(s) if s.starts_with('@') => {
            let target = lookup_ref(s, outputs)?;
            count_nodes(target, node_budget)?;
            Ok(target.clone())
        }
        Value::Array(arr) => {
            *node_budget -= 1;
            let mut out = Vec::with_capacity(arr.len());
            for item in arr {
                out.push(resolve_bounded(item, outputs, node_budget)?);
            }
            Ok(Value::Array(out))
        }
        Value::Object(map) => {
            *node_budget -= 1;
            let mut out = Map::new();
            for (k, val) in map {
                out.insert(k.clone(), resolve_bounded(val, outputs, node_budget)?);
            }
            Ok(Value::Object(out))
        }
        other => {
            *node_budget -= 1;
            Ok(other.clone())
        }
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
    let root = parse_strict_json(raw_json.as_bytes(), Limits::COMMAND)
        .map_err(|d| format!("invalid worksheet JSON: {}", d.reason_code))?;
    let Some(root_obj) = root.as_object() else {
        return Err("worksheet root must be a JSON object".to_owned());
    };
    for k in root_obj.keys() {
        if !matches!(k.as_str(), "schema" | "title" | "cells") {
            return Err(format!(
                "unknown top-level worksheet field '{}'",
                sanitize_token(k)
            ));
        }
    }
    let schema = root_obj
        .get("schema")
        .and_then(Value::as_str)
        .ok_or("missing worksheet 'schema'")?;
    if schema != WORKSHEET_SCHEMA {
        return Err(format!(
            "unsupported worksheet schema '{}'; expected '{WORKSHEET_SCHEMA}'",
            sanitize_token(schema)
        ));
    }
    let title = match root_obj.get("title") {
        None => "Untitled F.A.R.T. Lab Worksheet",
        Some(Value::String(s)) => s.as_str(),
        Some(_) => return Err("worksheet 'title' must be a string".to_owned()),
    };
    if title.len() > 128 || title.chars().any(|c| c.is_control() || is_bidi_control(c)) {
        return Err("invalid worksheet title".to_owned());
    }
    let cells_arr = root_obj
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
            return Err(format!("invalid cell id '{}'", sanitize_token(id)));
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
                return Err(format!(
                    "cell '{id}' references unknown cell '{}'",
                    sanitize_token(dep)
                ));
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

    // Execute cells in deterministic topological order with strict compute & memory budgets.
    let mut outputs: BTreeMap<String, Value> = BTreeMap::new();
    let mut wav_cache: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut wav_cache_bytes = 0usize;
    let mut heavy_cells = 0usize;
    let mut total_bellows_steps = 0usize;
    let mut assertions_passed = 0usize;
    let mut assertions_failed = 0usize;

    for id in &exec_order {
        let cell = cell_map[id];
        let kind = cell
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("cell '{id}' missing string 'kind'"))?;
        if matches!(
            kind,
            "bench"
                | "design"
                | "solve"
                | "bellows"
                | "fit"
                | "universe"
                | "nozzle"
                | "launch"
                | "transfer"
        ) {
            heavy_cells += 1;
            if heavy_cells > MAX_HEAVY_CELLS {
                return Err(format!(
                    "worksheet exceeds {MAX_HEAVY_CELLS} heavy solver cell budget"
                ));
            }
        }
        let out_val = match kind {
            "quantity" => {
                check_allowed_keys(cell, id, &["id", "kind", "value", "unit", "uncertainty"])?;
                let value = resolve_f64(cell, "value", &outputs)?;
                let unit = opt_str(cell, "unit", id)?.unwrap_or("1");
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
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "volume_ml",
                        "area_mm2",
                        "cd",
                        "overpressure_pa",
                    ],
                )?;
                let v = resolve_f64(cell, "volume_ml", &outputs)?;
                let a = resolve_f64(cell, "area_mm2", &outputs)?;
                let cd = resolve_f64(cell, "cd", &outputs)?;
                let p = resolve_f64(cell, "overpressure_pa", &outputs)?;
                let cap = capture([v, a, cd, p]).map_err(|e| format!("cell '{id}': {e}"))?;
                wav_cache_bytes = wav_cache_bytes.saturating_add(cap.wav.len());
                if wav_cache_bytes > MAX_WAV_CACHE_BYTES {
                    return Err("worksheet audio buffer cache exceeds 8 MiB limit".to_owned());
                }
                wav_cache.insert(id.clone(), cap.wav);
                let mut val = serde_json::from_str::<Value>(&cap.report)
                    .map_err(|e| format!("cell '{id}' report parse: {e}"))?;
                // Strip raw 6144-entry spectrogram grid from worksheet JSON output to avoid bloat.
                if let Some(obj) = val.as_object_mut() {
                    obj.remove("spectrum_dbfs_plus_80");
                }
                val
            }
            "design" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "volume_ml",
                        "area_mm2",
                        "overpressure_pa",
                        "mass_mg",
                        "stiffness_n_m",
                        "damping_ratio",
                        "altitude_m",
                    ],
                )?;
                let def = designer::DEFAULT;
                let settings = [
                    resolve_f64_or(cell, "volume_ml", def[0], &outputs)?,
                    resolve_f64_or(cell, "area_mm2", def[1], &outputs)?,
                    resolve_f64_or(cell, "overpressure_pa", def[2], &outputs)?,
                    resolve_f64_or(cell, "mass_mg", def[3], &outputs)?,
                    resolve_f64_or(cell, "stiffness_n_m", def[4], &outputs)?,
                    resolve_f64_or(cell, "damping_ratio", def[5], &outputs)?,
                    resolve_f64_or(cell, "altitude_m", def[6], &outputs)?,
                ];
                let cap = designer::capture(settings).map_err(|e| format!("cell '{id}': {e}"))?;
                wav_cache_bytes = wav_cache_bytes.saturating_add(cap.wav.len());
                if wav_cache_bytes > MAX_WAV_CACHE_BYTES {
                    return Err("worksheet audio buffer cache exceeds 8 MiB limit".to_owned());
                }
                wav_cache.insert(id.clone(), cap.wav);
                let mut val = serde_json::from_str::<Value>(&cap.report)
                    .map_err(|e| format!("cell '{id}' design parse: {e}"))?;
                // Strip decimated displacement array (matches designer::inspect) to prevent amplification.
                if let Some(obj) = val.as_object_mut() {
                    obj.remove("displacements_um");
                }
                val
            }
            "solve" => {
                check_allowed_keys(cell, id, &["id", "kind", "inputs", "uncertainty"])?;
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
                let unc = opt_str(cell, "uncertainty", id)?;
                let raw =
                    solve_with_uncertainty(&refs, unc).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' solve parse: {e}"))?
            }
            "bellows" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "volume_ml",
                        "final_volume_ml",
                        "squeeze_s",
                        "area_mm2",
                        "compliance_mm2_per_kpa",
                        "max_area_mm2",
                        "cd",
                        "overpressure_pa",
                        "closure",
                        "trajectory",
                        "max_duration_s",
                        "steps",
                        "verify",
                    ],
                )?;
                let v0 = resolve_f64(cell, "volume_ml", &outputs)?;
                let vf = resolve_f64_or(cell, "final_volume_ml", v0, &outputs)?;
                let area = resolve_f64(cell, "area_mm2", &outputs)?;
                let compliance = resolve_f64_or(cell, "compliance_mm2_per_kpa", 0.0, &outputs)?;
                let max_area = resolve_f64_or(cell, "max_area_mm2", area, &outputs)?;
                let steps = opt_usize(cell, "steps", id)?.unwrap_or(2000);
                if !(100..=50_000).contains(&steps) {
                    return Err(format!("cell '{id}': steps must be in 100..=50000"));
                }
                let verify = opt_bool(cell, "verify", id)?.unwrap_or(false);
                let step_cost = if verify {
                    steps.saturating_mul(3)
                } else {
                    steps
                };
                total_bellows_steps = total_bellows_steps.saturating_add(step_cost);
                if total_bellows_steps > MAX_TOTAL_BELLOWS_STEPS {
                    return Err(format!(
                        "worksheet total bellows step budget ({MAX_TOTAL_BELLOWS_STEPS}) exceeded"
                    ));
                }
                let req = BellowsRequest {
                    initial_volume_ml: v0,
                    final_volume_ml: vf,
                    squeeze_duration_s: resolve_f64_or(cell, "squeeze_s", 0.08, &outputs)?,
                    area_mm2: area,
                    compliance_mm2_per_kpa: compliance,
                    max_area_mm2: max_area,
                    cd: resolve_f64_or(cell, "cd", 0.8, &outputs)?,
                    overpressure_pa: resolve_f64(cell, "overpressure_pa", &outputs)?,
                    closure: opt_str(cell, "closure", id)?
                        .unwrap_or("isothermal")
                        .to_owned(),
                    trajectory: opt_str(cell, "trajectory", id)?
                        .unwrap_or("cosine")
                        .to_owned(),
                    max_duration_s: resolve_f64_or(cell, "max_duration_s", 2.0, &outputs)?,
                    steps,
                    verify,
                };
                let raw = bellows_report(&req).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' bellows parse: {e}"))?
            }
            "spectrum" => {
                check_allowed_keys(cell, id, &["id", "kind", "source"])?;
                let src = opt_str(cell, "source", id)?
                    .ok_or_else(|| format!("cell '{id}': spectrum requires 'source' cell id"))?;
                let wav = wav_cache.get(src).ok_or_else(|| {
                    format!(
                        "cell '{id}': source cell '{}' did not synthesize audio WAV",
                        sanitize_token(src)
                    )
                })?;
                let raw = spectrum_from_wav(wav).map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' spectrum parse: {e}"))?
            }
            "fit" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "observations",
                        "covariance_log_t",
                        "rel_input_sigma",
                        "contrast_vector",
                    ],
                )?;
                let mut payload = Map::new();
                let mut node_budget = MAX_RESOLVED_NODES;
                for key in [
                    "observations",
                    "covariance_log_t",
                    "rel_input_sigma",
                    "contrast_vector",
                ] {
                    if let Some(val) = cell.get(key) {
                        payload.insert(
                            key.to_owned(),
                            resolve_bounded(val, &outputs, &mut node_budget)
                                .map_err(|e| format!("cell '{id}': {e}"))?,
                        );
                    }
                }
                let raw = fit_four_clock_json(&Value::Object(payload).to_string())
                    .map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' fit parse: {e}"))?
            }
            "universe" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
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
                )?;
                let uid = opt_str(cell, "universe", id)?.unwrap_or("earth-standard");
                let opt_ref = |field: &str| -> Result<Option<f64>, String> {
                    match cell.get(field) {
                        None => Ok(None),
                        Some(v) => resolve_value_f64(v, &outputs)
                            .map(Some)
                            .map_err(|e| format!("cell '{id}' field '{field}': {e}")),
                    }
                };
                let ov = crate::multiverse::UniverseOverrides {
                    speed_of_light_m_s: opt_ref("speed_of_light_m_s")?,
                    boltzmann_j_k: opt_ref("boltzmann_j_k")?,
                    planck_j_s: opt_ref("planck_j_s")?,
                    gravitational_const_m3_kg_s2: opt_ref("gravitational_const_m3_kg_s2")?,
                    avogadro_per_mol: opt_ref("avogadro_per_mol")?,
                    ambient_pressure_pa: opt_ref("ambient_pressure_pa")?,
                    ambient_temperature_k: opt_ref("ambient_temperature_k")?,
                    molar_mass_kg_mol: opt_ref("molar_mass_kg_mol")?,
                    gamma: opt_ref("gamma")?,
                    gravity_m_s2: opt_ref("gravity_m_s2")?,
                    molecular_diameter_m: opt_ref("molecular_diameter_m")?,
                };
                let bench = [
                    resolve_f64_or(cell, "volume_ml", 100.0, &outputs)?,
                    resolve_f64_or(cell, "area_mm2", 1.0, &outputs)?,
                    resolve_f64_or(cell, "cd", 0.8, &outputs)?,
                    resolve_f64_or(cell, "overpressure_pa", 930.0, &outputs)?,
                ];
                let raw = crate::multiverse::universe_eval_json(uid, &ov, bench)
                    .map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' universe parse: {e}"))?
            }
            "nozzle" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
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
                )?;
                let sid = opt_str(cell, "scenario", id)?.unwrap_or("earth-bench-de-laval");
                let opt_ref = |field: &str| -> Result<Option<f64>, String> {
                    match cell.get(field) {
                        None => Ok(None),
                        Some(v) => resolve_value_f64(v, &outputs)
                            .map(Some)
                            .map_err(|e| format!("cell '{id}' field '{field}': {e}")),
                    }
                };
                let ov = crate::propulsion::NozzleOverrides {
                    gas_id: opt_str(cell, "gas", id)?.map(str::to_owned),
                    chamber_pressure_pa: opt_ref("chamber_pressure_pa")?,
                    chamber_temperature_k: opt_ref("chamber_temperature_k")?,
                    ambient_pressure_pa: opt_ref("ambient_pressure_pa")?,
                    throat_area_m2: opt_ref("throat_area_m2")?,
                    area_ratio: opt_ref("area_ratio")?,
                    molar_mass_kg_mol: opt_ref("molar_mass_kg_mol")?,
                    gamma: opt_ref("gamma")?,
                };
                let raw = crate::propulsion::propulsion_nozzle_json(sid, &ov)
                    .map_err(|e| format!("cell '{id}': {e}"))?;
                let mut val = serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' nozzle parse: {e}"))?;
                if let Some(obj) = val.as_object_mut() {
                    obj.remove("axial_profile");
                }
                val
            }
            "mission" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "body",
                        "dry_mass_kg",
                        "propellant_mass_kg",
                        "specific_impulse_s",
                        "thrust_n",
                        "start_altitude_m",
                        "target_altitude_m",
                    ],
                )?;
                let body = opt_str(cell, "body", id)?.unwrap_or("earth");
                let opt_ref = |field: &str| -> Result<Option<f64>, String> {
                    match cell.get(field) {
                        None => Ok(None),
                        Some(v) => resolve_value_f64(v, &outputs)
                            .map(Some)
                            .map_err(|e| format!("cell '{id}' field '{field}': {e}")),
                    }
                };
                let raw = crate::propulsion::propulsion_mission_for_body_json(
                    body,
                    resolve_f64(cell, "dry_mass_kg", &outputs)?,
                    resolve_f64(cell, "propellant_mass_kg", &outputs)?,
                    resolve_f64(cell, "specific_impulse_s", &outputs)?,
                    opt_ref("thrust_n")?,
                    opt_ref("start_altitude_m")?,
                    opt_ref("target_altitude_m")?,
                )
                .map_err(|e| format!("cell '{id}': {e}"))?;
                serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' mission parse: {e}"))?
            }
            "launch" => {
                check_allowed_keys(
                    cell,
                    id,
                    &[
                        "id",
                        "kind",
                        "vehicle",
                        "pitch_kick_deg",
                        "target_altitude_m",
                    ],
                )?;
                let vehicle = opt_str(cell, "vehicle", id)?.unwrap_or("earth-leo-two-stage");
                let opt_ref = |field: &str| -> Result<Option<f64>, String> {
                    match cell.get(field) {
                        None => Ok(None),
                        Some(v) => resolve_value_f64(v, &outputs)
                            .map(Some)
                            .map_err(|e| format!("cell '{id}' field '{field}': {e}")),
                    }
                };
                let raw = crate::propulsion::propulsion_launch_json(
                    vehicle,
                    opt_ref("pitch_kick_deg")?,
                    opt_ref("target_altitude_m")?,
                )
                .map_err(|e| format!("cell '{id}': {e}"))?;
                let mut val = serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' launch parse: {e}"))?;
                if let Some(obj) = val.as_object_mut() {
                    obj.remove("trajectory");
                }
                val
            }
            "transfer" => {
                check_allowed_keys(
                    cell,
                    id,
                    &["id", "kind", "from", "to", "tof_days", "transfer_angle_deg"],
                )?;
                let from = opt_str(cell, "from", id)?.unwrap_or("earth");
                let to = opt_str(cell, "to", id)?.unwrap_or("mars");
                let opt_ref = |field: &str| -> Result<Option<f64>, String> {
                    match cell.get(field) {
                        None => Ok(None),
                        Some(v) => resolve_value_f64(v, &outputs)
                            .map(Some)
                            .map_err(|e| format!("cell '{id}' field '{field}': {e}")),
                    }
                };
                let raw = crate::propulsion::propulsion_transfer_json(
                    from,
                    to,
                    opt_ref("tof_days")?,
                    opt_ref("transfer_angle_deg")?,
                )
                .map_err(|e| format!("cell '{id}': {e}"))?;
                let mut val = serde_json::from_str::<Value>(&raw)
                    .map_err(|e| format!("cell '{id}' transfer parse: {e}"))?;
                if let Some(pork) = val.get_mut("porkchop").and_then(Value::as_object_mut) {
                    pork.remove("cells");
                }
                val
            }
            "assert" => {
                check_allowed_keys(
                    cell,
                    id,
                    &["id", "kind", "actual", "expected", "op", "tolerance"],
                )?;
                let actual = resolve_f64(cell, "actual", &outputs)?;
                let expected = resolve_f64(cell, "expected", &outputs)?;
                let op = opt_str(cell, "op", id)?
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
                            "cell '{id}': unsupported assert op '{}' (expected lt|le|gt|ge|approx)",
                            sanitize_token(other)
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
                return Err(format!(
                    "cell '{id}': unsupported cell kind '{}'",
                    sanitize_token(other)
                ));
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
    if canonical.len() > MAX_WORKSHEET_OUTPUT_BYTES {
        return Err("worksheet output exceeds 2 MiB limit".to_owned());
    }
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
            "title": "Roundtrip + Bellows + Design + Spectral Parseval Notebook",
            "cells": [
                { "id": "check_v", "kind": "assert", "actual": "@inv.value", "op": "approx", "expected": "@vol.value", "tolerance": 1e-4 },
                { "id": "check_parseval", "kind": "assert", "actual": "@spec.parseval_relative_error", "op": "lt", "expected": 1e-10 },
                { "id": "check_bellows", "kind": "assert", "actual": "@sqz.boundary_work_j", "op": "lt", "expected": 0.0 },
                { "id": "check_mode", "kind": "assert", "actual": "@valve.modes_hz.0", "op": "gt", "expected": 50.0 },
                { "id": "vol", "kind": "quantity", "value": 120.0, "unit": "mL", "uncertainty": 1.0 },
                { "id": "run1", "kind": "bench", "volume_ml": "@vol.value", "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0 },
                { "id": "valve", "kind": "design", "volume_ml": 200.0, "area_mm2": 1.0, "overpressure_pa": 930.0 },
                { "id": "spec", "kind": "spectrum", "source": "run1" },
                { "id": "inv", "kind": "solve", "inputs": ["auto", "1mm2", "0.8", "930Pa", "@run1.t99_s"], "uncertainty": "0.5ms" },
                { "id": "sqz", "kind": "bellows", "volume_ml": 200.0, "final_volume_ml": 100.0, "squeeze_s": 0.08, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0, "closure": "isothermal", "trajectory": "cosine", "verify": true }
            ]
        });
        let raw = evaluate_worksheet(&sheet.to_string()).expect("worksheet");
        let parsed: Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed["all_assertions_passed"], true);
        assert_eq!(parsed["assertions_passed"], 4);
        assert_eq!(parsed["assertions_failed"], 0);
        assert!(parsed["cells"]["valve"].get("displacements_um").is_none());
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
        assert!(pos("valve") < pos("check_mode"));
        assert!(parsed["worksheet_sha256"].as_str().unwrap().len() == 64);
    }

    #[test]
    fn worksheet_rejects_cycles_unknown_fields_and_budget_abuse() {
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

        // Unknown fields on cells and BiDi title must be refused.
        let extra = json!({
            "schema": "fart.worksheet/v1",
            "cells": [
                { "id": "a", "kind": "quantity", "value": 1.0, "unit": "mL", "evil_extra": 123 }
            ]
        });
        assert!(
            evaluate_worksheet(&extra.to_string())
                .unwrap_err()
                .contains("unknown field")
        );

        let bidi = json!({
            "schema": "fart.worksheet/v1",
            "title": "ok\u{202e}evil",
            "cells": [{ "id": "a", "kind": "quantity", "value": 1.0, "unit": "1" }]
        });
        assert!(evaluate_worksheet(&bidi.to_string()).is_err());

        // Heavy-cell budget blocks > 8 heavy solver cells.
        let mut cells = Vec::new();
        for i in 0..9 {
            cells.push(json!({"id": format!("r{i}"), "kind": "bench", "volume_ml": 100.0, "area_mm2": 1.0, "cd": 0.8, "overpressure_pa": 930.0}));
        }
        let too_heavy = json!({"schema": "fart.worksheet/v1", "cells": cells});
        assert!(
            evaluate_worksheet(&too_heavy.to_string())
                .unwrap_err()
                .contains("budget")
        );
    }
}
