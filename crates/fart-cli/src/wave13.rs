//! Wave 8 CLI dispatch: Wolfram-style scientific calculator (`fart calc`),
//! persistent cancellable JSON-lines local worker (`fart worker`), and full
//! Stage-2 Go-to-Rust CLI compatibility (`law`, `scenario`, `evidence`,
//! `assurance`, `quickplay`, `completion`).

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::path::Path;

use fart_gdext::{EnclosureMode, NativeEnclosureBridge};
use fart_services::calc::{
    MAX_FIT_CSV_BYTES, calc_convert_json, calc_feasible_interval_json, calc_fit_csv_json,
    calc_mach_area_json, calc_propagate_json, calc_units_json,
};
use fart_services::go_compat::{
    MAX_EVIDENCE_ARTIFACT_BYTES, MAX_EVIDENCE_REQUEST_BYTES, MAX_SCENARIO_INPUT_BYTES,
    assurance_inspect, assurance_list, evidence_capture, evidence_decode, law_inspect, law_list,
    run_quickplay, scenario_input_failure, validate_scenario_probe,
};
use fart_services::lab10::generate_config_asset;
use fart_services::multiverse::{
    UniverseOverrides, gas_voices_bundle_json, soundboard_bundle_json, universe_compare_json,
    universe_eval_json, universe_list_json, world_voices_bundle_json,
};
use fart_services::profiles::sanitize_token;
use fart_services::propulsion::{
    NozzleOverrides, propulsion_launch_json, propulsion_list_json,
    propulsion_mission_for_body_json, propulsion_nozzle_json, propulsion_nozzle_sweep_json,
    propulsion_realgas_eos_json, propulsion_transfer_json,
};
use fart_services::publish::generate_lab_report;
use fart_services::worker::{MAX_WORKER_LINE_BYTES, WorkerSession};

use crate::{diagnostic, help, is_valid_output_path, output};

const MAX_WORKER_STREAM_BYTES: usize = 16 * 1024 * 1024;
const MAX_WORKER_STDOUT_BYTES: usize = 64 * 1024 * 1024;

#[derive(Debug)]
enum ReadBoundedError {
    TooLarge(usize),
    NotFound,
    PermissionDenied,
    Other(String),
}

impl ReadBoundedError {
    fn message(&self) -> String {
        match self {
            Self::TooLarge(limit) => format!("input exceeds {limit} byte limit"),
            Self::NotFound => "input file not found".to_owned(),
            Self::PermissionDenied => "permission denied opening input".to_owned(),
            Self::Other(m) => m.clone(),
        }
    }
}

fn read_bounded_bytes(
    path: &OsStr,
    stdin: &mut dyn Read,
    limit: usize,
) -> Result<Vec<u8>, ReadBoundedError> {
    if path == "-" {
        let mut buf = Vec::new();
        stdin
            .take((limit as u64) + 1)
            .read_to_end(&mut buf)
            .map_err(|e| ReadBoundedError::Other(format!("cannot read stdin: {e}")))?;
        if buf.len() > limit {
            return Err(ReadBoundedError::TooLarge(limit));
        }
        return Ok(buf);
    }
    let file = crate::open_regular_nonblock(path).map_err(|e| match e.kind() {
        ErrorKind::NotFound => ReadBoundedError::NotFound,
        ErrorKind::PermissionDenied => ReadBoundedError::PermissionDenied,
        _ => ReadBoundedError::Other(format!("cannot open regular file: {e}")),
    })?;
    let mut buf = Vec::new();
    file.take((limit as u64) + 1)
        .read_to_end(&mut buf)
        .map_err(|e| ReadBoundedError::Other(format!("cannot read file: {e}")))?;
    if buf.len() > limit {
        return Err(ReadBoundedError::TooLarge(limit));
    }
    Ok(buf)
}

fn split_flag_inline(arg: &str) -> (&str, Option<&str>) {
    if let Some((k, v)) = arg.split_once('=') {
        (k, Some(v))
    } else {
        (arg, None)
    }
}

fn next_flag_val<'a>(
    args: &'a [OsString],
    i: &mut usize,
    inline: Option<&'a str>,
    flag: &str,
) -> Result<&'a str, String> {
    if let Some(v) = inline {
        return Ok(v);
    }
    *i += 1;
    let Some(raw) = args.get(*i).and_then(|s| s.to_str()) else {
        return Err(format!("{} requires a value", sanitize_token(flag)));
    };
    Ok(raw)
}

