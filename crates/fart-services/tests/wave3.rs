//! Integration tests for CapabilityService, ModelRegistry, PresentationSelection,
//! Ontology conformance corpora, offline NL `ask --dry-run`, and Rust `walk` / `reference`.

use fart_domain::blowdown::AccuracyOptions;
use fart_domain::ontology::{FallbackPolicy, LawContextRef};
use fart_services::ask::{MAX_ASK_BYTES, compile_dry_run};
use fart_services::capability::{
    inspect_capabilities, inspect_model_json, model_registry_json, select_presentation,
    verify_ontology_corpus,
};
use fart_services::walk::{inspect_reference_pfft_json, refine_walk, simulate_walk};

#[test]
fn capability_service_model_registry_and_presentation_selection_behave_honestly() {
    let reg = model_registry_json();
    assert_eq!(reg["universal_score"], serde_json::Value::Null);
    assert_eq!(reg["models"].as_array().unwrap().len(), 12);
    assert!(inspect_model_json("gas.flatus-mixture").is_some());
    assert!(inspect_model_json("valve.two-mass-fsi").is_some());
    assert!(inspect_model_json("interface.wet-mucus").is_some());
    assert!(inspect_model_json("uq.sobol-saltelli-jansen").is_some());
    assert!(inspect_model_json("mission.escape-earth-by-nozzle").is_some());
    assert!(inspect_model_json("acoustics.array-planetary").is_some());
    assert!(inspect_model_json("rarefied.gas-dynamics").is_some());
    assert!(inspect_model_json("physics.strong-gravity").is_some());
    assert!(inspect_model_json("forensic.audio-inference").is_some());
    assert!(inspect_model_json("continuum.quasi-steady-coupled-blowdown").is_some());
    assert!(inspect_model_json("nonexistent").is_none());

    let earth = LawContextRef::new("earth.continuum.si", "v0alpha1").unwrap();
    let earth_caps = inspect_capabilities(&earth);
    assert_eq!(earth_caps["registered"], true);
    assert_eq!(earth_caps["earth_defaults_injected"], false);
    assert!(earth_caps["capabilities"].as_array().unwrap().len() >= 5);

    let opaque = LawContextRef::new("conformance.opaque.minimal", "v0alpha1").unwrap();
    let opaque_caps = inspect_capabilities(&opaque);
    assert_eq!(opaque_caps["capabilities"].as_array().unwrap().len(), 1);

    let unknown = LawContextRef::new("unknown.law", "v9").unwrap();
    assert_eq!(inspect_capabilities(&unknown)["registered"], false);

    // Presentation selection never falls back implicitly.
    let exact = select_presentation(
        "fr",
        &["en", "fr"],
        FallbackPolicy::StrictNoFallback,
        &["en"],
    );
    assert_eq!(exact.status, "exact");
    assert_eq!(exact.selected_locale.as_deref(), Some("fr"));
    assert!(!exact.fallback_used);

    let strict_none = select_presentation(
        "ja",
        &["en", "fr"],
        FallbackPolicy::StrictNoFallback,
        &["en"],
    );
    assert_eq!(strict_none.status, "no-presentation");
    assert_eq!(strict_none.selected_locale, None);

    let chain = select_presentation(
        "ja",
        &["en", "fr"],
        FallbackPolicy::ExplicitChain,
        &["ar", "fr"],
    );
    assert_eq!(chain.status, "fallback");
    assert_eq!(chain.selected_locale.as_deref(), Some("fr"));
    assert!(chain.fallback_used);

    let chain_miss =
        select_presentation("ja", &["en"], FallbackPolicy::ExplicitChain, &["ar", "fr"]);
    assert_eq!(chain_miss.status, "no-presentation");
}

#[test]
fn all_twenty_ontology_and_composition_stress_fixtures_round_trip_canonically() {
    let digests = verify_ontology_corpus().unwrap();
    assert_eq!(digests.len(), 20);
    let ns_count = digests
        .iter()
        .filter(|d| d.corpus == "negative-space")
        .count();
    let cs_count = digests
        .iter()
        .filter(|d| d.corpus == "composition-stress")
        .count();
    assert_eq!(ns_count, 12);
    assert_eq!(cs_count, 8);
    let mutating: Vec<_> = digests
        .iter()
        .filter(|d| d.measurement_mutates_identity)
        .collect();
    assert_eq!(mutating.len(), 1);
    assert_eq!(mutating[0].id, "cs.measurement-back-action");
}

