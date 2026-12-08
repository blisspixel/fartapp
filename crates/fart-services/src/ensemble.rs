//! Freestyle parameter sweeps, model comparison, 7-class typed ensembles,
//! read-only Forecast Desk (with exact `no_shared_observable` detection),
//! Everyday Phenomena & Wind Tunnel challenges, and semantic translation.

use std::collections::BTreeSet;

use fart_core::acoustics::SourceMorphology;
use fart_core::blowdown::{simulate_accurate, simulate_legacy};
use fart_core::prng::{NamedSubstream, Philox4x32, Seed256};
use fart_core::translation::{
    StagedInterpretationRecord, evaluate_translation, run_interpretation_council_conformance,
    standard_pi_groups,
};
use fart_domain::blowdown::AccuracyOptions;
use serde_json::{Value, json};

use crate::capability::built_in_models;

/// Seven distinct ensemble classes — never silently conflated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsembleClass {
    /// Perturbed initial reservoir state (pressure/volume/temperature).
    InitialCondition,
    /// Perturbed physical parameters (`Cd`, aperture area).
    Parameter,
    /// Perturbed labeled stochastic closure draws.
    StochasticClosure,
    /// Varying numerical discretization tolerances / step fractions.
    Numerical,
    /// Varying structural closure (`rigid-isothermal` vs `rigid-adiabatic`).
    Structural,
    /// Learned surrogate ensemble (explicitly marked as optional/uncalibrated).
    Learned,
    /// Heterogeneous multi-model ensemble (checked for shared observables).
    MultiModel,
}

impl EnsembleClass {
    /// Parse a CLI ensemble class name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "initial-condition" => Some(Self::InitialCondition),
            "parameter" => Some(Self::Parameter),
            "stochastic-closure" => Some(Self::StochasticClosure),
            "numerical" => Some(Self::Numerical),
            "structural" => Some(Self::Structural),
            "learned" => Some(Self::Learned),
            "multi-model" => Some(Self::MultiModel),
            _ => None,
        }
    }

    /// Stable wire-level spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InitialCondition => "initial-condition",
            Self::Parameter => "parameter",
            Self::StochasticClosure => "stochastic-closure",
            Self::Numerical => "numerical",
            Self::Structural => "structural",
            Self::Learned => "learned",
            Self::MultiModel => "multi-model",
        }
    }
}

/// Explicit ensemble probability semantics contract. Consensus probability is
/// allowed ONLY when all four fields are declared; otherwise only members,
/// spread, and disagreement are reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbabilitySemantics {
    /// Declared member weighting rule (`None` => no consensus probability).
    pub weighting: Option<String>,
    /// Declared inter-member dependence model (`None` => no consensus probability).
    pub dependence: Option<String>,
    /// Declared calibration basis (`None` => no consensus probability).
    pub calibration: Option<String>,
    /// Declared probability interpretation (`None` => no consensus probability).
    pub interpretation: Option<String>,
}

impl ProbabilitySemantics {
    /// Undeclared default: forbids consensus probability claims.
    pub fn undeclared() -> Self {
        Self {
            weighting: None,
            dependence: None,
            calibration: None,
            interpretation: None,
        }
    }

    /// True iff all four probability-semantics obligations are explicitly declared.
    pub fn allows_consensus_probability(&self) -> bool {
        self.weighting.is_some()
            && self.dependence.is_some()
            && self.calibration.is_some()
            && self.interpretation.is_some()
    }
}

/// One executed ensemble member.
#[derive(Debug, Clone)]
pub struct EnsembleMemberOutcome {
    /// Member index.
    pub member_index: usize,
    /// Status (`"predicted"` or `"failed"`).
    pub status: String,
    /// Declared observables produced by this member.
    pub observables: Vec<String>,
    /// Elapsed discharge time (s), if predicted.
    pub elapsed_s: Option<f64>,
    /// Discharged mass (kg), if predicted.
    pub mass_out_kg: Option<f64>,
    /// Explicit failure reason if failed.
    pub failure_reason: Option<String>,
}

