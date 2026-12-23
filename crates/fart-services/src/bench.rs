//! One complete, bounded bench setting. Keep the invented flight rules separate.
use crate::agent_play::sha256_hex;
use fart_core::{
    acoustics::{AudioRenderMode, SourceMorphology, synthesize_procedural_audio},
    bellows::{BellowsConfig, VolumeTrajectory, simulate_bellows, verify_bellows_refinement},
    blowdown::{AccuracyEvidence, BlowdownResult, simulate_accurate},
    diagnostics::{PhysicalMilestones, compute_physical_milestones},
    identifiability::{FourClockObservation, IdentifiabilityRequest, analyze_four_clock},
    spectrum::{SpectrumAnalysis, analyze_spectrum, decode_wav_pcm16},
};
use fart_domain::Closure;
use fart_domain::blowdown::AccuracyOptions;
use fart_domain::restriction::{Area, AreaCompliance, AreaLaw, DischargeCoefficient};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use std::f64::consts::TAU;
use std::sync::atomic::{AtomicBool, Ordering};

/// Explicit live-bench evaluation request carrying a monotonic run identifier
/// for responsive cancellation (ROADMAP Live Desktop Decision #1).
#[derive(Debug, Clone, PartialEq)]
pub struct BenchRequest {
    /// Caller-assigned monotonic run identifier echoed in the result metadata.
    pub run_id: u64,
    /// Chamber volume in mL (`50..=200`).
    pub volume_ml: f64,
    /// Fixed aperture area in mm² (`0.5..=2.0`).
    pub area_mm2: f64,
    /// Discharge coefficient (`0.6..=0.9`).
    pub cd: f64,
    /// Gauge overpressure in Pa (`350..=4200`).
    pub overpressure_pa: f64,
}

/// Request parameters for the Wave 3 moving-boundary bellows service.
#[derive(Debug, Clone, PartialEq)]
pub struct BellowsRequest {
    /// Initial chamber volume (mL).
    pub initial_volume_ml: f64,
    /// Final chamber volume (mL); equal to `initial_volume_ml` for rigid limit.
    pub final_volume_ml: f64,
    /// Squeeze/expansion duration (s; ignored if `trajectory == "rigid"`).
    pub squeeze_duration_s: f64,
    /// Resting/prescribed outlet area (mm²).
    pub area_mm2: f64,
    /// Optional pressure-area compliance (mm²/kPa, `>= 0`).
    pub compliance_mm2_per_kpa: f64,
    /// Optional maximum outlet area (mm²; defaults to `area_mm2` when compliance is 0).
    pub max_area_mm2: f64,
    /// Discharge coefficient in `(0, 1]`.
    pub cd: f64,
    /// Initial gauge overpressure (Pa).
    pub overpressure_pa: f64,
    /// Thermal closure: `"isothermal"` or `"adiabatic"`.
    pub closure: String,
    /// Trajectory kind: `"rigid"`, `"linear"`, or `"cosine"`.
    pub trajectory: String,
    /// Maximum integration horizon (s).
    pub max_duration_s: f64,
    /// RK4 step count (`100..=50_000`).
    pub steps: usize,
    /// Whether to run coarse-vs-fine (`N` vs `2N`) discretization verification.
    pub verify: bool,
}

/// The signed samples in this WAV are also the input to the spectral display.
pub struct Capture {
    /// Public report, SI unless indicated.
    pub report: String,
    /// Matched mono PCM16 file.
    pub wav: Vec<u8>,
}

// Centered, zero-padded Hann slices, 32 ms at 48 kHz. Goertzel evaluates
// exactly the first 64 positive DFT bins. One-sided coherent amplitude.
/// Reference scalar Goertzel spectrogram kernel (`96 x 64` u8 cells).
pub fn spectrum_scalar_reference(pcm: &[u8]) -> Vec<u8> {
    const N: usize = 1536;
    let samples: Vec<_> = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| f64::from(i16::from_le_bytes(*p)) / 32768.)
        .collect();
    let window: Vec<_> = (0..N)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / N as f64).cos())
        .collect();
    let coefficients: Vec<_> = (1..=64)
        .map(|k| 2. * (TAU * k as f64 / N as f64).cos())
        .collect();
    let mut result = Vec::with_capacity(96 * 64);
    if samples.is_empty() {
        result.resize(96 * 64, 0);
        return result;
    }
    for frame in 0..96 {
        let center = frame * (samples.len() - 1) / 95;
        let mut values = [0.; N];
        for (i, v) in values.iter_mut().enumerate() {
            if let Some(j) = (center + i).checked_sub(N / 2)
                && let Some(s) = samples.get(j)
            {
                *v = s * window[i];
            }
        }
        for &c in &coefficients {
            let (mut a, mut b) = (0., 0.);
            for &v in &values {
                (a, b) = (v + c * a - b, a);
            }
            let amp = (a * a + b * b - c * a * b).max(0.).sqrt() * 4. / N as f64;
            result.push((20. * amp.log10() + 80.).round().clamp(0., 80.) as u8);
        }
    }
    result
}

