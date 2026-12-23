//! Forensic Audio Lab (#109): estimate puff source parameters from a recording
//! with explicit identifiability diagnostics, posterior credible intervals,
//! dry-vs-wet model comparison, and posterior predictive verification.
//!
//! #![forbid(unsafe_code)], zero external crates.

use std::f64::consts::PI;

use crate::acoustics::{
    AudioRenderMode, CoupledSynthesisOptions, SourceMorphology, synthesize_coupled_traced,
};
use crate::prng::{Philox4x32, Seed256};
use crate::spectrum::{SpectrumAnalysis, analyze_spectrum};
use crate::wet_interface::WetFilmParams;

/// Single voiced/unvoiced frame of the YIN fundamental-frequency contour.
#[derive(Clone, Debug, PartialEq)]
pub struct F0ContourPoint {
    /// Frame center time (s).
    pub time_s: f64,
    /// Estimated fundamental frequency `f0` (Hz), `0.0` if unvoiced.
    pub f0_hz: f64,
    /// Voicing / periodicity confidence in `[0, 1]`.
    pub voicing_confidence: f64,
    /// Secondary pitch candidate (Hz) guarding octave/subharmonic confusion.
    pub secondary_f0_hz: f64,
    /// Subharmonic strength proxy (`1 - d'(2*tau)`) relative to primary peak.
    pub subharmonic_ratio: f64,
}

/// Complete forensic feature vector extracted from a PCM recording.
#[derive(Clone, Debug, PartialEq)]
pub struct ForensicFeatures {
    /// Sample rate (Hz).
    pub sample_rate_hz: u32,
    /// Active event onset time (s).
    pub onset_s: f64,
    /// Active event duration above `-24 dB` envelope threshold (s).
    pub duration_s: f64,
    /// Estimated exponential envelope decay time constant `tau` (s).
    pub decay_tau_s: f64,
    /// Parseval-verified whole-signal spectral analysis summary.
    pub spectrum: SpectrumAnalysis,
    /// Frame-wise YIN `f0(t)` contour.
    pub f0_contour: Vec<F0ContourPoint>,
    /// Median voiced `f0` across frames with confidence >= 0.45 (Hz).
    pub median_f0_hz: Option<f64>,
    /// Interquartile spread of voiced `f0` (Hz).
    pub f0_iqr_hz: f64,
    /// Mean voicing confidence across contour frames.
    pub mean_voicing_confidence: f64,
    /// Harmonic partial amplitudes `[H2/H1, H3/H1, H4/H1, H5/H1]` relative to fundamental.
    pub harmonic_ratios_re_f0: [f64; 4],
    /// Count of broadband high-frequency impulsive crackle candidates (> 2 ms refractory).
    pub crackle_count: usize,
    /// Crackle impulse rate across active event duration (1/s).
    pub crackle_rate_hz: f64,
    /// High-pass to total RMS energy ratio (dimensionless).
    pub hf_impulse_ratio: f64,
}

/// Credible summary statistics `[p05, p50, p95]` for an inferred parameter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CredibleInterval {
    /// 5th posterior quantile.
    pub p05: f64,
    /// 50th posterior quantile (median).
    pub p50: f64,
    /// 95th posterior quantile.
    pub p95: f64,
}

/// Declared uniform/log-uniform prior ranges and budget for forensic inference.
#[derive(Clone, Debug, PartialEq)]
pub struct ForensicInferenceConfig {
    /// Minimum/maximum overpressure prior `[min_pa, max_pa]`.
    pub overpressure_prior_pa: [f64; 2],
    /// Minimum/maximum aperture area prior `[min_m2, max_m2]` (with fixed nominal `Cd = 0.8`).
    pub aperture_area_prior_m2: [f64; 2],
    /// Minimum/maximum valve stiffness multiplier prior relative to `ref:rp1:v1` (`72 N/m`).
    pub stiffness_scale_prior: [f64; 2],
    /// Number of deterministic ABC candidates (`8..=96`, default `24`).
    pub candidate_count: usize,
    /// Internal synthesis sample rate (`12_000..=48_000`, default `16_000` Hz for speed).
    pub synth_sample_rate_hz: u32,
    /// Deterministic Philox PRNG seed.
    pub seed: u64,
}

