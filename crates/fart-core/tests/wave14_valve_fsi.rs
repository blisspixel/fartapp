//! Wave 14 verification tests for #99 (`valve_fsi`: `FSI-001`, `FSI-002`, Hopf onset,
//! Fletcher classes, Titze trends, Starling tube, choked cutoff, wet mucus, MMS, Heun parity).

use fart_core::valve_fsi::{
    FletcherClass, StarlingTubeLaw, ValveFsiConfig, analyze_hopf_onset,
    equilibrium_jacobian_growth, real_eigenvalues, simulate_valve_fsi,
    simulate_valve_fsi_heun_reference, verify_valve_fsi_mms_l2_error,
};
use fart_core::wet_interface::WetFilmParams;
use std::f64::consts::TAU;

#[test]
fn fsi_001_free_decay_matches_coupled_modes() {
    // Designer stiffness ratios: k2 = 8/9 k1, kc = 7/18 k1 -> undamped f+/f- = 1.354763
    let mut cfg = ValveFsiConfig::reference_default();
    cfg.overpressure_pa = 0.0;
    cfg.stiffness_k2_n_m = cfg.stiffness_k1_n_m * (8.0 / 9.0);
    cfg.coupling_stiffness_n_m = cfg.stiffness_k1_n_m * (7.0 / 18.0);
    cfg.damping_ratio = 0.04;
    cfg.constant_upstream_pressure = true;

    let ratio = cfg.coupled_modes().upper_undamped_hz / cfg.coupled_modes().lower_undamped_hz;
    assert!(
        (ratio - 1.354_763).abs() < 1.0e-5,
        "Designer frequency ratio mismatch: {ratio}"
    );

    // Excite pure lower normal mode: x2 / x1 = lower_mode_ratio_v2_over_v1
    let r_lo = cfg.coupled_modes().lower_mode_ratio_v2_over_v1;
    let init = [2.0e-5, 0.0, 2.0e-5 * r_lo, 0.0];
    let res = simulate_valve_fsi(&cfg, 0.12, 24_000, init).unwrap();

    // Measure zero-crossing damped frequency and log decrement of x1(t)
    let mut zero_ups = Vec::new();
    let mut peaks = Vec::new();
    for i in 1..res.samples.len() {
        let a = res.samples[i - 1].x1_m;
        let b = res.samples[i].x1_m;
        if a <= 0.0 && b > 0.0 {
            let frac = -a / (b - a);
            zero_ups.push(
                res.samples[i - 1].time_s
                    + frac * (res.samples[i].time_s - res.samples[i - 1].time_s),
            );
        }
        if i + 1 < res.samples.len() && b > a && b >= res.samples[i + 1].x1_m && b > 0.0 {
            peaks.push(b);
        }
    }
    assert!(
        zero_ups.len() >= 6,
        "expected multiple free-decay oscillations"
    );
    let periods: Vec<f64> = zero_ups.windows(2).map(|w| w[1] - w[0]).collect();
    let mean_period = periods.iter().sum::<f64>() / periods.len() as f64;
    let f_measured = 1.0 / mean_period;
    assert!(
        (f_measured - res.modes.lower_damped_hz).abs() < 1.0,
        "FSI-001 measured={f_measured}, coupled lower_damped={}",
        res.modes.lower_damped_hz
    );

    let zeta_eff = res.modes.lower_modal_damping_ratio;
    let expected_log_dec = TAU * zeta_eff / (1.0 - zeta_eff * zeta_eff).sqrt();
    let measured_log_dec = (peaks[0] / peaks[1]).ln();
    assert!(
        (measured_log_dec - expected_log_dec).abs() < 0.03,
        "FSI-001 log dec measured={measured_log_dec}, expected={expected_log_dec}"
    );
    assert!(res.energy_balance_residual_j.abs() < 1e-11);
}

