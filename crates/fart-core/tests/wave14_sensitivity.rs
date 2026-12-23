//! Wave 14 verification tests for #102 (`sensitivity`: scrambled Sobol sequences,
//! exact analytic log-clock benchmark, interaction detection on raw clock, DGSM screening).

use fart_core::sensitivity::{SobolObservable, analyze_builtin_sobol};

#[test]
fn sobol_isothermal_log_clock_reproduces_analytic_indices_and_raw_clock_detects_interactions() {
    // 1. Exact additive analytic benchmark (#102 section 2):
    // ln(t) = ln(V) - ln(Cd) - ln(A) - 0.5*ln(T) + c
    // s_V = 0.2, s_Cd = 0.15, s_A = 0.3, s_T = 0.01
    // Exact: S_A = 0.5900, S_V = 0.2622, S_Cd = 0.1475, S_T = 0.000164 (~0.0002)
    let log_rep = analyze_builtin_sobol(SobolObservable::ClockLog, 2048, 777).unwrap();
    assert_eq!(log_rep.total_evaluations, 2048 * 6);

    let find = |name: &str| {
        log_rep
            .indices
            .iter()
            .find(|e| e.parameter == name)
            .expect("missing input")
    };
    let v = find("volume_m3");
    let cd = find("cd");
    let a = find("area_m2");
    let t = find("temperature_k");

    // Analytic expectations within 0.015 and strictly captured by bootstrap 95% CI
    assert!(
        (a.first_order_s - 0.590).abs() < 0.015,
        "S_A={}",
        a.first_order_s
    );
    assert!(
        (v.first_order_s - 0.262).abs() < 0.015,
        "S_V={}",
        v.first_order_s
    );
    assert!(
        (cd.first_order_s - 0.148).abs() < 0.015,
        "S_Cd={}",
        cd.first_order_s
    );
    assert!(
        (t.first_order_s - 0.0002).abs() < 0.002,
        "S_T={}",
        t.first_order_s
    );

    assert!(
        (a.first_order_ci_95.0 - 0.01..=a.first_order_ci_95.1 + 0.01).contains(&0.590),
        "A CI={:?}",
        a.first_order_ci_95
    );
    assert!(
        (log_rep.sum_first_order - 1.0).abs() < 0.03,
        "sum S_i={}",
        log_rep.sum_first_order
    );
    // Additive log model has negligible interaction
    assert!(a.interaction_st_minus_s.abs() < 0.02);
    assert!(log_rep.identifiability_note.contains("Cd*A"));

    // 2. Deterministic reproducibility with identical seed
    let log_rep_2 = analyze_builtin_sobol(SobolObservable::ClockLog, 2048, 777).unwrap();
    assert_eq!(log_rep, log_rep_2);

    // 3. Nonlinear physical clock t (not ln t) exhibits positive multi-parameter interactions (S_Ti - S_i > 0)
    let raw_rep = analyze_builtin_sobol(SobolObservable::Clock, 1024, 777).unwrap();
    let raw_a = raw_rep
        .indices
        .iter()
        .find(|e| e.parameter == "area_m2")
        .unwrap();
    let raw_v = raw_rep
        .indices
        .iter()
        .find(|e| e.parameter == "volume_m3")
        .unwrap();
    assert!(
        raw_a.interaction_st_minus_s > 0.01 && raw_v.interaction_st_minus_s > 0.005,
        "raw clock interactions expected > 0: A={}, V={}",
        raw_a.interaction_st_minus_s,
        raw_v.interaction_st_minus_s
    );
    assert!(raw_rep.sum_total_order > 1.0);

    // 4. Kucherenko-Song derivative screening preserves ordering (A most influential > T least)
    let dgsm_a = raw_a.dgsm_nu;
    let dgsm_t = raw_rep
        .indices
        .iter()
        .find(|e| e.parameter == "temperature_k")
        .unwrap()
        .dgsm_nu;
    assert!(
        dgsm_a > dgsm_t * 50.0,
        "DGSM nu_A={dgsm_a} vs nu_T={dgsm_t}"
    );
}

#[test]
fn sobol_analyzes_hopf_onset_peak_spl_and_flatus_sound_speed() {
    let onset = analyze_builtin_sobol(SobolObservable::OnsetPressure, 128, 19).unwrap();
    assert!(onset.mean > 100.0, "onset.mean={}", onset.mean);
    assert!(
        (0.50..=1.35).contains(&onset.sum_first_order),
        "sum_first_order={}",
        onset.sum_first_order
    );

    let spl = analyze_builtin_sobol(SobolObservable::PeakSpl, 32, 23).unwrap();
    assert!(spl.variance > 0.0);

    let mix = analyze_builtin_sobol(SobolObservable::FlatusSoundSpeed, 128, 31).unwrap();
    let h2 = mix
        .indices
        .iter()
        .find(|e| e.parameter == "h2_weight")
        .unwrap();
    let temp = mix
        .indices
        .iter()
        .find(|e| e.parameter == "temperature_k")
        .unwrap();
    assert!(
        h2.total_order_st > 0.5 && h2.total_order_st > temp.total_order_st * 10.0,
        "H2 must dominate sound speed variance: H2={}, T={}",
        h2.total_order_st,
        temp.total_order_st
    );
}
