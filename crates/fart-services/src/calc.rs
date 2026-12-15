//! Wolfram-style typed calculation services: exact rational unit conversion,
//! correlated JCGM 100:2008 (GUM) uncertainty propagation, multi-branch root
//! finding (`FindRoot` / `Reduce`), and nonlinear Levenberg-Marquardt blowdown
//! trace fitting (`NonlinearModelFit`).
//!
//! Pure offline Rust, zero external network or code execution, `#![forbid(unsafe_code)]`.

use crate::agent_play::sha256_hex;
use crate::json::{Limits, document};
use crate::profiles::{has_unsafe_text_char, sanitize_token};
use fart_core::fit::{TraceFitConfig, TraceObservable, TraceObservation, fit_blowdown_trace};
use fart_core::quantities::{
    GumExpression, UncertainInput, all_units, convert_quantity, propagate_correlated_gum,
};
use fart_core::roots::{BenchUnknown, solve_feasible_interval_t99, solve_mach_area};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

/// Schema for unit catalog listing.
pub const CALC_UNITS_SCHEMA: &str = "fart.calc-units/v1";
/// Schema for unit conversion with exact rational factor and uncertainty.
pub const CALC_CONVERT_SCHEMA: &str = "fart.calc-convert/v1";
/// Schema for correlated GUM uncertainty propagation.
pub const CALC_PROPAGATE_SCHEMA: &str = "fart.calc-propagate/v1";
/// Schema for multi-branch isentropic Mach-area root finding.
pub const CALC_ROOTS_SCHEMA: &str = "fart.calc-roots/v1";
/// Schema for bounded `t99` feasible-interval enclosure.
pub const CALC_INTERVAL_SCHEMA: &str = "fart.calc-feasible-interval/v1";
/// Schema for Levenberg-Marquardt nonlinear blowdown trace fitting.
pub const CALC_FIT_SCHEMA: &str = "fart.calc-fit/v1";

/// Maximum CSV bytes accepted by `calc_fit_csv_json`.
pub const MAX_FIT_CSV_BYTES: usize = 2 * 1024 * 1024;
/// Maximum trace rows accepted by `calc_fit_csv_json`.
pub const MAX_FIT_ROWS: usize = 2048;

fn canonical_digest(v: &Value) -> String {
    let canon = to_canonical_json(v).unwrap_or_else(|_| v.to_string());
    sha256_hex(canon.as_bytes())
}

fn stamp_digest(mut payload: Value) -> String {
    let digest = canonical_digest(&payload);
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("record_sha256".to_owned(), json!(digest));
    }
    payload.to_string()
}

/// List all supported SI & aerospace units with exact rational conversion factors and frames.
pub fn calc_units_json() -> String {
    let units: Vec<Value> = all_units()
        .iter()
        .map(|u| {
            json!({
                "symbol": u.symbol,
                "name": u.name,
                "dimension": u.dimension.label(),
                "frame": u.frame.as_str(),
                "exact_scale_to_si": u.scale_to_si.format_exact(),
                "exact_offset_to_si": u.offset_to_si.format_exact()
            })
        })
        .collect();
    stamp_digest(json!({
        "schema": CALC_UNITS_SCHEMA,
        "count": units.len(),
        "units": units,
        "nonclaim": "Exact NIST/SI conversion definitions and reference-frame guards; unit conversion does not validate a physical measurement."
    }))
}