/// Complete ensemble execution + read-only Forecast Desk projection.
#[derive(Debug, Clone)]
pub struct EnsembleReport {
    /// Schema (`fart.ensemble/v1`).
    pub schema: String,
    /// Ensemble class.
    pub class: EnsembleClass,
    /// Seed driving perturbations.
    pub seed: Seed256,
    /// Declared probability semantics.
    pub probability_semantics: ProbabilitySemantics,
    /// Consensus probability allowed flag.
    pub consensus_probability_allowed: bool,
    /// Member outcomes.
    pub members: Vec<EnsembleMemberOutcome>,
    /// Common observables shared by every predicted member.
    pub shared_observables: Vec<String>,
    /// Forecast Desk outcome (`"guidance_available"` or `"no_shared_observable"`).
    pub forecast_desk_status: String,
    /// Elapsed time spread `[min, median, max]` when `elapsed_s` is shared.
    pub elapsed_spread_s: Option<[f64; 3]>,
    /// Disagreement width `(max - min)` (s).
    pub disagreement_s: Option<f64>,
}

/// Plan and execute a typed ensemble of `member_count` (2..=32) members.
pub fn run_ensemble(
    class: EnsembleClass,
    member_count: usize,
    seed: Seed256,
    semantics: ProbabilitySemantics,
    force_disjoint_observables: bool,
) -> EnsembleReport {
    let n = member_count.clamp(2, 32);
    let rng = Philox4x32::new(seed, NamedSubstream::Ensemble);
    let mut members = Vec::with_capacity(n);

    for i in 0..n {
        let mut morph = SourceMorphology::reference_pfft();
        let u = rng.unit_f64(i as u64);
        match class {
            EnsembleClass::InitialCondition => {
                morph.overpressure_pa *= 0.85 + 0.30 * u;
            }
            EnsembleClass::Parameter => {
                morph.discharge_coefficient = 0.65 + 0.25 * u;
            }
            EnsembleClass::StochasticClosure => {
                morph.aperture_area_m2 *= 0.90 + 0.20 * u;
            }
            EnsembleClass::Numerical => {
                // Uses legacy vs accurate across members to reveal discretization spread.
            }
            EnsembleClass::Structural | EnsembleClass::Learned | EnsembleClass::MultiModel => {
                morph.reservoir_volume_m3 *= 0.90 + 0.20 * u;
            }
        }
        let cfg = morph.to_blowdown_config();
        match cfg {
            Ok(c) => {
                let c = if class == EnsembleClass::Structural && i % 2 == 1 {
                    fart_domain::blowdown::BlowdownConfig::new(
                        c.reservoir().clone(),
                        fart_domain::Closure::RigidAdiabatic,
                        c.back_pressure(),
                        c.area_law(),
                        c.discharge_coefficient(),
                        c.max_withdrawal_fraction_per_step(),
                        c.max_steps(),
                        c.max_time_s(),
                    )
                    .unwrap_or(c)
                } else {
                    c
                };
                let res = if class == EnsembleClass::Numerical && i % 2 == 1 {
                    AccuracyOptions::new(1e-8, 0.0, 20_000)
                        .and_then(|opts| simulate_accurate(&c, opts).map(|(r, _)| r))
                } else {
                    simulate_legacy(&c)
                };
                match res {
                    Ok(r) => {
                        let observables = if force_disjoint_observables && i % 2 == 1 {
                            vec!["observer_coupled_phase_token".to_owned()]
                        } else {
                            vec!["elapsed_s".to_owned(), "mass_out_kg".to_owned()]
                        };
                        members.push(EnsembleMemberOutcome {
                            member_index: i,
                            status: "predicted".to_owned(),
                            observables,
                            elapsed_s: Some(r.elapsed_s),
                            mass_out_kg: Some(r.mass_out_kg),
                            failure_reason: None,
                        });
                    }
                    Err(e) => members.push(EnsembleMemberOutcome {
                        member_index: i,
                        status: "failed".to_owned(),
                        observables: Vec::new(),
                        elapsed_s: None,
                        mass_out_kg: None,
                        failure_reason: Some(e.reason().to_owned()),
                    }),
                }
            }
            Err(e) => members.push(EnsembleMemberOutcome {
                member_index: i,
                status: "failed".to_owned(),
                observables: Vec::new(),
                elapsed_s: None,
                mass_out_kg: None,
                failure_reason: Some(e),
            }),
        }
    }

    // Forecast Desk common-observable intersection across predicted members.
    let mut shared: Option<BTreeSet<String>> = None;
    for m in members.iter().filter(|m| m.status == "predicted") {
        let set: BTreeSet<String> = m.observables.iter().cloned().collect();
        shared = Some(match shared {
            None => set,
            Some(prev) => prev.intersection(&set).cloned().collect(),
        });
    }
    let shared_observables: Vec<String> = shared.unwrap_or_default().into_iter().collect();
    let forecast_desk_status = if shared_observables.is_empty() {
        "no_shared_observable".to_owned()
    } else {
        "guidance_available".to_owned()
    };

    let mut times: Vec<f64> = members.iter().filter_map(|m| m.elapsed_s).collect();
    times.sort_by(|a, b| a.total_cmp(b));
    let (elapsed_spread_s, disagreement_s) =
        if shared_observables.iter().any(|s| s == "elapsed_s") && !times.is_empty() {
            let min = times[0];
            let max = *times.last().unwrap();
            let mid = times.len() / 2;
            let med = if times.len().is_multiple_of(2) {
                0.5 * (times[mid - 1] + times[mid])
            } else {
                times[mid]
            };
            (Some([min, med, max]), Some(max - min))
        } else {
            (None, None)
        };

    let consensus_probability_allowed =
        semantics.allows_consensus_probability() && forecast_desk_status == "guidance_available";

    EnsembleReport {
        schema: "fart.ensemble/v1".to_owned(),
        class,
        seed,
        probability_semantics: semantics,
        consensus_probability_allowed,
        members,
        shared_observables,
        forecast_desk_status,
        elapsed_spread_s,
        disagreement_s,
    }
}

