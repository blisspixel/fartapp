//! Wave 13 tests for pure-Rust 3D adaptive Euler finite-volume solver and
//! multi-rank headless MPI domain decomposition + checkpoint restart parity.

use fart_core::field3d::{Cons3D, run_field_3d, verify_mpi_decomposition_and_checkpoint};

#[test]
fn field_3d_enclosure_conserves_mass_and_energy_and_flags_gradients() {
    let rep = run_field_3d(6, 6, 6, 4).expect("3d solver");
    assert_eq!(rep.dims, [6, 6, 6]);
    assert_eq!(rep.steps, 4);
    assert!(rep.passed, "3d enclosure check failed: {rep:?}");
    assert!(rep.mass_conservation_rel_err < 1e-12);
    assert!(rep.energy_conservation_rel_err < 1e-12);
    assert!(rep.min_density > 0.0);
    assert!(rep.min_pressure > 0.0);
    assert!(rep.adaptive_flagged_cells > 0);

    // Invalid grid dimensions or zero steps are refused explicitly.
    assert!(run_field_3d(2, 6, 6, 2).is_err());
    assert!(run_field_3d(6, 2, 6, 2).is_err());
    assert!(run_field_3d(6, 6, 2, 2).is_err());
    assert!(run_field_3d(6, 6, 6, 0).is_err());
}

#[test]
fn cons3d_primitives_and_fluxes_are_consistent() {
    let c = Cons3D::from_primitive(1.2, 5.0, -3.0, 2.0, 101_325.0, 1.4);
    assert!((c.pressure(1.4) - 101_325.0).abs() < 1e-9);
    assert!(c.sound_speed(1.4) > 300.0);
    for axis in 0..5 {
        let f = c.flux_axis(axis, 1.4);
        assert!(f.iter().all(|v| v.is_finite()));
    }
    assert_eq!(c.flux_axis(2, 1.4), c.flux_axis(3, 1.4));
    assert_eq!(c.flux_axis(2, 1.4), c.flux_axis(99, 1.4));
}

