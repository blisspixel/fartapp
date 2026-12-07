//! Analytical verification tests for Rust coupled blowdown and RP-1.

use fart_core::blowdown::{simulate_accurate, simulate_legacy};
use fart_core::rp1::{
    DELTA_NU_CS_HZ, SPEED_OF_LIGHT_M_PER_S, compute_si_coordinates, evaluate_rp1_definition,
};
use fart_domain::blowdown::{
    AccuracyOptions, BlowdownConfig, BlowdownError, MAX_BLOWDOWN_STEPS, StopReason,
};
use fart_domain::restriction::{Area, AreaCompliance, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

fn ref_config(closure: Closure, max_fraction: f64, max_time_s: f64) -> BlowdownConfig {
    let comp = Component::new(
        "ref.gas",
        Mass::new(1.5625).unwrap(),
        SpecificGasConstant::new(200.0).unwrap(),
        IsochoricHeatCapacity::new(400.0).unwrap(),
    )
    .unwrap();
    let state = ReservoirState::new(
        vec![comp],
        Volume::new(1.0).unwrap(),
        Temperature::new(400.0).unwrap(),
    )
    .unwrap();
    BlowdownConfig::new(
        state,
        closure,
        Pressure::new(50_000.0).unwrap(),
        AreaLaw::prescribed(Area::new(0.01).unwrap()),
        DischargeCoefficient::new(1.0).unwrap(),
        max_fraction,
        MAX_BLOWDOWN_STEPS,
        max_time_s,
    )
    .unwrap()
}

#[test]
fn accurate_blowdown_matches_independent_gamma15_complete_and_fixed_times() {
    // Independent analytical references from docs/BLOWDOWN_REFERENCE.md:
    // gamma = 1.5, m0 = 1.5625, R = 200, cv = 400, T0 = 400, V = 1, A = 0.01, Cd = 1, Pb = 50000, P0 = 125000.
    let expected_complete = [
        (Closure::RigidIsothermal, 0.613_602_861_284_642_7_f64),
        (Closure::RigidAdiabatic, 0.449_054_362_518_518_05_f64),
    ];
    let opts = AccuracyOptions::new(1e-10, 0.0, 100_000).unwrap();
    for (closure, want_te) in expected_complete {
        let cfg = ref_config(closure, 0.4, 0.0);
        let (res, ev) = simulate_accurate(&cfg, opts).unwrap();
        assert_eq!(res.stop, StopReason::Equalized);
        assert!(ev.tolerance_satisfied && ev.discharge_complete);
        assert!(
            (res.elapsed_s - want_te).abs() < 2e-11 * want_te,
            "closure={closure:?} got={} want={want_te}",
            res.elapsed_s
        );
        assert!(res.signature.choked_occurred);
        assert!((res.signature.peak_exit_mach - 1.0).abs() < 1e-12);
        assert!(res.signature.formation_number.unwrap() > 0.0);
        assert!(res.signature.dimensionless_duration.unwrap() > 0.0);

        // Fixed-time inside choked regime (t = 0.05 s < tc) and subsonic regime (t = 0.30 s).
        for target_t in [0.05, 0.30] {
            let fixed_cfg = ref_config(closure, 0.4, target_t);
            let (fixed_res, fixed_ev) = simulate_accurate(&fixed_cfg, opts).unwrap();
            assert_eq!(fixed_res.stop, StopReason::MaxTime);
            assert!(fixed_ev.tolerance_satisfied && !fixed_ev.discharge_complete);
            assert!(
                (fixed_res.elapsed_s - target_t).abs() < 2e-10 * target_t,
                "fixed t={target_t} got={}",
                fixed_res.elapsed_s
            );
        }

        // Fixed-time past complete discharge equalizes cleanly.
        let long_cfg = ref_config(closure, 0.4, 2.0 * want_te);
        let (long_res, long_ev) = simulate_accurate(&long_cfg, opts).unwrap();
        assert_eq!(long_res.stop, StopReason::Equalized);
        assert!(long_ev.discharge_complete);
        assert!((long_res.elapsed_s - want_te).abs() < 2e-11 * want_te);
    }
}

#[test]
fn legacy_and_accurate_cover_compliance_no_flow_and_refusals() {
    let opts = AccuracyOptions::new(1e-8, 0.0, 100_000).unwrap();
    // Legacy stepper with fixed time and compliance
    let mut cfg = ref_config(Closure::RigidIsothermal, 0.02, 0.05);
    let legacy = simulate_legacy(&cfg).unwrap();
    assert_eq!(legacy.stop, StopReason::MaxTime);
    assert!((legacy.elapsed_s - 0.05).abs() < 1e-12);
    assert!(legacy.ledgers.mass_residual_kg.abs() < 1e-12);
    assert!(legacy.ledgers.energy_residual_j.abs() < 1e-9);
    assert_eq!(legacy.ledgers.impulse_residual_n_s, 0.0);

    // Zero-area no-flow identity
    let no_flow_cfg = BlowdownConfig::new(
        cfg.reservoir().clone(),
        Closure::RigidAdiabatic,
        cfg.back_pressure(),
        AreaLaw::prescribed(Area::new(0.0).unwrap()),
        cfg.discharge_coefficient(),
        0.1,
        10,
        0.0,
    )
    .unwrap();
    let (nf_res, nf_ev) = simulate_accurate(&no_flow_cfg, opts).unwrap();
    assert_eq!(nf_res.stop, StopReason::NoFlow);
    assert_eq!(nf_ev.evaluations, 0);
    assert!(nf_ev.tolerance_satisfied);

    // Zero-rest-area compliant opening: legacy reaches pressure-tolerance/max-steps, accurate refuses.
    let zero_rest_law = AreaLaw::linear_compliance(
        Area::new(0.0).unwrap(),
        AreaCompliance::new(1e-8).unwrap(),
        Area::new(0.01).unwrap(),
    )
    .unwrap();
    let zr_cfg = BlowdownConfig::new(
        cfg.reservoir().clone(),
        Closure::RigidIsothermal,
        cfg.back_pressure(),
        zero_rest_law,
        cfg.discharge_coefficient(),
        0.1,
        20,
        0.0,
    )
    .unwrap();
    assert!(simulate_legacy(&zr_cfg).is_ok());
    assert_eq!(
        simulate_accurate(&zr_cfg, opts),
        Err(BlowdownError::UnsupportedAccuracyConfig)
    );

    // Capped compliance with positive rest area succeeds in accurate mode.
    let cap_law = AreaLaw::linear_compliance(
        Area::new(0.001).unwrap(),
        AreaCompliance::new(2e-8).unwrap(),
        Area::new(0.002).unwrap(),
    )
    .unwrap();
    cfg = BlowdownConfig::new(
        cfg.reservoir().clone(),
        Closure::RigidAdiabatic,
        cfg.back_pressure(),
        cap_law,
        cfg.discharge_coefficient(),
        0.4,
        MAX_BLOWDOWN_STEPS,
        0.0,
    )
    .unwrap();
    let (cap_res, cap_ev) = simulate_accurate(&cfg, opts).unwrap();
    assert!(cap_ev.discharge_complete && cap_res.signature.compliance_number.unwrap() > 0.0);
    assert!((cap_res.signature.area_expansion_ratio.unwrap() - 2.0).abs() < 1e-12);

    // Budget exhaustion refuses cleanly.
    let tight = AccuracyOptions::new(1e-10, 0.0, 15).unwrap();
    assert_eq!(
        simulate_accurate(&cfg, tight),
        Err(BlowdownError::AccuracyBudgetExhausted)
    );
}

#[test]
fn rp1_definition_event_and_si_coordinates_are_deterministic() {
    let (res, ev, coords) = evaluate_rp1_definition().unwrap();
    assert_eq!(res.stop, StopReason::Equalized);
    assert!(ev.tolerance_satisfied && ev.discharge_complete);
    assert!(!res.signature.choked_occurred);
    assert!(res.mass_out_kg > 0.0 && res.elapsed_s > 0.0);
    assert!(coords.time > 0.0 && coords.pressure > 0.0);

    let unit = compute_si_coordinates(1.0, 1.0, 1.0, 1.0, 1.0, 1.0);
    assert_eq!(unit.time, DELTA_NU_CS_HZ);
    assert!((unit.length - DELTA_NU_CS_HZ / SPEED_OF_LIGHT_M_PER_S).abs() < 1e-12);
}
