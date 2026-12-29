//! Offline pressure observation budget lab (#140). Run with --nocapture.
//! All arms see the same seeded synthetic trace at matching timestamps.

use fart_core::fit::{
    TraceFitConfig, TraceFitResult, TraceObservable, TraceObservation, evaluate_blowdown_trace,
    fit_blowdown_trace,
};

const STEP: f64 = 0.00075;
const SIGMA: f64 = 2.0;
const SEEDS: [u64; 12] = [17, 41, 83, 107, 131, 157, 193, 229, 263, 307, 349, 389];
const CASES: [(&str, f64, f64, f64); 4] = [
    ("baseline", 1.1, 1050.0, 0.0),
    ("bad_guess", 0.65, 1800.0, 0.0),
    ("short", 2.0, 850.0, 0.0),
    ("clock_shift", 1.1, 1050.0, 0.0002),
];

fn time(index: usize) -> f64 {
    STEP * index as f64
}

// Deterministic uniform draws from the high bits of an LCG for this
// synthetic worksheet only. The schedule stream is separate from noise.
fn draw(state: &mut u64) -> f64 {
    *state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
    (*state >> 32) as f64 / 4294967296.0
}

fn stratified(seed: u64) -> Vec<usize> {
    let mut rng = seed ^ 0xabcd;
    (0..10)
        .map(|i| 10 * i + (10.0 * draw(&mut rng)) as usize)
        .collect()
}

fn sample(t: f64, value: f64) -> TraceObservation {
    TraceObservation {
        time_s: t,
        value,
        sigma: SIGMA,
    }
}

fn fit(
    train: &[TraceObservation],
    queries: &[TraceObservation],
    forward_evals: &mut usize,
) -> Result<TraceFitResult, String> {
    let result = fit_blowdown_trace(&TraceFitConfig::default(), train, queries)?;
    *forward_evals += result.forward_evaluations;
    if !result.converged || result.rank_deficient || !result.jacobian_audit.stable {
        return Err(format!(
            "converged={} rank={} stable={} evals={}",
            result.converged,
            result.numerical_rank,
            result.jacobian_audit.stable,
            result.forward_evaluations
        ));
    }
    Ok(result)
}

// Matrix determinant lemma for a single extra reading. No observed
// values are provided for the candidate grid. Only its Jacobian matters.
fn next(train: &[TraceObservation], forward_evals: &mut usize) -> Result<(usize, f64), String> {
    let grid: Vec<_> = (0..100).map(|i| sample(time(i), 0.0)).collect();
    let model = fit(train, &grid, forward_evals)?;
    choose(
        train,
        model
            .holdout_bands
            .iter()
            .map(|band| band.prediction_sigma_1),
    )
}

fn choose(
    train: &[TraceObservation],
    errors: impl Iterator<Item = f64>,
) -> Result<(usize, f64), String> {
    let mut best = None;
    for (index, error) in errors.enumerate() {
        if train.iter().any(|o| o.time_s == time(index)) {
            continue;
        }
        let gain = (error / SIGMA).powi(2).ln_1p();
        if !gain.is_finite() {
            return Err("nonfinite log determinant gain".into());
        }
        if best.is_none_or(|(_, max)| gain > max) {
            best = Some((index, gain));
        }
    }
    best.ok_or_else(|| "no unused timestamp".into())
}

const ARMS: [&str; 4] = ["uniform100", "uniform10", "stratified10", "designed10"];

#[derive(Clone, Copy)]
struct Score {
    rmse: f64,
    covered: usize,
    area_error: f64,
    pressure_error: f64,
    fit_calls: usize,
    forward_evals: usize,
}

#[derive(Clone, Copy)]
struct Attempt {
    score: Option<Score>,
    fit_calls: usize,
    forward_evals: usize,
}

