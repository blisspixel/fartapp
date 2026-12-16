//! Wave 10 analytical & numerical verification tests for the De Laval nozzle,
//! Rankine-Hugoniot normal shock, Prandtl-Meyer expansion, Redlich-Kwong real-gas
//! compressibility, and Tsiolkovsky / Hohmann orbital propulsion solvers.

use fart_core::propulsion::{
    NozzleRegime, NozzleSpec, OrbitalMissionSpec, STANDARD_GRAVITY_M_S2, builtin_gas_species,
    builtin_nozzle_scenarios, builtin_orbital_bodies, evaluate_orbital_mission, find_gas_species,
    find_nozzle_scenario, find_orbital_body, normal_shock, prandtl_meyer_max_rad,
    prandtl_meyer_rad, redlich_kwong_compressibility, solve_de_laval_nozzle,
};

#[test]
fn textbook_normal_shock_and_prandtl_meyer_identities_hold() {
    // Anderson, Modern Compressible Flow, Appendix B (M1 = 2.0, gamma = 1.4):
    // M2 = sqrt(1/3) = 0.57735027, P2/P1 = 4.5, rho2/rho1 = 8/3, T2/T1 = 1.6875, P02/P01 = 0.72087386
    let ns = normal_shock(2.0, 1.4).unwrap();
    assert!((ns.downstream_mach - (1.0 / 3.0_f64).sqrt()).abs() < 1e-12);
    assert!((ns.p2_over_p1 - 4.5).abs() < 1e-12);
    assert!((ns.rho2_over_rho1 - (8.0 / 3.0)).abs() < 1e-12);
    assert!((ns.t2_over_t1 - 1.6875).abs() < 1e-12);
    assert!((ns.p02_over_p01 - 0.720_873_861_5).abs() < 1e-8);
    assert!((ns.entropy_jump_over_r - (-ns.p02_over_p01.ln())).abs() < 1e-12);
    assert!(ns.entropy_jump_over_r > 0.32);

    // Sonic limit M1 = 1.0 -> trivial jump, zero entropy production.
    let ns1 = normal_shock(1.0, 1.4).unwrap();
    assert!((ns1.downstream_mach - 1.0).abs() < 1e-12);
    assert!((ns1.p02_over_p01 - 1.0).abs() < 1e-12);
    assert!(ns1.entropy_jump_over_r.abs() < 1e-12);

    // Prandtl-Meyer at M = 2.0, gamma = 1.4: exact textbook 26.37976 deg; nu_max = 130.45408 deg.
    let nu2 = prandtl_meyer_rad(2.0, 1.4).unwrap().to_degrees();
    assert!((nu2 - 26.379_76).abs() < 1e-4, "got {nu2}");
    let nu_max = prandtl_meyer_max_rad(1.4).to_degrees();
    assert!((nu_max - 130.454_08).abs() < 1e-4, "got {nu_max}");

    // Error bounds
    assert!(normal_shock(0.9, 1.4).is_err());
    assert!(normal_shock(2.0, 1.0).is_err());
    assert!(prandtl_meyer_rad(0.5, 1.4).is_err());
    assert!(prandtl_meyer_rad(2.0, 2.5).is_err());
}

