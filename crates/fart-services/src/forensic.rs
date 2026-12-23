//! Service facade for Forensic Audio Lab (#109): bounded 16 MiB WAV decoding,
//! YIN/spectral/crackle summary extraction, ABC posterior inference, `--no-joke`
//! `physics_sha256` invariance, Sherlock prose / clinical text / SR / JSON / CSV.

use std::fmt::Write as _;

use fart_core::forensic::{
    ForensicInferenceConfig, ForensicInferenceReport, infer_puff_from_audio,
};
use fart_core::spectrum::decode_wav_pcm16;
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;

use crate::agent_play::sha256_hex;

/// Maximum WAV file size accepted by Forensic Audio Lab (16 MiB).
pub const MAX_FORENSIC_WAV_BYTES: usize = 16 * 1024 * 1024;

/// Output presentation format for `fart forensic`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForensicFormat {
    /// Human-readable report (Sherlock case file or dry clinical text with `--no-joke`).
    Text,
    /// Structured JSON report (`fart.forensic-case/v1`).
    Json,
    /// Plain ASCII/line-oriented screen-reader output.
    ScreenReader,
}

impl ForensicFormat {
    /// Parse a CLI format identifier (`text`, `json`, `sr`, `screen-reader`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "text" => Some(Self::Text),
            "json" => Some(Self::Json),
            "sr" | "screen-reader" => Some(Self::ScreenReader),
            _ => None,
        }
    }
}

/// Service configuration for a forensic audio case analysis.
#[derive(Clone, Debug, PartialEq)]
pub struct ForensicServiceConfig {
    /// Philox deterministic inference seed.
    pub seed: u64,
    /// Candidate budget (`8..=96`, default `24`).
    pub candidate_count: usize,
    /// Strip Sherlock detective prose while leaving physics numbers & SHA-256 unchanged.
    pub no_joke: bool,
    /// Output format.
    pub format: ForensicFormat,
}

impl Default for ForensicServiceConfig {
    fn default() -> Self {
        Self {
            seed: 2_026_109,
            candidate_count: 24,
            no_joke: false,
            format: ForensicFormat::Text,
        }
    }
}

/// Complete forensic analysis output across JSON, text, and CSV views.
#[derive(Clone, Debug, PartialEq)]
pub struct ForensicCaseOutput {
    /// Canonical JSON document (`fart.forensic-case/v1`).
    pub json_string: String,
    /// Rendered text or screen-reader report.
    pub rendered: String,
    /// Extracted YIN `f0(t)` contour CSV.
    pub csv: String,
    /// SHA-256 digest of all scientific quantities (invariant under `--no-joke`).
    pub physics_sha256: String,
    /// SHA-256 digest of input WAV bytes.
    pub wav_sha256: String,
}

fn physics_payload(wav_sha256: &str, rep: &ForensicInferenceReport) -> Value {
    let f = &rep.features;
    let s = &f.spectrum;
    json!({
        "schema": "fart.forensic-case/v1",
        "wav_sha256": wav_sha256,
        "sample_rate_hz": f.sample_rate_hz,
        "onset_s": f.onset_s,
        "duration_s": f.duration_s,
        "decay_tau_s": f.decay_tau_s,
        "median_f0_hz": f.median_f0_hz,
        "f0_iqr_hz": f.f0_iqr_hz,
        "mean_voicing_confidence": f.mean_voicing_confidence,
        "harmonic_ratios_re_f0": f.harmonic_ratios_re_f0,
        "crackle_count": f.crackle_count,
        "crackle_rate_hz": f.crackle_rate_hz,
        "hf_impulse_ratio": f.hf_impulse_ratio,
        "spectrum": {
            "discrete_peak_dbfs": s.discrete_peak_dbfs,
            "true_peak_4x_dbfs": s.true_peak_4x_dbfs,
            "rms_dbfs": s.rms_dbfs,
            "interpolated_peak_hz": s.interpolated_peak_hz,
            "centroid_hz": s.centroid_hz,
            "bandwidth_hz": s.bandwidth_hz,
            "rolloff_85_hz": s.rolloff_85_hz,
            "spectral_flatness": s.spectral_flatness,
            "harmonic_to_noise_db": s.harmonic_to_noise_db,
            "parseval_relative_error": s.parseval_relative_error
        },
        "overpressure_pa": {
            "p05": rep.overpressure_pa.p05,
            "p50": rep.overpressure_pa.p50,
            "p95": rep.overpressure_pa.p95
        },
        "conductance_cd_a_m2": {
            "p05": rep.conductance_cd_a_m2.p05,
            "p50": rep.conductance_cd_a_m2.p50,
            "p95": rep.conductance_cd_a_m2.p95
        },
        "stiffness_scale": {
            "p05": rep.stiffness_scale.p05,
            "p50": rep.stiffness_scale.p50,
            "p95": rep.stiffness_scale.p95
        },
        "posterior_f0_hz": rep.posterior_f0_hz,
        "model_comparison": {
            "best_dry_distance": rep.model_comparison.best_dry_distance,
            "best_wet_distance": rep.model_comparison.best_wet_distance,
            "log_bayes_factor_wet_vs_dry": rep.model_comparison.log_bayes_factor_wet_vs_dry,
            "preferred_model": rep.model_comparison.preferred_model
        },
        "posterior_predictive": {
            "resynthesized_f0_hz": rep.posterior_predictive.resynthesized_f0_hz,
            "resynthesized_centroid_hz": rep.posterior_predictive.resynthesized_centroid_hz,
            "resynthesized_duration_s": rep.posterior_predictive.resynthesized_duration_s,
            "normalized_feature_residual": rep.posterior_predictive.normalized_feature_residual,
            "passed": rep.posterior_predictive.passed
        },
        "unidentified_directions": rep.unidentified_directions.iter().map(|u| json!({
            "direction": u.direction,
            "reason": u.reason
        })).collect::<Vec<_>>(),
        "model_mismatch_note": rep.model_mismatch_note,
        "seed": rep.config.seed,
        "candidate_count": rep.config.candidate_count
    })
}

