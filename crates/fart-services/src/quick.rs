//! Interactive `fart quick` service over `ref:rp1:v1` with neutral source
//! morphology, transparent comic presets, read-only `HumorCue` isolation,
//! independent physics diagnostics, procedural physical/diagnostic audio, and
//! atomic no-clobber WAV publication.

use std::path::Path;

pub use fart_core::acoustics::{AcousticPreset, AudioRenderMode, DEFAULT_SAMPLE_RATE_HZ};
use fart_core::acoustics::{
    AeroacousticDecomposition, CoupledModalDiagnostics, CoupledSynthesisOptions,
    InterfaceOscillatorSummary, MechanicalEnergyLedger, PresetPatch, ReducedExteriorPlume,
    SafeListeningReceipt, SourceMorphology, synthesize_coupled_traced,
};
use fart_core::blowdown::{simulate_accurate, simulate_legacy};
use fart_core::diagnostics::{
    FlowRegimeReport, IndependentPhysicsAudit, LegacyClockDiagnostic, PhysicalMilestones,
    compute_flow_regime, compute_physical_milestones, predict_legacy_clock_error,
    run_independent_physics_audit,
};
use fart_core::mixture::{
    FlatusMixtureSpec, check_expansion_condensation, evaluate_flatus_mixture,
};
use fart_core::room_acoustics::{
    RoomRenderReport, apply_doppler_flyby, apply_room_acoustics, binaural_pan_stereo,
    encode_wav_pcm16_stereo_with_mode, find_room_preset,
};
use fart_core::valve_fsi::{FletcherClass, StarlingTubeLaw};
use fart_core::wet_interface::{
    WetFilmParams, compute_wet_film_groups, evaluate_entrainment_breakup,
};
use fart_domain::blowdown::AccuracyOptions;
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

/// Schema identifier for `fart quick` JSON reports.
pub const QUICK_REPORT_SCHEMA: &str = "fart.quick-pfft/v1";

/// Read-only comic presentation cue derived purely from completed physics.
/// Never mutates simulation inputs, outputs, or audio samples.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumorCue {
    /// Whether comic cues are suppressed (`--no-joke`).
    pub suppressed: bool,
    /// Short deadpan caption (`None` when `suppressed == true`).
    pub caption: Option<String>,
    /// Explicit guarantee that humor is a read-only presentation layer.
    pub isolation_contract: String,
}

/// Request parameters for `run_quick`.
#[derive(Debug, Clone, PartialEq)]
pub struct QuickRunRequest {
    /// Named preset (`reference`, `big-butt`, `small-butt`, or intensity `1..=5`).
    pub preset: AcousticPreset,
    /// Physical acoustics vs diagnostic sonification.
    pub audio_mode: AudioRenderMode,
    /// Sample rate in Hz (8000..=96000).
    pub sample_rate_hz: u32,
    /// Observer distance in metres for monopole radiation.
    pub observer_distance_m: f64,
    /// When true, sets ambient medium to vacuum (proves exact zero acoustic radiation).
    pub vacuum: bool,
    /// Suppress comic captions without changing any physical or audio output.
    pub no_joke: bool,
    /// Optional physical room preset (`anechoic`, `tiled-bathroom`, `concert-hall`, `quiet-library`, `outdoor-field`, `mars-canyon`).
    pub room_preset: Option<String>,
    /// Optional Doppler flyby source speed (m/s, subsonic `|v| < 0.85 c`).
    pub flyby_speed_m_s: Option<f64>,
    /// Binaural stereo azimuth angle in degrees (`-90` left .. `+90` right).
    pub azimuth_deg: f64,
    /// Emit 2-channel Woodworth-Schlosberg binaural stereo PCM16 WAV when true.
    pub stereo: bool,
    /// Optional gas profile preset (`flatus-mixture`, `flatus-dry`, `suarez`, `dry-air`, `air`, etc.).
    pub gas_profile: Option<String>,
    /// Optional source relative humidity override `phi in [0, 1]`.
    pub relative_humidity: Option<f64>,
    /// Wet mucosal/liquid film thickness on each surface in micrometres (`0.0` = bit-exact dry).
    pub film_thickness_um: f64,
    /// Wet film dynamic viscosity in Pa*s (`0.012` teaching default when wet).
    pub film_viscosity_pa_s: f64,
    /// Fletcher `(sigma1, sigma2)` valve orientation class (`sideways`, `outward`, `inward`).
    pub fletcher_class: String,
    /// Enable optional Starling collapsible-outlet tube law.
    pub collapsible_outlet: bool,
    /// Opt-in legacy sinusoidal forced drive (`designer.driven-reed/v1`) instead of coupled FSI.
    pub legacy_sine: bool,
}

impl Default for QuickRunRequest {
    fn default() -> Self {
        Self {
            preset: AcousticPreset::ReferencePfft,
            audio_mode: AudioRenderMode::PhysicalAcoustics,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            observer_distance_m: 1.0,
            vacuum: false,
            no_joke: false,
            room_preset: None,
            flyby_speed_m_s: None,
            azimuth_deg: 0.0,
            stereo: false,
            gas_profile: None,
            relative_humidity: None,
            film_thickness_um: 0.0,
            film_viscosity_pa_s: 0.012,
            fletcher_class: "sideways".to_owned(),
            collapsible_outlet: false,
            legacy_sine: false,
        }
    }
}

