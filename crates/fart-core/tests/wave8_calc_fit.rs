//! Wave 8 analytical and numerical verification tests for exact rational unit
//! conversions, correlated JCGM 100:2008 GUM propagation, multi-branch
//! Brent-Dekker root finding, rounded-reading feasible intervals, and
//! Levenberg-Marquardt nonlinear blowdown trace fitting.

use fart_core::fit::{
    TraceFitConfig, TraceObservable, TraceObservation, evaluate_blowdown_trace, fit_blowdown_trace,
};
use fart_core::quantities::{
    GumExpression, Rational, UncertainInput, all_units, convert_quantity, parse_decimal_rational,
    propagate_correlated_gum,
};
use fart_core::roots::{
    BenchUnknown, RootClassification, eval_bench_t99_s, isentropic_area_ratio,
    solve_feasible_interval_t99, solve_mach_area,
};

#[test]
fn exact_rational_conversions_and_frame_guards() {
    assert!(all_units().len() >= 40);
    assert_eq!(
        parse_decimal_rational("101.325"),
        Rational::new(101_325, 1_000)
    );
    assert_eq!(parse_decimal_rational("-40"), Rational::new(-40, 1));
    assert!(parse_decimal_rational("not-a-number").is_none());

    // Exact atmospheric pressure & NIST psi rational factors
    let atm = convert_quantity(1.0, Some("1"), Some(0.01), "atm", "Pa", None, None).unwrap();
    assert_eq!(atm.output_value, 101_325.0);
    assert_eq!(atm.exact_output_rational, Some(Rational::from_int(101_325)));
    assert!((atm.output_sigma.unwrap() - 1013.25).abs() < 1e-12);

    let psi = convert_quantity(1.0, Some("1"), None, "psi", "Pa", None, None).unwrap();
    assert!((psi.output_value - 6894.757293168361).abs() < 1e-9);
    assert_eq!(
        psi.exact_output_rational.unwrap().format_exact(),
        "8896443230521/1290320000"
    );

    let fl_oz = convert_quantity(1.0, Some("1"), None, "fl_oz", "mL", None, None).unwrap();
    assert!((fl_oz.output_value - 29.5735295625).abs() < 1e-12);
    let in2 = convert_quantity(1.0, Some("1"), None, "in2", "mm2", None, None).unwrap();
    assert!((in2.output_value - 645.16).abs() < 1e-12);

    // Exact affine temperature conversions & interval separation
    let freezing = convert_quantity(32.0, Some("32"), None, "F", "K", None, None).unwrap();
    assert_eq!(freezing.exact_output_rational, Rational::new(27_315, 100));
    assert!((freezing.output_value - 273.15).abs() < 1e-12);

    let dt = convert_quantity(10.0, Some("10"), None, "dC", "dF", None, None).unwrap();
    assert_eq!(dt.exact_output_rational, Some(Rational::from_int(18)));
    assert!((dt.output_value - 18.0).abs() < 1e-12);

    // Must refuse gauge <-> absolute pressure without explicit ambient_pa!
    let err_gauge =
        convert_quantity(930.0, Some("930"), None, "Pa_g", "Pa", None, None).unwrap_err();
    assert!(err_gauge.contains("frame_mismatch"), "{err_gauge}");

    // With explicit ambient_pa + ambient_sigma_pa, bridges frames and combines uncertainty in quadrature.
    let abs_from_gauge = convert_quantity(
        930.0,
        Some("930"),
        Some(3.0),
        "Pa_g",
        "Pa",
        Some(101_325.0),
        Some(4.0),
    )
    .unwrap();
    assert!(abs_from_gauge.used_ambient_reference);
    assert!((abs_from_gauge.output_value - 102_255.0).abs() < 1e-12);
    assert!((abs_from_gauge.output_sigma.unwrap() - 5.0).abs() < 1e-12);

    // Must refuse absolute temperature <-> interval temperature, dimension mismatch, and < 0 K!
    assert!(
        convert_quantity(20.0, Some("20"), None, "C", "dK", None, None)
            .unwrap_err()
            .contains("frame_mismatch")
    );
    assert!(
        convert_quantity(100.0, Some("100"), None, "mL", "mm2", None, None)
            .unwrap_err()
            .contains("dimension_mismatch")
    );
    assert!(
        convert_quantity(-300.0, Some("-300"), None, "C", "K", None, None)
            .unwrap_err()
            .contains("physical_bound")
    );
}

