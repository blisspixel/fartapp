//! Core tests for Wave 11 Post-3.0 Expansion Packs: Rayleigh-Plesset bubbles,
//! 8-layer chemistry/hazard separation, 8 universal/extreme packs, and
//! Apocalypse Mode energy-budget gates.

use fart_core::expansions::{
    evaluate_apocalypse_budget, evaluate_chemistry_and_hazard, evaluate_extreme_pack,
    simulate_rayleigh_plesset_bubble,
};

#[test]
fn rayleigh_plesset_chemistry_extreme_packs_and_apocalypse_budgets_verify() {
    let b = simulate_rayleigh_plesset_bubble(2e-3, 101_325.0, 998.0, 0.0728, 1e-3, 1.4, 1.15)
        .expect("bubble");
    assert!(b.minnaert_frequency_hz > 1000.0 && b.minnaert_frequency_hz < 3000.0);
    assert!(b.min_radius_m > 0.0 && b.max_radius_m >= b.min_radius_m);
    assert_eq!(b.gas_mass_residual_kg, 0.0);
    assert!(
        simulate_rayleigh_plesset_bubble(-1.0, 101_325.0, 998.0, 0.07, 1e-3, 1.4, 1.1).is_err()
    );

    // Odor detectable != hazardous; undetectable != safe.
    let c1 = evaluate_chemistry_and_hazard(0.2, 0.0);
    assert_eq!(c1.layers.len(), 8);
    assert!(c1.observer_detectable && !c1.hazard_flagged);
    let c2 = evaluate_chemistry_and_hazard(0.0, 100.0);
    assert!(!c2.observer_detectable && c2.hazard_flagged);

    // All 8 universal & extreme packs.
    for (pack, scale, bio_disabled) in [
        ("rarefied", 1e-4, false),
        ("orbital", 0.05, false),
        ("planetary", 1.0, true),
        ("plasma-mhd", 0.1, true),
        ("stellar", 1.0, true),
        ("relativistic", 0.8, true),
        ("alternate-dimensional", 1e-6, true),
        ("cosmological", 1.0, true),
    ] {
        let res = evaluate_extreme_pack(pack, scale).expect("pack");
        assert_eq!(res.biological_model_disabled, bio_disabled);
        assert!(res.primary_metric_value > 0.0);
    }
    let cosmo = evaluate_extreme_pack("cosmological", 1.0).unwrap();
    assert!(cosmo.classification.contains("COSMOLOGICAL INITIAL DATA"));
    assert!(
        evaluate_extreme_pack("rarefied", 1e-1)
            .unwrap()
            .classification
            == "continuum"
    );
    assert!(
        evaluate_extreme_pack("rarefied", 1e-6)
            .unwrap()
            .classification
            == "free_molecular"
    );
    assert!(evaluate_extreme_pack("unknown", 1.0).is_err());
    assert!(evaluate_extreme_pack("rarefied", -1.0).is_err());

    // Apocalypse Mode energy-budget tiers.
    let a1 = evaluate_apocalypse_budget("laboratory", 1e-3).unwrap();
    assert_eq!(
        a1.consequence_status,
        "negligible_below_structural_threshold"
    );
    let a2 = evaluate_apocalypse_budget("planetary", 1e30).unwrap();
    assert_eq!(a2.consequence_status, "sub_binding_local_perturbation_only");
    let a3 = evaluate_apocalypse_budget("stellar", 1e42).unwrap();
    assert_eq!(
        a3.consequence_status,
        "exceeds_gravitational_binding_energy_budget"
    );
    assert!(evaluate_apocalypse_budget("nope", 1.0).is_err());
    assert!(evaluate_apocalypse_budget("planetary", 0.0).is_err());
}