/// Complete report returned by `run_quick`.
#[derive(Debug, Clone)]
pub struct QuickRunReport {
    /// Schema identifier (`fart.quick-pfft/v1`).
    pub schema: String,
    /// Transparent preset patch applied over `ref:rp1:v1`.
    pub preset_patch: PresetPatch,
    /// Resolved neutral source morphology.
    pub morphology: SourceMorphology,
    /// Accurate discharge duration (s).
    pub accurate_elapsed_s: f64,
    /// Legacy discharge duration (s) for comparison.
    pub legacy_elapsed_s: f64,
    /// Hurwitz zeta legacy clock error prediction.
    pub legacy_clock_diagnostic: Option<LegacyClockDiagnostic>,
    /// Physical discharge duration milestones (`t_90`, `t_99`, `t_999`).
    pub milestones: Option<PhysicalMilestones>,
    /// Independent physics verification audit.
    pub physics_audit: Option<IndependentPhysicsAudit>,
    /// Flow-regime numbers & closure/`Cd` uncertainty bracket.
    pub flow_regime: Option<FlowRegimeReport>,
    /// Reduced starting-jet/puff exterior summary.
    pub exterior: ReducedExteriorPlume,
    /// Two-mass valve oscillator & monopole radiation summary.
    pub oscillator: InterfaceOscillatorSummary,
    /// Exact RK4 mechanical energy conservation ledger.
    pub mechanical_ledger: MechanicalEnergyLedger,
    /// Exact coupled undamped and damped normal-mode diagnostics.
    pub modes: CoupledModalDiagnostics,
    /// Multi-mechanism aeroacoustic radiation decomposition (monopole/Curle dipole/Lighthill).
    pub aeroacoustics: AeroacousticDecomposition,
    /// Legacy digital level receipt. It cannot establish listener exposure.
    pub listening: SafeListeningReceipt,
    /// SHA-256 of the canonical physics+audio payload (invariant to `no_joke`).
    pub physics_audio_digest: String,
    /// SHA-256 of the encoded WAV bytes.
    pub wav_sha256: String,
    /// Encoded RIFF/WAVE bytes.
    pub wav_bytes: Vec<u8>,
    /// Read-only comic presentation cue.
    pub humor: HumorCue,
    /// Optional physical room reverb, Doppler flyby, and binaural stereo diagnostics.
    pub room_acoustics: Option<RoomRenderReport>,
    /// Multi-component humid gas mixture telemetry when selected (`--gas` / `--rh`).
    pub gas_mixture: Option<Value>,
    /// Stage A & B wet mucus interface telemetry when `film_thickness_um > 0`.
    pub wet_interface: Option<Value>,
    /// Normalized physical mass-flow discharge curve sampled from the blowdown
    /// solution (peak = 1.0) for diagnostic sparkline rendering.
    pub flow_sparkline_samples: Vec<f64>,
}

