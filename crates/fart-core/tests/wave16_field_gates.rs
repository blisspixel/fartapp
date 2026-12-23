//! Full-profile solution verification & tightened defect-catching gates (#116, #118).

use fart_core::field::{
    RiemannFlux, evaluate_acoustic_quarter_period, evaluate_euler_mms_convergence,
    evaluate_euler_mms_unforced, evaluate_sod_profile_l1, exact_sod_riemann_state,
    run_field_benchmark,
};
use fart_core::propulsion::{find_nozzle_scenario, solve_de_laval_nozzle};
use fart_core::room_acoustics::RoomPreset;

#[test]
fn sod_full_profile_l1_converges_and_catches_emulated_physics_defects() {
    let sod_hllc = run_field_benchmark("sod-shock-tube", RiemannFlux::Hllc).expect("sod hllc");
    assert!(sod_hllc.passed);
    assert_eq!(sod_hllc.error_metric_kind, "full-profile-l1-density");
    assert!(sod_hllc.l1_error > 0.003 && sod_hllc.l1_error < 0.011);
    let lp = sod_hllc.l1_pressure_error.expect("pressure L1 reported");
    assert!(lp > 0.002 && lp < 0.011);
    assert!(sod_hllc.peak_overpressure.is_none());

    // Exact Riemann sanity at post-contact star region (x = 0.65, t = 0.2, gamma = 1.4).
    let (_rho_s, _u_s, p_s) = exact_sod_riemann_state(0.65, 0.2, 1.4);
    assert!((p_s - 0.303_130_178).abs() < 1e-6);

    // 3-resolution convergence order on exact Sod profile.
    let (e100, _) = evaluate_sod_profile_l1(100, 1.4, 0.2, RiemannFlux::Hllc);
    let (e200, _) = evaluate_sod_profile_l1(200, 1.4, 0.2, RiemannFlux::Hllc);
    let (e400, _) = evaluate_sod_profile_l1(400, 1.4, 0.2, RiemannFlux::Hllc);
    assert!(e200 < e100 && e400 < e200);
    let order = (e100 / e400).log2() / 2.0;
    assert!(order > 0.65 && order < 1.25, "observed order = {order}");

    // #116 emulated defects: wrong gamma (1.30, 1.67) and wrong t_end (0.16, 0.24) must all exceed 0.011.
    for (gamma, t_end, label) in [
        (1.30, 0.20, "wrong gamma 1.30"),
        (1.67, 0.20, "wrong gamma 1.67"),
        (1.40, 0.16, "wrong t_end 0.16"),
        (1.40, 0.24, "wrong t_end 0.24"),
    ] {
        let (l1_def, _) = evaluate_sod_profile_l1(100, gamma, t_end, RiemannFlux::Hllc);
        assert!(
            l1_def >= 0.011,
            "expected tightened gate >= 0.011 to catch {label}, got {l1_def}"
        );
    }
}

#[test]
fn axisymmetric_puff_separates_refinement_l1_from_physical_overpressure_and_analytical_gates_hold()
{
    let axi = run_field_benchmark("axisymmetric-puff", RiemannFlux::Hllc).expect("axi");
    assert!(axi.passed);
    assert_eq!(axi.error_metric_kind, "grid-refinement-l1-density");
    assert!(axi.l1_error < 0.015);
    let over_p = axi.peak_overpressure.expect("peak_overpressure reported");
    assert!(over_p > 0.0 && over_p < 0.08);
    assert!(axi.l1_pressure_error.is_none());

    // Analytical De Laval area-Mach exact relation & Sabine/Eyring room analytical gates.
    let spec = find_nozzle_scenario("earth-bench-de-laval").expect("de laval scenario");
    let noz = solve_de_laval_nozzle(&spec).expect("nozzle");
    let g = noz.spec.gamma;
    let gp1 = g + 1.0;
    let gm1 = g - 1.0;
    let m = noz.exit_mach;
    let area_ratio_check =
        (1.0 / m) * ((2.0 / gp1) * (1.0 + 0.5 * gm1 * m * m)).powf(gp1 / (2.0 * gm1));
    assert!((area_ratio_check - noz.spec.area_ratio).abs() / noz.spec.area_ratio < 1e-6);

    let room = RoomPreset {
        id: "sabine-check".to_owned(),
        display_name: "Sabine Check".to_owned(),
        dimensions_m: [3.0, 2.5, 2.4],
        wall_absorption: 0.05,
        sound_speed_m_s: 343.0,
        source_pos_m: [1.0, 1.0, 1.0],
        listener_pos_m: [2.0, 1.5, 1.2],
        hf_damping: 0.2,
        fdn_wet_gain: 0.25,
    };
    let sabine = room.sabine_rt60_s();
    let eyring = room.eyring_rt60_s();
    let expected_sabine =
        (24.0 * 10.0_f64.ln() / 343.0) * room.volume_m3() / (room.surface_area_m2() * 0.05);
    assert!((sabine - expected_sabine).abs() < 1e-12);
    assert!(eyring < sabine && (sabine - eyring) / sabine < 0.03);
}