impl Default for ForensicInferenceConfig {
    fn default() -> Self {
        Self {
            overpressure_prior_pa: [400.0, 5_000.0],
            aperture_area_prior_m2: [0.4e-6, 4.0e-6],
            stiffness_scale_prior: [0.35, 2.8],
            candidate_count: 24,
            synth_sample_rate_hz: 16_000,
            seed: 2_026_109,
        }
    }
}

/// Explicit posterior predictive resynthesis verification metrics.
#[derive(Clone, Debug, PartialEq)]
pub struct PosteriorPredictiveCheck {
    /// Resynthesized median fundamental frequency (Hz).
    pub resynthesized_f0_hz: Option<f64>,
    /// Resynthesized spectral centroid (Hz).
    pub resynthesized_centroid_hz: Option<f64>,
    /// Resynthesized event duration (s).
    pub resynthesized_duration_s: f64,
    /// Standardized feature distance between observed recording and posterior median resynthesis.
    pub normalized_feature_residual: f64,
    /// True if residual lies inside calibrated tolerance (`<= 3.0`).
    pub passed: bool,
}

/// Named structurally or practically unidentifiable parameter group.
#[derive(Clone, Debug, PartialEq)]
pub struct UnidentifiedDirection {
    /// Symbol / group name (e.g., `"Cd * A"`).
    pub direction: &'static str,
    /// Physical reason why recording summaries alone cannot pin individual factors.
    pub reason: &'static str,
}

/// Dry vs wet forward-model comparison summary.
#[derive(Clone, Debug, PartialEq)]
pub struct DryWetModelComparison {
    /// Best summary-feature distance achieved under dry forward model.
    pub best_dry_distance: f64,
    /// Best summary-feature distance achieved under wet mucosal forward model.
    pub best_wet_distance: f64,
    /// Approximate log posterior evidence ratio `ln P(wet) - ln P(dry)`.
    pub log_bayes_factor_wet_vs_dry: f64,
    /// Preferred regime (`"dry"`, `"wet"`, or `"inconclusive"`).
    pub preferred_model: &'static str,
}

/// Complete forensic inference & Sherlock-ready case report.
#[derive(Clone, Debug, PartialEq)]
pub struct ForensicInferenceReport {
    /// Extracted acoustic features of the evidence recording.
    pub features: ForensicFeatures,
    /// Declared inference priors & deterministic seed.
    pub config: ForensicInferenceConfig,
    /// Posterior estimate of upstream overpressure `P0 - Pb` (Pa).
    pub overpressure_pa: CredibleInterval,
    /// Posterior estimate of effective conductance `Cd * A` (`m^2`).
    pub conductance_cd_a_m2: CredibleInterval,
    /// Posterior estimate of normalized valve stiffness scale relative to `ref:rp1:v1`.
    pub stiffness_scale: CredibleInterval,
    /// Effective valve fundamental frequency at posterior median (Hz).
    pub posterior_f0_hz: f64,
    /// Dry vs wet forward-model comparison.
    pub model_comparison: DryWetModelComparison,
    /// Posterior predictive verification from resynthesizing at the posterior median.
    pub posterior_predictive: PosteriorPredictiveCheck,
    /// Explicitly declared unidentified or confounded parameter combinations.
    pub unidentified_directions: Vec<UnidentifiedDirection>,
    /// Explicit forward-model mismatch / uncalibrated-gain nonclaim.
    pub model_mismatch_note: &'static str,
}

