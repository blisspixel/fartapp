//! Service facades for Test-Stand Flow Visualization (`#105`) and the
//! Acoustic Measurement Lab (`#106`) with atomic no-clobber PNG export and
//! bounded AES69 SOFA HRIR table parsing.

use std::path::Path;

use fart_core::acoustics::{CoupledSynthesisOptions, SourceMorphology};
pub use fart_core::acoustics_lab::MAX_SOFA_JSON_BYTES;
use fart_core::acoustics_lab::{
    HrirEntry, HrtfTable, MicArrayConfig, SOFA_HRIR_JSON_SCHEMA, SplMapConfig,
    builtin_reference_hrtf_table, compute_spl_map, evaluate_planetary_propagation,
    render_binaural_hrtf_or_fallback, simulate_mic_array,
};
use fart_core::field::RiemannFlux;
use fart_core::flow_viz::{
    build_test_stand_replay, build_valve_pressure_topography, solve_field_schlieren,
};
use fart_core::png_encode::Colormap;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// Generate numerical schlieren (`fart field schlieren`) JSON + optional atomic PNG file.
pub fn field_schlieren_json(
    case_name: &str,
    cells: usize,
    flux: RiemannFlux,
    colormap_name: &str,
    png_out: Option<(&Path, bool)>,
    include_ascii: bool,
) -> Result<String, String> {
    let cmap = Colormap::parse(colormap_name)?;
    let res = solve_field_schlieren(case_name, cells, flux, cmap)?;
    if let Some((path, force)) = png_out {
        crate::artifact::write_artifact_atomic(path, &res.png_bytes, force)?;
    }
    let peaks: Vec<Value> = res
        .detected_peaks
        .iter()
        .map(|&(col, x, s)| json!({"cell_col": col, "x_norm": x, "schlieren": s}))
        .collect();
    let mut doc = json!({
        "schema": res.schema,
        "case": res.case_name,
        "flux": res.flux,
        "nx": res.nx,
        "ny": res.ny,
        "time_s": res.time_s,
        "max_gradient": res.max_gradient,
        "peak_gradient_col": res.peak_gradient_col,
        "peak_gradient_x": res.peak_gradient_x,
        "detected_peaks": peaks,
        "colormap": res.colormap.as_str(),
        "png_bytes": res.png_bytes.len(),
        "png_sha256": sha256_hex(&res.png_bytes),
        "feature_provenance": res.feature_provenance
    });
    if include_ascii {
        doc["ascii_preview"] = json!(res.ascii_preview);
    }
    Ok(doc.to_string())
}

/// Build synchronized test-stand replay bundle (`fart field replay`).
pub fn field_replay_json(frame_count: usize, legacy_sine: bool) -> Result<String, String> {
    let morph = SourceMorphology::reference_pfft();
    let opts = CoupledSynthesisOptions {
        legacy_sine_hz: if legacy_sine { Some(106.9) } else { None },
        ..Default::default()
    };
    let rep = build_test_stand_replay(&morph, &opts, frame_count)?;
    let frames: Vec<Value> = rep
        .frames
        .iter()
        .map(|f| {
            json!({
                "sample_index": f.sample_index,
                "time_s": f.time_s,
                "reservoir_pressure_pa": f.reservoir_pressure_pa,
                "mass_flow_kg_s": f.mass_flow_kg_s,
                "x1_um": f.x1_um,
                "x2_um": f.x2_um,
                "gap_um": f.gap_um,
                "audio_sample": f.audio_sample
            })
        })
        .collect();
    let mut trace_bytes = Vec::with_capacity(rep.raw_audio_samples.len() * 8);
    for &s in &rep.raw_audio_samples {
        trace_bytes.extend_from_slice(&s.to_le_bytes());
    }
    Ok(json!({
        "schema": rep.schema,
        "radiator": rep.radiator_model,
        "sample_rate_hz": rep.sample_rate_hz,
        "total_samples": rep.total_samples,
        "run_sha256": sha256_hex(&trace_bytes),
        "frames": frames
    })
    .to_string())
}

/// Render space-time intragap valve pressure topography (`fart bench topography`).
pub fn bench_topography_json(
    nx_axial: usize,
    nt_frames: usize,
    colormap_name: &str,
    png_out: Option<(&Path, bool)>,
    include_ascii: bool,
) -> Result<String, String> {
    let cmap = Colormap::parse(colormap_name)?;
    let morph = SourceMorphology::reference_pfft();
    let res = build_valve_pressure_topography(
        &morph,
        &CoupledSynthesisOptions::default(),
        nx_axial,
        nt_frames,
        cmap,
    )?;
    if let Some((path, force)) = png_out {
        crate::artifact::write_artifact_atomic(path, &res.png_bytes, force)?;
    }
    let mut doc = json!({
        "schema": res.schema,
        "nx_axial": res.nx_axial,
        "nt_frames": res.nt_frames,
        "duration_s": res.duration_s,
        "min_max_pressure_pa": res.min_max_pressure_pa,
        "png_bytes": res.png_bytes.len(),
        "png_sha256": sha256_hex(&res.png_bytes),
        "nonclaim": res.nonclaim
    });
    if include_ascii {
        doc["ascii_preview"] = json!(res.ascii_preview);
    }
    Ok(doc.to_string())
}

