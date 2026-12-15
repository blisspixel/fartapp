//! Integration tests for Wave 6 time-series harmonic/planetary channel analysis
//! and Wave 7 bounded-memory parallel streaming reductions.

use std::f64::consts::TAU;

use fart_core::streaming::{
    BoundarySample, StreamConfig, StreamRow, merge_partitions, reduce_partition,
};
use fart_core::timeseries::{
    HarmonicFitConfig, HarmonicNormalAccumulator, PlanetaryChannelSample, TimeSeriesSample,
    compare_planetary_channels, fit_uneven_harmonic, score_hidden_trace_prediction,
};

#[test]
fn uneven_harmonic_wls_recovers_truth_handles_gaps_holdout_and_merges_cleanly() {
    let mut samples = Vec::new();
    let mut idx = 0usize;
    for step in 0..144 {
        let t = (step as f64) / 48.0; // 0..3.0 sols
        if (1.20..=1.40).contains(&t) {
            continue; // deliberate telemetry gap
        }
        let y = 740.0 + 1.5 * t + 18.0 * (TAU * t).cos() - 6.0 * (TAU * t).sin()
            + 7.5 * (2.0 * TAU * t).cos()
            + 3.0 * (2.0 * TAU * t).sin();
        samples.push(TimeSeriesSample {
            row_index: idx,
            time: t,
            value: y,
            sigma: 0.25,
            quality_ok: true,
        });
        idx += 1;
    }

    let cfg = HarmonicFitConfig {
        period: 1.0,
        harmonics: 2,
        include_linear_drift: true,
        holdout_start_time: Some(2.0),
        gap_threshold: 0.05,
    };
    let report = fit_uneven_harmonic(&samples, cfg).expect("harmonic fit");
    assert!(!report.solution.rank_deficient);
    assert_eq!(report.solution.rank, 6);
    assert!(report.gap_count >= 1);
    assert!((report.solution.offset - 740.0).abs() < 1e-8);
    assert!((report.solution.linear_drift - 1.5).abs() < 1e-8);
    let amp1 = 18.0_f64.hypot(-6.0);
    let amp2 = 7.5_f64.hypot(3.0);
    assert!((report.solution.components[0].amplitude - amp1).abs() < 1e-8);
    assert!((report.solution.components[1].amplitude - amp2).abs() < 1e-8);
    assert!(report.train_rmse < 1e-10);
    assert!(report.holdout_rmse.unwrap() < 1e-9);
    assert!(report.holdout_mae.unwrap() < 1e-9);
    assert!(report.solution.param_std_errors.iter().all(Option::is_some));

    // Split normal accumulator merge matches monolithic solution identically.
    let train: Vec<_> = samples.iter().copied().filter(|s| s.time < 2.0).collect();
    let mid = train.len() / 2;
    let mut a = HarmonicNormalAccumulator::new(1.0, 2, true, train[0].time).unwrap();
    let mut b = HarmonicNormalAccumulator::new(1.0, 2, true, train[0].time).unwrap();
    for s in &train[..mid] {
        a.push(s.time, s.value, s.sigma).unwrap();
    }
    for s in &train[mid..] {
        b.push(s.time, s.value, s.sigma).unwrap();
    }
    a.merge(&b).unwrap();
    let merged_sol = a.solve().unwrap();
    for (p1, p2) in merged_sol.params.iter().zip(&report.solution.params) {
        assert!((p1 - p2).abs() < 1e-11);
    }

    // Rank-deficient sampling (all timestamps identical modulo period) withholds finite std errors.
    let degenerate: Vec<TimeSeriesSample> = (0..10)
        .map(|k| TimeSeriesSample {
            row_index: k,
            time: k as f64, // integer sols -> sin(2*pi*t) == 0, cos(2*pi*t) == 1 identically!
            value: 740.0,
            sigma: 1.0,
            quality_ok: true,
        })
        .collect();
    let deg_rep = fit_uneven_harmonic(
        &degenerate,
        HarmonicFitConfig {
            period: 1.0,
            harmonics: 1,
            include_linear_drift: false,
            holdout_start_time: None,
            gap_threshold: 2.0,
        },
    )
    .expect("degenerate fit solves with pseudoinverse");
    assert!(deg_rep.solution.rank_deficient);
    assert!(
        deg_rep
            .solution
            .param_std_errors
            .iter()
            .all(Option::is_none)
    );
    assert!(!deg_rep.solution.condition_number.is_finite());

    // Hidden-trace scoring against true forecast.
    let hidden_preds: Vec<f64> = samples
        .iter()
        .filter(|s| s.time >= 2.0)
        .map(|s| report.solution.predict(s.time))
        .collect();
    let score = score_hidden_trace_prediction(&samples, 2.0, &hidden_preds).unwrap();
    assert!(score.rmse < 1e-9);
    assert_eq!(score.within_2sigma_fraction, 1.0);
    assert!(score_hidden_trace_prediction(&samples, 2.0, &[0.0]).is_err());
}

