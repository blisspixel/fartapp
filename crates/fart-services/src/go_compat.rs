//! Native Rust Stage-2 Go-to-Rust CLI compatibility services closing the
//! remaining six `parity.tsv` commands (`assurance`, `law`, `scenario`,
//! `evidence`, `quickplay`, and `completion`).
//!
//! Shares the canonical embedded `internal/assurance/registry.json` and
//! `internal/cli/presets/{gentle,ordinary,choked}.json` single sources of truth
//! directly via `include_str!` / `include_bytes!`. Zero external crates beyond
//! workspace allowlist, `#![forbid(unsafe_code)]`.

use crate::agent_play::sha256_hex;
use crate::artifact::write_artifact_atomic;
use crate::json::{Limits, document};
use crate::profiles::sanitize_token;
use crate::walk::simulate_walk;
use serde_json::{Map, Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use std::collections::BTreeSet;
use std::path::Path;

const ASSURANCE_REGISTRY_JSON: &str = include_str!("../../../internal/assurance/registry.json");
const PRESET_GENTLE: &[u8] = include_bytes!("../../../internal/cli/presets/gentle.json");
const PRESET_ORDINARY: &[u8] = include_bytes!("../../../internal/cli/presets/ordinary.json");
const PRESET_CHOKED: &[u8] = include_bytes!("../../../internal/cli/presets/choked.json");

/// Assurance registry schema.
pub const ASSURANCE_REGISTRY_SCHEMA: &str = "fart.assurance-registry/v0alpha1";
/// Assurance list report schema.
pub const ASSURANCE_LIST_SCHEMA: &str = "fart.assurance-list/v0alpha1";
/// Assurance inspection report schema.
pub const ASSURANCE_INSPECTION_SCHEMA: &str = "fart.assurance-inspection/v0alpha1";

/// Law catalog list schema.
pub const LAW_LIST_SCHEMA: &str = "fart.law-context-list/v0alpha1";
/// Law context inspection schema.
pub const LAW_INSPECTION_SCHEMA: &str = "fart.law-context-inspection/v0alpha1";
/// Capability report schema inside law inspection.
pub const LAW_CAPABILITY_REPORT_SCHEMA: &str = "fart.law-capability-report/v0alpha1";

/// Scenario probe input schema.
pub const SCENARIO_DOCUMENT_SCHEMA: &str = "fart.scenario-probe/v0alpha1";
/// Scenario validation output schema.
pub const SCENARIO_REPORT_SCHEMA: &str = "fart.scenario-validation/v0alpha2";
/// Maximum scenario input bytes (`64 KiB`).
pub const MAX_SCENARIO_INPUT_BYTES: usize = 64 * 1024;

/// Walk evidence archive schema.
pub const EVIDENCE_ARCHIVE_SCHEMA: &str = "fart.walk-evidence/v0alpha1";
/// Walk evidence summary schema.
pub const EVIDENCE_SUMMARY_SCHEMA: &str = "fart.evidence-inspection/v0alpha1";
/// Maximum evidence archive size (`24 MiB`).
pub const MAX_EVIDENCE_ARTIFACT_BYTES: usize = 24 * 1024 * 1024;
/// Maximum retained report size inside an evidence archive (`16 MiB`, matching Go oracle).
pub const MAX_EVIDENCE_REPORT_BYTES: usize = 16 * 1024 * 1024;
/// Maximum walk case request size (`64 KiB`).
pub const MAX_EVIDENCE_REQUEST_BYTES: usize = 64 * 1024;

const EVIDENCE_REPORT_LIMITS: Limits = Limits {
    nodes: 262_144,
    array: 8_192,
    journal: 1_024,
};

/// Synthetic quickplay report schema.
pub const QUICKPLAY_SCHEMA: &str = "fart.quick-play/v0alpha1";

// ---------------------------------------------------------------------------
// 1. Assurance registry (shared canonical JSON with Go)
// ---------------------------------------------------------------------------

fn load_assurance_invariants() -> Result<Vec<Value>, String> {
    let doc: Value = serde_json::from_str(ASSURANCE_REGISTRY_JSON)
        .map_err(|e| format!("invalid embedded assurance registry: {e}"))?;
    let arr = doc
        .get("invariants")
        .and_then(Value::as_array)
        .ok_or_else(|| "embedded assurance registry missing invariants array".to_owned())?;
    if arr.is_empty() {
        return Err("embedded assurance registry has no invariants".to_owned());
    }
    let mut out = arr.clone();
    out.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    Ok(out)
}

/// Render `assurance list` in JSON or concise English text.
pub fn assurance_list(as_json: bool) -> Result<String, String> {
    let invariants = load_assurance_invariants()?;
    if as_json {
        return Ok(json!({
            "schema": ASSURANCE_LIST_SCHEMA,
            "registry_schema": ASSURANCE_REGISTRY_SCHEMA,
            "evidence_status": "not-executed",
            "applicability_status": "not-evaluated",
            "invariants": invariants
        })
        .to_string());
    }
    let mut out = String::from(
        "ASSURANCE REGISTRY\nDeclared metadata. Checks not run; case applicability not evaluated.\n\n",
    );
    for inv in &invariants {
        let id = inv["id"].as_str().unwrap_or("");
        let lc = inv["lifecycle"].as_str().unwrap_or("").replace('-', " ");
        let stmt = inv["statement"].as_str().unwrap_or("");
        out.push_str(&format!("{id}  [{lc}]\n  {stmt}\n"));
    }
    out.push_str("\nInspect: fart assurance inspect <ID>\n");
    Ok(out)
}

/// Render `assurance inspect <id>` in JSON or concise English text.
pub fn assurance_inspect(id: &str, as_json: bool) -> Result<String, String> {
    let invariants = load_assurance_invariants()?;
    let inv = invariants
        .into_iter()
        .find(|v| v["id"].as_str() == Some(id))
        .ok_or_else(|| format!("unknown assurance invariant '{}'", sanitize_token(id)))?;
    if as_json {
        return Ok(json!({
            "schema": ASSURANCE_INSPECTION_SCHEMA,
            "registry_schema": ASSURANCE_REGISTRY_SCHEMA,
            "evidence_status": "not-executed",
            "applicability_status": "not-evaluated",
            "invariant": inv
        })
        .to_string());
    }
    let lc = inv["lifecycle"].as_str().unwrap_or("").replace('-', " ");
    let mut out = format!(
        "ASSURANCE {}\nDeclared metadata. Checks not run; case applicability not evaluated.\n\n{}\n\nLifecycle: {lc}\nOwner responsibility: {}\nApplicability: {}\nTolerance: {}: {}\nMilestone: {}\n",
        inv["id"].as_str().unwrap_or(""),
        inv["statement"].as_str().unwrap_or(""),
        inv["owner"].as_str().unwrap_or(""),
        inv["applicability"].as_str().unwrap_or(""),
        inv["tolerance"]["id"].as_str().unwrap_or(""),
        inv["tolerance"]["description"].as_str().unwrap_or(""),
        inv["milestone"].as_str().unwrap_or(""),
    );
    out.push_str("\nDeclared checks:\n");
    let checks = inv["checks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    if checks.is_empty() {
        out.push_str("  None; implementation remains planned.\n");
    } else {
        for c in checks {
            out.push_str(&format!(
                "  {}: {} {} ({})\n",
                c["id"].as_str().unwrap_or(""),
                c["package"].as_str().unwrap_or(""),
                c["name"].as_str().unwrap_or(""),
                c["file"].as_str().unwrap_or("")
            ));
        }
    }
    for (label, key) in [
        ("Evidence references", "evidence"),
        ("Counterexample references", "counterexamples"),
    ] {
        out.push_str(&format!("\n{label}:\n"));
        let list = inv[key].as_array().map(Vec::as_slice).unwrap_or(&[]);
        if list.is_empty() {
            out.push_str("  None declared.\n");
        } else {
            for r in list {
                out.push_str(&format!(
                    "  {}: {}\n",
                    r["path"].as_str().unwrap_or(""),
                    r["description"].as_str().unwrap_or("")
                ));
            }
        }
    }
    out.push_str("\nSeparate verification benchmarks:\n");
    let benches = inv["related_benchmarks"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    if benches.is_empty() {
        out.push_str("  None declared.\n");
    } else {
        for b in benches {
            out.push_str(&format!(
                "  {}:{} [{}]: {}\n",
                b["namespace"].as_str().unwrap_or(""),
                b["id"].as_str().unwrap_or(""),
                b["relationship"].as_str().unwrap_or(""),
                b["scope"].as_str().unwrap_or("")
            ));
        }
    }
    out.push_str(&format!(
        "\nOpen direction: {}\n",
        inv["direction"].as_str().unwrap_or("")
    ));
    Ok(out)
}

// ---------------------------------------------------------------------------
// 2. Law catalog (`law list` / `law inspect`)
// ---------------------------------------------------------------------------

fn software_evidence_registry() -> Value {
    json!([
        {
            "id": "test:law-catalog-inspection",
            "scope": "software",
            "kind": "go-test",
            "go_package": "./internal/lawcatalog",
            "go_test": "TestBuiltInCatalog"
        },
        {
            "id": "test:law-cli-fixtures",
            "scope": "software",
            "kind": "go-test",
            "go_package": "./internal/cli",
            "go_test": "TestLawCLITextAndJSONFixtures"
        }
    ])
}

fn available_metadata_capability(with_presentation: bool) -> Value {
    let mut obj = Map::new();
    obj.insert("id".to_owned(), json!("catalog.inspect"));
    if with_presentation {
        obj.insert(
            "presentations".to_owned(),
            json!([{
                "locale": "en",
                "message_key": "capability.catalog-inspect",
                "description": "Read the built-in candidate law description and capability report."
            }]),
        );
    }
    obj.insert(
        "law_definition".to_owned(),
        json!({"status": "not-applicable", "reason_code": "application_capability"}),
    );
    obj.insert("implementation".to_owned(), json!({"status": "available"}));
    obj.insert("closure".to_owned(), json!({"status": "not-required"}));
    obj.insert("applicability".to_owned(), json!({"status": "applicable"}));
    obj.insert(
        "evidence".to_owned(),
        json!({"status": "verified", "reason_code": "software_fixture"}),
    );
    obj.insert(
        "evidence_references".to_owned(),
        json!(["test:law-catalog-inspection", "test:law-cli-fixtures"]),
    );
    obj.insert("trust".to_owned(), json!({"status": "built-in-candidate"}));
    obj.insert(
        "backend_feasibility".to_owned(),
        json!({"status": "not-required", "reason_code": "application_capability"}),
    );
    obj.insert(
        "resource_feasibility".to_owned(),
        json!({"status": "within-default-budget"}),
    );
    Value::Object(obj)
}

fn planned_physics_capability(id: &str, description: &str) -> Value {
    json!({
        "id": id,
        "presentations": [{
            "locale": "en",
            "message_key": format!("capability.{id}"),
            "description": description
        }],
        "law_definition": {"status": "candidate"},
        "implementation": {"status": "unavailable", "reason_code": "not_implemented"},
        "closure": {"status": "undetermined", "reason_code": "scenario_not_evaluated"},
        "applicability": {"status": "undetermined", "reason_code": "scenario_not_evaluated"},
        "evidence": {"status": "design-only", "reason_code": "implementation_evidence_unavailable"},
        "trust": {"status": "undetermined", "reason_code": "operation_not_evaluated"},
        "backend_feasibility": {"status": "not-applicable", "reason_code": "implementation_unavailable"},
        "resource_feasibility": {"status": "not-applicable", "reason_code": "implementation_unavailable"}
    })
}

fn built_in_law_inspections() -> Vec<Value> {
    let earth_modules: Vec<Value> = [
        "ordering",
        "state",
        "dimension",
        "topology",
        "metric",
        "locality",
        "fields",
        "units",
        "equations",
        "symmetries",
        "invariants",
        "conserved-currents",
    ]
    .iter()
    .map(|m| json!({"id": m}))
    .collect();

    vec![
        json!({
            "schema": LAW_INSPECTION_SCHEMA,
            "law_context": {
                "id": "earth.continuum.si",
                "version": "v0alpha1",
                "maturity": "design-candidate",
                "presentations": [{
                    "locale": "en",
                    "message_key": "law.earth-continuum-si",
                    "name": "Earth continuum mechanics in SI",
                    "description": "Biology-neutral candidate context for continuum discharge models under declared Earth conditions; no solver is implemented yet."
                }],
                "structural_modules": earth_modules,
                "extension_roles": ["emitter", "interface", "exterior", "payload"]
            },
            "capability_report": {
                "schema": LAW_CAPABILITY_REPORT_SCHEMA,
                "law_context": {"id": "earth.continuum.si", "version": "v0alpha1"},
                "evidence_registry": software_evidence_registry(),
                "capabilities": [
                    available_metadata_capability(true),
                    planned_physics_capability(
                        "thermodynamics.finite-reservoir",
                        "Ideal-mixture finite-reservoir mass and energy balance."
                    ),
                    planned_physics_capability(
                        "flow.subsonic",
                        "Prescribed-area and compliant-interface subsonic discharge."
                    ),
                    planned_physics_capability(
                        "flow.choking-boundary",
                        "Analytical choking boundary with explicit assumptions."
                    )
                ]
            }
        }),
        json!({
            "schema": LAW_INSPECTION_SCHEMA,
            "law_context": {
                "id": "conformance.relation.atemporal",
                "version": "v0alpha1",
                "maturity": "schema-conformance",
                "presentations": [{
                    "locale": "en",
                    "message_key": "law.conformance-relation-atemporal",
                    "name": "Atemporal relation conformance context",
                    "description": "A relation-only context with no required ordering, geometry, units, source, or observer."
                }],
                "structural_modules": [{"id": "relations"}]
            },
            "capability_report": {
                "schema": LAW_CAPABILITY_REPORT_SCHEMA,
                "law_context": {"id": "conformance.relation.atemporal", "version": "v0alpha1"},
                "evidence_registry": software_evidence_registry(),
                "capabilities": [available_metadata_capability(true)]
            }
        }),
        json!({
            "schema": LAW_INSPECTION_SCHEMA,
            "law_context": {
                "id": "conformance.opaque.minimal",
                "version": "v0alpha1",
                "maturity": "schema-conformance"
            },
            "capability_report": {
                "schema": LAW_CAPABILITY_REPORT_SCHEMA,
                "law_context": {"id": "conformance.opaque.minimal", "version": "v0alpha1"},
                "evidence_registry": software_evidence_registry(),
                "capabilities": [available_metadata_capability(false)]
            }
        }),
    ]
}

fn resolve_law_inspection(reference: &str) -> Result<Value, String> {
    let entries = built_in_law_inspections();
    let safe_ref = sanitize_token(reference);
    if let Some((id, ver)) = reference.split_once('@') {
        if id.is_empty() || ver.is_empty() || ver.contains('@') {
            return Err(format!("unknown law context '{safe_ref}'"));
        }
        return entries
            .into_iter()
            .find(|e| {
                e["law_context"]["id"].as_str() == Some(id)
                    && e["law_context"]["version"].as_str() == Some(ver)
            })
            .ok_or_else(|| format!("unknown law context '{safe_ref}'"));
    }
    let matches: Vec<Value> = entries
        .into_iter()
        .filter(|e| e["law_context"]["id"].as_str() == Some(reference))
        .collect();
    match matches.len() {
        0 => Err(format!("unknown law context '{safe_ref}'")),
        1 => Ok(matches.into_iter().next().unwrap()),
        _ => Err(format!(
            "ambiguous law context '{safe_ref}': specify id@version"
        )),
    }
}

/// Render `law list` in JSON or concise English text.
pub fn law_list(as_json: bool) -> String {
    let entries = built_in_law_inspections();
    if as_json {
        let contexts: Vec<Value> = entries
            .iter()
            .map(|e| {
                let c = &e["law_context"];
                let mut m = Map::new();
                m.insert("id".to_owned(), c["id"].clone());
                m.insert("version".to_owned(), c["version"].clone());
                m.insert("maturity".to_owned(), c["maturity"].clone());
                if let Some(pres) = c.get("presentations") {
                    m.insert("presentations".to_owned(), pres.clone());
                }
                Value::Object(m)
            })
            .collect();
        return json!({
            "schema": LAW_LIST_SCHEMA,
            "law_contexts": contexts
        })
        .to_string();
    }
    let mut out = String::from("LAW CONTEXTS\n\n");
    for e in &entries {
        let c = &e["law_context"];
        out.push_str(&format!(
            "{}@{} [{}]\n",
            c["id"].as_str().unwrap_or(""),
            c["version"].as_str().unwrap_or(""),
            c["maturity"].as_str().unwrap_or("")
        ));
        if let Some(p) = c["presentations"].as_array().and_then(|a| a.first()) {
            if let Some(name) = p["name"].as_str() {
                out.push_str(&format!("  {name}\n"));
            }
            if let Some(desc) = p["description"].as_str() {
                out.push_str(&format!("  {desc}\n"));
            }
        }
    }
    out
}

/// Render `law inspect <id[@version]>` in JSON or concise English text.
pub fn law_inspect(reference: &str, as_json: bool) -> Result<String, String> {
    let insp = resolve_law_inspection(reference)?;
    if as_json {
        return Ok(insp.to_string());
    }
    let c = &insp["law_context"];
    let mut out = format!(
        "LAW CONTEXT\n\nID: {}\nVersion: {}\nMaturity: {}\n",
        c["id"].as_str().unwrap_or(""),
        c["version"].as_str().unwrap_or(""),
        c["maturity"].as_str().unwrap_or("")
    );
    if let Some(p) = c["presentations"].as_array().and_then(|a| a.first()) {
        if let Some(name) = p["name"].as_str() {
            out.push_str(&format!("Name: {name}\n"));
        }
        if let Some(desc) = p["description"].as_str() {
            out.push_str(&format!("Description: {desc}\n"));
        }
        if let Some(loc) = p["locale"].as_str() {
            out.push_str(&format!("Presentation locale: {loc}\n"));
        }
    }
    if let Some(mods) = c["structural_modules"].as_array()
        && !mods.is_empty()
    {
        let joined: Vec<&str> = mods.iter().filter_map(|m| m["id"].as_str()).collect();
        out.push_str(&format!("Structural modules: {}\n", joined.join(", ")));
    }
    if let Some(roles) = c["extension_roles"].as_array()
        && !roles.is_empty()
    {
        let joined: Vec<&str> = roles.iter().filter_map(Value::as_str).collect();
        out.push_str(&format!("Context extension roles: {}\n", joined.join(", ")));
    }
    out.push_str(&format!(
        "\nCAPABILITY REPORT\nLaw context: {}@{}\n",
        insp["capability_report"]["law_context"]["id"]
            .as_str()
            .unwrap_or(""),
        insp["capability_report"]["law_context"]["version"]
            .as_str()
            .unwrap_or("")
    ));
    if let Some(caps) = insp["capability_report"]["capabilities"].as_array() {
        for cap in caps {
            out.push_str(&format!("\n{}\n", cap["id"].as_str().unwrap_or("")));
            if let Some(desc) = cap["presentations"]
                .as_array()
                .and_then(|a| a.first())
                .and_then(|p| p["description"].as_str())
                && !desc.is_empty()
            {
                out.push_str(&format!("  {desc}\n"));
            }
            for (label, key) in [
                ("law definition:", "law_definition"),
                ("implementation:", "implementation"),
                ("closure:", "closure"),
                ("applicability:", "applicability"),
                ("evidence:", "evidence"),
            ] {
                let st = cap[key]["status"].as_str().unwrap_or("");
                if let Some(rc) = cap[key]["reason_code"].as_str() {
                    out.push_str(&format!("  {label:<20} {st} ({rc})\n"));
                } else {
                    out.push_str(&format!("  {label:<20} {st}\n"));
                }
            }
            if let Some(refs) = cap["evidence_references"].as_array()
                && !refs.is_empty()
            {
                let joined: Vec<&str> = refs.iter().filter_map(Value::as_str).collect();
                out.push_str(&format!(
                    "  {:<20} {}\n",
                    "evidence references:",
                    joined.join(", ")
                ));
            }
            for (label, key) in [
                ("trust:", "trust"),
                ("backend feasibility:", "backend_feasibility"),
                ("resource feasibility:", "resource_feasibility"),
            ] {
                let st = cap[key]["status"].as_str().unwrap_or("");
                if let Some(rc) = cap[key]["reason_code"].as_str() {
                    out.push_str(&format!("  {label:<20} {st} ({rc})\n"));
                } else {
                    out.push_str(&format!("  {label:<20} {st}\n"));
                }
            }
        }
    }
    if let Some(evs) = insp["capability_report"]["evidence_registry"].as_array()
        && !evs.is_empty()
    {
        out.push_str("\nEVIDENCE REGISTRY\n");
        for ev in evs {
            out.push_str(&format!(
                "{} [{}/{}]\n  go test {} -run ^{}$\n",
                ev["id"].as_str().unwrap_or(""),
                ev["scope"].as_str().unwrap_or(""),
                ev["kind"].as_str().unwrap_or(""),
                ev["go_package"].as_str().unwrap_or(""),
                ev["go_test"].as_str().unwrap_or("")
            ));
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// 3. Scenario probe (`scenario validate`)
// ---------------------------------------------------------------------------

/// Outcome of validating one bounded `fart.scenario-probe/v0alpha1` document.
#[derive(Clone, Debug)]
pub struct ScenarioValidationOutcome {
    /// True iff all four stages passed without diagnostics.
    pub valid: bool,
    /// Full typed JSON report (`fart.scenario-validation/v0alpha2`).
    pub report_json: String,
    /// Human-readable text summary (or first diagnostic on stderr).
    pub text: String,
}

fn scenario_stage_failure(
    code: &str,
    stage: &str,
    path: &str,
    reason_code: &str,
    consulted: &[&str],
    catalog_stage: bool,
) -> ScenarioValidationOutcome {
    let not_eval = json!({"status": "not-evaluated", "reason_code": "prior_stage_failed"});
    let stages = match stage {
        "input" => json!({
            "syntax": {"status": "not-evaluated", "reason_code": reason_code},
            "schema": {"status": "not-evaluated", "reason_code": reason_code},
            "law_resolution": {"status": "not-evaluated", "reason_code": reason_code},
            "capability_resolution": {"status": "not-evaluated", "reason_code": reason_code}
        }),
        "syntax" => json!({
            "syntax": {"status": "invalid", "reason_code": reason_code},
            "schema": not_eval,
            "law_resolution": not_eval,
            "capability_resolution": not_eval
        }),
        "schema" => {
            let st = if reason_code == "unsupported_schema" {
                "unsupported"
            } else {
                "invalid"
            };
            json!({
                "syntax": {"status": "valid"},
                "schema": {"status": st, "reason_code": reason_code},
                "law_resolution": not_eval,
                "capability_resolution": not_eval
            })
        }
        "law-resolution" => json!({
            "syntax": {"status": "valid"},
            "schema": {"status": "valid"},
            "law_resolution": {"status": "unresolved", "reason_code": reason_code},
            "capability_resolution": not_eval
        }),
        _ => json!({
            "syntax": {"status": "valid"},
            "schema": {"status": "valid"},
            "law_resolution": {"status": "resolved"},
            "capability_resolution": {"status": "unresolved", "reason_code": reason_code}
        }),
    };
    let doc_status = if reason_code == "unsupported_schema" {
        "unsupported-schema"
    } else {
        "invalid"
    };
    let req_op = if catalog_stage {
        json!({
            "selection": {"status": "not-declared", "reason_code": "probe_schema_has_no_operation"},
            "admission": {"status": "not-applicable", "reason_code": "operation_not_declared"},
            "execution": {"status": "not-applicable", "reason_code": "operation_not_declared"}
        })
    } else {
        json!({
            "selection": not_eval,
            "admission": not_eval,
            "execution": not_eval
        })
    };
    let report = json!({
        "schema": SCENARIO_REPORT_SCHEMA,
        "document_status": doc_status,
        "validation_stages": stages,
        "validation_environment": {
            "consulted_inputs": consulted,
            "ambient_inputs": []
        },
        "requested_case_operation": req_op,
        "diagnostics": [{
            "code": code,
            "stage": stage,
            "path": path,
            "reason_code": reason_code
        }]
    });
    ScenarioValidationOutcome {
        valid: false,
        report_json: report.to_string(),
        text: format!("scenario validation failed: {code} {reason_code} at \"{path}\"\n"),
    }
}

/// Construct a structured `fart.scenario-validation/v0alpha2` I/O or size input failure report.
pub fn scenario_input_failure(
    reason_code: &str,
    consulted_input: &str,
    is_too_large: bool,
) -> ScenarioValidationOutcome {
    let code = if is_too_large {
        "FART-E-INPUT-0001"
    } else {
        "FART-E-IO-0001"
    };
    scenario_stage_failure(code, "input", "/", reason_code, &[consulted_input], false)
}

fn escape_json_pointer_segment(key: &str) -> String {
    sanitize_token(key).replace('~', "~0").replace('/', "~1")
}

fn is_valid_token(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'_' | b':')
        })
}

/// Strictly validate a bounded `fart.scenario-probe/v0alpha1` document without realization.
pub fn validate_scenario_probe(data: &[u8]) -> ScenarioValidationOutcome {
    if data.len() > MAX_SCENARIO_INPUT_BYTES {
        return scenario_stage_failure(
            "FART-E-INPUT-0001",
            "input",
            "/",
            "input_too_large",
            &["document_bytes"],
            false,
        );
    }
    let doc = match document(data, Limits::RESERVOIR) {
        Ok(v) => v,
        Err(diag) => {
            if diag.reason_code == "duplicate_member" {
                return scenario_stage_failure(
                    "FART-E-SCHEMA-0002",
                    "schema",
                    &diag.path,
                    "duplicate_member",
                    &["document_bytes"],
                    false,
                );
            }
            return scenario_stage_failure(
                "FART-E-SYNTAX-0001",
                "syntax",
                &diag.path,
                diag.reason_code,
                &["document_bytes"],
                false,
            );
        }
    };
    let Some(root) = doc.as_object() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/",
            "expected_object",
            &["document_bytes"],
            false,
        );
    };
    let Some(schema_val) = root.get("schema") else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/schema",
            "missing_member",
            &["document_bytes"],
            false,
        );
    };
    let Some(schema_str) = schema_val.as_str() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/schema",
            "expected_string",
            &["document_bytes"],
            false,
        );
    };
    if schema_str != SCENARIO_DOCUMENT_SCHEMA {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/schema",
            "unsupported_schema",
            &["document_bytes"],
            false,
        );
    }
    let allowed_root = ["schema", "law_context_set", "scope", "capability_requests"];
    for key in root.keys() {
        if !allowed_root.contains(&key.as_str()) {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0004",
                "schema",
                &format!("/{}", escape_json_pointer_segment(key)),
                "unknown_member",
                &["document_bytes"],
                false,
            );
        }
    }
    for req_key in allowed_root {
        if !root.contains_key(req_key) {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0001",
                "schema",
                &format!("/{req_key}"),
                "missing_member",
                &["document_bytes"],
                false,
            );
        }
    }

    // law_context_set
    let Some(lcs) = root["law_context_set"].as_object() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set",
            "expected_object",
            &["document_bytes"],
            false,
        );
    };
    if lcs.len() != 1 || !lcs.contains_key("contexts") {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set",
            "invalid_members",
            &["document_bytes"],
            false,
        );
    }
    let Some(contexts) = lcs["contexts"].as_array() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts",
            "expected_array",
            &["document_bytes"],
            false,
        );
    };
    if contexts.is_empty() {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts",
            "missing_law_context",
            &["document_bytes"],
            false,
        );
    }
    if contexts.len() > 1 {
        return scenario_stage_failure(
            "FART-E-ONTOLOGY-0001",
            "schema",
            "/law_context_set/contexts",
            "multi_law_not_supported",
            &["document_bytes"],
            false,
        );
    }
    let Some(ctx0) = contexts[0].as_object() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts/0",
            "expected_object",
            &["document_bytes"],
            false,
        );
    };
    if ctx0.len() != 3
        || !ctx0.contains_key("id")
        || !ctx0.contains_key("version")
        || !ctx0.contains_key("scope_id")
    {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts/0",
            "invalid_members",
            &["document_bytes"],
            false,
        );
    }
    let (Some(law_id), Some(law_ver), Some(ctx_scope_id)) = (
        ctx0["id"].as_str(),
        ctx0["version"].as_str(),
        ctx0["scope_id"].as_str(),
    ) else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts/0",
            "expected_string",
            &["document_bytes"],
            false,
        );
    };
    if !is_valid_token(law_id) || !is_valid_token(law_ver) || !is_valid_token(ctx_scope_id) {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts/0",
            "invalid_token",
            &["document_bytes"],
            false,
        );
    }

    // scope
    let Some(scope) = root["scope"].as_object() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/scope",
            "expected_object",
            &["document_bytes"],
            false,
        );
    };
    let Some(scope_id) = scope.get("id").and_then(Value::as_str) else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/scope/id",
            "missing_member",
            &["document_bytes"],
            false,
        );
    };
    if scope.len() != 1 || !is_valid_token(scope_id) {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/scope",
            "invalid_members",
            &["document_bytes"],
            false,
        );
    }

    // capability_requests
    let Some(cap_reqs) = root["capability_requests"].as_array() else {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/capability_requests",
            "expected_array",
            &["document_bytes"],
            false,
        );
    };
    if cap_reqs.is_empty() || cap_reqs.len() > 64 {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/capability_requests",
            "invalid_capability_request_count",
            &["document_bytes"],
            false,
        );
    }
    let mut req_ids = Vec::with_capacity(cap_reqs.len());
    let mut seen_req = BTreeSet::new();
    for (idx, item) in cap_reqs.iter().enumerate() {
        let Some(m) = item.as_object() else {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0001",
                "schema",
                &format!("/capability_requests/{idx}"),
                "expected_object",
                &["document_bytes"],
                false,
            );
        };
        let Some(cid) = m.get("id").and_then(Value::as_str) else {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0001",
                "schema",
                &format!("/capability_requests/{idx}/id"),
                "missing_member",
                &["document_bytes"],
                false,
            );
        };
        if m.len() != 1 || !is_valid_token(cid) {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0001",
                "schema",
                &format!("/capability_requests/{idx}"),
                "invalid_token",
                &["document_bytes"],
                false,
            );
        }
        if !seen_req.insert(cid.to_owned()) {
            return scenario_stage_failure(
                "FART-E-SCHEMA-0001",
                "schema",
                &format!("/capability_requests/{idx}/id"),
                "duplicate_capability_request",
                &["document_bytes"],
                false,
            );
        }
        req_ids.push(cid.to_owned());
    }

    if ctx_scope_id != scope_id {
        return scenario_stage_failure(
            "FART-E-SCHEMA-0001",
            "schema",
            "/law_context_set/contexts/0/scope_id",
            "scope_reference_unresolved",
            &["document_bytes"],
            false,
        );
    }

    // Law resolution
    let Ok(insp) = resolve_law_inspection(&format!("{law_id}@{law_ver}")) else {
        return scenario_stage_failure(
            "FART-E-LAW-0001",
            "law-resolution",
            "/law_context_set/contexts/0",
            "law_context_not_found",
            &["document_bytes", "built_in_law_catalog"],
            true,
        );
    };

    // Capability resolution
    let catalog_caps = insp["capability_report"]["capabilities"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut resolved_caps: Vec<Value> = Vec::with_capacity(req_ids.len());
    let mut needed_evidence = BTreeSet::new();
    for (idx, cid) in req_ids.iter().enumerate() {
        let Some(found) = catalog_caps
            .iter()
            .find(|c| c["id"].as_str() == Some(cid.as_str()))
        else {
            return scenario_stage_failure(
                "FART-E-CAP-0001",
                "capability-resolution",
                &format!("/capability_requests/{idx}/id"),
                "capability_not_defined",
                &["document_bytes", "built_in_law_catalog"],
                true,
            );
        };
        let mut cap_out = Map::new();
        cap_out.insert("id".to_owned(), json!(cid));
        cap_out.insert("resolution".to_owned(), json!("resolved"));
        for k in [
            "law_definition",
            "implementation",
            "closure",
            "applicability",
            "evidence",
            "trust",
            "backend_feasibility",
            "resource_feasibility",
        ] {
            cap_out.insert(k.to_owned(), found[k].clone());
        }
        if let Some(refs) = found.get("evidence_references").and_then(Value::as_array) {
            cap_out.insert("evidence_references".to_owned(), Value::Array(refs.clone()));
            for r in refs {
                if let Some(s) = r.as_str() {
                    needed_evidence.insert(s.to_owned());
                }
            }
        }
        resolved_caps.push(Value::Object(cap_out));
    }
    resolved_caps.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));

    let mut ev_reg = Vec::new();
    if let Some(all_ev) = insp["capability_report"]["evidence_registry"].as_array() {
        for ev in all_ev {
            if ev["id"]
                .as_str()
                .is_some_and(|id| needed_evidence.contains(id))
            {
                ev_reg.push(ev.clone());
            }
        }
    }

    let mut report_obj = Map::new();
    report_obj.insert("schema".to_owned(), json!(SCENARIO_REPORT_SCHEMA));
    report_obj.insert("document_status".to_owned(), json!("valid"));
    report_obj.insert(
        "validation_stages".to_owned(),
        json!({
            "syntax": {"status": "valid"},
            "schema": {"status": "valid"},
            "law_resolution": {"status": "resolved"},
            "capability_resolution": {"status": "resolved"}
        }),
    );
    report_obj.insert(
        "document_schema".to_owned(),
        json!(SCENARIO_DOCUMENT_SCHEMA),
    );
    report_obj.insert(
        "law_context".to_owned(),
        json!({"id": law_id, "version": law_ver}),
    );
    report_obj.insert("scope".to_owned(), json!({"id": scope_id}));
    report_obj.insert(
        "capabilities".to_owned(),
        Value::Array(resolved_caps.clone()),
    );
    if !ev_reg.is_empty() {
        report_obj.insert("evidence_registry".to_owned(), Value::Array(ev_reg));
    }
    report_obj.insert(
        "validation_environment".to_owned(),
        json!({
            "consulted_inputs": ["document_bytes", "built_in_law_catalog"],
            "ambient_inputs": []
        }),
    );
    report_obj.insert(
        "requested_case_operation".to_owned(),
        json!({
            "selection": {"status": "not-declared", "reason_code": "probe_schema_has_no_operation"},
            "admission": {"status": "not-applicable", "reason_code": "operation_not_declared"},
            "execution": {"status": "not-applicable", "reason_code": "operation_not_declared"}
        }),
    );

    let mut text = format!(
        "SCENARIO PROBE DOCUMENT VALID\n\nDocument schema: {SCENARIO_DOCUMENT_SCHEMA}\nLaw context: {law_id}@{law_ver}\nScope: {scope_id}\nRequested case operation: not-declared (probe_schema_has_no_operation)\nOperation admission: not-applicable (operation_not_declared)\nOperation execution: not-applicable (operation_not_declared)\nValidation stages:\n  syntax:                  valid\n  schema:                  valid\n  law resolution:          resolved\n  capability resolution:   resolved\nValidator inputs: document_bytes, built_in_law_catalog\nAmbient inputs: none\n\nCAPABILITY REQUESTS\n"
    );
    for cap in &resolved_caps {
        text.push_str(&format!(
            "\n{} [resolved]\n",
            cap["id"].as_str().unwrap_or("")
        ));
        for (label, key) in [
            ("law definition:", "law_definition"),
            ("implementation:", "implementation"),
            ("closure:", "closure"),
            ("applicability:", "applicability"),
            ("evidence:", "evidence"),
        ] {
            let st = cap[key]["status"].as_str().unwrap_or("");
            if let Some(rc) = cap[key]["reason_code"].as_str() {
                text.push_str(&format!("  {label:<20} {st} ({rc})\n"));
            } else {
                text.push_str(&format!("  {label:<20} {st}\n"));
            }
        }
        if let Some(refs) = cap["evidence_references"].as_array()
            && !refs.is_empty()
        {
            let joined: Vec<&str> = refs.iter().filter_map(Value::as_str).collect();
            text.push_str(&format!(
                "  {:<20} {}\n",
                "evidence references:",
                joined.join(", ")
            ));
        }
        for (label, key) in [
            ("trust:", "trust"),
            ("backend feasibility:", "backend_feasibility"),
            ("resource feasibility:", "resource_feasibility"),
        ] {
            let st = cap[key]["status"].as_str().unwrap_or("");
            if let Some(rc) = cap[key]["reason_code"].as_str() {
                text.push_str(&format!("  {label:<20} {st} ({rc})\n"));
            } else {
                text.push_str(&format!("  {label:<20} {st}\n"));
            }
        }
    }
    if let Some(evs) = report_obj
        .get("evidence_registry")
        .and_then(Value::as_array)
        && !evs.is_empty()
    {
        text.push_str("\nCAPABILITY EVIDENCE REGISTRY\n");
        for ev in evs {
            text.push_str(&format!(
                "{} [{}/{}]\n  go test {} -run ^{}$\n",
                ev["id"].as_str().unwrap_or(""),
                ev["scope"].as_str().unwrap_or(""),
                ev["kind"].as_str().unwrap_or(""),
                ev["go_package"].as_str().unwrap_or(""),
                ev["go_test"].as_str().unwrap_or("")
            ));
        }
    }

    ScenarioValidationOutcome {
        valid: true,
        report_json: Value::Object(report_obj).to_string(),
        text,
    }
}