/// Run virtual phased microphone array + beamforming scan (`fart acoustics array`).
pub fn acoustics_array_json(
    source_xy: [f64; 2],
    freq_hz: f64,
    dipole_x: f64,
    colormap_name: &str,
    png_out: Option<(&Path, bool)>,
    include_ascii: bool,
) -> Result<String, String> {
    let cmap = Colormap::parse(colormap_name)?;
    let mut cfg = MicArrayConfig {
        freq_hz,
        source_pos_m: [source_xy[0], source_xy[1], 0.0],
        ..MicArrayConfig::default()
    };
    if dipole_x.abs() > 0.0 {
        cfg.dipole_force_n = [dipole_x, 0.0, 0.0];
    }
    let res = simulate_mic_array(&cfg, cmap)?;
    if let Some((path, force)) = png_out {
        crate::artifact::write_artifact_atomic(path, &res.png_bytes, force)?;
    }
    let readings: Vec<Value> = res
        .readings
        .iter()
        .map(|m| {
            json!({
                "index": m.index,
                "distance_m": m.distance_m,
                "mag_pa": m.mag_pa,
                "spl_db": m.spl_db,
                "re_pa": m.re_pa,
                "im_pa": m.im_pa
            })
        })
        .collect();
    let mut doc = json!({
        "schema": res.schema,
        "wavelength_m": res.wavelength_m,
        "aperture_diameter_m": res.aperture_diameter_m,
        "rayleigh_resolution_m": res.rayleigh_resolution_m,
        "das_peak_xy_m": res.das_peak_xy_m,
        "csm_peak_xy_m": res.csm_peak_xy_m,
        "das_error_m": res.das_error_m,
        "csm_error_m": res.csm_error_m,
        "readings": readings,
        "png_bytes": res.png_bytes.len(),
        "png_sha256": sha256_hex(&res.png_bytes),
        "nonclaim": res.nonclaim
    });
    if include_ascii {
        doc["ascii_preview"] = json!(res.ascii_preview);
    }
    Ok(doc.to_string())
}

/// Compute 2D modeled SPL grid at 1/3-octave band center (`fart acoustics map`).
pub fn acoustics_map_json(
    world_id: &str,
    band_hz: f64,
    grid_n: usize,
    colormap_name: &str,
    png_out: Option<(&Path, bool)>,
    include_ascii: bool,
) -> Result<String, String> {
    let cmap = Colormap::parse(colormap_name)?;
    let cfg = SplMapConfig {
        world_id: world_id.to_owned(),
        band_hz,
        grid_n,
        ..SplMapConfig::default()
    };
    let res = compute_spl_map(&cfg, cmap)?;
    if let Some((path, force)) = png_out {
        crate::artifact::write_artifact_atomic(path, &res.png_bytes, force)?;
    }
    let mut doc = json!({
        "schema": res.schema,
        "world": res.world_id,
        "band_hz": res.band_hz,
        "sound_speed_m_s": res.sound_speed_m_s,
        "attenuation_db_per_m": res.attenuation_db_per_m,
        "grid_n": res.grid_n,
        "min_max_spl_db": res.min_max_spl_db,
        "png_bytes": res.png_bytes.len(),
        "png_sha256": sha256_hex(&res.png_bytes),
        "nonclaim": res.nonclaim
    });
    if include_ascii {
        doc["ascii_preview"] = json!(res.ascii_preview);
    }
    Ok(doc.to_string())
}

/// Evaluate frequency-dependent planetary acoustic propagation (`fart acoustics planetary`).
pub fn acoustics_planetary_json(
    world_id: &str,
    freq_hz: f64,
    distance_m: f64,
) -> Result<String, String> {
    let prop = evaluate_planetary_propagation(world_id, freq_hz, distance_m)?;
    Ok(json!({
        "schema": prop.schema,
        "world": prop.world_id,
        "freq_hz": prop.freq_hz,
        "distance_m": prop.distance_m,
        "phase_speed_m_s": prop.phase_speed_m_s,
        "low_freq_speed_m_s": prop.low_freq_speed_m_s,
        "high_freq_speed_m_s": prop.high_freq_speed_m_s,
        "relaxation_freq_hz": prop.relaxation_freq_hz,
        "classical_attenuation_db_per_m": prop.classical_attenuation_db_per_m,
        "molecular_attenuation_db_per_m": prop.molecular_attenuation_db_per_m,
        "attenuation_db_per_m": prop.attenuation_db_per_m,
        "total_loss_db": if prop.total_loss_db.is_finite() { json!(prop.total_loss_db) } else { json!(null) },
        "vacuum_silence": prop.vacuum_silence,
        "citation": prop.citation
    })
    .to_string())
}