fn parse_f64_arg(raw: &str, name: &str) -> Result<f64, String> {
    let safe_name = sanitize_token(name);
    let v: f64 = raw.parse().map_err(|_| {
        format!(
            "invalid {safe_name} '{}': expected finite number",
            sanitize_token(raw)
        )
    })?;
    if !v.is_finite() {
        return Err(format!("{safe_name} must be finite"));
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
    if args.is_empty() || matches!(args[0].to_str(), Some("-h" | "--help" | "help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("units") => {
            if args.len() == 2 && matches!(args[1].to_str(), Some("-h" | "--help")) {
                return output(help::CALC.as_bytes(), stdout, stderr);
            }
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
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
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
        let tok = args[i].to_str().unwrap_or("");
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--sigma" => {
                if sigma.is_some() {
                    return diagnostic(stderr, "calc convert: duplicate --sigma\n");
                }
                match next_flag_val(args, &mut i, inline, "--sigma")
                    .and_then(|s| parse_f64_arg(s, "--sigma"))
                {
                    Ok(v) => sigma = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
                }
            }
            "--ambient-pa" => {
                if ambient_pa.is_some() {
                    return diagnostic(stderr, "calc convert: duplicate --ambient-pa\n");
                }
                match next_flag_val(args, &mut i, inline, "--ambient-pa")
                    .and_then(|s| parse_f64_arg(s, "--ambient-pa"))
                {
                    Ok(v) => ambient_pa = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
                }
            }
            "--ambient-sigma" => {
                if ambient_sigma.is_some() {
                    return diagnostic(stderr, "calc convert: duplicate --ambient-sigma\n");
                }
                match next_flag_val(args, &mut i, inline, "--ambient-sigma")
                    .and_then(|s| parse_f64_arg(s, "--ambient-sigma"))
                {
                    Ok(v) => ambient_sigma = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc convert: {e}\n")),
                }
            }
            _ => return diagnostic(stderr, "calc convert: unexpected option\n"),
        }
        i += 1;
    }
    match calc_convert_json(val_raw, sigma, from, to, ambient_pa, ambient_sigma) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("calc convert failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_calc_propagate(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
    if args.len() > 1 {
        return diagnostic(stderr, "usage: fart calc propagate [JSON_PATH|-]\n");
    }
    let src = args
        .first()
        .map(OsString::as_os_str)
        .unwrap_or(OsStr::new("-"));
    let bytes = match read_bounded_bytes(src, stdin, 65_536) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("calc propagate: {}\n", e.message())),
    };
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return diagnostic(stderr, "calc propagate: input must be valid UTF-8\n"),
    };
    match calc_propagate_json(&text) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("calc propagate failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_calc_roots(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
    let mut area_ratio: Option<f64> = None;
    let mut gamma: Option<f64> = None;
    let mut i = 0;
    while i < args.len() {
        let tok = args[i].to_str().unwrap_or("");
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--area-ratio" => {
                if area_ratio.is_some() {
                    return diagnostic(stderr, "calc roots: duplicate --area-ratio\n");
                }
                match next_flag_val(args, &mut i, inline, "--area-ratio")
                    .and_then(|s| parse_f64_arg(s, "--area-ratio"))
                {
                    Ok(v) => area_ratio = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc roots: {e}\n")),
                }
            }
            "--gamma" => {
                if gamma.is_some() {
                    return diagnostic(stderr, "calc roots: duplicate --gamma\n");
                }
                match next_flag_val(args, &mut i, inline, "--gamma")
                    .and_then(|s| parse_f64_arg(s, "--gamma"))
                {
                    Ok(v) => gamma = Some(v),
                    Err(e) => return diagnostic(stderr, &format!("calc roots: {e}\n")),
                }
            }
            _ if !tok.starts_with('-') && area_ratio.is_none() => {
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
    match calc_mach_area_json(ar, gamma.unwrap_or(1.4)) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("calc roots failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_calc_interval(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
    let mut target_ms: Option<f64> = None;
    let mut half_ms = 0.5_f64;
    let mut unknown = "area_mm2".to_owned();
    let mut fixed = [100.0_f64, 1.0, 0.80, 930.0];
    let mut dom_lo: Option<f64> = None;
    let mut dom_hi: Option<f64> = None;
    let mut i = 0;
    while i < args.len() {
        let tok = args[i].to_str().unwrap_or("");
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--target-ms" => match next_flag_val(args, &mut i, inline, "--target-ms")
                .and_then(|s| parse_f64_arg(s, "--target-ms"))
            {
                Ok(v) => target_ms = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--half-width-ms" => match next_flag_val(args, &mut i, inline, "--half-width-ms")
                .and_then(|s| parse_f64_arg(s, "--half-width-ms"))
            {
                Ok(v) => half_ms = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--unknown" => match next_flag_val(args, &mut i, inline, "--unknown") {
                Ok(v) => unknown = v.to_owned(),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--volume-ml" => match next_flag_val(args, &mut i, inline, "--volume-ml")
                .and_then(|s| parse_f64_arg(s, "--volume-ml"))
            {
                Ok(v) => fixed[0] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--area-mm2" => match next_flag_val(args, &mut i, inline, "--area-mm2")
                .and_then(|s| parse_f64_arg(s, "--area-mm2"))
            {
                Ok(v) => fixed[1] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--cd" => match next_flag_val(args, &mut i, inline, "--cd")
                .and_then(|s| parse_f64_arg(s, "--cd"))
            {
                Ok(v) => fixed[2] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--pressure-pa" => match next_flag_val(args, &mut i, inline, "--pressure-pa")
                .and_then(|s| parse_f64_arg(s, "--pressure-pa"))
            {
                Ok(v) => fixed[3] = v,
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--min" => match next_flag_val(args, &mut i, inline, "--min")
                .and_then(|s| parse_f64_arg(s, "--min"))
            {
                Ok(v) => dom_lo = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
            "--max" => match next_flag_val(args, &mut i, inline, "--max")
                .and_then(|s| parse_f64_arg(s, "--max"))
            {
                Ok(v) => dom_hi = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc interval: {e}\n")),
            },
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
        Err(e) => diagnostic(
            stderr,
            &format!("calc interval failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_calc_fit(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::CALC.as_bytes(), stdout, stderr);
    }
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
        let tok = args[i].to_str().unwrap_or("");
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--observable" => match next_flag_val(args, &mut i, inline, "--observable") {
                Ok(v) => observable = v.to_owned(),
                Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
            },
            "--holdout-after" => match next_flag_val(args, &mut i, inline, "--holdout-after")
                .and_then(|s| parse_f64_arg(s, "--holdout-after"))
            {
                Ok(v) => holdout_after = Some(v),
                Err(e) => return diagnostic(stderr, &format!("calc fit: {e}\n")),
            },
            "--guess" => {
                let raw = match next_flag_val(args, &mut i, inline, "--guess") {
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
            "--free" => {
                let raw = match next_flag_val(args, &mut i, inline, "--free") {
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
                                &format!(
                                    "calc fit: unknown --free parameter '{}'\n",
                                    sanitize_token(tok)
                                ),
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
        Err(e) => return diagnostic(stderr, &format!("calc fit: {}\n", e.message())),
    };
    let text = match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(_) => return diagnostic(stderr, "calc fit: CSV must be valid UTF-8\n"),
    };
    match calc_fit_csv_json(&text, &observable, guess, free_mask, holdout_after) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("calc fit failed: {}\n", sanitize_token(&e)),
        ),
    }
}

/// Dispatch `fart worker` persistent bounded JSON-lines local Rust worker.
pub(super) fn run_worker_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::WORKER.as_bytes(), stdout, stderr);
    }
    if !args.is_empty() {
        return diagnostic(stderr, "usage: fart worker [--help]\n");
    }
    let mut reader = BufReader::new(stdin);
    let mut session = WorkerSession::new();
    let mut line_buf = Vec::new();
    let mut total_in_bytes: usize = 0;
    let mut total_out_bytes: usize = 0;

    let write_worker_line = |line: &str,
                             out_bytes: &mut usize,
                             stdout: &mut dyn Write,
                             stderr: &mut dyn Write|
     -> Result<(), ()> {
        *out_bytes = out_bytes.saturating_add(line.len());
        if *out_bytes > MAX_WORKER_STDOUT_BYTES {
            let _ = diagnostic(
                stderr,
                "worker stopped: output byte limit (64 MiB) exceeded\n",
            );
            return Err(());
        }
        if output(line.as_bytes(), stdout, stderr) != 0 || stdout.flush().is_err() {
            return Err(());
        }
        Ok(())
    };

    loop {
        line_buf.clear();
        // Allow up to MAX_WORKER_LINE_BYTES + "\r\n" + 1 sentinel byte to detect overflow without losing framing.
        let mut limited = (&mut reader).take((MAX_WORKER_LINE_BYTES as u64) + 3);
        let n = match limited.read_until(b'\n', &mut line_buf) {
            Ok(n) => n,
            Err(e) => return diagnostic(stderr, &format!("worker read error: {e}\n")),
        };
        if n == 0 {
            break;
        }
        total_in_bytes = total_in_bytes.saturating_add(n);
        if total_in_bytes > MAX_WORKER_STREAM_BYTES {
            return diagnostic(
                stderr,
                "worker stopped: input stream limit (16 MiB) exceeded\n",
            );
        }

        // Measure payload length excluding trailing \n or \r\n.
        let mut payload = line_buf.as_slice();
        let ended_with_nl = payload.ends_with(b"\n");
        if ended_with_nl {
            payload = &payload[..payload.len() - 1];
            if payload.ends_with(b"\r") {
                payload = &payload[..payload.len() - 1];
            }
        }
        if payload.len() > MAX_WORKER_LINE_BYTES || (!ended_with_nl && n > MAX_WORKER_LINE_BYTES) {
            // Fail closed on overlong line (prevents framing desync, request smuggling, and unbounded drain DoS).
            let err_line = "{\"schema\":\"fart.worker-response/v1\",\"seq\":0,\"status\":\"error\",\"error\":{\"code\":\"line_too_long\",\"message\":\"request line exceeds 64 KiB limit\",\"field_errors\":[]}}\n";
            let _ = write_worker_line(err_line, &mut total_out_bytes, stdout, stderr);
            return 1;
        }
        let trimmed = match std::str::from_utf8(payload) {
            Ok(s) => s.trim(),
            Err(_) => {
                if let Err(e) = session.record_rejected_frame() {
                    return diagnostic(stderr, &format!("worker stopped: {e}\n"));
                }
                let err_line = "{\"schema\":\"fart.worker-response/v1\",\"seq\":0,\"status\":\"error\",\"error\":{\"code\":\"invalid_utf8\",\"message\":\"request line must be valid UTF-8\",\"field_errors\":[]}}\n";
                if write_worker_line(err_line, &mut total_out_bytes, stdout, stderr).is_err() {
                    return 1;
                }
                continue;
            }
        };
        if trimmed.is_empty() {
            if let Err(e) = session.record_rejected_frame() {
                return diagnostic(stderr, &format!("worker stopped: {e}\n"));
            }
            continue;
        }

        let res = session.handle_line_with(trimmed, |mode_name| {
            let mode = EnclosureMode::parse(mode_name).ok_or_else(|| {
                format!(
                    "unknown enclosure mode '{}'; expected reference|tiled-chamber|no-occurrence|chill|broadcast|freestyle|campaign",
                    sanitize_token(mode_name)
                )
            })?;
            let mut bridge = NativeEnclosureBridge::new(mode, false);
            let frame = bridge.render_frame()?;
            Ok(NativeEnclosureBridge::frame_to_json(&frame))
        });

        match res {
            Ok(Some(resp)) => {
                let line = format!("{resp}\n");
                if write_worker_line(&line, &mut total_out_bytes, stdout, stderr).is_err() {
                    return 1;
                }
            }
            Ok(None) => break,
            Err(e) => return diagnostic(stderr, &format!("worker stopped: {e}\n")),
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Stage-2 Go-to-Rust CLI compatibility commands
// ---------------------------------------------------------------------------

struct Stage2Options {
    as_json: bool,
    format_set: bool,
    help: bool,
    output_path: Option<OsString>,
    seed: Option<String>,
    positionals: Vec<OsString>,
}

fn parse_stage2_options(
    args: &[OsString],
    allow_output: bool,
    allow_seed: bool,
) -> Result<Stage2Options, String> {
    let mut opts = Stage2Options {
        as_json: false,
        format_set: false,
        help: false,
        output_path: None,
        seed: None,
        positionals: Vec::new(),
    };
    let mut i = 0;
    let mut end_opts = false;
    while i < args.len() {
        let tok = args[i].to_str().unwrap_or("");
        if end_opts {
            opts.positionals.push(args[i].clone());
            i += 1;
            continue;
        }
        if tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if matches!(tok, "-h" | "--help") {
            if opts.help {
                return Err("--help may be specified only once".to_owned());
            }
            opts.help = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--format" => {
                if opts.format_set {
                    return Err("--format may be specified only once".to_owned());
                }
                let fmt = next_flag_val(args, &mut i, inline, "--format")?;
                if inline.is_none() && (fmt.starts_with("--") || fmt == "-h") {
                    return Err("--format requires a value".to_owned());
                }
                opts.format_set = true;
                match fmt {
                    "json" => opts.as_json = true,
                    "text" => opts.as_json = false,
                    _ => {
                        return Err(format!(
                            "unsupported format '{}'; expected text or json",
                            sanitize_token(fmt)
                        ));
                    }
                }
            }
            "--output" if allow_output => {
                if opts.output_path.is_some() {
                    return Err("--output may be specified only once".to_owned());
                }
                if let Some(v) = inline {
                    if v.is_empty() {
                        return Err("--output requires a non-empty file path".to_owned());
                    }
                    opts.output_path = Some(OsString::from(v));
                } else {
                    i += 1;
                    let Some(p) = args.get(i) else {
                        return Err("--output requires a file path".to_owned());
                    };
                    if p.to_str()
                        .is_some_and(|s| s.is_empty() || s.starts_with("--") || s == "-h")
                    {
                        return Err("--output requires a file path".to_owned());
                    }
                    opts.output_path = Some(p.clone());
                }
            }
            "--seed" if allow_seed => {
                if opts.seed.is_some() {
                    return Err("--seed may be specified only once".to_owned());
                }
                let val = next_flag_val(args, &mut i, inline, "--seed")?;
                if inline.is_none() && (val.starts_with("--") || val == "-h") {
                    return Err("--seed requires an integer value".to_owned());
                }
                opts.seed = Some(val.to_owned());
            }
            _ if tok.starts_with('-') && tok != "-" => {
                return Err(format!("unknown option '{}'", sanitize_token(tok)));
            }
            _ => opts.positionals.push(args[i].clone()),
        }
        i += 1;
    }
    Ok(opts)
}

/// Dispatch `fart law <list|inspect> ...`.
pub(super) fn run_law_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart law <list|inspect> [--format text|json]\n",
        );
    }
    if args[0] == "help" {
        if args.len() != 1 {
            return diagnostic(stderr, "usage: fart law help\n");
        }
        return output(help::LAW.as_bytes(), stdout, stderr);
    }
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::LAW.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => match parse_stage2_options(&args[1..], false, false) {
            Ok(opts) if opts.positionals.is_empty() => {
                if opts.help {
                    return output(help::LAW.as_bytes(), stdout, stderr);
                }
                let mut body = law_list(opts.as_json);
                if !body.ends_with('\n') {
                    body.push('\n');
                }
                output(body.as_bytes(), stdout, stderr)
            }
            Ok(_) => diagnostic(stderr, "usage: fart law list [--format text|json]\n"),
            Err(e) => diagnostic(stderr, &format!("invalid law list: {e}\n")),
        },
        Some("inspect") => match parse_stage2_options(&args[1..], false, false) {
            Ok(opts) if opts.help && opts.positionals.len() <= 1 => {
                output(help::LAW.as_bytes(), stdout, stderr)
            }
            Ok(opts) if opts.positionals.len() == 1 => {
                let id = opts.positionals[0].to_str().unwrap_or("");
                match law_inspect(id, opts.as_json) {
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
        Some(other) => diagnostic(
            stderr,
            &format!("unknown law command '{}'\n", sanitize_token(other)),
        ),
        None => diagnostic(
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
    if args[0] == "help" {
        if args.len() != 1 {
            return diagnostic(stderr, "usage: fart scenario help\n");
        }
        return output(help::SCENARIO.as_bytes(), stdout, stderr);
    }
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::SCENARIO.as_bytes(), stdout, stderr);
    }
    if args[0] != "validate" {
        let tok = args[0].to_string_lossy();
        return diagnostic(
            stderr,
            &format!("unknown scenario command '{}'\n", sanitize_token(&tok)),
        );
    }
    let opts = match parse_stage2_options(&args[1..], false, false) {
        Ok(v) => v,
        Err(e) => return diagnostic(stderr, &format!("invalid scenario validate: {e}\n")),
    };
    if opts.help && opts.positionals.len() <= 1 {
        return output(help::SCENARIO.as_bytes(), stdout, stderr);
    }
    if opts.positionals.len() != 1 {
        return diagnostic(
            stderr,
            "usage: fart scenario validate <scenario.json|-> [--format text|json]\n",
        );
    }
    let consulted = if opts.positionals[0] == "-" {
        "standard_input"
    } else {
        "named_input"
    };
    let outcome = match read_bounded_bytes(
        opts.positionals[0].as_os_str(),
        stdin,
        MAX_SCENARIO_INPUT_BYTES,
    ) {
        Ok(bytes) => validate_scenario_probe(&bytes),
        Err(ReadBoundedError::TooLarge(_)) => {
            scenario_input_failure("input_too_large", consulted, true)
        }
        Err(ReadBoundedError::NotFound) => {
            scenario_input_failure("input_not_found", consulted, false)
        }
        Err(ReadBoundedError::PermissionDenied) => {
            scenario_input_failure("input_permission_denied", consulted, false)
        }
        Err(ReadBoundedError::Other(_)) => {
            scenario_input_failure("input_unavailable", consulted, false)
        }
    };
    if outcome.valid {
        let body = if opts.as_json {
            format!("{}\n", outcome.report_json)
        } else {
            outcome.text
        };
        return output(body.as_bytes(), stdout, stderr);
    }
    if opts.as_json {
        let _ = output(
            format!("{}\n", outcome.report_json).as_bytes(),
            stdout,
            stderr,
        );
        return 1;
    }
    diagnostic(stderr, &outcome.text)
}

fn evidence_error(
    as_json: bool,
    op: &str,
    detail: &str,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let reason = if detail.contains("destination_exists") {
        "destination_exists"
    } else if detail.contains("input_too_large") || detail.contains("byte limit") {
        "input_too_large"
    } else if detail.contains("invalid_capture_request") {
        "invalid_capture_request"
    } else if detail.contains("invalid_archive") {
        "invalid_archive"
    } else {
        "input_or_filesystem_failure"
    };
    let safe_msg = sanitize_token(detail);
    if as_json {
        let escaped = safe_msg.replace('\\', "\\\\").replace('"', "\\\"");
        let body = format!(
            "{{\"schema\":\"fart.evidence-operation/v0alpha1\",\"status\":\"invalid\",\"operation\":\"{op}\",\"reason_code\":\"{reason}\",\"message\":\"{escaped}\"}}\n"
        );
        let _ = output(body.as_bytes(), stdout, stderr);
    } else {
        let _ = diagnostic(
            stderr,
            &format!("evidence {op} failed: {reason}: {safe_msg}\n"),
        );
    }
    1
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
            "usage: fart evidence <capture|inspect|verify|replay|reconstruct>\n",
        );
    }
    if args[0] == "help" {
        if args.len() != 1 {
            return diagnostic(stderr, "usage: fart evidence help\n");
        }
        return output(help::EVIDENCE.as_bytes(), stdout, stderr);
    }
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::EVIDENCE.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    if !matches!(
        op,
        "capture" | "inspect" | "verify" | "replay" | "reconstruct"
    ) {
        return diagnostic(
            stderr,
            &format!("unknown evidence command '{}'\n", sanitize_token(op)),
        );
    }
    let opts = match parse_stage2_options(&args[1..], op == "capture", false) {
        Ok(v) => v,
        Err(e) => return diagnostic(stderr, &format!("invalid evidence {op}: {e}\n")),
    };
    if opts.help && opts.positionals.len() <= 1 {
        return output(help::EVIDENCE.as_bytes(), stdout, stderr);
    }
    if opts.positionals.len() != 1 {
        return diagnostic(
            stderr,
            &format!("invalid evidence {op}: exactly one input path or - is required\n"),
        );
    }
    if op == "replay" && opts.format_set && !opts.as_json {
        return diagnostic(
            stderr,
            "invalid evidence replay: replay supports only --format json\n",
        );
    }
    let as_json = if op == "replay" { true } else { opts.as_json };

    if op == "capture" {
        let Some(dest) = opts.output_path else {
            return diagnostic(
                stderr,
                "invalid evidence capture: capture requires --output with an explicit destination\n",
            );
        };
        if !is_valid_output_path(&dest) {
            return evidence_error(
                as_json,
                op,
                "invalid output path (must be a non-empty local path without control characters)",
                stdout,
                stderr,
            );
        }
        let req_bytes = match read_bounded_bytes(
            opts.positionals[0].as_os_str(),
            stdin,
            MAX_EVIDENCE_REQUEST_BYTES,
        ) {
            Ok(b) => b,
            Err(e) => return evidence_error(as_json, op, &e.message(), stdout, stderr),
        };
        match evidence_capture(&req_bytes, Path::new(&dest)) {
            Ok(rec) => {
                let mut body = rec.summary(as_json);
                if !body.ends_with('\n') {
                    body.push('\n');
                }
                output(body.as_bytes(), stdout, stderr)
            }
            Err(e) => evidence_error(as_json, op, &e, stdout, stderr),
        }
    } else {
        let art_bytes = match read_bounded_bytes(
            opts.positionals[0].as_os_str(),
            stdin,
            MAX_EVIDENCE_ARTIFACT_BYTES,
        ) {
            Ok(b) => b,
            Err(e) => return evidence_error(as_json, op, &e.message(), stdout, stderr),
        };
        let rec = match evidence_decode(&art_bytes) {
            Ok(r) => r,
            Err(e) => return evidence_error(as_json, op, &e, stdout, stderr),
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
                Err(e) => evidence_error(as_json, op, &e, stdout, stderr),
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
    if args[0] == "help" {
        if args.len() != 1 {
            return diagnostic(stderr, "usage: fart assurance help\n");
        }
        return output(help::ASSURANCE.as_bytes(), stdout, stderr);
    }
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::ASSURANCE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => match parse_stage2_options(&args[1..], false, false) {
            Ok(opts) if opts.positionals.is_empty() => {
                if opts.help {
                    return output(help::ASSURANCE.as_bytes(), stdout, stderr);
                }
                match assurance_list(opts.as_json) {
                    Ok(mut body) => {
                        if !body.ends_with('\n') {
                            body.push('\n');
                        }
                        output(body.as_bytes(), stdout, stderr)
                    }
                    Err(e) => diagnostic(stderr, &format!("{e}\n")),
                }
            }
            Ok(_) => diagnostic(stderr, "usage: fart assurance list [--format text|json]\n"),
            Err(e) => diagnostic(stderr, &format!("invalid assurance list: {e}\n")),
        },
        Some("inspect") => match parse_stage2_options(&args[1..], false, false) {
            Ok(opts) if opts.help && opts.positionals.len() <= 1 => {
                output(help::ASSURANCE.as_bytes(), stdout, stderr)
            }
            Ok(opts) if opts.positionals.len() == 1 => {
                let id = opts.positionals[0].to_str().unwrap_or("");
                match assurance_inspect(id, opts.as_json) {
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
    // Refuse --wav before --help, matching Go's quickplayAudioRefusal contract.
    let mut before_sep = true;
    for a in args {
        if let Some(s) = a.to_str() {
            if s == "--" {
                before_sep = false;
            } else if before_sep && (s == "--wav" || s.starts_with("--wav=")) {
                return diagnostic(
                    stderr,
                    "invalid quickplay: this command does not write audio.\n  Use: fart quick --preset <1-5> --wav <out.wav>\n",
                );
            }
        }
    }
    let opts = match parse_stage2_options(args, false, true) {
        Ok(v) => v,
        Err(e) => return diagnostic(stderr, &format!("invalid quickplay: {e}\n")),
    };
    if opts.help {
        return output(help::QUICKPLAY.as_bytes(), stdout, stderr);
    }
    if opts.positionals.len() > 1 {
        return diagnostic(
            stderr,
            "usage: fart quickplay [1-5] [--seed <integer>] [--format text|json]\n",
        );
    }
    let level: u8 = if let Some(tok_os) = opts.positionals.first() {
        let tok = tok_os.to_str().unwrap_or("");
        match tok.parse::<u8>() {
            Ok(v) if (1..=5).contains(&v) && v.to_string() == tok => v,
            _ => {
                return diagnostic(
                    stderr,
                    &format!(
                        "invalid intensity '{}': must be a canonical integer from 1 to 5\n",
                        sanitize_token(tok)
                    ),
                );
            }
        }
    } else {
        3
    };
    let seed: i64 = if let Some(ref raw) = opts.seed {
        match raw.parse::<i64>() {
            Ok(v) if v.to_string() == *raw => v,
            _ => {
                return diagnostic(
                    stderr,
                    &format!(
                        "invalid quickplay seed '{}': must be a canonical integer\n",
                        sanitize_token(raw)
                    ),
                );
            }
        }
    } else {
        1
    };
    match run_quickplay(level, seed, opts.as_json) {
        Ok(mut body) => {
            if !body.ends_with('\n') {
                body.push('\n');
            }
            output(body.as_bytes(), stdout, stderr)
        }
        Err(e) => diagnostic(
            stderr,
            &format!("quickplay failed: {}\n", sanitize_token(&e)),
        ),
    }
}

/// Dispatch `fart completion <bash|zsh|fish|powershell>`.
pub(super) fn run_completion_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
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

/// Dispatch `fart universe <list|eval|compare|soundboard>` for multiverse fundamental constants
/// and real-physics soundboard presets.
pub(super) fn run_universe_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty()
        || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help" | "help")))
    {
        return output(help::UNIVERSE.as_bytes(), stdout, stderr);
    }
    let Some(sub) = args[0].to_str() else {
        return diagnostic(stderr, "universe: invalid UTF-8 subcommand\n");
    };
    let rest = &args[1..];
    match sub {
        "list" => {
            if rest.len() == 1 && matches!(rest[0].to_str(), Some("-h" | "--help")) {
                return output(help::UNIVERSE.as_bytes(), stdout, stderr);
            }
            if !rest.is_empty() {
                return diagnostic(stderr, "usage: fart universe list\n");
            }
            output(
                format!("{}\n", universe_list_json()).as_bytes(),
                stdout,
                stderr,
            )
        }
        "soundboard" => {
            if rest.len() == 1 && matches!(rest[0].to_str(), Some("-h" | "--help")) {
                return output(help::UNIVERSE.as_bytes(), stdout, stderr);
            }
            if !rest.is_empty() {
                return diagnostic(stderr, "usage: fart universe soundboard\n");
            }
            match soundboard_bundle_json() {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(
                    stderr,
                    &format!("universe soundboard failed: {}\n", sanitize_token(&e)),
                ),
            }
        }
        "voices" => {
            if rest.len() == 1 && matches!(rest[0].to_str(), Some("-h" | "--help")) {
                return output(help::UNIVERSE.as_bytes(), stdout, stderr);
            }
            if !rest.is_empty() {
                return diagnostic(stderr, "usage: fart universe voices\n");
            }
            match world_voices_bundle_json() {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(
                    stderr,
                    &format!("universe voices failed: {}\n", sanitize_token(&e)),
                ),
            }
        }
        "gases" => {
            if rest.len() == 1 && matches!(rest[0].to_str(), Some("-h" | "--help")) {
                return output(help::UNIVERSE.as_bytes(), stdout, stderr);
            }
            if !rest.is_empty() {
                return diagnostic(stderr, "usage: fart universe gases\n");
            }
            match gas_voices_bundle_json() {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(
                    stderr,
                    &format!("universe gases failed: {}\n", sanitize_token(&e)),
                ),
            }
        }
        "eval" => run_universe_eval(rest, stdout, stderr),
        "compare" => run_universe_compare(rest, stdout, stderr),
        _ => diagnostic(
            stderr,
            "unknown universe subcommand; use list, eval, compare, soundboard, voices, or gases\n",
        ),
    }
}

fn run_universe_eval(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::UNIVERSE.as_bytes(), stdout, stderr);
    }
    let mut preset = "earth-standard".to_owned();
    let mut saw_preset = false;
    let mut ov = UniverseOverrides::default();
    let mut bench = [100.0_f64, 1.0, 0.80, 930.0];
    let mut bench_set = [false; 4];
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "universe eval: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if saw_preset {
                return diagnostic(
                    stderr,
                    "universe eval: unexpected extra positional argument\n",
                );
            }
            preset = tok.to_owned();
            saw_preset = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        let is_known_flag = matches!(
            flag,
            "--c"
                | "--kb"
                | "--h"
                | "--g"
                | "--na"
                | "--ambient-pa"
                | "--ambient-k"
                | "--molar-mass"
                | "--gamma"
                | "--gravity"
                | "--diameter"
                | "--volume-ml"
                | "--area-mm2"
                | "--cd"
                | "--overpressure-pa"
        );
        if !is_known_flag {
            return diagnostic(
                stderr,
                &format!("universe eval: unknown option '{}'\n", sanitize_token(flag)),
            );
        }
        let val =
            match next_flag_val(args, &mut i, inline, flag).and_then(|s| parse_f64_arg(s, flag)) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("universe eval: {e}\n")),
            };
        let dup_err = |f: &str, err: &mut dyn Write| -> u8 {
            diagnostic(err, &format!("universe eval: duplicate {f}\n"))
        };
        match flag {
            "--c" => {
                if ov.speed_of_light_m_s.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.speed_of_light_m_s = Some(val);
            }
            "--kb" => {
                if ov.boltzmann_j_k.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.boltzmann_j_k = Some(val);
            }
            "--h" => {
                if ov.planck_j_s.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.planck_j_s = Some(val);
            }
            "--g" => {
                if ov.gravitational_const_m3_kg_s2.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.gravitational_const_m3_kg_s2 = Some(val);
            }
            "--na" => {
                if ov.avogadro_per_mol.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.avogadro_per_mol = Some(val);
            }
            "--ambient-pa" => {
                if ov.ambient_pressure_pa.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.ambient_pressure_pa = Some(val);
            }
            "--ambient-k" => {
                if ov.ambient_temperature_k.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.ambient_temperature_k = Some(val);
            }
            "--molar-mass" => {
                if ov.molar_mass_kg_mol.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.molar_mass_kg_mol = Some(val);
            }
            "--gamma" => {
                if ov.gamma.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.gamma = Some(val);
            }
            "--gravity" => {
                if ov.gravity_m_s2.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.gravity_m_s2 = Some(val);
            }
            "--diameter" => {
                if ov.molecular_diameter_m.is_some() {
                    return dup_err(flag, stderr);
                }
                ov.molecular_diameter_m = Some(val);
            }
            "--volume-ml" => {
                if bench_set[0] {
                    return dup_err(flag, stderr);
                }
                bench[0] = val;
                bench_set[0] = true;
            }
            "--area-mm2" => {
                if bench_set[1] {
                    return dup_err(flag, stderr);
                }
                bench[1] = val;
                bench_set[1] = true;
            }
            "--cd" => {
                if bench_set[2] {
                    return dup_err(flag, stderr);
                }
                bench[2] = val;
                bench_set[2] = true;
            }
            "--overpressure-pa" => {
                if bench_set[3] {
                    return dup_err(flag, stderr);
                }
                bench[3] = val;
                bench_set[3] = true;
            }
            _ => unreachable!("flag validated above"),
        }
        i += 1;
    }
    match universe_eval_json(&preset, &ov, bench) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("universe eval failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_universe_compare(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::UNIVERSE.as_bytes(), stdout, stderr);
    }
    if args.len() != 2 {
        return diagnostic(
            stderr,
            "usage: fart universe compare <universe-a> <universe-b>\n",
        );
    }
    let (Some(a), Some(b)) = (args[0].to_str(), args[1].to_str()) else {
        return diagnostic(stderr, "universe compare: invalid UTF-8 argument\n");
    };
    match universe_compare_json(a, b, [100.0, 1.0, 0.80, 930.0]) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("universe compare failed: {}\n", sanitize_token(&e)),
        ),
    }
}

/// Dispatch `fart propulsion <list|nozzle|mission|realgas>` for De Laval nozzles,
/// normal shocks, Redlich-Kwong real-gas Z, and Tsiolkovsky/Hohmann orbital transfers.
pub(super) fn run_propulsion_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty()
        || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help" | "help")))
    {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let Some(sub) = args[0].to_str() else {
        return diagnostic(stderr, "propulsion: invalid UTF-8 subcommand\n");
    };
    let rest = &args[1..];
    match sub {
        "list" => {
            if rest.len() == 1 && matches!(rest[0].to_str(), Some("-h" | "--help")) {
                return output(help::PROPULSION.as_bytes(), stdout, stderr);
            }
            if !rest.is_empty() {
                return diagnostic(stderr, "usage: fart propulsion list\n");
            }
            output(
                format!("{}\n", propulsion_list_json()).as_bytes(),
                stdout,
                stderr,
            )
        }
        "nozzle" => run_propulsion_nozzle(rest, stdout, stderr),
        "mission" => run_propulsion_mission(rest, stdout, stderr),
        "realgas" => run_propulsion_realgas(rest, stdout, stderr),
        "launch" => run_propulsion_launch(rest, stdout, stderr),
        "transfer" => run_propulsion_transfer(rest, stdout, stderr),
        "sweep" => run_propulsion_sweep(rest, stdout, stderr),
        _ => diagnostic(
            stderr,
            "unknown propulsion subcommand; use list, nozzle, mission, realgas, launch, transfer, or sweep\n",
        ),
    }
}

fn run_propulsion_nozzle(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut scenario = "earth-bench-de-laval".to_owned();
    let mut saw_scenario = false;
    let mut ov = NozzleOverrides::default();
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion nozzle: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if saw_scenario {
                return diagnostic(
                    stderr,
                    "propulsion nozzle: unexpected extra positional argument\n",
                );
            }
            scenario = tok.to_owned();
            saw_scenario = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        let dup_err = |f: &str, err: &mut dyn Write| -> u8 {
            diagnostic(err, &format!("propulsion nozzle: duplicate {f}\n"))
        };
        match flag {
            "--gas" => {
                if ov.gas_id.is_some() {
                    return dup_err(flag, stderr);
                }
                match next_flag_val(args, &mut i, inline, flag) {
                    Ok(v) => ov.gas_id = Some(v.to_owned()),
                    Err(e) => return diagnostic(stderr, &format!("propulsion nozzle: {e}\n")),
                }
            }
            "--chamber-pa" | "--chamber-k" | "--ambient-pa" | "--throat-m2" | "--area-ratio"
            | "--molar-mass" | "--gamma" => {
                let val = match next_flag_val(args, &mut i, inline, flag)
                    .and_then(|s| parse_f64_arg(s, flag))
                {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("propulsion nozzle: {e}\n")),
                };
                match flag {
                    "--chamber-pa" => {
                        if ov.chamber_pressure_pa.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.chamber_pressure_pa = Some(val);
                    }
                    "--chamber-k" => {
                        if ov.chamber_temperature_k.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.chamber_temperature_k = Some(val);
                    }
                    "--ambient-pa" => {
                        if ov.ambient_pressure_pa.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.ambient_pressure_pa = Some(val);
                    }
                    "--throat-m2" => {
                        if ov.throat_area_m2.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.throat_area_m2 = Some(val);
                    }
                    "--area-ratio" => {
                        if ov.area_ratio.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.area_ratio = Some(val);
                    }
                    "--molar-mass" => {
                        if ov.molar_mass_kg_mol.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.molar_mass_kg_mol = Some(val);
                    }
                    "--gamma" => {
                        if ov.gamma.is_some() {
                            return dup_err(flag, stderr);
                        }
                        ov.gamma = Some(val);
                    }
                    _ => unreachable!(),
                }
            }
            _ => {
                return diagnostic(
                    stderr,
                    &format!(
                        "propulsion nozzle: unknown option '{}'\n",
                        sanitize_token(flag)
                    ),
                );
            }
        }
        i += 1;
    }
    match propulsion_nozzle_json(&scenario, &ov) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion nozzle failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_propulsion_mission(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut body_id = "earth".to_owned();
    let mut saw_body = false;
    let mut dry_kg: Option<f64> = None;
    let mut prop_kg: Option<f64> = None;
    let mut isp_s: Option<f64> = None;
    let mut thrust_n: Option<f64> = None;
    let mut start_alt_m: Option<f64> = None;
    let mut target_alt_m: Option<f64> = None;
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion mission: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if saw_body {
                return diagnostic(
                    stderr,
                    "propulsion mission: unexpected extra positional argument\n",
                );
            }
            body_id = tok.to_owned();
            saw_body = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        let is_known = matches!(
            flag,
            "--dry-kg" | "--prop-kg" | "--isp" | "--thrust-n" | "--start-alt-m" | "--target-alt-m"
        );
        if !is_known {
            return diagnostic(
                stderr,
                &format!(
                    "propulsion mission: unknown option '{}'\n",
                    sanitize_token(flag)
                ),
            );
        }
        let val =
            match next_flag_val(args, &mut i, inline, flag).and_then(|s| parse_f64_arg(s, flag)) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("propulsion mission: {e}\n")),
            };
        let dup_err = |f: &str, err: &mut dyn Write| -> u8 {
            diagnostic(err, &format!("propulsion mission: duplicate {f}\n"))
        };
        match flag {
            "--dry-kg" => {
                if dry_kg.is_some() {
                    return dup_err(flag, stderr);
                }
                dry_kg = Some(val);
            }
            "--prop-kg" => {
                if prop_kg.is_some() {
                    return dup_err(flag, stderr);
                }
                prop_kg = Some(val);
            }
            "--isp" => {
                if isp_s.is_some() {
                    return dup_err(flag, stderr);
                }
                isp_s = Some(val);
            }
            "--thrust-n" => {
                if thrust_n.is_some() {
                    return dup_err(flag, stderr);
                }
                thrust_n = Some(val);
            }
            "--start-alt-m" => {
                if start_alt_m.is_some() {
                    return dup_err(flag, stderr);
                }
                start_alt_m = Some(val);
            }
            "--target-alt-m" => {
                if target_alt_m.is_some() {
                    return dup_err(flag, stderr);
                }
                target_alt_m = Some(val);
            }
            _ => unreachable!(),
        }
        i += 1;
    }
    let (Some(dry_mass_kg), Some(propellant_mass_kg), Some(specific_impulse_s)) =
        (dry_kg, prop_kg, isp_s)
    else {
        return diagnostic(
            stderr,
            "usage: fart propulsion mission [body] --dry-kg M --prop-kg M --isp S [--thrust-n N] [--start-alt-m M] [--target-alt-m M]\n",
        );
    };
    match propulsion_mission_for_body_json(
        &body_id,
        dry_mass_kg,
        propellant_mass_kg,
        specific_impulse_s,
        thrust_n,
        start_alt_m,
        target_alt_m,
    ) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion mission failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_propulsion_realgas(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut gas_id: Option<String> = None;
    let mut temp_k: Option<f64> = None;
    let mut pressure_pa: Option<f64> = None;
    let mut eos = "redlich-kwong".to_owned();
    let mut saw_eos = false;
    let mut coupled = false;
    let mut exit_pa: Option<f64> = None;
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion realgas: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if gas_id.is_some() {
                return diagnostic(
                    stderr,
                    "propulsion realgas: unexpected extra positional argument\n",
                );
            }
            gas_id = Some(tok.to_owned());
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--coupled" => {
                if inline.is_some() {
                    return diagnostic(stderr, "propulsion realgas: --coupled takes no value\n");
                }
                coupled = true;
            }
            "--eos" => {
                if saw_eos {
                    return diagnostic(stderr, "propulsion realgas: duplicate --eos\n");
                }
                match next_flag_val(args, &mut i, inline, flag) {
                    Ok(v) => {
                        eos = v.to_owned();
                        saw_eos = true;
                    }
                    Err(e) => return diagnostic(stderr, &format!("propulsion realgas: {e}\n")),
                }
            }
            "--temp-k" | "--pressure-pa" | "--exit-pa" => {
                let val = match next_flag_val(args, &mut i, inline, flag)
                    .and_then(|s| parse_f64_arg(s, flag))
                {
                    Ok(v) => v,
                    Err(e) => return diagnostic(stderr, &format!("propulsion realgas: {e}\n")),
                };
                match flag {
                    "--temp-k" => {
                        if temp_k.is_some() {
                            return diagnostic(stderr, "propulsion realgas: duplicate --temp-k\n");
                        }
                        temp_k = Some(val);
                    }
                    "--pressure-pa" => {
                        if pressure_pa.is_some() {
                            return diagnostic(
                                stderr,
                                "propulsion realgas: duplicate --pressure-pa\n",
                            );
                        }
                        pressure_pa = Some(val);
                    }
                    "--exit-pa" => {
                        if exit_pa.is_some() {
                            return diagnostic(stderr, "propulsion realgas: duplicate --exit-pa\n");
                        }
                        exit_pa = Some(val);
                    }
                    _ => unreachable!(),
                }
            }
            _ => {
                return diagnostic(
                    stderr,
                    &format!(
                        "propulsion realgas: unknown option '{}'\n",
                        sanitize_token(flag)
                    ),
                );
            }
        }
        i += 1;
    }
    let (Some(gid), Some(tk), Some(pa)) = (gas_id, temp_k, pressure_pa) else {
        return diagnostic(
            stderr,
            "usage: fart propulsion realgas <gas-id> --temp-k K --pressure-pa PA [--eos redlich-kwong|peng-robinson] [--coupled] [--exit-pa PA]\n",
        );
    };
    let coupled_exit = if coupled || exit_pa.is_some() {
        Some(exit_pa.unwrap_or(101_325.0))
    } else {
        None
    };
    match propulsion_realgas_eos_json(&gid, tk, pa, &eos, coupled_exit) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion realgas failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_propulsion_launch(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut vehicle_id = "earth-leo-two-stage".to_owned();
    let mut saw_vehicle = false;
    let mut pitch_kick_deg: Option<f64> = None;
    let mut target_alt_m: Option<f64> = None;
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion launch: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if saw_vehicle {
                return diagnostic(
                    stderr,
                    "propulsion launch: unexpected extra positional argument\n",
                );
            }
            vehicle_id = tok.to_owned();
            saw_vehicle = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        if !matches!(flag, "--pitch-kick-deg" | "--target-alt-m") {
            return diagnostic(
                stderr,
                &format!(
                    "propulsion launch: unknown option '{}'\n",
                    sanitize_token(flag)
                ),
            );
        }
        let val =
            match next_flag_val(args, &mut i, inline, flag).and_then(|s| parse_f64_arg(s, flag)) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("propulsion launch: {e}\n")),
            };
        match flag {
            "--pitch-kick-deg" => {
                if pitch_kick_deg.is_some() {
                    return diagnostic(stderr, "propulsion launch: duplicate --pitch-kick-deg\n");
                }
                pitch_kick_deg = Some(val);
            }
            "--target-alt-m" => {
                if target_alt_m.is_some() {
                    return diagnostic(stderr, "propulsion launch: duplicate --target-alt-m\n");
                }
                target_alt_m = Some(val);
            }
            _ => unreachable!(),
        }
        i += 1;
    }
    match propulsion_launch_json(&vehicle_id, pitch_kick_deg, target_alt_m) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion launch failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_propulsion_transfer(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut positionals: Vec<String> = Vec::new();
    let mut tof_days: Option<f64> = None;
    let mut transfer_angle_deg: Option<f64> = None;
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion transfer: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if positionals.len() >= 2 {
                return diagnostic(
                    stderr,
                    "propulsion transfer: unexpected extra positional argument\n",
                );
            }
            positionals.push(tok.to_owned());
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        if !matches!(flag, "--tof-days" | "--transfer-angle-deg") {
            return diagnostic(
                stderr,
                &format!(
                    "propulsion transfer: unknown option '{}'\n",
                    sanitize_token(flag)
                ),
            );
        }
        let val =
            match next_flag_val(args, &mut i, inline, flag).and_then(|s| parse_f64_arg(s, flag)) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("propulsion transfer: {e}\n")),
            };
        match flag {
            "--tof-days" => {
                if tof_days.is_some() {
                    return diagnostic(stderr, "propulsion transfer: duplicate --tof-days\n");
                }
                tof_days = Some(val);
            }
            "--transfer-angle-deg" => {
                if transfer_angle_deg.is_some() {
                    return diagnostic(
                        stderr,
                        "propulsion transfer: duplicate --transfer-angle-deg\n",
                    );
                }
                transfer_angle_deg = Some(val);
            }
            _ => unreachable!(),
        }
        i += 1;
    }
    let (from_id, to_id) = match positionals.as_slice() {
        [] => ("earth", "mars"),
        [a, b] => (a.as_str(), b.as_str()),
        _ => {
            return diagnostic(
                stderr,
                "usage: fart propulsion transfer [<from-planet> <to-planet>] [--tof-days D] [--transfer-angle-deg DEG]\n",
            );
        }
    };
    match propulsion_transfer_json(from_id, to_id, tof_days, transfer_angle_deg) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion transfer failed: {}\n", sanitize_token(&e)),
        ),
    }
}

