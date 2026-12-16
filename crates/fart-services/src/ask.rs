//! Offline deterministic natural-language request compiler for `fart ask
//! --dry-run`. Produces typed proposals, assumptions, ambiguities, budgets,
//! source-span mappings, and stable SHA-256 interpretation receipts without
//! mutating any session or invoking a solver.

use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

/// Schema for `fart ask --dry-run` interpretation receipts.
pub const ASK_RECEIPT_SCHEMA: &str = "fart.ask-interpretation-receipt/v1";
/// Maximum prose input length in bytes.
pub const MAX_ASK_BYTES: usize = 4096;

/// One exact UTF-8 byte span from the authored prose mapped to a typed field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceSpan {
    /// Start byte offset (inclusive).
    pub start_byte: usize,
    /// End byte offset (exclusive).
    pub end_byte: usize,
    /// Target proposal JSON pointer.
    pub target_path: &'static str,
    /// Matched lowercase phrase.
    pub matched_text: String,
}

/// Typed, read-only proposal produced by `compile_dry_run`.
#[derive(Clone, Debug, PartialEq)]
pub struct AskReceipt {
    /// Target command family proposed (`walk`, `reservoir`, `restriction`, `reference`, `refused`).
    pub proposed_family: &'static str,
    /// Proposed closure (`rigid-adiabatic` or `rigid-isothermal`), if continuum.
    pub proposed_closure: Option<&'static str>,
    /// Explicit assumptions introduced by the compiler.
    pub assumptions: Vec<&'static str>,
    /// Unresolved ambiguities requiring caller confirmation before execution.
    pub ambiguities: Vec<&'static str>,
    /// Source-span mappings from the caller's prose.
    pub spans: Vec<SourceSpan>,
    /// Explicit refusal reason when the prose asks for an unsupported regime.
    pub refusal_reason: Option<&'static str>,
    /// Canonical SHA-256 receipt digest over the typed proposal.
    pub receipt_sha256: String,
    /// Complete structured JSON value.
    pub report_json: Value,
}

