//! A fictional two-element reed in an idealized terrestrial atmosphere.
//! The slow reservoir clock and faster forced radiator are one-way coupled.
use crate::{agent_play::sha256_hex, bench::Capture};
use fart_core::{
    acoustics::{
        AudioRenderMode, CoupledSynthesisOptions, SourceMorphology, synthesize_coupled_traced,
    },
    blowdown::simulate_accurate,
    diagnostics::compute_physical_milestones,
    mixture::{FlatusMixtureSpec, evaluate_flatus_mixture},
    valve_fsi::FletcherClass,
    wet_interface::WetFilmParams,
};
use fart_domain::blowdown::AccuracyOptions;
use serde_json::{Value, json};
use std::f64::consts::TAU;

/// Volume, resting opening, excess pressure, moving mass, stiffness, damping and height.
pub const DEFAULT: [f64; 7] = [200., 1., 930., 150., 72., 0.025, 0.];
const FIELDS: [(&str, f64, f64); 7] = [
    ("volume_ml", 50., 400.),
    ("area_mm2", 0.5, 2.),
    ("gauge_pa", 350., 2400.),
    ("mass_mg", 50., 350.),
    ("stiffness_n_m", 30., 150.),
    ("damping", 0.015, 0.2),
    ("height_m", 0., 9000.),
];

/// Read-only MCP discovery. No filesystem or provider arguments.
pub fn tool() -> Value {
    let mut props = json!({});
    for (i, (key, min, max)) in FIELDS.iter().enumerate() {
        props[*key] = json!({"type":"number","minimum":min,"maximum":max,"default":DEFAULT[i]});
    }
    props["include_audio"] = json!({"type":"boolean","default":false,"description":"Return normalized mono PCM16 as a WAV audio block."});
    json!({"name":"valve_design","description":"Simulate an air chamber and two driven valve masses. Returns modes, timing, audio hash, and CLI replay. Fictional, no biological calibration.",
        "inputSchema":{"type":"object","properties":props,"additionalProperties":false}})
}

/// Return a compact summary with reproducible arguments. Never accept a write path.
pub fn inspect(args: &serde_json::Map<String, Value>) -> Result<Value, String> {
    let mut values = DEFAULT;
    let mut audio = false;
    for (key, val) in args {
        if key == "include_audio" {
            audio = val.as_bool().ok_or("expected boolean")?;
            continue;
        }
        let i = FIELDS
            .iter()
            .position(|(k, _, _)| k == key)
            .ok_or("unknown parameter")?;
        values[i] = val.as_f64().ok_or("expected numeric value")?;
    }
    let clip = capture(values)?;
    let mut report: Value = serde_json::from_str(&clip.report).map_err(|e| e.to_string())?;
    report
        .as_object_mut()
        .ok_or("missing report")?
        .remove("displacements_um");
    let mut content = vec![json!({"type":"text","text":report.to_string()})];
    if audio {
        content.push(json!({"type":"audio","mimeType":"audio/wav","data":base64(&clip.wav)}));
    }
    Ok(json!({"content":content}))
}

// RFC 4648, standard padded alphabet. Only used for bounded generated audio.
fn base64(bytes: &[u8]) -> String {
    let digits = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(4 * bytes.len().div_ceil(3));
    for group in bytes.chunks(3) {
        let bits = u32::from_be_bytes([
            0,
            group[0],
            *group.get(1).unwrap_or(&0),
            *group.get(2).unwrap_or(&0),
        ]);
        for i in 0..4 {
            out.push(if i > group.len() {
                '='
            } else {
                digits[((bits >> (18 - 6 * i)) & 63) as usize] as char
            });
        }
    }
    out
}

/// Optional physical configuration flags for Designer coupled FSI runs.
#[derive(Clone, Debug, PartialEq)]
pub struct DesignerOptions {
    /// Optional gas preset name (`air`, `flatus-mixture`, `flatus-dry`, `suarez`, etc.).
    pub gas_profile: Option<String>,
    /// Optional relative humidity override (`0..=1`).
    pub relative_humidity: Option<f64>,
    /// Thin mucus film thickness on each surface in micrometres (`0.0` = dry bit-exact).
    pub film_thickness_um: f64,
    /// Film dynamic viscosity in Pa*s (`0.012` default when wet).
    pub film_viscosity_pa_s: f64,
    /// Fletcher `(sigma1, sigma2)` valve orientation (`sideways`, `outward`, `inward`).
    pub fletcher_class: String,
    /// Explicit opt-in to legacy sinusoidal forcing (`designer.driven-reed/v1`).
    pub legacy_sine: bool,
}

impl Default for DesignerOptions {
    fn default() -> Self {
        Self {
            gas_profile: None,
            relative_humidity: None,
            film_thickness_um: 0.0,
            film_viscosity_pa_s: 0.012,
            fletcher_class: "sideways".to_owned(),
            legacy_sine: false,
        }
    }
}