/// Execute `fart quick` deterministically over `ref:rp1:v1` plus transparent
/// preset patch.
pub fn run_quick(req: &QuickRunRequest) -> Result<QuickRunReport, String> {
    if !(req.observer_distance_m.is_finite() && req.observer_distance_m > 0.0) {
        return Err("observer distance must be finite and positive".to_owned());
    }
    if !(8_000..=96_000).contains(&req.sample_rate_hz) {
        return Err("sample_rate_hz must be between 8000 and 96000 Hz".to_owned());
    }
    if !req.azimuth_deg.is_finite() {
        return Err("azimuth_deg must be finite".to_owned());
    }
    let validated_room = if let Some(room_id) = req.room_preset.as_deref() {
        Some(find_room_preset(room_id).ok_or_else(|| {
            format!(
                "unknown room preset '{}'; use anechoic, tiled-bathroom, concert-hall, quiet-library, outdoor-field, or mars-canyon",
                crate::profiles::sanitize_token(room_id)
            )
        })?)
    } else {
        None
    };
    if let Some(v) = req.flyby_speed_m_s {
        if !v.is_finite() {
            return Err("flyby_speed_m_s must be finite".to_owned());
        }
        let sound_c = validated_room
            .as_ref()
            .map(|r| r.sound_speed_m_s)
            .unwrap_or(343.2);
        if v.abs() >= 0.85 * sound_c {
            return Err(format!(
                "flyby speed {:.2} m/s exceeds subsonic envelope (< {:.2} m/s)",
                v,
                0.85 * sound_c
            ));
        }
    }
    if !(req.film_thickness_um.is_finite() && req.film_thickness_um >= 0.0) {
        return Err("film_thickness_um must be finite and >= 0".to_owned());
    }
    if !(req.film_viscosity_pa_s.is_finite() && req.film_viscosity_pa_s >= 0.0) {
        return Err("film_viscosity_pa_s must be finite and >= 0".to_owned());
    }
    let fletcher = FletcherClass::parse(&req.fletcher_class)?;

    let (mut morphology, preset_patch) = req.preset.build();
    morphology.observer_distance_m = req.observer_distance_m;
    if req.vacuum {
        morphology.ambient_pressure_pa = 0.0;
        morphology.ambient_density_kg_m3 = 0.0;
    }

    let gas_mixture = if req.gas_profile.is_some() || req.relative_humidity.is_some() {
        let name = req.gas_profile.as_deref().unwrap_or("dry-air");
        let mut spec = FlatusMixtureSpec::from_preset_name(name)?;
        if let Some(rh) = req.relative_humidity {
            spec.relative_humidity = rh;
        }
        spec.pressure_pa = morphology.ambient_pressure_pa.max(1.0) + morphology.overpressure_pa;
        let st = evaluate_flatus_mixture(&spec)?;
        let cond = check_expansion_condensation(&spec, morphology.ambient_pressure_pa.max(1.0))?;
        morphology.gas_constant_j_kg_k = st.specific_gas_constant_j_kg_k;
        morphology.gamma = st.gamma;
        morphology.dynamic_viscosity_pa_s = st.dynamic_viscosity_pa_s;
        if !req.vacuum {
            morphology.ambient_temperature_k = st.temperature_k;
            morphology.ambient_density_kg_m3 = morphology.ambient_pressure_pa
                / (st.specific_gas_constant_j_kg_k * st.temperature_k);
        }
        Some(json!({
            "profile_id": st.profile_id,
            "provenance": st.provenance,
            "scope_notice": st.scope_notice,
            "temperature_k": st.temperature_k,
            "relative_humidity": st.relative_humidity,
            "molar_mass_g_mol": st.molar_mass_g_mol,
            "specific_gas_constant_j_kg_k": st.specific_gas_constant_j_kg_k,
            "gamma": st.gamma,
            "sound_speed_m_s": st.sound_speed_m_s,
            "dynamic_viscosity_pa_s": st.dynamic_viscosity_pa_s,
            "isothermal_clock_factor_s_m": st.isothermal_clock_factor_s_m,
            "relative_clock_vs_dry_air_310k": st.relative_clock_vs_dry_air_310k,
            "mole_fractions": st.mole_fractions.as_map(),
            "condensation_check": {
                "isentropic_exit_temperature_k": cond.isentropic_exit_temperature_k,
                "h2o_condensation_flagged": cond.h2o_condensation_flagged,
                "co2_frost_flagged": cond.co2_frost_flagged,
                "single_phase_valid": cond.single_phase_valid,
                "regime_notice": cond.regime_notice
            }
        }))
    } else {
        None
    };

    let wet_film = if req.film_thickness_um > 0.0 {
        let mut wf = WetFilmParams::mucosal_teaching_default(0.005, 0.002);
        wf.film_thickness_m = req.film_thickness_um * 1.0e-6;
        wf.film_viscosity_pa_s = req.film_viscosity_pa_s;
        wf.rupture_gap_m = 6.0 * wf.film_thickness_m;
        wf
    } else {
        WetFilmParams::dry()
    };

    let blow_cfg = morphology.to_blowdown_config()?;
    let legacy = simulate_legacy(&blow_cfg).map_err(|e| format!("legacy blowdown failed: {e}"))?;
    let opts = AccuracyOptions::new(1e-8, 0.0, 40_000).map_err(|e| e.reason().to_owned())?;
    let accurate = simulate_accurate(&blow_cfg, opts)
        .map(|(r, _)| r)
        .map_err(|e| format!("accurate blowdown failed: {e}"))?;
    let legacy_clock_diagnostic =
        predict_legacy_clock_error(&blow_cfg, blow_cfg.max_withdrawal_fraction_per_step());
    let milestones = compute_physical_milestones(&blow_cfg, &accurate.samples);
    let physics_audit = run_independent_physics_audit(&blow_cfg, &legacy, Some(&accurate));
    let flow_regime = compute_flow_regime(
        &blow_cfg,
        &accurate,
        morphology.dynamic_viscosity_pa_s,
        [0.6, 0.9],
    );
    let legacy_freq = if req.legacy_sine {
        let mu = morphology.valve_mass_kg.max(1e-7);
        Some((morphology.stiffness_k1_n_m / mu).sqrt() / std::f64::consts::TAU)
    } else {
        None
    };
    let coupled_opts = CoupledSynthesisOptions {
        fletcher_class: fletcher,
        wet_film,
        starling_tube: if req.collapsible_outlet {
            Some(StarlingTubeLaw::default())
        } else {
            None
        },
        legacy_sine_hz: legacy_freq,
        ..Default::default()
    };
    let audio = synthesize_coupled_traced(
        &morphology,
        req.audio_mode,
        req.sample_rate_hz,
        &coupled_opts,
        |_, _, _| {},
    )?;

    let wet_interface = if !wet_film.is_dry() {
        let peak_u = accurate
            .samples
            .iter()
            .map(|s| s.exit_speed_m_per_s)
            .fold(0.0_f64, f64::max);
        let rho_g = morphology.ambient_density_kg_m3.max(1.0);
        let l_char = 0.001_f64;
        let groups = compute_wet_film_groups(
            &wet_film,
            0.05,
            std::f64::consts::TAU * audio.modes.lower_undamped_hz,
            morphology.ambient_pressure_pa.max(1.0),
            rho_g,
            peak_u,
            l_char,
        );
        let scr = evaluate_entrainment_breakup(&wet_film, rho_g, peak_u, l_char)?;
        Some(json!({
            "film_thickness_um": wet_film.film_thickness_m * 1.0e6,
            "film_viscosity_pa_s": wet_film.film_viscosity_pa_s,
            "surface_tension_n_m": wet_film.surface_tension_n_m,
            "groups": {
                "capillary_number": groups.capillary_number,
                "squeeze_number": groups.squeeze_number,
                "ohnesorge_number": groups.ohnesorge_number,
                "weber_number": groups.weber_number,
                "laplace_to_line_ratio": groups.laplace_to_line_ratio
            },
            "entrainment_screening": {
                "critical_weber_number": scr.critical_weber_number,
                "breakup_probability": scr.breakup_probability,
                "regime_label": scr.regime_label,
                "nonclaim": scr.nonclaim
            }
        }))
    } else {
        None
    };

    let post_active = req.room_preset.is_some() || req.flyby_speed_m_s.is_some() || req.stereo;
    let fs = audio.listening.sample_rate_hz;
    let (final_wav_bytes, final_listening, room_acoustics) = if post_active && !req.vacuum {
        let room = match validated_room {
            Some(r) => r,
            None => {
                find_room_preset("anechoic").ok_or_else(|| "missing anechoic preset".to_owned())?
            }
        };
        let sound_c = room.sound_speed_m_s;
        let flyby_v = req.flyby_speed_m_s.unwrap_or(0.0);
        let (after_doppler, app_ratio, rec_ratio) = apply_doppler_flyby(
            &audio.samples,
            fs,
            flyby_v,
            sound_c,
            req.observer_distance_m.max(0.5),
        )?;
        let (after_room, early_n) = apply_room_acoustics(&after_doppler, fs, &room);
        let az = req.azimuth_deg.clamp(-90.0, 90.0);
        let (wav_out, receipt_out, ch_out, itd_ms) = if req.stereo {
            let (l_ch, r_ch, itd) = binaural_pan_stereo(&after_room, fs, az, sound_c);
            let (w, rec) = encode_wav_pcm16_stereo_with_mode(&l_ch, &r_ch, fs, req.audio_mode);
            (w, rec, 2_u16, itd)
        } else {
            // Re-encode mono with identical BS.1770-5 limiter ceiling
            let (w_st, rec) =
                encode_wav_pcm16_stereo_with_mode(&after_room, &after_room, fs, req.audio_mode);
            // Downmix identical L/R PCM16 back to mono RIFF/WAVE
            let n_frames = (w_st.len().saturating_sub(44)) / 4;
            let data_bytes = (n_frames as u32).saturating_mul(2);
            let mut mono_wav = Vec::with_capacity(44 + data_bytes as usize);
            mono_wav.extend_from_slice(b"RIFF");
            mono_wav.extend_from_slice(&(36_u32.saturating_add(data_bytes)).to_le_bytes());
            mono_wav.extend_from_slice(b"WAVE");
            mono_wav.extend_from_slice(b"fmt ");
            mono_wav.extend_from_slice(&16_u32.to_le_bytes());
            mono_wav.extend_from_slice(&1_u16.to_le_bytes());
            mono_wav.extend_from_slice(&1_u16.to_le_bytes());
            mono_wav.extend_from_slice(&fs.to_le_bytes());
            mono_wav.extend_from_slice(&(fs.saturating_mul(2)).to_le_bytes());
            mono_wav.extend_from_slice(&2_u16.to_le_bytes());
            mono_wav.extend_from_slice(&16_u16.to_le_bytes());
            mono_wav.extend_from_slice(b"data");
            mono_wav.extend_from_slice(&data_bytes.to_le_bytes());
            for frame_i in 0..n_frames {
                let off = 44 + frame_i * 4;
                mono_wav.extend_from_slice(&w_st[off..off + 2]);
            }
            (mono_wav, rec, 1_u16, 0.0)
        };
        let rr = RoomRenderReport {
            room_id: room.id.clone(),
            sabine_rt60_s: room.sabine_rt60_s(),
            eyring_rt60_s: room.eyring_rt60_s(),
            early_reflection_count: early_n,
            flyby_speed_m_s: flyby_v,
            doppler_approach_ratio: app_ratio,
            doppler_recede_ratio: rec_ratio,
            azimuth_deg: az,
            binaural_itd_ms: itd_ms,
            channels: ch_out,
            listening_receipt: receipt_out.clone(),
        };
        (wav_out, receipt_out, Some(rr))
    } else if req.vacuum && req.stereo {
        let silent = vec![0.0_f64; audio.samples.len().max(1)];
        let (w_st, rec) = encode_wav_pcm16_stereo_with_mode(&silent, &silent, fs, req.audio_mode);
        (w_st, rec, None)
    } else {
        (audio.wav_bytes, audio.listening, None)
    };

    let wav_sha256 = sha256_hex(&final_wav_bytes);
    let core_payload = json!({
        "preset_patch": patch_json(&preset_patch),
        "morphology": morphology_json(&morphology),
        "gas_mixture": &gas_mixture,
        "wet_interface": &wet_interface,
        "accurate_elapsed_s": accurate.elapsed_s,
        "legacy_elapsed_s": legacy.elapsed_s,
        "exterior": exterior_json(&audio.exterior),
        "oscillator": oscillator_json(&audio.oscillator),
        "mechanical_ledger": mechanical_ledger_json(&audio.mechanical_ledger),
        "listening": listening_json(&final_listening),
        "wav_sha256": &wav_sha256
    });
    let canonical = to_canonical_json(&core_payload)
        .map_err(|_| "canonical serialization failed".to_owned())?;
    let physics_audio_digest = sha256_hex(canonical.as_bytes());

    let humor = build_humor_cue(
        req.no_joke,
        &preset_patch.preset_id,
        audio.oscillator.vacuum_silence,
        audio.oscillator.fundamental_flutter_hz,
    );

    let flow_sparkline_samples = sample_discharge_sparkline(&accurate.samples, 28);

    Ok(QuickRunReport {
        schema: QUICK_REPORT_SCHEMA.to_owned(),
        preset_patch,
        morphology,
        accurate_elapsed_s: accurate.elapsed_s,
        legacy_elapsed_s: legacy.elapsed_s,
        legacy_clock_diagnostic,
        milestones,
        physics_audit,
        flow_regime,
        exterior: audio.exterior,
        oscillator: audio.oscillator,
        mechanical_ledger: audio.mechanical_ledger,
        modes: audio.modes,
        aeroacoustics: audio.aeroacoustics,
        listening: final_listening,
        physics_audio_digest,
        wav_sha256,
        wav_bytes: final_wav_bytes,
        humor,
        room_acoustics,
        gas_mixture,
        wet_interface,
        flow_sparkline_samples,
    })
}

