//! Native CLI subcommands for `walk`, `reference`, `ask`, `model`, and `capability`.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};

use fart_services::ask::compile_dry_run;
use fart_services::capability::{
    LawContextRef, inspect_capabilities, inspect_model_json, model_registry_json,
};
use fart_services::credibility::{
    credibility_table_csv, credibility_table_json, credibility_table_text,
};
use fart_services::ensemble::compare_models_json;
use fart_services::walk::{
    AccuracyOptions, inspect_reference_pfft_json, refine_walk, simulate_walk,
};
use fart_services::{InputFailure, MAX_INPUT_BYTES};

use crate::{diagnostic, help, output, read_bounded_bytes};

pub(super) fn run_walk(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::WALK.as_bytes(), stdout, stderr);
    }
    let op = match args[0].to_str() {
        Some("simulate") => "simulate",
        Some("refine") => "refine",
        _ => {
            return diagnostic(
                stderr,
                "usage: fart walk <simulate|refine> <case.json|-> [options]\n",
            );
        }
    };
    let is_refine = op == "refine";
    let mut source: Option<&OsStr> = None;
    let mut format = "text";
    let mut rel_tol = 1e-8_f64;
    let mut abs_tol = 0.0_f64;
    let mut max_evals = 100_000usize;
    let mut i = 1;
    while i < args.len() {
        let arg = args[i].to_str().unwrap_or("");
        if arg == "-h" || arg == "--help" {
            return output(help::WALK.as_bytes(), stdout, stderr);
        } else if arg == "--format" {
            i += 1;
            format = match args.get(i).and_then(|v| v.to_str()) {
                Some(f @ ("text" | "json" | "jsonl" | "csv")) => f,
                _ => {
                    return diagnostic(stderr, "invalid --format; use text, json, jsonl, or csv\n");
                }
            };
        } else if let Some(v) = arg.strip_prefix("--format=") {
            format = match v {
                "text" | "json" | "jsonl" | "csv" => v,
                _ => {
                    return diagnostic(stderr, "invalid --format; use text, json, jsonl, or csv\n");
                }
            };
        } else if arg == "--relative-tolerance" {
            if !is_refine {
                return diagnostic(
                    stderr,
                    "--relative-tolerance is only valid for walk refine\n",
                );
            }
            i += 1;
            rel_tol = match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|s| s.parse().ok())
            {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --relative-tolerance\n"),
            };
        } else if let Some(v) = arg.strip_prefix("--relative-tolerance=") {
            if !is_refine {
                return diagnostic(
                    stderr,
                    "--relative-tolerance is only valid for walk refine\n",
                );
            }
            rel_tol = match v.parse().ok() {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --relative-tolerance\n"),
            };
        } else if arg == "--absolute-time-tolerance" {
            if !is_refine {
                return diagnostic(
                    stderr,
                    "--absolute-time-tolerance is only valid for walk refine\n",
                );
            }
            i += 1;
            abs_tol = match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|s| s.parse().ok())
            {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --absolute-time-tolerance\n"),
            };
        } else if let Some(v) = arg.strip_prefix("--absolute-time-tolerance=") {
            if !is_refine {
                return diagnostic(
                    stderr,
                    "--absolute-time-tolerance is only valid for walk refine\n",
                );
            }
            abs_tol = match v.parse().ok() {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --absolute-time-tolerance\n"),
            };
        } else if arg == "--max-evaluations" {
            if !is_refine {
                return diagnostic(stderr, "--max-evaluations is only valid for walk refine\n");
            }
            i += 1;
            max_evals = match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|s| s.parse().ok())
            {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --max-evaluations\n"),
            };
        } else if let Some(v) = arg.strip_prefix("--max-evaluations=") {
            if !is_refine {
                return diagnostic(stderr, "--max-evaluations is only valid for walk refine\n");
            }
            max_evals = match v.parse().ok() {
                Some(v) => v,
                None => return diagnostic(stderr, "invalid --max-evaluations\n"),
            };
        } else if arg.starts_with('-') && arg != "-" {
            return diagnostic(stderr, "unknown walk option\n");
        } else if source.is_none() {
            source = Some(args[i].as_os_str());
        } else {
            return diagnostic(stderr, "unexpected extra walk argument\n");
        }
        i += 1;
    }
    let Some(src) = source else {
        return diagnostic(stderr, "missing walk case path; use a JSON file or -\n");
    };
    let bytes = match read_bounded_bytes(src, stdin, MAX_INPUT_BYTES) {
        Ok(b) => b,
        Err(InputFailure::NotFound) => return diagnostic(stderr, "walk input not found\n"),
        Err(InputFailure::TooLarge) => return diagnostic(stderr, "walk input too large\n"),
        Err(InputFailure::PermissionDenied | InputFailure::Unavailable) => {
            return diagnostic(stderr, "walk input read failed\n");
        }
    };
    let report = if op == "simulate" {
        simulate_walk(&bytes)
    } else {
        let Ok(opts) = AccuracyOptions::new(rel_tol, abs_tol, max_evals) else {
            return diagnostic(stderr, "invalid accuracy options for walk refine\n");
        };
        refine_walk(&bytes, opts)
    };
    let ok = report.is_predicted();
    let rendered = match format {
        "json" => report.to_json() + "\n",
        "jsonl" => report.to_jsonl(),
        "csv" => report.to_csv(),
        _ => report.to_text(),
    };
    if !ok && format == "text" {
        return diagnostic(stderr, &rendered);
    }
    if output(rendered.as_bytes(), stdout, stderr) == 0 && ok {
        0
    } else {
        1
    }
}