/// Sample the same trajectory used to render PCM using coupled FSI by default. Limits bound both CPU and clip duration.
pub fn capture(values: [f64; 7]) -> Result<Capture, String> {
    capture_with_options(values, &DesignerOptions::default())
}

/// Sample the Designer trajectory with configurable gas mixture, wet film, Fletcher class, or opt-in legacy sine.
pub fn capture_with_options(
    values: [f64; 7],
    options: &DesignerOptions,
) -> Result<Capture, String> {
    for ((key, min, max), x) in FIELDS.into_iter().zip(values) {
        if !(min..=max).contains(&x) {
            return Err(format!("{key} outside {min}..{max}"));
        }
    }
    if !(options.film_thickness_um.is_finite() && options.film_thickness_um >= 0.0) {
        return Err("film_thickness_um must be finite and >= 0".to_owned());
    }
    let fletcher = FletcherClass::parse(&options.fletcher_class)?;
    let [v, a, p, m, k, z, h] = values;
    let temp = 288.15 - 0.0065 * h;
    let ambient = 101325. * (temp / 288.15).powf(9.80665 / (287.05 * 0.0065));
    let mut source = SourceMorphology {
        reservoir_volume_m3: v * 1e-6,
        aperture_area_m2: a * 1e-6,
        overpressure_pa: p,
        valve_mass_kg: m * 1e-6,
        stiffness_k1_n_m: k,
        stiffness_k2_n_m: k * 8. / 9.,
        coupling_stiffness_n_m: k * 7. / 18.,
        damping_ratio: z,
        ambient_pressure_pa: ambient,
        ambient_temperature_k: temp,
        ambient_density_kg_m3: ambient / (287.05 * temp),
        pressure_area_m2: 3.5e-5,
        ..SourceMorphology::reference_pfft()
    };
    let gas_json = if options.gas_profile.is_some() || options.relative_humidity.is_some() {
        let gname = options.gas_profile.as_deref().unwrap_or("dry-air");
        let mut gspec = FlatusMixtureSpec::from_preset_name(gname)?;
        if let Some(rh) = options.relative_humidity {
            gspec.relative_humidity = rh;
        }
        gspec.pressure_pa = ambient + p;
        let gst = evaluate_flatus_mixture(&gspec)?;
        source.gas_constant_j_kg_k = gst.specific_gas_constant_j_kg_k;
        source.gamma = gst.gamma;
        source.dynamic_viscosity_pa_s = gst.dynamic_viscosity_pa_s;
        source.ambient_temperature_k = gst.temperature_k;
        source.ambient_density_kg_m3 =
            ambient / (gst.specific_gas_constant_j_kg_k * gst.temperature_k);
        Some(json!({
            "profile_id": gst.profile_id,
            "provenance": gst.provenance,
            "molar_mass_g_mol": gst.molar_mass_g_mol,
            "gamma": gst.gamma,
            "sound_speed_m_s": gst.sound_speed_m_s
        }))
    } else {
        None
    };

    let wet_film = if options.film_thickness_um > 0.0 {
        let mut wf = WetFilmParams::mucosal_teaching_default(0.005, 0.002);
        wf.film_thickness_m = options.film_thickness_um * 1.0e-6;
        wf.film_viscosity_pa_s = options.film_viscosity_pa_s;
        wf.rupture_gap_m = 6.0 * wf.film_thickness_m;
        wf
    } else {
        WetFilmParams::dry()
    };

    let cfg = source.to_blowdown_config()?;
    let opts = AccuracyOptions::new(1e-8, 0., 40000).map_err(|e| e.reason().to_string())?;
    let (run, check) = simulate_accurate(&cfg, opts).map_err(|e| e.to_string())?;
    if !check.tolerance_satisfied || !check.discharge_complete || run.elapsed_s > 4. {
        return Err("unresolved release".into());
    }
    let t99 = compute_physical_milestones(&cfg, &run.samples)
        .and_then(|t| t.t_99_s)
        .ok_or("missing t99")?;
    let mode =
        |s: f64| ((24. + s * 5. * 2_f64.sqrt()) * k / (18. * source.valve_mass_kg)).sqrt() / TAU;
    let modes = [mode(-1.), mode(1.)];
    let mut motion = Vec::new();
    let mut peak = 0_f64;
    let coupled_opts = CoupledSynthesisOptions {
        fletcher_class: fletcher,
        wet_film,
        starling_tube: None,
        legacy_sine_hz: if options.legacy_sine {
            Some(modes[0])
        } else {
            None
        },
        ..Default::default()
    };
    let audio = synthesize_coupled_traced(
        &source,
        AudioRenderMode::PhysicalAcoustics,
        48000,
        &coupled_opts,
        |i, x, y| {
            peak = peak.max(x.abs()).max(y.abs());
            if i % 12 == 0 {
                motion.push([(x * 1e6).round() as i32, (y * 1e6).round() as i32]);
            }
        },
    )?;
    let jet = audio.exterior.jet_kinetic_energy_j;
    // Binding magnitude for an ideal uniform comparison sphere, not a damage model.
    let binding = 3. * (4e14_f64).powi(2) / (5. * 6.67430e-11 * 6.4e6);
    let replay = format!("fart bench design {v} {a} {p} {m} {k} {z} {h}");
    let flow = run
        .samples
        .first()
        .ok_or("missing initial sample")?
        .mass_flow_kg_per_s;
    let released_ml = v * p / ambient;
    let mut doc = json!({"schema":"fart.valve/v1","inputs":values,"replay":replay,
        "initial_flow_kg_s":flow,"ambient_equivalent_ml":released_ml,
        "comparison":{"passage_mean_ml":107.0,"passage_sem_ml":8.1,"participants":16,"passages":87,
          "source":"doi:10.1136/gut.43.1.100 table 1","scope":"Study-specific volume scale only. Collection and model conditions differ.",
          "ideal_sweep_ml_at_local_conditions":(107.-released_ml).max(0.),
          "sweep_fits":107.<=v+released_ml},
        "temperature_k":source.ambient_temperature_k,"ambient_pa":ambient,"density_kg_m3":source.ambient_density_kg_m3,
        "slot_width_mm":5,"rest_gap_mm":a/5.,"pressure_area_mm2":35.0,"cd":0.8,
        "stiffness_n_m":[k,source.stiffness_k2_n_m,source.coupling_stiffness_n_m],
        "modes_hz":modes,"damped_modes_hz":[audio.modes.lower_damped_hz,audio.modes.upper_damped_hz],"drive_hz":modes[0],"radiator":audio.oscillator.model_id,"t99_s":t99,"impulse_ns":run.recoil_impulse_n_s.abs(),
        "jet_energy_j":jet,"sphere_binding_j":binding,"energy_gap_decades":if jet > 0.0 { (binding/jet).log10() } else { 0.0 },
        "mass_residual_kg":run.ledgers.mass_residual_kg,"peak_motion_um":peak*1e6,
        "intersample_true_peak_dbfs":audio.listening.intersample_true_peak_dbfs,
        "mechanical_ledger":{
            "drive_work_j":audio.mechanical_ledger.drive_work_j,
            "viscous_dissipation_j":audio.mechanical_ledger.viscous_dissipation_j,
            "contact_dissipation_j":audio.mechanical_ledger.contact_dissipation_j,
            "film_dissipation_j":audio.mechanical_ledger.film_dissipation_j,
            "adhesion_work_j":audio.mechanical_ledger.adhesion_work_j,
            "energy_balance_residual_j":audio.mechanical_ledger.energy_balance_residual_j
        },
        "aeroacoustics":{
            "sound_speed_m_s":audio.aeroacoustics.sound_speed_m_s,
            "retarded_delay_s":audio.aeroacoustics.retarded_delay_s,
            "helmholtz_ka":audio.aeroacoustics.helmholtz_ka,
            "classical_absorption_db_per_m":audio.aeroacoustics.classical_absorption_db_per_m,
            "monopole_rms_pa":audio.aeroacoustics.monopole_rms_pa,
            "dipole_rms_pa":audio.aeroacoustics.dipole_rms_pa,
            "quadrupole_scale_rms_pa":audio.aeroacoustics.quadrupole_scale_rms_pa
        },
        "summit_goal":h==8849. && (t99-0.106).abs()<=0.002 && (145.0..=155.).contains(&modes[0]),
        "samples":audio.samples.len(),"sample_rate_hz":48000,"wav_sha256":sha256_hex(&audio.wav_bytes),
        "motion_stride":12,"displacements_um":motion,
        "scope":"Simulated gas. Coupled FSI valve acoustics normalized digitally. No anatomy, propulsion or damage prediction."});
    doc["onset_pressure_pa"] = json!(audio.oscillator.onset_pressure_pa);
    doc["onset_frequency_hz"] = json!(audio.oscillator.onset_frequency_hz);
    doc["stability_verdict"] = json!(audio.oscillator.stability_verdict);
    doc["limit_cycle_amplitude_m"] = json!(audio.oscillator.limit_cycle_amplitude_m);
    doc["bifurcation_type"] = json!(audio.oscillator.bifurcation_type);
    doc["fletcher_class"] = json!(audio.oscillator.fletcher_class);
    doc["gas_mixture"] = json!(gas_json);
    doc["film_thickness_um"] = json!(wet_film.film_thickness_m * 1.0e6);
    doc["record_sha256"] = json!(sha256_hex(doc.to_string().as_bytes()));
    Ok(Capture {
        report: doc.to_string(),
        wav: audio.wav_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_audio_transport() {
        for (raw, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64(raw.as_bytes()), expected);
        }
        assert_eq!(base64(&[255, 255, 254]), "///+");
    }
}