/// 16-lane interleaved Goertzel spectrogram (`96 x 64` u8 cells), preserving
/// exact IEEE-754 operation ordering per bin while reducing pass count by 16x (#115).
pub fn spectrum_16lane(pcm: &[u8]) -> Vec<u8> {
    const N: usize = 1536;
    let samples: Vec<f64> = pcm
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| f64::from(i16::from_le_bytes(*p)) / 32768.)
        .collect();
    let mut result = Vec::with_capacity(96 * 64);
    if samples.is_empty() {
        result.resize(96 * 64, 0);
        return result;
    }
    let window: Vec<f64> = (0..N)
        .map(|i| 0.5 - 0.5 * (TAU * i as f64 / N as f64).cos())
        .collect();
    let mut coeffs = [0.0_f64; 64];
    for (k, slot) in coeffs.iter_mut().enumerate() {
        *slot = 2.0 * (TAU * (k + 1) as f64 / N as f64).cos();
    }
    let mut values = [0.0_f64; N];
    for frame in 0..96 {
        let center = frame * (samples.len() - 1) / 95;
        values.fill(0.0);
        for (i, v) in values.iter_mut().enumerate() {
            if let Some(j) = (center + i).checked_sub(N / 2)
                && let Some(s) = samples.get(j)
            {
                *v = s * window[i];
            }
        }
        for group in coeffs.as_chunks::<16>().0 {
            let mut a = [0.0_f64; 16];
            let mut b = [0.0_f64; 16];
            for &v in &values {
                for m in 0..16 {
                    let next = v + group[m] * a[m] - b[m];
                    b[m] = a[m];
                    a[m] = next;
                }
            }
            for m in 0..16 {
                let c = group[m];
                let amp = (a[m] * a[m] + b[m] * b[m] - c * a[m] * b[m])
                    .max(0.0)
                    .sqrt()
                    * 4.0
                    / N as f64;
                result.push((20.0 * amp.log10() + 80.0).round().clamp(0.0, 80.0) as u8);
            }
        }
    }
    result
}

fn spectrum(pcm: &[u8]) -> Vec<u8> {
    spectrum_16lane(pcm)
}

// Equivalent kick only. No atmosphere transfer, exhaust or biological model.
fn flight(impulse: f64, mass_g: f64) -> Value {
    let radius = 20.;
    let mu: f64 = 0.001;
    let circular = (mu / radius).sqrt();
    let speed = impulse / (mass_g * 0.001);
    let q = (speed / circular).powi(2);
    let peri = if q < 1. {
        radius * q / (2. - q)
    } else {
        radius
    };
    let state = if q >= 2. {
        "escape"
    } else if peri <= 10. {
        "contact"
    } else if (q - 1.).abs() <= 0.1 {
        "ring"
    } else {
        "bound"
    };
    json!({"mass_g":mass_g,"speed_m_s":speed,"circular_m_s":circular,
        "escape_m_s":circular*2_f64.sqrt(),"q":q,"periapsis_m":peri,
        "specific_energy_j_kg":0.5*speed*speed-mu/radius,"state":state})
}

struct Solution {
    source: SourceMorphology,
    run: BlowdownResult,
    quality: AccuracyEvidence,
    times: PhysicalMilestones,
}

fn simulate([volume, opening, cd, pressure]: [f64; 4]) -> Result<Solution, String> {
    if !(50.0..=200.).contains(&volume)
        || !(0.5..=2.).contains(&opening)
        || !(0.6..=0.9).contains(&cd)
        || !(350.0..=4200.).contains(&pressure)
    {
        return Err("expected 50..200 mL, 0.5..2 mm2, Cd 0.6..0.9, 350..4200 Pa".into());
    }
    let source = SourceMorphology {
        reservoir_volume_m3: volume * 1e-6,
        aperture_area_m2: opening * 1e-6,
        discharge_coefficient: cd,
        overpressure_pa: pressure,
        ..SourceMorphology::reference_pfft()
    };
    let config = source.to_blowdown_config()?;
    let opts = AccuracyOptions::new(1e-8, 0., 40000).map_err(|e| e.reason().to_owned())?;
    let (run, quality) = simulate_accurate(&config, opts).map_err(|e| e.to_string())?;
    if !quality.tolerance_satisfied || !quality.discharge_complete {
        return Err("incomplete bench run".into());
    }
    let times = compute_physical_milestones(&config, &run.samples).ok_or("no milestones")?;
    Ok(Solution {
        source,
        run,
        quality,
        times,
    })
}

/// Solve one case with volume (mL), fixed aperture (mm²), Cd and gauge pressure (Pa).
pub fn capture([volume, opening, cd, pressure]: [f64; 4]) -> Result<Capture, String> {
    capture_inner([volume, opening, cd, pressure], None, true, None)
}

/// Typed live-bench summary for terminal UI and desktop bridges (no JSON reparsing needed).
#[derive(Debug, Clone, PartialEq)]
pub struct BenchSummary {
    /// Caller run identifier echoed from `BenchRequest`.
    pub run_id: u64,
    /// Full blowdown equalization time (s), matching `QuickRunReport::accurate_elapsed_s`.
    pub elapsed_s: f64,
    /// 99% excess-mass blowdown duration (s).
    pub t99_s: f64,
    /// Uncoupled first-mass spring scale (Hz), matching `QuickRunReport::oscillator.fundamental_flutter_hz`.
    pub fundamental_flutter_hz: f64,
    /// Lower damped coupled-valve modal frequency (Hz).
    pub lower_damped_hz: f64,
    /// 4x oversampled BS.1770-5 intersample true peak (dBFS).
    pub intersample_true_peak_dbfs: f64,
    /// 64-character SHA-256 digest of the canonical capture report.
    pub record_sha256: String,
    /// Chamber volume (mL).
    pub volume_ml: f64,
    /// Opening area (mm²).
    pub area_mm2: f64,
    /// Discharge coefficient.
    pub cd: f64,
    /// Gauge overpressure (Pa).
    pub overpressure_pa: f64,
    /// Normalized discharge sparkline samples in `[0, 1]`.
    pub sparkline_samples: Vec<f64>,
}