#[test]
fn de_laval_nozzle_covers_all_six_regimes_with_exact_continuity_and_cf_identities() {
    let base = find_nozzle_scenario("earth-bench-de-laval").unwrap();
    assert_eq!(builtin_nozzle_scenarios().len(), 8);
    assert_eq!(builtin_gas_species().len(), 8);

    // 1. Perfectly expanded design point (A_e/A_t = 1.6875 -> exact M_e = 2.0, P0/Pe = 7.824449)
    let mut design = base.clone();
    design.chamber_pressure_pa = 101_325.0 * 7.824_449_067;
    let ev_des = solve_de_laval_nozzle(&design).unwrap();
    assert_eq!(ev_des.regime, NozzleRegime::PerfectlyExpanded);
    assert!(ev_des.choked);
    assert!((ev_des.exit_mach - 2.0).abs() < 1e-6);
    assert!(ev_des.mass_continuity_residual_rel < 1e-11);
    assert!(ev_des.pressure_thrust_n.abs() < 1e-5);
    assert!(
        (ev_des.effective_exhaust_velocity_m_s
            - ev_des.characteristic_velocity_c_star_m_s * ev_des.thrust_coefficient_cf)
            .abs()
            < 1e-9
    );
    assert!(
        (ev_des.specific_impulse_s - ev_des.effective_exhaust_velocity_m_s / STANDARD_GRAVITY_M_S2)
            .abs()
            < 1e-12
    );

    // 2. No-flow when ambient >= chamber
    let mut noflow = base.clone();
    noflow.ambient_pressure_pa = noflow.chamber_pressure_pa;
    let ev_nf = solve_de_laval_nozzle(&noflow).unwrap();
    assert_eq!(ev_nf.regime, NozzleRegime::NoFlow);
    assert_eq!(ev_nf.mass_flow_kg_s, 0.0);
    assert_eq!(ev_nf.thrust_n, 0.0);

    // 3. Subsonic Venturi (ambient slightly below chamber, above P_sub)
    let mut venturi = base.clone();
    venturi.ambient_pressure_pa = venturi.chamber_pressure_pa * 0.98;
    let ev_sub = solve_de_laval_nozzle(&venturi).unwrap();
    assert_eq!(ev_sub.regime, NozzleRegime::SubsonicVenturi);
    assert!(!ev_sub.choked);
    assert!(ev_sub.throat_mach > ev_sub.exit_mach && ev_sub.throat_mach < 1.0);
    assert!(ev_sub.mass_continuity_residual_rel < 1e-11);

    // 4. Standing normal shock inside diverging bell
    let shock_spec = find_nozzle_scenario("shock-inside-bell").unwrap();
    let ev_sh = solve_de_laval_nozzle(&shock_spec).unwrap();
    assert_eq!(ev_sh.regime, NozzleRegime::ShockInsideNozzle);
    assert!(ev_sh.choked);
    assert!(ev_sh.exit_mach < 1.0);
    let a_s = ev_sh.shock_area_ratio.unwrap();
    assert!(a_s > 1.0 && a_s < shock_spec.area_ratio);
    let ns = ev_sh.shock.unwrap();
    assert!(ns.upstream_mach > 1.0 && ns.downstream_mach < 1.0);
    assert!(ev_sh.entropy_jump_over_r > 0.0);
    assert!(
        ev_sh.mass_continuity_residual_rel < 1e-10,
        "shock continuity residual too large: {}",
        ev_sh.mass_continuity_residual_rel
    );

    // 5. Overexpanded with external oblique shocks + Summerfield separation warning
    let mut over = shock_spec.clone();
    over.chamber_pressure_pa = 650_000.0; // Between P_design and P_shock_exit for eps=2.5
    let ev_ov = solve_de_laval_nozzle(&over).unwrap();
    assert_eq!(ev_ov.regime, NozzleRegime::OverexpandedExternalOblique);
    assert!(ev_ov.exit_mach > 2.4);
    assert!(ev_ov.pressure_thrust_n < 0.0);
    assert!(ev_ov.mass_continuity_residual_rel < 1e-11);

    // Verify Summerfield separation trigger when Pe/Pb < 0.35
    let mut over_sep = over.clone();
    over_sep.area_ratio = 15.0;
    over_sep.chamber_pressure_pa = 7_500_000.0; // Pe ~ 29.6 kPa -> Pe/Pb ~ 0.29 < 0.35
    let ev_sep = solve_de_laval_nozzle(&over_sep).unwrap();
    assert_eq!(ev_sep.regime, NozzleRegime::OverexpandedExternalOblique);
    assert!(ev_sep.summerfield_separation_warning);

    // 6. Underexpanded with Prandtl-Meyer expansion fan (both finite ambient and vacuum)
    let vac = find_nozzle_scenario("vacuum-methalox-upper").unwrap();
    let ev_vac = solve_de_laval_nozzle(&vac).unwrap();
    assert_eq!(ev_vac.regime, NozzleRegime::UnderexpandedPrandtlMeyer);
    assert!(ev_vac.prandtl_meyer_turn_deg.unwrap() > 10.0);
    assert!(ev_vac.specific_impulse_s > 350.0 && ev_vac.specific_impulse_s < 460.0);
    assert!(ev_vac.mass_continuity_residual_rel < 1e-11);

    // 7. All 8 curated aerospace scenarios solve cleanly with 33 axial stations
    for sc in builtin_nozzle_scenarios() {
        let ev = solve_de_laval_nozzle(&sc).unwrap();
        assert_eq!(ev.axial_profile.len(), 33);
        assert!(ev.mass_continuity_residual_rel < 1e-9);
        assert!(ev.entropy_jump_over_r >= 0.0);
        assert!(
            ev.axial_profile
                .windows(2)
                .all(|w| w[1].x_norm > w[0].x_norm)
        );
    }

    // 8. Pure converging nozzle (area_ratio == 1.0)
    let mut conv = base.clone();
    conv.area_ratio = 1.0;
    let ev_conv = solve_de_laval_nozzle(&conv).unwrap();
    assert!((ev_conv.exit_mach - 1.0).abs() < 1e-12);
    assert_eq!(ev_conv.regime, NozzleRegime::UnderexpandedPrandtlMeyer);

    // Validation errors
    let mut bad = base;
    bad.area_ratio = 0.5;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.area_ratio = 2.0;
    bad.molar_mass_kg_mol = 0.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.molar_mass_kg_mol = 0.029;
    bad.gamma = 3.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.gamma = 1.4;
    bad.chamber_pressure_pa = 10.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.chamber_pressure_pa = 500_000.0;
    bad.chamber_temperature_k = 1.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.chamber_temperature_k = 300.0;
    bad.ambient_pressure_pa = -1.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    bad.ambient_pressure_pa = 101_325.0;
    bad.throat_area_m2 = 0.0;
    assert!(solve_de_laval_nozzle(&bad).is_err());
    assert!(find_gas_species("unobtainium").is_none());
    assert!(find_nozzle_scenario("nonexistent").is_none());
}