fn record(case: &str, seed: u64, truth: [f64; 4], offset: f64) -> Result<[Attempt; 4], String> {
    let grid: Vec<_> = (0..100).map(|i| time(i) + offset).collect();
    let values = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &grid)?;
    let mut rng = seed;
    let noisy: Vec<_> = values
        .iter()
        .map(|v| v + SIGMA * 3.0_f64.sqrt() * (2.0 * draw(&mut rng) - 1.0))
        .collect();
    // The common test set contains noiseless values at nominal half steps.
    let hidden: Vec<_> = (0..20).map(|i| time(5 * i) + STEP / 2.0).collect();
    let target = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &hidden)?;
    let holdout: Vec<_> = hidden
        .into_iter()
        .zip(target)
        .map(|(t, y)| sample(t, y))
        .collect();
    let mut attempts = [Attempt {
        score: None,
        fit_calls: 0,
        forward_evals: 0,
    }; 4];
    let schedules = [
        (0..100).collect(),
        (0..10).map(|i| 11 * i).collect(),
        stratified(seed),
        vec![0, 18, 42],
    ];
    for (index, indices) in schedules.into_iter().enumerate() {
        let arm = ARMS[index];
        let mut train: Vec<_> = indices
            .into_iter()
            .map(|i| sample(time(i), noisy[i]))
            .collect();
        let mut calls = 0usize;
        let mut forward_evals = 0usize;
        let mut gains = Vec::new();
        let outcome = (|| {
            while train.len() < 10 {
                calls += 1;
                let (i, gain) = next(&train, &mut forward_evals)?;
                train.push(sample(time(i), noisy[i]));
                gains.push(gain);
            }
            calls += 1;
            fit(&train, &holdout, &mut forward_evals)
        })();
        let times: Vec<_> = train.iter().map(|o| o.time_s).collect();
        assert!(
            times
                .iter()
                .all(|t| !holdout.iter().any(|o| o.time_s == *t))
        );
        assert!(
            times
                .iter()
                .enumerate()
                .all(|(i, t)| !times[..i].contains(t))
        );
        println!(
            "{case} {seed} {arm} fits={calls} evals={forward_evals} schedule_s={times:.6?} log_gains={gains:.4?}"
        );
        let score = match outcome {
            Err(err) => {
                println!("FAILED {case} {seed} {arm} {err}");
                None
            }
            Ok(model) => {
                assert_eq!(train.len(), if arm == "uniform100" { 100 } else { 10 });
                assert_eq!(model.numerical_rank, 2);
                assert!(model.forward_evaluations > 8 * 2);
                let count = model
                    .holdout_bands
                    .iter()
                    .filter(|band| {
                        let y = band.observed.unwrap();
                        band.band_2sigma[0] <= y && y <= band.band_2sigma[1]
                    })
                    .count();
                let rmse = model.holdout_rmse.unwrap();
                assert!(rmse.is_finite());
                println!(
                    "RESULT {case} {seed} {arm} {rmse:.6} {count} {:.6} {:.6} {} {}",
                    model.parameters[1].value - truth[1],
                    model.parameters[3].value - truth[3],
                    model.numerical_rank,
                    forward_evals
                );
                assert_eq!(model.holdout_bands.len(), 20);
                assert_eq!(calls, if arm == "designed10" { 8 } else { 1 });
                Some(Score {
                    rmse,
                    covered: count,
                    area_error: model.parameters[1].value - truth[1],
                    pressure_error: model.parameters[3].value - truth[3],
                    fit_calls: calls,
                    forward_evals,
                })
            }
        };
        attempts[index] = Attempt {
            score,
            fit_calls: calls,
            forward_evals,
        };
    }
    Ok(attempts)
}

