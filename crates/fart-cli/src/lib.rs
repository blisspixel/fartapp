//! Thin native command presentation over bounded service facades.

mod catalog;
mod dock;
mod help;
mod play;
mod restriction;
mod wave10;
mod wave11;
mod wave12;
mod wave13;
mod wave15;
mod wave16;
mod wave17;
mod wave18;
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
    if args.first().is_some_and(|arg| arg == "profile") {
        return wave12::run_profile_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "data") {
        return wave12::run_data_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "calc") {
        return wave13::run_calc_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "worker") {
        return wave13::run_worker_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "law") {
        return wave13::run_law_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "scenario") {
        return wave13::run_scenario_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "evidence") {
        return wave13::run_evidence_cmd(&args[1..], stdin, stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "assurance") {
        return wave13::run_assurance_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "quickplay") {
        return wave13::run_quickplay_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "completion") {
        return wave13::run_completion_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "universe") {
        return wave13::run_universe_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "propulsion") {
        return wave13::run_propulsion_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "report") {
        return wave13::run_report_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "mission") {
        return wave15::run_mission_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "acoustics") {
        return wave15::run_acoustics_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "forensic") {
        return wave16::run_forensic_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "batch") {
        return wave17::run_batch_cmd(&args[1..], stdout, stderr);
    }
    if args.first().is_some_and(|arg| arg == "catalog") {
        return wave18::run_catalog_cmd(&args[1..], stdout, stderr);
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

pub(crate) fn open_regular_nonblock(source: &OsStr) -> io::Result<File> {
    let mut opts = std::fs::OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK on Darwin prevents blocking indefinitely if path is a FIFO.
        opts.custom_flags(0x0004);
    }
    #[cfg(all(
        target_os = "linux",
        any(
            target_arch = "x86_64",
            target_arch = "aarch64",
            target_arch = "x86",
            target_arch = "arm"
        )
    ))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK on Linux x86/ARM prevents blocking indefinitely if path is a FIFO.
        opts.custom_flags(0x0800);
    }
    let file = opts.open(source)?;
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path is not a regular file",
        ));
    }
    Ok(file)
}

