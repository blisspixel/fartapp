//! Wave 8 CLI dispatch: Wolfram-style scientific calculator (`fart calc`),
//! persistent cancellable JSON-lines local worker (`fart worker`), and full
//! Stage-2 Go-to-Rust CLI compatibility (`law`, `scenario`, `evidence`,
//! `assurance`, `quickplay`, `completion`).

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

use fart_gdext::{EnclosureMode, NativeEnclosureBridge};
use fart_services::calc::{
    MAX_FIT_CSV_BYTES, calc_convert_json, calc_feasible_interval_json, calc_fit_csv_json,
    calc_mach_area_json, calc_propagate_json, calc_units_json,
};
use fart_services::go_compat::{
    MAX_EVIDENCE_ARTIFACT_BYTES, MAX_EVIDENCE_REQUEST_BYTES, MAX_SCENARIO_INPUT_BYTES,
    assurance_inspect, assurance_list, evidence_capture, evidence_decode, law_inspect, law_list,
    run_quickplay, validate_scenario_probe,
};
use fart_services::lab10::generate_config_asset;
use fart_services::worker::{MAX_WORKER_LINE_BYTES, WorkerSession};

use crate::{diagnostic, has_help_flag, help, output};

fn read_bounded_bytes(path: &OsStr, stdin: &mut dyn Read, limit: usize) -> Result<Vec<u8>, String> {
    if path == "-" {
        let mut buf = Vec::new();
        stdin
            .take((limit as u64) + 1)
            .read_to_end(&mut buf)
            .map_err(|e| format!("cannot read stdin: {e}"))?;
        if buf.len() > limit {
            return Err(format!("input exceeds {limit} byte limit"));
        }
        return Ok(buf);
    }
    let file =
        crate::open_regular_nonblock(path).map_err(|e| format!("cannot open regular file: {e}"))?;
    let mut buf = Vec::new();
    file.take((limit as u64) + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read file: {e}"))?;
    if buf.len() > limit {
        return Err(format!("input exceeds {limit} byte limit"));
    }
    Ok(buf)
}

fn next_flag_val<'a>(args: &'a [OsString], i: &mut usize, flag: &str) -> Result<&'a str, String> {
    *i += 1;
    let Some(raw) = args.get(*i).and_then(|s| s.to_str()) else {
        return Err(format!("{flag} requires a value"));
    };
    Ok(raw)
}

fn parse_f64_arg(raw: &str, name: &str) -> Result<f64, String> {
    let v: f64 = raw
        .parse()
        .map_err(|_| format!("invalid {name} '{raw}': expected finite number"))?;
    if !v.is_finite() {
        return Err(format!("{name} must be finite"));
    }
    Ok(v)
}

/// Dispatch `fart calc <units|convert|propagate|roots|interval|fit> ...`.
pub(super) fn run_calc_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("units") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart calc units\n");
            }
            let body = format!("{}\n", calc_units_json());
            output(body.as_bytes(), stdout, stderr)
        }
        Some("convert") => run_calc_convert(&args[1..], stdout, stderr),
        Some("propagate") => run_calc_propagate(&args[1..], stdin, stdout, stderr),
        Some("roots") => run_calc_roots(&args[1..], stdout, stderr),
        Some("interval") => run_calc_interval(&args[1..], stdout, stderr),
        Some("fit") => run_calc_fit(&args[1..], stdin, stdout, stderr),
        _ => diagnostic(
            stderr,
            "usage: fart calc <units|convert|propagate|roots|interval|fit> ...\n",
        ),
    }
}

fn run_calc_convert(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() < 3 {
        return diagnostic(
            stderr,
            "usage: fart calc convert <VALUE> <FROM_UNIT> <TO_UNIT> [--sigma S] [--ambient-pa P] [--ambient-sigma S]\n",
        );
    }
    let val_raw = args[0].to_str().unwrap_or("");
    let from = args[1].to_str().unwrap_or("");
    let to = args[2].to_str().unwrap_or("");
    let mut sigma = None;
    let mut ambient_pa = None;
    let mut ambient_sigma = None;
    let mut i = 3;
    while i < args.len() {
        match args[i].to_str() {
            Some("--sigma") => match next_flag_val(args, &mut i, "--sigma")
                .and_then(|s| parse_f64_arg(s, "--sigma"))
            {
                Ok(v) => sigma = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
            },
            Some("--ambient-pa") => match next_flag_val(args, &mut i, "--ambient-pa")
                .and_then(|s| parse_f64_arg(s, "--ambient-pa"))
            {
                Ok(v) => ambient_pa = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
            },
            Some("--ambient-sigma") => match next_flag_val(args, &mut i, "--ambient-sigma")
                .and_then(|s| parse_f64_arg(s, "--ambient-sigma"))
            {
                Ok(v) => ambient_sigma = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
            },
            _ => return diagnostic(stderr, "calc convert: unexpected option\n"),
        }
        i += 1;
    }
    match calc_convert_json(val_raw, sigma, from, to, ambient_pa, ambient_sigma) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("calc convert failed: {e}\n")),
    }
}