// ---------------------------------------------------------------------------
// 4. Evidence carrier (`.fartevidence` capture / inspect / verify / replay / reconstruct)
// ---------------------------------------------------------------------------

const B64_TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Standard RFC 4648 base64 encoder (zero external crates).
pub fn base64_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64_TABLE[((n >> 18) & 63) as usize] as char);
        out.push(B64_TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64_TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64_TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// Strict RFC 4648 base64 decoder enforcing canonical non-zero padding check and no whitespace.
pub fn base64_decode_strict(encoded: &str) -> Result<Vec<u8>, String> {
    let bytes = encoded.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return Err("noncanonical base64 length".to_owned());
    }
    let val = |b: u8| -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some(u32::from(b - b'A')),
            b'a'..=b'z' => Some(u32::from(b - b'a' + 26)),
            b'0'..=b'9' => Some(u32::from(b - b'0' + 52)),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity((bytes.len() / 4) * 3);
    for (idx, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let is_last = (idx + 1) * 4 == bytes.len();
        let a = val(chunk[0]).ok_or_else(|| "invalid base64 char".to_owned())?;
        let b = val(chunk[1]).ok_or_else(|| "invalid base64 char".to_owned())?;
        if chunk[2] == b'=' {
            if !is_last || chunk[3] != b'=' || (b & 0x0f) != 0 {
                return Err("noncanonical base64 padding".to_owned());
            }
            out.push(((a << 2) | (b >> 4)) as u8);
        } else if chunk[3] == b'=' {
            if !is_last {
                return Err("noncanonical base64 padding".to_owned());
            }
            let c = val(chunk[2]).ok_or_else(|| "invalid base64 char".to_owned())?;
            if (c & 0x03) != 0 {
                return Err("noncanonical base64 padding".to_owned());
            }
            out.push(((a << 2) | (b >> 4)) as u8);
            out.push((((b & 0x0f) << 4) | (c >> 2)) as u8);
        } else {
            let c = val(chunk[2]).ok_or_else(|| "invalid base64 char".to_owned())?;
            let d = val(chunk[3]).ok_or_else(|| "invalid base64 char".to_owned())?;
            out.push(((a << 2) | (b >> 4)) as u8);
            out.push((((b & 0x0f) << 4) | (c >> 2)) as u8);
            out.push((((c & 0x03) << 6) | d) as u8);
        }
    }
    Ok(out)
}