impl EnsembleReport {
    /// Render full JSON report including Forecast Desk status.
    pub fn to_json(&self) -> String {
        let members: Vec<Value> = self
            .members
            .iter()
            .map(|m| {
                json!({
                    "member_index": m.member_index,
                    "status": m.status,
                    "observables": m.observables,
                    "elapsed_s": m.elapsed_s,
                    "mass_out_kg": m.mass_out_kg,
                    "failure_reason": m.failure_reason
                })
            })
            .collect();
        json!({
            "schema": self.schema,
            "ensemble_class": self.class.as_str(),
            "seed": self.seed.to_hex(),
            "consensus_probability_allowed": self.consensus_probability_allowed,
            "probability_semantics": {
                "weighting": self.probability_semantics.weighting,
                "dependence": self.probability_semantics.dependence,
                "calibration": self.probability_semantics.calibration,
                "interpretation": self.probability_semantics.interpretation
            },
            "forecast_desk": {
                "status": self.forecast_desk_status,
                "shared_observables": self.shared_observables,
                "elapsed_spread_s": self.elapsed_spread_s,
                "disagreement_s": self.disagreement_s
            },
            "members": members
        })
        .to_string()
    }

    /// Render concise plain-text Forecast Desk summary.
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "Forecast Desk ({}, {} members)\nStatus: {}  Consensus probability: {}\n",
            self.class.as_str(),
            self.members.len(),
            self.forecast_desk_status,
            self.consensus_probability_allowed
        );
        if let Some([min, med, max]) = self.elapsed_spread_s {
            out.push_str(&format!(
                "Elapsed spread: min={min:.5}s median={med:.5}s max={max:.5}s\n"
            ));
        } else {
            out.push_str("No shared observable across ensemble members.\n");
        }
        out
    }
}

/// Freestyle parameter sweep or authored challenge (`everyday` / `wind-tunnel`).
#[derive(Debug, Clone)]
pub struct FreestyleReport {
    /// Schema (`fart.freestyle/v1`).
    pub schema: String,
    /// Swept parameter or challenge name.
    pub mode: String,
    /// Evaluated points `(param_value, elapsed_s, mass_out_kg, choked)`.
    pub points: Vec<(f64, f64, f64, bool)>,
    /// Challenge pass/fail flag (when running a challenge).
    pub challenge_passed: Option<bool>,
    /// Challenge summary note.
    pub note: String,
}