fn run_calc_propagate(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() > 1 {
        return diagnostic(stderr, "usage: fart calc propagate [JSON_PATH|-]\n");
    }
    let src = args
        .first()
        .map(OsString::as_os_str)
        .unwrap_or(OsStr::new("-"));
    let bytes = match read_bounded_bytes(src, stdin, 65_536) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("calc propagate: {e}\n")),
    };
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return diagnostic(stderr, "calc propagate: input must be valid UTF-8\n"),
    };
    match calc_propagate_json(&text) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("calc propagate failed: {e}\n")),
    }
}

fn run_calc_roots(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut area_ratio: Option<f64> = None;
    let mut gamma = 1.4_f64;
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--area-ratio") => match next_flag_val(args, &mut i, "--area-ratio")
                .and_then(|s| parse_f64_arg(s, "--area-ratio"))
            {
                Ok(v) => area_ratio = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc roots: {e}\n")),
            },
            Some("--gamma") => match next_flag_val(args, &mut i, "--gamma")
                .and_then(|s| parse_f64_arg(s, "--gamma"))
            {
                Ok(v) => gamma = v,
                Err(e) => return diagnostic(stderr, &format!("calc roots: {e}\n")),
            },
            Some(tok) if !tok.starts_with('-') && area_ratio.is_none() => {
                match parse_f64_arg(tok, "area_ratio") {
                    Ok(v) => area_ratio = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc roots: {e}\n")),
                }
            }
            _ => return diagnostic(stderr, "calc roots: unexpected argument\n"),
        }
        i += 1;
    }
    let Some(ar) = area_ratio else {
        return diagnostic(
            stderr,
            "usage: fart calc roots <AREA_RATIO> [--gamma 1.4]\n",
        );
    };
    match calc_mach_area_json(ar, gamma) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("calc roots failed: {e}\n")),
    }
}

fn run_calc_interval(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut target_ms: Option<f64> = None;
    let mut half_ms = 0.5_f64;
    let mut unknown = "area_mm2".to_owned();
    let mut fixed = [100.0_f64, 1.0, 0.80, 930.0];
    let mut dom_lo: Option<f64> = None;
    let mut dom_hi: Option<f64> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--target-ms") => match next_flag_val(args, &mut i, "--target-ms")
                .and_then(|s| parse_f64_arg(s, "--target-ms"))
            {
                Ok(v) => target_ms = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--half-width-ms") => match next_flag_val(args, &mut i, "--half-width-ms")
                .and_then(|s| parse_f64_arg(s, "--half-width-ms"))
            {
                Ok(v) => half_ms = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--unknown") => match next_flag_val(args, &mut i, "--unknown") {
                Ok(v) => unknown = v.to_owned(),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--volume-ml") => match next_flag_val(args, &mut i, "--volume-ml")
                .and_then(|s| parse_f64_arg(s, "--volume-ml"))
            {
                Ok(v) => fixed[0] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--area-mm2") => match next_flag_val(args, &mut i, "--area-mm2")
                .and_then(|s| parse_f64_arg(s, "--area-mm2"))
            {
                Ok(v) => fixed[1] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--cd") => {
                match next_flag_val(args, &mut i, "--cd").and_then(|s| parse_f64_arg(s, "--cd")) {
                    Ok(v) => fixed[2] = v,
                    Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
                }
            }
            Some("--pressure-pa") => match next_flag_val(args, &mut i, "--pressure-pa")
                .and_then(|s| parse_f64_arg(s, "--pressure-pa"))
            {
                Ok(v) => fixed[3] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            Some("--min") => {
                match next_flag_val(args, &mut i, "--min").and_then(|s| parse_f64_arg(s, "--min")) {
                    Ok(v) => dom_lo = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
                }
            }
            Some("--max") => {
                match next_flag_val(args, &mut i, "--max").and_then(|s| parse_f64_arg(s, "--max")) {
                    Ok(v) => dom_hi = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
                }
            }
            _ => return diagnostic(stderr, "calc interval: unexpected option\n"),
        }
        i += 1;
    }
    let Some(t_ms) = target_ms else {
        return diagnostic(
            stderr,
            "usage: fart calc interval --target-ms MS [--half-width-ms DT] [--unknown volume_ml|area_mm2|cd|overpressure_pa] [--min LO --max HI]\n",
        );
    };
    let (def_lo, def_hi) = match unknown.as_str() {
        "volume" | "volume_ml" => (50.0, 200.0),
        "area" | "area_mm2" => (0.5, 2.0),
        "cd" => (0.6, 0.9),
        "pressure" | "overpressure_pa" => (350.0, 4200.0),
        _ => (0.5, 2.0),
    };
    match calc_feasible_interval_json(
        t_ms * 1e-3,
        half_ms * 1e-3,
        &unknown,
        fixed,
        dom_lo.unwrap_or(def_lo),
        dom_hi.unwrap_or(def_hi),
    ) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("calc interval failed: {e}\n")),
    }
}

