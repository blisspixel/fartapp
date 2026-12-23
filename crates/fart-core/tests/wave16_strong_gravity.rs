//! Verification tests for strong gravity and astrophysical winds (#108).

use fart_core::strong_gravity::{
    ParkerWindRequest, StrongGravityRequest, evaluate_strong_gravity, solve_parker_wind,
};

#[test]
fn schwarzschild_redshift_horizon_refusal_and_tidal_scaling_hold() {
    let far = evaluate_strong_gravity(&StrongGravityRequest {
        r_over_rs: 1.0e8,
        ..Default::default()
    })
    .expect("far");
    assert!((far.redshift_alpha - 1.0).abs() < 1e-7);

    let at_4 = evaluate_strong_gravity(&StrongGravityRequest {
        r_over_rs: 4.0,
        local_freq_hz: 400.0,
        local_duration_s: 1.0,
        ..Default::default()
    })
    .expect("r/rs=4");
    assert!((at_4.redshift_alpha - 0.75_f64.sqrt()).abs() < 1e-12);
    assert!((at_4.distant_freq_hz - 400.0 * 0.75_f64.sqrt()).abs() < 1e-10);
    assert!((at_4.distant_duration_s - 1.0 / 0.75_f64.sqrt()).abs() < 1e-10);

    // Horizon & interior strictly refused.
    assert!(
        evaluate_strong_gravity(&StrongGravityRequest {
            r_over_rs: 1.0,
            ..Default::default()
        })
        .unwrap_err()
        .contains("Schwarzschild horizon")
    );
    assert!(
        evaluate_strong_gravity(&StrongGravityRequest {
            r_over_rs: 0.8,
            ..Default::default()
        })
        .is_err()
    );

    // Tidal 1/M^2 teaching fixture at fixed r/r_s = 2.0: stellar mass breaks, SMBH survives.
    let stellar_bh = evaluate_strong_gravity(&StrongGravityRequest {
        mass_solar: 10.0,
        r_over_rs: 2.0,
        source_length_m: 0.1,
        containment_accel_limit_m_s2: 1.0e5,
        ..Default::default()
    })
    .expect("stellar bh");
    let smbh = evaluate_strong_gravity(&StrongGravityRequest {
        mass_solar: 4.3e6,
        r_over_rs: 2.0,
        source_length_m: 0.1,
        containment_accel_limit_m_s2: 1.0e5,
        ..Default::default()
    })
    .expect("smbh");
    assert!(stellar_bh.tidal_refused);
    assert_eq!(stellar_bh.status, "refused-tidal-disruption");
    assert!(!smbh.tidal_refused);
    assert_eq!(smbh.status, "static-observer-valid");
    let expected_ratio = (4.3e6_f64 / 10.0).powi(2);
    assert!(
        ((stellar_bh.tidal_acceleration_m_s2 / smbh.tidal_acceleration_m_s2) / expected_ratio
            - 1.0)
            .abs()
            < 1e-9
    );
}

#[test]
fn parker_coronal_wind_hits_exact_sonic_point_with_tiny_residual() {
    let wind = solve_parker_wind(&ParkerWindRequest::default()).expect("solar wind");
    // For 1 M_sun, 1.5e6 K, mu=0.6: sonic point ~4.6 R_sun (~3.2e9 m).
    assert!(wind.critical_radius_over_r_sun > 3.5 && wind.critical_radius_over_r_sun < 6.5);
    assert!(wind.max_residual < 1e-11);

    let sonic = wind
        .samples
        .iter()
        .find(|s| (s.r_over_rc - 1.0).abs() < 1e-9)
        .expect("sonic point present");
    assert!((sonic.mach - 1.0).abs() < 1e-12);
    assert!(wind.samples.first().unwrap().mach < 0.5);
    assert!(wind.samples.last().unwrap().mach > 2.0);
}
