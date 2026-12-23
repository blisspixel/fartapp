//! Verification tests for flagship Escape Earth (#103) and What-If (#104) missions.

use fart_core::missions::{
    ContainmentRequest, DEFAULT_TRAVELER_MASS_KG, EscapeEarthConfig, FifteenKilotonRequest,
    PlanetBindingRequest, evaluate_containment_limit, evaluate_escape_earth,
    evaluate_fifteen_kiloton_gap, evaluate_planet_binding_budget,
};
use fart_core::propulsion::STANDARD_GRAVITY_M_S2;

#[test]
fn escape_earth_ve_matches_closed_form_tsiolkovsky_and_timestep_refinement() {
    // 1. Air at 310 K to vacuum (~789.2 m/s, Isp ~ 80.5 s)
    let vac_air = evaluate_escape_earth(&EscapeEarthConfig::from_variant("vacuum-air").unwrap())
        .expect("vac air");
    let expected_vac_ve = (2.0 * vac_air.cp_j_kg_k * 310.0).sqrt();
    assert!((vac_air.ideal_exhaust_speed_m_s - expected_vac_ve).abs() < 1e-9);
    assert!((vac_air.ideal_exhaust_speed_m_s - 789.24).abs() < 0.5);
    assert!((vac_air.ideal_isp_s - expected_vac_ve / STANDARD_GRAVITY_M_S2).abs() < 1e-9);

    // 2. Cold gas 5 kPa gauge -> 1 atm (~91.7 m/s, Isp ~ 9.35 s, log10(MR) ~ 44, insufficient TWR)
    let cold =
        evaluate_escape_earth(&EscapeEarthConfig::from_variant("cold-gas").unwrap()).expect("cold");
    assert_eq!(cold.verdict, "insufficient-thrust");
    assert!((cold.config.payload_mass_kg - DEFAULT_TRAVELER_MASS_KG).abs() < 1e-12);
    assert!(cold.assumptions.contains("70.00 kg"));
    assert!(cold.assumptions.contains("flatus-mixture"));
    assert!(cold.ideal_log10_mass_ratio > 30.0);

    // 3. H2-rich M=20 g/mol to vacuum (~967.5 m/s)
    let mut h2_cfg = EscapeEarthConfig::from_variant("h2-rich").unwrap();
    h2_cfg.source_temperature_k = 1240.0;
    let h2_hot = evaluate_escape_earth(&h2_cfg).unwrap();
    h2_cfg.source_temperature_k = 310.0;
    let h2_cold = evaluate_escape_earth(&h2_cfg).unwrap();
    assert!((h2_cold.ideal_exhaust_speed_m_s - 967.5).abs() < 1.0);
    // Heating T0 by 4x doubles exhaust speed v_e exactly.
    assert!((h2_hot.ideal_exhaust_speed_m_s / h2_cold.ideal_exhaust_speed_m_s - 2.0).abs() < 1e-9);

    // Tsiolkovsky relation matches reported nominal_delta_v and v_e identically.
    assert!(
        (vac_air.ideal_ln_mass_ratio
            - vac_air.nominal_delta_v_m_s / vac_air.ideal_exhaust_speed_m_s)
            .abs()
            < 1e-12
    );

    // 4. Ascent gravity & drag loss refinement convergence on Earth methalox
    let mut m_coarse = EscapeEarthConfig::from_variant("methalox").unwrap();
    m_coarse.dt_s = 0.5;
    let mut m_fine = m_coarse.clone();
    m_fine.dt_s = 0.125;
    let r_coarse = evaluate_escape_earth(&m_coarse).unwrap();
    let r_fine = evaluate_escape_earth(&m_fine).unwrap();
    assert!(r_coarse.ascent_orbit_achieved && r_fine.ascent_orbit_achieved);
    assert_eq!(r_fine.verdict, "feasible-ascent");
    let gl_c = r_coarse.ascent_gravity_loss_m_s.unwrap();
    let gl_f = r_fine.ascent_gravity_loss_m_s.unwrap();
    assert!((gl_c - gl_f).abs() / gl_f.max(1.0) < 0.02);

    // 5. Silt moonlet small-body variant reaches orbit with cold gas
    let mut silt_cfg = EscapeEarthConfig::from_variant("silt-moonlet").unwrap();
    silt_cfg.predict_mass_kg = Some(1.0);
    let silt = evaluate_escape_earth(&silt_cfg).unwrap();
    assert!(silt.prediction_log10_error.is_some());
    assert!(silt.payload_only_twr > 10.0);
}

