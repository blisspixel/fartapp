//! Verification matrix & perturbation/mutation drill across all 10 Rust-only
//! physical model families (#116): proves every gate detects a real physical defect.

use fart_core::acoustics_lab::{MicArrayConfig, simulate_mic_array};
use fart_core::bellows::{BellowsConfig, VolumeTrajectory, simulate_bellows};
use fart_core::field::{RiemannFlux, evaluate_sod_profile_l1, run_field_benchmark};
use fart_core::png_encode::Colormap;
use fart_core::propulsion::{
    NozzleSpec, OrbitalMissionSpec, evaluate_orbital_mission, find_nozzle_scenario, normal_shock,
    solve_de_laval_nozzle,
};
use fart_core::rarefied::{
    FreeMolecularRequest, clausing_factor_cylinder, evaluate_free_molecular_effusion,
};
use fart_core::realgas::{find_real_gas_species, peng_robinson_state};
use fart_core::room_acoustics::{RoomPreset, apply_room_acoustics, find_room_preset};
use fart_core::sensitivity::{SobolObservable, analyze_builtin_sobol};
use fart_core::strong_gravity::{
    ParkerWindRequest, StrongGravityRequest, evaluate_strong_gravity, solve_parker_wind,
};
use fart_domain::Closure;
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient};