/// Convert one quantity with optional 1-sigma uncertainty and optional ambient pressure reference.
pub fn calc_convert_json(
    value_raw: &str,
    sigma: Option<f64>,
    from_unit: &str,
    to_unit: &str,
    ambient_pa: Option<f64>,
    ambient_sigma_pa: Option<f64>,
) -> Result<String, String> {
    if value_raw.chars().any(has_unsafe_text_char)
        || from_unit.chars().any(has_unsafe_text_char)
        || to_unit.chars().any(has_unsafe_text_char)
    {
        return Err("control or bidirectional characters are not allowed".to_owned());
    }
    if value_raw.len() > 64 || from_unit.len() > 32 || to_unit.len() > 32 {
        return Err("conversion arguments exceed bounded length".to_owned());
    }
    let value: f64 = value_raw
        .trim()
        .parse()
        .map_err(|_| format!("invalid finite numeric value '{value_raw}'"))?;
    let res = convert_quantity(
        value,
        Some(value_raw),
        sigma,
        from_unit,
        to_unit,
        ambient_pa,
        ambient_sigma_pa,
    )?;
    Ok(stamp_digest(json!({
        "schema": CALC_CONVERT_SCHEMA,
        "input": {
            "value": res.input_value,
            "raw_literal": value_raw.trim(),
            "sigma": sigma,
            "unit": res.from.symbol,
            "dimension": res.from.dimension.label(),
            "frame": res.from.frame.as_str()
        },
        "output": {
            "value": res.output_value,
            "sigma": res.output_sigma,
            "unit": res.to.symbol,
            "dimension": res.to.dimension.label(),
            "frame": res.to.frame.as_str(),
            "exact_scale_factor": res.exact_scale_factor.map(|r| r.format_exact()),
            "exact_output_rational": res.exact_output_rational.map(|r| r.format_exact())
        },
        "ambient_reference": {
            "used": res.used_ambient_reference,
            "ambient_pa": ambient_pa,
            "ambient_sigma_pa": ambient_sigma_pa
        },
        "first_numerical_approximation": res.first_numerical_approximation,
        "nonclaim": "Dimensional and frame-safe conversion only; does not establish sensor calibration or empirical validity."
    })))
}

