//! Verification tests for Wave 9: conservative 1D & axisymmetric finite-volume
//! Euler solver (Rusanov + HLLC), Bernstein-ellipse certified quadrature
//! (Trefethen Theorem 19.3), and bounded ML surrogate 17-field model card +
//! 4-state OOD refusal.

use fart_core::field::{
    RiemannFlux, SurrogateOodState, certify_ordinary_gauss_quadrature, evaluate_surrogate,
    run_field_benchmark, surrogate_model_card,
};

#[test]
fn finite_volume_benchmarks_pass_with_rusanov_and_hllc() {
    for bench in [
        "sod-shock-tube",
        "uniform-advection",
        "acoustic-wave",
        "manufactured-solution",
        "axisymmetric-puff",
    ] {
        for flux in [RiemannFlux::Rusanov, RiemannFlux::Hllc] {
            let rep = run_field_benchmark(bench, flux).expect("benchmark");
            assert!(
                rep.passed,
                "benchmark {bench} ({flux:?}) failed: mass_err={} energy_err={} min_rho={} min_p={} l1={}",
                rep.mass_conservation_rel_err,
                rep.energy_conservation_rel_err,
                rep.min_density,
                rep.min_pressure,
                rep.l1_error
            );
        }
    }
    assert!(run_field_benchmark("unknown", RiemannFlux::Hllc).is_err());
}

#[test]
fn bernstein_ellipse_certificate_and_bounded_surrogate_ood_gate_hold() {
    // Trefethen Theorem 19.3 Bernstein-ellipse certificate reaches roundoff on one 7-pt panel at rho=15.
    let cert = certify_ordinary_gauss_quadrature(15.0, 7).expect("cert");
    assert!(cert.truncation_bound_s < 1e-17);
    assert!(cert.total_certified_bound_s < 1e-14);
    assert!(certify_ordinary_gauss_quadrature(1.0, 7).is_err());
    assert!(certify_ordinary_gauss_quadrature(50.0, 7).is_err());
    assert!(certify_ordinary_gauss_quadrature(10.0, 1).is_err());

    // 17-field model card + 4-state OOD gate.
    let card = surrogate_model_card();
    assert_eq!(card.pi_domain, [0.55, 0.999]);
    let in_dom = evaluate_surrogate(0.95, 1.4);
    assert_eq!(in_dom.ood_state, SurrogateOodState::InDomain);
    assert!(in_dom.surrogate_tau.is_some() && in_dom.baseline_tau.is_some());

    let edge = evaluate_surrogate(0.56, 1.4);
    assert_eq!(edge.ood_state, SurrogateOodState::BoundaryWarning);
    assert!(edge.surrogate_tau.is_some());

    let ood = evaluate_surrogate(0.20, 1.4);
    assert_eq!(ood.ood_state, SurrogateOodState::OutOfDistributionRefused);
    assert!(ood.surrogate_tau.is_none());

    let nonfin = evaluate_surrogate(f64::NAN, 1.4);
    assert_eq!(nonfin.ood_state, SurrogateOodState::NonFiniteRefused);
    assert!(nonfin.surrogate_tau.is_none() && nonfin.baseline_tau.is_none());
}
