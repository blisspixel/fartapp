//! Wave 3 moving-boundary thermodynamics, RK4 aeroacoustics, and numerical verification tests.

use fart_core::acoustics::{
    AudioRenderMode, SourceMorphology, apply_itu_t_h872_limiter, compute_coupled_modes,
    synthesize_procedural_audio,
};
use fart_core::bellows::{
    BellowsConfig, VolumeTrajectory, simulate_bellows, verify_bellows_refinement,
};
use fart_core::expansions::simulate_rayleigh_plesset_bubble;
use fart_core::field::{SurrogateOodState, certify_ordinary_gauss_quadrature, evaluate_surrogate};
use fart_core::spectrum::{analyze_spectrum, decode_wav_pcm16};
use fart_domain::Closure;
use fart_domain::restriction::{Area, AreaCompliance, AreaLaw, DischargeCoefficient};

#[test]
fn rk4_valve_energy_ledger_and_coupled_modes_are_physically_consistent() {
    let m = SourceMorphology::reference_pfft();
    let audio =
        synthesize_procedural_audio(&m, AudioRenderMode::PhysicalAcoustics, 48_000).expect("audio");
    // Exact mechanical energy balance must close tightly with RK4.
    let led = &audio.mechanical_ledger;
    assert!(led.drive_work_j > 0.0);
    assert!(led.viscous_dissipation_j >= 0.0);
    assert!(led.contact_dissipation_j >= 0.0);
    let scale = led.drive_work_j.abs().max(1e-12);
    assert!(
        led.energy_balance_residual_j.abs() / scale < 5e-3,
        "mechanical energy residual too large: {} vs drive {}",
        led.energy_balance_residual_j,
        led.drive_work_j
    );

    // Coupled normal modes must satisfy f_- < f_+ and damped < undamped for positive damping.
    let modes = compute_coupled_modes(
        m.valve_mass_kg,
        m.stiffness_k1_n_m,
        m.stiffness_k2_n_m,
        m.coupling_stiffness_n_m,
        2.0 * m.damping_ratio * (m.stiffness_k1_n_m * m.valve_mass_kg).sqrt(),
        2.0 * m.damping_ratio * (m.stiffness_k2_n_m * m.valve_mass_kg).sqrt(),
    );
    assert!(modes.lower_undamped_hz < modes.upper_undamped_hz);
    assert!(modes.lower_damped_hz < modes.lower_undamped_hz);
    assert!(modes.upper_damped_hz < modes.upper_undamped_hz);
    assert!(
        modes.lower_mode_ratio_v2_over_v1 > 0.0,
        "in-phase lower mode"
    );
    assert!(
        modes.upper_mode_ratio_v2_over_v1 < 0.0,
        "anti-phase upper mode"
    );

    // Aeroacoustic decomposition must report positive physical speed of sound and retarded delay.
    assert!((audio.aeroacoustics.sound_speed_m_s - 343.2).abs() < 2.0);
    assert!(
        (audio.aeroacoustics.retarded_delay_s
            - m.observer_distance_m / audio.aeroacoustics.sound_speed_m_s)
            .abs()
            < 1e-12
    );
    assert!(audio.aeroacoustics.monopole_rms_pa > 0.0);
    assert!(audio.aeroacoustics.dipole_rms_pa >= 0.0);
    assert!(audio.aeroacoustics.quadrupole_scale_rms_pa >= 0.0);
    assert!(audio.listening.compliant);
    assert!(audio.listening.intersample_true_peak_dbfs <= -1.0 + 1e-6);
}

#[test]
fn long_blowdown_exceeding_four_seconds_preserves_time_scale_and_audio_limits() {
    let m = SourceMorphology {
        reservoir_volume_m3: 2.0e-3,
        aperture_area_m2: 2.0e-7,
        overpressure_pa: 600.0,
        ..SourceMorphology::reference_pfft()
    };
    let audio =
        synthesize_procedural_audio(&m, AudioRenderMode::PhysicalAcoustics, 48_000).expect("long");
    assert!(audio.listening.compliant);
    assert!((audio.listening.duration_s - 4.0).abs() < 0.01);
    assert!(audio.listening.intersample_true_peak_dbfs <= -1.0 + 1e-6);
    assert!(audio.samples.iter().all(|s| s.is_finite()));
    let (sr, pcm) = decode_wav_pcm16(&audio.wav_bytes).expect("decode wav");
    assert_eq!(sr, 48_000);
    let spec = analyze_spectrum(&pcm, sr).expect("spectrum");
    assert!(spec.parseval_relative_error < 1e-11);
}