#[test]
fn compare_pressure_schedules() {
    let mut paired = Vec::new();
    let mut failures = [0usize; 4];
    let mut total_fit_calls = [0usize; 4];
    let mut total_forward_evals = [0usize; 4];
    let mut clock_shift_covered = [0usize; 4];
    let mut clock_shift_targets = 0usize;
    let total_traces = SEEDS.len() * CASES.len();

    for (name, area, pressure, offset) in CASES {
        for seed in SEEDS {
            let row = record(name, seed, [100.0, area, 0.8, pressure], offset).unwrap();
            for (index, attempt) in row.iter().enumerate() {
                failures[index] += usize::from(attempt.score.is_none());
                total_fit_calls[index] += attempt.fit_calls;
                total_forward_evals[index] += attempt.forward_evals;
            }
            if row.iter().all(|a| a.score.is_some()) {
                let scores = row.map(|a| a.score.unwrap());
                if name == "clock_shift" {
                    clock_shift_targets += 20;
                    for (index, s) in scores.iter().enumerate() {
                        clock_shift_covered[index] += s.covered;
                    }
                }
                paired.push(scores);
            }
        }
    }
    // Never give a failed arm an easier set of test traces than its controls.
    let n = paired.len();
    assert!(
        n >= total_traces * 3 / 4,
        "too few complete comparisons: {n}/{total_traces}"
    );
    let mut mean_evals = [0.0_f64; 4];
    for (i, arm) in ARMS.into_iter().enumerate() {
        let mut errors: Vec<_> = paired.iter().map(|row| row[i].rmse).collect();
        errors.sort_by(f64::total_cmp);
        let median = (errors[(n - 1) / 2] + errors[n / 2]) / 2.0;
        let covered = paired.iter().map(|row| row[i].covered).sum::<usize>();
        let area = paired.iter().map(|row| row[i].area_error).sum::<f64>() / n as f64;
        let pressure = paired.iter().map(|row| row[i].pressure_error).sum::<f64>() / n as f64;
        let paired_evals: usize = paired.iter().map(|row| row[i].forward_evals).sum();
        let paired_fits: usize = paired.iter().map(|row| row[i].fit_calls).sum();
        mean_evals[i] = paired_evals as f64 / n as f64;
        println!(
            "SUMMARY {arm} attempted={total_traces} failed={} paired={n} median_pa={median:.6} worst_pa={:.6} covered={covered}/{} bias_mm2={area:.6} bias_pa={pressure:.6} total_fits={} total_evals={} paired_fits={paired_fits} paired_evals={paired_evals} mean_evals={:.2} clock_shift_cov={}/{}",
            failures[i],
            errors[n - 1],
            20 * n,
            total_fit_calls[i],
            total_forward_evals[i],
            mean_evals[i],
            clock_shift_covered[i],
            clock_shift_targets
        );
    }
    // Internal forward-evaluation accounting: sequential planning must cost strictly more than single fits.
    for fixed_arm in 0..3 {
        assert!(
            total_forward_evals[3] > total_forward_evals[fixed_arm],
            "expected designed10 total forward evaluations ({}) > {} ({})",
            total_forward_evals[3],
            ARMS[fixed_arm],
            total_forward_evals[fixed_arm]
        );
        assert!(
            mean_evals[3] > mean_evals[fixed_arm],
            "expected designed10 mean forward evaluations ({:.2}) > {} ({:.2})",
            mean_evals[3],
            ARMS[fixed_arm],
            mean_evals[fixed_arm]
        );
    }
}

#[test]
fn negative_control_free_area_and_cd_preserves_rank_deficiency() {
    let truth = [100.0, 1.1, 0.8, 1050.0];
    let grid: Vec<_> = (0..100).map(time).collect();
    let values = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &grid).unwrap();
    let mut rng = SEEDS[0];
    let noisy: Vec<_> = values
        .iter()
        .map(|v| v + SIGMA * 3.0_f64.sqrt() * (2.0 * draw(&mut rng) - 1.0))
        .collect();
    let cfg = TraceFitConfig {
        observable: TraceObservable::GaugePressurePa,
        initial_guess: [100.0, 1.0, 0.75, 930.0],
        free_mask: [false, true, true, true],
        max_iterations: 40,
        rank_tol: 1e-3,
    };

    for (label, indices) in [
        ("uniform10", (0..10).map(|i| 11 * i).collect::<Vec<_>>()),
        ("uniform100", (0..100).collect::<Vec<_>>()),
    ] {
        let train: Vec<_> = indices
            .into_iter()
            .map(|i| sample(time(i), noisy[i]))
            .collect();
        let fit = fit_blowdown_trace(&cfg, &train, &[]).unwrap();
        // A deliberately collinear Cd * A fit can stop via damping exhaustion at
        // the flat noise floor across libm implementations even after reaching
        // the minimum, so verify noise-floor accuracy and P0 recovery directly.
        assert!(
            fit.train_rmse < 2.0 * SIGMA,
            "{label} train_rmse={:.4} expected near SIGMA={SIGMA}",
            fit.train_rmse
        );
        assert!(
            (fit.parameters[3].value - truth[3]).abs() < 15.0,
            "{label} p0={:.4} expected ~{}",
            fit.parameters[3].value,
            truth[3]
        );
        assert_eq!(fit.free_count, 3);
        assert!(
            fit.rank_deficient,
            "{label} failed to detect Cd * A rank deficiency"
        );
        assert_eq!(fit.numerical_rank, 2);
        assert!(fit.parameters[1].uncertainty_withheld);
        assert!(fit.parameters[1].sigma_1.is_none());
        assert!(fit.parameters[2].uncertainty_withheld);
        assert!(fit.parameters[2].sigma_1.is_none());
        assert!(!fit.parameters[3].uncertainty_withheld);
        assert!(fit.parameters[3].sigma_1.is_some());
        assert!(fit.conductance_sigma_mm2.is_some());
        assert!(
            (fit.conductance_cd_a_mm2 - truth[1] * truth[2]).abs() < 0.05,
            "{label} conductance={} expected ~{}",
            fit.conductance_cd_a_mm2,
            truth[1] * truth[2]
        );
        let null_dir = fit
            .null_direction
            .as_ref()
            .expect("rank-deficient fit must expose null direction");
        assert_eq!(null_dir.len(), 3);
        // Flat manifold moves +ln(A) and -ln(Cd) together with negligible P0 component.
        assert!(
            (null_dir[0] + null_dir[1]).abs() < 1e-2,
            "{label} null_dir={null_dir:?}"
        );
        assert!(null_dir[2].abs() < 1e-2, "{label} null_dir={null_dir:?}");
        println!(
            "NEG_CONTROL {label} n={} free={} rank={} cd_a_mm2={:.6} cd_a_sigma={:.6} p0_pa={:.4} p0_sigma={:.4} evals={} null_dir={null_dir:.6?}",
            train.len(),
            fit.free_count,
            fit.numerical_rank,
            fit.conductance_cd_a_mm2,
            fit.conductance_sigma_mm2.unwrap(),
            fit.parameters[3].value,
            fit.parameters[3].sigma_1.unwrap(),
            fit.forward_evaluations
        );
    }
}

