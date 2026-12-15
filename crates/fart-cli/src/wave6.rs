//! Native CLI adapters for Wave 6:
//! `fart broadcast`, `fart chill`, `fart freestyle`, `fart ensemble`,
//! and `fart translate`.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use fart_services::ensemble::{
    EnsembleClass, ProbabilitySemantics, run_ensemble, run_freestyle, run_translation_report_json,
};
use fart_services::worlds::{Seed256, run_broadcast, run_chill_stream};

use crate::{diagnostic, help, output};

fn parse_seed(raw: &str) -> Result<Seed256, &'static str> {
    if raw.len() == 64 {
        Seed256::from_hex(raw)
    } else if let Ok(n) = raw.parse::<u64>() {
        Ok(Seed256::from_u64(n))
    } else {
        Err("seed must be 64-hex or u64 integer")
    }
}

pub(super) fn run_broadcast_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut seed = Seed256::from_u64(1001);
    let mut enactment = 0u64;
    let mut locale = "en".to_owned();
    let mut out_path: Option<&OsStr> = None;
    let mut force = false;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::BROADCAST.as_bytes(), stdout, stderr);
        } else if a == "--seed" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match parse_seed(raw) {
                Ok(s) => seed = s,
                Err(e) => return diagnostic(stderr, &format!("invalid --seed: {e}\n")),
            }
        } else if a == "--enactment" {
            i += 1;
            let Some(v) = args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<u64>().ok())
            else {
                return diagnostic(stderr, "invalid --enactment; expected u64\n");
            };
            enactment = v;
        } else if a == "--locale" {
            i += 1;
            locale = args
                .get(i)
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_owned();
        } else if a == "--output" {
            i += 1;
            let Some(p) = args
                .get(i)
                .map(OsString::as_os_str)
                .filter(|p| crate::is_valid_output_path(p))
            else {
                return diagnostic(stderr, "--output requires a valid file path\n");
            };
            out_path = Some(p);
        } else if a == "--force" {
            force = true;
        } else if a == "--format" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some("json") => as_json = true,
                Some("text") => as_json = false,
                _ => return diagnostic(stderr, "invalid --format; use text or json\n"),
            }
        } else if a == "--format=json" {
            as_json = true;
        } else if a == "--format=text" {
            as_json = false;
        } else {
            return diagnostic(
                stderr,
                "usage: fart broadcast [--seed <hex|u64>] [--enactment n] [--locale en|fr|ar|ja|ko|pseudo-expand|pseudo-bidi] [--output ep.fartshow] [--force] [--format text|json]\n",
            );
        }
        i += 1;
    }
    let ep = match run_broadcast(seed, enactment, &locale) {
        Ok(e) => e,
        Err(e) => return diagnostic(stderr, &format!("broadcast failed: {e}\n")),
    };
    if let Some(p) = out_path
        && let Err(e) = ep.write_fartshow(Path::new(p), force)
    {
        return diagnostic(stderr, &format!("fartshow write failed: {e}\n"));
    }
    let body = if as_json {
        format!("{}\n", ep.to_json())
    } else {
        ep.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}

pub(super) fn run_chill_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut seed = Seed256::from_u64(4004);
    let mut count = 3usize;
    let mut locale = "en".to_owned();
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::CHILL.as_bytes(), stdout, stderr);
        } else if a == "--seed" {
            i += 1;
            match parse_seed(args.get(i).and_then(|v| v.to_str()).unwrap_or("")) {
                Ok(s) => seed = s,
                Err(e) => return diagnostic(stderr, &format!("invalid --seed: {e}\n")),
            }
        } else if a == "--count" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(n) if (1..=32).contains(&n) => count = n,
                _ => return diagnostic(stderr, "invalid --count; use 1..32\n"),
            }
        } else if a == "--locale" {
            i += 1;
            locale = args
                .get(i)
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_owned();
        } else if a == "--format" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some("json") => as_json = true,
                Some("text") => as_json = false,
                _ => return diagnostic(stderr, "invalid --format; use text or json\n"),
            }
        } else if a == "--format=json" {
            as_json = true;
        } else if a == "--format=text" {
            as_json = false;
        } else {
            return diagnostic(
                stderr,
                "usage: fart chill [--seed <hex|u64>] [--count 1..32] [--locale code] [--format text|json]\n",
            );
        }
        i += 1;
    }
    let stream = match run_chill_stream(seed, count, &locale) {
        Ok(s) => s,
        Err(e) => return diagnostic(stderr, &format!("chill failed: {e}\n")),
    };
    let body = if as_json {
        format!("{}\n", stream.to_json())
    } else {
        stream.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}

pub(super) fn run_freestyle_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut mode = "overpressure".to_owned();
    let mut steps = 4usize;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::FREESTYLE.as_bytes(), stdout, stderr);
        } else if a == "--sweep" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some(v @ ("overpressure" | "area" | "cd")) => mode = v.to_owned(),
                _ => return diagnostic(stderr, "invalid --sweep; use overpressure, area, or cd\n"),
            }
        } else if a == "--challenge" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some(v @ ("everyday" | "wind-tunnel")) => mode = v.to_owned(),
                _ => {
                    return diagnostic(
                        stderr,
                        "invalid --challenge; use everyday or wind-tunnel\n",
                    );
                }
            }
        } else if a == "--steps" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(n) if (2..=16).contains(&n) => steps = n,
                _ => return diagnostic(stderr, "invalid --steps; use 2..16\n"),
            }
        } else if a == "--format" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some("json") => as_json = true,
                Some("text") => as_json = false,
                _ => return diagnostic(stderr, "invalid --format; use text or json\n"),
            }
        } else if a == "--format=json" {
            as_json = true;
        } else if a == "--format=text" {
            as_json = false;
        } else {
            return diagnostic(
                stderr,
                "usage: fart freestyle [--sweep overpressure|area|cd | --challenge everyday|wind-tunnel] [--steps n] [--format text|json]\n",
            );
        }
        i += 1;
    }
    let rep = match run_freestyle(&mode, steps) {
        Ok(r) => r,
        Err(e) => return diagnostic(stderr, &format!("freestyle failed: {e}\n")),
    };
    let body = if as_json {
        format!("{}\n", rep.to_json())
    } else {
        rep.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}