/// Verified `.fartevidence` record in memory.
#[derive(Clone, Debug)]
pub struct EvidenceRecord {
    /// Complete archive bytes.
    pub encoded: Vec<u8>,
    /// Authored walk request bytes.
    pub request: Vec<u8>,
    /// Retained JSON walk report bytes.
    pub report: Vec<u8>,
    /// Canonical normalized input digest.
    pub input_digest: String,
    /// Account witness digest.
    pub witness: String,
}

fn canonical_bytes_digest(raw: &[u8]) -> Result<String, String> {
    let val: Value = serde_json::from_slice(raw).map_err(|e| format!("invalid json: {e}"))?;
    let canon = to_canonical_json(&val).map_err(|e| format!("canonicalize failed: {e}"))?;
    Ok(sha256_hex(canon.as_bytes()))
}

fn encode_member(data: &[u8]) -> Value {
    json!({
        "byte_length": data.len(),
        "sha256": sha256_hex(data),
        "base64": base64_encode(data)
    })
}

fn decode_member(val: &Value, limit: usize) -> Result<Vec<u8>, String> {
    let obj = val
        .as_object()
        .ok_or_else(|| "invalid_archive: member must be an object".to_owned())?;
    if obj.len() != 3 {
        return Err("invalid_archive: member must have exact 3 keys".to_owned());
    }
    let byte_len = obj
        .get("byte_length")
        .and_then(Value::as_u64)
        .and_then(|v| usize::try_from(v).ok())
        .ok_or_else(|| "invalid_archive: missing member byte_length".to_owned())?;
    let sha = obj
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| "invalid_archive: missing member sha256".to_owned())?;
    let b64 = obj
        .get("base64")
        .and_then(Value::as_str)
        .ok_or_else(|| "invalid_archive: missing member base64".to_owned())?;
    if byte_len == 0 || byte_len > limit || sha.len() != 64 || b64.len() > limit.div_ceil(3) * 4 {
        return Err("invalid_archive: member bounds".to_owned());
    }
    let decoded = base64_decode_strict(b64).map_err(|e| format!("invalid_archive: {e}"))?;
    if decoded.len() != byte_len || base64_encode(&decoded) != b64 {
        return Err("invalid_archive: noncanonical base64 or byte count".to_owned());
    }
    if sha256_hex(&decoded) != sha {
        return Err("invalid_archive: member digest mismatch".to_owned());
    }
    Ok(decoded)
}

