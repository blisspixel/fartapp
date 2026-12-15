//! One complete, bounded bench setting. Keep the invented flight rules separate.
use crate::agent_play::sha256_hex;
use fart_core::{
    acoustics::{AudioRenderMode, SourceMorphology, synthesize_procedural_audio},
    blowdown::{AccuracyEvidence, BlowdownResult, simulate_accurate},
    diagnostics::{PhysicalMilestones, compute_physical_milestones},
};
use fart_domain::blowdown::AccuracyOptions;
use serde_json::{Value, json};
use std::f64::consts::TAU;

/// The signed samples in this WAV are also the input to the spectral display.
pub struct Capture {
    /// Public report, SI unless indicated.
    pub report: String,
    /// Matched mono PCM16 file.
    pub wav: Vec<u8>,
}

// Centered, zero-padded Hann slices, 32 ms at 48 kHz. Goertzel evaluates
// exactly the first 64 positive DFT bins. One-sided coherent amplitude.
fn spectrum(pcm: &[u8]) -> Vec<u8> {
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
    let Solution {
        source,
        run,
        quality,
        times,
    } = simulate([volume, opening, cd, pressure])?;
    let audio = synthesize_procedural_audio(&source, AudioRenderMode::PhysicalAcoustics, 48000)?;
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
        "wav_sha256":sha256_hex(&audio.wav_bytes),"spectrum_dbfs_plus_80":spectrum(&audio.wav_bytes[44..])});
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
    Ok(Capture {
        report: record.to_string(),
        wav: audio.wav_bytes,
    })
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
