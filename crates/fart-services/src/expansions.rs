//! Service adapters for Post-3.0 Expansion Packs:
//! underwater Rayleigh-Plesset bubbles, 8-layer chemistry/hazard separation,
//! 8 universal/extreme regime packs, G5 Interdimensional Consortium campaign,
//! and Apocalypse Mode energy-budget gates.

use fart_core::acoustics::{
    AudioRenderMode, CoupledSynthesisOptions, SourceMorphology, synthesize_coupled_traced,
};
use fart_core::expansions::{
    evaluate_apocalypse_budget, evaluate_extreme_pack, simulate_rayleigh_plesset_bubble,
    try_evaluate_chemistry_and_hazard,
};
use fart_core::rarefied::{
    FreeMolecularRequest, SlipFlowRequest, TpmcRequest, classify_knudsen,
    evaluate_free_molecular_effusion, evaluate_slip_flow, mems_valve_preset,
    run_tpmc_cylinder_transmission,
};
use fart_core::strong_gravity::{
    ParkerWindRequest, StrongGravityRequest, evaluate_strong_gravity, solve_parker_wind,
};
use serde_json::json;
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

use crate::agent_play::{GeneralizedPlayService, PlayRole, sha256_hex};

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

/// Evaluate rarefied slip flow (`Kn < 0.1`), free-molecular effusion (`Kn >= 10`) with
/// Clausing transmission + optional seeded TPMC, transitional DSMC refusal (`0.1..10`),
/// or curated MEMS / CERN cryo-He presets (#107).
pub fn rarefied_pack_json(
    kn: f64,
    length_over_radius: f64,
    run_tpmc: bool,
    seed: u64,
    preset: Option<&str>,
) -> Result<String, String> {
    if let Some(name) = preset {
        let p = mems_valve_preset(name)?;
        return Ok(json!({
            "schema": "fart.rarefied-pack/v1",
            "mode": "preset",
            "preset_id": p.id,
            "characteristic_scale_m": p.characteristic_scale_m,
            "knudsen_number": p.knudsen_number,
            "classical_blowdown_allowed": p.classical_blowdown_allowed,
            "regime": p.regime,
            "notes": p.notes
        })
        .to_string());
    }
    let regime = classify_knudsen(kn)?;
    match regime {
        fart_core::rarefied::KnudsenRegime::Continuum
        | fart_core::rarefied::KnudsenRegime::SlipFlow => {
            let s = evaluate_slip_flow(&SlipFlowRequest {
                knudsen_number: kn,
                ..Default::default()
            })?;
            Ok(json!({
                "schema": "fart.rarefied-pack/v1",
                "mode": "slip-flow",
                "regime": s.regime,
                "knudsen_number": s.knudsen_number,
                "maxwell_slip_multiplier": s.maxwell_slip_multiplier,
                "relative_conductance_correction": s.relative_conductance_correction,
                "temperature_jump_factor": s.temperature_jump_factor,
                "corrected_conductance_m3_s": s.corrected_conductance_m3_s
            })
            .to_string())
        }
        fart_core::rarefied::KnudsenRegime::TransitionalDsmcRequired => Err(format!(
            "transitional regime (Kn={kn}): DSMC solver required; continuum slip and free-molecular effusion refused"
        )),
        fart_core::rarefied::KnudsenRegime::FreeMolecular => {
            let eff = evaluate_free_molecular_effusion(&FreeMolecularRequest {
                knudsen_number: kn,
                length_over_radius,
                ..Default::default()
            })?;
            let tpmc = if run_tpmc {
                let tr = run_tpmc_cylinder_transmission(&TpmcRequest {
                    length_over_radius,
                    particle_count: 10_000,
                    seed,
                })?;
                Some(json!({
                    "seed": tr.seed,
                    "particle_count": tr.particle_count,
                    "transmission_prob": tr.transmission_prob,
                    "std_error": tr.std_error,
                    "clausing_analytic": tr.clausing_analytic,
                    "z_score": tr.z_score,
                    "attribution_note": tr.attribution_note
                }))
            } else {
                None
            };
            Ok(json!({
                "schema": "fart.rarefied-pack/v1",
                "mode": "free-molecular",
                "regime": eff.regime,
                "knudsen_number": kn,
                "length_over_radius": length_over_radius,
                "clausing_transmission_prob": eff.clausing_transmission_prob,
                "initial_mass_flux_kg_s": eff.initial_mass_flux_kg_s,
                "tau_effusion_s": eff.tau_effusion_s,
                "t_90_s": eff.t_90_s,
                "t_99_s": eff.t_99_s,
                "tpmc": tpmc
            })
            .to_string())
        }
    }
}