/// Compile bounded prose into a deterministic dry-run proposal and receipt.
/// Never reads host locale, never contacts a network, and never runs a solver.
pub fn compile_dry_run(prose: &str) -> Result<AskReceipt, &'static str> {
    if prose.trim().is_empty() {
        return Err("empty_ask_prompt");
    }
    if prose.len() > MAX_ASK_BYTES {
        return Err("ask_prompt_too_large");
    }
    let lower = prose.to_ascii_lowercase();
    let mut spans = Vec::new();
    let mut assumptions = Vec::new();
    let mut ambiguities = Vec::new();

    if let Some(pos) = lower.find("big bang").or_else(|| lower.find("cosmolog")) {
        let len = 8;
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/law_context",
            matched_text: lower[pos..pos + len].to_owned(),
        });
        return finalize_receipt(
            "refused",
            None,
            vec!["discharge-boundary-invalid-for-cosmology"],
            vec![],
            spans,
            Some("DISCHARGE BOUNDARY INVALID: CASE RECLASSIFIED AS COSMOLOGICAL INITIAL DATA"),
            prose,
        );
    }

    if let Some(pos) = lower.find("solid") {
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + 5,
            target_path: "/payload/phase",
            matched_text: "solid".to_owned(),
        });
        return finalize_receipt(
            "refused",
            None,
            vec!["solid-payload-crosses-flatulence-boundary"],
            vec![],
            spans,
            Some("FLATULENCE BOUNDARY CROSSED: EVENT RECLASSIFIED AS FECAL EJECTA"),
            prose,
        );
    }

    let mut family = "walk";
    if let Some(pos) = lower.find("reference pfft").or_else(|| lower.find("rp-1")) {
        let len = if lower[pos..].starts_with("reference pfft") {
            14
        } else {
            4
        };
        family = "reference";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/profile_id",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("porkchop")
        .map(|p| (p, 8))
        .or_else(|| lower.find("lambert").map(|p| (p, 7)))
        .or_else(|| lower.find("interplanetary").map(|p| (p, 14)))
    {
        family = "propulsion-transfer";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/propulsion/transfer",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("multi-stage")
        .map(|p| (p, 11))
        .or_else(|| lower.find("max-q").map(|p| (p, 5)))
        .or_else(|| lower.find("ascent").map(|p| (p, 6)))
        .or_else(|| lower.find("launch").map(|p| (p, 6)))
    {
        family = "propulsion-launch";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/propulsion/launch",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("de laval")
        .map(|p| (p, 8))
        .or_else(|| lower.find("nozzle").map(|p| (p, 6)))
        .or_else(|| lower.find("normal shock").map(|p| (p, 12)))
    {
        family = "propulsion-nozzle";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/propulsion/nozzle",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("multiverse")
        .map(|p| (p, 10))
        .or_else(|| lower.find("planck").map(|p| (p, 6)))
        .or_else(|| lower.find("fundamental constant").map(|p| (p, 20)))
        .or_else(|| lower.find("universe").map(|p| (p, 8)))
    {
        family = "universe";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/universe/constants",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("soundboard")
        .map(|p| (p, 10))
        .or_else(|| lower.find("planetary voice").map(|p| (p, 15)))
    {
        family = "soundboard";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/universe/soundboard",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some((pos, len)) = lower
        .find("convert")
        .map(|p| (p, 7))
        .or_else(|| lower.find("mach-area").map(|p| (p, 9)))
        .or_else(|| lower.find("area ratio").map(|p| (p, 10)))
    {
        family = "calc";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/calc/operation",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else if let Some(pos) = lower.find("reservoir") {
        family = "reservoir";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + 9,
            target_path: "/operation",
            matched_text: "reservoir".to_owned(),
        });
    } else if let Some(pos) = lower.find("choked").or_else(|| lower.find("subsonic")) {
        let len = if lower[pos..].starts_with("choked") {
            6
        } else {
            8
        };
        family = "restriction";
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + len,
            target_path: "/restriction/regime",
            matched_text: lower[pos..pos + len].to_owned(),
        });
    } else {
        ambiguities.push("operation_family_inferred_as_walk_requires_confirmation");
    }

    let needs_continuum_closure = matches!(family, "walk" | "reservoir" | "restriction");
    let closure = if let Some(pos) = lower.find("adiabatic") {
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + 9,
            target_path: "/closure",
            matched_text: "adiabatic".to_owned(),
        });
        Some("rigid-adiabatic")
    } else if let Some(pos) = lower.find("isothermal") {
        spans.push(SourceSpan {
            start_byte: pos,
            end_byte: pos + 10,
            target_path: "/closure",
            matched_text: "isothermal".to_owned(),
        });
        Some("rigid-isothermal")
    } else if needs_continuum_closure {
        assumptions.push("closure_unspecified_candidate_rigid_isothermal");
        ambiguities.push("select_explicit_closure_before_execution");
        Some("rigid-isothermal")
    } else {
        None
    };

    if lower.contains("loud") || lower.contains("huge") || lower.contains("gentle") {
        ambiguities.push("qualitative_intensity_requires_explicit_si_pressure_and_area");
    }
    assumptions.push("dry_run_proposal_only_no_solver_executed");

    finalize_receipt(
        family,
        closure,
        assumptions,
        ambiguities,
        spans,
        None,
        prose,
    )
}

fn finalize_receipt(
    family: &'static str,
    closure: Option<&'static str>,
    assumptions: Vec<&'static str>,
    ambiguities: Vec<&'static str>,
    spans: Vec<SourceSpan>,
    refusal_reason: Option<&'static str>,
    prose: &str,
) -> Result<AskReceipt, &'static str> {
    let span_json: Vec<Value> = spans
        .iter()
        .map(|s| {
            json!({
                "start_byte": s.start_byte,
                "end_byte": s.end_byte,
                "target_path": s.target_path,
                "matched_text": s.matched_text
            })
        })
        .collect();
    let payload = json!({
        "schema": ASK_RECEIPT_SCHEMA,
        "dry_run": true,
        "executed": false,
        "authored_prose": prose,
        "proposed_family": family,
        "proposed_closure": closure,
        "assumptions": assumptions,
        "ambiguities": ambiguities,
        "source_spans": span_json,
        "refusal_reason": refusal_reason,
        "budget": {
            "max_evaluations": 100_000,
            "max_steps": 4096
        }
    });
    let canonical = to_canonical_json(&payload).map_err(|_| "canonicalization_failed")?;
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    let digest = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    let mut report_json = payload;
    report_json["receipt_sha256"] = json!(digest);
    Ok(AskReceipt {
        proposed_family: family,
        proposed_closure: closure,
        assumptions,
        ambiguities,
        spans,
        refusal_reason,
        receipt_sha256: digest,
        report_json,
    })
}