fn run_propulsion_sweep(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::PROPULSION.as_bytes(), stdout, stderr);
    }
    let mut scenario = "shock-inside-bell".to_owned();
    let mut saw_scenario = false;
    let mut steps: usize = 9;
    let mut saw_steps = false;
    let mut end_opts = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "propulsion sweep: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if end_opts || !tok.starts_with('-') {
            if saw_scenario {
                return diagnostic(
                    stderr,
                    "propulsion sweep: unexpected extra positional argument\n",
                );
            }
            scenario = tok.to_owned();
            saw_scenario = true;
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        if flag != "--steps" {
            return diagnostic(
                stderr,
                &format!(
                    "propulsion sweep: unknown option '{}'\n",
                    sanitize_token(flag)
                ),
            );
        }
        if saw_steps {
            return diagnostic(stderr, "propulsion sweep: duplicate --steps\n");
        }
        let raw = match next_flag_val(args, &mut i, inline, flag) {
            Ok(s) => s,
            Err(e) => return diagnostic(stderr, &format!("propulsion sweep: {e}\n")),
        };
        match raw.parse::<usize>() {
            Ok(n) => {
                steps = n;
                saw_steps = true;
            }
            Err(_) => {
                return diagnostic(
                    stderr,
                    "propulsion sweep: --steps must be an integer in 3..=25\n",
                );
            }
        }
        i += 1;
    }
    match propulsion_nozzle_sweep_json(&scenario, steps) {
        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(
            stderr,
            &format!("propulsion sweep failed: {}\n", sanitize_token(&e)),
        ),
    }
}