/// Extract frame-wise YIN `f0(t)`, harmonic partial ratios, envelope timings,
/// Parseval-verified spectral summaries, and HF impulsive crackle metrics.
pub fn extract_forensic_features(
    samples: &[f64],
    sample_rate_hz: u32,
) -> Result<ForensicFeatures, String> {
    if samples.is_empty() {
        return Err("forensic audio buffer is empty".to_owned());
    }
    if !(8_000..=192_000).contains(&sample_rate_hz) {
        return Err("sample_rate_hz must lie in 8000..=192000".to_owned());
    }
    if samples.len() > 16 * 1024 * 1024 {
        return Err("forensic sample buffer exceeds 16M-sample cap".to_owned());
    }
    if samples.iter().any(|v| !v.is_finite()) {
        return Err("forensic audio buffer contains non-finite samples".to_owned());
    }

    let spectrum = analyze_spectrum(samples, sample_rate_hz)?;

    // Envelope onset, active duration, and decay tau on ~10 ms RMS blocks.
    let hop_env =
        ((sample_rate_hz as f64 * 0.010).round() as usize).clamp(32, samples.len().max(32));
    let mut block_rms = Vec::with_capacity(samples.len().div_ceil(hop_env));
    for chunk in samples.chunks(hop_env) {
        let sum_sq: f64 = chunk.iter().map(|x| x * x).sum();
        block_rms.push((sum_sq / chunk.len() as f64).sqrt());
    }
    let peak_idx = block_rms
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let peak_rms = block_rms.get(peak_idx).copied().unwrap_or(0.0);
    let thresh = peak_rms * 10.0_f64.powf(-24.0 / 20.0);

    let (onset_s, duration_s, decay_tau_s) = if peak_rms <= 1e-12 {
        (0.0, 0.0, 0.0)
    } else {
        let onset_b = block_rms.iter().position(|&r| r >= thresh).unwrap_or(0);
        let end_b = block_rms
            .iter()
            .rposition(|&r| r >= thresh)
            .unwrap_or(onset_b);
        let dt_b = hop_env as f64 / sample_rate_hz as f64;
        let onset = onset_b as f64 * dt_b;
        let dur = ((end_b - onset_b + 1) as f64 * dt_b).max(dt_b);
        // Log-envelope slope from peak block to last active block (capped within [0.005, 5.0]).
        let tau = if end_b > peak_idx && block_rms[end_b] > 1e-12 {
            let dt_decay = (end_b - peak_idx) as f64 * dt_b;
            let ln_drop = (peak_rms / block_rms[end_b]).ln().max(0.25);
            (dt_decay / ln_drop).clamp(0.005, 5.0)
        } else {
            (dur * 0.5).clamp(0.005, 5.0)
        };
        (onset, dur, tau)
    };

    // Bounded YIN f0 contour (40..=800 Hz across active signal).
    let f0_contour = extract_yin_contour(samples, sample_rate_hz, onset_s, duration_s);
    let mut voiced_f0s: Vec<f64> = f0_contour
        .iter()
        .filter(|p| p.voicing_confidence >= 0.45 && p.f0_hz > 0.0)
        .map(|p| p.f0_hz)
        .collect();
    let total_conf: f64 = f0_contour.iter().map(|p| p.voicing_confidence).sum();
    let mean_voicing_confidence = if f0_contour.is_empty() {
        0.0
    } else {
        total_conf / f0_contour.len() as f64
    };
    let (median_f0_hz, f0_iqr_hz) = if voiced_f0s.is_empty() {
        (
            spectrum
                .interpolated_peak_hz
                .filter(|&f| (40.0..=800.0).contains(&f)),
            0.0,
        )
    } else {
        voiced_f0s.sort_by(f64::total_cmp);
        let m = percentile_sorted(&voiced_f0s, 0.5);
        let q25 = percentile_sorted(&voiced_f0s, 0.25);
        let q75 = percentile_sorted(&voiced_f0s, 0.75);
        (Some(m), (q75 - q25).max(0.0))
    };

    let harmonic_ratios_re_f0 = if let Some(f0) = median_f0_hz {
        compute_harmonic_ratios(samples, sample_rate_hz, f0)
    } else {
        [0.0; 4]
    };

    let (crackle_count, hf_impulse_ratio) = detect_crackle_candidates(samples, sample_rate_hz);
    let crackle_rate_hz = if duration_s > 0.01 {
        crackle_count as f64 / duration_s
    } else {
        0.0
    };

    Ok(ForensicFeatures {
        sample_rate_hz,
        onset_s,
        duration_s,
        decay_tau_s,
        spectrum,
        f0_contour,
        median_f0_hz,
        f0_iqr_hz,
        mean_voicing_confidence,
        harmonic_ratios_re_f0,
        crackle_count,
        crackle_rate_hz,
        hf_impulse_ratio,
    })
}