fn sample_discharge_sparkline(
    samples: &[fart_core::blowdown::BlowdownSample],
    count: usize,
) -> Vec<f64> {
    if samples.is_empty() || count == 0 {
        return Vec::new();
    }
    let peak = samples
        .iter()
        .map(|s| s.mass_flow_kg_per_s.max(0.0))
        .fold(0.0_f64, f64::max);
    if peak <= 0.0 || !peak.is_finite() {
        return vec![0.0; count];
    }
    let t_end = samples.last().map(|s| s.time_s).unwrap_or(0.0);
    if t_end <= 0.0 || samples.len() == 1 {
        return vec![(samples[0].mass_flow_kg_per_s / peak).clamp(0.0, 1.0); count];
    }
    let mut out = Vec::with_capacity(count);
    let mut idx = 0usize;
    let denom = count.saturating_sub(1).max(1) as f64;
    for i in 0..count {
        let t = (i as f64 / denom) * t_end;
        while idx + 1 < samples.len() && samples[idx + 1].time_s < t {
            idx += 1;
        }
        let q = if idx + 1 < samples.len() {
            let a = &samples[idx];
            let b = &samples[idx + 1];
            let dt = b.time_s - a.time_s;
            if dt > 0.0 {
                let frac = ((t - a.time_s) / dt).clamp(0.0, 1.0);
                a.mass_flow_kg_per_s + frac * (b.mass_flow_kg_per_s - a.mass_flow_kg_per_s)
            } else {
                a.mass_flow_kg_per_s
            }
        } else {
            samples[idx].mass_flow_kg_per_s
        };
        out.push((q / peak).clamp(0.0, 1.0));
    }
    out
}