#[test]
fn fsi_002_below_onset_passivity_and_energy_ledger() {
    let mut cfg = ValveFsiConfig::chan_titze_mucosa_validation();
    cfg.constant_upstream_pressure = true;
    let (p_th_opt, f_th_opt, _, _) = analyze_hopf_onset(&cfg).unwrap();
    let p_th = p_th_opt.expect("Hopf onset must exist for soft compliant mucosa");
    let f_th = f_th_opt.unwrap();
    assert!(
        (100.0..=450.0).contains(&p_th),
        "Chan-Titze mucosa onset range check p_th={p_th} Pa, f_th={f_th} Hz"
    );

    // Sub-threshold (0.65 * p_th): FSI-002 strictly passive decay + closed ledger
    cfg.overpressure_pa = 0.65 * p_th;
    let (grow_sub, _) = equilibrium_jacobian_growth(&cfg, cfg.overpressure_pa).unwrap();
    assert!(
        grow_sub < 0.0,
        "below onset max Re(lambda) must be < 0, got {grow_sub}"
    );

    let res_sub = simulate_valve_fsi(&cfg, 0.16, 16_000, [1.5e-5, 0.0, 1.0e-5, 0.0]).unwrap();
    assert!(
        res_sub.stability.stability_verdict == "decaying-transient"
            || res_sub.stability.stability_verdict == "below-onset-passive",
        "verdict={}",
        res_sub.stability.stability_verdict
    );
    assert!(
        res_sub.stability.limit_cycle_amplitude_m < 8.0e-6,
        "sub-threshold tail amplitude must decay, got {}",
        res_sub.stability.limit_cycle_amplitude_m
    );
    assert!(
        res_sub.energy_balance_residual_j.abs() < 1e-9,
        "FSI-002 energy ledger residual {}",
        res_sub.energy_balance_residual_j
    );

    // Closed blowdown reservoir mass ledger check (dp = 930 Pa)
    let mut cfg_blow = ValveFsiConfig::reference_default();
    cfg_blow.constant_upstream_pressure = false;
    let res_blow = simulate_valve_fsi(&cfg_blow, 0.08, 12_000, [1.0e-5, 0.0, 5.0e-6, 0.0]).unwrap();
    assert!(
        res_blow.mass_balance_residual_kg.abs() < 1e-12,
        "mass balance residual {}",
        res_blow.mass_balance_residual_kg
    );
    assert!(res_blow.cumulative_mass_out_kg > 1e-8);
    assert!(
        res_blow.energy_balance_residual_j.abs() < 1e-9,
        "blowdown FSI energy residual {}",
        res_blow.energy_balance_residual_j
    );
}

