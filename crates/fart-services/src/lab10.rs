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
        "error_metric_kind": r.error_metric_kind,
        "l1_pressure_error": r.l1_pressure_error,
        "peak_overpressure": r.peak_overpressure,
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
        DepthView::Explorer => {
            let dp_kpa = rep.morphology.overpressure_pa / 1000.0;
            let regime = if rep
                .flow_regime
                .as_ref()
                .is_some_and(|r| r.initial_mach >= 0.999)
            {
                "choked"
            } else {
                "subsonic"
            };
            let spl = rep.oscillator.estimated_spl_db.unwrap_or(0.0);
            format!(
                "Explorer View (Reference Pfft / ref:rp1:v1)\n\n  \
A gentle puff ({dp_kpa:.2} kPa above room pressure) finishes in {:.3} s\n  \
and stays calm and {regime} ({:.0} Hz flutter, ~{spl:.1} dB SPL at {:.1} m).\n  \
Digital levels: peak {:.1} dBFS, RMS {:.1} dBFS (within local caps={}, no ear exposure claim).\n  \
Audio digest:   {}\n\n  \
Note: verified continuum model only -- not a biological measurement.\n  \
Go deeper: fart doctor --view lab | fart doctor --view research\n",
                rep.accurate_elapsed_s,
                rep.oscillator.fundamental_flutter_hz,
                rep.oscillator.observer_distance_m,
                rep.listening.true_peak_dbfs,
                rep.listening.rms_dbfs,
                rep.listening.compliant,
                &rep.wav_sha256[..12]
            )
        }
        DepthView::Lab => rep.to_text(),
        DepthView::Research => {
            let mut val: Value = serde_json::from_str(&rep.to_json()).map_err(|e| e.to_string())?;
            if let Ok(cred) = crate::credibility::credibility_table_json(None)
                && let Some(obj) = val.as_object_mut()
            {
                obj.insert("credibility_table".to_owned(), cred);
            }
            format!("{val}\n")
        }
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
    const COMMANDS: &[(&str, &str, &str)] = &[
        (
            "reservoir",
            "predict",
            "Predict an explicit analytical SI reservoir endpoint.",
        ),
        (
            "restriction",
            "predict history",
            "Predict converging restriction flow or area history.",
        ),
        (
            "walk",
            "simulate refine",
            "Simulate or refine coupled reservoir-restriction blowdown.",
        ),
        (
            "reference",
            "inspect",
            "Inspect the biology-neutral Reference Pfft (ref:rp1:v1).",
        ),
        (
            "play",
            "run replay reconstruct",
            "Run, replay, or reconstruct a bounded local experiment.",
        ),
        (
            "ask",
            "",
            "Compile prose into a dry-run proposal and receipt.",
        ),
        (
            "model",
            "list inspect compare credibility",
            "List, inspect, compare, or audit NASA-STD-7009B model credibility.",
        ),
        (
            "capability",
            "inspect",
            "Inspect law-context capabilities without Earth defaults.",
        ),
        (
            "archive",
            "capture inspect verify replay export migrate",
            "Manage certified .fart case archives.",
        ),
        (
            "bench",
            "design solve bellows spectrum fit worksheet missions stats sensitivity topography",
            "Solve custom puffs, FSI valves, moving-boundary bellows, spectra, identifiability fits, Sobol sensitivity, valve pressure topography, and CSV stats.",
        ),
        ("dock", "", "Investigate the missing docking signal."),
        (
            "vent",
            "",
            "Compare controlled volume and aperture interventions.",
        ),
        (
            "quick",
            "",
            "Run ordinary ref:rp1:v1 acoustics, procedural audio, and presets.",
        ),
        (
            "broadcast",
            "",
            "Generate seeded .fartshow episodes across 7 locale packs.",
        ),
        ("chill", "", "Stream calm, scoreless offline Lab worlds."),
        (
            "freestyle",
            "",
            "Sweep parameters or run Everyday and Wind Tunnel challenges.",
        ),
        (
            "ensemble",
            "plan run inspect",
            "Plan, run, or inspect 7-class ensembles and Forecast Desk.",
        ),
        (
            "translate",
            "",
            "Run semantic Pi-group checks and Pareto Interpretation Council.",
        ),
        (
            "symphony",
            "ident score",
            "Synthesize pressure-standard.v1 ident and Symphony scores.",
        ),
        (
            "radio",
            "list tune",
            "Tune 100% offline deterministic procedural radio stations.",
        ),
        (
            "mcp",
            "describe stdio",
            "Expose the MCP 2026-07-28 stdio JSON-RPC adapter.",
        ),
        (
            "a2a",
            "card task",
            "Inspect the A2A 1.0 Agent Card, tasks, and spectator view.",
        ),
        (
            "artifact",
            "plumeprint grow verify compare",
            "Generate 2D Plumeprints and 3D watertight Fartflakes.",
        ),
        (
            "card",
            "witness ledger boundary postcard",
            "Export privacy-linted SVG cards.",
        ),
        (
            "field",
            "benchmark certify abi 3d mpi schlieren replay",
            "Run verified 1D/axisymmetric/3D/MPI FV, numerical schlieren, replay overlays, and quadrature checks.",
        ),
        (
            "surrogate",
            "card predict",
            "Query the bounded ML surrogate with OOD gating.",
        ),
        (
            "doctor",
            "",
            "Run offline self-diagnosis and Explorer/Lab/Research views.",
        ),
        (
            "config",
            "show bash zsh fish powershell manpage",
            "Show config or generate shell completions and manpage.",
        ),
        (
            "update",
            "check sign verify",
            "Run offline TUF structural and Ed25519 anti-rollback verification.",
        ),
        (
            "tui",
            "",
            "Launch the 2.0 htop-style Terminal Lab (fart-tui).",
        ),
        (
            "enclosure",
            "inspect automate",
            "Inspect or automate the 3.0 Native Enclosure (fart-gdext).",
        ),
        (
            "expand",
            "bubble chemistry pack consortium apocalypse",
            "Run multiphase, chemistry, extreme-regime, and G5 packs.",
        ),
        (
            "profile",
            "worlds characters eval save depth mystery duet equations",
            "Saved world/character profiles, Explorer/Lab/Research depth views, mystery/duet, and equations.",
        ),
        (
            "data",
            "harmonic channels puzzle scale worker-bench equations",
            "Offline field harmonic WLS with checkpoints, planetary channels, streaming scale, and worker bench.",
        ),
        (
            "calc",
            "units convert propagate roots interval fit",
            "Exact rational units, correlated GUM propagation, multi-branch roots, feasible intervals, and LM trace fitting.",
        ),
        (
            "universe",
            "list eval compare soundboard voices gases",
            "Multiverse fundamental constants lab (Earth CODATA SI default), soundboard, planetary voices, and 5-gas voices.",
        ),
        (
            "propulsion",
            "list nozzle sweep mission launch transfer realgas",
            "De Laval nozzles, normal shocks, P0/Pb sweeps, multi-stage ascent, Lambert porkchop transfers, and Peng-Robinson/Redlich-Kwong real-gas EOS.",
        ),
        (
            "mission",
            "list escape-earth run",
            "Run the flagship Escape-Earth nozzle sizing mission and What-If laboratory series.",
        ),
        (
            "acoustics",
            "array map planetary hrtf",
            "Virtual phased microphone arrays (ACO-001), 1/3-octave SPL maps, Mars CO2 relaxation propagation, and SOFA HRIR binaural renders.",
        ),
        (
            "forensic",
            "--format --no-joke --seed --candidates --csv --json-out --force",
            "Forensic Audio Lab parameter & uncertainty inference from a bounded 16-bit WAV file.",
        ),
        (
            "batch",
            "--count --sampler --observable --mode --seed --threads --block-size --tolerance --cache --output --force",
            "Deterministic parallel physics batch solver and cache-resumed study replayer (#117).",
        ),
        (
            "catalog",
            "--workspace --format",
            "Read-only five-workspace task catalog across CLI, TUI, and desktop (#110).",
        ),
        (
            "report",
            "bench nozzle launch transfer",
            "Generate reproducible Markdown, LaTeX booktabs, and Cividis vector SVG scientific lab reports.",
        ),
        (
            "worker",
            "",
            "Persistent bounded cancellable JSON-lines local Rust worker for research and desktop clients.",
        ),
        (
            "law",
            "list inspect",
            "Inspect built-in candidate law contexts and eight capability axes.",
        ),
        (
            "scenario",
            "validate",
            "Validate a bounded fart.scenario-probe/v0alpha1 document without realization.",
        ),
        (
            "evidence",
            "capture inspect verify replay reconstruct",
            "Capture, verify, replay, and reconstruct .fartevidence carriers.",
        ),
        (
            "assurance",
            "list inspect",
            "Inspect declared engineering invariants from the canonical registry.",
        ),
        (
            "quickplay",
            "1 2 3 4 5",
            "Run a synthetic laboratory walk preset and print a short account.",
        ),
        (
            "completion",
            "bash zsh fish powershell",
            "Print a shell completion script for fart.",
        ),
        ("version", "", "Print the release tag and commit."),
        ("help", "", "Show command help without reading inputs."),
    ];
    let cmds: String = COMMANDS
        .iter()
        .map(|(name, _, _)| *name)
        .collect::<Vec<_>>()
        .join(" ");
    match kind {
        "show" => Ok(json!({
            "schema": "fart.config/v1",
            "version": env!("CARGO_PKG_VERSION"),
            "default_depth_view": "lab",
            "offline_mode": true,
            "audio_level_policy": "local-digital-peak-and-rms-caps (no ear exposure claim)",
            "no_clobber_default": true
        })
        .to_string()),
        "bash" => {
            let mut cases = String::new();
            for (name, subs, _) in COMMANDS {
                if !subs.is_empty() {
                    cases.push_str(&format!(
                        "      {name}) COMPREPLY=($(compgen -W \"{subs}\" -- \"$cur\")) ;;\n"
                    ));
                }
            }
            Ok(format!(
                "_fart_completions() {{\n  local cur=\"${{COMP_WORDS[COMP_CWORD]}}\"\n  if [[ $COMP_CWORD -eq 1 ]]; then\n    COMPREPLY=($(compgen -W \"{cmds}\" -- \"$cur\"))\n  elif [[ $COMP_CWORD -eq 2 ]]; then\n    case \"${{COMP_WORDS[1]}}\" in\n{cases}    esac\n  fi\n}}\ncomplete -F _fart_completions fart\n"
            ))
        }
        "zsh" => {
            let mut sub_cases = String::new();
            for (name, subs, _) in COMMANDS {
                if !subs.is_empty() {
                    sub_cases.push_str(&format!("      {name}) _values 'subcommand' {subs} ;;\n"));
                }
            }
            Ok(format!(
                "#compdef fart\n_fart() {{\n  local -a commands\n  commands=({cmds})\n  if (( CURRENT == 2 )); then\n    _describe 'command' commands\n  elif (( CURRENT == 3 )); then\n    case \"$words[2]\" in\n{sub_cases}    esac\n  fi\n}}\ncompdef _fart fart\n"
            ))
        }
        "fish" => {
            let mut out = format!("complete -c fart -n '__fish_use_subcommand' -a '{cmds}'\n");
            for (name, subs, _) in COMMANDS {
                if !subs.is_empty() {
                    out.push_str(&format!(
                        "complete -c fart -n '__fish_seen_subcommand_from {name}' -a '{subs}'\n"
                    ));
                }
            }
            Ok(out)
        }
        "powershell" => {
            let mut map_entries = String::new();
            for (name, subs, _) in COMMANDS {
                if !subs.is_empty() {
                    map_entries.push_str(&format!("    '{name}' = '{subs}'\n"));
                }
            }
            Ok(format!(
                "Register-ArgumentCompleter -Native -CommandName fart -ScriptBlock {{\n  param($wordToComplete, $commandAst, $cursorPosition)\n  $tokens = $commandAst.CommandElements\n  if ($tokens.Count -le 2) {{\n    '{cmds}'.Split(' ') | Where-Object {{ $_ -like \"$wordToComplete*\" }}\n  }} else {{\n    $subs = @{{\n{map_entries}    }}[$tokens[1].Value]\n    if ($subs) {{ $subs.Split(' ') | Where-Object {{ $_ -like \"$wordToComplete*\" }} }}\n  }}\n}}\n"
            ))
        }
        "manpage" => {
            let mut body = format!(
                ".TH FART 1 \"2026\" \"F.A.R.T. Lab {}\" \"User Commands\"\n.SH NAME\nfart \\- deterministic continuum fluid-acoustics laboratory\n.SH SYNOPSIS\n.B fart\n<command> [options]\n.SH COMMANDS\n",
                env!("CARGO_PKG_VERSION")
            );
            for (name, subs, desc) in COMMANDS {
                if subs.is_empty() {
                    body.push_str(&format!(".TP\n.B {name}\n{desc}\n"));
                } else {
                    body.push_str(&format!(".TP\n.B {name} ({subs})\n{desc}\n"));
                }
            }
            body.push_str(
                ".SH EXIT STATUS\n.TP\n.B 0\nCompleted or verified.\n.TP\n.B 1\nUsage error, refusal, or verification failure.\n",
            );
            Ok(body)
        }
        _ => Err(
            "unknown config asset; use show, bash, zsh, fish, powershell, or manpage".to_owned(),
        ),
    }
}