impl QuickRunReport {
    /// Serialize the full structured report to JSON.
    pub fn to_json(&self) -> String {
        json!({
            "schema": self.schema,
            "preset_patch": patch_json(&self.preset_patch),
            "morphology": morphology_json(&self.morphology),
            "accurate_elapsed_s": self.accurate_elapsed_s,
            "legacy_elapsed_s": self.legacy_elapsed_s,
            "legacy_clock_diagnostic": self.legacy_clock_diagnostic.as_ref().map(|d| json!({
                "theta": d.theta,
                "g_theta": d.g_theta,
                "endpoint_mass_step_kg": d.endpoint_mass_step_kg,
                "flow_prefactor_c": d.flow_prefactor_c,
                "predicted_error_s": d.predicted_error_s,
                "predicted_relative_error": d.predicted_relative_error,
                "retained_to_ejected_ratio": d.retained_to_ejected_ratio
            })),
            "milestones": self.milestones.as_ref().map(|m| json!({
                "releasable_excess_mass_kg": m.releasable_excess_mass_kg,
                "t_90_s": m.t_90_s,
                "t_99_s": m.t_99_s,
                "t_999_s": m.t_999_s,
                "zero_rest_area_asymptotic_t999_s": m.zero_rest_area_asymptotic_t999_s,
                "duration_note": m.duration_note
            })),
            "physics_audit": self.physics_audit.as_ref().map(|a| json!({
                "verification_kind": a.verification_kind,
                "textbook_mass_flow_rel_err": a.textbook_mass_flow_rel_err,
                "small_overpressure_clock_rel_err": a.small_overpressure_clock_rel_err,
                "accurate_clock_rel_err": a.accurate_clock_rel_err,
                "subsonic_volume_stroke_rel_err": a.subsonic_volume_stroke_rel_err,
                "subsonic_path_impulse_rel_err": a.subsonic_path_impulse_rel_err,
                "textbook_mass_flow_passed": a.textbook_mass_flow_passed
            })),
            "flow_regime": self.flow_regime.as_ref().map(|f| json!({
                "reynolds_d": f.reynolds_d,
                "initial_mach": f.initial_mach,
                "formation_number_l_d": f.formation_number_l_d,
                "vena_contracta_l_d": f.vena_contracta_l_d,
                "gharib_ring_fraction": f.gharib_ring_fraction,
                "slug_circulation_m2_s": f.slug_circulation_m2_s,
                "acoustic_transit_ratio": f.acoustic_transit_ratio,
                "helmholtz_frequency_hz": f.helmholtz_frequency_hz,
                "helmholtz_periods": f.helmholtz_periods,
                "quasi_steady_edge_warning": f.quasi_steady_edge_warning,
                "choked_pressure_thrust_ambiguity_share": f.choked_pressure_thrust_ambiguity_share,
                "uncertainty_bracket": f.uncertainty_bracket.as_ref().map(|b| json!({
                    "cd_range": b.cd_range,
                    "min_elapsed_s": b.min_elapsed_s,
                    "central_elapsed_s": b.central_elapsed_s,
                    "max_elapsed_s": b.max_elapsed_s
                }))
            })),
            "exterior": exterior_json(&self.exterior),
            "oscillator": oscillator_json(&self.oscillator),
            "mechanical_ledger": mechanical_ledger_json(&self.mechanical_ledger),
            "coupled_modes": coupled_modes_json(&self.modes),
            "aeroacoustics": aeroacoustics_json(&self.aeroacoustics),
            "listening": listening_json(&self.listening),
            "room_acoustics": self.room_acoustics.as_ref().map(|r| json!({
                "room_id": r.room_id,
                "sabine_rt60_s": r.sabine_rt60_s,
                "eyring_rt60_s": r.eyring_rt60_s,
                "early_reflection_count": r.early_reflection_count,
                "flyby_speed_m_s": r.flyby_speed_m_s,
                "doppler_approach_ratio": r.doppler_approach_ratio,
                "doppler_recede_ratio": r.doppler_recede_ratio,
                "azimuth_deg": r.azimuth_deg,
                "binaural_itd_ms": r.binaural_itd_ms,
                "channels": r.channels
            })),
            "gas_mixture": self.gas_mixture,
            "wet_interface": self.wet_interface,
            "physics_audio_digest": self.physics_audio_digest,
            "wav_sha256": self.wav_sha256,
            "humor": {
                "suppressed": self.humor.suppressed,
                "caption": self.humor.caption,
                "isolation_contract": self.humor.isolation_contract
            }
        })
        .to_string()
    }