#[test]
fn correlated_gum_propagation_cancels_shared_bias_and_rejects_non_psd() {
    let inputs = vec![
        UncertainInput {
            name: "p_chamber".to_owned(),
            value: 102_255.0,
            sigma: 10.0,
            unit: "Pa".to_owned(),
        },
        UncertainInput {
            name: "p_ambient".to_owned(),
            value: 101_325.0,
            sigma: 10.0,
            unit: "Pa".to_owned(),
        },
    ];
    // Independent (rho = 0): sigma = sqrt(10^2 + 10^2) = 14.1421356 Pa
    let uncorr = propagate_correlated_gum(
        GumExpression::Difference,
        &inputs,
        &[vec![1.0, 0.0], vec![0.0, 1.0]],
    )
    .unwrap();
    assert!((uncorr.value - 930.0).abs() < 1e-12);
    assert!((uncorr.sigma_1 - 200.0_f64.sqrt()).abs() < 1e-12);

    // Shared barometric transducer calibration (rho = 0.99): common drift cancels!
    let corr = propagate_correlated_gum(
        GumExpression::Difference,
        &inputs,
        &[vec![1.0, 0.99], vec![0.99, 1.0]],
    )
    .unwrap();
    assert!((corr.sigma_1 - 2.0_f64.sqrt()).abs() < 1e-10);
    assert!(corr.sigma_1 < 0.15 * corr.uncorrelated_sigma_1);

    // Perfect correlation (rho = 1.0): exact cancellation to 0 (rank-deficient PSD allowed).
    let exact_cancel = propagate_correlated_gum(
        GumExpression::Difference,
        &inputs,
        &[vec![1.0, 1.0], vec![1.0, 1.0]],
    )
    .unwrap();
    assert!(exact_cancel.sigma_1 <= 1e-12);

    // Non-PSD 3x3 correlation matrix must be refused!
    let three = vec![
        UncertainInput {
            name: "a".into(),
            value: 1.0,
            sigma: 0.1,
            unit: "1".into(),
        },
        UncertainInput {
            name: "b".into(),
            value: 2.0,
            sigma: 0.1,
            unit: "1".into(),
        },
        UncertainInput {
            name: "c".into(),
            value: 3.0,
            sigma: 0.1,
            unit: "1".into(),
        },
    ];
    let bad_corr = vec![
        vec![1.0, 0.9, 0.9],
        vec![0.9, 1.0, -0.9],
        vec![0.9, -0.9, 1.0],
    ];
    let err = propagate_correlated_gum(GumExpression::Sum, &three, &bad_corr).unwrap_err();
    assert!(err.contains("positive semidefinite"), "{err}");

    // Ideal gas mass expression check
    let ig = propagate_correlated_gum(
        GumExpression::IdealGasMass,
        &[
            UncertainInput {
                name: "P".into(),
                value: 101_325.0,
                sigma: 100.0,
                unit: "Pa".into(),
            },
            UncertainInput {
                name: "V".into(),
                value: 1e-4,
                sigma: 1e-6,
                unit: "m3".into(),
            },
            UncertainInput {
                name: "R".into(),
                value: 287.05,
                sigma: 0.0,
                unit: "J/kg/K".into(),
            },
            UncertainInput {
                name: "T".into(),
                value: 293.15,
                sigma: 0.5,
                unit: "K".into(),
            },
        ],
        &[
            vec![1.0, 0.0, 0.0, 0.0],
            vec![0.0, 1.0, 0.0, 0.0],
            vec![0.0, 0.0, 1.0, 0.0],
            vec![0.0, 0.0, 0.0, 1.0],
        ],
    )
    .unwrap();
    assert!((ig.value - 101_325.0 * 1e-4 / (287.05 * 293.15)).abs() < 1e-12);
    assert!(ig.sigma_1 > 0.0);
}