fn run_calc_fit(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart calc fit <CSV_PATH|-> [--observable gauge_pressure_pa|mass_flow_kg_s] [--free area,pressure] [--guess V,A,CD,PA] [--holdout-after S]\n",
        );
    }
    let src = args[0].as_os_str();
    let mut observable = "gauge_pressure_pa".to_owned();
    let mut guess = [100.0_f64, 1.0, 0.80, 930.0];
    let mut free_mask = [false, true, false, true];
    let mut holdout_after: Option<f64> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("--observable") => match next_flag_val(args, &mut i, "--observable") {
                Ok(v) => observable = v.to_owned(),
                Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
            },
            Some("--holdout-after") => match next_flag_val(args, &mut i, "--holdout-after")
                .and_then(|s| parse_f64_arg(s, "--holdout-after"))
            {
                Ok(v) => holdout_after = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
            },
            Some("--guess") => {
                let raw = match next_flag_val(args, &mut i, "--guess") {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
                };
                let parts: Vec<&str> = raw.split(',').collect();
                if parts.len() != 4 {
                    return diagnostic(
                        stderr,
                        "calc fit: --guess requires 4 comma-separated numbers V,A,CD,PA\n",
                    );
                }
                for (k, p) in parts.iter().enumerate() {
                    match parse_f64_arg(p.trim(), "--guess") {
                        Ok(v) => guess[k] = v,
                        Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
                    }
                }
            }
            Some("--free") => {
                let raw = match next_flag_val(args, &mut i, "--free") {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
                };
                free_mask = [false; 4];
                for tok in raw.split(',').map(str::trim) {
                    match tok {
                        "volume" | "volume_ml" => free_mask[0] = true,
                        "area" | "area_mm2" => free_mask[1] = true,
                        "cd" => free_mask[2] = true,
                        "pressure" | "overpressure_pa" => free_mask[3] = true,
                        _ => {
                            return diagnostic(
                                stderr,
                                &format!("calc fit: unknown --free parameter '{tok}'\n"),
                            );
                        }
                    }
                }
            }
            _ => return diagnostic(stderr, "calc fit: unexpected option\n"),
        }
        i += 1;
    }
    let bytes = match read_bounded_bytes(src, stdin, MAX_FIT_CSV_BYTES) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
    };
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return diagnostic(stderr, "calc fit: CSV must be valid UTF-8\n"),
    };
    match calc_fit_csv_json(&text, &observable, guess, free_mask, holdout_after) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("calc fit failed: {e}\n")),
    }
}