/// Reserved offline TUF root public key slot (SHA-256 NUMS curve point with
/// unknown private scalar until replaced by a maintainer release key via
/// `FART_TUF_ROOT_PUBKEY_HEX` or source pin).
pub const RESERVED_NUMS_ROOT_PUBKEY_HEX: &str =
    "d0f32cfbeac070c5068d983b7d8d308c82fa9592ad7d93c69072a0af70e6fd6f";

/// Domain separation prefix bound into every Ed25519 TUF bundle signature.
const TUF_SIGNATURE_DOMAIN: &[u8] = b"fart.tuf-update-bundle/v1\n";

/// Pinned Ed25519 verification key bound by its SHA-256 `key_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedEd25519Key {
    /// Lowercase hex SHA-256 of the 32-byte Ed25519 public key.
    pub key_id: String,
    /// Raw 32-byte compressed Ed25519 public key.
    pub public_key: [u8; 32],
}

fn encode_lower_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn is_lower_hex_len(s: &str, expected_len: usize) -> bool {
    s.len() == expected_len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Decode exact lowercase hex bytes of length `N` (rejecting uppercase/non-hex).
pub fn decode_lower_hex_fixed<const N: usize>(hex: &str) -> Result<[u8; N], String> {
    if !is_lower_hex_len(hex, N * 2) {
        return Err(format!("expected {} lowercase hex characters", N * 2));
    }
    let mut out = [0_u8; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16)
            .map_err(|_| "invalid hex byte".to_owned())?;
    }
    Ok(out)
}

