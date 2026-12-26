//! Offline pressure observation budget lab (#140). Run with --nocapture.
//! All arms see the same seeded synthetic trace at matching timestamps.

use fart_core::fit::{
    TraceFitConfig, TraceFitResult, TraceObservable, TraceObservation, evaluate_blowdown_trace,
    fit_blowdown_trace,
};

const STEP: f64 = 0.00075;
const SIGMA: f64 = 2.0;
const SEEDS: [u64; 4] = [17, 41, 83, 107];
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

fn fit(train: &[TraceObservation], queries: &[TraceObservation]) -> Result<TraceFitResult, String> {
    let result = fit_blowdown_trace(&TraceFitConfig::default(), train, queries)?;
    if !result.converged || result.rank_deficient || !result.jacobian_audit.stable {
        return Err(format!(
            "converged={} rank={} stable={}",
            result.converged, result.numerical_rank, result.jacobian_audit.stable
        ));
    }
    Ok(result)
}

// Matrix determinant lemma for a single extra reading. No observed
// values are provided for the candidate grid. Only its Jacobian matters.
fn next(train: &[TraceObservation]) -> Result<(usize, f64), String> {
    let grid: Vec<_> = (0..100).map(|i| sample(time(i), 0.0)).collect();
    let model = fit(train, &grid)?;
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
}

fn record(
    case: &str,
    seed: u64,
    truth: [f64; 4],
    offset: f64,
) -> Result<[Option<Score>; 4], String> {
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
    let mut scores = [None; 4];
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
        let mut calls = 0;
        let mut gains = Vec::new();
        let outcome = (|| {
            while train.len() < 10 {
                calls += 1;
                let (i, gain) = next(&train)?;
                train.push(sample(time(i), noisy[i]));
                gains.push(gain);
            }
            calls += 1;
            fit(&train, &holdout)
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
        println!("{case} {seed} {arm} fits={calls} schedule_s={times:.6?} log_gains={gains:.4?}");
        match outcome {
            Err(err) => println!("FAILED {case} {seed} {arm} {err}"),
            Ok(model) => {
                assert_eq!(train.len(), if arm == "uniform100" { 100 } else { 10 });
                assert_eq!(model.numerical_rank, 2);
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
                    "RESULT {case} {seed} {arm} {rmse:.6} {count} {:.6} {:.6} {}",
                    model.parameters[1].value - truth[1],
                    model.parameters[3].value - truth[3],
                    model.numerical_rank
                );
                assert_eq!(model.holdout_bands.len(), 20);
                assert_eq!(calls, if arm == "designed10" { 8 } else { 1 });
                scores[index] = Some(Score {
                    rmse,
                    covered: count,
                    area_error: model.parameters[1].value - truth[1],
                    pressure_error: model.parameters[3].value - truth[3],
                });
            }
        }
    }
    Ok(scores)
}

#[test]
fn compare_pressure_schedules() {
    let mut paired = Vec::new();
    let mut failures = [0; 4];
    for (name, area, pressure, offset) in CASES {
        for seed in SEEDS {
            let row = record(name, seed, [100.0, area, 0.8, pressure], offset).unwrap();
            for (index, score) in row.iter().enumerate() {
                failures[index] += usize::from(score.is_none());
            }
            if row.iter().all(Option::is_some) {
                paired.push(row.map(Option::unwrap));
            }
        }
    }
    // Never give a failed arm an easier set of test traces than its controls.
    let n = paired.len();
    assert!(
        n >= SEEDS.len() * CASES.len() / 2,
        "too few complete comparisons"
    );
    for (i, arm) in ARMS.into_iter().enumerate() {
        let mut errors: Vec<_> = paired.iter().map(|row| row[i].rmse).collect();
        errors.sort_by(f64::total_cmp);
        let median = (errors[(n - 1) / 2] + errors[n / 2]) / 2.0;
        let covered = paired.iter().map(|row| row[i].covered).sum::<usize>();
        let area = paired.iter().map(|row| row[i].area_error).sum::<f64>() / n as f64;
        let pressure = paired.iter().map(|row| row[i].pressure_error).sum::<f64>() / n as f64;
        println!(
            "SUMMARY {arm} failed={} paired={n} median_pa={median:.6} worst_pa={:.6} covered={covered}/{} bias_mm2={area:.6} bias_pa={pressure:.6}",
            failures[i],
            errors[n - 1],
            20 * n
        );
    }
}

#[test]
fn grid_is_stratified_and_unidentified_pilots_are_rejected() {
    for seed in SEEDS {
        for (stratum, i) in stratified(seed).into_iter().enumerate() {
            assert_eq!(i / 10, stratum);
        }
    }
    assert!(next(&[sample(0.0, 930.0); 3]).is_err());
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