/// Dispatch `fart worker` persistent bounded JSON-lines local Rust worker.
pub(super) fn run_worker_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if has_help_flag(args) {
        return output(help::WORKER.as_bytes(), stdout, stderr);
    }
    if !args.is_empty() {
        return diagnostic(stderr, "usage: fart worker [--help]\n");
    }
    let mut reader = BufReader::new(stdin);
    let mut session = WorkerSession::new();
    let mut line_buf = Vec::new();
    loop {
        line_buf.clear();
        let mut limited = (&mut reader).take((MAX_WORKER_LINE_BYTES as u64) + 2);
        let n = match limited.read_until(b'\n', &mut line_buf) {
            Ok(n) => n,
            Err(e) => return diagnostic(stderr, &format!("worker read error: {e}\n")),
        };
        if n == 0 {
            break;
        }
        if line_buf.len() > MAX_WORKER_LINE_BYTES + 1 {
            // Drain remainder of overlong line until newline or EOF before continuing.
            let mut drain = [0u8; 1024];
            loop {
                let got = reader.read(&mut drain).unwrap_or(0);
                if got == 0 || drain[..got].contains(&b'\n') {
                    break;
                }
            }
            let err_line = "{\"schema\":\"fart.worker-response/v1\",\"seq\":0,\"status\":\"error\",\"error\":{\"code\":\"line_too_long\",\"message\":\"request line exceeds 64 KiB limit\",\"field_errors\":[]}}\n";
            if output(err_line.as_bytes(), stdout, stderr) != 0 {
                return 1;
            }
            let _ = stdout.flush();
            continue;
        }
        let trimmed = match std::str::from_utf8(&line_buf) {
            Ok(s) => s.trim(),
            Err(_) => {
                let err_line = "{\"schema\":\"fart.worker-response/v1\",\"seq\":0,\"status\":\"error\",\"error\":{\"code\":\"invalid_utf8\",\"message\":\"request line must be valid UTF-8\",\"field_errors\":[]}}\n";
                if output(err_line.as_bytes(), stdout, stderr) != 0 {
                    return 1;
                }
                let _ = stdout.flush();
                continue;
            }
        };
        if trimmed.is_empty() {
            continue;
        }
        // Handle `enclosure_frame` locally via fart-gdext while keeping fart-services crate boundaries clean.
        if trimmed.contains("\"enclosure_frame\"")
            && let Some(resp) = try_handle_enclosure_frame(trimmed)
        {
            let line = format!("{resp}\n");
            if output(line.as_bytes(), stdout, stderr) != 0 {
                return 1;
            }
            let _ = stdout.flush();
            continue;
        }
        match session.handle_line(trimmed) {
            Ok(Some(resp)) => {
                let line = format!("{resp}\n");
                if output(line.as_bytes(), stdout, stderr) != 0 {
                    return 1;
                }
                if stdout.flush().is_err() {
                    return 1;
                }
            }
            Ok(None) => break,
            Err(e) => return diagnostic(stderr, &format!("worker stopped: {e}\n")),
        }
    }
    0
}

fn try_handle_enclosure_frame(trimmed: &str) -> Option<String> {
    // Only intercept well-formed enclosure_frame op tokens.
    if !trimmed.contains("\"op\"") || !trimmed.contains("\"enclosure_frame\"") {
        return None;
    }
    let mode_name = extract_json_str(trimmed, "mode").unwrap_or("reference");
    let seq = extract_json_u64(trimmed, "seq").unwrap_or(0);
    let mode = EnclosureMode::parse(mode_name)?;
    let mut bridge = NativeEnclosureBridge::new(mode, false);
    let frame = bridge.render_frame().ok()?;
    let frame_json = NativeEnclosureBridge::frame_to_json(&frame);
    Some(format!(
        "{{\"schema\":\"fart.worker-response/v1\",\"seq\":{seq},\"op\":\"enclosure_frame\",\"status\":\"ok\",\"result\":{frame_json}}}"
    ))
}

fn extract_json_str<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\"");
    let pos = s.find(&needle)?;
    let rest = s[(pos + needle.len())..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn extract_json_u64(s: &str, key: &str) -> Option<u64> {
    let needle = format!("\"{key}\"");
    let pos = s.find(&needle)?;
    let rest = s[(pos + needle.len())..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

// ---------------------------------------------------------------------------
// Stage-2 Go-to-Rust CLI compatibility commands
// ---------------------------------------------------------------------------

fn parse_format_and_positionals(args: &[OsString]) -> Result<(bool, Vec<OsString>), String> {
    let mut as_json = false;
    let mut pos = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--format") => {
                let fmt = next_flag_val(args, &mut i, "--format")?;
                match fmt {
                    "json" => as_json = true,
                    "text" => as_json = false,
                    _ => return Err(format!("unsupported format '{fmt}'; expected text or json")),
                }
            }
            Some(s) if s.starts_with("--format=") => {
                let fmt = &s["--format=".len()..];
                match fmt {
                    "json" => as_json = true,
                    "text" => as_json = false,
                    _ => return Err(format!("unsupported format '{fmt}'; expected text or json")),
                }
            }
            Some(s) if s.starts_with('-') && s != "-" => {
                return Err(format!("unknown option '{s}'"));
            }
            _ => pos.push(args[i].clone()),
        }
        i += 1;
    }
    Ok((as_json, pos))
}

