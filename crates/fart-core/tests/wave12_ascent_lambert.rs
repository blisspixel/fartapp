//! Wave 12 textbook verification tests for multi-stage gravity-turn ascent ODEs,
//! ISA/Mars atmospheres, transonic drag, universal-variable Lambert solver, and
//! patched-conic interplanetary porkchop transfers.

use fart_core::ascent::{
    AU_M, AtmosphereModel, MU_SUN_M3_S2, SECONDS_PER_DAY, builtin_launch_vehicles, builtin_planets,
    evaluate_interplanetary_transfer, find_launch_vehicle, find_planet, simulate_multistage_ascent,
    solve_lambert_universal, transonic_cd,
};

#[test]
fn atmosphere_models_and_transonic_drag_match_textbook_values() {
    // Earth ISA 1976 sea level, tropopause (11 km), and high vacuum (>120 km)
    let (p0, rho0, a0) = AtmosphereModel::EarthIsa1976.sample(0.0);
    assert!((p0 - 101_325.0).abs() < 1e-6);
    assert!((rho0 - 1.225).abs() < 1e-3);
    assert!((a0 - 340.29).abs() < 0.1);

    let (p11, rho11, a11) = AtmosphereModel::EarthIsa1976.sample(11_000.0);
    assert!((p11 - 22_632.06).abs() < 5.0);
    assert!((rho11 - 0.3639).abs() < 0.005);
    assert!((a11 - 295.07).abs() < 0.2);

    let (p_hi, rho_hi, _) = AtmosphereModel::EarthIsa1976.sample(150_000.0);
    assert_eq!(p_hi, 0.0);
    assert_eq!(rho_hi, 0.0);

    // Mars exponential surface & scale height
    let (pm0, rhom0, am0) = AtmosphereModel::MarsExponential.sample(0.0);
    assert!((pm0 - 610.0).abs() < 1e-6);
    assert!((rhom0 - 0.01538).abs() < 0.001);
    assert!((am0 - 226.1).abs() < 1.5);

    // Transonic drag rises smoothly near M = 1.05 and exceeds subsonic baseline
    let cd_sub = transonic_cd(0.5, 0.30);
    let cd_trans = transonic_cd(1.05, 0.30);
    let cd_sup = transonic_cd(3.0, 0.30);
    assert!((cd_sub - 0.30).abs() < 1e-12);
    assert!(cd_trans > 0.52);
    assert!(cd_sup > cd_sub && cd_sup < cd_trans);
}

#[test]
fn multistage_gravity_turn_ascent_reaches_orbit_with_realistic_max_q_and_losses() {
    assert_eq!(builtin_launch_vehicles().len(), 4);
    assert!(find_launch_vehicle("nonexistent").is_none());

    // 1. Earth 2-Stage Methalox LEO Launcher: realistic Max-Q, 2 stages, reaches safe LEO!
    let earth_v = find_launch_vehicle("earth-leo-two-stage").unwrap();
    let ev = simulate_multistage_ascent(&earth_v).unwrap();
    assert!(ev.liftoff_twr > 1.2 && ev.liftoff_twr < 2.2);
    assert!(ev.ideal_vacuum_dv_m_s > 9_000.0 && ev.ideal_vacuum_dv_m_s < 11_500.0);
    assert!(
        ev.max_q_pa > 8_000.0 && ev.max_q_pa < 80_000.0,
        "unexpected Earth Max-Q {} Pa",
        ev.max_q_pa
    );
    assert!(ev.gravity_loss_m_s > 400.0 && ev.gravity_loss_m_s < 2_500.0);
    assert!(
        ev.drag_loss_m_s > 15.0 && ev.drag_loss_m_s < 800.0,
        "unexpected drag_loss_m_s={}",
        ev.drag_loss_m_s
    );
    assert!(ev.pressure_loss_m_s > 10.0);
    assert!(
        ev.orbit_achieved,
        "Earth 2-stage failed to reach LEO: pe={} m, ap={:?} m, e={}, v={} m/s",
        ev.final_periapsis_altitude_m,
        ev.final_apoapsis_altitude_m,
        ev.final_eccentricity,
        ev.final_speed_m_s
    );
    assert!(!ev.stage_events.is_empty());
    assert!(ev.trajectory.len() >= 10 && ev.trajectory.len() <= 48);

    // 2. Mars Ascent Vehicle, Lunar Ascent Stage, and Silt Seed Hopper all succeed cleanly!
    for id in [
        "mars-ascent-vehicle",
        "lunar-ascent-stage",
        "silt-seed-hopper",
    ] {
        let v = find_launch_vehicle(id).unwrap();
        let res = simulate_multistage_ascent(&v).unwrap();
        assert!(
            res.orbit_achieved,
            "{id} failed orbit: pe={} m, e={}, v={} m/s",
            res.final_periapsis_altitude_m, res.final_eccentricity, res.final_speed_m_s
        );
        if v.atmosphere == AtmosphereModel::Vacuum {
            assert_eq!(res.max_q_pa, 0.0);
            assert_eq!(res.drag_loss_m_s, 0.0);
        }
    }

    // 3. Insufficient liftoff TWR <= 1 fails closed!
    let mut heavy = earth_v;
    heavy.payload_mass_kg = 500_000.0;
    assert!(simulate_multistage_ascent(&heavy).is_err());
}