/// Compute canonical TUF `key_id` = lowercase SHA-256 hex of the 32-byte public key.
pub fn key_id_for_pubkey(pk: &[u8; 32]) -> String {
    let mut h = Sha256::new();
    h.update(pk);
    encode_lower_hex(&h.finalize())
}

/// Parse and validate a 64-hex Ed25519 public key (must be canonical and not small-order).
pub fn parse_ed25519_pubkey_hex(hex: &str) -> Result<PinnedEd25519Key, String> {
    let norm = hex.trim().to_ascii_lowercase();
    let pk: [u8; 32] = decode_lower_hex_fixed(&norm)?;
    if !crate::ed25519::is_valid_public_key(&pk) {
        return Err("invalid or small-order Ed25519 public key".to_owned());
    }
    Ok(PinnedEd25519Key {
        key_id: key_id_for_pubkey(&pk),
        public_key: pk,
    })
}

/// Return the compiled-in pinned TUF root public key set.
pub fn pinned_release_pubkeys() -> Vec<PinnedEd25519Key> {
    let raw = option_env!("FART_TUF_ROOT_PUBKEY_HEX")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(RESERVED_NUMS_ROOT_PUBKEY_HEX);
    match parse_ed25519_pubkey_hex(raw) {
        Ok(k) => vec![k],
        Err(_) => vec![],
    }
}