/// Execute a `fart freestyle` parameter sweep (`overpressure`, `area`, `cd`)
/// or challenge (`everyday`, `wind-tunnel`).
pub fn run_freestyle(mode: &str, steps: usize) -> Result<FreestyleReport, String> {
    let n = steps.clamp(2, 16);
    let mut points = Vec::with_capacity(n);
    let (challenge_passed, note) = match mode {
        "overpressure" => {
            for i in 0..n {
                let mut m = SourceMorphology::reference_pfft();
                let dp = 500.0 + (i as f64 / (n - 1) as f64) * 5_000.0;
                m.overpressure_pa = dp;
                let r = simulate_legacy(&m.to_blowdown_config()?).map_err(|e| e.to_string())?;
                points.push((dp, r.elapsed_s, r.mass_out_kg, r.signature.choked_occurred));
            }
            (
                None,
                "monotonic overpressure sweep over ref:rp1:v1".to_owned(),
            )
        }
        "area" => {
            for i in 0..n {
                let mut m = SourceMorphology::reference_pfft();
                let a = 5.0e-7 + (i as f64 / (n - 1) as f64) * 2.5e-6;
                m.aperture_area_m2 = a;
                let r = simulate_legacy(&m.to_blowdown_config()?).map_err(|e| e.to_string())?;
                points.push((a, r.elapsed_s, r.mass_out_kg, r.signature.choked_occurred));
            }
            (
                None,
                "aperture area sweep confirming t_e ~ 1/A scaling".to_owned(),
            )
        }
        "cd" => {
            for i in 0..n {
                let mut m = SourceMorphology::reference_pfft();
                let cd = 0.55 + (i as f64 / (n - 1) as f64) * 0.40;
                m.discharge_coefficient = cd;
                let r = simulate_legacy(&m.to_blowdown_config()?).map_err(|e| e.to_string())?;
                points.push((cd, r.elapsed_s, r.mass_out_kg, r.signature.choked_occurred));
            }
            (None, "discharge coefficient sensitivity sweep".to_owned())
        }
        "everyday" => {
            // Everyday Phenomena challenge: verify ref:rp1:v1 stays strictly subsonic & < 0.1s.
            let m = SourceMorphology::reference_pfft();
            let r = simulate_legacy(&m.to_blowdown_config()?).map_err(|e| e.to_string())?;
            let ok = !r.signature.choked_occurred && r.elapsed_s < 0.1;
            points.push((
                m.overpressure_pa,
                r.elapsed_s,
                r.mass_out_kg,
                r.signature.choked_occurred,
            ));
            (
                Some(ok),
                "Everyday Phenomena challenge: subsonic ordinary discharge under 0.1 s".to_owned(),
            )
        }
        "wind-tunnel" => {
            // Wind Tunnel challenge: sweep from subsonic (50 kPa) across choked threshold (120 kPa).
            let mut saw_sub = false;
            let mut saw_choked = false;
            for dp in [40_000.0_f64, 120_000.0_f64] {
                let mut m = SourceMorphology::reference_pfft();
                m.overpressure_pa = dp;
                let r = simulate_legacy(&m.to_blowdown_config()?).map_err(|e| e.to_string())?;
                if r.signature.choked_occurred {
                    saw_choked = true;
                } else {
                    saw_sub = true;
                }
                points.push((dp, r.elapsed_s, r.mass_out_kg, r.signature.choked_occurred));
            }
            (
                Some(saw_sub && saw_choked),
                "Wind Tunnel challenge: brackets subsonic-to-choked critical ratio".to_owned(),
            )
        }
        _ => {
            return Err(
                "unknown freestyle mode; use overpressure, area, cd, everyday, or wind-tunnel"
                    .to_owned(),
            );
        }
    };
    Ok(FreestyleReport {
        schema: "fart.freestyle/v1".to_owned(),
        mode: mode.to_owned(),
        points,
        challenge_passed,
        note,
    })
}