#[test]
fn universal_lambert_and_earth_mars_patched_conic_porkchop_match_jpl_values() {
    assert_eq!(builtin_planets().len(), 4);
    assert!(find_planet("pluto-9").is_none());

    // 1. Textbook Earth -> Mars Hohmann transfer:
    // TOF ~ 258.9 days, synodic period ~ 779.9 days, v_inf_dep ~ 2.94 km/s, C3 ~ 8.67 km^2/s^2,
    // v_inf_arr ~ 2.65 km/s, Oberth dv_dep ~ 3.60 km/s (from 250 km LEO), dv_arr ~ 2.11 km/s (into 250 km LMO).
    let em = evaluate_interplanetary_transfer("earth", "mars", None, None).unwrap();
    assert!(
        (em.hohmann_tof_days - 258.9).abs() < 2.0,
        "got {}",
        em.hohmann_tof_days
    );
    assert!(
        (em.synodic_period_days - 779.9).abs() < 3.0,
        "got {}",
        em.synodic_period_days
    );
    assert!(
        (em.v_inf_depart_m_s - 2_945.0).abs() < 40.0,
        "got {}",
        em.v_inf_depart_m_s
    );
    assert!(
        (em.v_inf_arrive_m_s - 2_650.0).abs() < 40.0,
        "got {}",
        em.v_inf_arrive_m_s
    );
    assert!(
        (em.c3_depart_km2_s2 - 8.67).abs() < 0.3,
        "got {}",
        em.c3_depart_km2_s2
    );
    assert!(
        (em.dv_depart_m_s - 3_590.0).abs() < 120.0,
        "got {}",
        em.dv_depart_m_s
    );
    assert!(
        (em.dv_arrive_m_s - 2_100.0).abs() < 120.0,
        "got {}",
        em.dv_arrive_m_s
    );
    assert!(em.porkchop_grid.len() >= 50);
    assert!(em.optimal_cell.total_dv_m_s <= em.total_dv_m_s + 250.0);

    // 2. Non-180-deg fast Type-I Earth -> Mars transfer (200 days, 145 deg) solves via universal Lambert to < 1e-10!
    let fast = evaluate_interplanetary_transfer("earth", "mars", Some(200.0), Some(145.0)).unwrap();
    assert!(fast.lambert_tof_residual_rel < 1e-10);
    assert!(fast.total_dv_m_s > em.total_dv_m_s);

    // 3. Direct hyperbolic Lambert arc check (very short 60-day Earth->Mars transfer -> z < 0!)
    let r1 = [AU_M, 0.0];
    let ang = 75.0_f64.to_radians();
    let r2 = [1.523679 * AU_M * ang.cos(), 1.523679 * AU_M * ang.sin()];
    let hyp = solve_lambert_universal(r1, r2, 60.0 * SECONDS_PER_DAY, MU_SUN_M3_S2).unwrap();
    assert!(
        hyp.universal_z < 0.0,
        "expected hyperbolic z < 0, got {}",
        hyp.universal_z
    );
    assert!(hyp.tof_residual_rel < 1e-10);

    // 4. Inner-planet Earth -> Venus & outer Earth -> Jupiter both solve cleanly
    let ev_ven = evaluate_interplanetary_transfer("earth", "venus", None, None).unwrap();
    assert!((ev_ven.hohmann_tof_days - 146.1).abs() < 2.0);
    let ev_jup = evaluate_interplanetary_transfer("earth", "jupiter", None, None).unwrap();
    assert!(ev_jup.hohmann_tof_days > 950.0 && ev_jup.hohmann_tof_days < 1050.0);

    // 5. Validation errors
    assert!(evaluate_interplanetary_transfer("earth", "earth", None, None).is_err());
    assert!(evaluate_interplanetary_transfer("earth", "mars", Some(2.0), None).is_err());
    assert!(evaluate_interplanetary_transfer("earth", "mars", None, Some(5.0)).is_err());
}