fn canonical_tuf_signing_payload(doc: &Value) -> Result<Vec<u8>, String> {
    let payload_obj = json!({
        "root": doc["root"],
        "snapshot": doc["snapshot"],
        "targets": doc["targets"],
        "timestamp": doc["timestamp"],
    });
    let canon = serde_json_canonicalizer::to_string(&payload_obj)
        .map_err(|_| "TUF canonicalization failed".to_owned())?;
    let mut msg = Vec::with_capacity(TUF_SIGNATURE_DOMAIN.len() + canon.len());
    msg.extend_from_slice(TUF_SIGNATURE_DOMAIN);
    msg.extend_from_slice(canon.as_bytes());
    Ok(msg)
}

/// Sign a valid unsigned (or re-signed) TUF metadata JSON document using an
/// explicit 32-byte Ed25519 private seed, returning `(signed_json, pubkey_hex, key_id)`.
pub fn sign_tuf_update_bundle(
    metadata_json: &str,
    seed: &[u8; 32],
) -> Result<(String, String, String), String> {
    if metadata_json.len() > 65_536 {
        return Err("TUF metadata exceeds 64 KiB limit".to_owned());
    }
    let doc = crate::json::document(
        metadata_json.as_bytes(),
        crate::json::Limits {
            nodes: 1024,
            array: 64,
            journal: 64,
        },
    )
    .map_err(|d| format!("invalid TUF metadata JSON: {}", d.reason_code))?;
    let root_map = doc
        .as_object()
        .ok_or_else(|| "TUF metadata root must be a JSON object".to_owned())?;
    for key in root_map.keys() {
        if !matches!(
            key.as_str(),
            "root" | "timestamp" | "snapshot" | "targets" | "signatures"
        ) {
            return Err("unknown TUF metadata role".to_owned());
        }
    }
    for role in ["root", "timestamp", "snapshot", "targets"] {
        if !root_map.get(role).is_some_and(Value::is_object) {
            return Err(format!("missing or non-object required TUF role: {role}"));
        }
    }
    let msg = canonical_tuf_signing_payload(&doc)?;
    let pubkey = crate::ed25519::derive_public_key(seed);
    let key_id = key_id_for_pubkey(&pubkey);
    let sig = crate::ed25519::sign_ed25519(seed, &msg);
    let signed = json!({
        "root": doc["root"],
        "timestamp": doc["timestamp"],
        "snapshot": doc["snapshot"],
        "targets": doc["targets"],
        "signatures": [{
            "key_id": key_id,
            "sig": encode_lower_hex(&sig),
        }],
    });
    Ok((signed.to_string(), encode_lower_hex(&pubkey), key_id))
}