#[test]
fn limiter_clamps_intersample_overshoot_at_quarter_nyquist() {
    let mut samples: Vec<f64> = (0..256)
        .map(|i| (0.5 * std::f64::consts::PI * i as f64 + 0.25 * std::f64::consts::PI).sin())
        .collect();
    let receipt =
        apply_itu_t_h872_limiter(&mut samples, AudioRenderMode::PhysicalAcoustics, 48_000);
    assert!(receipt.limiter_engaged);
    assert!(receipt.compliant);
    assert!(receipt.intersample_true_peak_dbfs <= -1.0 + 1e-6);
    assert!(receipt.rms_dbfs <= -18.0 + 1e-6);
}

#[test]
fn surrogate_matches_exact_subsonic_integral_across_gamma_and_refuses_choked() {
    // Exact dimensionless subsonic blowdown time:
    // tau(Pi, gamma) = sqrt(2/alpha) * integral_0^y (1 + t^2)^beta dt,
    // where alpha = (gamma - 1)/gamma, y = sqrt(Pi^(-alpha) - 1), beta = 1/(gamma - 1) - 1/2.
    for gamma in [1.4_f64, 5.0 / 3.0, 1.3] {
        let alpha = (gamma - 1.0) / gamma;
        let beta = 1.0 / (gamma - 1.0) - 0.5;
        for pi in [0.99_f64, 0.90, 0.75, 0.62] {
            let out = evaluate_surrogate(pi, gamma);
            assert!(
                matches!(
                    out.ood_state,
                    SurrogateOodState::InDomain | SurrogateOodState::BoundaryWarning
                ),
                "unexpected state for pi={pi}, gamma={gamma}: {:?}",
                out.ood_state
            );
            let y = (pi.powf(-alpha) - 1.0).sqrt();
            // Reference composite Simpson integration (2000 panels -> < 1e-13 error).
            let m = 2000usize;
            let h = y / m as f64;
            let mut sum = 1.0 + (1.0 + y * y).powf(beta);
            for k in 1..m {
                let t = k as f64 * h;
                let w = if k % 2 == 0 { 2.0 } else { 4.0 };
                sum += w * (1.0 + t * t).powf(beta);
            }
            let exact_tau = (2.0 / alpha).sqrt() * (h / 3.0) * sum;
            let surr = out.surrogate_tau.expect("surrogate tau");
            let rel = (surr - exact_tau).abs() / exact_tau;
            assert!(
                rel < 1e-4,
                "gamma={gamma}, pi={pi}: surr={surr} exact={exact_tau} rel={rel}"
            );
        }
        // Choked pressure ratio must be strictly refused as OOD.
        let choked = evaluate_surrogate(0.4, gamma);
        assert_eq!(
            choked.ood_state,
            SurrogateOodState::OutOfDistributionRefused
        );
        assert!(choked.surrogate_tau.is_none());
    }
}

#[test]
fn trefethen_quadrature_certificate_and_rayleigh_plesset_extreme_radii_hold() {
    let cert = certify_ordinary_gauss_quadrature(4.0, 16).expect("cert");
    assert!(cert.modulus_bound_m > 0.0 && cert.modulus_bound_m.is_finite());
    assert!(cert.truncation_bound_s > 0.0 && cert.truncation_bound_s < 1e-12);
    assert!(cert.total_certified_bound_s >= cert.truncation_bound_s);

    // Extreme sub-micron bubble radius must stay positive & stable with adaptive RK4.
    let rp = simulate_rayleigh_plesset_bubble(1.0e-6, 101_325.0, 998.0, 0.0728, 1.0e-3, 1.4, 1.4)
        .expect("rp micron");
    assert!(rp.minnaert_frequency_hz > 1.0e6);
    assert!(rp.min_radius_m > 0.0 && rp.min_radius_m.is_finite());
    assert!(rp.max_radius_m.is_finite() && rp.max_radius_m >= rp.min_radius_m);
}

#[test]
fn bellows_compliant_outlet_refinement_and_conservation_close() {
    let cfg = BellowsConfig {
        initial_volume_m3: 1.5e-4,
        initial_overpressure_pa: 1200.0,
        ambient_pressure_pa: 101_325.0,
        initial_temperature_k: 293.15,
        gas_constant_j_per_kg_k: 287.05,
        heat_cv_j_per_kg_k: 717.625,
        closure: Closure::RigidAdiabatic,
        area_law: AreaLaw::linear_compliance(
            Area::new(0.8e-6).unwrap(),
            AreaCompliance::new(4.0e-11).unwrap(),
            Area::new(3.0e-6).unwrap(),
        )
        .unwrap(),
        discharge_coefficient: DischargeCoefficient::new(0.8).unwrap(),
        trajectory: VolumeTrajectory::SmoothCosineSqueeze {
            final_volume_m3: 1.0e-4,
            squeeze_duration_s: 0.06,
        },
        max_duration_s: 1.5,
        steps: 2000,
    };
    let rep = verify_bellows_refinement(&cfg).expect("refinement");
    assert!(rep.fine_result.equalized);
    assert!(rep.fine_result.boundary_work_j < 0.0);
    assert!(rep.fine_result.mass_residual_kg.abs() < 1e-17);
    assert!(rep.fine_energy_residual_j.abs() < 1e-4);
    assert!(rep.emitted_mass_diff_kg < 1e-8);
    assert!(rep.boundary_work_diff_j < 1e-4);
    // Expansion check: increasing volume does positive boundary work on environment.
    let exp_cfg = BellowsConfig {
        closure: Closure::RigidIsothermal,
        trajectory: VolumeTrajectory::LinearSqueeze {
            final_volume_m3: 1.6e-4,
            squeeze_duration_s: 0.04,
        },
        ..cfg
    };
    let exp = simulate_bellows(&exp_cfg).expect("expansion");
    assert!(exp.boundary_work_j > 0.0);
    // Genuine sub-ambient expansion must NOT falsely report equalized = true.
    assert!(!exp.equalized);
}