#[test]
fn planetary_channels_separate_brightness_and_surface_and_gate_coverage() {
    let mut rows = Vec::new();
    for k in 0..10 {
        rows.push(PlanetaryChannelSample {
            terrain_class: "mare".to_owned(),
            local_time_hr: 12.2 + 0.4 * (k as f64),
            brightness_temperature_k: 340.0,
            inferred_surface_temperature_k: 346.5,
            quality_ok: true,
        });
    }
    // Sparse bin in highland night (only 2 of 10 expected)
    for k in 0..2 {
        rows.push(PlanetaryChannelSample {
            terrain_class: "highland".to_owned(),
            local_time_hr: 1.0 + 0.5 * (k as f64),
            brightness_temperature_k: 105.0,
            inferred_surface_temperature_k: 107.0,
            quality_ok: true,
        });
    }
    let bins = compare_planetary_channels(&rows, 6, 10, 0.5).unwrap();
    assert_eq!(bins.len(), 2);
    let mare = bins.iter().find(|b| b.terrain_class == "mare").unwrap();
    let high = bins.iter().find(|b| b.terrain_class == "highland").unwrap();
    assert!(mare.sufficient_coverage);
    assert!((mare.mean_diff_inferred_minus_brightness_k - 6.5).abs() < 1e-12);
    assert!(!high.sufficient_coverage);
    assert!((high.sampling_coverage_fraction - 0.2).abs() < 1e-12);
    assert!(compare_planetary_channels(&rows, 5, 10, 0.5).is_err());
}

#[test]
fn streaming_partition_merge_catches_seam_peaks_and_matches_serial_exactly() {
    let n = 4_000usize;
    let parts = 8usize;
    let chunk = n / parts;
    let cfg = StreamConfig {
        unit_scale: 100.0,
        unit_offset: 0.0,
        peak_threshold: 850.0,
        harmonic_period: 1.0,
        harmonics: 2,
        tile_t_start: 0.0,
        tile_t_end: 4.0,
        tile_count: 32,
    };

    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let t = (i as f64 / n as f64) * 4.0;
        let mut raw = 7.4 + 0.15 * (TAU * t).cos() + 0.05 * (2.0 * TAU * t).sin();
        let mut q = 0;
        if i == 123 {
            q = 1; // flagged outlier
            raw = 99.0;
        }
        // Inject peaks right on partition boundaries: `chunk - 1` (last row of part 0) and `2*chunk` (first row of part 2)
        if i == chunk - 1 || i == 2 * chunk || i == n / 2 {
            raw = 9.4; // 940 Pa > 850 Pa threshold
        }
        rows.push(StreamRow {
            row_index: i as u64,
            group_id: (i % 4) as u32,
            time: t,
            raw_value: raw,
            quality_flag: q,
        });
    }

    let serial_part = reduce_partition(0, &rows, cfg, None, None).unwrap();
    let serial = merge_partitions(vec![serial_part], cfg).unwrap();

    // Parallel / multi-partition reduction WITHOUT pre-scan halos, merged in scrambled order.
    let mut part_list = Vec::new();
    for pid in (0..parts).rev() {
        let s = pid * chunk;
        let e = s + chunk;
        let red = reduce_partition(pid, &rows[s..e], cfg, None, None).unwrap();
        part_list.push(red);
    }
    let merged = merge_partitions(part_list.clone(), cfg).unwrap();

    assert_eq!(merged.accepted_rows, serial.accepted_rows);
    assert_eq!(merged.flagged_rows, 1);
    assert_eq!(merged.global.min_row, serial.global.min_row);
    assert_eq!(merged.global.max_row, serial.global.max_row);
    assert!((merged.global.mean - serial.global.mean).abs() < 1e-11);
    assert!(
        (merged.global.sample_std().unwrap() - serial.global.sample_std().unwrap()).abs() < 1e-11
    );
    assert!((merged.global.total_sum() - serial.global.total_sum()).abs() < 1e-8);

    // All three peaks (including both boundary seam peaks!) recovered identically.
    let par_peaks: Vec<u64> = merged.peaks.iter().map(|p| p.row_index).collect();
    let ser_peaks: Vec<u64> = serial.peaks.iter().map(|p| p.row_index).collect();
    assert_eq!(par_peaks, ser_peaks);
    assert!(par_peaks.contains(&((chunk - 1) as u64)));
    assert!(par_peaks.contains(&((2 * chunk) as u64)));
    assert!(merged.peaks.iter().any(|p| p.at_partition_seam));

    // Also test explicit left/right halo peak detection directly.
    let left_h = BoundarySample {
        row_index: 99,
        group_id: 0,
        time: 0.1,
        value: 740.0,
    };
    let right_h = BoundarySample {
        row_index: 102,
        group_id: 0,
        time: 0.4,
        value: 740.0,
    };
    let tiny_rows = [
        StreamRow {
            row_index: 100,
            group_id: 0,
            time: 0.2,
            raw_value: 9.5,
            quality_flag: 0,
        },
        StreamRow {
            row_index: 101,
            group_id: 0,
            time: 0.3,
            raw_value: 9.6,
            quality_flag: 0,
        },
    ];
    let halo_red = reduce_partition(1, &tiny_rows, cfg, Some(left_h), Some(right_h)).unwrap();
    assert_eq!(halo_red.peaks.len(), 1);
    assert_eq!(halo_red.peaks[0].row_index, 101);
    assert!(halo_red.peaks[0].at_partition_seam);

    // Duplicate partition IDs must be refused on merge.
    let dup = vec![part_list[0].clone(), part_list[0].clone()];
    assert!(merge_partitions(dup, cfg).is_err());
}