/// TUF-structured offline update verifier checking cryptographic Ed25519
/// signatures against compiled-in pinned public keys, role hierarchy
/// (`root -> timestamp -> snapshot -> targets`), strict JSON syntax (no
/// duplicate keys or unknown roles), anti-rollback version floors across
/// `timestamp`/`snapshot`/`targets`, expiry ticks (`current_tick < expires`),
/// mandatory cross-role canonical digest links (`snapshot_sha256` and
/// `targets_sha256`), and SHA-256 target digest.
pub fn verify_tuf_update_bundle(
    metadata_json: &str,
    payload_bytes: &[u8],
    min_version: u64,
    current_tick: u64,
) -> Result<String, String> {
    let keys = pinned_release_pubkeys();
    verify_tuf_update_bundle_with_keys(
        metadata_json,
        payload_bytes,
        min_version,
        current_tick,
        &keys,
    )
}

/// Verify an update bundle in-memory against an explicit slice of pinned Ed25519 public keys.
pub fn verify_tuf_update_bundle_with_keys(
    metadata_json: &str,
    payload_bytes: &[u8],
    min_version: u64,
    current_tick: u64,
    pinned_keys: &[PinnedEd25519Key],
) -> Result<String, String> {
    verify_tuf_update_bundle_with_keys_reader(
        metadata_json,
        std::io::Cursor::new(payload_bytes),
        128 * 1024 * 1024,
        min_version,
        current_tick,
        pinned_keys,
        "explicit-pinned-keys",
    )
}

/// Streaming variant of [`verify_tuf_update_bundle`] using compiled-in pinned release keys.
pub fn verify_tuf_update_bundle_reader<R: std::io::Read>(
    metadata_json: &str,
    reader: R,
    max_payload_bytes: u64,
    min_version: u64,
    current_tick: u64,
) -> Result<String, String> {
    let keys = pinned_release_pubkeys();
    verify_tuf_update_bundle_with_keys_reader(
        metadata_json,
        reader,
        max_payload_bytes,
        min_version,
        current_tick,
        &keys,
        "pinned-built-in",
    )
}