#[test]
fn supercritical_limit_cycle_refinement_heun_parity_mms_and_limits() {
    // 1. Above Hopf onset -> self-sustained limit cycle without any sine drive
    let mut cfg = ValveFsiConfig::chan_titze_mucosa_validation();
    let p_th = analyze_hopf_onset(&cfg).unwrap().0.unwrap();
    cfg.overpressure_pa = 1.65 * p_th;
    let r1 = simulate_valve_fsi(&cfg, 0.25, 8_000, [2.0e-6, 0.0, 0.0, 0.0]).unwrap();
    let r2 = simulate_valve_fsi(&cfg, 0.25, 24_000, [2.0e-6, 0.0, 0.0, 0.0]).unwrap();
    assert_eq!(r1.stability.stability_verdict, "limit-cycle");
    assert_eq!(r2.stability.stability_verdict, "limit-cycle");
    assert!(r2.stability.limit_cycle_amplitude_m > 1.0e-5);
    let amp_diff = (r1.stability.limit_cycle_amplitude_m - r2.stability.limit_cycle_amplitude_m)
        .abs()
        / r2.stability.limit_cycle_amplitude_m;
    assert!(
        amp_diff < 0.05,
        "limit cycle refinement rel diff {amp_diff}"
    );

    // 2. Fletcher sign class shifts operating frequency per Fletcher (1993):
    //    outward (+,+) oscillates above inward (-,+) and shifts mode frequency positively
    let mut cfg_out = cfg.clone();
    cfg_out.fletcher_class = FletcherClass::OutwardStriking;
    let (_, f_out, _, _) = analyze_hopf_onset(&cfg_out).unwrap();
    let f_mech = cfg_out.coupled_modes().lower_undamped_hz;
    let (_, f_out_at_p) = equilibrium_jacobian_growth(&cfg_out, 300.0).unwrap();

    let mut cfg_in = cfg.clone();
    cfg_in.fletcher_class = FletcherClass::InwardStriking;
    let (_, f_in_at_p) = equilibrium_jacobian_growth(&cfg_in, 300.0).unwrap();
    assert!(
        f_out_at_p > f_mech && f_out_at_p > f_in_at_p,
        "Fletcher frequency shift: outward={f_out_at_p} > mech={f_mech} and outward > inward={f_in_at_p}"
    );
    assert!(f_out.is_some());

    // 3. Titze (1988) threshold trend: wider gap h0 or higher damping increases p_th
    let mut cfg_wide = cfg.clone();
    cfg_wide.rest_gap_m *= 1.35;
    let p_th_wide = analyze_hopf_onset(&cfg_wide).unwrap().0.unwrap();
    assert!(
        p_th_wide > p_th,
        "Titze wider-gap threshold p_th_wide={p_th_wide} > base p_th={p_th}"
    );

    // 4. Frozen rigid orifice limit + choked threshold ratio
    let mut cfg_frozen = ValveFsiConfig::reference_default();
    cfg_frozen.freeze_structure = true;
    let r_frz = simulate_valve_fsi(&cfg_frozen, 0.02, 4_000, [0.0; 4]).unwrap();
    assert_eq!(r_frz.stability.limit_cycle_amplitude_m, 0.0);
    assert!((cfg_frozen.critical_pressure_ratio() - 1.8929).abs() < 0.002);

    // 5. Starling collapsible tube flow limitation
    let mut cfg_star = ValveFsiConfig::reference_default();
    cfg_star.starling_tube = Some(StarlingTubeLaw::default());
    let r_star = simulate_valve_fsi(&cfg_star, 0.04, 8_000, [1e-5, 0.0, 0.0, 0.0]).unwrap();
    assert!(r_star.samples[0].area_m2 < cfg_star.resting_area_m2);

    // 6. Independent Heun cross-check parity away from contact
    let mut cfg_smooth = ValveFsiConfig::reference_default();
    cfg_smooth.overpressure_pa = 400.0;
    let rk4 = simulate_valve_fsi(&cfg_smooth, 0.02, 10_000, [1.0e-5, 0.0, 0.0, 0.0]).unwrap();
    let heun = simulate_valve_fsi_heun_reference(&cfg_smooth, 0.02, 4_000, [1.0e-5, 0.0, 0.0, 0.0])
        .unwrap();
    let rk4_last = rk4.samples.last().unwrap();
    assert!(
        (rk4_last.x1_m - heun[2]).abs() < 1.0e-7,
        "RK4={} vs Heun={}",
        rk4_last.x1_m,
        heun[2]
    );

    // 7. MMS observed order ~4 under refinement
    let e_coarse = verify_valve_fsi_mms_l2_error(&cfg_smooth, 0.02, 40).unwrap();
    let e_fine = verify_valve_fsi_mms_l2_error(&cfg_smooth, 0.02, 80).unwrap();
    let e_finer = verify_valve_fsi_mms_l2_error(&cfg_smooth, 0.02, 160).unwrap();
    let order = (e_coarse / e_fine).log2();
    let order2 = (e_fine / e_finer).log2();
    assert!(
        order > 3.7 && order2 > 3.7,
        "expected ~4th order RK4 MMS, got e40={e_coarse:e}, e80={e_fine:e}, e160={e_finer:e}, order1={order}, order2={order2}"
    );

    // 8. Wet interface bit-exact dry parity + viscous film energy dissipation
    let mut cfg_dry = ValveFsiConfig::reference_default();
    cfg_dry.wet_film = WetFilmParams::dry();
    let res_dry1 = simulate_valve_fsi(&cfg_dry, 0.04, 8_000, [1.5e-5, 0.0, 1.0e-5, 0.0]).unwrap();
    let res_dry2 = simulate_valve_fsi(&cfg_dry, 0.04, 8_000, [1.5e-5, 0.0, 1.0e-5, 0.0]).unwrap();
    assert_eq!(res_dry1.film_dissipation_j, 0.0);
    assert_eq!(res_dry1.adhesion_work_j, 0.0);
    assert_eq!(
        res_dry1.samples.last().unwrap().x1_m.to_bits(),
        res_dry2.samples.last().unwrap().x1_m.to_bits()
    );

    let mut cfg_wet = cfg_dry.clone();
    cfg_wet.rest_gap_m = 4.0e-5; // bring into thin-film active lubrication regime
    cfg_wet.wet_film = WetFilmParams::mucosal_teaching_default(0.005, 0.002);
    let res_wet = simulate_valve_fsi(&cfg_wet, 0.04, 8_000, [-2.5e-5, 0.0, 0.0, 0.0]).unwrap();
    assert!(res_wet.film_dissipation_j > 0.0);
    assert!(
        res_wet.energy_balance_residual_j.abs() < 1e-8,
        "wet FSI energy residual={}",
        res_wet.energy_balance_residual_j
    );

    // 9. Hessenberg-QR eigenvalue solver sanity check on damped harmonic oscillator
    let eigs = real_eigenvalues(&[vec![0.0, 1.0], vec![-100.0, -2.0]]).unwrap();
    assert!((eigs[0].0 + 1.0).abs() < 1e-10);
    assert!((eigs[0].1.abs() - (99.0_f64).sqrt()).abs() < 1e-10);

    // 10. Equilibrium Jacobian remains consistent under single-section midline contact
    let mut cfg_contact = ValveFsiConfig::reference_default();
    cfg_contact.fletcher_class = FletcherClass::InwardStriking;
    cfg_contact.rest_gap_m = 4.0e-5;
    let (sigma_c, freq_c) = equilibrium_jacobian_growth(&cfg_contact, 1200.0).unwrap();
    assert!(sigma_c.is_finite() && freq_c.is_finite() && freq_c > 0.0);
}