/// Run JCGM 100:2008 correlated GUM uncertainty propagation from a structured JSON request.
pub fn calc_propagate_json(raw_json: &str) -> Result<String, String> {
    if raw_json.len() > 65_536 {
        return Err("propagation request exceeds 64 KiB limit".to_owned());
    }
    let doc: Value = document(raw_json.as_bytes(), Limits::COMMAND)
        .map_err(|d| format!("invalid JSON: {} at {}", d.reason_code, d.path))?;
    let obj = doc
        .as_object()
        .ok_or_else(|| "propagation request must be a JSON object".to_owned())?;
    for key in obj.keys() {
        if !matches!(key.as_str(), "expression" | "inputs" | "correlation") {
            return Err(format!(
                "unknown propagation field '{}'",
                sanitize_token(key)
            ));
        }
    }
    let expr_str = obj
        .get("expression")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing string field 'expression'".to_owned())?;
    let expr = GumExpression::parse(expr_str).ok_or_else(|| {
        format!(
            "unknown expression '{}'; expected difference|sum|ratio|product|ideal_gas_mass|pressure_ratio",
            sanitize_token(expr_str)
        )
    })?;
    let inp_arr = obj
        .get("inputs")
        .and_then(Value::as_array)
        .ok_or_else(|| "missing array field 'inputs'".to_owned())?;
    if inp_arr.is_empty() || inp_arr.len() > 16 {
        return Err("inputs array must contain 1..=16 entries".to_owned());
    }
    let mut inputs = Vec::with_capacity(inp_arr.len());
    for (idx, item) in inp_arr.iter().enumerate() {
        let m = item
            .as_object()
            .ok_or_else(|| format!("inputs[{idx}] must be an object"))?;
        for k in m.keys() {
            if !matches!(k.as_str(), "name" | "value" | "sigma" | "unit") {
                return Err(format!(
                    "unknown field '{}' in inputs[{idx}]",
                    sanitize_token(k)
                ));
            }
        }
        let name = m
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("inputs[{idx}].name must be a string"))?;
        let unit = m.get("unit").and_then(Value::as_str).unwrap_or("1");
        if name.chars().any(has_unsafe_text_char)
            || unit.chars().any(has_unsafe_text_char)
            || name.len() > 64
            || unit.len() > 32
        {
            return Err(format!("inputs[{idx}] contains unsafe or overly long text"));
        }
        let value = m
            .get("value")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("inputs[{idx}].value must be a finite number"))?;
        let sigma = m
            .get("sigma")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("inputs[{idx}].sigma must be a finite number"))?;
        inputs.push(UncertainInput {
            name: name.to_owned(),
            value,
            sigma,
            unit: unit.to_owned(),
        });
    }
    let n = inputs.len();
    let correlation: Vec<Vec<f64>> = if let Some(corr_val) = obj.get("correlation") {
        let rows = corr_val
            .as_array()
            .ok_or_else(|| "correlation must be a 2D array".to_owned())?;
        if rows.len() != n {
            return Err("correlation row count must match inputs length".to_owned());
        }
        let mut mat = Vec::with_capacity(n);
        for (i, r) in rows.iter().enumerate() {
            let cols = r
                .as_array()
                .ok_or_else(|| format!("correlation[{i}] must be an array"))?;
            if cols.len() != n {
                return Err(format!(
                    "correlation[{i}] column count must match inputs length"
                ));
            }
            let mut row = Vec::with_capacity(n);
            for (j, c) in cols.iter().enumerate() {
                let v = c
                    .as_f64()
                    .ok_or_else(|| format!("correlation[{i}][{j}] must be a number"))?;
                row.push(v);
            }
            mat.push(row);
        }
        mat
    } else {
        (0..n)
            .map(|i| (0..n).map(|j| if i == j { 1.0 } else { 0.0 }).collect())
            .collect()
    };

    let res = propagate_correlated_gum(expr, &inputs, &correlation)?;
    let contrib: Vec<Value> = inputs
        .iter()
        .enumerate()
        .map(|(i, inp)| {
            json!({
                "name": inp.name,
                "unit": inp.unit,
                "value": inp.value,
                "sigma": inp.sigma,
                "partial_derivative": res.jacobian[i],
                "uncorrelated_variance": res.diagonal_variances[i]
            })
        })
        .collect();
    Ok(stamp_digest(json!({
        "schema": CALC_PROPAGATE_SCHEMA,
        "method": "JCGM 100:2008 (GUM) first-order correlated covariance propagation u(y)^2 = J Sigma J^T",
        "expression": res.expression.as_str(),
        "result": {
            "value": res.value,
            "sigma_1": res.sigma_1,
            "expanded_k2": res.expanded_k2,
            "uncorrelated_sigma_1": res.uncorrelated_sigma_1,
            "correlation_shift_fraction": res.correlation_shift_fraction,
            "correlation_min_eigenvalue": res.correlation_min_eigenvalue
        },
        "inputs": contrib,
        "nonclaim": "First-order linearized GUM propagation assumes small relative uncertainties and declared covariance validity."
    })))
}

/// Solve all physical branches of the isentropic Mach-area relation `A/A* = f(Ma, gamma)`.
pub fn calc_mach_area_json(area_ratio: f64, gamma: f64) -> Result<String, String> {
    let sol = solve_mach_area(area_ratio, gamma)?;
    let branches: Vec<Value> = sol
        .branches
        .iter()
        .map(|b| {
            json!({
                "branch": b.branch,
                "mach": b.mach,
                "p_over_p0": b.p_over_p0,
                "t_over_t0": b.t_over_t0,
                "residual": b.residual,
                "bracket_width": b.bracket_width,
                "iterations": b.iterations
            })
        })
        .collect();
    Ok(stamp_digest(json!({
        "schema": CALC_ROOTS_SCHEMA,
        "equation": "isentropic_mach_area",
        "area_ratio": sol.area_ratio,
        "gamma": sol.gamma,
        "classification": sol.classification.as_str(),
        "branch_count": branches.len(),
        "branches": branches,
        "explanation": sol.explanation,
        "nonclaim": "Quasi-1D steady isentropic ideal-gas area-Mach relation; ignores friction, shocks, and real-gas effects."
    })))
}