fn render_text(
    rep: &ForensicInferenceReport,
    no_joke: bool,
    wav_sha256: &str,
    physics_sha256: &str,
) -> String {
    let f0_str = rep
        .features
        .median_f0_hz
        .map_or_else(|| "unvoiced".to_owned(), |v| format!("{v:.2} Hz"));
    let cent_str = rep
        .features
        .spectrum
        .centroid_hz
        .map_or_else(|| "n/a".to_owned(), |v| format!("{v:.1} Hz"));
    let hnr_str = rep
        .features
        .spectrum
        .harmonic_to_noise_db
        .map_or_else(|| "n/a".to_owned(), |v| format!("{v:.1} dB"));

    let mut out = String::new();
    if !no_joke {
        let _ = writeln!(
            out,
            "FORENSIC ACOUSTIC DOSSIER -- \"An elementary blowdown, my dear WATSON.\""
        );
        let _ = writeln!(
            out,
            "The Clues: Duration {:.3} s, fundamental f0 {}, centroid {}, HNR {}, {} crackle impulse(s).",
            rep.features.duration_s, f0_str, cent_str, hnr_str, rep.features.crackle_count
        );
        let _ = writeln!(
            out,
            "The Deduction: Valve pitch points to k-scale {:.2}x (90% CI [{:.2}, {:.2}]), blowdown tail suggests P0-Pb {:.0} Pa (90% CI [{:.0}, {:.0}]) and Cd*A {:.2e} m^2 (model preference: {}).",
            rep.stiffness_scale.p50,
            rep.stiffness_scale.p05,
            rep.stiffness_scale.p95,
            rep.overpressure_pa.p50,
            rep.overpressure_pa.p05,
            rep.overpressure_pa.p95,
            rep.conductance_cd_a_m2.p50,
            rep.model_comparison.preferred_model
        );
        let _ = writeln!(
            out,
            "Open Questions: Sound alone leaves Cd*A, k/mu, gain/r, and gas*T confounded."
        );
    } else {
        let _ = writeln!(out, "FORENSIC AUDIO INFERENCE REPORT (--no-joke)");
    }
    let _ = writeln!(out, "wav_sha256: {wav_sha256}");
    let _ = writeln!(out, "physics_sha256: {physics_sha256}");
    let _ = writeln!(
        out,
        "f0_median: {f0_str} (IQR {:.2} Hz, voicing {:.2})",
        rep.features.f0_iqr_hz, rep.features.mean_voicing_confidence
    );
    let _ = writeln!(
        out,
        "overpressure_pa_ci90: [{:.2}, {:.2}, {:.2}]",
        rep.overpressure_pa.p05, rep.overpressure_pa.p50, rep.overpressure_pa.p95
    );
    let _ = writeln!(
        out,
        "conductance_cd_a_m2_ci90: [{:.4e}, {:.4e}, {:.4e}]",
        rep.conductance_cd_a_m2.p05, rep.conductance_cd_a_m2.p50, rep.conductance_cd_a_m2.p95
    );
    let _ = writeln!(
        out,
        "dry_vs_wet: preferred={}, log_bf={:.3}, ppc_passed={}, ppc_residual={:.3}",
        rep.model_comparison.preferred_model,
        rep.model_comparison.log_bayes_factor_wet_vs_dry,
        rep.posterior_predictive.passed,
        rep.posterior_predictive.normalized_feature_residual
    );
    out
}