/// Parse an offline bounded JSON SOFA HRIR table (`sofa.hrir-table/v1`).
pub fn parse_sofa_hrir_json(raw: &str) -> Result<HrtfTable, String> {
    if raw.len() > MAX_SOFA_JSON_BYTES {
        return Err(format!(
            "SOFA HRIR JSON exceeds {MAX_SOFA_JSON_BYTES} bytes"
        ));
    }
    let val = crate::json::document(
        raw.as_bytes(),
        crate::json::Limits {
            nodes: 524_288,
            array: 4096,
            journal: 32,
        },
    )
    .map_err(|d| format!("invalid SOFA HRIR JSON: {} at {}", d.reason_code, d.path))?;
    if val["schema"].as_str() != Some(SOFA_HRIR_JSON_SCHEMA) {
        return Err(format!("expected schema `{SOFA_HRIR_JSON_SCHEMA}`"));
    }
    let sr = val["sample_rate_hz"]
        .as_u64()
        .filter(|&s| (8_000..=96_000).contains(&s))
        .ok_or_else(|| "invalid sample_rate_hz in SOFA HRIR table".to_owned())? as u32;
    let license = val["license"].as_str().unwrap_or("unspecified").to_owned();
    let convention = val["convention"]
        .as_str()
        .unwrap_or("SimpleFreeFieldHRIR")
        .to_owned();
    if license.len() > 128
        || convention.len() > 128
        || license.chars().any(crate::profiles::has_unsafe_text_char)
        || convention
            .chars()
            .any(crate::profiles::has_unsafe_text_char)
    {
        return Err("SOFA metadata strings must be safe and <= 128 bytes".to_owned());
    }
    let arr = val["entries"]
        .as_array()
        .filter(|a| !a.is_empty() && a.len() <= 4096)
        .ok_or_else(|| "SOFA entries must be a non-empty array of <= 4096 directions".to_owned())?;
    let mut entries = Vec::with_capacity(arr.len());
    for (idx, item) in arr.iter().enumerate() {
        let az = item["azimuth_deg"]
            .as_f64()
            .filter(|v| v.is_finite() && (-360.0..=360.0).contains(v))
            .ok_or_else(|| format!("invalid azimuth_deg in entry {idx}"))?;
        let el = item["elevation_deg"]
            .as_f64()
            .filter(|v| v.is_finite() && (-90.0..=90.0).contains(v))
            .ok_or_else(|| format!("invalid elevation_deg in entry {idx}"))?;
        let parse_ir = |field: &str| -> Result<Vec<f64>, String> {
            let xs = item[field]
                .as_array()
                .filter(|v| !v.is_empty() && v.len() <= 1024)
                .ok_or_else(|| format!("invalid {field} in entry {idx}"))?;
            let mut out = Vec::with_capacity(xs.len());
            for v in xs {
                let f = v
                    .as_f64()
                    .filter(|x| x.is_finite())
                    .ok_or_else(|| format!("non-finite IR tap in entry {idx}"))?;
                out.push(f);
            }
            Ok(out)
        };
        entries.push(HrirEntry {
            azimuth_deg: az,
            elevation_deg: el,
            left_ir: parse_ir("left_ir")?,
            right_ir: parse_ir("right_ir")?,
        });
    }
    Ok(HrtfTable {
        convention,
        license,
        sample_rate_hz: sr,
        entries,
    })
}

/// Render binaural impulse/puff check using builtin or external JSON SOFA HRIR table
/// or fallback to Woodworth-Schlosberg spherical ITD/ILD.
pub fn acoustics_hrtf_json(
    sofa_raw: Option<&str>,
    use_builtin_sofa: bool,
    azimuth_deg: f64,
    elevation_deg: f64,
) -> Result<String, String> {
    if !azimuth_deg.is_finite() || !(-360.0..=360.0).contains(&azimuth_deg) {
        return Err("azimuth_deg must be finite in [-360, 360]".to_owned());
    }
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err("elevation_deg must be finite in [-90, 90]".to_owned());
    }
    let table_opt = if let Some(raw) = sofa_raw {
        Some(parse_sofa_hrir_json(raw)?)
    } else if use_builtin_sofa {
        Some(builtin_reference_hrtf_table())
    } else {
        None
    };

    let synth = fart_core::acoustics::synthesize_procedural_audio(
        &SourceMorphology::reference_pfft(),
        fart_core::acoustics::AudioRenderMode::PhysicalAcoustics,
        48_000,
    )?;
    let out = render_binaural_hrtf_or_fallback(
        &synth.samples,
        48_000,
        azimuth_deg,
        elevation_deg,
        table_opt.as_ref(),
    )?;
    Ok(json!({
        "schema": "fart.acoustics-hrtf/v1",
        "mode": out.mode,
        "matched_direction_deg": out.matched_direction_deg,
        "expected_itd_s": out.expected_itd_s,
        "samples": out.left.len(),
        "wav_sha256": sha256_hex(&out.wav_bytes),
        "license_policy": table_opt.as_ref().map_or("Woodworth-Schlosberg native math (Apache-2.0)", |t| t.license.as_str())
    })
    .to_string())
}
