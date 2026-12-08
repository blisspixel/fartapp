//! Service tests for Wave 11 Post-3.0 Expansion Packs and G5 Consortium.

use fart_services::expansions::{
    apocalypse_budget_json, bubble_json, chemistry_hazard_json, extreme_pack_json,
    run_g5_consortium_json,
};

#[test]
fn wave11_expansion_services_and_g5_consortium_work() {
    assert!(bubble_json(2.0).unwrap().contains("minnaert_frequency_hz"));
    assert!(bubble_json(-1.0).is_err());
    assert!(
        chemistry_hazard_json(0.1, 0.0)
            .expect("valid chemistry")
            .contains("separation_invariant")
    );
    assert!(chemistry_hazard_json(-1.0, 0.0).is_err());
    assert!(
        extreme_pack_json("cosmological", 1.0)
            .unwrap()
            .contains("COSMOLOGICAL INITIAL DATA")
    );
    assert!(extreme_pack_json("bad", 1.0).is_err());

    let g5 = run_g5_consortium_json().expect("g5");
    assert!(g5.contains("\"dropout_recovered\":true"));
    assert!(g5.contains("\"held_out_passed\":true"));
    assert!(g5.contains("\"private_reasoning_traces_collected\":false"));

    assert!(
        apocalypse_budget_json("planetary", 1e33)
            .unwrap()
            .contains("exceeds_gravitational_binding_energy_budget")
    );
    assert!(apocalypse_budget_json("bad", 1.0).is_err());
}