/// Dispatch `fart report <bench|nozzle|launch|transfer> [target] [--format md|tex|svg] [--output PATH] [--force]`.
pub(super) fn run_report_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty()
        || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help" | "help")))
    {
        return output(help::REPORT.as_bytes(), stdout, stderr);
    }
    let Some(kind) = args[0].to_str() else {
        return diagnostic(stderr, "report: invalid UTF-8 subcommand\n");
    };
    let mut target: Option<String> = None;
    let mut format = "md".to_owned();
    let mut saw_format = false;
    let mut out_path: Option<OsString> = None;
    let mut force = false;
    let mut end_opts = false;
    let mut i = 1usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(stderr, "report: invalid UTF-8 argument\n");
        };
        if !end_opts && tok == "--" {
            end_opts = true;
            i += 1;
            continue;
        }
        if !end_opts && matches!(tok, "-h" | "--help") {
            return output(help::REPORT.as_bytes(), stdout, stderr);
        }
        if end_opts || !tok.starts_with('-') {
            if target.is_some() {
                return diagnostic(stderr, "report: unexpected extra positional argument\n");
            }
            target = Some(tok.to_owned());
            i += 1;
            continue;
        }
        let (flag, inline) = split_flag_inline(tok);
        match flag {
            "--format" => {
                if saw_format {
                    return diagnostic(stderr, "report: duplicate --format\n");
                }
                match next_flag_val(args, &mut i, inline, flag) {
                    Ok(v) => {
                        format = v.to_owned();
                        saw_format = true;
                    }
                    Err(e) => return diagnostic(stderr, &format!("report: {e}\n")),
                }
            }
            "--output" => {
                if out_path.is_some() {
                    return diagnostic(stderr, "report: duplicate --output\n");
                }
                let raw = match next_flag_val(args, &mut i, inline, flag) {
                    Ok(v) => OsString::from(v),
                    Err(e) => return diagnostic(stderr, &format!("report: {e}\n")),
                };
                if !is_valid_output_path(&raw) {
                    return diagnostic(stderr, "report: --output requires a valid file path\n");
                }
                out_path = Some(raw);
            }
            "--force" => {
                if inline.is_some() {
                    return diagnostic(stderr, "report: --force takes no value\n");
                }
                force = true;
            }
            _ => {
                return diagnostic(
                    stderr,
                    &format!("report: unknown option '{}'\n", sanitize_token(flag)),
                );
            }
        }
        i += 1;
    }

    let rendered = match generate_lab_report(kind, target.as_deref(), &format) {
        Ok(s) => s,
        Err(e) => return diagnostic(stderr, &format!("report failed: {}\n", sanitize_token(&e))),
    };
    if let Some(ref p) = out_path {
        if let Err(e) =
            fart_services::quick::write_wav_atomic(Path::new(p), rendered.as_bytes(), force)
        {
            return diagnostic(
                stderr,
                &format!("report write failed: {}\n", sanitize_token(&e)),
            );
        }
        return 0;
    }
    output(rendered.as_bytes(), stdout, stderr)
}