#[test]
fn mpi_domain_decomposition_halo_exchange_and_checkpoint_match_serial() {
    for (nx, ranks, steps) in [(16, 4, 6), (12, 3, 6), (8, 2, 4)] {
        let rep =
            verify_mpi_decomposition_and_checkpoint(nx, 4, 4, ranks, steps).expect("mpi parity");
        assert!(
            rep.verified,
            "mpi parity failed for ({nx},{ranks},{steps}): {rep:?}"
        );
        assert!(rep.serial_vs_decomposed_max_diff < 1e-13);
        assert!(rep.checkpoint_restart_max_diff < 1e-13);
        assert_eq!(rep.ranks, ranks);
        assert_eq!(rep.split_steps[0] + rep.split_steps[1], steps);
    }

    // Invalid rank/cell decompositions are refused cleanly (including nx=0 and OOM nx).
    assert!(verify_mpi_decomposition_and_checkpoint(0, 4, 4, 2, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(100_000_000, 4, 4, 2, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(16, 4, 4, 1, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(15, 4, 4, 4, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(16, 4, 4, 4, 1).is_err());
}

#[test]
fn wave15_numerical_and_security_regressions_in_core() {
    use fart_core::acoustics::{AudioRenderMode, apply_itu_t_h872_limiter};
    use fart_core::expansions::{
        evaluate_extreme_pack, simulate_rayleigh_plesset_bubble, try_evaluate_chemistry_and_hazard,
    };
    use fart_core::field::{
        Cons1D, RiemannFlux, certify_ordinary_gauss_quadrature, evolve_euler_1d,
    };
    use fart_core::prng::{RecordNonce256, Seed256};

    // 1. Trefethen Theorem 19.3 corrected bound includes rho^2 numerator & [0,1] 1/2 Jacobian.
    let cert = certify_ordinary_gauss_quadrature(15.0, 7).expect("cert");
    let expected_trunc =
        (32.0 / 15.0) * cert.modulus_bound_m * 15.0_f64.powi(2 - 14) / (15.0 * 15.0 - 1.0);
    assert!((cert.truncation_bound_s - expected_trunc).abs() < 1e-30);

    // 2. Empty state and invalid parameters in evolve_euler_1d never panic.
    let (st, steps, _, mr, _) = evolve_euler_1d(
        Vec::<Cons1D>::new(),
        1.0,
        1.4,
        0.1,
        0.3,
        false,
        false,
        RiemannFlux::Hllc,
    );
    assert!(st.is_empty() && steps == 0 && mr.is_nan());

    // 3. RecordNonce256 handles enactment_index >= 2^63 without overflow or collision.
    let seed = Seed256::from_u64(42);
    let n0 = RecordNonce256::for_enactment(seed, 0);
    let nhi = RecordNonce256::for_enactment(seed, 1u64 << 63);
    assert_ne!(n0, nhi);

    // 4. NaN sample buffer is refused (compliant == false) by ITU-T H.872 limiter.
    let mut bad_audio = vec![0.1, f64::NAN, -0.1];
    let receipt =
        apply_itu_t_h872_limiter(&mut bad_audio, AudioRenderMode::PhysicalAcoustics, 16_000);
    assert!(!receipt.compliant);
    assert!(bad_audio.iter().all(|s| s.is_finite()));

    // 5. Expansions refuse superluminal beta >= 1, non-finite inputs, and negative ppm.
    assert!(evaluate_extreme_pack("relativistic", 1.0).is_err());
    assert!(evaluate_extreme_pack("relativistic", 2.5).is_err());
    assert!(evaluate_extreme_pack("plasma-mhd", 1e-200).is_err());
    assert!(
        simulate_rayleigh_plesset_bubble(f64::INFINITY, 101_325.0, 998.0, 0.0728, 1e-3, 1.4, 1.15)
            .is_err()
    );
    assert!(try_evaluate_chemistry_and_hazard(f64::NAN, 0.0).is_err());
    assert!(try_evaluate_chemistry_and_hazard(0.0, -5.0).is_err());

    // 6. Grid3D::step_dt_checked refuses destabilizing huge dt without corrupting cell positivity.
    let mut g3 = fart_core::field3d::Grid3D::room_puff(4, 4, 4, 0.1, 1.4);
    let before_mass = g3.total_mass();
    assert!(g3.step_dt_checked(1e6).is_err());
    assert!((g3.total_mass() - before_mass).abs() < 1e-12);
    assert!(g3.step_dt_checked(0.0).is_err());
    assert!(g3.step_dt_checked(1e-5).is_ok());
}

#[test]
fn round3_numerical_hardening_regressions() {
    use fart_core::acoustics::{AudioRenderMode, SourceMorphology, synthesize_procedural_audio};
    use fart_core::blowdown::simulate_accurate;
    use fart_core::expansions::evaluate_extreme_pack;
    use fart_core::rp1::rp1_definition_config;
    use fart_core::translation::{
        CommunicationProfile, Dimension, MultiAxisLoss, PiFactor, TranslationCandidate,
        evaluate_translation, verify_pi_group,
    };
    use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};

    // 1. Fixed-time invert_accurate_time handles 0 < remaining <= time_tol without overshoot.
    let base = rp1_definition_config().expect("rp1");
    let opts = AccuracyOptions::new(1e-4, 0.0, 20_000).expect("opts");
    let (full, _) = simulate_accurate(&base, opts).expect("full");
    let target = full.samples[1].time_s + 1e-8;
    let fixed_cfg = BlowdownConfig::new(
        base.reservoir().clone(),
        base.closure(),
        base.back_pressure(),
        base.area_law(),
        base.discharge_coefficient(),
        base.max_withdrawal_fraction_per_step(),
        base.max_steps(),
        target,
    )
    .expect("fixed cfg");
    let (fixed, _) = simulate_accurate(&fixed_cfg, opts).expect("fixed time inversion");
    assert!(
        fixed.elapsed_s <= target,
        "elapsed {} > target {}",
        fixed.elapsed_s,
        target
    );
    assert!(fixed.ledgers.energy_residual_j.is_finite());

    // 2. Stiff two-mass valve never leaks NaN/Inf.
    let mut stiff = SourceMorphology::reference_pfft();
    stiff.valve_mass_kg = 1e-6;
    stiff.stiffness_k1_n_m = 500.0;
    if let Ok(bundle) =
        synthesize_procedural_audio(&stiff, AudioRenderMode::PhysicalAcoustics, 8_000)
    {
        assert!(bundle.oscillator.fluid_work_j.is_finite());
        assert!(bundle.oscillator.radiated_rms_pa.is_finite());
        assert!(bundle.listening.compliant);
    }

    // 3. Dimension i8 overflow never wraps to dimensionless=true; NaN losses excluded from Pareto.
    let wrap_factors: Vec<PiFactor> = (0..4)
        .map(|idx| PiFactor {
            symbol: format!("L{idx}"),
            dimension: Dimension::LENGTH,
            power: 64,
        })
        .collect();
    let v = verify_pi_group("wrap_attack", &wrap_factors);
    assert!(!v.dimensionless);
    assert!(
        v.omission_warnings
            .iter()
            .any(|w| w == "dimension_exponent_overflow")
    );

    let nan_cand = TranslationCandidate {
        candidate_id: "nan".into(),
        source_profile: CommunicationProfile::HumanSymbolic,
        target_profile: CommunicationProfile::ContinuousPressureWave,
        shared_observable: Some("elapsed_s".into()),
        loss: MultiAxisLoss {
            physical_loss: f64::NAN,
            semantic_loss: 0.0,
            channel_loss: 0.0,
            reversibility_loss: 0.0,
        },
        ambiguity_note: "hostile".into(),
    };
    let ok_cand = TranslationCandidate {
        candidate_id: "ok".into(),
        source_profile: CommunicationProfile::HumanSymbolic,
        target_profile: CommunicationProfile::ContinuousPressureWave,
        shared_observable: Some("elapsed_s".into()),
        loss: MultiAxisLoss {
            physical_loss: 0.1,
            semantic_loss: 0.1,
            channel_loss: 0.1,
            reversibility_loss: 0.1,
        },
        ambiguity_note: "ok".into(),
    };
    let tr = evaluate_translation(false, &[nan_cand, ok_cand]);
    assert_eq!(tr.frontier.len(), 1);
    assert_eq!(tr.frontier[0].candidate_id, "ok");

    // 4. Orbital ln_1p preserves sub-epsilon precision.
    let orb = evaluate_extreme_pack("orbital", 1e-20).expect("orbital");
    assert!(orb.primary_metric_value > 6e-18 && orb.primary_metric_value < 7e-18);
}
