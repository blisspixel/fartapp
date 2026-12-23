//! Verification tests for rarefied gas dynamics (#107).

use std::f64::consts::PI;

use fart_core::rarefied::{
    FreeMolecularRequest, KnudsenRegime, SlipFlowRequest, TpmcRequest, classify_knudsen,
    clausing_factor_cylinder, evaluate_free_molecular_effusion, evaluate_slip_flow,
    mems_valve_preset, run_tpmc_cylinder_transmission,
};

#[test]
fn slip_flow_continuum_limit_and_transitional_refusal() {
    assert_eq!(classify_knudsen(0.0).unwrap(), KnudsenRegime::Continuum);
    assert_eq!(classify_knudsen(0.05).unwrap(), KnudsenRegime::SlipFlow);
    assert_eq!(
        classify_knudsen(1.0).unwrap(),
        KnudsenRegime::TransitionalDsmcRequired
    );
    assert_eq!(
        classify_knudsen(15.0).unwrap(),
        KnudsenRegime::FreeMolecular
    );
    assert!(classify_knudsen(-0.1).is_err());

    let mut prev_corr = 1.0;
    for kn in [0.08, 0.02, 0.005, 1e-6, 0.0] {
        let rep = evaluate_slip_flow(&SlipFlowRequest {
            knudsen_number: kn,
            ..Default::default()
        })
        .expect("valid slip/continuum");
        assert!(rep.relative_conductance_correction <= prev_corr);
        prev_corr = rep.relative_conductance_correction;
    }
    let zero_kn = evaluate_slip_flow(&SlipFlowRequest {
        knudsen_number: 0.0,
        ..Default::default()
    })
    .unwrap();
    assert!((zero_kn.maxwell_slip_multiplier - 1.0).abs() < 1e-12);
    assert!((zero_kn.relative_conductance_correction).abs() < 1e-12);

    // Transitional and free-molecular regimes refuse slip approximation honestly.
    assert!(
        evaluate_slip_flow(&SlipFlowRequest {
            knudsen_number: 0.5,
            ..Default::default()
        })
        .unwrap_err()
        .contains("DSMC")
    );
    assert!(
        evaluate_slip_flow(&SlipFlowRequest {
            knudsen_number: 12.0,
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn free_molecular_effusion_and_seeded_tpmc_agree_with_clausing() {
    // Thin orifice W = 1.0 matches closed-form effusion flux exactly.
    let req = FreeMolecularRequest::default();
    let eff = evaluate_free_molecular_effusion(&req).expect("effusion");
    assert!((eff.clausing_transmission_prob - 1.0).abs() < 1e-12);
    let expected_mdot = req.upstream_pressure_pa * req.area_m2
        / (2.0 * PI * req.specific_gas_constant_j_kg_k * req.temperature_k).sqrt();
    assert!((eff.initial_mass_flux_kg_s - expected_mdot).abs() < 1e-20);

    // Transitional refusal inside effusion call.
    assert!(
        evaluate_free_molecular_effusion(&FreeMolecularRequest {
            knudsen_number: 5.0,
            ..Default::default()
        })
        .unwrap_err()
        .contains("DSMC")
    );

    // Published Clausing benchmark comparisons + independent seeded TPMC cross-check.
    for (lr, expected_clausing) in [(1.0, 0.6720), (5.0, 0.3105), (10.0, 0.1909)] {
        let analytic = clausing_factor_cylinder(lr).expect("clausing");
        assert!(
            (analytic - expected_clausing).abs() < 0.015,
            "L/R={lr}: clausing={analytic}, expected~={expected_clausing}"
        );
        let tpmc_a = run_tpmc_cylinder_transmission(&TpmcRequest {
            length_over_radius: lr,
            particle_count: 15_000,
            seed: 2026,
        })
        .expect("tpmc");
        let tpmc_b = run_tpmc_cylinder_transmission(&TpmcRequest {
            length_over_radius: lr,
            particle_count: 15_000,
            seed: 2026,
        })
        .expect("tpmc deterministic");
        assert_eq!(tpmc_a.transmitted_count, tpmc_b.transmitted_count);
        assert!(
            tpmc_a.z_score.abs() < 3.5,
            "TPMC vs Clausing L/R={lr}: p={} clausing={} se={} z={}",
            tpmc_a.transmission_prob,
            analytic,
            tpmc_a.std_error,
            tpmc_a.z_score
        );
    }

    // Thin orifice TPMC passes 100%.
    let t0 = run_tpmc_cylinder_transmission(&TpmcRequest {
        length_over_radius: 0.0,
        particle_count: 1_000,
        seed: 7,
    })
    .unwrap();
    assert_eq!(t0.transmission_prob, 1.0);

    // MEMS & Cryo-He presets.
    let micro = mems_valve_preset("mems-micro-orifice").unwrap();
    assert!(micro.classical_blowdown_allowed);
    let squeeze = mems_valve_preset("mems-squeeze-film-reed").unwrap();
    assert!(squeeze.classical_blowdown_allowed);
    let cryo = mems_valve_preset("cryo-he-lhc-beamline").unwrap();
    assert!(!cryo.classical_blowdown_allowed);
    assert!(cryo.notes.contains("He II"));
    assert!(mems_valve_preset("missing").is_err());
}