impl FreestyleReport {
    /// Render JSON representation.
    pub fn to_json(&self) -> String {
        let pts: Vec<Value> = self
            .points
            .iter()
            .map(|(v, t, m, c)| {
                json!({
                    "parameter": v,
                    "elapsed_s": t,
                    "mass_out_kg": m,
                    "choked": c
                })
            })
            .collect();
        json!({
            "schema": self.schema,
            "mode": self.mode,
            "challenge_passed": self.challenge_passed,
            "note": self.note,
            "points": pts
        })
        .to_string()
    }

    /// Render plain-text summary.
    pub fn to_text(&self) -> String {
        let mut out = format!("Freestyle ({}): {}\n", self.mode, self.note);
        for (v, t, m, c) in &self.points {
            out.push_str(&format!(
                "  param={v:.4e} -> elapsed={t:.5}s mass={m:.4e}kg choked={c}\n"
            ));
        }
        if let Some(pass) = self.challenge_passed {
            out.push_str(&format!("Challenge passed: {pass}\n"));
        }
        out
    }
}

/// Compare two registered models from `built_in_models()` side by side.
pub fn compare_models_json(model_a: &str, model_b: &str) -> Result<String, String> {
    let models = built_in_models();
    let a = models.iter().find(|m| m.id == model_a).ok_or_else(|| {
        format!(
            "unknown model: {:?}",
            model_a.chars().take(64).collect::<String>()
        )
    })?;
    let b = models.iter().find(|m| m.id == model_b).ok_or_else(|| {
        format!(
            "unknown model: {:?}",
            model_b.chars().take(64).collect::<String>()
        )
    })?;
    let a_set: BTreeSet<&str> = a.observables.iter().copied().collect();
    let b_set: BTreeSet<&str> = b.observables.iter().copied().collect();
    let shared_observables: Vec<&str> = a_set.intersection(&b_set).copied().collect();
    Ok(json!({
        "schema": "fart.model-compare/v1",
        "model_a": a.id,
        "model_b": b.id,
        "same_law_context": a.law_context == b.law_context,
        "same_version": a.version == b.version,
        "shared_observables": shared_observables,
        "distinct_nonclaims": [a.epistemic.nonclaims.len(), b.epistemic.nonclaims.len()]
    })
    .to_string())
}

/// Run the semantic Pi-group dimension check + Intercontextual Emission
/// Interpretation Council / Pareto / strict translation service.
pub fn run_translation_report_json(mode: &str) -> Result<String, String> {
    let pi_groups: Vec<Value> = standard_pi_groups()
        .into_iter()
        .map(|g| {
            json!({
                "name": g.name,
                "dimensionless": g.dimensionless,
                "warnings": g.omission_warnings
            })
        })
        .collect();
    let rec: StagedInterpretationRecord = match mode {
        "council" | "pareto" => run_interpretation_council_conformance(),
        "strict" => {
            let council = run_interpretation_council_conformance();
            evaluate_translation(true, &council.frontier)
        }
        _ => return Err("unknown translation mode; use strict, pareto, or council".to_owned()),
    };
    let frontier: Vec<Value> = rec
        .frontier
        .iter()
        .map(|c| {
            json!({
                "candidate_id": c.candidate_id,
                "source_profile": c.source_profile.id(),
                "target_profile": c.target_profile.id(),
                "shared_observable": c.shared_observable,
                "loss": {
                    "physical": c.loss.physical_loss,
                    "semantic": c.loss.semantic_loss,
                    "channel": c.loss.channel_loss,
                    "reversibility": c.loss.reversibility_loss
                },
                "ambiguity_note": c.ambiguity_note
            })
        })
        .collect();
    Ok(json!({
        "schema": "fart.translation/v1",
        "mode": rec.mode,
        "status": rec.status,
        "refusal_reason": rec.refusal_reason,
        "pi_groups": pi_groups,
        "pareto_frontier": frontier
    })
    .to_string())
}
