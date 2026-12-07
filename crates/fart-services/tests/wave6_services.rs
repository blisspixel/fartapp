//! Service integration tests for Wave 6: 10,000-seed expressive-range sweep,
//! curated seed museum, 7 reviewed transcreation locale packs + cultural safety
//! gates, `.fartshow` archival, `fart chill`, 7-class ensembles, Forecast Desk
//! `no_shared_observable`, freestyle sweeps & challenges, model compare, and
//! translation council.

use std::time::{SystemTime, UNIX_EPOCH};

use fart_services::ensemble::{
    EnsembleClass, ProbabilitySemantics, compare_models_json, run_ensemble, run_freestyle,
    run_translation_report_json,
};
use fart_services::worlds::{
    LocalePack, Seed256, audit_locale_pack, curated_seed_museum, locale_pack, run_broadcast,
    run_chill_stream, run_expressive_range_sweep,
};

#[test]
fn ten_thousand_seed_sweep_museum_locales_and_broadcast_invariance_hold() {
    // 10,000 deterministic seeds: every seed terminates cleanly within budget,
    // zero hangs, broad expressive range across all 5 habitats including vacuum.
    let sweep = run_expressive_range_sweep(10_000);
    assert_eq!(sweep.total_seeds, 10_000);
    assert_eq!(sweep.completed + sweep.refused, 10_000);
    assert_eq!(sweep.refused, 0);
    assert_eq!(sweep.habitat_counts.len(), 5);
    assert!(sweep.overpressure_range_pa[1] > sweep.overpressure_range_pa[0] * 10.0);

    // Curated seed museum has 6 distinct museum entries.
    let museum = curated_seed_museum();
    assert_eq!(museum.len(), 6);

    // All 7 reviewed transcreation locale packs pass cultural/bidi/safety gates,
    // and switching locale NEVER mutates `case_result_digest`.
    let seed = museum[0].seed;
    let mut reference_case_digest = None;
    for code in ["en", "fr", "ar", "ja", "ko", "pseudo-bidi", "pseudo-expand"] {
        let pack = locale_pack(code).expect("locale exists");
        audit_locale_pack(&pack).expect("passes safety gate");
        let ep = run_broadcast(seed, 0, code).expect("broadcast");
        if let Some(ref want) = reference_case_digest {
            assert_eq!(
                &ep.case_result_digest, want,
                "locale {code} mutated physics digest!"
            );
        } else {
            reference_case_digest = Some(ep.case_result_digest.clone());
        }
        assert!(ep.to_json().contains("fart.show/v1"));
        assert!(ep.to_text().contains("Case digest:"));
    }
    assert!(locale_pack("nonexistent").is_none());

    // Re-enactment gets a distinct record_nonce and record_identity_digest
    // while keeping the exact same scenario_seed and case_result_digest.
    let ep0 = run_broadcast(seed, 0, "en").unwrap();
    let ep1 = run_broadcast(seed, 1, "en").unwrap();
    assert_eq!(ep0.case_result_digest, ep1.case_result_digest);
    assert_ne!(ep0.record_nonce, ep1.record_nonce);
    assert_ne!(ep0.record_identity_digest, ep1.record_identity_digest);

    // Unsafe locale pack is caught by automated cultural safety gate.
    let unsafe_pack = LocalePack {
        code: "bad",
        direction: "ltr",
        safe_targets: &["thermodynamics"],
        protected_targets: &["a", "b", "c", "d", "e"],
        taboo_register: "mild",
        age_range: "all",
        fallback_behavior: "no_joke",
        broadcast_banner: "dirty primitive mock",
        ordinary_caption: "ok",
        vacuum_caption: "ok",
    };
    assert!(audit_locale_pack(&unsafe_pack).is_err());

    // Atomic .fartshow archival + chill stream.
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave6-show-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let show_path = dir.join("ep.fartshow");
    ep0.write_fartshow(&show_path, false).expect("write show");
    assert!(ep0.write_fartshow(&show_path, false).is_err());
    ep0.write_fartshow(&show_path, true).expect("force replace");
    assert!(ep0.write_fartshow(&dir, true).is_err());

    let chill = run_chill_stream(seed, 3, "en").expect("chill");
    assert_eq!(chill.episodes.len(), 3);
    assert!(chill.to_json().contains("\"scoreless\":true"));
    assert!(chill.to_text().contains("Chill Stream"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn seven_ensembles_forecast_desk_freestyle_model_compare_and_translation_work() {
    let seed = Seed256::from_u64(777);
    for name in [
        "initial-condition",
        "parameter",
        "stochastic-closure",
        "numerical",
        "structural",
        "learned",
        "multi-model",
    ] {
        let class = EnsembleClass::parse(name).expect("class");
        let rep = run_ensemble(class, 4, seed, ProbabilitySemantics::undeclared(), false);
        assert_eq!(rep.forecast_desk_status, "guidance_available");
        assert!(!rep.consensus_probability_allowed);
        assert!(rep.elapsed_spread_s.is_some());
        assert!(rep.to_json().contains("fart.ensemble/v1"));
        assert!(rep.to_text().contains("Forecast Desk"));
    }
    assert!(EnsembleClass::parse("unknown").is_none());

    // Declared probability semantics unlocks consensus probability only when observables are shared.
    let full_sem = ProbabilitySemantics {
        weighting: Some("equal".into()),
        dependence: Some("independent".into()),
        calibration: Some("uncalibrated-diagnostic".into()),
        interpretation: Some("frequentist-ensemble-spread".into()),
    };
    let ok_cons = run_ensemble(EnsembleClass::Parameter, 3, seed, full_sem.clone(), false);
    assert!(ok_cons.consensus_probability_allowed);

    // Disjoint observables force exact `no_shared_observable` and disable consensus probability.
    let disjoint = run_ensemble(EnsembleClass::MultiModel, 4, seed, full_sem, true);
    assert_eq!(disjoint.forecast_desk_status, "no_shared_observable");
    assert!(!disjoint.consensus_probability_allowed);
    assert!(disjoint.to_text().contains("No shared observable"));

    // Freestyle sweeps & Everyday / Wind Tunnel challenges.
    for mode in ["overpressure", "area", "cd", "everyday", "wind-tunnel"] {
        let rep = run_freestyle(mode, 4).expect("freestyle");
        assert!(!rep.points.is_empty());
        assert!(rep.to_json().contains("fart.freestyle/v1"));
        assert!(rep.to_text().contains("Freestyle"));
        if let Some(passed) = rep.challenge_passed {
            assert!(passed, "challenge {mode} must pass");
        }
    }
    assert!(run_freestyle("bogus", 3).is_err());

    // Model compare & translation council.
    let cmp = compare_models_json(
        "continuum.rigid-calorically-perfect-ideal-mixture",
        "continuum.quasi-steady-coupled-blowdown",
    )
    .expect("model compare");
    assert!(cmp.contains("fart.model-compare/v1"));
    assert!(compare_models_json("nope", "continuum.quasi-steady-coupled-blowdown").is_err());

    let council = run_translation_report_json("council").expect("council");
    assert!(council.contains("pareto_frontier"));
    let strict = run_translation_report_json("strict").expect("strict");
    assert!(strict.contains("refused_strict_loss_exceeded"));
    assert!(run_translation_report_json("bad").is_err());
}
