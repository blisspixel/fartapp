//! v0.17 & 1.0 CLI Lab service facades:
//! - Verified finite-volume field solver benchmarks, Bernstein-ellipse
//!   quadrature certification, and C-ABI/Kokkos backend contract inspection.
//! - Bounded scientific ML surrogate (17-field model card + 4-state OOD gate).
//! - Explorer / Lab / Research read-only depth views.
//! - Offline `fart doctor`, `fart config` (completions & manpage), and
//!   TUF-structured offline `fart update verify` anti-rollback verifier.

pub use fart_core::field::RiemannFlux;
use fart_core::field::{
    certify_ordinary_gauss_quadrature, evaluate_surrogate, run_field_benchmark,
    surrogate_model_card,
};
use fart_core::field3d::{run_field_3d, verify_mpi_decomposition_and_checkpoint};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::artifact::grow_fartflake;
use crate::quick::{AcousticPreset, QuickRunRequest, run_quick};

/// Read-only depth view over one verified calculation (`Explorer`, `Lab`, `Research`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DepthView {
    /// Accessible plain-English summary for first-time or young explorers.
    Explorer,
    /// Engineering summary with units, regimes, and tolerances.
    Lab,
    /// Complete machine-verifiable JSON with residuals, uncertainty, and digests.
    Research,
}

impl DepthView {
    /// Parse a CLI depth view name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "explorer" => Some(Self::Explorer),
            "lab" => Some(Self::Lab),
            "research" => Some(Self::Research),
            _ => None,
        }
    }
}

/// Run a verified finite-volume benchmark and render JSON.
pub fn field_benchmark_json(name: &str, flux: RiemannFlux) -> Result<String, String> {
    let r = run_field_benchmark(name, flux)?;
    Ok(json!({
        "schema": "fart.field-benchmark/v1",
        "benchmark": r.benchmark,
        "flux": r.flux,
        "cells": r.cells,
        "time_steps": r.time_steps,
        "final_time_s": r.final_time_s,
        "mass_conservation_rel_err": r.mass_conservation_rel_err,
        "energy_conservation_rel_err": r.energy_conservation_rel_err,
        "min_density": r.min_density,
        "min_pressure": r.min_pressure,
        "l1_error": r.l1_error,
        "passed": r.passed
    })
    .to_string())
}

/// Certify the ordinary RP-1 Gauss quadrature error via Trefethen Theorem 19.3.
pub fn quadrature_certificate_json(rho: f64, points: usize) -> Result<String, String> {
    let c = certify_ordinary_gauss_quadrature(rho, points)?;
    Ok(json!({
        "schema": "fart.quadrature-certificate/v1",
        "theorem": c.theorem,
        "ellipse_rho": c.ellipse_rho,
        "gauss_points": c.gauss_points,
        "modulus_bound_m": c.modulus_bound_m,
        "truncation_bound_s": c.truncation_bound_s,
        "roundoff_bound_s": c.roundoff_bound_s,
        "total_certified_bound_s": c.total_certified_bound_s
    })
    .to_string())
}

/// Describe the narrow versioned C-ABI (`fart-field-cabi/v1`) and C++20 Kokkos backend profiles.
pub fn field_abi_contract_json() -> String {
    json!({
        "schema": "fart.field-cabi/v1",
        "abi_version": 1,
        "header": "include/fart_field_cabi.h",
        "c_reference": "native/kokkos/fart_field_cabi_ref.c",
        "reference_backend": "rust-scalar-reference",
        "optional_kokkos_backends": [
            "kokkos-serial",
            "kokkos-openmp",
            "kokkos-cuda",
            "kokkos-hip",
            "kokkos-sycl"
        ],
        "fixed_order_reductions_required": true,
        "cpu_reference_complete": true
    })
    .to_string()
}

/// Run the verified 3D adaptive room-enclosure Euler finite-volume solver.
pub fn field_3d_json(nx: usize, ny: usize, nz: usize, steps: usize) -> Result<String, String> {
    let r = run_field_3d(nx, ny, nz, steps).map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.field-3d/v1",
        "dims": r.dims,
        "steps": r.steps,
        "mass_conservation_rel_err": r.mass_conservation_rel_err,
        "energy_conservation_rel_err": r.energy_conservation_rel_err,
        "min_density": r.min_density,
        "min_pressure": r.min_pressure,
        "adaptive_flagged_cells": r.adaptive_flagged_cells,
        "passed": r.passed
    })
    .to_string())
}