fn extract_yin_contour(
    samples: &[f64],
    sr: u32,
    onset_s: f64,
    duration_s: f64,
) -> Vec<F0ContourPoint> {
    let min_win = ((sr as f64 * 0.036).round() as usize).max(256);
    if samples.len() < min_win {
        return Vec::new();
    }
    let start_sample = ((onset_s * sr as f64).floor() as usize).min(samples.len() - min_win);
    let active_len = ((duration_s * sr as f64).ceil() as usize)
        .max(min_win)
        .min(samples.len() - start_sample);
    let n_frames = (active_len / (sr as usize / 80).max(128)).clamp(1, 32);
    let span = (active_len - min_win).max(1);
    let step = if n_frames > 1 {
        (span / (n_frames - 1)).max(1)
    } else {
        1
    };

    let tau_min = (sr as usize / 800).max(6);
    let tau_max = (sr as usize / 45).min(min_win / 2 - 2);
    if tau_max <= tau_min + 2 {
        return Vec::new();
    }
    let w_int = min_win - tau_max;
    let mut contour = Vec::with_capacity(n_frames);
    let mut diff = vec![0.0_f64; tau_max + 2];
    let mut cmnd = vec![1.0_f64; tau_max + 2];

    for frame_idx in 0..n_frames {
        let off = start_sample + (frame_idx * step).min(samples.len() - min_win);
        let seg = &samples[off..off + min_win];
        let e_seg: f64 = seg.iter().map(|v| v * v).sum();
        let center_t = (off as f64 + 0.5 * min_win as f64) / sr as f64;
        if e_seg <= 1e-12 {
            contour.push(F0ContourPoint {
                time_s: center_t,
                f0_hz: 0.0,
                voicing_confidence: 0.0,
                secondary_f0_hz: 0.0,
                subharmonic_ratio: 0.0,
            });
            continue;
        }

        diff.fill(0.0);
        for tau in 1..=tau_max {
            let mut sum = 0.0_f64;
            for j in 0..w_int {
                let d = seg[j] - seg[j + tau];
                sum += d * d;
            }
            diff[tau] = sum;
        }
        let mut running = 0.0_f64;
        cmnd[0] = 1.0;
        for tau in 1..=tau_max {
            running += diff[tau];
            cmnd[tau] = if running > 1e-24 {
                diff[tau] * (tau as f64) / running
            } else {
                1.0
            };
        }

        // First local dip below YIN threshold 0.20, else global minimum in [tau_min..=tau_max].
        let mut best_tau = tau_min;
        let mut best_val = f64::INFINITY;
        let mut found_threshold = false;
        let mut tau = tau_min;
        while tau <= tau_max {
            if cmnd[tau] < 0.20 {
                while tau < tau_max && cmnd[tau + 1] < cmnd[tau] {
                    tau += 1;
                }
                best_tau = tau;
                best_val = cmnd[tau];
                found_threshold = true;
                break;
            }
            if cmnd[tau] < best_val {
                best_val = cmnd[tau];
                best_tau = tau;
            }
            tau += 1;
        }
        let _ = found_threshold;

        // Parabolic lag interpolation around best_tau.
        let refined_tau = if best_tau > tau_min && best_tau < tau_max {
            let s0 = cmnd[best_tau - 1];
            let s1 = cmnd[best_tau];
            let s2 = cmnd[best_tau + 1];
            let denom = 2.0 * (2.0 * s1 - s2 - s0);
            if denom.abs() > 1e-12 {
                best_tau as f64 + ((s0 - s2) / denom).clamp(-0.5, 0.5)
            } else {
                best_tau as f64
            }
        } else {
            best_tau as f64
        };

        // Secondary distinct dip & subharmonic proxy.
        let mut sec_tau = 0usize;
        let mut sec_val = f64::INFINITY;
        for (t, &val) in cmnd.iter().enumerate().take(tau_max + 1).skip(tau_min) {
            if (t as f64 - best_tau as f64).abs() > 0.25 * (best_tau as f64) && val < sec_val {
                sec_val = val;
                sec_tau = t;
            }
        }
        let sub_tau = (best_tau * 2).min(tau_max);
        let sub_ratio = (1.0 - cmnd[sub_tau]).clamp(0.0, 1.0);
        let conf = (1.0 - best_val).clamp(0.0, 1.0);
        contour.push(F0ContourPoint {
            time_s: center_t,
            f0_hz: if conf >= 0.25 {
                sr as f64 / refined_tau
            } else {
                0.0
            },
            voicing_confidence: conf,
            secondary_f0_hz: if sec_tau > 0 {
                sr as f64 / sec_tau as f64
            } else {
                0.0
            },
            subharmonic_ratio: sub_ratio,
        });
    }
    contour
}