#[test]
fn round3_audit_regressions_single_sample_seam_neumaier_large_sigma_and_overflow() {
    // 1. 1-accepted-sample interior partition must preserve its seam peak across merge_partitions.
    let cfg = StreamConfig {
        unit_scale: 1.0,
        unit_offset: 0.0,
        peak_threshold: 850.0,
        harmonic_period: 1.0,
        harmonics: 1,
        tile_t_start: 0.0,
        tile_t_end: 1.0,
        tile_count: 8,
    };
    let p0 = reduce_partition(
        0,
        &[
            StreamRow {
                row_index: 0,
                group_id: 0,
                time: 0.1,
                raw_value: 700.0,
                quality_flag: 0,
            },
            StreamRow {
                row_index: 1,
                group_id: 0,
                time: 0.2,
                raw_value: 750.0,
                quality_flag: 0,
            },
        ],
        cfg,
        None,
        None,
    )
    .unwrap();
    let p1 = reduce_partition(
        1,
        &[StreamRow {
            row_index: 2,
            group_id: 0,
            time: 0.3,
            raw_value: 950.0,
            quality_flag: 0,
        }],
        cfg,
        None,
        None,
    )
    .unwrap();
    let p2 = reduce_partition(
        2,
        &[
            StreamRow {
                row_index: 3,
                group_id: 0,
                time: 0.4,
                raw_value: 700.0,
                quality_flag: 0,
            },
            StreamRow {
                row_index: 4,
                group_id: 0,
                time: 0.5,
                raw_value: 720.0,
                quality_flag: 0,
            },
        ],
        cfg,
        None,
        None,
    )
    .unwrap();
    let merged = merge_partitions(vec![p0, p1, p2], cfg).unwrap();
    assert_eq!(merged.peaks.len(), 1);
    assert_eq!(merged.peaks[0].row_index, 2);
    assert!(merged.peaks[0].at_partition_seam);

    // 2. GroupStats::merge preserves Neumaier low-order compensation across opposite large sums.
    let mut ga = fart_core::streaming::GroupStats::default();
    ga.push(0, -1e16);
    ga.push(1, 0.25);
    let mut gb = fart_core::streaming::GroupStats::default();
    gb.push(2, 1e16);
    gb.push(3, 0.5);
    ga.merge(&gb);
    assert!(
        (ga.total_sum() - 0.75).abs() < 1e-12,
        "got {}",
        ga.total_sum()
    );

    // 3. Large-sigma (w = 1e-16) harmonic fit must still diagonalize accurately in Jacobi.
    let samples: Vec<TimeSeriesSample> = (0..64)
        .map(|k| {
            let t = (k as f64) / 32.0;
            TimeSeriesSample {
                row_index: k,
                time: t,
                value: 500.0 + 12.0 * (TAU * t).cos() - 5.0 * (TAU * t).sin(),
                sigma: 1e8,
                quality_ok: true,
            }
        })
        .collect();
    let rep = fit_uneven_harmonic(
        &samples,
        HarmonicFitConfig {
            period: 1.0,
            harmonics: 1,
            include_linear_drift: false,
            holdout_start_time: None,
            gap_threshold: 0.5,
        },
    )
    .unwrap();
    assert!((rep.solution.offset - 500.0).abs() < 1e-6);
    assert!((rep.solution.components[0].amplitude - 13.0).abs() < 1e-6);

    // 4. Constant-zero residuals yield None for lag-1 autocorrelation (not false 0.0).
    let exact: Vec<TimeSeriesSample> = (0..16)
        .map(|k| TimeSeriesSample {
            row_index: k,
            time: (k as f64) / 8.0,
            value: 100.0,
            sigma: 1.0,
            quality_ok: true,
        })
        .collect();
    let exact_rep = fit_uneven_harmonic(
        &exact,
        HarmonicFitConfig {
            period: 1.0,
            harmonics: 1,
            include_linear_drift: false,
            holdout_start_time: None,
            gap_threshold: 0.5,
        },
    )
    .unwrap();
    assert!(exact_rep.train_lag1_autocorr.is_none());

    // 5. Overflow in HarmonicNormalAccumulator::push fails cleanly without mutating state.
    let mut acc = HarmonicNormalAccumulator::new(1.0, 1, false, 0.0).unwrap();
    assert!(acc.push(0.0, 1e308, 1.0).is_err());
    assert_eq!(acc.count, 0);
    assert!(acc.push(1e308, 1.0, 1.0).is_err());
    assert_eq!(acc.count, 0);

    // 6. Infinite tile_span rejected by StreamConfig::validate.
    let bad_cfg = StreamConfig {
        tile_t_start: -1e308,
        tile_t_end: 1e308,
        ..cfg
    };
    assert!(bad_cfg.validate().is_err());
}