/// Evaluate a cancellable live-bench point and return typed metrics without
/// requiring callers like `fart-tui` to depend on `serde_json`.
/// Uses `include_spectrum = false` so the display spectrogram is deferred until read.
pub fn summarize_cancellable(
    req: &BenchRequest,
    cancel: Option<&AtomicBool>,
) -> Result<BenchSummary, String> {
    let cap = capture_with_options(
        [req.volume_ml, req.area_mm2, req.cd, req.overpressure_pa],
        Some(req.run_id),
        false,
        cancel,
    )?;
    let doc: Value = serde_json::from_str(&cap.report).map_err(|e| e.to_string())?;
    let elapsed_s = doc["elapsed_s"].as_f64().ok_or("missing elapsed_s")?;
    let t99_s = doc["t99_s"].as_f64().ok_or("missing t99_s")?;
    let lower_damped_hz = doc["coupled_modes"]["lower_damped_hz"]
        .as_f64()
        .unwrap_or(0.0);
    let intersample_true_peak_dbfs = doc["intersample_true_peak_dbfs"].as_f64().unwrap_or(-144.0);
    let ref_m = SourceMorphology::reference_pfft();
    let fundamental_flutter_hz =
        (ref_m.stiffness_k1_n_m / ref_m.valve_mass_kg).sqrt() / std::f64::consts::TAU;
    let record_sha256 = doc["record_sha256"]
        .as_str()
        .ok_or("missing record_sha256")?
        .to_owned();
    let trace = doc["trace"].as_array().cloned().unwrap_or_default();
    let peak_q = trace
        .iter()
        .filter_map(|p| p.get(2).and_then(Value::as_f64))
        .fold(0.0_f64, f64::max);
    let sparkline_samples = if peak_q > 0.0 && !trace.is_empty() {
        (0..28)
            .map(|i| {
                let idx = i * (trace.len() - 1) / 27;
                let q = trace[idx].get(2).and_then(Value::as_f64).unwrap_or(0.0);
                (q / peak_q).clamp(0.0, 1.0)
            })
            .collect()
    } else {
        vec![0.0; 28]
    };
    Ok(BenchSummary {
        run_id: req.run_id,
        elapsed_s,
        t99_s,
        fundamental_flutter_hz,
        lower_damped_hz,
        intersample_true_peak_dbfs,
        record_sha256,
        volume_ml: req.volume_ml,
        area_mm2: req.area_mm2,
        cd: req.cd,
        overpressure_pa: req.overpressure_pa,
        sparkline_samples,
    })
}

/// Physics-only scalar bench row (~0.2-1.5 ms, skipping WAV encoding and spectrogram)
/// used by `fart batch`, worker `eval_batch`, and MCP `study_eval` (#117, #119).
#[derive(Debug, Clone, PartialEq)]
pub struct BenchScalarRow {
    /// Chamber volume (mL).
    pub volume_ml: f64,
    /// Opening area (mm²).
    pub area_mm2: f64,
    /// Discharge coefficient.
    pub cd: f64,
    /// Gauge overpressure (Pa).
    pub overpressure_pa: f64,
    /// 90% excess-mass blowdown duration (s).
    pub t90_s: f64,
    /// 99% excess-mass blowdown duration (s).
    pub t99_s: f64,
    /// Full blowdown equalization time (s).
    pub elapsed_s: f64,
    /// Releasable excess mass (kg).
    pub excess_kg: f64,
    /// Recoil impulse (N*s).
    pub impulse_ns: f64,
    /// Mass conservation residual (kg).
    pub mass_residual_kg: f64,
    /// Lower damped coupled-valve modal frequency (Hz).
    pub lower_damped_hz: f64,
    /// Canonical input key digest for row-level cache reuse.
    pub input_digest: String,
}

/// Canonical SHA-256 input key digest shared between `solve_bench_scalars`
/// and `batch` row caching.
pub fn bench_input_digest(inputs: [f64; 4]) -> Result<String, String> {
    let canon = to_canonical_json(&json!({
        "volume_ml": inputs[0],
        "area_mm2": inputs[1],
        "cd": inputs[2],
        "overpressure_pa": inputs[3],
    }))
    .map_err(|_| "canonicalize bench input failed".to_owned())?;
    Ok(sha256_hex(canon.as_bytes()))
}

/// Evaluate physics scalars only (no audio synthesis or Goertzel spectrogram).
pub fn solve_bench_scalars(
    [volume, opening, cd, pressure]: [f64; 4],
) -> Result<BenchScalarRow, String> {
    let Solution {
        source,
        run,
        quality: _,
        times,
    } = simulate([volume, opening, cd, pressure])?;
    let mu = source.valve_mass_kg.max(1e-7);
    let w1 = (source.stiffness_k1_n_m / mu).sqrt();
    let w2 = (source.stiffness_k2_n_m / mu).sqrt();
    let c1 = 2.0 * source.damping_ratio * w1 * mu;
    let c2 = 2.0 * source.damping_ratio * w2 * mu;
    let modes = fart_core::acoustics::compute_coupled_modes(
        mu,
        source.stiffness_k1_n_m,
        source.stiffness_k2_n_m,
        source.coupling_stiffness_n_m,
        c1,
        c2,
    );
    let input_digest = bench_input_digest([volume, opening, cd, pressure])?;
    Ok(BenchScalarRow {
        volume_ml: volume,
        area_mm2: opening,
        cd,
        overpressure_pa: pressure,
        t90_s: times.t_90_s.ok_or("missing t90")?,
        t99_s: times.t_99_s.ok_or("missing t99")?,
        elapsed_s: run.elapsed_s,
        excess_kg: times.releasable_excess_mass_kg,
        impulse_ns: run.recoil_impulse_n_s.abs(),
        mass_residual_kg: run.ledgers.mass_residual_kg,
        lower_damped_hz: modes.lower_damped_hz,
        input_digest,
    })
}