#[test]
fn mach_area_returns_both_physical_branches_and_interval_encloses_t99() {
    // A/A* = 2.0, gamma = 1.4: exact subsonic (~0.305904) and supersonic (~2.197198) roots
    let sol = solve_mach_area(2.0, 1.4).unwrap();
    assert_eq!(sol.classification, RootClassification::Multiple);
    assert_eq!(sol.branches.len(), 2);
    let sub = &sol.branches[0];
    let sup = &sol.branches[1];
    assert_eq!(sub.branch, "subsonic");
    assert_eq!(sup.branch, "supersonic");
    assert!((sub.mach - 0.305_903_6).abs() < 1e-5, "sub={}", sub.mach);
    assert!((sup.mach - 2.197_198_1).abs() < 1e-5, "sup={}", sup.mach);
    assert!(sub.residual.abs() < 1e-11);
    assert!(sup.residual.abs() < 1e-11);
    assert!((isentropic_area_ratio(sub.mach, 1.4) - 2.0).abs() < 1e-11);
    assert!((isentropic_area_ratio(sup.mach, 1.4) - 2.0).abs() < 1e-11);

    // Sonic boundary A/A* = 1.0
    let sonic = solve_mach_area(1.0, 1.4).unwrap();
    assert_eq!(sonic.classification, RootClassification::BoundaryCritical);
    assert_eq!(sonic.branches.len(), 1);
    assert!((sonic.branches[0].mach - 1.0).abs() < 1e-12);
    assert!((sonic.branches[0].p_over_p0 - 0.528_281_787).abs() < 1e-6);

    // Infeasible A/A* < 1.0
    let inf = solve_mach_area(0.75, 1.4).unwrap();
    assert_eq!(inf.classification, RootClassification::Infeasible);
    assert!(inf.branches.is_empty());

    // Bounded feasible interval around nominal t99 for area_mm2
    let t_nom = eval_bench_t99_s(100.0, 1.0, 0.80, 930.0).unwrap();
    let enc = solve_feasible_interval_t99(
        t_nom,
        0.002,
        BenchUnknown::AreaMm2,
        [100.0, 1.0, 0.80, 930.0],
        0.5,
        2.0,
    )
    .unwrap();
    assert_eq!(enc.classification, RootClassification::Unique);
    let [lo, hi] = enc.feasible_interval.unwrap();
    assert!(lo < 1.0 && 1.0 < hi, "expected 1.0 inside [{lo}, {hi}]");
    assert!((enc.nominal_x.unwrap() - 1.0).abs() < 1e-5);
    assert!(!enc.clipped_lower && !enc.clipped_upper);

    // Out-of-domain t99 is explicitly Infeasible
    let out = solve_feasible_interval_t99(
        5.0,
        0.001,
        BenchUnknown::AreaMm2,
        [100.0, 1.0, 0.80, 930.0],
        0.5,
        2.0,
    )
    .unwrap();
    assert_eq!(out.classification, RootClassification::Infeasible);
    assert!(out.feasible_interval.is_none());
}

#[test]
fn nonlinear_trace_fit_recovers_truth_and_withholds_unidentified_cd_a_error_bars() {
    let truth = [100.0, 1.25, 0.80, 1400.0];
    let times: Vec<f64> = (0..18).map(|i| 0.002 + (i as f64) * 0.002).collect();
    let y_true = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &times).unwrap();
    let all_obs: Vec<TraceObservation> = times
        .iter()
        .zip(y_true.iter())
        .map(|(&t, &y)| TraceObservation {
            time_s: t,
            value: y,
            sigma: 2.0,
        })
        .collect();
    let train = &all_obs[..12];
    let holdout = &all_obs[12..];

    // 1. Well-posed fit: area and overpressure free (volume and Cd fixed)
    let cfg_well = TraceFitConfig {
        observable: TraceObservable::GaugePressurePa,
        initial_guess: [100.0, 0.90, 0.80, 1100.0],
        free_mask: [false, true, false, true],
        max_iterations: 40,
        rank_tol: 1e-4,
    };
    let fit_well = fit_blowdown_trace(&cfg_well, train, holdout).unwrap();
    assert!(fit_well.converged);
    assert!(!fit_well.rank_deficient);
    assert_eq!(fit_well.numerical_rank, 2);
    assert!(fit_well.jacobian_audit.stable);
    assert!(
        (fit_well.parameters[1].value - 1.25).abs() < 0.01,
        "area={}",
        fit_well.parameters[1].value
    );
    assert!(
        (fit_well.parameters[3].value - 1400.0).abs() < 5.0,
        "p0={}",
        fit_well.parameters[3].value
    );
    assert!(fit_well.parameters[1].sigma_1.is_some());
    assert!(fit_well.parameters[3].sigma_1.is_some());
    assert!(fit_well.holdout_rmse.unwrap() < 2.0);
    assert_eq!(fit_well.holdout_bands.len(), holdout.len());
    for b in &fit_well.holdout_bands {
        assert!(b.band_2sigma[0] <= b.predicted && b.predicted <= b.band_2sigma[1]);
    }

    // 2. Degenerate fit: BOTH area and Cd free -> flat Cd*A manifold!
    // Must detect rank_deficient, withhold individual A & Cd sigmas, yet report finite Cd*A sigma!
    let cfg_deg = TraceFitConfig {
        observable: TraceObservable::GaugePressurePa,
        initial_guess: [100.0, 1.0, 0.75, 1300.0],
        free_mask: [false, true, true, true],
        max_iterations: 30,
        rank_tol: 1e-3,
    };
    let fit_deg = fit_blowdown_trace(&cfg_deg, train, &[]).unwrap();
    assert!(
        fit_deg.rank_deficient,
        "expected rank deficiency on free (A, Cd, P0)"
    );
    assert_eq!(fit_deg.numerical_rank, 2);
    assert!(fit_deg.parameters[1].uncertainty_withheld);
    assert!(fit_deg.parameters[1].sigma_1.is_none());
    assert!(fit_deg.parameters[2].uncertainty_withheld);
    assert!(fit_deg.parameters[2].sigma_1.is_none());
    // Overpressure remains identifiable and keeps a finite sigma!
    assert!(!fit_deg.parameters[3].uncertainty_withheld);
    assert!(fit_deg.parameters[3].sigma_1.is_some());
    // Identifiable conductance product Cd * A matches truth (1.25 * 0.80 = 1.00 mm^2) AND has finite sigma!
    assert!(
        (fit_deg.conductance_cd_a_mm2 - 1.00).abs() < 0.02,
        "cd*a={}",
        fit_deg.conductance_cd_a_mm2
    );
    assert!(fit_deg.conductance_sigma_mm2.is_some());
    assert!(fit_deg.null_direction.is_some());
}