/// Verify headless multi-rank MPI domain decomposition with halo exchange and
/// restartable checkpoint parity against single-rank serial evolution.
pub fn field_mpi_json(nx: usize, ranks: usize, steps: usize) -> Result<String, String> {
    let r = verify_mpi_decomposition_and_checkpoint(nx, 4, 4, ranks, steps)
        .map_err(|e| e.to_owned())?;
    Ok(json!({
        "schema": "fart.field-mpi-profile/v1",
        "headless_optional_profile": true,
        "ranks": r.ranks,
        "split_steps": r.split_steps,
        "serial_vs_decomposed_max_diff": r.serial_vs_decomposed_max_diff,
        "checkpoint_restart_max_diff": r.checkpoint_restart_max_diff,
        "verified": r.verified
    })
    .to_string())
}

/// Render the 17-field ML surrogate Model Card as JSON.
pub fn surrogate_card_json() -> String {
    let c = surrogate_model_card();
    json!({
        "schema": "fart.surrogate-model-card/v1",
        "model_id": c.model_id,
        "version": c.version,
        "architecture": c.architecture,
        "intended_use": c.intended_use,
        "out_of_scope_uses": c.out_of_scope_uses,
        "preregistered_baseline": c.preregistered_baseline,
        "training_provenance": c.training_provenance,
        "pi_domain": c.pi_domain,
        "gamma_domain": c.gamma_domain,
        "heldout_max_rel_error": c.heldout_max_rel_error,
        "ood_policy": c.ood_policy,
        "conservation_guarantee": c.conservation_guarantee,
        "calibration_status": c.calibration_status,
        "empirical_validation": c.empirical_validation,
        "determinism": c.determinism,
        "runtime_requirements": c.runtime_requirements,
        "removal_independence": c.removal_independence
    })
    .to_string()
}

/// Evaluate the optional ML surrogate alongside its preregistered non-ML baseline.
pub fn surrogate_predict_json(pi_ratio: f64, gamma: f64) -> String {
    let p = evaluate_surrogate(pi_ratio, gamma);
    json!({
        "schema": "fart.surrogate-prediction/v1",
        "ood_state": p.ood_state.as_str(),
        "baseline_tau": p.baseline_tau,
        "surrogate_tau": p.surrogate_tau,
        "note": p.note
    })
    .to_string()
}

/// Render the same `ref:rp1:v1` calculation in Explorer, Lab, or Research depth view
/// without mutating a single physical number.
pub fn render_depth_view(view: DepthView) -> Result<String, String> {
    let rep = run_quick(&QuickRunRequest {
        sample_rate_hz: 16_000,
        ..Default::default()
    })?;
    Ok(match view {
        DepthView::Explorer => format!(
            "Explorer View (Reference Pfft)\nA tiny puff of air (0.93 kPa above room pressure) finishes in {:.3} seconds and stays calm and subsonic.\nSafe audio digest: {}\n",
            rep.accurate_elapsed_s,
            &rep.wav_sha256[..12]
        ),
        DepthView::Lab => rep.to_text(),
        DepthView::Research => rep.to_json(),
    })
}