fn goertzel_power(samples: &[f64], sr: u32, freq_hz: f64) -> f64 {
    if freq_hz <= 0.0 || freq_hz >= 0.49 * sr as f64 || samples.is_empty() {
        return 0.0;
    }
    let n = samples.len().min(32_768);
    let omega = 2.0 * PI * freq_hz / sr as f64;
    let coeff = 2.0 * omega.cos();
    let mut s1 = 0.0_f64;
    let mut s2 = 0.0_f64;
    for &x in &samples[..n] {
        let s0 = x + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2).max(0.0) / ((n as f64) * (n as f64))
}

fn compute_harmonic_ratios(samples: &[f64], sr: u32, f0_hz: f64) -> [f64; 4] {
    let p1 = goertzel_power(samples, sr, f0_hz).max(1e-24);
    let mut out = [0.0_f64; 4];
    for (idx, k) in (2..=5).enumerate() {
        let pk = goertzel_power(samples, sr, f0_hz * k as f64);
        out[idx] = (pk / p1).sqrt().min(10.0);
    }
    out
}

fn detect_crackle_candidates(samples: &[f64], sr: u32) -> (usize, f64) {
    if samples.len() < 8 {
        return (0, 0.0);
    }
    let total_e: f64 = samples.iter().map(|v| v * v).sum();
    if total_e <= 1e-18 {
        return (0, 0.0);
    }
    let total_rms = (total_e / samples.len() as f64).sqrt();
    let mut hp_sq = 0.0_f64;
    for i in 1..(samples.len() - 1) {
        let hp = samples[i] - 0.5 * (samples[i - 1] + samples[i + 1]);
        hp_sq += hp * hp;
    }
    let hp_rms = (hp_sq / (samples.len() - 2) as f64).sqrt();
    let hf_ratio = (hp_rms / total_rms.max(1e-12)).clamp(0.0, 4.0);
    let spike_thresh = (4.5 * hp_rms).max(1e-6);
    let refractory = ((sr as f64 * 0.002).round() as usize).max(4);
    let mut count = 0usize;
    let mut last_spike = 0usize;
    for i in 1..(samples.len() - 1) {
        let hp = (samples[i] - 0.5 * (samples[i - 1] + samples[i + 1])).abs();
        if hp > spike_thresh && (count == 0 || i >= last_spike + refractory) {
            count += 1;
            last_spike = i;
        }
    }
    (count, hf_ratio)
}

fn percentile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = (lo + 1).min(sorted.len() - 1);
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn weighted_quantile(pairs: &[(f64, f64)], q: f64) -> f64 {
    if pairs.is_empty() {
        return 0.0;
    }
    let mut items = pairs.to_vec();
    items.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total_w: f64 = items.iter().map(|x| x.1).sum();
    if total_w <= 0.0 {
        return items[items.len() / 2].0;
    }
    let target = q.clamp(0.0, 1.0) * total_w;
    let mut acc = 0.0;
    for &(val, w) in &items {
        acc += w;
        if acc >= target {
            return val;
        }
    }
    items.last().unwrap().0
}