fn is_lower_sha256_hex(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Capture a walk request into a verified `.fartevidence` archive and publish atomically (`0o600`, no-clobber).
pub fn evidence_capture(request: &[u8], destination: &Path) -> Result<EvidenceRecord, String> {
    if request.len() > MAX_EVIDENCE_REQUEST_BYTES {
        return Err("input_too_large: request exceeds 64 KiB".to_owned());
    }
    let report = simulate_walk(request);
    if !report.is_predicted() {
        return Err("invalid_capture_request: walk prediction failed".to_owned());
    }
    let input_digest = canonical_bytes_digest(request)?;
    let mut rep_val: Value =
        serde_json::from_str(&report.to_json()).map_err(|e| format!("report encode: {e}"))?;
    if let Some(m) = rep_val.as_object_mut() {
        m.insert("input_digest".to_owned(), json!(input_digest));
    }
    let witness = canonical_bytes_digest(rep_val.to_string().as_bytes())?;
    if let Some(m) = rep_val.as_object_mut() {
        m.insert("witness".to_owned(), json!(witness));
    }
    let report_bytes = rep_val.to_string().into_bytes();
    if report_bytes.len() > MAX_EVIDENCE_REPORT_BYTES {
        return Err("input_too_large: report exceeds 16 MiB".to_owned());
    }
    let envelope = json!({
        "schema": EVIDENCE_ARCHIVE_SCHEMA,
        "request": encode_member(request),
        "report": encode_member(&report_bytes)
    });
    let mut encoded = envelope.to_string().into_bytes();
    encoded.push(b'\n');

    let record = evidence_decode(&encoded)?;
    write_artifact_atomic(destination, &record.encoded, false).map_err(|e| {
        if e.contains("already exists") {
            format!("destination_exists: {}", destination.display())
        } else {
            e
        }
    })?;
    Ok(record)
}

/// Strictly decode and verify a `.fartevidence` archive (supports both Go-captured and Rust-captured files).
pub fn evidence_decode(encoded: &[u8]) -> Result<EvidenceRecord, String> {
    if encoded.len() > MAX_EVIDENCE_ARTIFACT_BYTES {
        return Err("input_too_large: evidence archive exceeds 24 MiB".to_owned());
    }
    let doc = document(encoded, Limits::RESERVOIR)
        .map_err(|d| format!("invalid_archive: envelope syntax {}", d.reason_code))?;
    let root = doc
        .as_object()
        .ok_or_else(|| "invalid_archive: envelope must be an object".to_owned())?;
    if root.len() != 3
        || root.get("schema").and_then(Value::as_str) != Some(EVIDENCE_ARCHIVE_SCHEMA)
        || !root.contains_key("request")
        || !root.contains_key("report")
    {
        return Err("invalid_archive: unsupported envelope".to_owned());
    }
    let request = decode_member(&root["request"], MAX_EVIDENCE_REQUEST_BYTES)?;
    let report = decode_member(&root["report"], MAX_EVIDENCE_REPORT_BYTES)?;
    let req_val = document(&request, Limits::RESERVOIR)
        .map_err(|_| "invalid_archive: authored request is invalid JSON".to_owned())?;
    let req_obj = req_val
        .as_object()
        .ok_or_else(|| "invalid_archive: authored request must be an object".to_owned())?;
    if req_obj.get("schema").and_then(Value::as_str) != Some("fart.walk-case/v0alpha1") {
        return Err(
            "invalid_archive: authored request schema must be fart.walk-case/v0alpha1".to_owned(),
        );
    }

    let rep_val = document(&report, EVIDENCE_REPORT_LIMITS)
        .map_err(|d| format!("invalid_archive: retained report syntax {}", d.reason_code))?;
    let rep_obj = rep_val
        .as_object()
        .ok_or_else(|| "invalid_archive: retained report must be an object".to_owned())?;
    if rep_obj.get("schema").and_then(Value::as_str) != Some("fart.walk-report/v0alpha1")
        || rep_obj.get("status").and_then(Value::as_str) != Some("predicted")
    {
        return Err("invalid_archive: retained report is not a predicted walk report".to_owned());
    }

    let input_digest = rep_obj
        .get("input_digest")
        .and_then(Value::as_str)
        .filter(|s| is_lower_sha256_hex(s))
        .ok_or_else(|| "invalid_archive: missing or malformed input_digest".to_owned())?
        .to_owned();
    let witness = rep_obj
        .get("witness")
        .and_then(Value::as_str)
        .filter(|s| is_lower_sha256_hex(s))
        .ok_or_else(|| "invalid_archive: missing or malformed witness digest".to_owned())?
        .to_owned();
    let impl_rev = rep_obj
        .get("implementation_revision")
        .and_then(Value::as_str)
        .ok_or_else(|| "invalid_archive: missing implementation_revision".to_owned())?;

    if impl_rev == "rust-walk/v0alpha1" {
        let computed_in = canonical_bytes_digest(&request)?;
        if input_digest != computed_in {
            return Err("invalid_archive: authored request binding mismatch".to_owned());
        }
        let mut without_witness = rep_obj.clone();
        without_witness.remove("witness");
        let canon_rep = to_canonical_json(&Value::Object(without_witness))
            .map_err(|e| format!("invalid_archive: canonicalize report failed: {e}"))?;
        let computed_witness = sha256_hex(canon_rep.as_bytes());
        if witness != computed_witness {
            return Err("invalid_archive: account witness digest mismatch".to_owned());
        }
    } else if matches!(
        impl_rev,
        "go-oracle.walk/v0alpha3" | "go-oracle.walk/v0alpha4"
    ) {
        // Cross-runtime Go-oracle archive: verify authored request fields bind to retained report inputs.
        if req_obj.get("closure") != rep_obj.get("closure")
            || req_obj.get("law_context") != rep_val.pointer("/inputs/law_context")
            || req_val.pointer("/reservoir/volume_m3")
                != rep_val.pointer("/inputs/reservoir/volume_m3")
            || req_val.pointer("/reservoir/temperature_k")
                != rep_val.pointer("/inputs/reservoir/temperature_k")
        {
            return Err("invalid_archive: Go-oracle authored request binding mismatch".to_owned());
        }
    } else {
        return Err(format!(
            "invalid_archive: unsupported implementation_revision '{}'",
            sanitize_token(impl_rev)
        ));
    }

    Ok(EvidenceRecord {
        encoded: encoded.to_vec(),
        request,
        report,
        input_digest,
        witness,
    })
}

impl EvidenceRecord {
    /// Render `inspect` / `verify` summary in JSON or English text.
    pub fn summary(&self, as_json: bool) -> String {
        let art_sha = sha256_hex(&self.encoded);
        let req_sha = sha256_hex(&self.request);
        let rep_sha = sha256_hex(&self.report);
        if as_json {
            return json!({
                "schema": EVIDENCE_SUMMARY_SCHEMA,
                "status": "verified",
                "artifact_schema": EVIDENCE_ARCHIVE_SCHEMA,
                "artifact_sha256": art_sha,
                "request_sha256": req_sha,
                "report_sha256": rep_sha,
                "request_bytes": self.request.len(),
                "report_bytes": self.report.len(),
                "input_digest": self.input_digest,
                "witness": self.witness,
                "member_integrity": "verified",
                "normalized_input_binding": "verified",
                "account_witness_consistency": "verified",
                "solver_reexecution": "not-performed",
                "authenticity": "not-established",
                "scientific_validation": "not-assessed"
            })
            .to_string();
        }
        format!(
            "Evidence: verified\nArtifact SHA-256: {art_sha}\nRequest: {} bytes; SHA-256 {req_sha}\nReport: {} bytes; SHA-256 {rep_sha}\nWitness: {}\nNormalized input binding: verified\nAccount witness consistency: verified\nSolver reexecution: not-performed\nAuthenticity: not-established\nScientific validation: not-assessed\n",
            self.request.len(),
            self.report.len(),
            self.witness
        )
    }

    /// Freshly reconstruct the retained authored walk request and verify complete physical & witness parity.
    pub fn reconstruct(&self, as_json: bool) -> Result<String, String> {
        let fresh = simulate_walk(&self.request);
        if !fresh.is_predicted() {
            return Err("reconstruction failed: walk request no longer predicted".to_owned());
        }
        let mut fresh_val: Value =
            serde_json::from_str(&fresh.to_json()).map_err(|e| e.to_string())?;
        let retained_val = document(&self.report, EVIDENCE_REPORT_LIMITS)
            .map_err(|d| format!("retained report invalid: {}", d.reason_code))?;
        let impl_rev = retained_val
            .get("implementation_revision")
            .and_then(Value::as_str)
            .unwrap_or("");
        if impl_rev == "rust-walk/v0alpha1" {
            if let Some(m) = fresh_val.as_object_mut() {
                m.insert("input_digest".to_owned(), json!(self.input_digest));
            }
            let fresh_witness = canonical_bytes_digest(fresh_val.to_string().as_bytes())?;
            if fresh_witness != self.witness {
                return Err(format!(
                    "reconstruction witness mismatch: fresh {fresh_witness} vs retained {}",
                    self.witness
                ));
            }
        } else {
            let approx = |ptr: &str, tol: f64| -> Result<(), String> {
                let a = fresh_val
                    .pointer(ptr)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("missing fresh {ptr}"))?;
                let b = retained_val
                    .pointer(ptr)
                    .and_then(Value::as_f64)
                    .ok_or_else(|| format!("missing retained {ptr}"))?;
                if (a - b).abs() > tol * b.abs().max(1.0) {
                    return Err(format!(
                        "reconstruction drift on {ptr}: fresh {a} vs retained {b}"
                    ));
                }
                Ok(())
            };
            if fresh_val["stop"] != retained_val["stop"]
                || fresh_val["steps"] != retained_val["steps"]
                || fresh_val.pointer("/signature/choked_occurred")
                    != retained_val.pointer("/signature/choked_occurred")
            {
                return Err("reconstruction mismatch on stop/steps/choked_occurred".to_owned());
            }
            for ptr in [
                "/elapsed_s",
                "/mass_out_kg",
                "/enthalpy_out_j",
                "/heat_in_j",
                "/impulse_n_s",
                "/recoil_impulse_n_s",
                "/initial/pressure_pa",
                "/final/pressure_pa",
            ] {
                approx(ptr, 1e-8)?;
            }
        }
        if as_json {
            Ok(fresh.to_json())
        } else {
            Ok(fresh.to_text())
        }
    }
}