#[test]
fn round2_numerical_edge_case_regressions_hold() {
    use fart_core::identifiability::{
        FourClockObservation, IdentifiabilityRequest, analyze_four_clock,
    };

    // 1. Huge finite samples (> 1.27e308) must not overflow 4x FIR or zero out the buffer.
    let mut huge = [1.5e308, 1.5e308, -1.5e308, -1.5e308].repeat(16);
    let rec = apply_itu_t_h872_limiter(&mut huge, AudioRenderMode::PhysicalAcoustics, 48_000);
    assert!(rec.compliant);
    assert!(rec.limiter_engaged);
    assert!(huge.iter().any(|&s| s.abs() > 1e-3));
    assert!(rec.intersample_true_peak_dbfs.is_finite());

    // 2. Uncoupled (kc == 0) two-mass modes with k1 > k2 assign c2 to lower mode and c1 to upper.
    let m = 1e-4_f64;
    let k1 = 200.0;
    let k2 = 50.0;
    let zeta = 0.1;
    let c1 = 2.0 * zeta * (k1 * m).sqrt();
    let c2 = 2.0 * zeta * (k2 * m).sqrt();
    let modes = compute_coupled_modes(m, k1, k2, 0.0, c1, c2);
    assert!((modes.lower_modal_damping_ratio - zeta).abs() < 1e-12);
    assert!((modes.upper_modal_damping_ratio - zeta).abs() < 1e-12);

    // 3. LinearSqueeze adiabatic first-law residual closes tightly (< 1e-8) with left-hand k4 limit.
    let lin_cfg = BellowsConfig {
        initial_volume_m3: 2.0e-4,
        initial_overpressure_pa: 930.0,
        ambient_pressure_pa: 101_325.0,
        initial_temperature_k: 293.15,
        gas_constant_j_per_kg_k: 287.05,
        heat_cv_j_per_kg_k: 717.625,
        closure: Closure::RigidAdiabatic,
        area_law: AreaLaw::prescribed(Area::new(1.0e-6).unwrap()),
        discharge_coefficient: DischargeCoefficient::new(0.8).unwrap(),
        trajectory: VolumeTrajectory::LinearSqueeze {
            final_volume_m3: 1.2e-4,
            squeeze_duration_s: 0.05,
        },
        max_duration_s: 0.5,
        steps: 2000,
    };
    let lin = simulate_bellows(&lin_cfg).expect("linear adiabatic");
    assert!(
        lin.energy_residual_j.abs() < 1e-8,
        "LinearSqueeze residual too high: {}",
        lin.energy_residual_j
    );
    assert!(lin.mass_residual_kg.abs() < 1e-16);

    // 4. Four-clock identifiability mixing Cd = 1.0 and Cd = 0.8 still detects flat A*Cd manifold.
    let obs = vec![
        FourClockObservation {
            volume_m3: 1.0e-4,
            area_m2: 1.0e-6,
            cd: 1.0,
            overpressure_pa: 930.0,
            ambient_pressure_pa: 101_325.0,
            temperature_k: 293.15,
            observed_t99_s: 0.042,
            sigma_t99_s: 0.0005,
        },
        FourClockObservation {
            volume_m3: 1.5e-4,
            area_m2: 1.0e-6,
            cd: 0.8,
            overpressure_pa: 2000.0,
            ambient_pressure_pa: 101_325.0,
            temperature_k: 293.15,
            observed_t99_s: 0.055,
            sigma_t99_s: 0.0005,
        },
    ];
    let rep = analyze_four_clock(&IdentifiabilityRequest {
        observations: obs,
        covariance_log_t: None,
        rel_input_sigma: [0.01, 0.01, 0.01, 0.01],
        contrast_vector: None,
    })
    .expect("mixed Cd=1.0 identifiability");
    assert!(rep.flat_conductance_manifold_detected);
}
