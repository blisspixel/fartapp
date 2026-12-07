//! Domain tests for coupled blowdown, ontology, precision, and counter streams.

use fart_domain::blowdown::{
    AccuracyOptions, BlowdownConfig, BlowdownError, MAX_ACCURACY_EVALUATIONS, MAX_BLOWDOWN_STEPS,
    StopReason,
};
use fart_domain::ontology::{
    CounterStream, EpistemicClaimClass, FallbackPolicy, LawContextRef, MeasurementInteraction,
    PrecisionClass,
};
use fart_domain::restriction::{Area, AreaLaw, DischargeCoefficient, Pressure};
use fart_domain::{
    Closure, Component, IsochoricHeatCapacity, Mass, ReservoirState, SpecificGasConstant,
    Temperature, Volume,
};

fn sample_reservoir() -> ReservoirState {
    let comp = Component::new(
        "air",
        Mass::new(1.5625).unwrap(),
        SpecificGasConstant::new(200.0).unwrap(),
        IsochoricHeatCapacity::new(400.0).unwrap(),
    )
    .unwrap();
    ReservoirState::new(
        vec![comp],
        Volume::new(1.0).unwrap(),
        Temperature::new(400.0).unwrap(),
    )
    .unwrap()
}

#[test]
fn blowdown_config_and_accuracy_options_enforce_domain_bounds() {
    let res = sample_reservoir();
    let back = Pressure::new(50_000.0).unwrap();
    let area = AreaLaw::prescribed(Area::new(0.01).unwrap());
    let cd = DischargeCoefficient::new(1.0).unwrap();

    let cfg = BlowdownConfig::new(
        res.clone(),
        Closure::RigidAdiabatic,
        back,
        area,
        cd,
        0.1,
        100,
        0.5,
    )
    .unwrap();
    assert_eq!(cfg.reservoir(), &res);
    assert_eq!(cfg.closure(), Closure::RigidAdiabatic);
    assert_eq!(cfg.back_pressure(), back);
    assert_eq!(cfg.area_law(), area);
    assert_eq!(cfg.discharge_coefficient(), cd);
    assert_eq!(cfg.max_withdrawal_fraction_per_step(), 0.1);
    assert_eq!(cfg.max_steps(), 100);
    assert_eq!(cfg.max_time_s(), 0.5);

    for bad_frac in [0.0, 1.0, -0.1, f64::NAN, f64::INFINITY] {
        assert_eq!(
            BlowdownConfig::new(
                res.clone(),
                Closure::RigidIsothermal,
                back,
                area,
                cd,
                bad_frac,
                10,
                0.0
            ),
            Err(BlowdownError::InvalidStepPolicy)
        );
    }
    assert_eq!(
        BlowdownConfig::new(
            res.clone(),
            Closure::RigidIsothermal,
            back,
            area,
            cd,
            0.1,
            0,
            0.0
        ),
        Err(BlowdownError::InvalidStepPolicy)
    );
    assert_eq!(
        BlowdownConfig::new(
            res.clone(),
            Closure::RigidIsothermal,
            back,
            area,
            cd,
            0.1,
            MAX_BLOWDOWN_STEPS + 1,
            0.0
        ),
        Err(BlowdownError::InvalidStepPolicy)
    );
    assert_eq!(
        BlowdownConfig::new(res, Closure::RigidIsothermal, back, area, cd, 0.1, 10, -1.0),
        Err(BlowdownError::InvalidStepPolicy)
    );

    let opts = AccuracyOptions::new(1e-8, 0.0, 100_000).unwrap();
    assert_eq!(opts.relative_tolerance(), 1e-8);
    assert_eq!(opts.absolute_time_tolerance_s(), 0.0);
    assert_eq!(opts.max_evaluations(), 100_000);
    assert_eq!(
        AccuracyOptions::new(1e-13, 0.0, 100),
        Err(BlowdownError::InvalidAccuracyOptions)
    );
    assert_eq!(
        AccuracyOptions::new(0.2, 0.0, 100),
        Err(BlowdownError::InvalidAccuracyOptions)
    );
    assert_eq!(
        AccuracyOptions::new(1e-8, -1.0, 100),
        Err(BlowdownError::InvalidAccuracyOptions)
    );
    assert_eq!(
        AccuracyOptions::new(1e-8, 0.0, 14),
        Err(BlowdownError::InvalidAccuracyOptions)
    );
    assert_eq!(
        AccuracyOptions::new(1e-8, 0.0, MAX_ACCURACY_EVALUATIONS + 1),
        Err(BlowdownError::InvalidAccuracyOptions)
    );

    for (stop, wire) in [
        (StopReason::NoFlow, "no-flow"),
        (StopReason::Equalized, "equalized"),
        (StopReason::MaxSteps, "max-steps"),
        (StopReason::MaxTime, "max-time"),
        (StopReason::NoProgress, "no-progress"),
        (StopReason::PressureTolerance, "pressure-tolerance"),
    ] {
        assert_eq!(stop.as_str(), wire);
    }

    for err in [
        BlowdownError::InvalidStepPolicy,
        BlowdownError::InvalidAccuracyOptions,
        BlowdownError::UnsupportedAccuracyConfig,
        BlowdownError::AccuracyBudgetExhausted,
        BlowdownError::AccuracyNotAchieved,
        BlowdownError::NoRepresentableStep,
        BlowdownError::from(fart_domain::ModelError::NonPositive),
        BlowdownError::from(fart_domain::restriction::FlowError::AdversePressure),
    ] {
        assert!(!err.reason().is_empty());
        assert_eq!(err.to_string(), err.reason());
    }
}

