//! Core verification tests for Wave 6: Philox4x32-10 256-bit seeds, record
//! nonces, substream isolation, semantic Pi-group dimension verification,
//! Pareto translation, and the Intercontextual Emission Interpretation Council.

use fart_core::prng::{NamedSubstream, Philox4x32, RecordNonce256, Seed256};
use fart_core::translation::{
    CommunicationProfile, Dimension, MultiAxisLoss, PiFactor, TranslationCandidate,
    evaluate_translation, run_interpretation_council_conformance, standard_pi_groups,
    verify_pi_group,
};

#[test]
fn philox_seeds_record_nonces_and_substreams_are_deterministic_and_isolated() {
    let seed = Seed256::from_u64(42);
    let hex = seed.to_hex();
    assert_eq!(hex.len(), 64);
    assert_eq!(Seed256::from_hex(&hex).unwrap(), seed);
    assert!(Seed256::from_hex("short").is_err());
    assert!(Seed256::from_hex(&"z".repeat(64)).is_err());

    // Distinct enactments get distinct record nonces while the scenario seed stays fixed.
    let n0 = RecordNonce256::for_enactment(seed, 0);
    let n1 = RecordNonce256::for_enactment(seed, 1);
    assert_ne!(n0, n1);
    assert_eq!(RecordNonce256::from_hex(&n0.to_hex()).unwrap(), n0);

    // Distinct named substreams produce independent outputs for identical counters.
    let world = Philox4x32::new(seed, NamedSubstream::World);
    let pres = Philox4x32::new(seed, NamedSubstream::Presentation);
    let story = Philox4x32::new(seed, NamedSubstream::Storylet);
    let stoch = Philox4x32::new(seed, NamedSubstream::StochasticClosure);
    let ens = Philox4x32::new(seed, NamedSubstream::Ensemble);
    assert_ne!(world.block(0), pres.block(0));
    assert_ne!(story.block(0), stoch.block(0));
    assert_ne!(ens.block(0), world.block(0));
    let u = world.unit_f64(7);
    assert!((0.0..1.0).contains(&u));
    assert_eq!(world.index(0, 1), 0);
    assert!(world.index(3, 10) < 10);
}

#[test]
fn pi_group_verifier_and_pareto_translation_council_work() {
    let groups = standard_pi_groups();
    assert_eq!(groups.len(), 5);
    for g in &groups {
        assert!(g.dimensionless, "{} must be dimensionless", g.name);
        assert!(g.omission_warnings.is_empty());
    }

    // Catch a dimensional bug (missing mu in Re_D) and trivial/duplicate groups.
    let bad = verify_pi_group(
        "bad_Re",
        &[
            PiFactor {
                symbol: "rho".into(),
                dimension: Dimension::DENSITY,
                power: 1,
            },
            PiFactor {
                symbol: "u".into(),
                dimension: Dimension::VELOCITY,
                power: 1,
            },
            PiFactor {
                symbol: "D".into(),
                dimension: Dimension::LENGTH,
                power: 1,
            },
        ],
    );
    assert!(!bad.dimensionless);

    let empty = verify_pi_group("empty", &[]);
    assert!(!empty.dimensionless);
    assert!(
        empty
            .omission_warnings
            .contains(&"empty_pi_group".to_owned())
    );

    let dup = verify_pi_group(
        "dup",
        &[
            PiFactor {
                symbol: "L".into(),
                dimension: Dimension::LENGTH,
                power: 1,
            },
            PiFactor {
                symbol: "L".into(),
                dimension: Dimension::LENGTH,
                power: -1,
            },
        ],
    );
    assert!(dup.dimensionless);
    assert!(
        dup.omission_warnings
            .iter()
            .any(|w| w.contains("duplicate_symbol"))
    );

    // Council conformance prunes dominated and unmapped candidates, leaving 2 Pareto winners.
    let council = run_interpretation_council_conformance();
    assert_eq!(council.mode, "council_conformance");
    assert_eq!(council.status, "pareto_frontier");
    assert_eq!(council.frontier.len(), 2);
    assert!(CommunicationProfile::HumanSymbolic.is_symbolic());
    assert!(!CommunicationProfile::ContinuousPressureWave.is_symbolic());
    assert!(!CommunicationProfile::DistributedChemicalField.is_symbolic());
    assert!(!CommunicationProfile::ObserverCoupledState.is_symbolic());
    assert_eq!(
        CommunicationProfile::HumanSymbolic.id(),
        "comm.human-symbolic/v1"
    );

    // Strict mode succeeds only on zero-loss candidates and refuses when no shared observable exists.
    let zero_loss = TranslationCandidate {
        candidate_id: "exact".into(),
        source_profile: CommunicationProfile::HumanSymbolic,
        target_profile: CommunicationProfile::HumanSymbolic,
        shared_observable: Some("si_mass_kg".into()),
        loss: MultiAxisLoss {
            physical_loss: 0.0,
            semantic_loss: 0.0,
            channel_loss: 0.0,
            reversibility_loss: 0.0,
        },
        ambiguity_note: "exact".into(),
    };
    assert_eq!(
        evaluate_translation(true, &[zero_loss]).status,
        "translated"
    );
    assert_eq!(
        evaluate_translation(true, &council.frontier).status,
        "refused_strict_loss_exceeded"
    );
    assert_eq!(
        evaluate_translation(false, &[]).status,
        "refused_no_shared_observable"
    );
}