pub(super) fn run_reference(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::REFERENCE.as_bytes(), stdout, stderr);
    }
    if args[0] != "inspect" {
        return diagnostic(
            stderr,
            "usage: fart reference inspect [--format text|json]\n",
        );
    }
    let mut json_mode = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("-h" | "--help") => return output(help::REFERENCE.as_bytes(), stdout, stderr),
            Some("--format=json") => json_mode = true,
            Some("--format=text") => json_mode = false,
            Some("--format") => {
                i += 1;
                match args.get(i).and_then(|v| v.to_str()) {
                    Some("json") => json_mode = true,
                    Some("text") => json_mode = false,
                    _ => {
                        return diagnostic(
                            stderr,
                            "usage: fart reference inspect [--format text|json]\n",
                        );
                    }
                }
            }
            _ => {
                return diagnostic(
                    stderr,
                    "usage: fart reference inspect [--format text|json]\n",
                );
            }
        }
        i += 1;
    }
    let Ok(val) = inspect_reference_pfft_json() else {
        return diagnostic(stderr, "reference inspect failed\n");
    };
    let text = if json_mode {
        format!("{val}\n")
    } else {
        format!(
            "Reference Pfft ({})\nNon-normative: true\nElapsed: {} s\nMass out: {} kg\n",
            val["profile_id"].as_str().unwrap_or("ref:rp1:v1"),
            val["definition_account"]["elapsed_s"],
            val["definition_account"]["mass_out_kg"]
        )
    };
    output(text.as_bytes(), stdout, stderr)
}

pub(super) fn run_ask(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::ASK.as_bytes(), stdout, stderr);
    }
    let mut dry_run = false;
    let mut parts = Vec::new();
    for arg in args {
        match arg.to_str() {
            Some("-h" | "--help") => return output(help::ASK.as_bytes(), stdout, stderr),
            Some("--dry-run") => dry_run = true,
            Some(s) => parts.push(s),
            None => return diagnostic(stderr, "ask prompt must be valid UTF-8\n"),
        }
    }
    if !dry_run {
        return diagnostic(
            stderr,
            "fart ask requires --dry-run (no implicit execution)\n",
        );
    }
    let prose = parts.join(" ");
    match compile_dry_run(&prose) {
        Ok(receipt) => output(
            format!("{}\n", receipt.report_json).as_bytes(),
            stdout,
            stderr,
        ),
        Err(reason) => diagnostic(stderr, &format!("ask failed: {reason}\n")),
    }
}

pub(super) fn run_model(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::MODEL.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") if args.len() == 1 => output(
            format!("{}\n", model_registry_json()).as_bytes(),
            stdout,
            stderr,
        ),
        Some("inspect") if args.len() == 2 => match args[1].to_str().and_then(inspect_model_json) {
            Some(val) => output(format!("{val}\n").as_bytes(), stdout, stderr),
            None => diagnostic(stderr, "model not found\n"),
        },
        Some("compare") if args.len() == 3 => {
            let a = args[1].to_str().unwrap_or("");
            let b = args[2].to_str().unwrap_or("");
            match compare_models_json(a, b) {
                Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("model compare failed: {e}\n")),
            }
        }
        Some("credibility") => {
            let mut model_id: Option<&str> = None;
            let mut fmt = "json";
            let mut i = 1usize;
            while i < args.len() {
                match args[i].to_str() {
                    Some("--model") => {
                        i += 1;
                        let Some(id) = args.get(i).and_then(|v| v.to_str()) else {
                            return diagnostic(
                                stderr,
                                "model credibility: --model requires an ID\n",
                            );
                        };
                        model_id = Some(id);
                    }
                    Some("--format") => {
                        i += 1;
                        fmt = match args.get(i).and_then(|v| v.to_str()) {
                            Some(f @ ("json" | "csv" | "text")) => f,
                            _ => {
                                return diagnostic(
                                    stderr,
                                    "model credibility: --format requires json|csv|text\n",
                                );
                            }
                        };
                    }
                    _ => {
                        return diagnostic(
                            stderr,
                            "usage: fart model credibility [--model <id>] [--format json|csv|text]\n",
                        );
                    }
                }
                i += 1;
            }
            let rendered = match fmt {
                "csv" => credibility_table_csv(model_id),
                "text" => credibility_table_text(model_id),
                _ => credibility_table_json(model_id).map(|v| format!("{v}\n")),
            };
            match rendered {
                Ok(s) => output(s.as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("model credibility failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart model <list|inspect <model-id>|compare <model-a> <model-b>|credibility [--model <id>] [--format json|csv|text]>\n",
        ),
    }
}

pub(super) fn run_capability(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::CAPABILITY.as_bytes(), stdout, stderr);
    }
    if args.len() != 2 || args[0] != "inspect" {
        return diagnostic(stderr, "usage: fart capability inspect <id@version>\n");
    }
    let raw = args[1].to_str().unwrap_or("");
    let Some((id, ver)) = raw.split_once('@') else {
        return diagnostic(
            stderr,
            "law context reference must have form <id@version>\n",
        );
    };
    let Ok(law_ref) = LawContextRef::new(id, ver) else {
        return diagnostic(stderr, "invalid law context token\n");
    };
    let report = inspect_capabilities(&law_ref);
    output(format!("{report}\n").as_bytes(), stdout, stderr)
}