/// Solve the bounded feasible interval for one bench parameter given `t99 +/- half_width_s`.
pub fn calc_feasible_interval_json(
    target_t99_s: f64,
    half_width_s: f64,
    unknown_str: &str,
    fixed: [f64; 4],
    domain_lo: f64,
    domain_hi: f64,
) -> Result<String, String> {
    let unknown = BenchUnknown::parse(unknown_str).ok_or_else(|| {
        format!(
            "unknown bench variable '{}'; expected volume_ml|area_mm2|cd|overpressure_pa",
            sanitize_token(unknown_str)
        )
    })?;
    let res = solve_feasible_interval_t99(
        target_t99_s,
        half_width_s,
        unknown,
        fixed,
        domain_lo,
        domain_hi,
    )?;
    Ok(stamp_digest(json!({
        "schema": CALC_INTERVAL_SCHEMA,
        "unknown": res.unknown.as_str(),
        "unit": res.unknown.unit(),
        "target_t99_s": res.target_t99_s,
        "half_width_s": res.half_width_s,
        "fixed_reference_quad": {
            "volume_ml": fixed[0],
            "area_mm2": fixed[1],
            "cd": fixed[2],
            "overpressure_pa": fixed[3]
        },
        "domain": res.domain,
        "domain_t99_range_s": res.domain_t99_range_s,
        "classification": res.classification.as_str(),
        "nominal_x": res.nominal_x,
        "feasible_interval": res.feasible_interval,
        "clipped_lower": res.clipped_lower,
        "clipped_upper": res.clipped_upper,
        "explanation": res.explanation,
        "nonclaim": "Single-variable feasible enclosure under the rigid-isothermal Earth-air blowdown model; fixing other parameters masks multi-parameter degeneracy."
    })))
}

