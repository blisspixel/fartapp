//! Verification tests for Wave 5 physics diagnostics, Hurwitz zeta clock law,
//! physical discharge milestones, independent physics cross-checks, reduced
//! starting-jet exterior, two-mass interface oscillator, ITU-T H.872 limiter,
//! PolyBLEP diagnostic audio, and vacuum silence proof.

use fart_core::acoustics::{
    AcousticPreset, AudioRenderMode, DEFAULT_SAMPLE_RATE_HZ, SourceMorphology, polyblep,
    polyblep_square, synthesize_procedural_audio,
};
use fart_core::blowdown::{simulate_accurate, simulate_legacy};
use fart_core::diagnostics::{
    compute_flow_regime, compute_physical_milestones, hurwitz_g, hurwitz_zeta_half,
    independent_textbook_mass_flow, predict_legacy_clock_error, richardson_sqrt_extrapolate,
    run_independent_physics_audit,
};
use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};
use fart_domain::restriction::{Area, AreaCompliance, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

fn ordinary_cfg(f_step: f64, max_steps: usize, area_law: AreaLaw) -> BlowdownConfig {
    let r = 287.05;
    let t = 293.15;
    let v = 1e-4;
    let p0 = 102_255.0;
    let m0 = p0 * v / (r * t);
    let comp = Component::new(
        "air",
        Mass::new(m0).unwrap(),
        SpecificGasConstant::new(r).unwrap(),
        IsochoricHeatCapacity::new(717.625).unwrap(),
    )
    .unwrap();
    let state = ReservoirState::new(
        vec![comp],
        Volume::new(v).unwrap(),
        Temperature::new(t).unwrap(),
    )
    .unwrap();
    BlowdownConfig::new(
        state,
        Closure::RigidIsothermal,
        Pressure::new(101_325.0).unwrap(),
        area_law,
        DischargeCoefficient::new(0.8).unwrap(),
        f_step,
        max_steps,
        0.0,
    )
    .unwrap()
}

#[test]
fn hurwitz_zeta_law_predicts_ordinary_legacy_clock_error_and_extrapolation_cancels_it() {
    let z_half = hurwitz_zeta_half(1.0);
    assert!((z_half - (-1.460_354_508_809_586_8)).abs() < 1e-10);
    assert!(hurwitz_zeta_half(0.0).is_nan());
    assert!((hurwitz_g(0.0) - z_half).abs() < 1e-10);
    assert!(hurwitz_g(0.19) > -1.27 && hurwitz_g(0.19) < -1.25);

    let area = AreaLaw::prescribed(Area::new(1e-6).unwrap());
    let cfg = ordinary_cfg(5e-5, 4096, area);
    let legacy = simulate_legacy(&cfg).expect("legacy");
    let opts = AccuracyOptions::new(1e-10, 0.0, 50_000).unwrap();
    let (accurate, _) = simulate_accurate(&cfg, opts).expect("accurate");
    let diag = predict_legacy_clock_error(&cfg, 5e-5).expect("clock diag");
    let observed_err = legacy.elapsed_s - accurate.elapsed_s;
    let ratio = diag.predicted_error_s / observed_err;
    assert!(
        (ratio - 1.0).abs() < 0.05,
        "Hurwitz zeta law must predict ordinary legacy error within 5%: ratio={ratio}"
    );
    let corrected_rel = ((legacy.elapsed_s - diag.predicted_error_s) - accurate.elapsed_s).abs()
        / accurate.elapsed_s;
    assert!(corrected_rel < 0.002, "corrected_rel={corrected_rel}");

    // Aligned-grid Richardson extrapolation in sqrt(h) eliminates O(sqrt(h)) error.
    let xe = 101_325.0_f64 / 102_255.0_f64;
    let f_coarse = -(xe.ln() / 183.0).exp_m1();
    let f_fine = -(xe.ln() / (183.0 * 4.0)).exp_m1();
    let t_coarse = simulate_legacy(&ordinary_cfg(f_coarse, 4096, area))
        .expect("coarse")
        .elapsed_s;
    let t_fine = simulate_legacy(&ordinary_cfg(f_fine, 4096, area))
        .expect("fine")
        .elapsed_s;
    let extrap = richardson_sqrt_extrapolate(t_coarse, t_fine);
    let extrap_rel = (extrap - accurate.elapsed_s).abs() / accurate.elapsed_s;
    assert!(extrap_rel < 0.0015, "extrap_rel={extrap_rel}");
}

#[test]
fn physical_milestones_independent_checks_and_flow_regime_cover_ordinary_and_compliant() {
    let area = AreaLaw::prescribed(Area::new(1e-6).unwrap());
    let cfg = ordinary_cfg(5e-5, 4096, area);
    let legacy = simulate_legacy(&cfg).expect("legacy");
    let opts = AccuracyOptions::new(1e-10, 0.0, 50_000).unwrap();
    let (accurate, _) = simulate_accurate(&cfg, opts).expect("accurate");

    let ms = compute_physical_milestones(&cfg, &accurate.samples).expect("milestones");
    assert!(ms.t_90_s.unwrap() < ms.t_99_s.unwrap());
    assert!(ms.t_99_s.unwrap() < ms.t_999_s.unwrap());
    assert!(ms.t_999_s.unwrap() < accurate.elapsed_s);

    // Zero-rest-area compliant opening: asymptotic t_0.999 is finite (~few seconds),
    // contrasting sharply with 16*eps binary64 stop artifacts.
    let comp_area = AreaLaw::linear_compliance(
        Area::new(0.0).unwrap(),
        AreaCompliance::new(1.075e-9).unwrap(),
        Area::new(1e-5).unwrap(),
    )
    .unwrap();
    let comp_cfg = ordinary_cfg(5e-5, 4096, comp_area);
    let comp_legacy = simulate_legacy(&comp_cfg).expect("compliant legacy");
    let comp_ms = compute_physical_milestones(&comp_cfg, &comp_legacy.samples).expect("comp ms");
    let asym_t999 = comp_ms.zero_rest_area_asymptotic_t999_s.expect("asym t999");
    assert!(
        asym_t999 > 0.5 && asym_t999 < 10.0,
        "zero-rest-area physical duration must be seconds, not hours: {asym_t999}"
    );
    assert!(comp_ms.duration_note.contains("asymptotically"));

    // Independent physics cross-check passes on true code and detects wrong flow.
    let audit = run_independent_physics_audit(&cfg, &legacy, Some(&accurate)).expect("audit");
    assert_eq!(audit.verification_kind, "independent_physics_cross_check");
    assert!(audit.textbook_mass_flow_passed);
    assert!(audit.accurate_clock_rel_err.unwrap() < -0.045);
    assert!(audit.subsonic_volume_stroke_rel_err.unwrap().abs() < 0.003);
    assert!(audit.subsonic_path_impulse_rel_err.unwrap().abs() < 0.01);
    assert_eq!(
        independent_textbook_mass_flow(100.0, 300.0, 200.0, 287.0, 1.4, 1e-6, 0.8),
        0.0
    );

    // Flow regime & uncertainty bracket.
    let regime = compute_flow_regime(&cfg, &accurate, 1.81e-5, [0.6, 0.9]).expect("regime");
    assert!(regime.reynolds_d > 2000.0 && regime.reynolds_d < 4000.0);
    assert!(regime.formation_number_l_d > 900.0 && regime.formation_number_l_d < 1200.0);
    assert!(regime.gharib_ring_fraction < 0.01);
    assert!(regime.helmholtz_periods > 5.0);
    assert!(!regime.quasi_steady_edge_warning);
    let bracket = regime.uncertainty_bracket.expect("bracket");
    assert!(bracket.min_elapsed_s < bracket.central_elapsed_s);
    assert!(bracket.central_elapsed_s < bracket.max_elapsed_s);
}

#[test]
fn presets_two_mass_oscillator_itu_limiter_polyblep_and_vacuum_silence_hold() {
    // 5 intensity levels must be distinct and strictly increase in jet kinetic energy.
    let mut prev_ke = 0.0_f64;
    let mut prev_wav = Vec::new();
    for lvl in 1..=5u8 {
        let (morph, patch) = AcousticPreset::Intensity(lvl).build();
        assert_eq!(patch.base_reference, "ref:rp1:v1");
        let bundle = synthesize_procedural_audio(
            &morph,
            AudioRenderMode::PhysicalAcoustics,
            DEFAULT_SAMPLE_RATE_HZ,
        )
        .expect("synth");
        assert!(bundle.listening.compliant);
        assert!(bundle.listening.true_peak_dbfs <= -1.0 + 1e-6);
        assert!(bundle.listening.rms_dbfs <= -18.0 + 1e-6);
        assert!(bundle.wav_bytes.starts_with(b"RIFF"));
        assert!(bundle.exterior.jet_kinetic_energy_j > prev_ke);
        assert_ne!(bundle.wav_bytes, prev_wav);
        prev_ke = bundle.exterior.jet_kinetic_energy_j;
        prev_wav = bundle.wav_bytes;
    }

    // Transparent comic presets alter morphology explicitly and produce valid audio.
    let (big_m, big_p) = AcousticPreset::BigButt.build();
    let (small_m, small_p) = AcousticPreset::SmallButt.build();
    assert_eq!(big_p.preset_id, "big-butt");
    assert_eq!(small_p.preset_id, "small-butt");
    let big_b =
        synthesize_procedural_audio(&big_m, AudioRenderMode::PhysicalAcoustics, 24_000).unwrap();
    let small_b =
        synthesize_procedural_audio(&small_m, AudioRenderMode::DiagnosticSonification, 24_000)
            .unwrap();
    assert!(small_b.oscillator.fundamental_flutter_hz > big_b.oscillator.fundamental_flutter_hz);
    assert!(big_b.listening.compliant && small_b.listening.compliant);

    // Vacuum proof: zero acoustic medium yields exact zero audio and explicit silence reason.
    let mut vac = SourceMorphology::reference_pfft();
    vac.ambient_pressure_pa = 0.0;
    vac.ambient_density_kg_m3 = 0.0;
    let vac_b =
        synthesize_procedural_audio(&vac, AudioRenderMode::PhysicalAcoustics, 16_000).unwrap();
    assert!(vac_b.oscillator.vacuum_silence);
    assert_eq!(
        vac_b.oscillator.silence_reason.as_deref(),
        Some("vacuum_no_acoustic_medium")
    );
    assert_eq!(vac_b.oscillator.radiated_rms_pa, 0.0);
    assert!(vac_b.oscillator.estimated_spl_db.is_none());
    assert!(vac_b.samples.iter().all(|&s| s == 0.0));

    // PolyBLEP bounds check.
    assert!(polyblep(0.0, 0.01).abs() <= 1.0);
    assert!(polyblep(0.999, 0.01).abs() <= 1.0);
    assert_eq!(polyblep(0.5, 0.0), 0.0);
    assert!(polyblep_square(0.25, 0.01).abs() <= 1.0);
    assert!(polyblep_square(0.002, 0.01).abs() <= 1.5);
    assert_eq!(
        AcousticPreset::parse("big-butt"),
        Some(AcousticPreset::BigButt)
    );
    assert_eq!(
        AcousticPreset::parse("small-butt"),
        Some(AcousticPreset::SmallButt)
    );
    assert_eq!(
        AcousticPreset::parse("reference"),
        Some(AcousticPreset::ReferencePfft)
    );
    assert_eq!(
        AcousticPreset::parse("3"),
        Some(AcousticPreset::Intensity(3))
    );
    assert_eq!(AcousticPreset::parse("nope"), None);
}

/// Independent composite Simpson quadrature of dm/q using the textbook
/// nozzle relation. The variable w² = (p - pb)/dp0 stays positive here.
fn integrate_air_release(m: &SourceMorphology, fraction: f64) -> f64 {
    let rt = 287.05 * m.ambient_temperature_k;
    let excess = m.overpressure_pa * m.reservoir_volume_m3 / rt;
    let dt_dw = |w: f64| {
        let flow = independent_textbook_mass_flow(
            m.ambient_pressure_pa + m.overpressure_pa * w * w,
            m.ambient_temperature_k,
            m.ambient_pressure_pa,
            287.05,
            1.4,
            m.aperture_area_m2,
            m.discharge_coefficient,
        );
        2.0 * excess * w / flow
    };
    let integrate = |a: f64, b: f64| {
        let h = (b - a) / 1024.0;
        (0..1024)
            .map(|i| {
                let w = a + f64::from(i) * h;
                h * (dt_dw(w) + 4.0 * dt_dw(w + 0.5 * h) + dt_dw(w + h)) / 6.0
            })
            .sum::<f64>()
    };
    let lower = (1.0 - fraction).sqrt();
    let choke = ((1.2_f64.powf(3.5) - 1.0) * m.ambient_pressure_pa / m.overpressure_pa)
        .sqrt()
        .clamp(lower, 1.0);
    integrate(lower, choke) + integrate(choke, 1.0)
}

#[test]
fn quick_milestones_match_nozzle_quadrature_even_on_sparse_histories() {
    for level in 1..=5 {
        let (m, _) = AcousticPreset::Intensity(level).build();
        let cfg = m.to_blowdown_config().unwrap();
        let opts = AccuracyOptions::new(1e-8, 0.0, 40_000).unwrap();
        let (run, _) = simulate_accurate(&cfg, opts).unwrap();
        // Level 5 crosses choking within the single sparse interval.
        let sparse = [run.samples[0].clone(), run.samples.last().unwrap().clone()];
        for history in [&run.samples[..], &sparse[..]] {
            let ms = compute_physical_milestones(&cfg, history).unwrap();
            for (fraction, time) in [(0.9, ms.t_90_s), (0.99, ms.t_99_s), (0.999, ms.t_999_s)] {
                let reference = integrate_air_release(&m, fraction);
                assert!(
                    (time.unwrap() - reference).abs() < 1e-10,
                    "level {level} at {fraction}: {time:?} vs {reference}"
                );
            }
        }
        let partial = compute_physical_milestones(&cfg, &run.samples[..2]).unwrap();
        assert_eq!(
            (partial.t_90_s, partial.t_99_s, partial.t_999_s),
            (None, None, None)
        );
    }
}

#[test]
fn incomplete_histories_or_probes_cannot_bound_equalization() {
    let opts = AccuracyOptions::new(1e-8, 0.0, 40_000).unwrap();
    let mut vacuum = SourceMorphology::reference_pfft();
    vacuum.ambient_pressure_pa = 0.0;
    vacuum.ambient_density_kg_m3 = 0.0;
    let cfg = vacuum.to_blowdown_config().unwrap();
    let (run, evidence) = simulate_accurate(&cfg, opts).unwrap();
    assert!(!evidence.discharge_complete);
    let report = compute_flow_regime(&cfg, &run, 1.81e-5, [0.6, 0.9]).unwrap();
    assert!(report.uncertainty_bracket.is_none());
    let ms = compute_physical_milestones(&cfg, &run.samples).unwrap();
    assert_eq!((ms.t_90_s, ms.t_99_s, ms.t_999_s), (None, None, None));

    let cfg = SourceMorphology::reference_pfft()
        .to_blowdown_config()
        .unwrap();
    let (run, evidence) = simulate_accurate(&cfg, opts).unwrap();
    assert!(evidence.discharge_complete);
    // The upper Cd is outside the domain, leaving just two of four corners.
    let report = compute_flow_regime(&cfg, &run, 1.81e-5, [0.6, 1.1]).unwrap();
    assert!(report.uncertainty_bracket.is_none());
}