fn read_prediction(source: &OsStr, stdin: &mut dyn Read) -> PredictionReport {
    if source == "-" {
        return read_bounded(stdin);
    }
    match open_regular_nonblock(source) {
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
        match open_regular_nonblock(source) {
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
        let mut design_opts = fart_services::designer::DesignerOptions::default();
        let mut raw_pos_and_wav = Vec::new();
        let mut k = 0usize;
        while k < rest.len() {
            match rest[k].to_str() {
                Some("--gas") => {
                    k += 1;
                    let Some(g) = rest.get(k).and_then(|v| v.to_str()) else {
                        return diagnostic(err, "bench design: --gas requires a profile name\n");
                    };
                    design_opts.gas_profile = Some(g.to_owned());
                }
                Some("--rh") => {
                    k += 1;
                    let Some(Ok(r)) = rest.get(k).and_then(|v| v.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(err, "bench design: --rh requires a finite number\n");
                    };
                    design_opts.relative_humidity = Some(r);
                }
                Some("--film-um") => {
                    k += 1;
                    let Some(Ok(h)) = rest.get(k).and_then(|v| v.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(
                            err,
                            "bench design: --film-um requires a finite number\n",
                        );
                    };
                    design_opts.film_thickness_um = h;
                }
                Some("--film-viscosity") => {
                    k += 1;
                    let Some(Ok(mu)) = rest.get(k).and_then(|v| v.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(
                            err,
                            "bench design: --film-viscosity requires a finite number\n",
                        );
                    };
                    design_opts.film_viscosity_pa_s = mu;
                }
                Some("--fletcher") => {
                    k += 1;
                    let Some(f) = rest.get(k).and_then(|v| v.to_str()) else {
                        return diagnostic(err, "bench design: --fletcher requires a class name\n");
                    };
                    design_opts.fletcher_class = f.to_owned();
                }
                Some("--legacy-sine") => design_opts.legacy_sine = true,
                _ => raw_pos_and_wav.push(rest[k].clone()),
            }
            k += 1;
        }
        let (fields, wav, force) = match parse_bench_wav_flags(&raw_pos_and_wav) {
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
            fart_services::designer::capture_with_options(settings, &design_opts),
            wav,
            force,
            out,
            err,
        );
    }
    if let [verb, rest @ ..] = args
        && verb == "sensitivity"
    {
        let mut observable = "clock-log".to_owned();
        let mut samples = 512usize;
        let mut seed = 777u64;
        let mut as_csv = false;
        let mut k = 0usize;
        while k < rest.len() {
            match rest[k].to_str() {
                Some("--observable") => {
                    k += 1;
                    let Some(o) = rest.get(k).and_then(|v| v.to_str()) else {
                        return diagnostic(
                            err,
                            "bench sensitivity: --observable requires a name\n",
                        );
                    };
                    observable = o.to_owned();
                }
                Some("--samples") => {
                    k += 1;
                    let Some(Ok(n)) = rest
                        .get(k)
                        .and_then(|v| v.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(
                            err,
                            "bench sensitivity: --samples requires an integer >= 16\n",
                        );
                    };
                    if n > 16_384 {
                        return diagnostic(
                            err,
                            "bench sensitivity: --samples must be in 16..=16384\n",
                        );
                    }
                    samples = n;
                }
                Some("--seed") => {
                    k += 1;
                    let Some(Ok(s)) = rest.get(k).and_then(|v| v.to_str()).map(str::parse::<u64>)
                    else {
                        return diagnostic(err, "bench sensitivity: --seed requires a u64\n");
                    };
                    seed = s;
                }
                Some("--format") => {
                    k += 1;
                    match rest.get(k).and_then(|v| v.to_str()) {
                        Some("csv") => as_csv = true,
                        Some("json") => as_csv = false,
                        _ => {
                            return diagnostic(
                                err,
                                "bench sensitivity: --format requires json|csv\n",
                            );
                        }
                    }
                }
                _ => {
                    return diagnostic(
                        err,
                        "usage: fart bench sensitivity [--observable clock-log|clock|onset|spl|flatus-sound-speed] [--samples N] [--seed U64] [--format json|csv]\n",
                    );
                }
            }
            k += 1;
        }
        let rendered = if as_csv {
            fart_services::bench::sobol_sensitivity_csv(&observable, samples, seed)
        } else {
            fart_services::bench::sobol_sensitivity_json(&observable, samples, seed)
                .map(|j| format!("{j}\n"))
        };
        return match rendered {
            Ok(doc) => output(doc.as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench sensitivity: {e}\n")),
        };
    }
    if let [verb, rest @ ..] = args
        && verb == "topography"
    {
        let mut nx_axial = 24usize;
        let mut nt_frames = 48usize;
        let mut cmap = "cividis".to_owned();
        let mut png: Option<OsString> = None;
        let mut force = false;
        let mut ascii = false;
        let mut k = 0usize;
        while k < rest.len() {
            match rest[k].to_str() {
                Some("--nx") => {
                    k += 1;
                    let Some(Ok(v)) = rest
                        .get(k)
                        .and_then(|s| s.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(err, "bench topography: --nx requires integer\n");
                    };
                    nx_axial = v;
                }
                Some("--nt") => {
                    k += 1;
                    let Some(Ok(v)) = rest
                        .get(k)
                        .and_then(|s| s.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(err, "bench topography: --nt requires integer\n");
                    };
                    nt_frames = v;
                }
                Some("--colormap") => {
                    k += 1;
                    let Some(c) = rest.get(k).and_then(|s| s.to_str()) else {
                        return diagnostic(err, "bench topography: --colormap requires name\n");
                    };
                    cmap = c.to_owned();
                }
                Some("--png") => {
                    k += 1;
                    let Some(p) = rest.get(k).filter(|p| is_valid_output_path(p.as_os_str()))
                    else {
                        return diagnostic(err, "bench topography: --png requires a valid path\n");
                    };
                    png = Some(p.clone());
                }
                Some("--force") => force = true,
                Some("--ascii") => ascii = true,
                _ => {
                    return diagnostic(
                        err,
                        "usage: fart bench topography [--nx N] [--nt N] [--colormap cividis|viridis|grayscale|high-contrast] [--png PATH] [--force] [--ascii]\n",
                    );
                }
            }
            k += 1;
        }
        let png_ref = png.as_deref().map(|p| (std::path::Path::new(p), force));
        return match fart_services::acoustics_lab::bench_topography_json(
            nx_axial, nt_frames, &cmap, png_ref, ascii,
        ) {
            Ok(j) => output(format!("{j}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench topography: {e}\n")),
        };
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
        let mut fields = Vec::new();
        let mut uncertainty: Option<&str> = None;
        let mut i = 0usize;
        while i < rest.len() {
            match rest[i].to_str() {
                Some("--uncertainty") => {
                    i += 1;
                    let Some(val) = rest.get(i).and_then(|s| s.to_str()) else {
                        return diagnostic(err, "bench solve: --uncertainty requires a duration\n");
                    };
                    if uncertainty.is_some() {
                        return diagnostic(err, "bench solve: duplicate --uncertainty option\n");
                    }
                    uncertainty = Some(val);
                }
                Some(s) => fields.push(s),
                None => return diagnostic(err, help::BENCH),
            }
            i += 1;
        }
        return match fart_services::bench_solve::solve_with_uncertainty(&fields, uncertainty) {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench solve: {e}\n")),
        };
    }
    if let [verb, rest @ ..] = args
        && verb == "bellows"
    {
        return bench_bellows(rest, out, err);
    }
    if let [verb, rest @ ..] = args
        && verb == "spectrum"
    {
        return bench_spectrum(rest, out, err);
    }
    if let [verb, rest @ ..] = args
        && verb == "fit"
    {
        let raw = match read_bounded_utf8_source(rest, input, 65_536) {
            Ok(s) => s,
            Err(e) => return diagnostic(err, &format!("bench fit: {e}\n")),
        };
        return match fart_services::bench::fit_four_clock_json(&raw) {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench fit: {e}\n")),
        };
    }
    if let [verb, rest @ ..] = args
        && verb == "worksheet"
    {
        let raw = match read_bounded_utf8_source(rest, input, 65_536) {
            Ok(s) => s,
            Err(e) => return diagnostic(err, &format!("bench worksheet: {e}\n")),
        };
        return match fart_services::worksheet::evaluate_worksheet_checked(&raw) {
            Ok((doc, all_passed)) => {
                let code = output(format!("{doc}\n").as_bytes(), out, err);
                if code != 0 {
                    return code;
                }
                if all_passed { 0 } else { 1 }
            }
            Err(e) => diagnostic(
                err,
                &format!(
                    "bench worksheet: {}\n",
                    fart_services::profiles::sanitize_token(&e)
                ),
            ),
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

fn read_bounded_utf8_source(
    args: &[OsString],
    stdin: &mut dyn Read,
    max_bytes: usize,
) -> Result<String, String> {
    let bytes = match args {
        [] => {
            let mut buf = Vec::new();
            stdin
                .take((max_bytes as u64) + 1)
                .read_to_end(&mut buf)
                .map_err(|e| format!("failed reading stdin: {e}"))?;
            buf
        }
        [path] => {
            let file = open_regular_nonblock(path.as_os_str())
                .map_err(|e| format!("cannot open regular input file: {e}"))?;
            let mut buf = Vec::new();
            file.take((max_bytes as u64) + 1)
                .read_to_end(&mut buf)
                .map_err(|e| format!("failed reading input file: {e}"))?;
            buf
        }
        _ => return Err("expected at most one JSON file path (or read stdin)".to_owned()),
    };
    if bytes.len() > max_bytes {
        return Err(format!("input exceeds {max_bytes} byte limit"));
    }
    String::from_utf8(bytes).map_err(|_| "input is not valid UTF-8".to_owned())
}

fn bench_bellows(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mut positional = Vec::new();
    let mut closure = "isothermal".to_owned();
    let mut trajectory = "cosine".to_owned();
    let mut compliance = 0.0_f64;
    let mut max_area: Option<f64> = None;
    let mut max_duration = 2.0_f64;
    let mut steps = 2000usize;
    let mut verify = false;
    let mut i = 0usize;
    while i < args.len() {
        let Some(tok) = args[i].to_str() else {
            return diagnostic(err, help::BENCH);
        };
        match tok {
            "--closure" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                    return diagnostic(
                        err,
                        "bench bellows: --closure requires isothermal|adiabatic\n",
                    );
                };
                closure = v.to_owned();
            }
            "--trajectory" => {
                i += 1;
                let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                    return diagnostic(
                        err,
                        "bench bellows: --trajectory requires rigid|linear|cosine\n",
                    );
                };
                trajectory = v.to_owned();
            }
            "--compliance" => {
                i += 1;
                let Some(v) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse().ok())
                else {
                    return diagnostic(
                        err,
                        "bench bellows: --compliance requires a finite number\n",
                    );
                };
                compliance = v;
            }
            "--max-area" => {
                i += 1;
                let Some(v) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse().ok())
                else {
                    return diagnostic(err, "bench bellows: --max-area requires a finite number\n");
                };
                max_area = Some(v);
            }
            "--max-duration" => {
                i += 1;
                let Some(v) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse().ok())
                else {
                    return diagnostic(
                        err,
                        "bench bellows: --max-duration requires a finite number\n",
                    );
                };
                max_duration = v;
            }
            "--steps" => {
                i += 1;
                let Some(v) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                    .filter(|n| (100..=50_000).contains(n))
                else {
                    return diagnostic(
                        err,
                        "bench bellows: --steps requires an integer in 100..=50000\n",
                    );
                };
                steps = v;
            }
            "--verify" => verify = true,
            other if other.starts_with("--") => {
                let bounded: String = other.chars().take(64).collect();
                return diagnostic(err, &format!("bench bellows: unknown option {bounded:?}\n"));
            }
            _ => positional.push(tok),
        }
        i += 1;
    }
    if positional.len() != 6 {
        return diagnostic(err, help::BENCH);
    }
    let mut vals = [0.0_f64; 6];
    for (slot, tok) in vals.iter_mut().zip(positional) {
        let Ok(x) = tok.parse::<f64>() else {
            return diagnostic(err, help::BENCH);
        };
        *slot = x;
    }
    let req = fart_services::bench::BellowsRequest {
        initial_volume_ml: vals[0],
        final_volume_ml: vals[1],
        squeeze_duration_s: vals[2],
        area_mm2: vals[3],
        compliance_mm2_per_kpa: compliance,
        max_area_mm2: max_area.unwrap_or(vals[3]),
        cd: vals[4],
        overpressure_pa: vals[5],
        closure,
        trajectory,
        max_duration_s: max_duration,
        steps,
        verify,
    };
    match fart_services::bench::bellows_report(&req) {
        Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
        Err(e) => diagnostic(err, &format!("bench bellows: {e}\n")),
    }
}