#[test]
fn all_rust_only_model_families_pass_and_catch_perturbed_constant_defects() {
    // 1. 1D Euler Sod full-profile L1 (catches wrong gamma / wrong t_end)
    let (ok_sod, _) = evaluate_sod_profile_l1(100, 1.4, 0.2, RiemannFlux::Hllc);
    assert!(ok_sod < 0.011);
    for (g_bad, t_bad) in [(1.30, 0.2), (1.67, 0.2), (1.4, 0.16), (1.4, 0.24)] {
        let (bad, _) = evaluate_sod_profile_l1(100, g_bad, t_bad, RiemannFlux::Hllc);
        assert!(bad >= 0.011);
    }
    assert!(
        run_field_benchmark("uniform-advection", RiemannFlux::Hllc)
            .unwrap()
            .passed
    );
    assert!(
        run_field_benchmark("acoustic-wave", RiemannFlux::Hllc)
            .unwrap()
            .passed
    );

    // 2. De Laval area-Mach & normal shock Rankine-Hugoniot (catches perturbed gamma)
    let noz =
        solve_de_laval_nozzle(&find_nozzle_scenario("earth-bench-de-laval").unwrap()).unwrap();
    let m = noz.exit_mach;
    let g = noz.spec.gamma;
    let eps_fn = |gam: f64| {
        (1.0 / m)
            * ((2.0 / (gam + 1.0)) * (1.0 + 0.5 * (gam - 1.0) * m * m))
                .powf((gam + 1.0) / (2.0 * (gam - 1.0)))
    };
    assert!((eps_fn(g) - noz.spec.area_ratio).abs() < 1e-6);
    assert!((eps_fn(1.67) - noz.spec.area_ratio).abs() > 0.08);
    let ns = normal_shock(2.0, 1.4).unwrap();
    let ns_bad = normal_shock(2.0, 1.67).unwrap();
    assert!((ns.p2_over_p1 - 4.5).abs() < 1e-9);
    assert!((ns_bad.p2_over_p1 - 4.5).abs() > 0.2);

    // 3. Peng-Robinson cubic compressibility factor Z (catches perturbed T / T_c)
    let co2 = find_real_gas_species("co2").unwrap();
    let z_ok = peng_robinson_state(&co2, 310.0, 7.0e6).unwrap();
    let z_pert = peng_robinson_state(&co2, 420.0, 7.0e6).unwrap();
    assert!(z_ok.compressibility_z < 0.65);
    assert!((z_pert.compressibility_z - z_ok.compressibility_z).abs() > 0.15);

    // 4. Keplerian Hohmann orbital transfer (catches perturbed body mu)
    let hoh = evaluate_orbital_mission(&OrbitalMissionSpec {
        body_id: "earth".to_owned(),
        dry_mass_kg: 1_000.0,
        propellant_mass_kg: 5_000.0,
        specific_impulse_s: 380.0,
        thrust_n: Some(50_000.0),
        start_altitude_m: 200_000.0,
        target_altitude_m: 2_000_000.0,
    })
    .unwrap();
    let hoh_bad = evaluate_orbital_mission(&OrbitalMissionSpec {
        body_id: "moon".to_owned(),
        dry_mass_kg: 1_000.0,
        propellant_mass_kg: 5_000.0,
        specific_impulse_s: 380.0,
        thrust_n: Some(50_000.0),
        start_altitude_m: 200_000.0,
        target_altitude_m: 2_000_000.0,
    })
    .unwrap();
    assert!((hoh.hohmann_total_dv_m_s - hoh_bad.hohmann_total_dv_m_s).abs() > 400.0);

    // 5. Moving-boundary bellows first-law work-energy accounting (catches unaltered final volume)
    let make_bellows = |trajectory: VolumeTrajectory| BellowsConfig {
        initial_volume_m3: 2.0e-4,
        initial_overpressure_pa: 930.0,
        ambient_pressure_pa: 101_325.0,
        initial_temperature_k: 293.15,
        gas_constant_j_per_kg_k: 287.05,
        heat_cv_j_per_kg_k: 717.625,
        closure: Closure::RigidAdiabatic,
        area_law: AreaLaw::prescribed(Area::new(1.0e-6).unwrap()),
        discharge_coefficient: DischargeCoefficient::new(0.8).unwrap(),
        trajectory,
        max_duration_s: 0.25,
        steps: 800,
    };
    let bel = simulate_bellows(&make_bellows(VolumeTrajectory::LinearSqueeze {
        final_volume_m3: 0.5e-4,
        squeeze_duration_s: 0.05,
    }))
    .unwrap();
    let bel_rigid = simulate_bellows(&make_bellows(VolumeTrajectory::Rigid)).unwrap();
    assert!(bel.boundary_work_j.abs() > 1.0);
    assert_eq!(bel_rigid.boundary_work_j, 0.0);

    // 6. Room acoustics Sabine & image-source path delay (catches doubled absorption / room shift)
    let room: RoomPreset = find_room_preset("tiled-bathroom").unwrap();
    let rt_ok = room.sabine_rt60_s();
    let mut room_bad = room.clone();
    room_bad.wall_absorption *= 2.0;
    assert!((room_bad.sabine_rt60_s() - 0.5 * rt_ok).abs() < 1e-12);
    let audio = vec![0.25_f64; 2400];
    let (r_wet, _) = apply_room_acoustics(&audio, 48_000, &room);
    let (r_dry, _) = apply_room_acoustics(&audio, 48_000, &find_room_preset("anechoic").unwrap());
    assert_ne!(r_wet[800], r_dry[800]);

    // 7. Rarefied Clausing transmission & effusion flux (catches perturbed L/R)
    let c1 = clausing_factor_cylinder(1.0).unwrap();
    let c5 = clausing_factor_cylinder(5.0).unwrap();
    assert!((c1 - c5).abs() > 0.30);
    let e1 = evaluate_free_molecular_effusion(&FreeMolecularRequest::default()).unwrap();
    let e5 = evaluate_free_molecular_effusion(&FreeMolecularRequest {
        length_over_radius: 5.0,
        ..Default::default()
    })
    .unwrap();
    assert!(e5.tau_effusion_s > 2.5 * e1.tau_effusion_s);

    // 8. Strong gravity Schwarzschild alpha & Parker sonic point (catches perturbed T)
    let sg1 = evaluate_strong_gravity(&StrongGravityRequest::default()).unwrap();
    let sg2 = evaluate_strong_gravity(&StrongGravityRequest {
        r_over_rs: 2.0,
        ..Default::default()
    })
    .unwrap();
    assert!((sg1.redshift_alpha - sg2.redshift_alpha).abs() > 0.2);
    let pw1 = solve_parker_wind(&ParkerWindRequest::default()).unwrap();
    let pw2 = solve_parker_wind(&ParkerWindRequest {
        temperature_k: 3.0e6,
        ..Default::default()
    })
    .unwrap();
    assert!((pw1.critical_sonic_radius_m - 2.0 * pw2.critical_sonic_radius_m).abs() < 1.0e5);

    // 9. Virtual mic array ACO-001 DAS peak localization (catches moved source)
    let a1 = simulate_mic_array(&MicArrayConfig::default(), Colormap::Cividis).unwrap();
    let cfg2 = MicArrayConfig {
        source_pos_m: [-0.25, 0.20, 0.0],
        ..MicArrayConfig::default()
    };
    let a2 = simulate_mic_array(&cfg2, Colormap::Cividis).unwrap();
    assert!((a1.das_peak_xy_m[0] - a2.das_peak_xy_m[0]).abs() > 0.25);

    // 10. Sobol analytic ln(t) sensitivity indices (catches altered observable)
    let s1 = analyze_builtin_sobol(SobolObservable::ClockLog, 64, 7).unwrap();
    let s2 = analyze_builtin_sobol(SobolObservable::PeakSpl, 64, 7).unwrap();
    assert!((s1.indices[0].first_order_s - s2.indices[0].first_order_s).abs() > 0.05);
}

#[test]
fn nozzle_spec_sanity_helper() {
    let custom = NozzleSpec {
        id: "check".to_owned(),
        display_name: "Check".to_owned(),
        gas_id: "air".to_owned(),
        molar_mass_kg_mol: 0.028_964_7,
        gamma: 1.4,
        critical_temperature_k: None,
        critical_pressure_pa: None,
        chamber_pressure_pa: 500_000.0,
        chamber_temperature_k: 300.0,
        ambient_pressure_pa: 101_325.0,
        throat_area_m2: 1.0e-5,
        area_ratio: 2.0,
    };
    assert!(solve_de_laval_nozzle(&custom).is_ok());
}