#[test]
fn display_unit_conversion_preserves_fitted_trace() {
    let truth = [100.0, 1.1, 0.8, 1050.0];
    let times: Vec<_> = (0..10).map(|i| time(11 * i)).collect();
    let values = evaluate_blowdown_trace(truth, TraceObservable::GaugePressurePa, &times).unwrap();
    let si_obs: Vec<_> = times
        .iter()
        .zip(values.iter())
        .map(|(&t, &y)| sample(t, y))
        .collect();
    // Convert to display units (ms, kPa) and back to SI (s, Pa).
    let round_trip_obs: Vec<_> = si_obs
        .iter()
        .map(|o| {
            let t_ms = o.time_s * 1000.0;
            let p_kpa = o.value / 1000.0;
            let s_kpa = o.sigma / 1000.0;
            TraceObservation {
                time_s: t_ms / 1000.0,
                value: p_kpa * 1000.0,
                sigma: s_kpa * 1000.0,
            }
        })
        .collect();
    let fit_si = fit_blowdown_trace(&TraceFitConfig::default(), &si_obs, &[]).unwrap();
    let fit_rt = fit_blowdown_trace(&TraceFitConfig::default(), &round_trip_obs, &[]).unwrap();
    assert!((fit_si.parameters[1].value - fit_rt.parameters[1].value).abs() < 1e-12);
    assert!((fit_si.parameters[3].value - fit_rt.parameters[3].value).abs() < 1e-10);
    assert_eq!(fit_si.forward_evaluations, fit_rt.forward_evaluations);
}

#[test]
fn grid_is_stratified_and_unidentified_pilots_are_rejected() {
    for seed in SEEDS {
        for (stratum, i) in stratified(seed).into_iter().enumerate() {
            assert_eq!(i / 10, stratum);
        }
    }
    let mut evals = 0;
    assert!(next(&[sample(0.0, 930.0); 3], &mut evals).is_err());
    assert!(evals > 0);
}

#[test]
fn selection_excludes_used_points_and_breaks_ties_by_earliest_time() {
    let used = [sample(time(1), 122.0)];
    let (index, gain) = choose(&used, [0.1, 10.0, SIGMA, SIGMA, 1.0].into_iter()).unwrap();
    assert_eq!(index, 2);
    assert!((gain - 2.0_f64.ln()).abs() < 1e-12);
    assert!(choose(&used, [f64::NAN].into_iter()).is_err());
    assert!(choose(&[sample(0.0, 4.0)], [1.0].into_iter()).is_err());
}