fn feature_distance(obs: &ForensicFeatures, sim: &ForensicFeatures) -> f64 {
    let f0_obs = obs
        .median_f0_hz
        .or(obs.spectrum.interpolated_peak_hz)
        .unwrap_or(130.0)
        .max(20.0);
    let f0_sim = sim
        .median_f0_hz
        .or(sim.spectrum.interpolated_peak_hz)
        .unwrap_or(130.0)
        .max(20.0);
    let d_f0 = (f0_obs / f0_sim).ln().abs() / 0.25;

    let c_obs = obs.spectrum.centroid_hz.unwrap_or(f0_obs).max(20.0);
    let c_sim = sim.spectrum.centroid_hz.unwrap_or(f0_sim).max(20.0);
    let d_cent = (c_obs / c_sim).ln().abs() / 0.35;

    let d_dur = (obs.duration_s.max(0.03) / sim.duration_s.max(0.03))
        .ln()
        .abs()
        / 0.45;
    let hnr_obs = obs.spectrum.harmonic_to_noise_db.unwrap_or(0.0);
    let hnr_sim = sim.spectrum.harmonic_to_noise_db.unwrap_or(0.0);
    let d_hnr = (hnr_obs - hnr_sim).abs() / 12.0;

    let d_crk = ((obs.crackle_rate_hz + 1.0) / (sim.crackle_rate_hz + 1.0))
        .ln()
        .abs()
        / 1.2;
    let d_hf = (obs.hf_impulse_ratio - sim.hf_impulse_ratio).abs() / 0.15;

    (d_f0 * d_f0
        + 0.7 * d_cent * d_cent
        + 0.8 * d_dur * d_dur
        + 0.3 * d_hnr * d_hnr
        + 0.4 * d_crk * d_crk
        + 0.3 * d_hf * d_hf)
        .sqrt()
}