fn render_screen_reader(
    rep: &ForensicInferenceReport,
    wav_sha256: &str,
    physics_sha256: &str,
) -> String {
    let f0_str = rep
        .features
        .median_f0_hz
        .map_or_else(|| "unvoiced".to_owned(), |v| format!("{v:.2} hertz"));
    format!(
        "Forensic audio report. Active duration {:.3} seconds. Median fundamental frequency {}. Estimated overpressure median {:.1} pascals, 90 percent interval {:.1} to {:.1} pascals. Conductance median {:.3e} square meters. Dry versus wet model comparison prefers {}. Posterior predictive check {}. Unidentified pairs: Cd times A, k over mu, gain over distance, gas mixture versus temperature. Input SHA256 {}. Physics SHA256 {}.\n",
        rep.features.duration_s,
        f0_str,
        rep.overpressure_pa.p50,
        rep.overpressure_pa.p05,
        rep.overpressure_pa.p95,
        rep.conductance_cd_a_m2.p50,
        rep.model_comparison.preferred_model,
        if rep.posterior_predictive.passed {
            "passed"
        } else {
            "failed"
        },
        wav_sha256,
        physics_sha256
    )
}

fn render_contour_csv(rep: &ForensicInferenceReport) -> String {
    let mut csv =
        String::from("time_s,f0_hz,voicing_confidence,secondary_f0_hz,subharmonic_ratio\n");
    for pt in &rep.features.f0_contour {
        let _ = writeln!(
            csv,
            "{:.6},{:.4},{:.6},{:.4},{:.6}",
            pt.time_s, pt.f0_hz, pt.voicing_confidence, pt.secondary_f0_hz, pt.subharmonic_ratio
        );
    }
    csv
}

/// Decode a bounded 16-bit mono WAV byte slice and execute complete Forensic Audio Lab inference.
pub fn analyze_forensic_wav_bytes(
    wav_bytes: &[u8],
    cfg: &ForensicServiceConfig,
) -> Result<ForensicCaseOutput, String> {
    if wav_bytes.len() > MAX_FORENSIC_WAV_BYTES {
        return Err(format!(
            "WAV payload exceeds MAX_FORENSIC_WAV_BYTES ({MAX_FORENSIC_WAV_BYTES} bytes)"
        ));
    }
    let (sr, samples) = decode_wav_pcm16(wav_bytes)?;
    let wav_sha256 = sha256_hex(wav_bytes);
    let inf_cfg = ForensicInferenceConfig {
        seed: cfg.seed,
        candidate_count: cfg.candidate_count,
        ..Default::default()
    };
    let rep = infer_puff_from_audio(&samples, sr, &inf_cfg)?;
    let phys_val = physics_payload(&wav_sha256, &rep);
    let canon = to_canonical_json(&phys_val).map_err(|_| "canonical json failed".to_owned())?;
    let physics_sha256 = sha256_hex(canon.as_bytes());

    let prose = if cfg.no_joke {
        None
    } else {
        Some(format!(
            "Holmes dossier: {:.3} s puff, {} crackles, prefers {} valve model; gain/r and Cd*A remain unidentifiable.",
            rep.features.duration_s,
            rep.features.crackle_count,
            rep.model_comparison.preferred_model
        ))
    };

    let mut json_doc = phys_val;
    if let Value::Object(ref mut map) = json_doc {
        map.insert(
            "physics_sha256".to_owned(),
            Value::String(physics_sha256.clone()),
        );
        map.insert("no_joke".to_owned(), Value::Bool(cfg.no_joke));
        map.insert(
            "case_file_prose".to_owned(),
            prose.map_or(Value::Null, Value::String),
        );
    }
    let json_string = json_doc.to_string();
    let rendered = match cfg.format {
        ForensicFormat::Json => format!("{json_string}\n"),
        ForensicFormat::Text => render_text(&rep, cfg.no_joke, &wav_sha256, &physics_sha256),
        ForensicFormat::ScreenReader => render_screen_reader(&rep, &wav_sha256, &physics_sha256),
    };
    let csv = render_contour_csv(&rep);
    Ok(ForensicCaseOutput {
        json_string,
        rendered,
        csv,
        physics_sha256,
        wav_sha256,
    })
}
