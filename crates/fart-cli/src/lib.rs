//! Thin native command presentation over bounded service facades.

mod catalog;
mod dock;
mod help;
mod play;
mod restriction;
mod wave10;
mod wave11;
mod wave3;
mod wave4;
mod wave5;
mod wave6;
mod wave7;
mod wave8;
mod wave9;

use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::io::{self, Read, Write};

use fart_services::{
    InputFailure, MAX_INPUT_BYTES, PredictionReport, intensity_reply, predict_reservoir,
    reservoir_input_failure,
};

#[derive(Clone, Copy)]
enum Format {
    Text,
    Json,
    Jsonl,
    Transcript,
}

struct Options<'a> {
    source: Option<&'a OsStr>,
    format: Format,
    help: bool,
}

/// Execute arguments excluding the program name using injectable standard streams.
/// File reads are bounded; commands never write or replace an input file.
pub fn run(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::ROOT.as_bytes(), stdout, stderr);
    }
    if args
        .first()
        .is_some_and(|a| matches!(a.to_str(), Some("version" | "--version" | "-V")))
    {
        if args.len() == 1 {
            return output(version_line().as_bytes(), stdout, stderr);
        }
        if args.len() == 2 && matches!(args[1].to_str(), Some("-h" | "--help")) {
            return output(help::VERSION.as_bytes(), stdout, stderr);
        }
        return diagnostic(stderr, "usage: fart version\n");
    }
    if args.first().is_some_and(|arg| arg == "help") {
        return if let Some(text) = help::topic(&args[1..]) {
            output(text.as_bytes(), stdout, stderr)
        } else {
            diagnostic(stderr, "unknown help topic\n")
        };
    }
    if args.first().is_some_and(|arg| arg == "play") {
        return play::run(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "restriction") {
        return restriction::run(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "walk") {
        return wave3::run_walk(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "reference") {
        return wave3::run_reference(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "ask") {
        return wave3::run_ask(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "model") {
        return wave3::run_model(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "capability") {
        return wave3::run_capability(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "archive") {
        return wave4::run_archive(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "dock") {
        return dock::run(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "tui") && args[1..].iter().any(|arg| arg == "--dock") {
        if has_help_flag(&args[1..]) {
            return output(help::TUI.as_bytes(), stdout, stderr);
        }
        let forwarded: Vec<OsString> = args[1..]
            .iter()
            .filter(|a| *a != "--dock")
            .cloned()
            .collect();
        return dock::run(&forwarded, stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "bench") {
        return bench(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "vent") {
        return vent(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "quick") {
        return wave5::run_quick_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "broadcast") {
        return wave6::run_broadcast_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "chill") {
        return wave6::run_chill_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "freestyle") {
        return wave6::run_freestyle_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "ensemble") {
        return wave6::run_ensemble_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "translate") {
        return wave6::run_translate_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "symphony") {
        return wave7::run_symphony_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "radio") {
        return wave7::run_radio_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "mcp") {
        return wave7::run_mcp_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "a2a") {
        return wave7::run_a2a_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "artifact") {
        return wave8::run_artifact_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "card") {
        return wave8::run_card_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "field") {
        return wave9::run_field_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "surrogate") {
        return wave9::run_surrogate_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "doctor") {
        return wave9::run_doctor_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "config") {
        return wave9::run_config_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "update") {
        return wave9::run_update_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "tui") {
        return wave10::run_tui_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "enclosure") {
        return wave11::run_enclosure_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "expand") {
        return wave11::run_expand_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "reservoir") {
        if args.len() == 2 && matches!(args[1].to_str(), Some("-h" | "--help")) {
            return output(help::RESERVOIR.as_bytes(), stdout, stderr);
        }
        if args.get(1).is_none_or(|arg| arg != "predict") {
            return diagnostic(
                stderr,
                "usage: fart reservoir predict <request.json|-> [--format text|json]\n",
            );
        }
        let options = match options(&args[2..], false) {
            Ok(options) => options,
            Err(message) => return diagnostic(stderr, message),
        };
        if options.help {
            return output(help::RESERVOIR.as_bytes(), stdout, stderr);
        }
        let Some(source) = options.source else {
            return diagnostic(
                stderr,
                "missing reservoir input; use a JSON file or - for stdin\n",
            );
        };
        let report = read_prediction(source, stdin);
        let success = report.is_predicted();
        let text = match options.format {
            Format::Text => report.to_text(),
            _ => report.to_json() + "\n",
        };
        if !success && matches!(options.format, Format::Text) {
            return diagnostic(stderr, &text);
        }
        return if output(text.as_bytes(), stdout, stderr) == 0 && success {
            0
        } else {
            1
        };
    }
    if let Some(hint) = catalog::go_oracle_hint(&args[0]) {
        return diagnostic_code(stderr, &hint, 2);
    }
    if args.len() != 1 {
        if args
            .first()
            .and_then(|arg| arg.to_str())
            .is_some_and(|token| !catalog::looks_like_intensity(token))
        {
            let token: String = args[0].to_string_lossy().chars().take(64).collect();
            let kind = if token.starts_with('-') {
                "option"
            } else {
                "command"
            };
            let hint = catalog::suggest_command(&token)
                .map(|c| format!("; did you mean '{c}'?"))
                .unwrap_or_default();
            return diagnostic(
                stderr,
                &format!("unknown {kind} {token:?}{hint}; run 'fart help'\n"),
            );
        }
        return diagnostic(stderr, "usage: fart <intensity>\n");
    }
    if let Some(reply) = args[0].to_str().and_then(intensity_reply) {
        return output(reply.as_bytes(), stdout, stderr);
    }
    if args[0]
        .to_str()
        .is_some_and(|token| !catalog::looks_like_intensity(token))
    {
        let token: String = args[0].to_string_lossy().chars().take(64).collect();
        let kind = if token.starts_with('-') {
            "option"
        } else {
            "command"
        };
        let hint = catalog::suggest_command(&token)
            .map(|c| format!("; did you mean '{c}'?"))
            .unwrap_or_default();
        return diagnostic(
            stderr,
            &format!("unknown {kind} {token:?}{hint}; run 'fart help'\n"),
        );
    }
    let token: String = args[0].to_string_lossy().chars().take(32).collect();
    diagnostic(
        stderr,
        &format!("invalid intensity {token:?}: must be a canonical integer from 1 to 5\n"),
    )
}

pub(crate) fn has_help_flag(args: &[OsString]) -> bool {
    args.iter()
        .any(|a| matches!(a.to_str(), Some("-h" | "--help")))
}

pub(crate) fn is_valid_output_path(path: &OsStr) -> bool {
    !path.is_empty() && !path.to_str().is_some_and(|s| s.starts_with('-'))
}

fn version_line() -> String {
    let commit = option_env!("FART_COMMIT").unwrap_or("unknown");
    format!("fart v{} commit {commit}\n", env!("CARGO_PKG_VERSION"))
}

fn options(args: &[OsString], play_run: bool) -> Result<Options<'_>, &'static str> {
    let mut result = Options {
        source: None,
        format: Format::Text,
        help: false,
    };
    let mut format_seen = false;
    let mut flags = true;
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if flags && arg == "--" {
            flags = false;
        } else if flags && matches!(arg.to_str(), Some("-h" | "--help")) {
            if result.help {
                return Err("--help may be specified only once\n");
            }
            result.help = true;
        } else if flags && arg == "--format" {
            if format_seen {
                return Err("--format may be specified only once\n");
            }
            format_seen = true;
            index += 1;
            result.format = match args.get(index).and_then(|value| value.to_str()) {
                Some("text") => Format::Text,
                Some("json") if !play_run => Format::Json,
                Some("jsonl") if play_run => Format::Jsonl,
                Some("transcript") if play_run => Format::Transcript,
                _ if play_run => return Err("--format requires text, jsonl, or transcript\n"),
                _ => return Err("--format requires text or json\n"),
            };
        } else if flags && let Some(v) = arg.to_str().and_then(|s| s.strip_prefix("--format=")) {
            if format_seen {
                return Err("--format may be specified only once\n");
            }
            format_seen = true;
            result.format = match v {
                "text" => Format::Text,
                "json" if !play_run => Format::Json,
                "jsonl" if play_run => Format::Jsonl,
                "transcript" if play_run => Format::Transcript,
                _ if play_run => return Err("--format requires text, jsonl, or transcript\n"),
                _ => return Err("--format requires text or json\n"),
            };
        } else if flags
            && arg
                .to_str()
                .is_some_and(|value| value.starts_with('-') && value != "-")
        {
            return Err("unknown option; use -- before a filename beginning with -\n");
        } else if result.source.replace(arg).is_some() {
            return Err("provide exactly one input source\n");
        }
        index += 1;
    }
    Ok(result)
}

fn read_prediction(source: &OsStr, stdin: &mut dyn Read) -> PredictionReport {
    if source == "-" {
        return read_bounded(stdin);
    }
    match File::open(source) {
        Ok(mut file) => read_bounded(&mut file),
        Err(error) => {
            let failure = match error.kind() {
                io::ErrorKind::NotFound => InputFailure::NotFound,
                io::ErrorKind::PermissionDenied => InputFailure::PermissionDenied,
                _ => InputFailure::Unavailable,
            };
            reservoir_input_failure(failure, false)
        }
    }
}

fn read_bounded(reader: &mut dyn Read) -> PredictionReport {
    let mut bytes = Vec::new();
    if reader
        .take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return reservoir_input_failure(InputFailure::Unavailable, true);
    }
    if bytes.len() > MAX_INPUT_BYTES {
        return reservoir_input_failure(InputFailure::TooLarge, true);
    }
    predict_reservoir(&bytes)
}

fn read_bounded_bytes(
    source: &OsStr,
    stdin: &mut dyn Read,
    limit: usize,
) -> Result<Vec<u8>, InputFailure> {
    let mut bytes = Vec::new();
    let read_result = if source == "-" {
        stdin.take((limit + 1) as u64).read_to_end(&mut bytes)
    } else {
        match File::open(source) {
            Ok(file) => file.take((limit + 1) as u64).read_to_end(&mut bytes),
            Err(error) => {
                return Err(match error.kind() {
                    io::ErrorKind::NotFound => InputFailure::NotFound,
                    io::ErrorKind::PermissionDenied => InputFailure::PermissionDenied,
                    _ => InputFailure::Unavailable,
                });
            }
        }
    };
    if read_result.is_err() {
        return Err(InputFailure::Unavailable);
    }
    if bytes.len() > limit {
        return Err(InputFailure::TooLarge);
    }
    Ok(bytes)
}

fn output(bytes: &[u8], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if stdout.write_all(bytes).is_err() {
        return diagnostic(stderr, "write output: unavailable\n");
    }
    loop {
        match stdout.flush() {
            Ok(()) => return 0,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return diagnostic(stderr, "write output: unavailable\n"),
        }
    }
}

fn diagnostic(stderr: &mut dyn Write, message: &str) -> u8 {
    diagnostic_code(stderr, message, 1)
}

fn diagnostic_code(stderr: &mut dyn Write, message: &str, code: u8) -> u8 {
    let _ = stderr.write_all(message.as_bytes());
    code
}

fn vent(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if has_help_flag(args) {
        return output(help::VENT.as_bytes(), out, err);
    }
    let args: Vec<_> = args.iter().map(|a| a.to_str()).collect();
    let (ratio, machine) = match args.as_slice() {
        [] => (Some(2.), false),
        [Some("--json")] => (Some(2.), true),
        [Some("--ratio"), Some(r)] => (r.parse().ok(), false),
        [Some("--ratio"), Some(r), Some("--json")] | [Some("--json"), Some("--ratio"), Some(r)] => {
            (r.parse().ok(), true)
        }
        _ => return diagnostic(err, help::VENT),
    };
    let Some(ratio) = ratio else {
        return diagnostic(err, help::VENT);
    };
    match fart_services::vent::report(ratio, machine) {
        Ok(s) => output(s.as_bytes(), out, err),
        Err(reason) => diagnostic(err, &format!("vent: {reason}\n")),
    }
}

fn parse_bench_wav_flags<'a>(
    args: &'a [OsString],
) -> Result<(Vec<&'a OsString>, Option<&'a OsString>, bool), &'static str> {
    let mut positional = Vec::new();
    let mut wav: Option<&'a OsString> = None;
    let mut force = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].to_str() {
            Some("--wav") => {
                i += 1;
                let Some(path) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return Err("--wav requires a valid file path");
                };
                if wav.is_some() {
                    return Err("duplicate --wav option");
                }
                wav = Some(path);
            }
            Some("--force") => force = true,
            _ => positional.push(&args[i]),
        }
        i += 1;
    }
    Ok((positional, wav, force))
}

fn bench(args: &[OsString], input: &mut dyn Read, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if has_help_flag(args) {
        return output(help::BENCH.as_bytes(), out, err);
    }
    if args.is_empty() {
        return diagnostic(err, help::BENCH);
    }
    if let [verb, rest @ ..] = args
        && verb == "design"
    {
        let (fields, wav, force) = match parse_bench_wav_flags(rest) {
            Ok(parsed) => parsed,
            Err(reason) => return diagnostic(err, &format!("bench design: {reason}\n")),
        };
        let mut settings = fart_services::designer::DEFAULT;
        if !fields.is_empty() && fields.len() != settings.len() {
            return diagnostic(err, help::BENCH);
        }
        for (field, x) in fields.iter().zip(&mut settings) {
            let Some(number) = field.to_str().and_then(|s| s.parse().ok()) else {
                return diagnostic(err, help::BENCH);
            };
            *x = number;
        }
        return emit_capture(
            fart_services::designer::capture(settings),
            wav,
            force,
            out,
            err,
        );
    }
    if let [verb, rest @ ..] = args
        && verb == "stats"
    {
        let [column] = rest else {
            return diagnostic(err, help::BENCH);
        };
        let Some(name) = column.to_str() else {
            return diagnostic(err, help::BENCH);
        };
        return match fart_services::bench_stats::summarize(input, name) {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench stats: {e}\n")),
        };
    }
    if matches!(args, [a] if a == "missions") {
        return match fart_services::bench::missions() {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench missions: {e}\n")),
        };
    }
    if let [verb, rest @ ..] = args
        && verb == "solve"
    {
        let Some(fields) = rest.iter().map(|s| s.to_str()).collect::<Option<Vec<_>>>() else {
            return diagnostic(err, help::BENCH);
        };
        return match fart_services::bench_solve::solve(&fields) {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench solve: {e}\n")),
        };
    }
    let (positional, wav, force) = match parse_bench_wav_flags(args) {
        Ok(parsed) => parsed,
        Err(reason) => return diagnostic(err, &format!("bench: {reason}\n")),
    };
    if positional.len() != 4 {
        return diagnostic(err, help::BENCH);
    }
    let mut values = [0.; 4];
    for (v, arg) in values.iter_mut().zip(positional) {
        let Some(x) = arg.to_str().and_then(|s| s.parse().ok()) else {
            return diagnostic(err, help::BENCH);
        };
        *v = x;
    }
    emit_capture(fart_services::bench::capture(values), wav, force, out, err)
}

fn emit_capture(
    capture: Result<fart_services::bench::Capture, String>,
    wav: Option<&OsString>,
    force: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let record = match capture {
        Ok(r) => r,
        Err(e) => return diagnostic(err, &format!("bench: {e}\n")),
    };
    if let Some(path) = wav
        && let Err(e) =
            fart_services::quick::write_wav_atomic(std::path::Path::new(path), &record.wav, force)
    {
        return diagnostic(err, &format!("bench: {e}\n"));
    }
    output(format!("{}\n", record.report).as_bytes(), out, err)
}
