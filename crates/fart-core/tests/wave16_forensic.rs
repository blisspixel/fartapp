//! Verification tests for Forensic Audio Lab (#109).

use std::f64::consts::PI;

use fart_core::acoustics::{
    AudioRenderMode, CoupledSynthesisOptions, SourceMorphology, synthesize_coupled_traced,
};
use fart_core::forensic::{
    ForensicInferenceConfig, extract_forensic_features, infer_puff_from_audio,
};
use fart_core::spectrum::decode_wav_pcm16;

#[test]
fn yin_f0_contour_recovers_harmonic_tone_and_rejects_bad_inputs() {
    let sr = 16_000_u32;
    let f0 = 140.0_f64;
    let n = (0.35 * sr as f64) as usize;
    let samples: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / sr as f64;
            0.5 * (2.0 * PI * f0 * t).sin() + 0.2 * (4.0 * PI * f0 * t).sin()
        })
        .collect();
    let feat = extract_forensic_features(&samples, sr).expect("extract features");
    let med = feat.median_f0_hz.expect("voiced f0");
    assert!((med - f0).abs() / f0 < 0.02, "expected ~{f0} Hz, got {med}");
    assert!(feat.mean_voicing_confidence > 0.85);
    assert!(feat.harmonic_ratios_re_f0[0] > 0.2);

    assert!(extract_forensic_features(&[], 48_000).is_err());
    assert!(extract_forensic_features(&samples, 4_000).is_err());
    assert!(extract_forensic_features(&[f64::NAN; 128], 16_000).is_err());
}

#[test]
fn forensic_roundtrip_recovers_reference_puff_reports_unidentified_and_runs_ppc() {
    let morph = SourceMorphology::reference_pfft();
    let bundle = synthesize_coupled_traced(
        &morph,
        AudioRenderMode::PhysicalAcoustics,
        16_000,
        &CoupledSynthesisOptions::default(),
        |_, _, _| {},
    )
    .expect("reference puff");
    let (sr, decoded) = decode_wav_pcm16(&bundle.wav_bytes).expect("decode wav");

    let cfg = ForensicInferenceConfig {
        candidate_count: 16,
        ..Default::default()
    };
    let report = infer_puff_from_audio(&decoded, sr, &cfg).expect("forensic inference");
    assert!(report.overpressure_pa.p05 <= report.overpressure_pa.p50);
    assert!(report.overpressure_pa.p50 <= report.overpressure_pa.p95);
    assert!(report.posterior_predictive.passed);
    assert_eq!(report.unidentified_directions.len(), 4);
    assert!(
        report
            .unidentified_directions
            .iter()
            .any(|u| u.direction == "Cd * A")
    );
    assert!(
        report
            .unidentified_directions
            .iter()
            .any(|u| u.direction == "gain / r")
    );

    // Silence refused cleanly without fabricating parameters.
    assert!(infer_puff_from_audio(&vec![0.0; 4096], 16_000, &cfg).is_err());

    // Infinite / NaN prior bounds refused cleanly.
    let mut bad_area = cfg.clone();
    bad_area.aperture_area_prior_m2 = [0.4e-6, f64::INFINITY];
    assert!(infer_puff_from_audio(&decoded, sr, &bad_area).is_err());
    let mut bad_stiff = cfg;
    bad_stiff.stiffness_scale_prior = [0.5, f64::NAN];
    assert!(infer_puff_from_audio(&decoded, sr, &bad_stiff).is_err());
}