#[test]
fn what_if_missions_reproduce_closed_forms_and_refuse_out_of_domain() {
    // 1. Containment limit
    let ok_tank = evaluate_containment_limit(&ContainmentRequest {
        internal_pressure_pa: 20_000.0,
        radius_m: 0.025,
        thickness_m: 0.002,
        failure_stress_pa: 500_000.0,
        predict_stress_pa: Some(250_000.0),
    })
    .unwrap();
    assert!((ok_tank.hoop_stress_pa - 250_000.0).abs() < 1e-9);
    assert!((ok_tank.axial_stress_pa - 125_000.0).abs() < 1e-9);
    assert_eq!(ok_tank.verdict, "containment-within-limit");
    assert!(ok_tank.prediction_log10_error.unwrap() < 1e-9);

    let thick_refusal = evaluate_containment_limit(&ContainmentRequest {
        radius_m: 0.02,
        thickness_m: 0.005, // t/r = 0.25 > 0.1
        ..Default::default()
    });
    assert!(thick_refusal.is_err());

    // 2. Fifteen kiloton gap (~17.1 decades, ~4.5e5 m^3 at 300 bar)
    let kt = evaluate_fifteen_kiloton_gap(&FifteenKilotonRequest::default()).unwrap();
    assert!(kt.expansion_work_j > 4.0e-4 && kt.expansion_work_j < 6.0e-4);
    assert!(kt.gap_decades > 16.5 && kt.gap_decades < 17.8);
    assert!(kt.volume_needed_at_300bar_m3 > 3.5e5 && kt.volume_needed_at_300bar_m3 < 6.0e5);
    assert!(
        evaluate_fifteen_kiloton_gap(&FifteenKilotonRequest {
            overpressure_pa: 2.0e8, // Z > 1.15 triggers RK real-gas refusal
            ..Default::default()
        })
        .is_err()
    );

    // 3. Planet binding budget
    let pb = evaluate_planet_binding_budget(&PlanetBindingRequest::default()).unwrap();
    assert!((pb.binding_energy_j - 2.24e32).abs() < 1e29);
    assert!(pb.required_lorentz_gamma > 1.0e19 && pb.required_lorentz_gamma < 3.0e19);
    assert_eq!(pb.verdict, "relativistic-required");
    assert!(
        evaluate_planet_binding_budget(&PlanetBindingRequest {
            newtonian_exit_speed_m_s: Some(3.0e8),
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn escape_earth_all_variants_and_validation_refusals() {
    for preset in [
        "default",
        "cold-gas",
        "vacuum-air",
        "h2-rich",
        "heated-gas",
        "methalox",
        "ntr-h2",
        "lunar",
        "moon",
        "silt-moonlet",
    ] {
        let cfg = EscapeEarthConfig::from_variant(preset).expect(preset);
        let report = evaluate_escape_earth(&cfg).expect(preset);
        assert!(!report.verdict.is_empty());
        assert!(report.ideal_exhaust_speed_m_s.is_finite());
    }
    assert!(EscapeEarthConfig::from_variant("no-such-preset").is_err());

    let mut mars_escape = EscapeEarthConfig::from_variant("methalox").unwrap();
    mars_escape.origin = "mars".to_owned();
    mars_escape.target_mode = "escape".to_owned();
    let mars_rep = evaluate_escape_earth(&mars_escape).expect("mars escape");
    assert!(mars_rep.nominal_delta_v_m_s > 4_000.0);

    let mut earth_escape = EscapeEarthConfig::from_variant("ntr-h2").unwrap();
    earth_escape.target_mode = "escape".to_owned();
    let earth_esc = evaluate_escape_earth(&earth_escape).expect("earth escape");
    assert!(earth_esc.nominal_delta_v_m_s > 11_000.0);

    let invalid_cases: &[fn(&mut EscapeEarthConfig)] = &[
        |c| c.source_temperature_k = 10.0,
        |c| c.source_pressure_pa = 10.0,
        |c| c.ambient_pressure_pa = -1.0,
        |c| c.nozzle_area_ratio = 0.5,
        |c| c.throat_area_m2 = 0.0,
        |c| c.payload_mass_kg = 0.0,
        |c| c.stages = 0,
        |c| c.structural_ratio_eps = 0.9,
        |c| c.dt_s = 0.0,
        |c| c.predict_mass_kg = Some(-5.0),
        |c| c.composition = "unobtanium".to_owned(),
        |c| c.origin = "pluto".to_owned(),
        |c| c.target_mode = "warp".to_owned(),
    ];
    for mutate in invalid_cases {
        let mut cfg = EscapeEarthConfig::default();
        mutate(&mut cfg);
        assert!(evaluate_escape_earth(&cfg).is_err());
    }
}

#[test]
fn what_if_validation_errors_are_explicit() {
    let bad_containment = [
        ContainmentRequest {
            internal_pressure_pa: -1.0,
            ..Default::default()
        },
        ContainmentRequest {
            radius_m: 0.0,
            ..Default::default()
        },
        ContainmentRequest {
            thickness_m: 0.0,
            ..Default::default()
        },
        ContainmentRequest {
            failure_stress_pa: 0.0,
            ..Default::default()
        },
    ];
    for req in bad_containment {
        assert!(evaluate_containment_limit(&req).is_err());
    }

    let bad_kiloton = [
        FifteenKilotonRequest {
            volume_m3: 0.0,
            ..Default::default()
        },
        FifteenKilotonRequest {
            overpressure_pa: 0.0,
            ..Default::default()
        },
        FifteenKilotonRequest {
            ambient_pressure_pa: 0.0,
            ..Default::default()
        },
        FifteenKilotonRequest {
            temperature_k: 10.0,
            ..Default::default()
        },
        FifteenKilotonRequest {
            target_kilotons: 0.0,
            ..Default::default()
        },
    ];
    for req in bad_kiloton {
        assert!(evaluate_fifteen_kiloton_gap(&req).is_err());
    }

    assert!(
        evaluate_planet_binding_budget(&PlanetBindingRequest {
            gas_mass_kg: 0.0,
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        evaluate_planet_binding_budget(&PlanetBindingRequest {
            newtonian_exit_speed_m_s: Some(0.0),
            ..Default::default()
        })
        .is_err()
    );
    assert!(
        evaluate_planet_binding_budget(&PlanetBindingRequest {
            target_body: "krypton".to_owned(),
            ..Default::default()
        })
        .is_err()
    );

    // Exact structural mass-ratio cutoff 1/eps rejects configurations inside [1/eps, (1+eps)/eps).
    let mut edge_cfg = EscapeEarthConfig::from_variant("ntr-h2").unwrap();
    edge_cfg.stages = 1;
    edge_cfg.structural_ratio_eps = 0.35; // true cutoff = 2.857..., buggy (1+eps)/eps = 3.857...
    edge_cfg.origin = "earth".to_owned();
    edge_cfg.target_mode = "orbit".to_owned();
    edge_cfg.ambient_pressure_pa = 0.0;
    edge_cfg.source_temperature_k = 2800.0;
    let edge_rep = evaluate_escape_earth(&edge_cfg).expect("evaluate edge cutoff");
    assert!((edge_rep.single_stage_cutoff_ratio - (1.0 / 0.35)).abs() < 1e-12);
    let edge_r = edge_rep.ideal_ln_mass_ratio.exp();
    assert!(
        edge_r > edge_rep.single_stage_cutoff_ratio
            && edge_r < (1.0 + edge_cfg.structural_ratio_eps) / edge_cfg.structural_ratio_eps,
        "test setup expected stage_r={edge_r} strictly inside [1/eps, (1+eps)/eps)"
    );
    assert!(
        edge_rep.staged_payload_ratio.is_none(),
        "stage_r >= 1/eps must not produce a clamped bogus staged_payload_ratio: {:?}",
        edge_rep.staged_payload_ratio
    );
}