#[test]
fn round4_quantities_roots_and_fit_edge_case_regressions() {
    // 1. Negative absolute pressure on source must be rejected (physical bound)
    let neg_abs = convert_quantity(
        -500.0,
        Some("-500"),
        None,
        "Pa",
        "Pa_g",
        Some(101_325.0),
        None,
    );
    assert!(
        neg_abs.unwrap_err().contains("physical_bound"),
        "negative absolute pressure must be rejected"
    );

    // 2. Exact rational evaluation avoids float rounding on 0 C -> 32 F, 100 C -> 212 F, -40 C -> -40 F
    for (c_str, c_val, f_expected) in [
        ("0", 0.0, 32.0),
        ("100", 100.0, 212.0),
        ("-40", -40.0, -40.0),
    ] {
        let res = convert_quantity(c_val, Some(c_str), None, "C", "F", None, None).unwrap();
        assert_eq!(res.output_value, f_expected);
        assert_eq!(
            res.exact_output_rational,
            Some(Rational::from_int(f_expected as i128))
        );
    }

    // 3. Overflowing scaled sigma must be rejected (never silently emitted as NaN/Inf/JSON null)
    let overflow_sigma = convert_quantity(1.0, Some("1"), Some(1e305), "MPa", "Pa", None, None);
    assert!(overflow_sigma.is_err());

    // 4. PressureRatioFromGauge rejects sub-vacuum pg + pa < 0
    let sub_vac = propagate_correlated_gum(
        GumExpression::PressureRatioFromGauge,
        &[
            UncertainInput {
                name: "pg".into(),
                value: -200_000.0,
                sigma: 10.0,
                unit: "Pa".into(),
            },
            UncertainInput {
                name: "pa".into(),
                value: 101_325.0,
                sigma: 10.0,
                unit: "Pa".into(),
            },
        ],
        &[vec![1.0, 0.0], vec![0.0, 1.0]],
    );
    assert!(sub_vac.is_err());

    // 5. Difference & Sum reject mismatched units
    let unit_mismatch = propagate_correlated_gum(
        GumExpression::Difference,
        &[
            UncertainInput {
                name: "a".into(),
                value: 10.0,
                sigma: 0.1,
                unit: "Pa".into(),
            },
            UncertainInput {
                name: "b".into(),
                value: 1.0,
                sigma: 0.1,
                unit: "kPa".into(),
            },
        ],
        &[vec![1.0, 0.0], vec![0.0, 1.0]],
    );
    assert!(unit_mismatch.is_err());

    // 6. Extreme gamma=5.0 & area_ratio=1e8 converge cleanly in log-Mach coordinates
    for (area_ratio, gamma) in [(1000.0, 5.0), (1e8, 1.01), (1e6, 1.67)] {
        let sol = solve_mach_area(area_ratio, gamma).unwrap();
        assert_eq!(sol.classification, RootClassification::Multiple);
        assert_eq!(sol.branches.len(), 2);
        for b in &sol.branches {
            assert!(b.mach.is_finite() && b.mach > 0.0);
            let rel_err = (isentropic_area_ratio(b.mach, gamma) - area_ratio).abs() / area_ratio;
            assert!(
                rel_err < 1e-10,
                "area_ratio={area_ratio}, gamma={gamma}, branch={}, rel_err={rel_err}",
                b.branch
            );
        }
    }

    // 7. Decreasing-unknown boundary clipping reports clipped_lower/clipped_upper in x-coordinates
    // For AreaMm2, larger area -> smaller t99. A target t99 near the high end (small area) clips clipped_lower!
    let t_at_lo = eval_bench_t99_s(100.0, 0.5, 0.80, 930.0).unwrap();
    let enc_low_x = solve_feasible_interval_t99(
        t_at_lo - 0.001,
        0.005,
        BenchUnknown::AreaMm2,
        [100.0, 1.0, 0.80, 930.0],
        0.5,
        2.0,
    )
    .unwrap();
    assert_eq!(
        enc_low_x.classification,
        RootClassification::BoundaryCritical
    );
    assert!(enc_low_x.clipped_lower, "expected lower x boundary clip");
    assert!(
        !enc_low_x.clipped_upper,
        "did not expect upper x boundary clip"
    );

    // 8. Extreme tiny sigma (1e-160) cleanly refuses chi2 overflow (never returns NaN/Inf);
    //    sub-micro-scale sigma (1e-100) converges cleanly via whitened Jacobian J/sigma.
    let truth = [100.0, 1.25, 0.80, 1400.0];
    let times: Vec<f64> = (0..8).map(|i| 0.002 + (i as f64) * 0.003).collect();
    let y_true = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &times).unwrap();
    let overflow_sigma_obs: Vec<TraceObservation> = times
        .iter()
        .zip(y_true.iter())
        .map(|(&t, &y)| TraceObservation {
            time_s: t,
            value: y,
            sigma: 1e-160,
        })
        .collect();
    let cfg = TraceFitConfig {
        observable: TraceObservable::GaugePressurePa,
        initial_guess: [100.0, 1.10, 0.80, 1250.0],
        free_mask: [false, true, false, true],
        max_iterations: 25,
        rank_tol: 1e-4,
    };
    assert!(
        fit_blowdown_trace(&cfg, &overflow_sigma_obs, &[]).is_err(),
        "overflowing weighted chi2 must fail explicitly rather than produce NaN/Inf"
    );

    let tiny_sigma_obs: Vec<TraceObservation> = times
        .iter()
        .zip(y_true.iter())
        .map(|(&t, &y)| TraceObservation {
            time_s: t,
            value: y,
            sigma: 1e-100,
        })
        .collect();
    let fit_tiny = fit_blowdown_trace(&cfg, &tiny_sigma_obs, &[]).unwrap();
    assert!(fit_tiny.chi2.is_finite());
    assert!(fit_tiny.train_rmse.is_finite());
    assert!((fit_tiny.parameters[1].value - 1.25).abs() < 0.02);
}

