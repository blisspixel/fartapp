//! Verification tests for virtual mic arrays (`ACO-001`), Mars propagation, and SOFA HRIR (#106).

use std::f64::consts::PI;

use fart_core::acoustics_lab::{
    MicArrayConfig, SplMapConfig, builtin_reference_hrtf_table, compute_spl_map,
    evaluate_planetary_propagation, render_binaural_hrtf_or_fallback, simulate_mic_array,
};
use fart_core::png_encode::Colormap;

#[test]
fn aco_001_array_recovers_monopole_and_dipole_fields() {
    // 1. Pure analytical monopole check: p(r) = -(i * omega * rho * Q / (4*pi*r)) * exp(-i*k*r)
    let mut cfg = MicArrayConfig::default();
    let res = simulate_mic_array(&cfg, Colormap::Viridis).expect("monopole array");
    let omega = 2.0 * PI * cfg.freq_hz;
    let k = omega / cfg.sound_speed_m_s;
    for r_m in &res.readings {
        let expected_mag =
            omega * cfg.ambient_density_kg_m3 * cfg.monopole_q_m3_s / (4.0 * PI * r_m.distance_m);
        assert!((r_m.mag_pa - expected_mag).abs() / expected_mag < 1e-12);
        // Check inverse-distance law between any reading and actual ratio:
        let expected_phase = -((k * r_m.distance_m) + PI * 0.5);
        let phasor_angle = r_m.im_pa.atan2(r_m.re_pa);
        let phase_diff = ((phasor_angle - expected_phase + PI).rem_euclid(2.0 * PI) - PI).abs();
        assert!(phase_diff < 1e-9, "phase_diff={phase_diff}");
    }
    // Beamforming peak lies well inside diffraction Rayleigh limit lambda*R/D
    assert!(
        res.das_error_m < 0.5 * res.rayleigh_resolution_m,
        "DAS err {} >= {}",
        res.das_error_m,
        0.5 * res.rayleigh_resolution_m
    );
    assert!(res.csm_error_m < 0.5 * res.rayleigh_resolution_m);
    assert_eq!(&res.png_bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);

    // 2. Pure analytical dipole cosine directivity check
    cfg.monopole_q_m3_s = 0.0;
    cfg.dipole_force_n = [1.0, 0.0, 0.0];
    cfg.source_pos_m = [0.0, 0.0, 0.0];
    cfg.mics_m = vec![[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
    let dip = simulate_mic_array(&cfg, Colormap::Cividis).unwrap();
    // Sideways mic at 90 deg must have near-zero dipole radiation while +/- x axis peaks match
    assert!((dip.readings[0].mag_pa - dip.readings[2].mag_pa).abs() < 1e-12);
    assert!(dip.readings[1].mag_pa < 1e-14);
    assert!((dip.readings[0].dipole_cos_theta - 1.0).abs() < 1e-12);
    assert!((dip.readings[2].dipole_cos_theta + 1.0).abs() < 1e-12);
}

#[test]
fn mars_propagation_reproduces_dual_sound_speed_and_planetary_worlds() {
    let mars_lo = evaluate_planetary_propagation("mars-jezero", 50.0, 10.0).unwrap();
    let mars_hi = evaluate_planetary_propagation("mars-jezero", 1_000.0, 10.0).unwrap();
    let step = mars_hi.phase_speed_m_s - mars_lo.phase_speed_m_s;
    assert!(
        (8.5..=11.5).contains(&step),
        "expected ~10 m/s Mars CO2 speed jump across 240 Hz, got {step}"
    );
    assert_eq!(mars_lo.relaxation_freq_hz, Some(240.0));
    assert!(mars_hi.attenuation_db_per_m > mars_lo.attenuation_db_per_m);

    let moon = evaluate_planetary_propagation("moon-vacuum", 500.0, 5.0).unwrap();
    assert!(moon.vacuum_silence);
    let earth_spl = compute_spl_map(&SplMapConfig::default(), Colormap::Cividis).unwrap();
    assert!(earth_spl.nonclaim.contains("modeled-uncalibrated-spl"));
    assert_eq!(
        &earth_spl.png_bytes[0..8],
        &[137, 80, 78, 71, 13, 10, 26, 10]
    );
}

#[test]
fn sofa_hrtf_lateral_itd_matches_table_and_woodworth_fallback() {
    let tbl = builtin_reference_hrtf_table();
    let mono: Vec<f64> = (0..1024).map(|i| if i == 0 { 0.8 } else { 0.0 }).collect();
    let res = render_binaural_hrtf_or_fallback(&mono, 48_000, 90.0, 0.0, Some(&tbl)).unwrap();
    assert_eq!(res.mode, "sofa-hrir");
    let expected = -(0.0875 / 343.2) * (PI * 0.5 + 1.0);
    assert!((res.expected_itd_s - expected).abs() < 1.5 / 48_000.0);
    assert_eq!(&res.wav_bytes[0..4], b"RIFF");

    let fb = render_binaural_hrtf_or_fallback(&mono, 48_000, -90.0, 0.0, None).unwrap();
    assert_eq!(fb.mode, "woodworth-fallback");
    assert!((fb.expected_itd_s - (-expected)).abs() < 1e-6);

    // Rear median-sagittal azimuth (180 deg) is symmetric with zero ITD and balanced L/R RMS;
    // 150 deg mirrors 30 deg in ITD magnitude.
    let rear = render_binaural_hrtf_or_fallback(&mono, 48_000, 180.0, 0.0, None).unwrap();
    assert_eq!(rear.expected_itd_s, 0.0);
    let rms = |xs: &[f64]| (xs.iter().map(|v| v * v).sum::<f64>() / xs.len() as f64).sqrt();
    assert!((rms(&rear.left) - rms(&rear.right)).abs() < 1e-12);
    let fb_30 = render_binaural_hrtf_or_fallback(&mono, 48_000, 30.0, 0.0, None).unwrap();
    let fb_150 = render_binaural_hrtf_or_fallback(&mono, 48_000, 150.0, 0.0, None).unwrap();
    assert!((fb_30.expected_itd_s - fb_150.expected_itd_s).abs() < 1e-12);

    // Non-finite source amplitudes refused cleanly.
    let bad_dipole = MicArrayConfig {
        dipole_force_n: [f64::NAN, 0.0, 0.0],
        ..Default::default()
    };
    assert!(simulate_mic_array(&bad_dipole, Colormap::Viridis).is_err());
    let bad_q = MicArrayConfig {
        monopole_q_m3_s: f64::INFINITY,
        ..Default::default()
    };
    assert!(simulate_mic_array(&bad_q, Colormap::Viridis).is_err());
}
