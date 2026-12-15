//! Wave 9 analytical and numerical verification tests for the Multiverse &
//! Fundamental Constants engine (`fart-core::multiverse`) and all 6 playful
//! real-physics Soundboard presets (`fart-core::acoustics::AcousticPreset`).

use fart_core::acoustics::{
    AcousticPreset, AudioRenderMode, DEFAULT_SAMPLE_RATE_HZ, synthesize_procedural_audio,
};
use fart_core::multiverse::{
    CODATA_C_M_S, CODATA_G_M3_KG_S2, CODATA_H_J_S, CODATA_KB_J_K, CODATA_NA_PER_MOL, KnudsenRegime,
    RelativisticRegime, UniverseConstants, builtin_universes, evaluate_universe, find_universe,
};

#[test]
fn earth_default_codata_si_planck_scales_and_scaling_laws_verify() {
    let all = builtin_universes();
    assert_eq!(all.len(), 8);
    assert_eq!(all[0].id, "earth-standard");
    assert_eq!(all[0].classification, "earth-default");

    let std_c = UniverseConstants::default();
    assert_eq!(std_c, UniverseConstants::standard_si());
    assert!((std_c.universal_gas_constant_j_mol_k() - 8.314_462_618_153_24).abs() < 1e-10);

    // Planck length ~1.616255e-35 m, Planck time ~5.391247e-44 s, Planck mass ~2.176434e-8 kg
    let pl = std_c.planck_scales();
    assert!(((pl.planck_length_m - 1.616_255e-35) / 1.616_255e-35).abs() < 1e-4);
    assert!(((pl.planck_time_s - 5.391_247e-44) / 5.391_247e-44).abs() < 1e-4);
    assert!(((pl.planck_mass_kg - 2.176_434e-8) / 2.176_434e-8).abs() < 1e-4);
    assert!(((pl.planck_temperature_k - 1.416_784e32) / 1.416_784e32).abs() < 1e-4);

    // Evaluate Earth default (continuum, classical, valid acoustic medium & blowdown)
    let earth = evaluate_universe(&all[0], 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(earth.knudsen_regime, KnudsenRegime::Continuum);
    assert_eq!(earth.relativistic_regime, RelativisticRegime::Classical);
    assert!(earth.continuum_solver_valid);
    assert!(earth.acoustic_medium_valid);
    assert!(earth.validity_notes.is_empty());
    let bd = earth.blowdown.as_ref().unwrap();
    assert!((bd.t99_s.unwrap() - 0.05255).abs() < 0.001);
    assert!(bd.mass_residual_kg < 1e-12);
    assert!(earth.reynolds_number > 1_000.0);
    assert!(earth.froude_number.unwrap() > 100.0);
    assert!(earth.strouhal_number.unwrap() > 0.0);

    // Exact Boltzmann scaling law: 2x k_B -> sqrt(2) sound speed & 1/sqrt(2) t99!
    let hot_kb = find_universe("hot-boltzmann-2x").unwrap();
    let ev_kb = evaluate_universe(&hot_kb, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert!(ev_kb.continuum_solver_valid);
    let a_ratio = ev_kb.classical_sound_speed_m_s / earth.classical_sound_speed_m_s;
    assert!((a_ratio - 2.0_f64.sqrt()).abs() < 1e-12);
    let t_ratio = ev_kb.blowdown.as_ref().unwrap().t99_s.unwrap() / bd.t99_s.unwrap();
    assert!((t_ratio - (1.0 / 2.0_f64.sqrt())).abs() < 1e-3);

    // High-G dense universe: Planck length scales as sqrt(10)
    let hi_g = find_universe("heavy-gravity-super-earth").unwrap();
    let ev_g = evaluate_universe(&hi_g, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert!(ev_g.continuum_solver_valid);
    assert!(
        ((ev_g.planck.planck_length_m / earth.planck.planck_length_m) - 10.0_f64.sqrt()).abs()
            < 1e-10
    );
}

#[test]
fn cern_uhv_vacuum_relativistic_and_quantum_boundaries_refuse_invalid_continuum() {
    // 1. CERN LHC Cryo-He UHV beamline (1.9 K, 1e-8 Pa): free-molecular Kn >> 10 -> continuum withheld!
    let cern = find_universe("cern-lhc-beamline").unwrap();
    let ev_cern = evaluate_universe(&cern, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(ev_cern.knudsen_regime, KnudsenRegime::FreeMolecular);
    assert!(ev_cern.knudsen_number.unwrap() > 10.0);
    assert!(!ev_cern.continuum_solver_valid);
    assert!(!ev_cern.acoustic_medium_valid);
    assert!(ev_cern.blowdown.is_none());
    assert!(
        ev_cern
            .validity_notes
            .iter()
            .any(|n| n.contains("rarefied_breakdown"))
    );

    // 2. Moon vacuum: zero ambient pressure -> FreeMolecular, no acoustic medium
    let moon = find_universe("moon-vacuum").unwrap();
    let ev_moon = evaluate_universe(&moon, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(ev_moon.knudsen_regime, KnudsenRegime::FreeMolecular);
    assert!(ev_moon.knudsen_number.is_none());
    assert!(!ev_moon.continuum_solver_valid);
    assert!(!ev_moon.acoustic_medium_valid);

    // 3. Gamow Slow-Light Universe (c = 1000 m/s): high overpressure -> RelativisticCorrectionRequired
    let gamow = find_universe("gamow-low-c").unwrap();
    let ev_gamow = evaluate_universe(&gamow, 100.0, 1.0, 0.80, 50_000.0).unwrap();
    assert_eq!(
        ev_gamow.relativistic_regime,
        RelativisticRegime::RelativisticCorrectionRequired
    );
    assert!(ev_gamow.relativistic_beta > 0.05);
    assert!(ev_gamow.lorentz_gamma.unwrap() > 1.001);
    assert!(
        ev_gamow
            .validity_notes
            .iter()
            .any(|n| n.contains("relativistic_warning"))
    );

    // 4. Causality violation: c = 200 m/s < a_class * sqrt(3) (~594 m/s) -> refused!
    let mut causal_bad = find_universe("earth-standard").unwrap();
    causal_bad.constants.speed_of_light_m_s = 200.0;
    let ev_causal = evaluate_universe(&causal_bad, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(
        ev_causal.relativistic_regime,
        RelativisticRegime::CausalityViolation
    );
    assert!(ev_causal.lorentz_gamma.is_none());
    assert!(!ev_causal.continuum_solver_valid);
    assert!(ev_causal.blowdown.is_none());

    // 5. Slip flow & transitional Knudsen regimes
    let mut slip = find_universe("earth-standard").unwrap();
    slip.ambient_pressure_pa = 300.0; // Kn ~ 0.02 -> SlipFlow
    let ev_slip = evaluate_universe(&slip, 100.0, 0.05, 0.80, 930.0).unwrap();
    assert_eq!(ev_slip.knudsen_regime, KnudsenRegime::SlipFlow);
    assert!(ev_slip.continuum_solver_valid);
    assert!(
        ev_slip
            .validity_notes
            .iter()
            .any(|n| n.contains("slip_flow_warning"))
    );

    let mut trans = slip.clone();
    trans.ambient_pressure_pa = 10.0; // Kn ~ 0.6 -> Transitional
    let ev_trans = evaluate_universe(&trans, 100.0, 0.05, 0.80, 930.0).unwrap();
    assert_eq!(ev_trans.knudsen_regime, KnudsenRegime::Transitional);
    assert!(!ev_trans.continuum_solver_valid);

    // 6. Quantum degeneracy breakdown (large Planck h + low temperature + high density)
    let mut quant = find_universe("earth-standard").unwrap();
    quant.constants.planck_j_s = 1e-30;
    quant.ambient_temperature_k = 1.0;
    quant.ambient_pressure_pa = 500_000.0;
    let ev_quant = evaluate_universe(&quant, 100.0, 1.0, 0.80, 100_000.0).unwrap();
    assert!(ev_quant.quantum_degeneracy >= 0.01);
    assert!(!ev_quant.continuum_solver_valid);
    assert!(
        ev_quant
            .validity_notes
            .iter()
            .any(|n| n.contains("quantum_degeneracy_breakdown"))
    );

    // 7. Validation errors on out-of-range constants, environment, and bench inputs
    assert!(find_universe("nonexistent").is_none());
    assert_eq!(KnudsenRegime::Continuum.as_str(), "continuum");
    assert_eq!(KnudsenRegime::SlipFlow.as_str(), "slip-flow");
    assert_eq!(
        KnudsenRegime::Transitional.as_str(),
        "transitional-rarefied"
    );
    assert_eq!(KnudsenRegime::FreeMolecular.as_str(), "free-molecular");
    assert_eq!(RelativisticRegime::Classical.as_str(), "classical");
    assert_eq!(
        RelativisticRegime::RelativisticCorrectionRequired.as_str(),
        "relativistic-correction-required"
    );
    assert_eq!(
        RelativisticRegime::CausalityViolation.as_str(),
        "causality-violation"
    );

    let base = find_universe("earth-standard").unwrap();
    for bad_c in [
        UniverseConstants {
            speed_of_light_m_s: 1.0,
            ..UniverseConstants::standard_si()
        },
        UniverseConstants {
            boltzmann_j_k: 1.0,
            ..UniverseConstants::standard_si()
        },
        UniverseConstants {
            planck_j_s: 1.0,
            ..UniverseConstants::standard_si()
        },
        UniverseConstants {
            gravitational_const_m3_kg_s2: 1.0,
            ..UniverseConstants::standard_si()
        },
        UniverseConstants {
            avogadro_per_mol: 1.0,
            ..UniverseConstants::standard_si()
        },
    ] {
        assert!(bad_c.validate().is_err());
    }
    let mut bad_env = base.clone();
    bad_env.ambient_pressure_pa = -1.0;
    assert!(bad_env.validate().is_err());
    bad_env = base.clone();
    bad_env.ambient_temperature_k = 0.01;
    assert!(bad_env.validate().is_err());
    bad_env = base.clone();
    bad_env.molar_mass_kg_mol = 0.0;
    assert!(bad_env.validate().is_err());
    bad_env = base.clone();
    bad_env.gamma = 2.5;
    assert!(bad_env.validate().is_err());
    bad_env = base.clone();
    bad_env.gravity_m_s2 = -1.0;
    assert!(bad_env.validate().is_err());
    bad_env = base.clone();
    bad_env.molecular_diameter_m = 1.0;
    assert!(bad_env.validate().is_err());
    // Out-of-range bench inputs
    assert!(evaluate_universe(&base, 0.0, 1.0, 0.8, 930.0).is_err());
    assert!(evaluate_universe(&base, 100.0, 0.0, 0.8, 930.0).is_err());
    assert!(evaluate_universe(&base, 100.0, 1.0, 1.5, 930.0).is_err());
    assert!(evaluate_universe(&base, 100.0, 1.0, 0.8, 0.0).is_err());
    // Verify CODATA constant exports are finite & exact
    assert_eq!(CODATA_C_M_S, 299_792_458.0);
    assert_eq!(CODATA_KB_J_K, 1.380_649e-23);
    assert_eq!(CODATA_H_J_S, 6.626_070_15e-34);
    assert_eq!(CODATA_G_M3_KG_S2, 6.674_30e-11);
    assert_eq!(CODATA_NA_PER_MOL, 6.022_140_76e23);
}

#[test]
fn six_playful_soundboard_presets_synthesize_real_safe_physics_audio() {
    let presets = [
        ("squeaker", AcousticPreset::Squeaker),
        ("whoopee", AcousticPreset::Whoopee),
        ("trombone", AcousticPreset::Trombone),
        ("bubble-tuba", AcousticPreset::BubbleTuba),
        ("rocket-pfft", AcousticPreset::RocketPfft),
        ("stealth-poot", AcousticPreset::StealthPoot),
    ];
    let mut freqs = Vec::new();
    for (name, expected) in presets {
        assert_eq!(AcousticPreset::parse(name), Some(expected));
        let (morph, patch) = expected.build();
        assert_eq!(patch.preset_id, name);
        assert!(!patch.parameter_overrides.is_empty());
        let synth = synthesize_procedural_audio(
            &morph,
            AudioRenderMode::PhysicalAcoustics,
            DEFAULT_SAMPLE_RATE_HZ,
        )
        .unwrap();
        assert!(!synth.samples.is_empty());
        assert!(synth.wav_bytes.len() > 44);
        assert!(synth.listening.true_peak_dbfs <= -0.9);
        freqs.push((name, synth.oscillator.fundamental_flutter_hz));
    }
    // Physical ordering sanity check: Squeaker fundamental Hz > Whoopee fundamental Hz!
    let f_squeaker = freqs.iter().find(|(n, _)| *n == "squeaker").unwrap().1;
    let f_whoopee = freqs.iter().find(|(n, _)| *n == "whoopee").unwrap().1;
    assert!(
        f_squeaker > f_whoopee * 2.0,
        "expected squeaker ({f_squeaker} Hz) >> whoopee ({f_whoopee} Hz)"
    );
}

#[test]
fn round5_multiverse_numerical_edge_cases_and_exact_physical_contracts() {
    // 1. High pressure-ratio continuum blowdowns must converge without AccuracyNotAchieved.
    for (p_amb, dp) in [
        (1_000.0, 500_000.0),
        (610.0, 200_000.0),
        (2_000.0, 300_000.0),
    ] {
        let mut spec = find_universe("earth-standard").unwrap();
        spec.ambient_pressure_pa = p_amb;
        let ev = evaluate_universe(&spec, 100.0, 1.0, 0.80, dp).unwrap();
        assert!(
            ev.continuum_solver_valid,
            "expected continuum valid at p_amb={p_amb}, dp={dp}"
        );
        let bd = ev.blowdown.as_ref().unwrap();
        assert!(
            bd.t99_s.is_some_and(|t| t > 0.0 && t.is_finite()),
            "missing finite t99 at p_amb={p_amb}, dp={dp}"
        );
        assert!(bd.initially_choked);
        assert!(
            (bd.initial_mach - 1.0).abs() < 1e-6,
            "choked throat Mach must be 1.0, got {}",
            bd.initial_mach
        );
    }

    // 2. Tiny excess-pressure fraction at high ambient pressure must not collapse to 1 step
    // and obeys the exact isothermal small-dp scaling law t99 ~ 1 / sqrt(p_amb) (~5.29 ms at 100 atm).
    let mut dense = find_universe("earth-standard").unwrap();
    dense.ambient_pressure_pa = 1e7;
    let ev_dense = evaluate_universe(&dense, 100.0, 1.0, 0.80, 930.0).unwrap();
    let bd_dense = ev_dense.blowdown.as_ref().unwrap();
    let expected_dense_t99 = 0.05255 / (1e7_f64 / 101_325.0).sqrt();
    assert!(
        bd_dense
            .t99_s
            .is_some_and(|t| ((t - expected_dense_t99) / expected_dense_t99).abs() < 0.02),
        "expected multi-step t99 ~ {expected_dense_t99:.6} s for dense ambient, got {:?}",
        bd_dense.t99_s
    );
    let ev_tiny_dp = evaluate_universe(&dense, 100.0, 1.0, 0.80, 10.0).unwrap();
    assert!(
        ev_tiny_dp
            .blowdown
            .as_ref()
            .unwrap()
            .t99_s
            .is_some_and(|t| t > 0.0 && t.is_finite())
    );

    // 3. Mars Jezero choked initial_mach == 1.0 and Earth thin-plate Helmholtz frequency (~176.4 Hz).
    let mars = find_universe("mars-jezero").unwrap();
    let ev_mars = evaluate_universe(&mars, 100.0, 1.0, 0.80, 930.0).unwrap();
    let bd_mars = ev_mars.blowdown.as_ref().unwrap();
    assert!(bd_mars.initially_choked);
    assert!((bd_mars.initial_mach - 1.0).abs() < 1e-6);

    let earth = find_universe("earth-standard").unwrap();
    let ev_earth = evaluate_universe(&earth, 100.0, 1.0, 0.80, 930.0).unwrap();
    let f_h = ev_earth.blowdown.as_ref().unwrap().helmholtz_hz.unwrap();
    assert!(
        (f_h - 176.4).abs() < 1.0,
        "expected flanged thin-plate Helmholtz ~176.4 Hz, got {f_h}"
    );

    // 4. Gamow slow-light default (930 Pa) triggers RelativisticCorrectionRequired via a_class / c > 0.05.
    let gamow = find_universe("gamow-low-c").unwrap();
    let ev_gamow_def = evaluate_universe(&gamow, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(
        ev_gamow_def.relativistic_regime,
        RelativisticRegime::RelativisticCorrectionRequired
    );
    assert!(
        ev_gamow_def
            .validity_notes
            .iter()
            .any(|n| n.contains("a/c ="))
    );

    // 5. Subnormal gravity produces finite froude_number without inf/NaN; ultra-tiny pressure yields None MFP/Kn.
    let mut sub_g = earth.clone();
    sub_g.gravity_m_s2 = 1e-321;
    let ev_sub_g = evaluate_universe(&sub_g, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert!(ev_sub_g.froude_number.is_some_and(f64::is_finite));

    let mut tiny_p = earth.clone();
    tiny_p.ambient_pressure_pa = 1e-315;
    let ev_tiny_p = evaluate_universe(&tiny_p, 100.0, 1.0, 0.80, 930.0).unwrap();
    assert_eq!(ev_tiny_p.knudsen_regime, KnudsenRegime::FreeMolecular);
    assert!(ev_tiny_p.mean_free_path_m.is_none());
    assert!(ev_tiny_p.knudsen_number.is_none());
    assert!(!ev_tiny_p.continuum_solver_valid);

    // 6. Quantum-degenerate gas disables classical acoustic_medium_valid too.
    let mut quant = earth;
    quant.constants.planck_j_s = 1e-30;
    quant.ambient_temperature_k = 1.0;
    quant.ambient_pressure_pa = 500_000.0;
    let ev_q = evaluate_universe(&quant, 100.0, 1.0, 0.80, 100_000.0).unwrap();
    assert!(!ev_q.continuum_solver_valid);
    assert!(!ev_q.acoustic_medium_valid);
}