#[test]
fn comprehensive_wave8_quantities_roots_and_fit_coverage() {
    use fart_core::quantities::{Dimension, QuantityFrame};
    use fart_core::roots::brent_dekker;

    // 1. Dimension / QuantityFrame / Rational methods & parse_decimal_rational edge cases
    assert_eq!(Dimension::DIMENSIONLESS.label(), "1");
    assert_eq!(Dimension::PRESSURE.label(), "M L^-1 T^-2");
    assert_eq!(Dimension::TEMPERATURE.label(), "Theta");
    assert_eq!(Dimension::VOLUME.label(), "L^3");
    assert_eq!(Dimension::AREA.label(), "L^2");
    assert_eq!(Dimension::LENGTH.label(), "L");
    assert_eq!(Dimension::MASS.label(), "M");
    assert_eq!(Dimension::TIME.label(), "T");
    assert_eq!(Dimension::VELOCITY.label(), "L T^-1");
    assert_eq!(Dimension::MASS_FLOW.label(), "M T^-1");
    assert_eq!(Dimension::FREQUENCY.label(), "T^-1");
    assert_eq!(
        Dimension {
            mass: 2,
            length: 0,
            time: 0,
            temp: 0
        }
        .label(),
        "derived"
    );

    assert_eq!(QuantityFrame::Ratio.as_str(), "ratio");
    assert_eq!(
        QuantityFrame::AbsolutePressure.as_str(),
        "absolute-pressure"
    );
    assert_eq!(QuantityFrame::GaugePressure.as_str(), "gauge-pressure");
    assert_eq!(
        QuantityFrame::PressureInterval.as_str(),
        "pressure-interval"
    );
    assert_eq!(
        QuantityFrame::AbsoluteTemperature.as_str(),
        "absolute-temperature"
    );
    assert_eq!(
        QuantityFrame::TemperatureInterval.as_str(),
        "temperature-interval"
    );

    assert!(Rational::new(1, 0).is_none());
    let r_neg = Rational::new(2, -4).unwrap();
    assert_eq!(r_neg, Rational::new(-1, 2).unwrap());
    assert_eq!(r_neg.format_exact(), "-1/2");
    assert_eq!(Rational::from_int(7).format_exact(), "7");
    let r_a = Rational::new(3, 4).unwrap();
    let r_b = Rational::new(1, 2).unwrap();
    assert_eq!(r_a.checked_add(r_b), Rational::new(5, 4));
    assert_eq!(r_a.checked_sub(r_b), Rational::new(1, 4));
    assert_eq!(r_a.checked_mul(r_b), Rational::new(3, 8));
    assert_eq!(r_a.checked_div(r_b), Rational::new(3, 2));
    assert!(r_a.checked_div(Rational::from_int(0)).is_none());
    assert_eq!(parse_decimal_rational("+12.5"), Rational::new(25, 2));
    assert_eq!(parse_decimal_rational("0.00"), Some(Rational::from_int(0)));
    assert_eq!(
        parse_decimal_rational("1e3"),
        Some(Rational::from_int(1000))
    );
    assert_eq!(parse_decimal_rational("2.5e-2"), Rational::new(1, 40));
    assert!(parse_decimal_rational("").is_none());
    assert!(parse_decimal_rational("1.2.3").is_none());
    assert!(parse_decimal_rational("1e99").is_none());
    assert!(parse_decimal_rational("1e-99").is_none());

    // 2. convert_quantity across frames, temperatures, gauge<->gauge, and error guards
    let g2g = convert_quantity(10.0, Some("10"), Some(0.1), "psi_g", "Pa_g", None, None).unwrap();
    assert!((g2g.output_value - 68_947.572_931_683_61).abs() < 1e-6);
    let a2g = convert_quantity(
        102_255.0,
        Some("102255"),
        Some(5.0),
        "Pa",
        "Pa_g",
        Some(101_325.0),
        Some(3.0),
    )
    .unwrap();
    assert!((a2g.output_value - 930.0).abs() < 1e-12);
    assert!(a2g.used_ambient_reference);
    let k2c = convert_quantity(293.15, Some("293.15"), None, "K", "C", None, None).unwrap();
    assert!((k2c.output_value - 20.0).abs() < 1e-12);
    let f2c = convert_quantity(68.0, Some("68"), None, "F", "C", None, None).unwrap();
    assert!((f2c.output_value - 20.0).abs() < 1e-12);
    // Error paths
    assert!(convert_quantity(f64::NAN, None, None, "Pa", "kPa", None, None).is_err());
    assert!(convert_quantity(1.0, None, Some(-1.0), "Pa", "kPa", None, None).is_err());
    assert!(convert_quantity(1.0, None, Some(f64::INFINITY), "Pa", "kPa", None, None).is_err());
    assert!(convert_quantity(1.0, None, None, "bogus", "Pa", None, None).is_err());
    assert!(convert_quantity(1.0, None, None, "Pa", "bogus", None, None).is_err());
    assert!(
        convert_quantity(100.0, None, None, "Pa_g", "Pa", Some(-10.0), None).is_err(),
        "negative ambient_pa rejected"
    );
    assert!(
        convert_quantity(100.0, None, None, "Pa_g", "Pa", Some(101_325.0), Some(-1.0)).is_err(),
        "negative ambient_sigma rejected"
    );
    assert!(
        convert_quantity(-200_000.0, None, None, "Pa_g", "Pa", Some(101_325.0), None).is_err(),
        "sub-vacuum gauge+ambient rejected"
    );

    // 3. All GumExpression variants (Sum, Ratio, Product, PressureRatioFromGauge) + validation errors
    let two = |a: f64, b: f64, u: &str| {
        vec![
            UncertainInput {
                name: "x".into(),
                value: a,
                sigma: 0.1,
                unit: u.into(),
            },
            UncertainInput {
                name: "y".into(),
                value: b,
                sigma: 0.2,
                unit: u.into(),
            },
        ]
    };
    let eye2 = vec![vec![1.0, 0.0], vec![0.0, 1.0]];
    let s_res = propagate_correlated_gum(GumExpression::Sum, &two(3.0, 4.0, "Pa"), &eye2).unwrap();
    assert!((s_res.value - 7.0).abs() < 1e-12);
    let r_res =
        propagate_correlated_gum(GumExpression::Ratio, &two(6.0, 2.0, "Pa"), &eye2).unwrap();
    assert!((r_res.value - 3.0).abs() < 1e-12);
    let p_res =
        propagate_correlated_gum(GumExpression::Product, &two(3.0, 4.0, "1"), &eye2).unwrap();
    assert!((p_res.value - 12.0).abs() < 1e-12);
    let pr_res = propagate_correlated_gum(
        GumExpression::PressureRatioFromGauge,
        &two(930.0, 101_325.0, "Pa"),
        &eye2,
    )
    .unwrap();
    assert!((pr_res.value - (102_255.0 / 101_325.0)).abs() < 1e-12);
    // GUM validation errors
    assert!(propagate_correlated_gum(GumExpression::Sum, &[], &[]).is_err());
    assert!(
        propagate_correlated_gum(
            GumExpression::Sum,
            &[UncertainInput {
                name: "x".into(),
                value: 1.0,
                sigma: -0.1,
                unit: "1".into()
            }],
            &[vec![1.0]]
        )
        .is_err()
    );
    assert!(
        propagate_correlated_gum(GumExpression::Sum, &two(1.0, 2.0, "1"), &[vec![1.0]]).is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::Sum,
            &two(1.0, 2.0, "1"),
            &[vec![0.5, 0.0], vec![0.0, 1.0]]
        )
        .is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::Sum,
            &two(1.0, 2.0, "1"),
            &[vec![1.0, 1.5], vec![1.5, 1.0]]
        )
        .is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::Sum,
            &two(1.0, 2.0, "1"),
            &[vec![1.0, 0.2], vec![0.3, 1.0]]
        )
        .is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::Difference,
            &two(1.0, 2.0, "1")[..1],
            &[vec![1.0]]
        )
        .is_err()
    );
    assert!(propagate_correlated_gum(GumExpression::Ratio, &two(1.0, 0.0, "1"), &eye2).is_err());
    assert!(
        propagate_correlated_gum(GumExpression::Ratio, &two(1.0, 2.0, "1")[..1], &[vec![1.0]])
            .is_err()
    );
    assert!(
        propagate_correlated_gum(GumExpression::IdealGasMass, &two(1.0, 2.0, "1"), &eye2).is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::PressureRatioFromGauge,
            &two(930.0, 0.0, "Pa"),
            &eye2
        )
        .is_err()
    );
    assert!(
        propagate_correlated_gum(
            GumExpression::PressureRatioFromGauge,
            &two(1.0, 2.0, "Pa")[..1],
            &[vec![1.0]]
        )
        .is_err()
    );

    // 4. brent_dekker, solve_mach_area, and solve_feasible_interval_t99 across all BenchUnknowns
    assert_eq!(RootClassification::Unique.as_str(), "unique");
    assert_eq!(RootClassification::Multiple.as_str(), "multiple");
    assert_eq!(
        RootClassification::BoundaryCritical.as_str(),
        "boundary-critical"
    );
    assert_eq!(RootClassification::Infeasible.as_str(), "infeasible");
    assert!(brent_dekker(&|x| x, 1.0, 0.0, 1e-12, 50).is_err());
    assert!(brent_dekker(&|x| x, 0.0, 1.0, -1.0, 50).is_err());
    assert!(brent_dekker(&|x| x, 0.0, 1.0, 1e-12, 0).is_err());
    assert!(brent_dekker(&|_| f64::NAN, 0.0, 1.0, 1e-12, 50).is_err());
    assert!(brent_dekker(&|x| x * x + 1.0, 0.0, 1.0, 1e-12, 50).is_err());
    assert_eq!(brent_dekker(&|x| x, 0.0, 1.0, 1e-12, 50).unwrap().0, 0.0);
    assert_eq!(
        brent_dekker(&|x| x - 1.0, 0.0, 1.0, 1e-12, 50).unwrap().0,
        1.0
    );
    assert!(brent_dekker(&|x| x.powi(5) - 0.5, 0.0, 1.0, 1e-14, 1).is_err());

    assert!(solve_mach_area(f64::NAN, 1.4).is_err());
    assert!(solve_mach_area(2.0, 1.0).is_err());
    assert!(solve_mach_area(0.0, 1.4).is_err());
    assert!(solve_mach_area(1e9, 1.4).is_err());

    let t_nom = eval_bench_t99_s(100.0, 1.0, 0.80, 930.0).unwrap();
    for (unk, lo, hi) in [
        (BenchUnknown::VolumeMl, 50.0, 200.0),
        (BenchUnknown::Cd, 0.6, 0.9),
        (BenchUnknown::OverpressurePa, 350.0, 4200.0),
    ] {
        let enc = solve_feasible_interval_t99(t_nom, 0.002, unk, [100.0, 1.0, 0.80, 930.0], lo, hi)
            .unwrap();
        assert_eq!(enc.classification, RootClassification::Unique);
        assert!(enc.feasible_interval.is_some());
    }
    // Increasing-unknown (VolumeMl) clipped at upper boundary
    let t_vol_hi = eval_bench_t99_s(200.0, 1.0, 0.80, 930.0).unwrap();
    let enc_vol_hi = solve_feasible_interval_t99(
        t_vol_hi - 0.001,
        0.005,
        BenchUnknown::VolumeMl,
        [100.0, 1.0, 0.80, 930.0],
        50.0,
        200.0,
    )
    .unwrap();
    assert!(enc_vol_hi.clipped_upper);
    // Invalid interval inputs
    assert!(
        solve_feasible_interval_t99(
            -1.0,
            0.001,
            BenchUnknown::VolumeMl,
            [100.0, 1.0, 0.8, 930.0],
            50.0,
            200.0
        )
        .is_err()
    );
    assert!(
        solve_feasible_interval_t99(
            0.05,
            -0.001,
            BenchUnknown::VolumeMl,
            [100.0, 1.0, 0.8, 930.0],
            50.0,
            200.0
        )
        .is_err()
    );
    assert!(
        solve_feasible_interval_t99(
            0.05,
            0.001,
            BenchUnknown::VolumeMl,
            [100.0, 1.0, 0.8, 930.0],
            200.0,
            50.0
        )
        .is_err()
    );
    assert!(eval_bench_t99_s(-10.0, 1.0, 0.8, 930.0).is_err());

    // 5. TraceObservable::MassFlowKgPerS + fit validation error paths
    assert_eq!(
        TraceObservable::GaugePressurePa.as_str(),
        "gauge_pressure_pa"
    );
    assert_eq!(TraceObservable::MassFlowKgPerS.as_str(), "mass_flow_kg_s");
    assert_eq!(TraceObservable::GaugePressurePa.unit(), "Pa_g");
    assert_eq!(TraceObservable::MassFlowKgPerS.unit(), "kg/s");
    let times: Vec<f64> = (0..8).map(|i| 0.002 + (i as f64) * 0.003).collect();
    let mdot = evaluate_blowdown_trace(
        [100.0, 1.1, 0.8, 1200.0],
        TraceObservable::MassFlowKgPerS,
        &times,
    )
    .unwrap();
    let mf_obs: Vec<TraceObservation> = times
        .iter()
        .zip(mdot.iter())
        .map(|(&t, &y)| TraceObservation {
            time_s: t,
            value: y,
            sigma: 1e-6,
        })
        .collect();
    let mf_cfg = TraceFitConfig {
        observable: TraceObservable::MassFlowKgPerS,
        initial_guess: [100.0, 0.95, 0.8, 1100.0],
        free_mask: [false, true, false, true],
        max_iterations: 20,
        rank_tol: 1e-4,
    };
    let mf_fit = fit_blowdown_trace(&mf_cfg, &mf_obs, &[]).unwrap();
    assert!((mf_fit.parameters[1].value - 1.1).abs() < 0.05);
    assert!(fit_blowdown_trace(&TraceFitConfig::default(), &mf_obs[..1], &[]).is_err());
    let no_free = TraceFitConfig {
        free_mask: [false; 4],
        ..TraceFitConfig::default()
    };
    assert!(fit_blowdown_trace(&no_free, &mf_obs, &[]).is_err());
    let mut bad_obs = mf_obs.clone();
    bad_obs[0].sigma = 0.0;
    assert!(fit_blowdown_trace(&mf_cfg, &bad_obs, &[]).is_err());
}