#[test]
fn offline_ask_compiler_produces_deterministic_receipts_and_boundary_refusals() {
    assert_eq!(compile_dry_run("   "), Err("empty_ask_prompt"));
    assert_eq!(
        compile_dry_run(&"a".repeat(MAX_ASK_BYTES + 1)),
        Err("ask_prompt_too_large")
    );

    let cosmo = compile_dry_run("Simulate the Big Bang as a fart").unwrap();
    assert_eq!(cosmo.proposed_family, "refused");
    assert!(
        cosmo
            .refusal_reason
            .unwrap()
            .contains("COSMOLOGICAL INITIAL DATA")
    );
    assert_eq!(cosmo.report_json["executed"], false);

    let solid = compile_dry_run("What about a solid fart?").unwrap();
    assert_eq!(solid.proposed_family, "refused");
    assert!(solid.refusal_reason.unwrap().contains("FECAL EJECTA"));

    let rp1 = compile_dry_run("Inspect the Reference Pfft").unwrap();
    assert_eq!(rp1.proposed_family, "reference");
    assert_eq!(rp1.proposed_closure, None);

    let res = compile_dry_run("Run an adiabatic reservoir withdrawal").unwrap();
    assert_eq!(res.proposed_family, "reservoir");
    assert_eq!(res.proposed_closure, Some("rigid-adiabatic"));
    let res2 = compile_dry_run("Run an adiabatic reservoir withdrawal").unwrap();
    assert_eq!(res.receipt_sha256, res2.receipt_sha256);

    let choked = compile_dry_run("Check a loud choked isothermal flow").unwrap();
    assert_eq!(choked.proposed_family, "restriction");
    assert_eq!(choked.proposed_closure, Some("rigid-isothermal"));
    assert!(!choked.ambiguities.is_empty());

    let generic = compile_dry_run("gentle release").unwrap();
    assert_eq!(generic.proposed_family, "walk");
    assert!(generic.ambiguities.len() >= 2);
}

#[test]
fn walk_service_and_reference_inspect_render_all_formats_and_refusals() {
    let fixture = std::fs::read("../../testdata/walk/ordinary-low-pressure.json").unwrap();
    let sim = simulate_walk(&fixture);
    assert!(sim.is_predicted());
    let (res, acc) = sim.outcome().unwrap();
    assert!(acc.is_none());
    assert!(res.elapsed_s > 0.05 && res.elapsed_s < 0.06);
    assert!(sim.to_json().contains("\"status\":\"predicted\""));
    assert!(sim.to_text().contains("Coupled blowdown (simulate)"));
    assert!(sim.to_csv().starts_with("time_s,mass_kg,"));
    assert!(sim.to_jsonl().lines().count() >= 2);

    let opts = AccuracyOptions::new(1e-8, 0.0, 100_000).unwrap();
    let refined = refine_walk(&fixture, opts);
    assert!(refined.is_predicted());
    let (ref_res, ref_acc) = refined.outcome().unwrap();
    assert!(ref_acc.unwrap().discharge_complete);
    assert!((ref_res.elapsed_s - 0.058_394_204_464_405_55).abs() < 2e-12);
    assert!(refined.to_text().contains("Discharge complete: true"));
    assert!(refined.to_json().contains("\"accuracy\":"));

    // Refusals across JSON, text, CSV, JSONL
    let bad = simulate_walk(b"{\"schema\":\"wrong\"}");
    assert!(!bad.is_predicted());
    assert!(bad.outcome().is_err());
    assert!(bad.to_json().contains("\"unsupported_schema\""));
    assert!(bad.to_text().contains("unsupported_schema"));
    assert!(bad.to_csv().contains("unsupported_schema"));
    assert!(bad.to_jsonl().contains("unsupported_schema"));

    let atemp = std::fs::read("../../testdata/walk/atemporal-no-dimension.json").unwrap();
    let bad_law = simulate_walk(&atemp);
    assert!(!bad_law.is_predicted());
    assert!(bad_law.to_json().contains("incompatible_law_context"));

    let rp1 = inspect_reference_pfft_json().unwrap();
    assert_eq!(rp1["profile_id"], "ref:rp1:v1");
    assert_eq!(rp1["non_normative"], true);
    assert_eq!(rp1["definition_account"]["discharge_complete"], true);
}