    /// Render an accessible, <= 80-column, ANSI-free plain-text summary.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "F.A.R.T. Lab Quick Run ({} over {})\n",
            self.preset_patch.preset_id, self.preset_patch.base_reference
        ));
        if let Some(cap) = &self.humor.caption {
            out.push_str(&format!("Cue: {cap}\n"));
        }
        out.push_str("\nBlowdown\n");
        out.push_str(&format!(
            "  Model elapsed:      {:.6} s  (legacy: {:.6} s)\n",
            self.accurate_elapsed_s, self.legacy_elapsed_s
        ));
        if let Some(ms) = &self.milestones
            && let Some(t99) = ms.t_99_s
        {
            if let Some(br) = self
                .flow_regime
                .as_ref()
                .and_then(|r| r.uncertainty_bracket.as_ref())
            {
                out.push_str(&format!(
                    "  Excess mass t99:    {t99:.6} s  (total time, Cd bracket: {:.3}..{:.3} s)\n",
                    br.min_elapsed_s, br.max_elapsed_s
                ));
            } else {
                out.push_str(&format!("  Excess mass t99:    {t99:.6} s\n"));
            }
        }
        if let Some(regime) = &self.flow_regime {
            out.push_str(&format!(
                "  Regime:             Re_D={:.0}, L/D={:.1}, ring proxy={:.4}, f_H*t={:.1}\n",
                regime.reynolds_d,
                regime.formation_number_l_d,
                regime.gharib_ring_fraction,
                regime.helmholtz_periods
            ));
        }
        if let Some(audit) = &self.physics_audit {
            let status = if audit.textbook_mass_flow_passed {
                "PASS"
            } else {
                "FAIL"
            };
            out.push_str(&format!(
                "  Physics audit:      {status} (Phi(r) rel err {:.1e})\n",
                audit.textbook_mass_flow_rel_err
            ));
        }
        out.push_str("\nAcoustics & Audio\n");
        if self.oscillator.vacuum_silence {
            out.push_str("  Partial model run at 1 Pa. Equilibrium was not reached.\n");
            out.push_str("  Radiation:          vacuum silence (no acoustic medium)\n");
        } else {
            out.push_str(&format!(
                "  Spring scale:       {:.1} Hz ({}); modeled {:.1} dB SPL at {:.2} m\n",
                self.oscillator.fundamental_flutter_hz,
                self.oscillator.stability_verdict,
                self.oscillator.estimated_spl_db.unwrap_or(0.0),
                self.oscillator.observer_distance_m
            ));
            if let Some(pth) = self.oscillator.onset_pressure_pa {
                out.push_str(&format!(
                    "  Hopf onset:         {pth:.1} Pa ({})\n",
                    self.oscillator.bifurcation_type
                ));
            }
        }
        if let Some(ref g) = self.gas_mixture {
            out.push_str(&format!(
                "  Gas mixture:        {} (M={:.2} g/mol, a={:.1} m/s, gam={:.3})\n",
                g["profile_id"].as_str().unwrap_or("mixture"),
                g["molar_mass_g_mol"].as_f64().unwrap_or(0.0),
                g["sound_speed_m_s"].as_f64().unwrap_or(0.0),
                g["gamma"].as_f64().unwrap_or(0.0)
            ));
        }
        if let Some(ref w) = self.wet_interface {
            out.push_str(&format!(
                "  Wet mucus film:     {:.1} um (breakup={}, D_film={:.2e} J)\n",
                w["film_thickness_um"].as_f64().unwrap_or(0.0),
                w["entrainment_screening"]["regime_label"]
                    .as_str()
                    .unwrap_or("n/a"),
                self.mechanical_ledger.film_dissipation_j
            ));
        }
        out.push_str(&format!(
            "  Digital limits:     passed={} ({:.3} s)\n",
            self.listening.compliant, self.listening.duration_s
        ));
        out.push_str(&format!(
            "  Digital peaks:      sample {:.1} dBFS, 4x true peak {:.1} dBFS\n",
            self.listening.true_peak_dbfs, self.listening.intersample_true_peak_dbfs
        ));
        out.push_str(&format!(
            "  RMS level:          {:.1} dBFS (local digital cap; no exposure)\n",
            self.listening.rms_dbfs
        ));
        out.push_str("\nEvidence\n");
        out.push_str(&format!(
            "  Physics+Audio SHA:  {}  (invariant to --no-joke)\n",
            &self.physics_audio_digest[..16]
        ));
        out.push_str(&format!(
            "  WAV SHA-256:        {}\n",
            &self.wav_sha256[..12]
        ));
        out.push_str(
            "  Nonclaim:           Verified continuum model; no empirical bio claim.\n                      Full precision in --format json.\n",
        );
        out
    }
}