fn bench_spectrum(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    if let [flag, path] = args
        && flag == "--wav"
    {
        const MAX_WAV: u64 = 16 * 1024 * 1024;
        let file = match open_regular_nonblock(path.as_os_str()) {
            Ok(f) => f,
            Err(e) => return diagnostic(err, &format!("bench spectrum: {e}\n")),
        };
        if file.metadata().is_ok_and(|m| m.len() > MAX_WAV) {
            return diagnostic(err, "bench spectrum: WAV file exceeds 16 MiB limit\n");
        }
        let mut bytes = Vec::new();
        if let Err(e) = file.take(MAX_WAV + 1).read_to_end(&mut bytes) {
            return diagnostic(err, &format!("bench spectrum: {e}\n"));
        }
        if (bytes.len() as u64) > MAX_WAV {
            return diagnostic(err, "bench spectrum: WAV file exceeds 16 MiB limit\n");
        }
        return match fart_services::bench::spectrum_from_wav(&bytes) {
            Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
            Err(e) => diagnostic(err, &format!("bench spectrum: {e}\n")),
        };
    }
    if args.len() != 4 {
        return diagnostic(err, help::BENCH);
    }
    let mut vals = [0.0_f64; 4];
    for (slot, arg) in vals.iter_mut().zip(args) {
        let Some(x) = arg.to_str().and_then(|s| s.parse().ok()) else {
            return diagnostic(err, help::BENCH);
        };
        *slot = x;
    }
    match fart_services::bench::spectrum_from_bench(vals) {
        Ok(doc) => output(format!("{doc}\n").as_bytes(), out, err),
        Err(e) => diagnostic(err, &format!("bench spectrum: {e}\n")),
    }
}