/// Cancellable live-bench evaluation (`run_id` echoed in JSON provenance when provided).
pub fn capture_cancellable(
    req: &BenchRequest,
    cancel: Option<&AtomicBool>,
) -> Result<Capture, String> {
    capture_with_options(
        [req.volume_ml, req.area_mm2, req.cd, req.overpressure_pa],
        Some(req.run_id),
        true,
        cancel,
    )
}

/// Evaluate one bench setting with explicit projection-on-read control for `spectrum_dbfs_plus_80`.
pub fn capture_with_options(
    inputs: [f64; 4],
    run_id: Option<u64>,
    include_spectrum: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Capture, String> {
    capture_inner(inputs, run_id, include_spectrum, cancel)
}

fn check_cancelled(cancel: Option<&AtomicBool>) -> Result<(), String> {
    if cancel.is_some_and(|flag| flag.load(Ordering::Acquire)) {
        return Err("cancelled".to_owned());
    }
    Ok(())
}

fn capture_inner(
    [volume, opening, cd, pressure]: [f64; 4],
    run_id: Option<u64>,
    include_spectrum: bool,
    cancel: Option<&AtomicBool>,
) -> Result<Capture, String> {
    check_cancelled(cancel)?;
    let Solution {
        source,
        run,
        quality,
        times,
    } = simulate([volume, opening, cd, pressure])?;
    check_cancelled(cancel)?;
    let audio = synthesize_procedural_audio(&source, AudioRenderMode::PhysicalAcoustics, 48000)?;
    check_cancelled(cancel)?;
    let trace: Vec<_> = run
        .samples
        .iter()
        .map(|s| {
            [
                s.time_s,
                s.pressure_pa - source.ambient_pressure_pa,
                s.mass_flow_kg_per_s,
                s.thrust_n,
            ]
        })
        .collect();
    let impulse = run.recoil_impulse_n_s.abs();
    let masses = [1., 2., 3., 4., 5., 6., 8., 10., 15., 20.];
    let flights: Vec<_> = masses.into_iter().map(|m| flight(impulse, m)).collect();
    let assisted: Vec<_> = masses
        .into_iter()
        .map(|m| flight(impulse + 0.005 * m * 0.001, m))
        .collect();
    let mut record = json!({"schema":"fart.bench/v1","volume_ml":volume,"area_mm2":opening,"cd":cd,"overpressure_pa":pressure,
        "temperature_k":source.ambient_temperature_k,"ambient_pa":source.ambient_pressure_pa,
        "closure":"rigid_isothermal","t90_s":times.t_90_s.ok_or("missing t90")?,"t99_s":times.t_99_s.ok_or("missing t99")?,
        "elapsed_s":run.elapsed_s,"excess_kg":times.releasable_excess_mass_kg,
        "impulse_ns":impulse,"jet_energy_j":audio.exterior.jet_kinetic_energy_j,
        "mass_residual_kg":run.ledgers.mass_residual_kg,"elapsed_error_estimate_s":quality.estimated_time_error_s,
        "trace_columns":["time_s","gauge_pa","flow_kg_s","thrust_n"],"trace":trace,
        "audio_mode":"normalized_synthesis","sample_rate_hz":48000,"samples":audio.samples.len(),
        "intersample_true_peak_dbfs":audio.listening.intersample_true_peak_dbfs,
        "aeroacoustics":{
            "sound_speed_m_s":audio.aeroacoustics.sound_speed_m_s,
            "retarded_delay_s":audio.aeroacoustics.retarded_delay_s,
            "helmholtz_ka":audio.aeroacoustics.helmholtz_ka,
            "classical_absorption_db_per_m":audio.aeroacoustics.classical_absorption_db_per_m,
            "monopole_rms_pa":audio.aeroacoustics.monopole_rms_pa,
            "dipole_rms_pa":audio.aeroacoustics.dipole_rms_pa,
            "quadrupole_scale_rms_pa":audio.aeroacoustics.quadrupole_scale_rms_pa
        },
        "mechanical_ledger":{
            "drive_work_j":audio.mechanical_ledger.drive_work_j,
            "viscous_dissipation_j":audio.mechanical_ledger.viscous_dissipation_j,
            "contact_dissipation_j":audio.mechanical_ledger.contact_dissipation_j,
            "energy_balance_residual_j":audio.mechanical_ledger.energy_balance_residual_j
        },
        "coupled_modes":{
            "lower_damped_hz":audio.modes.lower_damped_hz,
            "upper_damped_hz":audio.modes.upper_damped_hz,
            "lower_modal_damping_ratio":audio.modes.lower_modal_damping_ratio,
            "upper_modal_damping_ratio":audio.modes.upper_modal_damping_ratio
        },
        "wav_sha256":sha256_hex(&audio.wav_bytes)});
    if include_spectrum && let Some(obj) = record.as_object_mut() {
        obj.insert(
            "spectrum_dbfs_plus_80".to_owned(),
            json!(spectrum(&audio.wav_bytes[44..])),
        );
    }
    record["record_sha256"] = json!(sha256_hex(record.to_string().as_bytes()));
    record["fictional_orbit"] = json!({"mu_m3_s2":0.001,"launch_radius_m":20,"body_radius_m":10,"cases":flights,
        "assist_m_s":0.005,"assisted":assisted});
    // Uniform spheres, U = 3 mu²/(5 G R). This is an energy comparison only.
    let binding = |mu: f64, r: f64| 3. * mu.powi(2) / (5. * 6.67430e-11 * r);
    record["scale_j"] = json!({
        "jet":audio.exterior.jet_kinetic_energy_j,
        "kick_4g":impulse.powi(2)/(2.*0.004),
        "escape_4g":0.004*0.001/20.,
        "lift_1kg_1m":9.80665,
        "moon_binding":binding(0.001,10.),
        "planet_binding":binding(4e14,6.4e6)
    });
    if let Some(id) = run_id {
        record["run_id"] = json!(id);
    }
    Ok(Capture {
        report: record.to_string(),
        wav: audio.wav_bytes,
    })
}

/// Run the Wave 3 moving-boundary bellows solver with explicit `p dV` boundary
/// work and closed first-law energy ledgers (`fart.bench.bellows/v1`).
pub fn bellows_report(req: &BellowsRequest) -> Result<String, String> {
    let closure = match req.closure.as_str() {
        "isothermal" => Closure::RigidIsothermal,
        "adiabatic" => Closure::RigidAdiabatic,
        _ => return Err("closure must be 'isothermal' or 'adiabatic'".to_owned()),
    };
    let trajectory = match req.trajectory.as_str() {
        "rigid" => VolumeTrajectory::Rigid,
        "linear" => VolumeTrajectory::LinearSqueeze {
            final_volume_m3: req.final_volume_ml * 1e-6,
            squeeze_duration_s: req.squeeze_duration_s,
        },
        "cosine" => VolumeTrajectory::SmoothCosineSqueeze {
            final_volume_m3: req.final_volume_ml * 1e-6,
            squeeze_duration_s: req.squeeze_duration_s,
        },
        _ => return Err("trajectory must be 'rigid', 'linear', or 'cosine'".to_owned()),
    };
    let rest_area = Area::new(req.area_mm2 * 1e-6).map_err(|e| e.reason().to_owned())?;
    if !req.compliance_mm2_per_kpa.is_finite() || !req.max_area_mm2.is_finite() {
        return Err("compliance_mm2_per_kpa and max_area_mm2 must be finite".to_owned());
    }
    let area_law = if req.compliance_mm2_per_kpa > 0.0 {
        if !req.max_area_mm2.is_finite() || req.max_area_mm2 <= req.area_mm2 {
            return Err(
                "compliant outlet (--compliance > 0) requires --max-area strictly greater than area_mm2"
                    .to_owned(),
            );
        }
        let comp = AreaCompliance::new(req.compliance_mm2_per_kpa * 1e-9)
            .map_err(|e| e.reason().to_owned())?;
        let max_a = Area::new(req.max_area_mm2 * 1e-6).map_err(|e| e.reason().to_owned())?;
        AreaLaw::linear_compliance(rest_area, comp, max_a).map_err(|e| e.reason().to_owned())?
    } else if req.compliance_mm2_per_kpa == 0.0 {
        AreaLaw::prescribed(rest_area)
    } else {
        return Err("compliance_mm2_per_kpa must be non-negative".to_owned());
    };
    let cd = DischargeCoefficient::new(req.cd).map_err(|e| e.reason().to_owned())?;
    let cfg = BellowsConfig {
        initial_volume_m3: req.initial_volume_ml * 1e-6,
        initial_overpressure_pa: req.overpressure_pa,
        ambient_pressure_pa: 101_325.0,
        initial_temperature_k: 293.15,
        gas_constant_j_per_kg_k: 287.05,
        heat_cv_j_per_kg_k: 717.625,
        closure,
        area_law,
        discharge_coefficient: cd,
        trajectory,
        max_duration_s: req.max_duration_s,
        steps: req.steps,
    };
    let (res, refinement_json) = if req.verify {
        let rep = verify_bellows_refinement(&cfg)?;
        let ref_val = json!({
            "coarse_steps": rep.coarse_steps,
            "fine_steps": rep.fine_steps,
            "emitted_mass_diff_kg": rep.emitted_mass_diff_kg,
            "boundary_work_diff_j": rep.boundary_work_diff_j,
            "elapsed_diff_s": rep.elapsed_diff_s,
            "fine_energy_residual_j": rep.fine_energy_residual_j
        });
        (rep.fine_result, Some(ref_val))
    } else {
        (simulate_bellows(&cfg)?, None)
    };
    let mut doc = json!({
        "schema": "fart.bench.bellows/v1",
        "model_id": res.model_id,
        "trajectory": res.trajectory_kind,
        "closure": res.closure_name,
        "initial_volume_ml": req.initial_volume_ml,
        "final_volume_ml": if matches!(trajectory, VolumeTrajectory::Rigid) { req.initial_volume_ml } else { req.final_volume_ml },
        "initial_mass_kg": res.initial_mass_kg,
        "final_mass_kg": res.final_mass_kg,
        "emitted_mass_kg": res.emitted_mass_kg,
        "emitted_ambient_equivalent_ml": res.emitted_ambient_equivalent_ml,
        "analytical_isothermal_identity_ml": res.analytical_isothermal_identity_ml,
        "boundary_work_j": res.boundary_work_j,
        "enthalpy_out_j": res.enthalpy_out_j,
        "heat_in_j": res.heat_in_j,
        "initial_internal_energy_j": res.initial_internal_energy_j,
        "final_internal_energy_j": res.final_internal_energy_j,
        "energy_residual_j": res.energy_residual_j,
        "mass_residual_kg": res.mass_residual_kg,
        "peak_pressure_pa": res.peak_pressure_pa,
        "peak_temperature_k": res.peak_temperature_k,
        "peak_mass_flow_kg_per_s": res.peak_mass_flow_kg_per_s,
        "recoil_impulse_n_s": res.recoil_impulse_n_s,
        "elapsed_s": res.elapsed_s,
        "equalized": res.equalized,
        "refinement": refinement_json,
        "sample_count": res.samples.len(),
        "scope": "Moving-boundary calorically perfect ideal-gas bellows with explicit p dV work; no biological tissue calibration."
    });
    doc["record_sha256"] = json!(sha256_hex(doc.to_string().as_bytes()));
    Ok(doc.to_string())
}

fn spectrum_to_json(source_label: &str, wav_sha256: &str, a: &SpectrumAnalysis) -> String {
    let peaks: Vec<Value> = a
        .top_peaks
        .iter()
        .map(|&(freq, psd, db_rel)| {
            json!({
                "frequency_hz": freq,
                "psd_per_hz": psd,
                "db_re_peak": db_rel,
                "level_dbfs_per_hz": 10.0 * psd.max(1e-30).log10()
            })
        })
        .collect();
    let mut doc = json!({
        "schema": "fart.bench.spectrum/v1",
        "source": source_label,
        "wav_sha256": wav_sha256,
        "sample_rate_hz": a.sample_rate_hz,
        "sample_count": a.sample_count,
        "bin_spacing_hz": a.bin_spacing_hz,
        "discrete_peak_dbfs": a.discrete_peak_dbfs,
        "true_peak_4x_dbfs": a.true_peak_4x_dbfs,
        "rms_dbfs": a.rms_dbfs,
        "dominant_bin_hz": a.dominant_bin_hz,
        "interpolated_peak_hz": a.interpolated_peak_hz,
        "peak_psd_per_hz": a.peak_psd_per_hz,
        "centroid_hz": a.centroid_hz,
        "bandwidth_hz": a.bandwidth_hz,
        "rolloff_85_hz": a.rolloff_85_hz,
        "spectral_flatness": a.spectral_flatness,
        "harmonic_to_noise_db": a.harmonic_to_noise_db,
        "time_domain_windowed_power": a.time_domain_windowed_power,
        "frequency_domain_power": a.frequency_domain_power,
        "parseval_relative_error": a.parseval_relative_error,
        "top_peaks": peaks,
        "window": "periodic_hann",
        "true_peak_method": "4x_polyphase_48tap_blackman_harris_sinc_itu_bs1770_5"
    });
    doc["record_sha256"] = json!(sha256_hex(doc.to_string().as_bytes()));
    doc.to_string()
}

/// Analyze a bench setting's synthesized audio with exact Bluestein/radix-2 PSD
/// and 4x oversampled ITU-R BS.1770-5 Annex 2 intersample true-peak metering.
pub fn spectrum_from_bench(values: [f64; 4]) -> Result<String, String> {
    let cap = capture(values)?;
    let (sr, samples) = decode_wav_pcm16(&cap.wav)?;
    let analysis = analyze_spectrum(&samples, sr)?;
    let wav_hash = sha256_hex(&cap.wav);
    let label = format!(
        "bench {} {} {} {}",
        values[0], values[1], values[2], values[3]
    );
    Ok(spectrum_to_json(&label, &wav_hash, &analysis))
}

/// Analyze an arbitrary mono PCM16 WAV payload with exact Parseval-checked PSD
/// and 4x oversampled intersample true-peak metering.
pub fn spectrum_from_wav(wav_bytes: &[u8]) -> Result<String, String> {
    if wav_bytes.len() > 16 * 1024 * 1024 {
        return Err("WAV input exceeds 16 MiB limit".to_owned());
    }
    let (sr, samples) = decode_wav_pcm16(wav_bytes)?;
    let analysis = analyze_spectrum(&samples, sr)?;
    let wav_hash = sha256_hex(wav_bytes);
    Ok(spectrum_to_json("wav_input", &wav_hash, &analysis))
}

/// Run the Wave 4 four-clock Cholesky/QR/SVD identifiability and GUM uncertainty
/// analyzer on a bounded JSON payload (`fart.bench.fit/v1`).
pub fn fit_four_clock_json(raw_json: &str) -> Result<String, String> {
    if raw_json.len() > 64 * 1024 {
        return Err("fit input exceeds 64 KiB limit".to_owned());
    }
    let val = crate::json::document(raw_json.as_bytes(), crate::json::Limits::COMMAND)
        .map_err(|d| format!("invalid JSON fit payload: {}", d.reason_code))?;
    let Some(root_obj) = val.as_object() else {
        return Err("fit payload must be a JSON object".to_owned());
    };
    for k in root_obj.keys() {
        if !matches!(
            k.as_str(),
            "observations" | "covariance_log_t" | "rel_input_sigma" | "contrast_vector"
        ) {
            return Err("unknown field in fit payload".to_owned());
        }
    }
    let obs_arr = root_obj
        .get("observations")
        .and_then(Value::as_array)
        .ok_or("missing 'observations' array")?;
    let mut observations = Vec::with_capacity(obs_arr.len());
    for (idx, item) in obs_arr.iter().enumerate() {
        let obj = item
            .as_object()
            .ok_or_else(|| format!("observations[{idx}] must be an object"))?;
        let req_f = |k: &str| -> Result<f64, String> {
            obj.get(k)
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("observations[{idx}].{k} missing or non-numeric"))
        };
        let opt_f = |k: &str, default: f64| -> Result<f64, String> {
            match obj.get(k) {
                None => Ok(default),
                Some(v) => v
                    .as_f64()
                    .ok_or_else(|| format!("observations[{idx}].{k} must be numeric")),
            }
        };
        observations.push(FourClockObservation {
            volume_m3: req_f("volume_ml")? * 1e-6,
            area_m2: req_f("area_mm2")? * 1e-6,
            cd: req_f("cd")?,
            overpressure_pa: req_f("overpressure_pa")?,
            ambient_pressure_pa: opt_f("ambient_pa", 101_325.0)?,
            temperature_k: opt_f("temperature_k", 293.15)?,
            observed_t99_s: req_f("observed_t99_s")?,
            sigma_t99_s: req_f("sigma_t99_s")?,
        });
    }
    let covariance_log_t = if let Some(cov_val) = root_obj.get("covariance_log_t") {
        let rows = cov_val
            .as_array()
            .ok_or("covariance_log_t must be a 2D array")?;
        let mut mat = Vec::with_capacity(rows.len());
        for row in rows {
            let arr = row
                .as_array()
                .ok_or("covariance_log_t row must be an array")?;
            let mut r = Vec::with_capacity(arr.len());
            for cell in arr {
                r.push(
                    cell.as_f64()
                        .ok_or("covariance_log_t entries must be numeric")?,
                );
            }
            mat.push(r);
        }
        Some(mat)
    } else {
        None
    };
    let mut rel_input_sigma = [0.0_f64; 4];
    if let Some(rel_val) = root_obj.get("rel_input_sigma") {
        let arr = rel_val
            .as_array()
            .ok_or("rel_input_sigma must be a 4-element array [V, A, Cd, dp]")?;
        if arr.len() != 4 {
            return Err("rel_input_sigma must have exactly 4 entries [V, A, Cd, dp]".to_owned());
        }
        for (i, v) in arr.iter().enumerate() {
            rel_input_sigma[i] = v
                .as_f64()
                .ok_or("rel_input_sigma entries must be numeric")?;
        }
    }
    let contrast_vector = if let Some(c_val) = root_obj.get("contrast_vector") {
        let arr = c_val.as_array().ok_or("contrast_vector must be an array")?;
        let mut h = Vec::with_capacity(arr.len());
        for v in arr {
            h.push(
                v.as_f64()
                    .ok_or("contrast_vector entries must be numeric")?,
            );
        }
        Some(h)
    } else {
        None
    };

    let rep = analyze_four_clock(&IdentifiabilityRequest {
        observations,
        covariance_log_t,
        rel_input_sigma,
        contrast_vector,
    })?;
    let finite_or_inf = |x: f64| {
        if x.is_finite() {
            json!(x)
        } else {
            json!("infinite")
        }
    };
    let basis_json = |b: &fart_core::identifiability::BasisIdentifiability| {
        json!({
            "parameter_names": b.parameter_names,
            "singular_values": b.singular_values,
            "condition_number": finite_or_inf(b.condition_number),
            "numerical_rank": b.numerical_rank,
            "null_space_vectors": b.null_space_vectors
        })
    };
    let mut doc = json!({
        "schema": "fart.bench.fit/v1",
        "analysis_id": rep.analysis_id,
        "observation_count": rep.observation_count,
        "modeled_t99_s": rep.modeled_t99_s,
        "log_time_residuals": rep.log_time_residuals,
        "whitened_chi2": finite_or_inf(rep.whitened_chi2),
        "full_log_jacobian": rep.full_log_jacobian,
        "full_basis": basis_json(&rep.full_basis),
        "reduced_basis": basis_json(&rep.reduced_basis),
        "flat_conductance_manifold_detected": rep.flat_conductance_manifold_detected,
        "gum_propagated_t99_sigma_s": rep.gum_propagated_t99_sigma_s,
        "fitted_conductance_multiplier": finite_or_inf(rep.fitted_conductance_multiplier),
        "fitted_conductance_rel_sigma": finite_or_inf(rep.fitted_conductance_rel_sigma),
        "post_fit_chi2": finite_or_inf(rep.post_fit_chi2),
        "contrast_delta_chi2": rep.contrast_delta_chi2.map(finite_or_inf),
        "scope_note": rep.scope_note
    });
    doc["record_sha256"] = json!(sha256_hex(doc.to_string().as_bytes()));
    Ok(doc.to_string())
}