/// Infer source morphology posterior intervals, dry-vs-wet model evidence,
/// unidentified directions, and posterior predictive verification from an audio recording.
pub fn infer_puff_from_audio(
    samples: &[f64],
    sample_rate_hz: u32,
    cfg: &ForensicInferenceConfig,
) -> Result<ForensicInferenceReport, String> {
    if !(8..=96).contains(&cfg.candidate_count) {
        return Err("candidate_count must lie in 8..=96".to_owned());
    }
    if !(12_000..=48_000).contains(&cfg.synth_sample_rate_hz) {
        return Err("synth_sample_rate_hz must lie in 12000..=48000".to_owned());
    }
    let obs = extract_forensic_features(samples, sample_rate_hz)?;
    if obs.spectrum.rms_dbfs <= -120.0 {
        return Err("cannot infer puff parameters from silence".to_owned());
    }

    let rng = Philox4x32::from_seed_and_tag(Seed256::from_u64(cfg.seed), "fart.forensic.infer/v1");
    let [p_lo, p_hi] = cfg.overpressure_prior_pa;
    let [a_lo, a_hi] = cfg.aperture_area_prior_m2;
    let [k_lo, k_hi] = cfg.stiffness_scale_prior;
    if !(p_lo.is_finite()
        && p_hi.is_finite()
        && a_lo.is_finite()
        && a_hi.is_finite()
        && k_lo.is_finite()
        && k_hi.is_finite()
        && p_lo > 0.0
        && p_hi > p_lo
        && a_lo > 0.0
        && a_hi > a_lo
        && k_lo > 0.0
        && k_hi > k_lo)
    {
        return Err("invalid forensic prior intervals".to_owned());
    }

    let base = SourceMorphology::reference_pfft();
    struct EvalCand {
        overpressure_pa: f64,
        aperture_m2: f64,
        stiffness_scale: f64,
        wet: bool,
        dist: f64,
    }
    let mut cands = Vec::with_capacity(cfg.candidate_count);
    let mut ctr = 0_u64;
    let mut next_u = || -> f64 {
        let u = rng.unit_f64(ctr);
        ctr += 1;
        u
    };

    for idx in 0..cfg.candidate_count {
        let wet = idx % 2 == 1;
        let (over_p, area_m2, k_scale) = if idx < 2 {
            // Always include nominal reference dry/wet anchor inside prior!
            (
                base.overpressure_pa.clamp(p_lo, p_hi),
                base.aperture_area_m2.clamp(a_lo, a_hi),
                1.0_f64.clamp(k_lo, k_hi),
            )
        } else {
            let over_p = p_lo * (p_hi / p_lo).powf(next_u());
            let area_m2 = a_lo * (a_hi / a_lo).powf(next_u());
            let k_scale = k_lo * (k_hi / k_lo).powf(next_u());
            (over_p, area_m2, k_scale)
        };

        let morph = SourceMorphology {
            overpressure_pa: over_p,
            aperture_area_m2: area_m2,
            stiffness_k1_n_m: base.stiffness_k1_n_m * k_scale,
            stiffness_k2_n_m: base.stiffness_k2_n_m * k_scale,
            coupling_stiffness_n_m: base.coupling_stiffness_n_m * k_scale,
            ..base.clone()
        };
        let opts = CoupledSynthesisOptions {
            wet_film: if wet {
                WetFilmParams::mucosal_teaching_default(0.005, 0.001)
            } else {
                WetFilmParams::dry()
            },
            ..Default::default()
        };
        if let Ok(bundle) = synthesize_coupled_traced(
            &morph,
            AudioRenderMode::PhysicalAcoustics,
            cfg.synth_sample_rate_hz,
            &opts,
            |_, _, _| {},
        ) && let Ok(sim_feat) =
            extract_forensic_features(&bundle.samples, cfg.synth_sample_rate_hz)
        {
            let dist = feature_distance(&obs, &sim_feat);
            cands.push(EvalCand {
                overpressure_pa: over_p,
                aperture_m2: area_m2,
                stiffness_scale: k_scale,
                wet,
                dist,
            });
        }
    }

    if cands.is_empty() {
        return Err("no valid forward simulations completed inside priors".to_owned());
    }

    let min_dist = cands.iter().map(|c| c.dist).fold(f64::INFINITY, f64::min);
    let weights: Vec<f64> = cands
        .iter()
        .map(|c| (-0.5 * ((c.dist - min_dist) / 0.35).powi(2)).exp())
        .collect();

    let p_pairs: Vec<(f64, f64)> = cands
        .iter()
        .zip(&weights)
        .map(|(c, &w)| (c.overpressure_pa, w))
        .collect();
    let cd_a_pairs: Vec<(f64, f64)> = cands
        .iter()
        .zip(&weights)
        .map(|(c, &w)| (c.aperture_m2 * base.discharge_coefficient, w))
        .collect();
    let k_pairs: Vec<(f64, f64)> = cands
        .iter()
        .zip(&weights)
        .map(|(c, &w)| (c.stiffness_scale, w))
        .collect();

    let over_ci = CredibleInterval {
        p05: weighted_quantile(&p_pairs, 0.05),
        p50: weighted_quantile(&p_pairs, 0.50),
        p95: weighted_quantile(&p_pairs, 0.95),
    };
    let cd_a_ci = CredibleInterval {
        p05: weighted_quantile(&cd_a_pairs, 0.05),
        p50: weighted_quantile(&cd_a_pairs, 0.50),
        p95: weighted_quantile(&cd_a_pairs, 0.95),
    };
    let k_ci = CredibleInterval {
        p05: weighted_quantile(&k_pairs, 0.05),
        p50: weighted_quantile(&k_pairs, 0.50),
        p95: weighted_quantile(&k_pairs, 0.95),
    };

    let best_dry = cands
        .iter()
        .filter(|c| !c.wet)
        .map(|c| c.dist)
        .fold(f64::INFINITY, f64::min);
    let best_wet = cands
        .iter()
        .filter(|c| c.wet)
        .map(|c| c.dist)
        .fold(f64::INFINITY, f64::min);
    let dry_w: f64 = cands
        .iter()
        .zip(&weights)
        .filter(|(c, _)| !c.wet)
        .map(|(_, &w)| w)
        .sum();
    let wet_w: f64 = cands
        .iter()
        .zip(&weights)
        .filter(|(c, _)| c.wet)
        .map(|(_, &w)| w)
        .sum();
    let log_bf = ((wet_w + 1e-12) / (dry_w + 1e-12)).ln();
    let preferred_model = if log_bf > 0.35 {
        "wet"
    } else if log_bf < -0.35 {
        "dry"
    } else {
        "inconclusive"
    };

    // Posterior predictive check at posterior median.
    let post_area = (cd_a_ci.p50 / base.discharge_coefficient).clamp(a_lo, a_hi);
    let post_morph = SourceMorphology {
        overpressure_pa: over_ci.p50.clamp(p_lo, p_hi),
        aperture_area_m2: post_area,
        stiffness_k1_n_m: base.stiffness_k1_n_m * k_ci.p50,
        stiffness_k2_n_m: base.stiffness_k2_n_m * k_ci.p50,
        coupling_stiffness_n_m: base.coupling_stiffness_n_m * k_ci.p50,
        ..base.clone()
    };
    let post_opts = CoupledSynthesisOptions {
        wet_film: if preferred_model == "wet" {
            WetFilmParams::mucosal_teaching_default(0.005, 0.001)
        } else {
            WetFilmParams::dry()
        },
        ..Default::default()
    };
    let ppc_bundle = synthesize_coupled_traced(
        &post_morph,
        AudioRenderMode::PhysicalAcoustics,
        cfg.synth_sample_rate_hz,
        &post_opts,
        |_, _, _| {},
    )?;
    let ppc_feat = extract_forensic_features(&ppc_bundle.samples, cfg.synth_sample_rate_hz)?;
    let ppc_dist = feature_distance(&obs, &ppc_feat);

    let unidentified = vec![
        UnidentifiedDirection {
            direction: "Cd * A",
            reason: "Discharge coefficient Cd and geometric aperture area A are collinear in mass-flux conductance Cd*A from acoustic duration alone.",
        },
        UnidentifiedDirection {
            direction: "k / mu",
            reason: "Structural stiffness k and effective lobe mass mu trade off in oscillator pitch sqrt(k/mu) without separate calibration.",
        },
        UnidentifiedDirection {
            direction: "gain / r",
            reason: "Unknown recording gain g and source-observer distance r trade off monotonically; absolute source pressure cannot be pinned from uncalibrated amplitude.",
        },
        UnidentifiedDirection {
            direction: "gas_mixture vs T",
            reason: "Gas molar mass M, adiabatic index gamma, and temperature T co-vary in acoustic speed without external species data.",
        },
    ];

    Ok(ForensicInferenceReport {
        features: obs,
        config: cfg.clone(),
        overpressure_pa: over_ci,
        conductance_cd_a_m2: cd_a_ci,
        stiffness_scale: k_ci,
        posterior_f0_hz: ppc_bundle.modes.lower_damped_hz,
        model_comparison: DryWetModelComparison {
            best_dry_distance: best_dry,
            best_wet_distance: best_wet,
            log_bayes_factor_wet_vs_dry: log_bf,
            preferred_model,
        },
        posterior_predictive: PosteriorPredictiveCheck {
            resynthesized_f0_hz: ppc_feat.median_f0_hz,
            resynthesized_centroid_hz: ppc_feat.spectrum.centroid_hz,
            resynthesized_duration_s: ppc_feat.duration_s,
            normalized_feature_residual: ppc_dist,
            passed: ppc_dist <= 3.0,
        },
        unidentified_directions: unidentified,
        model_mismatch_note: "Posterior inference is conditional on valve.two-mass-fsi/v1 + compact monopole radiation with uncalibrated recording gain g.",
    })
}