#[test]
fn redlich_kwong_real_gas_compressibility_and_hohmann_orbital_mechanics_verify() {
    // 1. Redlich-Kwong EOS: zero-pressure ideal limit, moderate-pressure attractive dip, high-P repulsive Z > 1
    let rk0 = redlich_kwong_compressibility(300.0, 0.0, 126.19, 3_395_800.0).unwrap();
    assert_eq!(rk0.compressibility_z, 1.0);
    assert!(!rk0.real_gas_warning);

    // Moderate supercritical CO2 near Tc (T = 330 K, P = 7 MPa): strong attractive dip Z < 0.75
    let rk_co2 = redlich_kwong_compressibility(330.0, 7_000_000.0, 304.128, 7_377_300.0).unwrap();
    assert!(rk_co2.compressibility_z < 0.80 && rk_co2.compressibility_z > 0.30);
    assert!(rk_co2.cubic_residual < 1e-12);
    assert!(rk_co2.real_gas_warning);

    // High-pressure hot N2 (T = 600 K, P = 50 MPa): repulsive Z > 1.1
    let rk_hi = redlich_kwong_compressibility(600.0, 50_000_000.0, 126.19, 3_395_800.0).unwrap();
    assert!(rk_hi.compressibility_z > 1.1);
    assert!(rk_hi.cubic_residual < 1e-12);

    // Subcritical near-dome warning (T < Tc, P > 0.1 Pc)
    let rk_sub = redlich_kwong_compressibility(260.0, 2_000_000.0, 304.128, 7_377_300.0).unwrap();
    assert!(rk_sub.real_gas_warning);
    assert!(rk_sub.regime_note.contains("subcritical"));

    // Validation bounds
    assert!(redlich_kwong_compressibility(0.0, 1e5, 126.0, 3e6).is_err());
    assert!(redlich_kwong_compressibility(300.0, -1.0, 126.0, 3e6).is_err());
    assert!(redlich_kwong_compressibility(300.0, 1e5, 0.0, 3e6).is_err());

    // 2. Orbital mechanics: textbook Earth 400 km LEO -> 35,786 km GEO Hohmann transfer
    assert_eq!(builtin_orbital_bodies().len(), 7);
    assert!(find_orbital_body("tatooine").is_none());

    let leo_geo = evaluate_orbital_mission(&OrbitalMissionSpec {
        body_id: "earth".to_owned(),
        dry_mass_kg: 10_000.0,
        propellant_mass_kg: 30_000.0,
        specific_impulse_s: 380.0,
        thrust_n: Some(1_000_000.0),
        start_altitude_m: 400_000.0,
        target_altitude_m: 35_786_000.0,
    })
    .unwrap();
    assert!(
        (leo_geo.hohmann_dv1_m_s - 2399.2).abs() < 5.0,
        "got {}",
        leo_geo.hohmann_dv1_m_s
    );
    assert!(
        (leo_geo.hohmann_dv2_m_s - 1456.6).abs() < 5.0,
        "got {}",
        leo_geo.hohmann_dv2_m_s
    );
    assert!(
        (leo_geo.hohmann_total_dv_m_s - 3855.8).abs() < 8.0,
        "got {}",
        leo_geo.hohmann_total_dv_m_s
    );
    assert!((leo_geo.transfer_time_s / 3600.0 - 5.295).abs() < 0.05);
    assert!(leo_geo.transfer_feasible);
    assert!(leo_geo.escape_feasible);
    assert!(leo_geo.initial_twr_surface.unwrap() > 2.5);
    assert!(leo_geo.full_burn_time_s.unwrap() > 100.0);

    // 3. Silt micro-moon (matches Desktop Flight & docs/LAB.md circular speed 7.071 mm/s at 20 m radius)
    let silt = evaluate_orbital_mission(&OrbitalMissionSpec {
        body_id: "silt-moonlet".to_owned(),
        dry_mass_kg: 0.004,
        propellant_mass_kg: 0.0001,
        specific_impulse_s: 60.0,
        thrust_n: None,
        start_altitude_m: 10.0,
        target_altitude_m: 30.0,
    })
    .unwrap();
    assert!((silt.start_circular_speed_m_s * 1000.0 - 7.071).abs() < 0.01);
    assert!(silt.transfer_feasible);
    assert!(silt.initial_twr_surface.is_none());

    // Error bounds
    for bad_spec in [
        OrbitalMissionSpec {
            body_id: "bad".to_owned(),
            dry_mass_kg: 1.0,
            propellant_mass_kg: 1.0,
            specific_impulse_s: 300.0,
            thrust_n: None,
            start_altitude_m: 100.0,
            target_altitude_m: 200.0,
        },
        OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 0.0,
            propellant_mass_kg: 1.0,
            specific_impulse_s: 300.0,
            thrust_n: None,
            start_altitude_m: 100.0,
            target_altitude_m: 200.0,
        },
        OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1.0,
            propellant_mass_kg: -1.0,
            specific_impulse_s: 300.0,
            thrust_n: None,
            start_altitude_m: 100.0,
            target_altitude_m: 200.0,
        },
        OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1.0,
            propellant_mass_kg: 1.0,
            specific_impulse_s: 0.0,
            thrust_n: None,
            start_altitude_m: 100.0,
            target_altitude_m: 200.0,
        },
        OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1.0,
            propellant_mass_kg: 1.0,
            specific_impulse_s: 300.0,
            thrust_n: Some(0.0),
            start_altitude_m: 100.0,
            target_altitude_m: 200.0,
        },
        OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1.0,
            propellant_mass_kg: 1.0,
            specific_impulse_s: 300.0,
            thrust_n: None,
            start_altitude_m: -1.0,
            target_altitude_m: 200.0,
        },
    ] {
        assert!(evaluate_orbital_mission(&bad_spec).is_err());
    }

    // Verify NozzleSpec can construct directly with custom non-catalog gas (no RK audit)
    let custom_nozzle = NozzleSpec {
        id: "custom".to_owned(),
        display_name: "Custom Ideal Gas".to_owned(),
        gas_id: "custom".to_owned(),
        molar_mass_kg_mol: 0.020,
        gamma: 1.35,
        critical_temperature_k: None,
        critical_pressure_pa: None,
        chamber_pressure_pa: 1_000_000.0,
        chamber_temperature_k: 1_000.0,
        ambient_pressure_pa: 50_000.0,
        throat_area_m2: 1e-4,
        area_ratio: 4.0,
    };
    let ev_c = solve_de_laval_nozzle(&custom_nozzle).unwrap();
    assert!(ev_c.real_gas_chamber.is_none());
    assert!(ev_c.mass_continuity_residual_rel < 1e-11);
}