/// Compute the bounded mission answer key offline. Each list stores candidate
/// indices for a pin in the same row-major grid as the native display.
pub fn missions() -> Result<String, String> {
    let axes: [&[f64]; 4] = [
        &[50., 75., 100., 125., 150., 175., 200.],
        &[0.5, 0.75, 0.9, 1., 1.2, 1.5, 2.],
        &[0.6, 0.7, 0.8, 0.9],
        &[350., 930., 2000., 4200.],
    ];
    let mut rows = Vec::new();
    for &v in axes[0] {
        for &a in axes[1] {
            for &cd in axes[2] {
                for &p in axes[3] {
                    let sol = simulate([v, a, cd, p])?;
                    let flow = sol
                        .run
                        .samples
                        .first()
                        .ok_or("missing flow")?
                        .mass_flow_kg_per_s;
                    rows.push(([v, a, cd, p], sol.times.t_99_s.ok_or("missing t99")?, flow));
                }
            }
        }
    }
    let mut last = Vec::new();
    let mut photo = vec![Vec::new(); rows.len()];
    let mut alibi = vec![Vec::new(); rows.len()];
    for (i, &(pin, t0, f0)) in rows.iter().enumerate() {
        if (0.078..=0.080).contains(&t0) {
            last.push(i);
        }
        for (j, &(trial, t, f)) in rows.iter().enumerate() {
            if trial[3] != pin[3] {
                continue;
            }
            let gap = (t - t0).abs();
            let change = (f / f0 - 1.).abs();
            if gap <= 0.001 && change >= 0.25 - 1e-9 {
                photo[i].push(j);
            }
            if gap < 1e-6 && change < 1e-5 && trial[1] != pin[1] && trial[2] != pin[2] {
                alibi[i].push(j);
            }
        }
    }
    Ok(json!({"schema":"fart.bench.missions/v1","axes":axes,"rows":rows,"last":last,"photo":photo,"alibi":alibi}).to_string())
}