/// Atomically publish a WAV file with no-clobber default and opt-in `--force`.
pub fn write_wav_atomic(destination: &Path, wav_bytes: &[u8], force: bool) -> Result<(), String> {
    crate::artifact::write_artifact_atomic(destination, wav_bytes, force)
}

fn patch_json(p: &PresetPatch) -> Value {
    json!({
        "preset_id": p.preset_id,
        "base_reference": p.base_reference,
        "parameter_overrides": p.parameter_overrides,
        "transparency_note": p.transparency_note
    })
}

fn morphology_json(m: &SourceMorphology) -> Value {
    json!({
        "reservoir_volume_m3": m.reservoir_volume_m3,
        "overpressure_pa": m.overpressure_pa,
        "ambient_pressure_pa": m.ambient_pressure_pa,
        "ambient_temperature_k": m.ambient_temperature_k,
        "ambient_density_kg_m3": m.ambient_density_kg_m3,
        "aperture_area_m2": m.aperture_area_m2,
        "discharge_coefficient": m.discharge_coefficient,
        "valve_mass_kg": m.valve_mass_kg,
        "stiffness_k1_n_m": m.stiffness_k1_n_m,
        "stiffness_k2_n_m": m.stiffness_k2_n_m,
        "coupling_stiffness_n_m": m.coupling_stiffness_n_m,
        "damping_ratio": m.damping_ratio,
        "pressure_area_m2": m.pressure_area_m2,
        "observer_distance_m": m.observer_distance_m
    })
}

fn exterior_json(e: &ReducedExteriorPlume) -> Value {
    json!({
        "model_id": e.model_id,
        "exit_diameter_m": e.exit_diameter_m,
        "stroke_ratio_l_d": e.stroke_ratio_l_d,
        "ring_fraction": e.ring_fraction,
        "slug_circulation_m2_s": e.slug_circulation_m2_s,
        "initial_jet_power_w": e.initial_jet_power_w,
        "jet_kinetic_energy_j": e.jet_kinetic_energy_j,
        "tenth_velocity_reach_m": e.tenth_velocity_reach_m,
        "nonclaim": e.nonclaim
    })
}

fn oscillator_json(o: &InterfaceOscillatorSummary) -> Value {
    json!({
        "model_id": o.model_id,
        "fundamental_flutter_hz": o.fundamental_flutter_hz,
        "fluid_work_j": o.fluid_work_j,
        "structural_dissipation_j": o.structural_dissipation_j,
        "fluid_dissipation_j": o.fluid_dissipation_j,
        "net_cycle_energy_j": o.net_cycle_energy_j,
        "onset_pressure_pa": o.onset_pressure_pa,
        "onset_frequency_hz": o.onset_frequency_hz,
        "stability_verdict": o.stability_verdict,
        "limit_cycle_amplitude_m": o.limit_cycle_amplitude_m,
        "bifurcation_type": o.bifurcation_type,
        "fletcher_class": o.fletcher_class,
        "vacuum_silence": o.vacuum_silence,
        "silence_reason": o.silence_reason,
        "observer_distance_m": o.observer_distance_m,
        "radiated_rms_pa": o.radiated_rms_pa,
        "estimated_spl_db": o.estimated_spl_db
    })
}