/// Fit a CSV blowdown trace (`time_s,value,sigma`) with optional holdout split timestamp.
pub fn calc_fit_csv_json(
    csv_text: &str,
    observable_str: &str,
    initial_guess: [f64; 4],
    free_mask: [bool; 4],
    holdout_after_s: Option<f64>,
) -> Result<String, String> {
    if csv_text.len() > MAX_FIT_CSV_BYTES {
        return Err("trace CSV exceeds 2 MiB limit".to_owned());
    }
    let observable = TraceObservable::parse(observable_str).ok_or_else(|| {
        format!(
            "unknown observable '{}'; expected gauge_pressure_pa|mass_flow_kg_s",
            sanitize_token(observable_str)
        )
    })?;
    if let Some(h) = holdout_after_s
        && (!h.is_finite() || h <= 0.0)
    {
        return Err("holdout_after_s must be finite and > 0".to_owned());
    }

    let stripped = csv_text.strip_prefix('\u{feff}').unwrap_or(csv_text);
    let mut lines = stripped.lines().filter(|l| !l.trim().is_empty());
    let header_line = lines.next().ok_or_else(|| "empty trace CSV".to_owned())?;
    let headers: Vec<&str> = header_line.split(',').map(str::trim).collect();
    let mut seen_headers = std::collections::BTreeSet::new();
    for h in &headers {
        if !seen_headers.insert(*h) {
            return Err(format!("duplicate CSV header '{}'", sanitize_token(h)));
        }
    }
    let t_col = headers
        .iter()
        .position(|h| *h == "time_s")
        .ok_or_else(|| "CSV header must include 'time_s'".to_owned())?;
    let val_matches: Vec<usize> = headers
        .iter()
        .enumerate()
        .filter_map(|(idx, h)| {
            if *h == "value" || *h == observable.as_str() {
                Some(idx)
            } else {
                None
            }
        })
        .collect();
    if val_matches.len() != 1 {
        return Err(format!(
            "CSV header must include exactly one of 'value' or '{}'",
            observable.as_str()
        ));
    }
    let v_col = val_matches[0];
    let s_col = headers
        .iter()
        .position(|h| *h == "sigma")
        .ok_or_else(|| "CSV header must include 'sigma'".to_owned())?;

    let mut train = Vec::new();
    let mut holdout = Vec::new();
    for (row_idx, raw_line) in lines.enumerate() {
        if train.len() + holdout.len() >= MAX_FIT_ROWS {
            return Err(format!("trace CSV exceeds maximum {MAX_FIT_ROWS} rows"));
        }
        let cols: Vec<&str> = raw_line.split(',').map(str::trim).collect();
        if cols.len() != headers.len() {
            return Err(format!(
                "CSV row {} has {} columns (expected {})",
                row_idx + 2,
                cols.len(),
                headers.len()
            ));
        }
        let time_s: f64 = cols[t_col]
            .parse()
            .map_err(|_| format!("invalid time_s on row {}", row_idx + 2))?;
        let value: f64 = cols[v_col]
            .parse()
            .map_err(|_| format!("invalid value on row {}", row_idx + 2))?;
        let sigma: f64 = cols[s_col]
            .parse()
            .map_err(|_| format!("invalid sigma on row {}", row_idx + 2))?;
        let obs = TraceObservation {
            time_s,
            value,
            sigma,
        };
        if holdout_after_s.is_some_and(|cut| time_s > cut) {
            holdout.push(obs);
        } else {
            train.push(obs);
        }
    }

    let cfg = TraceFitConfig {
        observable,
        initial_guess,
        free_mask,
        ..TraceFitConfig::default()
    };
    let fit = fit_blowdown_trace(&cfg, &train, &holdout)?;

    let params_json: Vec<Value> = fit
        .parameters
        .iter()
        .map(|p| {
            json!({
                "name": p.name,
                "unit": p.unit,
                "value": p.value,
                "free": p.free,
                "sigma_1": p.sigma_1,
                "uncertainty_withheld": p.uncertainty_withheld
            })
        })
        .collect();
    let map_bands = |bands: &[fart_core::fit::PredictionBandPoint]| -> Vec<Value> {
        bands
            .iter()
            .map(|b| {
                json!({
                    "time_s": b.time_s,
                    "observed": b.observed,
                    "predicted": b.predicted,
                    "residual": b.residual,
                    "prediction_sigma_1": b.prediction_sigma_1,
                    "band_1sigma": b.band_1sigma,
                    "band_2sigma": b.band_2sigma
                })
            })
            .collect()
    };

    Ok(stamp_digest(json!({
        "schema": CALC_FIT_SCHEMA,
        "observable": fit.observable.as_str(),
        "unit": fit.observable.unit(),
        "train_count": train.len(),
        "holdout_count": holdout.len(),
        "iterations": fit.iterations,
        "converged": fit.converged,
        "parameters": params_json,
        "identifiable_conductance": {
            "cd_a_mm2": fit.conductance_cd_a_mm2,
            "sigma_mm2": fit.conductance_sigma_mm2
        },
        "goodness_of_fit": {
            "chi2": fit.chi2,
            "dof": fit.dof,
            "reduced_chi2": fit.reduced_chi2,
            "train_rmse": fit.train_rmse,
            "holdout_rmse": fit.holdout_rmse,
            "holdout_chi2": fit.holdout_chi2
        },
        "identifiability": {
            "free_count": fit.free_count,
            "numerical_rank": fit.numerical_rank,
            "singular_values": fit.singular_values,
            "condition_number": fit.condition_number,
            "rank_deficient": fit.rank_deficient,
            "null_direction": fit.null_direction
        },
        "jacobian_step_audit": {
            "step_sizes": fit.jacobian_audit.step_sizes,
            "max_relative_drift": fit.jacobian_audit.max_relative_drift,
            "stable": fit.jacobian_audit.stable
        },
        "train_bands": map_bands(&fit.train_bands),
        "holdout_bands": map_bands(&fit.holdout_bands),
        "nonclaim": "Nonlinear weighted least-squares fit against the rigid-isothermal blowdown model with declared Gaussian noise; withheld uncertainties indicate non-identifiable flat manifolds."
    })))
}