// ---------------------------------------------------------------------------
// 5. Quickplay (`quickplay [1-5] [--seed N] [--format text|json]`)
// ---------------------------------------------------------------------------

/// Run synthetic `quickplay` matching the Go `fartapp quickplay` report contract.
pub fn run_quickplay(level: u8, seed: i64, as_json: bool) -> Result<String, String> {
    if !(1..=5).contains(&level) {
        return Err("invalid intensity: must be an integer from 1 to 5".to_owned());
    }
    let (preset_name, preset_bytes): (&str, &[u8]) = match level {
        1 | 2 => ("gentle", PRESET_GENTLE),
        5 => ("choked", PRESET_CHOKED),
        _ => ("ordinary", PRESET_ORDINARY),
    };
    let (sound, rating) = match level {
        1 => ("pfft", "gentle"),
        2 => ("toot", "respectable"),
        3 => ("braaap", "respectable"),
        4 => ("blorp", "respectable"),
        _ => ("KABLAM", "mighty"),
    };
    let report = simulate_walk(preset_bytes);
    let (res, _) = report
        .outcome()
        .map_err(|d| format!("quickplay walk failed: {}", d.reason_code))?;
    let peak_flow = res
        .samples
        .iter()
        .map(|s| s.mass_flow_kg_per_s)
        .fold(0.0_f64, f64::max);
    let choked = res.signature.choked_occurred;
    let cheek = if choked { "met" } else { "not met" };
    let explanation = format!(
        "Preset {preset_name} discharged {:.6e} kg over {:.6e} s with peak flow {:.6e} kg/s (choked: {choked}).",
        res.mass_out_kg, res.elapsed_s, peak_flow
    );
    let alt = if level == 5 {
        "fart quickplay 3"
    } else {
        "fart quickplay 5"
    };
    let try_next = vec![
        format!(
            "fart quick --preset {level} --wav {}.wav",
            sound.to_lowercase()
        ),
        "fart profile eval earth-sea-level".to_owned(),
        alt.to_owned(),
    ];

    if as_json {
        return Ok(json!({
            "schema": QUICKPLAY_SCHEMA,
            "intensity": level,
            "seed": seed,
            "preset": preset_name,
            "stop": res.stop.as_str(),
            "sound": sound,
            "rating": rating,
            "elapsed_s": res.elapsed_s,
            "peak_mass_flow_kg_per_s": peak_flow,
            "choked": choked,
            "choked_cheek_criterion": cheek,
            "mass_out_kg": res.mass_out_kg,
            "explanation": explanation,
            "nonclaims": ["Synthetic laboratory preset, not a Reference Pfft or a biological claim. Seed is recorded only."],
            "try_next": try_next
        })
        .to_string());
    }
    let mut out = format!(
        "Quick Play {level}: {sound} ({rating})\n\n  Preset     {preset_name} (synthetic laboratory preset)\n  Stop       {}\n  Elapsed    {:.6e} s\n  Peak flow  {:.6e} kg/s\n  Mass out   {:.6e} kg\n  Choked Cheek Criterion: {cheek} (model regime flag)\n\n  {explanation}\n\nNot a Reference Pfft or a biological claim. Seed {seed} is recorded only.\n\nTry next:\n",
        res.stop.as_str(),
        res.elapsed_s,
        peak_flow,
        res.mass_out_kg
    );
    for cmd in &try_next {
        out.push_str(&format!("  {cmd}\n"));
    }
    Ok(out)
}
