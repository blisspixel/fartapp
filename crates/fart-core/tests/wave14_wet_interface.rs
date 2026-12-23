//! Wave 14 verification tests for #101 (`wet_interface` Stage A & Stage B, `DRO-001`, `DRO-002`).

use fart_core::wet_interface::{
    AQUEOUS_SURFACE_TENSION_N_M, CapillaryBridgeTracker, WetFilmParams, compute_wet_film_groups,
    evaluate_entrainment_breakup, gate_droplet_count_dro002, reynolds_squeeze_film_force_n,
    simulate_isolated_droplet_evaporation_dro001, static_capillary_bridge_force_n,
    verify_squeeze_film_and_hysteresis,
};

#[test]
fn dry_film_returns_exact_zero_forces_and_zero_dissipation() {
    let dry = WetFilmParams::dry();
    assert!(dry.is_dry());
    assert_eq!(static_capillary_bridge_force_n(&dry, 1e-5), 0.0);
    assert_eq!(reynolds_squeeze_film_force_n(&dry, 1e-5, -0.1), 0.0);

    let mut tracker = CapillaryBridgeTracker::default();
    assert_eq!(tracker.evaluate_and_update(&dry, 1e-6, -0.1), 0.0);
    assert!(!tracker.bridge_active);

    let mms = verify_squeeze_film_and_hysteresis(&dry, 1e-5, 2e-4, 120.0, 200).unwrap();
    assert_eq!(mms.cyclic_squeeze_dissipation_j, 0.0);
    assert_eq!(mms.cyclic_capillary_hysteresis_j, 0.0);
}

#[test]
fn static_capillary_bridge_and_reynolds_squeeze_film_match_analytic_limits() {
    let mut params = WetFilmParams::mucosal_teaching_default(0.01, 0.002);
    params.film_thickness_m = 1.0e-5;
    params.film_viscosity_pa_s = 0.025;
    params.surface_tension_n_m = AQUEOUS_SURFACE_TENSION_N_M;
    params.contact_angle_rad = 0.0; // cos = 1
    params.wetting_length_m = 0.01;
    params.strip_width_m = 0.002;
    params.wetted_area_m2 = 2.0e-5;
    params.rupture_gap_m = 8.0e-5;

    let h = 4.0e-5;
    let f_cap = static_capillary_bridge_force_n(&params, h);
    let expected_cap = (2.0 * 0.072 / h) * 2.0e-5 + 2.0 * 0.072 * 0.01;
    assert!((f_cap - expected_cap).abs() < 1e-12);

    // Laplace term dominates perimeter contact-line term by A_w / (h * L)
    let groups = compute_wet_film_groups(&params, 0.05, 628.3, 101_325.0, 1.2, 45.0, 0.001);
    assert!(groups.laplace_to_line_ratio > 40.0);
    assert!(groups.weber_number > 10.0 && groups.weber_number < 150.0);

    // Exact parallel-plate Reynolds formula: F_sq = mu * L * w^3 * hdot / h^3
    let v = -0.04;
    let f_sq = reynolds_squeeze_film_force_n(&params, h, v);
    let expected_sq = 0.025 * 0.01 * 0.002_f64.powi(3) * v / h.powi(3);
    assert!((f_sq - expected_sq).abs() < 1e-14);

    // MMS refinement test: observed order >= 1.9 on midpoint finite-difference force error
    let r_coarse = verify_squeeze_film_and_hysteresis(&params, 1.2e-5, 1.5e-4, 100.0, 128).unwrap();
    let r_fine = verify_squeeze_film_and_hysteresis(&params, 1.2e-5, 1.5e-4, 100.0, 512).unwrap();
    let ratio = r_coarse.relative_l2_force_error / r_fine.relative_l2_force_error.max(1e-15);
    assert!(
        ratio > 12.0,
        "expected quadratic convergence ratio ~16, got {ratio}"
    );

    // Capillary hysteresis over closed loop approaches analytic integral \int_{h_form}^{h_rupt} F_cap dh
    let r_hyst = verify_squeeze_film_and_hysteresis(&params, 1.2e-5, 1.5e-4, 100.0, 8192).unwrap();
    assert!(r_hyst.cyclic_squeeze_dissipation_j > 0.0);
    assert!(r_hyst.cyclic_capillary_hysteresis_j > 0.0);
    let hyst_err = (r_hyst.cyclic_capillary_hysteresis_j - r_hyst.analytic_capillary_hysteresis_j)
        .abs()
        / r_hyst.analytic_capillary_hysteresis_j;
    assert!(hyst_err < 0.02, "closed-loop hysteresis error {hyst_err}");
}

#[test]
fn stage_b_entrainment_screening_reflects_ohnesorge_viscosity_shift() {
    let thin = WetFilmParams::mucosal_teaching_default(0.01, 0.002);
    let mut honey = thin;
    honey.film_viscosity_pa_s = 0.25;

    let scr_thin = evaluate_entrainment_breakup(&thin, 1.2, 45.0, 0.001).unwrap();
    let scr_honey = evaluate_entrainment_breakup(&honey, 1.2, 45.0, 0.001).unwrap();
    assert!(scr_honey.ohnesorge_number > scr_thin.ohnesorge_number);
    assert!(scr_honey.critical_weber_number > scr_thin.critical_weber_number);
    assert!(scr_thin.breakup_probability > scr_honey.breakup_probability);
}

#[test]
fn dro_001_isolated_evaporation_matches_d2_law() {
    let dro1 =
        simulate_isolated_droplet_evaporation_dro001(100.0e-6, 1.0e-7, 1_000.0, 2.4e6, 0.05, 500)
            .unwrap();
    assert!(
        dro1.relative_d2_error < 1e-12,
        "d^2 error={}",
        dro1.relative_d2_error
    );
    assert!(
        dro1.latent_energy_residual_rel < 1e-12,
        "latent rel residual={}",
        dro1.latent_energy_residual_rel
    );
    assert!(dro1.final_diameter_m < dro1.initial_diameter_m);
}

#[test]
fn dro_002_breakup_refuses_below_three_cells() {
    let refused = gate_droplet_count_dro002(50.0e-6, 25.0e-6, 1.0e-9).unwrap();
    assert!(!refused.resolved);
    assert!(refused.droplet_count_estimate.is_none());
    assert!(refused.verdict_reason.contains("DRO-002 refusal"));

    let accepted = gate_droplet_count_dro002(90.0e-6, 25.0e-6, 1.0e-9).unwrap();
    assert!(accepted.resolved);
    assert!(accepted.droplet_count_estimate.unwrap() > 100.0);
}