#[test]
fn ontology_precision_and_counter_stream_contracts_hold() {
    for (cls, name) in [
        (
            EpistemicClaimClass::EstablishedPhysics,
            "established_physics",
        ),
        (EpistemicClaimClass::ResearchToy, "research_toy"),
        (EpistemicClaimClass::SpeculativeModel, "speculative_model"),
        (EpistemicClaimClass::Analogy, "analogy"),
        (EpistemicClaimClass::FictionalAxiom, "fictional_axiom"),
    ] {
        assert_eq!(cls.as_str(), name);
    }

    assert!(!MeasurementInteraction::ReadOnlyView.mutates_case_identity());
    assert_eq!(
        MeasurementInteraction::ReadOnlyView.as_str(),
        "read_only_view"
    );
    assert!(MeasurementInteraction::StateAlteringMeasurement.mutates_case_identity());
    assert_eq!(
        MeasurementInteraction::StateAlteringMeasurement.as_str(),
        "state_altering_measurement"
    );

    assert!(PrecisionClass::Verified.certifying());
    assert!(PrecisionClass::Stable.certifying());
    assert!(!PrecisionClass::Throughput.certifying());
    assert!(!PrecisionClass::Visual.certifying());
    assert_eq!(PrecisionClass::Verified.as_str(), "verified");
    assert_eq!(PrecisionClass::Stable.as_str(), "stable");
    assert_eq!(PrecisionClass::Throughput.as_str(), "throughput");
    assert_eq!(PrecisionClass::Visual.as_str(), "visual");

    let ctx = LawContextRef::new("earth.continuum.si", "v0alpha1").unwrap();
    assert_eq!(ctx.id(), "earth.continuum.si");
    assert_eq!(ctx.version(), "v0alpha1");
    assert_eq!(ctx.canonical_ref(), "earth.continuum.si@v0alpha1");
    assert!(LawContextRef::new("BAD", "v1").is_err());

    assert_ne!(
        FallbackPolicy::StrictNoFallback,
        FallbackPolicy::ExplicitChain
    );

    let seed = [1u64, 2, 3, 4];
    let mut s1 = CounterStream::new(seed, 42);
    let mut s2 = CounterStream::new(seed, 42);
    let mut other = CounterStream::new(seed, 43);
    assert_eq!(s1.counter(), 0);
    let a = s1.next_u64();
    let b = s2.next_u64();
    assert_eq!(a, b);
    assert_eq!(s1.counter(), 1);
    assert_eq!(a, s1.sample_at(0));
    assert_ne!(a, other.next_u64());
    let u = s1.next_unit_f64();
    assert!((0.0..1.0).contains(&u));
}
