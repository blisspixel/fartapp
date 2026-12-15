//! Invert one coordinate of the rigid isothermal air bench.
//! The integrated clock is independent of the forward time stepper.
use serde_json::{Value, json};

const NAMES: [&str; 5] = ["volume_ml", "area_mm2", "cd", "overpressure_pa", "t99_s"];
const BOUNDS: [(f64, f64); 4] = [(50., 200.), (0.5, 2.), (0.6, 0.9), (350., 4200.)];
const UNITS: [&[(&str, f64)]; 5] = [
    &[("mL", 1.), ("L", 1000.), ("m3", 1e6)],
    &[("mm2", 1.), ("cm2", 100.), ("m2", 1e6)],
    &[("", 1.)],
    &[("kPa", 1000.), ("Pa", 1.)],
    &[("ms", 0.001), ("s", 1.)],
];

fn quantity(text: &str, i: usize) -> Result<f64, String> {
    if text.len() <= 64 {
        for &(suffix, scale) in UNITS[i] {
            if let Some(Ok(value)) = text.strip_suffix(suffix).map(str::parse::<f64>) {
                let x = value * scale;
                if x.is_finite() && x > 0. {
                    if let Some(&(lo, hi)) = BOUNDS.get(i)
                        && !(lo..=hi).contains(&x)
                    {
                        if i == 3 && x >= 90_000.0 {
                            return Err(format!(
                                "{} outside {lo}..{hi} (overpressure_pa is gauge pressure above 101325 Pa, not absolute pressure)",
                                NAMES[i]
                            ));
                        }
                        return Err(format!("{} outside {lo}..{hi}", NAMES[i]));
                    }
                    return Ok(x);
                }
            }
        }
    }
    Err(format!(
        "invalid positive quantity or unit for {}",
        NAMES[i]
    ))
}

fn clock([volume, area, cd, pressure, _]: [f64; 5]) -> f64 {
    let h = |p: f64| {
        let y = ((p / 101325.).ln_1p() * (2. / 7.)).exp_m1().sqrt();
        y + 2. * y.powi(3) / 3. + y.powi(5) / 5.
    };
    // mL and mm² both carry a 1e-6 factor in SI.
    volume / (area * cd) * (7_f64 / (287.05 * 293.15)).sqrt() * (h(pressure) - h(0.01 * pressure))
}

fn invert_coordinate(x: [f64; 5], index: usize, target_t: f64) -> f64 {
    let (mut lo, mut hi) = BOUNDS[index];
    let time = |value| {
        let mut trial = x;
        trial[index] = value;
        clock(trial)
    };
    let (a, b) = (time(lo), time(hi));
    if (a < b && target_t <= a) || (a > b && target_t >= a) {
        return lo;
    }
    if (a < b && target_t >= b) || (a > b && target_t <= b) {
        return hi;
    }
    for _ in 0..60 {
        let mid = lo.midpoint(hi);
        if (time(mid) < target_t) == (a < b) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo.midpoint(hi)
}

/// Require one unknown. Return an auditable answer only after forward verification.
pub fn solve(args: &[&str]) -> Result<String, String> {
    solve_with_uncertainty(args, None)
}

/// Invert one bench coordinate with an optional timing uncertainty band
/// (e.g. `"0.5ms"` or `"0.001s"`) to compute exact feasible parameter intervals.
pub fn solve_with_uncertainty(
    args: &[&str],
    uncertainty_text: Option<&str>,
) -> Result<String, String> {
    if args.len() != 5 || args.iter().filter(|s| **s == "auto").count() != 1 {
        return Err("choose exactly one auto in V A Cd gauge t99; timing alone cannot identify multiple unknowns".into());
    }
    let dt_opt = match uncertainty_text {
        Some(text) => Some(quantity(text, 4)?),
        None => None,
    };
    let mut x = [0.; 5];
    let mut index = 0;
    for (i, text) in args.iter().enumerate() {
        if *text == "auto" {
            index = i;
        } else {
            x[i] = quantity(text, i)?;
        }
    }
    if index == 4 {
        x[4] = clock(x);
    } else {
        let (lo, hi) = BOUNDS[index];
        let time = |value| {
            let mut trial = x;
            trial[index] = value;
            clock(trial)
        };
        let (a, b) = (time(lo), time(hi));
        let (min, max) = (a.min(b), a.max(b));
        // Allow 1 ps of endpoint roundoff from replaying forward samples.
        if x[4] < min - 1e-12 || x[4] > max + 1e-12 {
            return Err(format!(
                "unreachable t99 for {}: permitted {min}..{max} s",
                NAMES[index]
            ));
        }
        x[index] = invert_coordinate(x, index, x[4]);
    }
    let [v, a, c, p, target] = x;
    let run = crate::bench::capture([v, a, c, p])?;
    let report: Value = serde_json::from_str(&run.report).map_err(|e| e.to_string())?;
    let forward = report["t99_s"].as_f64().ok_or("missing forward time")?;
    let residual = forward - target;
    if !residual.is_finite() || residual.abs() > 1e-8 {
        return Err("forward check failed".into());
    }
    let mut out = json!({"schema":"fart.bench.solve/v1","inputs":args,"solved":NAMES[index],"value":x[index],
        "volume_ml":v,"area_mm2":a,"cd":c,"overpressure_pa":p,"t99_s":target,
        "model":"simulated rigid isothermal air, fixed opening, 293.15 K, 101325 Pa ambient",
        "forward_s":forward,"residual_s":residual,"tolerance_s":1e-8,
        "record_sha256":report["record_sha256"],"replay":format!("fart bench {v} {a} {c} {p}")});
    if let Some(dt) = dt_opt {
        let t_lo = (target - dt).max(1e-12);
        let t_hi = target + dt;
        if index == 4 {
            out["uncertainty_band"] = json!({
                "t99_uncertainty_s": dt,
                "min_value": t_lo,
                "max_value": t_hi,
                "clipped_low": target - dt < 1e-12,
                "clipped_high": false
            });
        } else {
            let (lo, hi) = BOUNDS[index];
            let time = |value| {
                let mut trial = x;
                trial[index] = value;
                clock(trial)
            };
            let (ta, tb) = (time(lo), time(hi));
            let v1 = invert_coordinate(x, index, t_lo);
            let v2 = invert_coordinate(x, index, t_hi);
            let (clipped_low, clipped_high) = if ta < tb {
                (t_lo < ta, t_hi > tb)
            } else {
                (t_hi > ta, t_lo < tb)
            };
            out["uncertainty_band"] = json!({
                "t99_uncertainty_s": dt,
                "min_value": v1.min(v2),
                "max_value": v1.max(v2),
                "clipped_low": clipped_low,
                "clipped_high": clipped_high
            });
        }
    }
    Ok(out.to_string())
}
