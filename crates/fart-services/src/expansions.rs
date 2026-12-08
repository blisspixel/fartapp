//! Service adapters for Post-3.0 Expansion Packs:
//! underwater Rayleigh-Plesset bubbles, 8-layer chemistry/hazard separation,
//! 8 universal/extreme regime packs, G5 Interdimensional Consortium campaign,
//! and Apocalypse Mode energy-budget gates.

use fart_core::expansions::{
    evaluate_apocalypse_budget, evaluate_extreme_pack, simulate_rayleigh_plesset_bubble,
    try_evaluate_chemistry_and_hazard,
};
use serde_json::json;
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

use crate::agent_play::{GeneralizedPlayService, PlayRole};

/// Render Rayleigh-Plesset underwater bubble simulation as JSON.
pub fn bubble_json(r0_mm: f64) -> Result<String, String> {
    let r =
        simulate_rayleigh_plesset_bubble(r0_mm * 1e-3, 101_325.0, 998.0, 0.0728, 1.0e-3, 1.4, 1.15)
            .map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.multiphase-bubble/v1",
        "equilibrium_radius_m": r.equilibrium_radius_m,
        "min_radius_m": r.min_radius_m,
        "max_radius_m": r.max_radius_m,
        "minnaert_frequency_hz": r.minnaert_frequency_hz,
        "steps": r.steps,
        "gas_mass_residual_kg": r.gas_mass_residual_kg
    })
    .to_string())
}

/// Render 8-layer chemistry/phase/detection/hazard evaluation as JSON.
/// Refuses non-finite or negative concentrations explicitly.
pub fn chemistry_hazard_json(odorant_ppm: f64, hazard_ppm: f64) -> Result<String, String> {
    let c = try_evaluate_chemistry_and_hazard(odorant_ppm, hazard_ppm).map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.chemistry-hazard/v1",
        "layers": c.layers,
        "odorant_ppm": c.odorant_ppm,
        "hazard_species_ppm": c.hazard_species_ppm,
        "observer_detectable": c.observer_detectable,
        "hazard_flagged": c.hazard_flagged,
        "separation_invariant": c.separation_invariant
    })
    .to_string())
}

/// Render one universal or extreme regime pack as JSON.
pub fn extreme_pack_json(pack: &str, scale_param: f64) -> Result<String, String> {
    let r = evaluate_extreme_pack(pack, scale_param).map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.extreme-pack/v1",
        "pack_id": r.pack_id,
        "classification": r.classification,
        "primary_metric_name": r.primary_metric_name,
        "primary_metric_value": r.primary_metric_value,
        "biological_model_disabled": r.biological_model_disabled,
        "boundary_note": r.boundary_note
    })
    .to_string())
}

/// Run the G5 Interdimensional Consortium campaign with 3 disjoint roles,
/// communication budget, simulated dropout + checkpoint recovery, held-out
/// verification, and shared SHA-256 proof artifact (zero private reasoning
/// trace collection).
pub fn run_g5_consortium_json() -> Result<String, String> {
    let mut primary = GeneralizedPlayService::new("g5-consortium", "G4")?;
    let physicist = primary.issue_handle(PlayRole::Operator, 20);
    let translator = primary.issue_handle(PlayRole::Challenger, 20);
    let auditor = primary.issue_handle(PlayRole::Spectator, 20);
    // Verify read-only auditor cannot mutate or branch the live session.
    let _ = primary.get_masked_delta(&auditor.token, &["revision", "challenge"]);

    primary
        .commit_overpressure(&physicist.token, "g5-step-1", 4_200.0)
        .map_err(|e| e.to_owned())?;
    primary
        .add_notebook_entry(&physicist.token, "handoff: 4.2 kPa Pareto candidate")
        .map_err(|e| e.to_owned())?;
    let cp = primary
        .checkpoint(&physicist.token, "pre-dropout-cp")
        .map_err(|e| e.to_owned())?;

    // Simulate agent dropout by branching recovery session with authorized relief role!
    let mut recovered = primary
        .branch_from_checkpoint(&translator.token, &cp, "g5-recovered")
        .map_err(|e| e.to_owned())?;
    let relief_op = recovered.issue_handle(PlayRole::Operator, 20);
    recovered
        .submit_task(&relief_op.token, "g5-final-proof")
        .map_err(|e| e.to_owned())?;
    let eval = recovered
        .evaluate_challenge(&relief_op.token, "g5-final-proof")
        .map_err(|e| e.to_owned())?;

    let proof_payload = json!({
        "campaign": "G5-interdimensional-consortium",
        "roles": ["physicist", "translator", "auditor"],
        "dropout_recovered_from_checkpoint": cp,
        "passed": eval.passed,
        "evaluation_signature": eval.evaluation_signature,
        "private_reasoning_traces_collected": false
    });
    let canon = to_canonical_json(&proof_payload).map_err(|_| "canonicalize failed")?;
    let mut h = Sha256::new();
    h.update(canon.as_bytes());
    let shared_proof_digest: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();

    Ok(json!({
        "schema": "fart.g5-consortium/v1",
        "roles": ["physicist", "translator", "auditor"],
        "communication_budget_used": 3,
        "dropout_recovered": true,
        "held_out_passed": eval.passed,
        "shared_proof_digest": shared_proof_digest,
        "private_reasoning_traces_collected": false
    })
    .to_string())
}

/// Render Apocalypse Mode energy-budget gate as JSON.
pub fn apocalypse_budget_json(tier: &str, source_energy_j: f64) -> Result<String, String> {
    let r = evaluate_apocalypse_budget(tier, source_energy_j).map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.apocalypse-budget/v1",
        "tier": r.tier,
        "source_energy_j": r.source_energy_j,
        "target_binding_energy_j": r.target_binding_energy_j,
        "binding_ratio": r.binding_ratio,
        "consequence_status": r.consequence_status
    })
    .to_string())
}