/// Evaluate seeded Sobol first-order/total-order indices and Kucherenko-Song DGSM screening (`#102`).
pub fn sobol_sensitivity_json(
    observable_name: &str,
    base_samples_n: usize,
    seed: u64,
) -> Result<String, String> {
    let obs = fart_core::sensitivity::SobolObservable::parse(observable_name)?;
    let rep = fart_core::sensitivity::analyze_builtin_sobol(obs, base_samples_n, seed)?;
    let rows: Vec<Value> = rep
        .indices
        .iter()
        .map(|e| {
            json!({
                "parameter": e.parameter,
                "first_order_s": e.first_order_s,
                "first_order_ci_95": [e.first_order_ci_95.0, e.first_order_ci_95.1],
                "total_order_st": e.total_order_st,
                "total_order_ci_95": [e.total_order_ci_95.0, e.total_order_ci_95.1],
                "interaction_st_minus_s": e.interaction_st_minus_s,
                "dgsm_nu": e.dgsm_nu,
                "dgsm_upper_bound": e.dgsm_upper_bound
            })
        })
        .collect();
    Ok(json!({
        "schema": "fart.sobol-sensitivity/v1",
        "observable": rep.observable,
        "unit": rep.unit,
        "base_samples_n": rep.base_samples_n,
        "total_evaluations": rep.total_evaluations,
        "seed": rep.seed,
        "mean": rep.mean,
        "variance": rep.variance,
        "sum_first_order": rep.sum_first_order,
        "sum_total_order": rep.sum_total_order,
        "indices": rows,
        "identifiability_note": rep.identifiability_note
    })
    .to_string())
}