fn listening_json(l: &SafeListeningReceipt) -> Value {
    json!({
        "standard": l.standard,
        "audio_mode": l.audio_mode.as_str(),
        "sample_rate_hz": l.sample_rate_hz,
        "duration_s": l.duration_s,
        "true_peak_dbfs": l.true_peak_dbfs,
        "intersample_true_peak_dbfs": l.intersample_true_peak_dbfs,
        "rms_dbfs": l.rms_dbfs,
        "limiter_engaged": l.limiter_engaged,
        "compliant": l.compliant,
        "nonclaim": l.nonclaim
    })
}

fn mechanical_ledger_json(m: &MechanicalEnergyLedger) -> Value {
    json!({
        "initial_energy_j": m.initial_energy_j,
        "final_energy_j": m.final_energy_j,
        "drive_work_j": m.drive_work_j,
        "viscous_dissipation_j": m.viscous_dissipation_j,
        "contact_dissipation_j": m.contact_dissipation_j,
        "film_dissipation_j": m.film_dissipation_j,
        "adhesion_work_j": m.adhesion_work_j,
        "energy_balance_residual_j": m.energy_balance_residual_j
    })
}

fn coupled_modes_json(c: &CoupledModalDiagnostics) -> Value {
    json!({
        "lower_undamped_hz": c.lower_undamped_hz,
        "upper_undamped_hz": c.upper_undamped_hz,
        "lower_damped_hz": c.lower_damped_hz,
        "upper_damped_hz": c.upper_damped_hz,
        "lower_modal_damping_ratio": c.lower_modal_damping_ratio,
        "upper_modal_damping_ratio": c.upper_modal_damping_ratio,
        "lower_mode_ratio_v2_over_v1": c.lower_mode_ratio_v2_over_v1,
        "upper_mode_ratio_v2_over_v1": c.upper_mode_ratio_v2_over_v1
    })
}

fn aeroacoustics_json(a: &AeroacousticDecomposition) -> Value {
    json!({
        "sound_speed_m_s": a.sound_speed_m_s,
        "retarded_delay_s": a.retarded_delay_s,
        "helmholtz_ka": a.helmholtz_ka,
        "classical_absorption_db_per_m": a.classical_absorption_db_per_m,
        "monopole_rms_pa": a.monopole_rms_pa,
        "dipole_rms_pa": a.dipole_rms_pa,
        "quadrupole_scale_rms_pa": a.quadrupole_scale_rms_pa
    })
}

fn build_humor_cue(
    no_joke: bool,
    preset_id: &str,
    vacuum_silence: bool,
    flutter_hz: f64,
) -> HumorCue {
    let caption = if no_joke {
        None
    } else if vacuum_silence {
        Some("In space, no one can hear your conservation ledger close.".to_owned())
    } else {
        let line = match preset_id {
            "big-butt" => {
                format!(
                    "Low-baritone compliant vent (~{flutter_hz:.0} Hz); mass strictly conserved."
                )
            }
            "small-butt" => {
                format!("High-tension soprano vent (~{flutter_hz:.0} Hz); dignity unverified.")
            }
            "squeaker" => {
                format!("Tiny tight micro-aperture squeak (~{flutter_hz:.0} Hz); physics chirped!")
            }
            "whoopee" => {
                format!("Wide floppy low-stiffness membrane (~{flutter_hz:.0} Hz); classic rumble.")
            }
            "trombone" => {
                format!("High-overpressure brassy sweep (~{flutter_hz:.0} Hz); fast pressure drop.")
            }
            "bubble-tuba" => {
                format!(
                    "Heavy damped oscillator wobble (~{flutter_hz:.0} Hz); underwater tuba vibes."
                )
            }
            "rocket-pfft" => {
                format!("3800 Pa turbo recoil puff (~{flutter_hz:.0} Hz); hold onto your hat!")
            }
            "stealth-poot" => {
                format!(
                    "Gentle 380 Pa subsonic whisper (~{flutter_hz:.0} Hz); ninja-grade subtlety."
                )
            }
            "intensity-1" => {
                format!("Level 1 whisper-puff (~{flutter_hz:.0} Hz); polite laminar restraint.")
            }
            "intensity-2" => {
                format!("Level 2 respectable toot (~{flutter_hz:.0} Hz); strictly subsonic.")
            }
            "intensity-3" => {
                format!("Level 3 calibrated braaap (~{flutter_hz:.0} Hz); ledger balanced.")
            }
            "intensity-4" => {
                format!("Level 4 energetic blorp (~{flutter_hz:.0} Hz); approaching choked cheek.")
            }
            "intensity-5" => {
                "Full choked discharge; Conservation of Ass holds within roundoff.".to_owned()
            }
            _ => format!("Reference Pfft realized (~{flutter_hz:.0} Hz flutter); science intact."),
        };
        Some(line)
    };
    HumorCue {
        suppressed: no_joke,
        caption,
        isolation_contract:
            "read-only presentation cue; physics_audio_digest is invariant to no_joke".to_owned(),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