#[test]
fn round6_hardening_regressions_nozzle_eos_orbital_and_throat_station() {
    // 1. High-area-ratio Helium nozzle: vacuum must be UnderexpandedPrandtlMeyer (never PerfectlyExpanded)
    //    and P_b = 14.5 Pa (P_design ~ 4.89 Pa) must be OverexpandedExternalOblique with Summerfield warning.
    let he = find_gas_species("helium-he").unwrap();
    let he_vac = NozzleSpec {
        id: "he-eps500-vac".to_owned(),
        display_name: "High-Expansion Helium".to_owned(),
        gas_id: he.id.clone(),
        molar_mass_kg_mol: he.molar_mass_kg_mol,
        gamma: he.gamma,
        critical_temperature_k: Some(he.critical_temperature_k),
        critical_pressure_pa: Some(he.critical_pressure_pa),
        chamber_pressure_pa: 1_000_000.0,
        chamber_temperature_k: 300.0,
        ambient_pressure_pa: 0.0,
        throat_area_m2: 1e-4,
        area_ratio: 500.0,
    };
    let ev_he_vac = solve_de_laval_nozzle(&he_vac).unwrap();
    assert_eq!(ev_he_vac.regime, NozzleRegime::UnderexpandedPrandtlMeyer);
    assert!(ev_he_vac.prandtl_meyer_turn_deg.unwrap() > 2.0);

    let mut he_over = he_vac.clone();
    he_over.ambient_pressure_pa = 14.5;
    let ev_he_over = solve_de_laval_nozzle(&he_over).unwrap();
    assert_eq!(ev_he_over.regime, NozzleRegime::OverexpandedExternalOblique);
    assert!(ev_he_over.summerfield_separation_warning);

    // 2. Ultra-low positive ambient pressure (P0/Pb > f64::MAX) must NOT overflow Prandtl-Meyer!
    let mut he_tiny_pb = he_vac.clone();
    he_tiny_pb.chamber_pressure_pa = 1e9;
    he_tiny_pb.ambient_pressure_pa = 1e-305;
    let ev_tiny = solve_de_laval_nozzle(&he_tiny_pb).unwrap();
    assert_eq!(ev_tiny.regime, NozzleRegime::UnderexpandedPrandtlMeyer);
    assert!(ev_tiny.prandtl_meyer_turn_deg.unwrap().is_finite());

    // 3. Exact throat station index 10 (x = 10/32 = 0.3125, area_ratio = 1.0, mach = throat_mach)
    for sc in builtin_nozzle_scenarios() {
        let ev = solve_de_laval_nozzle(&sc).unwrap();
        let throat_st = &ev.axial_profile[10];
        assert!((throat_st.x_norm - 0.3125).abs() < 1e-12);
        assert!((throat_st.area_ratio - 1.0).abs() < 1e-12);
        assert!((throat_st.mach - ev.throat_mach).abs() < 1e-9);
    }

    // 4. Subcritical 3-real-root Redlich-Kwong EOS selects thermodynamically stable liquid root
    //    (continuous across the 3.8 MPa spinodal instead of jumping from 0.54 to 0.088!).
    let co2 = find_gas_species("co2").unwrap();
    let rk_35 = redlich_kwong_compressibility(
        250.0,
        3_500_000.0,
        co2.critical_temperature_k,
        co2.critical_pressure_pa,
    )
    .unwrap();
    let rk_38 = redlich_kwong_compressibility(
        250.0,
        3_800_000.0,
        co2.critical_temperature_k,
        co2.critical_pressure_pa,
    )
    .unwrap();
    assert!(
        rk_35.compressibility_z < 0.15,
        "expected stable compressed-liquid root near 0.081, got {}",
        rk_35.compressibility_z
    );
    assert!(
        (rk_38.compressibility_z - rk_35.compressibility_z).abs() < 0.02,
        "unexpected jump across spinodal: {} vs {}",
        rk_35.compressibility_z,
        rk_38.compressibility_z
    );
    assert!(rk_35.cubic_residual < 1e-12);

    // Extreme RK inputs fail closed instead of overflowing to NaN/Inf.
    assert!(
        redlich_kwong_compressibility(
            1e-130,
            1e120,
            co2.critical_temperature_k,
            co2.critical_pressure_pa
        )
        .is_err()
    );
    assert!(
        redlich_kwong_compressibility(
            2e6,
            1e5,
            co2.critical_temperature_k,
            co2.critical_pressure_pa
        )
        .is_err()
    );
    assert!(
        redlich_kwong_compressibility(
            300.0,
            2e11,
            co2.critical_temperature_k,
            co2.critical_pressure_pa
        )
        .is_err()
    );

    // 5. Orbital mission zero-transfer exact zero + fail-closed altitude & thrust bounds.
    let zero_xfer = evaluate_orbital_mission(&OrbitalMissionSpec {
        body_id: "earth".to_owned(),
        dry_mass_kg: 1000.0,
        propellant_mass_kg: 0.0,
        specific_impulse_s: 300.0,
        thrust_n: None,
        start_altitude_m: 400_000.0,
        target_altitude_m: 400_000.0,
    })
    .unwrap();
    assert_eq!(zero_xfer.hohmann_dv1_m_s, 0.0);
    assert_eq!(zero_xfer.hohmann_dv2_m_s, 0.0);
    assert_eq!(zero_xfer.hohmann_total_dv_m_s, 0.0);
    assert_eq!(zero_xfer.transfer_time_s, 0.0);
    assert!(zero_xfer.transfer_feasible);

    assert!(
        evaluate_orbital_mission(&OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1000.0,
            propellant_mass_kg: 100.0,
            specific_impulse_s: 300.0,
            thrust_n: None,
            start_altitude_m: 1e150,
            target_altitude_m: 400_000.0,
        })
        .is_err()
    );
    assert!(
        evaluate_orbital_mission(&OrbitalMissionSpec {
            body_id: "earth".to_owned(),
            dry_mass_kg: 1000.0,
            propellant_mass_kg: 100.0,
            specific_impulse_s: 300.0,
            thrust_n: Some(1e-320),
            start_altitude_m: 400_000.0,
            target_altitude_m: 500_000.0,
        })
        .is_err()
    );
}
