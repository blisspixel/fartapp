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

/// Require one unknown. Return an auditable answer only after forward verification.
pub fn solve(args: &[&str]) -> Result<String, String> {
    if args.len() != 5 || args.iter().filter(|s| **s == "auto").count() != 1 {
        return Err("choose exactly one auto in V A Cd gauge t99; timing alone cannot identify multiple unknowns".into());
    }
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
        let (mut lo, mut hi) = BOUNDS[index];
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
        // All four coordinates are strictly monotone on this subsonic domain.
        for _ in 0..60 {
            let mid = lo.midpoint(hi);
            if (time(mid) < x[4]) == (a < b) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        x[index] = lo.midpoint(hi);
    }
    let [v, a, c, p, target] = x;
    let run = crate::bench::capture([v, a, c, p])?;
    let report: Value = serde_json::from_str(&run.report).map_err(|e| e.to_string())?;
    let forward = report["t99_s"].as_f64().ok_or("missing forward time")?;
    let residual = forward - target;
    if !residual.is_finite() || residual.abs() > 1e-8 {
        return Err("forward check failed".into());
    }
    Ok(
        json!({"schema":"fart.bench.solve/v1","inputs":args,"solved":NAMES[index],"value":x[index],
        "volume_ml":v,"area_mm2":a,"cd":c,"overpressure_pa":p,"t99_s":target,
        "model":"simulated rigid isothermal air, fixed opening, 293.15 K, 101325 Pa ambient",
        "forward_s":forward,"residual_s":residual,"tolerance_s":1e-8,
        "record_sha256":report["record_sha256"],"replay":format!("fart bench {v} {a} {c} {p}")})
        .to_string(),
    )
}