/// Dispatch `fart law <list|inspect> ...`.
pub(super) fn run_law_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart law <list|inspect> [--format text|json]\n",
        );
    }
    if has_help_flag(args) || args[0] == "help" {
        return output(help::LAW.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => match parse_format_and_positionals(&args[1..]) {
            Ok((as_json, pos)) if pos.is_empty() => {
                let mut body = law_list(as_json);
                if !body.ends_with('\n') {
                    body.push('\n');
                }
                output(body.as_bytes(), stdout, stderr)
            }
            Ok(_) => diagnostic(stderr, "usage: fart law list [--format text|json]\n"),
            Err(e) => diagnostic(stderr, &format!("invalid law list: {e}\n")),
        },
        Some("inspect") => match parse_format_and_positionals(&args[1..]) {
            Ok((as_json, pos)) if pos.len() == 1 => {
                let id = pos[0].to_str().unwrap_or("");
                match law_inspect(id, as_json) {
                    Ok(mut body) => {
                        if !body.ends_with('\n') {
                            body.push('\n');
                        }
                        output(body.as_bytes(), stdout, stderr)
                    }
                    Err(e) => diagnostic(stderr, &format!("{e}\n")),
                }
            }
            Ok(_) => diagnostic(
                stderr,
                "usage: fart law inspect <law-context-id[@version]> [--format text|json]\n",
            ),
            Err(e) => diagnostic(stderr, &format!("invalid law inspect: {e}\n")),
        },
        _ => diagnostic(
            stderr,
            "usage: fart law <list|inspect> [--format text|json]\n",
        ),
    }
}

/// Dispatch `fart scenario validate <file|-> [--format text|json]`.
pub(super) fn run_scenario_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart scenario validate <scenario.json|-> [--format text|json]\n",
        );
    }
    if has_help_flag(args) || args[0] == "help" {
        return output(help::SCENARIO.as_bytes(), stdout, stderr);
    }
    if args[0] != "validate" {
        return diagnostic(
            stderr,
            "usage: fart scenario validate <scenario.json|-> [--format text|json]\n",
        );
    }
    let (as_json, pos) = match parse_format_and_positionals(&args[1..]) {
        Ok(v) => v,
        Err(e) => return diagnostic(stderr, &format!("invalid scenario validate: {e}\n")),
    };
    if pos.len() != 1 {
        return diagnostic(
            stderr,
            "usage: fart scenario validate <scenario.json|-> [--format text|json]\n",
        );
    }
    let bytes = match read_bounded_bytes(pos[0].as_os_str(), stdin, MAX_SCENARIO_INPUT_BYTES) {
        Ok(b) => b,
        Err(e) => {
            if as_json {
                let err_json = "{\"schema\":\"fart.scenario-validation/v0alpha2\",\"document_status\":\"invalid\",\"diagnostics\":[{\"code\":\"FART-E-IO-0001\",\"stage\":\"input\",\"path\":\"/\",\"reason_code\":\"input_unavailable\"}]}\n";
                let _ = output(err_json.as_bytes(), stdout, stderr);
                return 1;
            }
            return diagnostic(stderr, &format!("scenario validation failed: {e}\n"));
        }
    };
    let outcome = validate_scenario_probe(&bytes);
    if outcome.valid {
        let body = if as_json {
            format!("{}\n", outcome.report_json)
        } else {
            outcome.text
        };
        return output(body.as_bytes(), stdout, stderr);
    }
    if as_json {
        let _ = output(
            format!("{}\n", outcome.report_json).as_bytes(),
            stdout,
            stderr,
        );
        return 1;
    }
    diagnostic(stderr, &outcome.text)
}