/// Run offline `fart doctor` self-diagnosis across core physics, ITU-T H.872
/// audio, 3D manifold geometry, Sod shock tube conservation, and Bernstein
/// quadrature certification.
pub fn run_doctor_json() -> String {
    let quick_ok = run_quick(&QuickRunRequest {
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .map(|r| r.listening.compliant)
    .unwrap_or(false);
    let mesh_ok = grow_fartflake(AcousticPreset::ReferencePfft, false)
        .map(|m| m.verification.verified)
        .unwrap_or(false);
    let sod_ok = run_field_benchmark("sod-shock-tube", RiemannFlux::Hllc)
        .map(|r| r.passed)
        .unwrap_or(false);
    let cert_ok = certify_ordinary_gauss_quadrature(15.0, 7)
        .map(|c| c.total_certified_bound_s < 1e-14)
        .unwrap_or(false);
    let field3d_mpi_ok = run_field_3d(6, 6, 6, 2).map(|r| r.passed).unwrap_or(false)
        && verify_mpi_decomposition_and_checkpoint(8, 4, 4, 2, 4)
            .map(|r| r.verified)
            .unwrap_or(false);
    let all_healthy = quick_ok && mesh_ok && sod_ok && cert_ok && field3d_mpi_ok;
    json!({
        "schema": "fart.doctor/v1",
        "version": env!("CARGO_PKG_VERSION"),
        "healthy": all_healthy,
        "checks": {
            "rp1_quick_and_itu_h872": quick_ok,
            "fartflake_watertight_manifold": mesh_ok,
            "fv_sod_shock_conservation": sod_ok,
            "fv_3d_enclosure_and_mpi_parity": field3d_mpi_ok,
            "bernstein_quadrature_certificate": cert_ok
        },
        "offline_only": true
    })
    .to_string()
}

/// Generate shell completions (`bash`, `zsh`, `fish`, `powershell`) or a ROFF manpage.
pub fn generate_config_asset(kind: &str) -> Result<String, String> {
    let cmds = "reservoir restriction walk reference play ask model capability archive quick broadcast chill freestyle ensemble translate symphony radio mcp a2a artifact card field surrogate doctor config update tui enclosure expand version help";
    match kind {
        "show" => Ok(json!({
            "schema": "fart.config/v1",
            "version": env!("CARGO_PKG_VERSION"),
            "default_depth_view": "lab",
            "offline_mode": true,
            "audio_safety_standard": "ITU-T H.872",
            "no_clobber_default": true
        })
        .to_string()),
        "bash" => Ok(format!(
            "_fart_completions() {{ COMPREPLY=($(compgen -W \"{cmds}\" -- \"${{COMP_WORDS[COMP_CWORD]}}\")); }}\ncomplete -F _fart_completions fart\n"
        )),
        "zsh" => Ok(format!("#compdef fart\n_arguments '1:command:({cmds})'\n")),
        "fish" => Ok(format!("complete -c fart -f -a \"{cmds}\"\n")),
        "powershell" => Ok(format!(
            "Register-ArgumentCompleter -Native -CommandName fart -ScriptBlock {{ param($w) '{cmds}'.Split(' ') | Where-Object {{ $_ -like \"$w*\" }} }}\n"
        )),
        "manpage" => Ok(format!(
            ".TH FART 1 \"2026\" \"F.A.R.T. Lab {}\" \"User Commands\"\n.SH NAME\nfart \\- deterministic continuum fluid-acoustics laboratory\n.SH SYNOPSIS\n.B fart\n<command> [options]\n.SH COMMANDS\n{cmds}\n",
            env!("CARGO_PKG_VERSION")
        )),
        _ => Err(
            "unknown config asset; use show, bash, zsh, fish, powershell, or manpage".to_owned(),
        ),
    }
}

/// TUF-structured offline update verifier checking role hierarchy
/// (`root -> timestamp -> snapshot -> targets`), anti-rollback version floor,
/// expiry tick, and SHA-256 target digest verification.
pub fn verify_tuf_update_bundle(
    metadata_json: &str,
    payload_bytes: &[u8],
    min_version: u64,
    current_tick: u64,
) -> Result<String, String> {
    let doc: Value =
        serde_json::from_str(metadata_json).map_err(|_| "invalid TUF metadata JSON".to_owned())?;
    for role in ["root", "timestamp", "snapshot", "targets"] {
        if doc.get(role).is_none() {
            return Err(format!("missing required TUF role: {role}"));
        }
    }
    let version = doc["targets"]["version"]
        .as_u64()
        .ok_or("missing targets.version")?;
    if version < min_version {
        return Err("rollback rejected: targets.version below monotonic floor".to_owned());
    }
    let expires = doc["timestamp"]["expires_tick"]
        .as_u64()
        .ok_or("missing timestamp.expires_tick")?;
    if current_tick > expires {
        return Err("expired TUF timestamp metadata".to_owned());
    }
    let expected_sha = doc["targets"]["sha256"]
        .as_str()
        .ok_or("missing targets.sha256")?;
    let mut h = Sha256::new();
    h.update(payload_bytes);
    let actual_sha: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if actual_sha != expected_sha {
        return Err("target SHA-256 digest mismatch".to_owned());
    }
    Ok(json!({
        "schema": "fart.tuf-update-verification/v1",
        "verified": true,
        "version": version,
        "sha256": actual_sha,
        "anti_rollback_passed": true
    })
    .to_string())
}