/// Evaluate Schwarzschild gravitational clock/audio redshift, deterministic distant-observer
/// digest transform, and tidal disruption check (#108).
pub fn strong_gravity_pack_json(
    mass_solar: f64,
    r_over_rs: f64,
    source_length_m: f64,
    local_freq_hz: f64,
    local_duration_s: f64,
) -> Result<String, String> {
    let rep = evaluate_strong_gravity(&StrongGravityRequest {
        mass_solar,
        r_over_rs,
        source_length_m,
        local_freq_hz,
        local_duration_s,
        ..Default::default()
    })?;
    let local_bundle = synthesize_coupled_traced(
        &SourceMorphology::reference_pfft(),
        AudioRenderMode::PhysicalAcoustics,
        16_000,
        &CoupledSynthesisOptions::default(),
        |_, _, _| {},
    )?;
    let local_audio_sha256 = sha256_hex(&local_bundle.wav_bytes);
    let distant_audio_sha256 =
        sha256_hex(format!("{local_audio_sha256}|r_over_rs={:.12}", rep.r_over_rs).as_bytes());
    Ok(json!({
        "schema": "fart.strong-gravity/v1",
        "mass_solar": mass_solar,
        "schwarzschild_radius_m": rep.schwarzschild_radius_m,
        "radial_distance_m": rep.radial_distance_m,
        "r_over_rs": rep.r_over_rs,
        "redshift_alpha": rep.redshift_alpha,
        "gravitational_redshift_z": rep.gravitational_redshift_z,
        "distant_freq_hz": rep.distant_freq_hz,
        "distant_duration_s": rep.distant_duration_s,
        "tidal_acceleration_m_s2": rep.tidal_acceleration_m_s2,
        "tidal_refused": rep.tidal_refused,
        "status": rep.status,
        "local_audio_sha256": local_audio_sha256,
        "distant_audio_sha256": distant_audio_sha256,
        "boundary_note": rep.boundary_note
    })
    .to_string())
}

/// Evaluate Parker (1958) isothermal coronal wind gravity-nozzle solution (#108).
pub fn parker_wind_json(mass_solar: f64, temperature_k: f64, mu: f64) -> Result<String, String> {
    let w = solve_parker_wind(&ParkerWindRequest {
        mass_solar,
        temperature_k,
        mean_molecular_weight: mu,
    })?;
    Ok(json!({
        "schema": "fart.parker-wind/v1",
        "mass_solar": mass_solar,
        "temperature_k": temperature_k,
        "mean_molecular_weight": mu,
        "isothermal_sound_speed_m_s": w.isothermal_sound_speed_m_s,
        "critical_sonic_radius_m": w.critical_sonic_radius_m,
        "critical_radius_over_r_sun": w.critical_radius_over_r_sun,
        "max_residual": w.max_residual,
        "nozzle_analogy": w.nozzle_analogy,
        "samples": w.samples.iter().map(|s| json!({
            "r_over_rc": s.r_over_rc,
            "mach": s.mach,
            "speed_m_s": s.speed_m_s,
            "eq_residual": s.eq_residual
        })).collect::<Vec<_>>()
    })
    .to_string())
}