/// Streaming TUF + Ed25519 verifier checking against an explicit set of pinned keys.
pub fn verify_tuf_update_bundle_with_keys_reader<R: std::io::Read>(
    metadata_json: &str,
    mut reader: R,
    max_payload_bytes: u64,
    min_version: u64,
    current_tick: u64,
    pinned_keys: &[PinnedEd25519Key],
    key_trust: &str,
) -> Result<String, String> {
    if pinned_keys.is_empty() {
        return Err("no pinned Ed25519 release public keys configured".to_owned());
    }
    if metadata_json.len() > 65_536 {
        return Err("TUF metadata exceeds 64 KiB limit".to_owned());
    }
    let doc = crate::json::document(
        metadata_json.as_bytes(),
        crate::json::Limits {
            nodes: 1024,
            array: 64,
            journal: 64,
        },
    )
    .map_err(|d| format!("invalid TUF metadata JSON: {}", d.reason_code))?;
    let root_map = doc
        .as_object()
        .ok_or_else(|| "TUF metadata root must be a JSON object".to_owned())?;
    for key in root_map.keys() {
        if !matches!(
            key.as_str(),
            "root" | "timestamp" | "snapshot" | "targets" | "signatures"
        ) {
            return Err("unknown TUF metadata role".to_owned());
        }
    }
    for role in ["root", "timestamp", "snapshot", "targets"] {
        if !root_map.get(role).is_some_and(Value::is_object) {
            return Err(format!("missing or non-object required TUF role: {role}"));
        }
    }
    for (role, allowed) in [
        ("root", &["version", "expires_tick"][..]),
        (
            "timestamp",
            &["version", "expires_tick", "snapshot_sha256"][..],
        ),
        (
            "snapshot",
            &["version", "expires_tick", "targets_sha256"][..],
        ),
        ("targets", &["version", "expires_tick", "sha256"][..]),
    ] {
        if let Some(obj) = root_map.get(role).and_then(Value::as_object) {
            for k in obj.keys() {
                if !allowed.contains(&k.as_str()) {
                    return Err(format!("unknown field inside TUF {role} role"));
                }
            }
        }
    }

    // Cryptographic Ed25519 signature verification against pinned keys (fail closed).
    let sig_arr = root_map
        .get("signatures")
        .and_then(Value::as_array)
        .filter(|arr| !arr.is_empty() && arr.len() <= 8)
        .ok_or_else(|| "missing or empty required TUF signatures array".to_owned())?;
    let signing_msg = canonical_tuf_signing_payload(&doc)?;
    let mut verified_key_ids: Vec<String> = Vec::new();
    for entry in sig_arr {
        let sig_obj = entry
            .as_object()
            .ok_or_else(|| "TUF signature entry must be an object".to_owned())?;
        if sig_obj.len() != 2
            || sig_obj
                .keys()
                .any(|k| !matches!(k.as_str(), "key_id" | "sig"))
        {
            return Err("invalid fields in TUF signature entry".to_owned());
        }
        let key_id = sig_obj
            .get("key_id")
            .and_then(Value::as_str)
            .filter(|s| is_lower_hex_len(s, 64))
            .ok_or_else(|| {
                "invalid or missing signature key_id (expected 64 lowercase hex)".to_owned()
            })?;
        let sig_hex = sig_obj
            .get("sig")
            .and_then(Value::as_str)
            .filter(|s| is_lower_hex_len(s, 128))
            .ok_or_else(|| {
                "invalid or missing Ed25519 sig (expected 128 lowercase hex)".to_owned()
            })?;
        let sig_bytes: [u8; 64] = decode_lower_hex_fixed(sig_hex)?;
        if let Some(pinned) = pinned_keys.iter().find(|k| k.key_id == key_id) {
            if !crate::ed25519::verify_ed25519(&pinned.public_key, &signing_msg, &sig_bytes) {
                return Err(format!("invalid Ed25519 signature for pinned key {key_id}"));
            }
            if !verified_key_ids.iter().any(|id| id == key_id) {
                verified_key_ids.push(key_id.to_owned());
            }
        }
    }
    if verified_key_ids.is_empty() {
        return Err("bundle signature is not from any pinned Ed25519 public key".to_owned());
    }

    let root_ver = doc["root"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero root.version".to_owned())?;
    let ts_ver = doc["timestamp"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero timestamp.version".to_owned())?;
    let snap_ver = doc["snapshot"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero snapshot.version".to_owned())?;
    let version = doc["targets"]["version"]
        .as_u64()
        .filter(|&v| v >= 1)
        .ok_or_else(|| "missing or zero targets.version".to_owned())?;
    if ts_ver < min_version || snap_ver < min_version || version < min_version {
        return Err("rollback rejected: role version below monotonic floor".to_owned());
    }
    let expires = doc["timestamp"]["expires_tick"]
        .as_u64()
        .ok_or_else(|| "missing timestamp.expires_tick".to_owned())?;
    if current_tick >= expires {
        return Err("expired TUF timestamp metadata".to_owned());
    }
    for role in ["root", "snapshot", "targets"] {
        let role_exp = doc[role]
            .get("expires_tick")
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("missing or invalid {role}.expires_tick"))?;
        if current_tick >= role_exp {
            return Err(format!("expired TUF {role} metadata"));
        }
    }
    let is_lower_sha256 = |s: &str| is_lower_hex_len(s, 64);
    let expected_snap_sha = doc["timestamp"]
        .get("snapshot_sha256")
        .and_then(Value::as_str)
        .filter(|s| is_lower_sha256(s))
        .ok_or_else(|| {
            "missing or invalid timestamp.snapshot_sha256 (must be 64 lowercase hex characters)"
                .to_owned()
        })?;
    {
        let canon = serde_json_canonicalizer::to_string(&doc["snapshot"])
            .map_err(|_| "snapshot canonicalization failed".to_owned())?;
        let mut h = Sha256::new();
        h.update(canon.as_bytes());
        let actual = encode_lower_hex(&h.finalize());
        if actual != expected_snap_sha {
            return Err("timestamp->snapshot SHA-256 link mismatch".to_owned());
        }
    }
    let expected_tgt_sha = doc["snapshot"]
        .get("targets_sha256")
        .and_then(Value::as_str)
        .filter(|s| is_lower_sha256(s))
        .ok_or_else(|| {
            "missing or invalid snapshot.targets_sha256 (must be 64 lowercase hex characters)"
                .to_owned()
        })?;
    {
        let canon = serde_json_canonicalizer::to_string(&doc["targets"])
            .map_err(|_| "targets canonicalization failed".to_owned())?;
        let mut h = Sha256::new();
        h.update(canon.as_bytes());
        let actual = encode_lower_hex(&h.finalize());
        if actual != expected_tgt_sha {
            return Err("snapshot->targets SHA-256 link mismatch".to_owned());
        }
    }
    let expected_sha = doc["targets"]["sha256"]
        .as_str()
        .ok_or_else(|| "missing targets.sha256".to_owned())?;
    if !is_lower_sha256(expected_sha) {
        return Err("targets.sha256 must be 64 lowercase hex characters".to_owned());
    }
    let mut h = Sha256::new();
    let mut total = 0_u64;
    let mut buf = [0_u8; 65_536];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|_| "cannot read target payload".to_owned())?;
        if n == 0 {
            break;
        }
        total = total.saturating_add(n as u64);
        if total > max_payload_bytes {
            return Err("target payload exceeds maximum allowed size".to_owned());
        }
        h.update(&buf[..n]);
    }
    if total == 0 {
        return Err("target payload is empty".to_owned());
    }
    let actual_sha = encode_lower_hex(&h.finalize());
    if actual_sha != expected_sha {
        return Err("target SHA-256 digest mismatch".to_owned());
    }
    Ok(json!({
        "schema": "fart.tuf-update-verification/v1",
        "verification_mode": "tuf-ed25519-pinned-key-and-digest",
        "cryptographic_signatures_verified": true,
        "key_trust": key_trust,
        "verified_key_ids": verified_key_ids,
        "verified": true,
        "root_version": root_ver,
        "timestamp_version": ts_ver,
        "snapshot_version": snap_ver,
        "version": version,
        "sha256": actual_sha,
        "anti_rollback_passed": true
    })
    .to_string())
}