#[test]
fn round7_ascent_lambert_and_field3d_regressions() {
    // 1. US76 mesopause isothermal layer (84.852 km .. 86 km) is continuous & finite
    let (p85, rho85, a85) = AtmosphereModel::EarthIsa1976.sample(85_500.0);
    assert!(p85 > 0.1 && p85 < 1.0, "p85={p85}");
    assert!(rho85 > 0.0 && a85 > 250.0 && a85 < 300.0);

    // 2. Transonic Cd(M) is C0-continuous with single peak at M = 1.05
    for &(m_lo, m_hi) in &[(0.799, 0.801), (1.049, 1.051), (1.299, 1.301)] {
        let diff = (transonic_cd(m_hi, 0.30) - transonic_cd(m_lo, 0.30)).abs();
        assert!(diff < 0.01, "discontinuity across {m_lo}..{m_hi}: {diff}");
    }
    assert!(transonic_cd(1.05, 0.30) > transonic_cd(0.95, 0.30));
    assert!(transonic_cd(1.05, 0.30) > transonic_cd(1.15, 0.30));

    // 3. Exact 180-deg Lambert arbitrary TOF (shorter & longer than Hohmann 258.9 d)
    let em_hoh = evaluate_interplanetary_transfer("earth", "mars", None, None).unwrap();
    let em_short = evaluate_interplanetary_transfer("earth", "mars", Some(200.0), Some(180.0))
        .expect("180-deg short TOF should solve cleanly");
    assert!(em_short.lambert_tof_residual_rel < 1e-10);
    assert!(em_short.total_dv_m_s > em_hoh.total_dv_m_s);
    let em_long = evaluate_interplanetary_transfer("earth", "mars", Some(320.0), Some(180.0))
        .expect("180-deg long TOF should solve cleanly");
    assert!(em_long.lambert_tof_residual_rel < 1e-10);
    assert!(em_long.total_dv_m_s > em_hoh.total_dv_m_s);

    // 4. Fast hyperbolic Lambert at dnu = 60 deg, TOF = 40 days (exercises y->0 lower-bound bisection)
    let r1 = [AU_M, 0.0];
    let ang = 60.0_f64.to_radians();
    let r2 = [1.523679 * AU_M * ang.cos(), 1.523679 * AU_M * ang.sin()];
    let hyp = solve_lambert_universal(r1, r2, 40.0 * SECONDS_PER_DAY, MU_SUN_M3_S2)
        .expect("fast hyperbolic 60-deg arc must bracket cleanly");
    assert!(hyp.universal_z < 0.0, "z={}", hyp.universal_z);
    assert!(hyp.tof_residual_rel < 1e-10);

    // 5. Vehicle pitchover & safe-periapsis validation fails closed
    let mut bad_v = find_launch_vehicle("earth-leo-two-stage").unwrap();
    bad_v.pitchover_altitude_m = -10.0;
    assert!(simulate_multistage_ascent(&bad_v).is_err());
    let mut bad_pe = find_launch_vehicle("earth-leo-two-stage").unwrap();
    bad_pe.min_safe_periapsis_m = -5.0;
    assert!(simulate_multistage_ascent(&bad_pe).is_err());

    // 6. Porkchop cells carry explicit (row, col) coordinates in 0..9
    assert!(em_hoh.porkchop_grid.iter().all(|c| c.row < 9 && c.col < 9));

    // 7. Quiescent uniform 3D Euler grid is accepted by step_dt_checked
    let mut grid = fart_core::field3d::Grid3D::room_puff(4, 4, 4, 0.05, 1.4);
    let ambient = fart_core::field3d::Cons3D::from_primitive(1.2, 0.0, 0.0, 0.0, 101_325.0, 1.4);
    grid.cells.fill(ambient);
    let dt_taken = grid.step_dt_checked(1e-5);
    assert!(
        dt_taken.is_ok(),
        "quiescent uniform 3D grid must not be rejected by step_dt_checked: {dt_taken:?}"
    );
}