/// Render Sobol global sensitivity indices in CSV format.
pub fn sobol_sensitivity_csv(
    observable_name: &str,
    base_samples_n: usize,
    seed: u64,
) -> Result<String, String> {
    let obs = fart_core::sensitivity::SobolObservable::parse(observable_name)?;
    let rep = fart_core::sensitivity::analyze_builtin_sobol(obs, base_samples_n, seed)?;
    let mut out = format!(
        "# observable={},unit={},N={},total_evals={},seed={},mean={:.6e},variance={:.6e}\n\
         parameter,first_order_s,ci95_s_lo,ci95_s_hi,total_order_st,ci95_st_lo,ci95_st_hi,interaction_st_minus_s,dgsm_nu,dgsm_upper_bound\n",
        rep.observable,
        rep.unit,
        rep.base_samples_n,
        rep.total_evaluations,
        rep.seed,
        rep.mean,
        rep.variance
    );
    for e in &rep.indices {
        out.push_str(&format!(
            "{},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6},{:.6e},{:.6e}\n",
            e.parameter,
            e.first_order_s,
            e.first_order_ci_95.0,
            e.first_order_ci_95.1,
            e.total_order_st,
            e.total_order_ci_95.0,
            e.total_order_ci_95.1,
            e.interaction_st_minus_s,
            e.dgsm_nu,
            e.dgsm_upper_bound
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spectrum_recovers_half_scale_tone_and_silence() {
        let pcm: Vec<_> = (0..4800)
            .flat_map(|i| {
                ((16384. * (TAU * 500. * i as f64 / 48000.).sin()).round() as i16).to_le_bytes()
            })
            .collect();
        let bins = spectrum(&pcm);
        let middle = &bins[48 * 64..49 * 64];
        assert_eq!(middle[15], 74);
        assert_eq!(middle[14], 68);
        assert_eq!(middle[16], 68);
        assert_eq!(spectrum(&[0; 128]), vec![0; 6144]);
    }
    #[test]
    fn circular_contact_and_escape() {
        let j = (0.001_f64 / 20.).sqrt() * 0.004;
        for (ratio, state) in [
            (0.5, "contact"),
            (0.9, "bound"),
            (1., "ring"),
            (1.3, "bound"),
            (1.42, "escape"),
        ] {
            assert_eq!(flight(j * ratio, 4.)["state"], state);
        }
    }
}