pub(super) fn run_ensemble_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::ENSEMBLE.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    if !matches!(op, "plan" | "run" | "inspect") {
        return diagnostic(
            stderr,
            "usage: fart ensemble <plan|run|inspect> [--class <7 classes>] [--members 2..32] [--seed <hex|u64>] [--disjoint] [--format text|json]\n",
        );
    }
    let mut class = EnsembleClass::Parameter;
    let mut members = 4usize;
    let mut seed = Seed256::from_u64(9001);
    let mut disjoint = false;
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::ENSEMBLE.as_bytes(), stdout, stderr);
        } else if a == "--class" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match EnsembleClass::parse(raw) {
                Some(c) => class = c,
                None => {
                    return diagnostic(
                        stderr,
                        "invalid --class; use initial-condition, parameter, stochastic-closure, numerical, structural, learned, or multi-model\n",
                    );
                }
            }
        } else if a == "--members" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(n) if (2..=32).contains(&n) => members = n,
                _ => return diagnostic(stderr, "invalid --members; use 2..32\n"),
            }
        } else if a == "--seed" {
            i += 1;
            match parse_seed(args.get(i).and_then(|v| v.to_str()).unwrap_or("")) {
                Ok(s) => seed = s,
                Err(e) => return diagnostic(stderr, &format!("invalid --seed: {e}\n")),
            }
        } else if a == "--disjoint" {
            disjoint = true;
        } else if a == "--format" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some("json") => as_json = true,
                Some("text") => as_json = false,
                _ => return diagnostic(stderr, "invalid --format; use text or json\n"),
            }
        } else if a == "--format=json" {
            as_json = true;
        } else if a == "--format=text" {
            as_json = false;
        } else {
            return diagnostic(stderr, "unexpected argument for fart ensemble\n");
        }
        i += 1;
    }
    if op == "plan" {
        let body = if as_json {
            format!(
                "{{\"schema\":\"fart.ensemble-plan/v1\",\"operation\":\"plan\",\"class\":\"{}\",\"members\":{},\"seed\":\"{}\",\"disjoint_envelopes\":{},\"executed\":false}}\n",
                class.as_str(),
                members,
                seed.to_hex(),
                disjoint
            )
        } else {
            format!(
                "F.A.R.T. Lab Ensemble Plan ({}, {} members)\n  Seed: {}\n  Disjoint envelopes: {}\n  Status: planned (dry-run; use `fart ensemble run` to execute)\n",
                class.as_str(),
                members,
                &seed.to_hex()[..16],
                disjoint
            )
        };
        return output(body.as_bytes(), stdout, stderr);
    }
    let rep = run_ensemble(
        class,
        members,
        seed,
        ProbabilitySemantics::undeclared(),
        disjoint,
    );
    let body = if op == "inspect" {
        if as_json {
            format!(
                "{{\"schema\":\"fart.ensemble-inspect/v1\",\"operation\":\"inspect\",\"class\":\"{}\",\"members\":{},\"shared_observables\":{},\"forecast_desk_status\":\"{}\",\"elapsed_spread_s\":{},\"disagreement_s\":{}}}\n",
                class.as_str(),
                rep.members.len(),
                rep.shared_observables.len(),
                rep.forecast_desk_status,
                rep.elapsed_spread_s
                    .map(|s| format!("[{},{},{}]", s[0], s[1], s[2]))
                    .unwrap_or_else(|| "null".to_owned()),
                rep.disagreement_s
                    .map(|d| d.to_string())
                    .unwrap_or_else(|| "null".to_owned())
            )
        } else {
            let spread = rep
                .elapsed_spread_s
                .map(|s| format!("[{:.6}, {:.6}, {:.6}] s", s[0], s[1], s[2]))
                .unwrap_or_else(|| "none (disjoint observables)".to_owned());
            format!(
                "F.A.R.T. Lab Forecast Desk Inspect ({}, {} members)\n  Forecast desk: {}\n  Shared observables: {}\n  Elapsed spread: {}\n",
                class.as_str(),
                rep.members.len(),
                rep.forecast_desk_status,
                rep.shared_observables.len(),
                spread
            )
        }
    } else if as_json {
        format!("{}\n", rep.to_json())
    } else {
        rep.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}

pub(super) fn run_translate_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut mode = "council".to_owned();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::TRANSLATE.as_bytes(), stdout, stderr);
        } else if a == "--mode" {
            i += 1;
            mode = args
                .get(i)
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_owned();
        } else {
            return diagnostic(
                stderr,
                "usage: fart translate [--mode strict|pareto|council]\n",
            );
        }
        i += 1;
    }
    match run_translation_report_json(&mode) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("translate failed: {e}\n")),
    }
}