/// Dispatch `fart evidence <capture|inspect|verify|replay|reconstruct> ...`.
pub(super) fn run_evidence_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart evidence <capture|inspect|verify|replay|reconstruct> ...\n",
        );
    }
    if has_help_flag(args) || args[0] == "help" {
        return output(help::EVIDENCE.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    if !matches!(
        op,
        "capture" | "inspect" | "verify" | "replay" | "reconstruct"
    ) {
        return diagnostic(stderr, &format!("unknown evidence command '{op}'\n"));
    }
    let mut as_json = op == "replay";
    let mut format_set = false;
    let mut out_path: Option<OsString> = None;
    let mut pos: Vec<OsString> = Vec::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("--format") => {
                let fmt = match next_flag_val(args, &mut i, "--format") {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("invalid evidence {op}: {e}\n")),
                };
                format_set = true;
                match fmt {
                    "json" => as_json = true,
                    "text" => as_json = false,
                    _ => {
                        return diagnostic(
                            stderr,
                            "invalid evidence format; expected text or json\n",
                        );
                    }
                }
            }
            Some("--output") => {
                if op != "capture" {
                    return diagnostic(stderr, "--output is only valid for evidence capture\n");
                }
                i += 1;
                let Some(p) = args.get(i) else {
                    return diagnostic(stderr, "--output requires a file path\n");
                };
                out_path = Some(p.clone());
            }
            Some(s) if s.starts_with('-') && s != "-" => {
                return diagnostic(
                    stderr,
                    &format!("invalid evidence {op}: unknown option '{s}'\n"),
                );
            }
            _ => pos.push(args[i].clone()),
        }
        i += 1;
    }
    if pos.len() != 1 {
        return diagnostic(
            stderr,
            &format!("invalid evidence {op}: exactly one input path or - is required\n"),
        );
    }
    if op == "replay" && format_set && !as_json {
        return diagnostic(
            stderr,
            "invalid evidence replay: replay supports only --format json\n",
        );
    }

    if op == "capture" {
        let Some(dest) = out_path else {
            return diagnostic(
                stderr,
                "invalid evidence capture: capture requires --output with an explicit destination\n",
            );
        };
        let req_bytes =
            match read_bounded_bytes(pos[0].as_os_str(), stdin, MAX_EVIDENCE_REQUEST_BYTES) {
                Ok(b) => b,
                Err(e) => return diagnostic(stderr, &format!("evidence capture failed: {e}\n")),
            };
        match evidence_capture(&req_bytes, Path::new(&dest)) {
            Ok(rec) => {
                let mut body = rec.summary(as_json);
                if !body.ends_with('\n') {
                    body.push('\n');
                }
                output(body.as_bytes(), stdout, stderr)
            }
            Err(e) => diagnostic(stderr, &format!("evidence capture failed: {e}\n")),
        }
    } else {
        let art_bytes =
            match read_bounded_bytes(pos[0].as_os_str(), stdin, MAX_EVIDENCE_ARTIFACT_BYTES) {
                Ok(b) => b,
                Err(e) => return diagnostic(stderr, &format!("evidence {op} failed: {e}\n")),
            };
        let rec = match evidence_decode(&art_bytes) {
            Ok(r) => r,
            Err(e) => return diagnostic(stderr, &format!("evidence {op} failed: {e}\n")),
        };
        match op {
            "replay" => {
                let mut buf = rec.report.clone();
                if !buf.ends_with(b"\n") {
                    buf.push(b'\n');
                }
                output(&buf, stdout, stderr)
            }
            "reconstruct" => match rec.reconstruct(as_json) {
                Ok(mut body) => {
                    if !body.ends_with('\n') {
                        body.push('\n');
                    }
                    output(body.as_bytes(), stdout, stderr)
                }
                Err(e) => diagnostic(stderr, &format!("evidence reconstruct failed: {e}\n")),
            },
            _ => {
                let mut body = rec.summary(as_json);
                if !body.ends_with('\n') {
                    body.push('\n');
                }
                output(body.as_bytes(), stdout, stderr)
            }
        }
    }
}