#[test]
fn forced_euler_mms_three_grid_observed_order_converges() {
    for flux in [RiemannFlux::Hllc, RiemannFlux::Rusanov] {
        let rep = evaluate_euler_mms_convergence(flux);
        eprintln!(
            "MMS ({flux:?}): rho={:?} (p={:.3}), mom={:?} (p={:.3}), E={:?} (p={:.3}), mass_err={:e}, energy_err={:e}",
            rep.l1_rho,
            rep.order_rho,
            rep.l1_mom,
            rep.order_mom,
            rep.l1_energy,
            rep.order_energy,
            rep.mass_conservation_rel_err,
            rep.energy_conservation_rel_err
        );
        assert!(rep.passed, "MMS 3-grid gate failed for {flux:?}: {rep:?}");
        for errs in [rep.l1_rho, rep.l1_mom, rep.l1_energy] {
            assert!(errs[2] < errs[1] && errs[1] < errs[0]);
        }
        assert!(rep.order_rho > 1.35 && rep.order_mom > 1.35 && rep.order_energy > 1.35);

        let unforced = evaluate_euler_mms_unforced(128, flux);
        for (i, label) in ["rho", "mom", "energy"].iter().enumerate() {
            let forced_err = match i {
                0 => rep.l1_rho[2],
                1 => rep.l1_mom[2],
                _ => rep.l1_energy[2],
            };
            assert!(
                unforced[i] > 20.0 * forced_err,
                "{flux:?} unforced {label} error ({}) must greatly exceed forced MMS ({forced_err})",
                unforced[i]
            );
        }

        let bench = run_field_benchmark("manufactured-solution", flux).expect("mms benchmark");
        assert!(bench.passed);
        assert_eq!(bench.error_metric_kind, "forced-euler-mms-3grid-l1-density");
    }
}

#[test]
fn acoustic_wave_quarter_period_falsifies_flat_and_frozen_fields() {
    let flat_l1 = 2.0 * 1e-3 / std::f64::consts::PI;
    for flux in [RiemannFlux::Hllc, RiemannFlux::Rusanov] {
        let (q_l1, amp_ratio, frozen_l1) = evaluate_acoustic_quarter_period(64, 1.4, flux);
        eprintln!(
            "Acoustic 1/4-period ({flux:?}): q_l1={q_l1:e}, amp={amp_ratio:.4}, flat={flat_l1:e}, frozen={frozen_l1:e}"
        );
        assert!(
            q_l1 < 0.5 * flat_l1,
            "{flux:?} q_l1={q_l1} vs flat={flat_l1}"
        );
        assert!(
            q_l1 < 0.4 * frozen_l1,
            "{flux:?} q_l1={q_l1} vs frozen={frozen_l1}"
        );
        assert!(amp_ratio > 0.80, "{flux:?} amp_ratio={amp_ratio}");
        let bench = run_field_benchmark("acoustic-wave", flux).expect("acoustic benchmark");
        assert!(bench.passed);
    }
}
