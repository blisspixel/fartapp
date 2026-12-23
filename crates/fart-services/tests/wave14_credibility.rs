//! CI-enforced NASA-STD-7009B model credibility matrix coverage & Sobol service tests (`#102`).

use fart_services::bench::{sobol_sensitivity_csv, sobol_sensitivity_json};
use fart_services::capability::built_in_models;
use fart_services::credibility::{
    NASA_STD_7009B_FACTORS, NON_ENDORSEMENT_DISCLAIMER, credibility_table_csv,
    credibility_table_json, credibility_table_text, verify_credibility_coverage,
};
use serde_json::Value;

#[test]
fn every_registered_model_has_all_eight_credibility_factors() {
    verify_credibility_coverage().expect("100% credibility coverage for registered models");

    let doc = credibility_table_json(None).expect("credibility json");
    assert_eq!(doc["disclaimer"], NON_ENDORSEMENT_DISCLAIMER);
    let models = built_in_models();
    assert_eq!(doc["model_count"].as_u64().unwrap() as usize, models.len());
    for m in &models {
        let one = credibility_table_json(Some(m.id)).expect("filtered model");
        let rec = &one["models"][0];
        let factors = rec["factors"].as_array().unwrap();
        assert_eq!(factors.len(), 8);
        for (i, &(name, side)) in NASA_STD_7009B_FACTORS.iter().enumerate() {
            assert_eq!(factors[i]["factor"].as_str().unwrap(), name);
            assert_eq!(factors[i]["side"].as_str().unwrap(), side);
        }
    }

    let csv = credibility_table_csv(None).unwrap();
    assert!(csv.contains("SELF-ASSESSMENT ONLY"));
    assert!(csv.contains("gas.flatus-mixture"));
    assert!(csv.contains("valve.two-mass-fsi"));

    let txt = credibility_table_text(Some("interface.wet-mucus")).unwrap();
    assert!(txt.contains("NASA-STD-7009B"));
    assert!(txt.contains("Verification"));

    assert!(credibility_table_json(Some("nonexistent.model")).is_err());
}

#[test]
fn bench_sobol_sensitivity_service_outputs_valid_json_and_csv() {
    let raw = sobol_sensitivity_json("clock-log", 128, 777).unwrap();
    let val: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(val["schema"], "fart.sobol-sensitivity/v1");
    assert_eq!(val["indices"].as_array().unwrap().len(), 4);

    let csv = sobol_sensitivity_csv("clock-log", 128, 777).unwrap();
    assert!(csv.contains("parameter,first_order_s"));
    assert!(csv.contains("area_m2"));
}