/// Dispatch `fart assurance <list|inspect> [--format text|json]`.
pub(super) fn run_assurance_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart assurance <list|inspect> [--format text|json]\n",
        );
    }
    if has_help_flag(args) || args[0] == "help" {
        return output(help::ASSURANCE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => match parse_format_and_positionals(&args[1..]) {
            Ok((as_json, pos)) if pos.is_empty() => match assurance_list(as_json) {
                Ok(mut body) => {
                    if !body.ends_with('\n') {
                        body.push('\n');
                    }
                    output(body.as_bytes(), stdout, stderr)
                }
                Err(e) => diagnostic(stderr, &format!("{e}\n")),
            },
            Ok(_) => diagnostic(stderr, "usage: fart assurance list [--format text|json]\n"),
            Err(e) => diagnostic(stderr, &format!("invalid assurance list: {e}\n")),
        },
        Some("inspect") => match parse_format_and_positionals(&args[1..]) {
            Ok((as_json, pos)) if pos.len() == 1 => {
                let id = pos[0].to_str().unwrap_or("");
                match assurance_inspect(id, as_json) {
                    Ok(mut body) => {
                        if !body.ends_with('\n') {
                            body.push('\n');
                        }
                        output(body.as_bytes(), stdout, stderr)
                    }
                    Err(_) => diagnostic(
                        stderr,
                        "assurance inspection failed; use 'fart assurance list' for known invariant IDs\n",
                    ),
                }
            }
            Ok(_) => diagnostic(
                stderr,
                "usage: fart assurance inspect <invariant-id> [--format text|json]\n",
            ),
            Err(e) => diagnostic(stderr, &format!("invalid assurance inspect: {e}\n")),
        },
        _ => diagnostic(
            stderr,
            "usage: fart assurance <list|inspect> [--format text|json]\n",
        ),
    }
}

/// Dispatch `fart quickplay [1-5] [--seed N] [--format text|json]`.
pub(super) fn run_quickplay_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if has_help_flag(args) {
        return output(help::QUICKPLAY.as_bytes(), stdout, stderr);
    }
    if args.iter().any(|a| {
        a.to_str()
            .is_some_and(|s| s == "--wav" || s.starts_with("--wav="))
    }) {
        return diagnostic(
            stderr,
            "invalid quickplay: this command does not write audio.\n  Use: fart quick --preset <1-5> --wav <out.wav>\n",
        );
    }
    let mut level: u8 = 3;
    let mut seen_level = false;
    let mut seed: i64 = 1;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--format") => {
                let fmt = match next_flag_val(args, &mut i, "--format") {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("invalid quickplay: {e}\n")),
                };
                match fmt {
                    "json" => as_json = true,
                    "text" => as_json = false,
                    _ => {
                        return diagnostic(
                            stderr,
                            "invalid quickplay format; expected text or json\n",
                        );
                    }
                }
            }
            Some("--seed") => {
                let raw = match next_flag_val(args, &mut i, "--seed") {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("invalid quickplay: {e}\n")),
                };
                match raw.parse::<i64>() {
                    Ok(v) if v.to_string() == raw => seed = v,
                    _ => {
                        return diagnostic(
                            stderr,
                            &format!(
                                "invalid quickplay seed '{raw}': must be a canonical integer\n"
                            ),
                        );
                    }
                }
            }
            Some(tok) if !tok.starts_with('-') => {
                if seen_level {
                    return diagnostic(
                        stderr,
                        "usage: fart quickplay [1-5] [--seed <integer>] [--format text|json]\n",
                    );
                }
                match tok.parse::<u8>() {
                    Ok(v) if (1..=5).contains(&v) && v.to_string() == tok => {
                        level = v;
                        seen_level = true;
                    }
                    _ => {
                        return diagnostic(
                            stderr,
                            &format!(
                                "invalid intensity '{tok}': must be a canonical integer from 1 to 5\n"
                            ),
                        );
                    }
                }
            }
            _ => return diagnostic(stderr, "invalid quickplay: unexpected option\n"),
        }
        i += 1;
    }
    match run_quickplay(level, seed, as_json) {
        Ok(mut body) => {
            if !body.ends_with('\n') {
                body.push('\n');
            }
            output(body.as_bytes(), stdout, stderr)
        }
        Err(e) => diagnostic(stderr, &format!("quickplay failed: {e}\n")),
    }
}

/// Dispatch `fart completion <bash|zsh|fish|powershell>`.
pub(super) fn run_completion_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::COMPLETION.as_bytes(), stdout, stderr);
    }
    if args.len() != 1 {
        return diagnostic(stderr, "usage: fart completion bash|zsh|fish|powershell\n");
    }
    let shell = args[0].to_str().unwrap_or("");
    if !matches!(shell, "bash" | "zsh" | "fish" | "powershell") {
        return diagnostic(
            stderr,
            "invalid completion: shell must be bash, zsh, fish, or powershell\n",
        );
    }
    match generate_config_asset(shell) {
        Ok(mut script) => {
            if !script.ends_with('\n') {
                script.push('\n');
            }
            output(script.as_bytes(), stdout, stderr)
        }
        Err(e) => diagnostic(stderr, &format!("completion failed: {e}\n")),
    }
}
