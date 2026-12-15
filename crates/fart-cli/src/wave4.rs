//! Native CLI adapter for certified `.fart` case archives:
//! `fart archive {capture,inspect,verify,replay,migrate,export}`.

use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::path::Path;

use fart_services::archive::{
    FartArchive, MAX_ARCHIVE_BYTES, RecordingPolicy, capture_walk_report_archive,
    migrate_legacy_evidence,
};
use fart_services::walk::simulate_walk;
use fart_services::{InputFailure, MAX_INPUT_BYTES};

use crate::{diagnostic, help, output, read_bounded_bytes};

pub(super) fn run_archive(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::ARCHIVE.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    match op {
        "capture" => run_capture(&args[1..], stdin, stdout, stderr),
        "inspect" | "verify" | "replay" => run_read_op(op, &args[1..], stdin, stdout, stderr),
        "migrate" => run_migrate(&args[1..], stdin, stdout, stderr),
        "export" => run_export(&args[1..], stdin, stdout, stderr),
        _ => diagnostic(
            stderr,
            "usage: fart archive <capture|inspect|verify|replay|migrate|export> ...\n",
        ),
    }
}

fn run_capture(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut source: Option<&OsStr> = None;
    let mut dest: Option<&OsStr> = None;
    let mut policy = RecordingPolicy::FullReconstruction;
    let mut force = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::ARCHIVE.as_bytes(), stdout, stderr);
        } else if a == "--output" {
            i += 1;
            let Some(p) = args
                .get(i)
                .map(OsString::as_os_str)
                .filter(|p| crate::is_valid_output_path(p))
            else {
                return diagnostic(stderr, "--output requires a file path\n");
            };
            if dest.is_some() {
                return diagnostic(stderr, "duplicate --output option\n");
            }
            dest = Some(p);
        } else if a == "--policy" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            policy = match RecordingPolicy::parse(raw) {
                Ok(p) => p,
                Err(_) => {
                    return diagnostic(
                        stderr,
                        "invalid --policy; use witness-only or full-reconstruction\n",
                    );
                }
            };
        } else if a == "--force" {
            force = true;
        } else if a.starts_with('-') && a != "-" {
            return diagnostic(stderr, "unknown option for archive capture\n");
        } else if source.is_none() {
            source = Some(args[i].as_os_str());
        } else {
            return diagnostic(stderr, "unexpected extra argument for archive capture\n");
        }
        i += 1;
    }
    let (Some(src), Some(out_path)) = (source, dest) else {
        return diagnostic(
            stderr,
            "usage: fart archive capture <case.json|-> --output <out.fart> [--policy witness-only|full-reconstruction] [--force]\n",
        );
    };
    let bytes = match read_bounded_bytes(src, stdin, MAX_INPUT_BYTES) {
        Ok(b) => b,
        Err(_) => return diagnostic(stderr, "archive capture could not read case input\n"),
    };
    let report = simulate_walk(&bytes);
    if !report.is_predicted() {
        return diagnostic(stderr, &report.to_text());
    }
    let archive = match capture_walk_report_archive(&report.to_json(), policy) {
        Ok(a) => a,
        Err(e) => return diagnostic(stderr, &format!("archive build failed: {e}\n")),
    };
    if let Err(e) = archive.write_atomic(Path::new(out_path), force, || false) {
        return diagnostic(stderr, &format!("archive write failed: {e}\n"));
    }
    let summary = archive.summarize();
    output(
        format!("{}\n", summary.to_status_json("captured")).as_bytes(),
        stdout,
        stderr,
    )
}

fn run_read_op(
    op: &str,
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if crate::has_help_flag(args) {
        return output(help::ARCHIVE.as_bytes(), stdout, stderr);
    }
    if args.len() != 1 {
        return diagnostic(
            stderr,
            "usage: fart archive <inspect|verify|replay> <file.fart|->\n",
        );
    }
    let bytes = match read_bounded_bytes(args[0].as_os_str(), stdin, MAX_ARCHIVE_BYTES) {
        Ok(b) => b,
        Err(InputFailure::NotFound) => return diagnostic(stderr, "archive file not found\n"),
        Err(InputFailure::TooLarge) => return diagnostic(stderr, "archive exceeds 16 MiB bound\n"),
        Err(_) => return diagnostic(stderr, "archive read failed\n"),
    };
    let archive = match FartArchive::from_bytes(&bytes) {
        Ok(a) => a,
        Err(e) => return diagnostic(stderr, &format!("archive {op} failed: {e}\n")),
    };
    let s = archive.summarize();
    output(
        format!("{}\n", s.to_operation_json(op)).as_bytes(),
        stdout,
        stderr,
    )
}

fn parse_io_flags<'a>(
    args: &'a [OsString],
) -> Result<(&'a OsString, &'a OsString, bool), &'static str> {
    let mut input: Option<&'a OsString> = None;
    let mut out: Option<&'a OsString> = None;
    let mut force = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].to_str() {
            Some("--output") => {
                i += 1;
                let Some(path) = args
                    .get(i)
                    .filter(|p| crate::is_valid_output_path(p.as_os_str()))
                else {
                    return Err("invalid_output");
                };
                if out.is_some() {
                    return Err("duplicate_output");
                }
                out = Some(path);
            }
            Some("--force") => force = true,
            _ if input.is_none() => input = Some(&args[i]),
            _ => return Err("unexpected_arg"),
        }
        i += 1;
    }
    match (input, out) {
        (Some(inp), Some(dest)) => Ok((inp, dest, force)),
        _ => Err("missing_args"),
    }
}

fn run_migrate(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if crate::has_help_flag(args) {
        return output(help::ARCHIVE.as_bytes(), stdout, stderr);
    }
    let Ok((src, dest, force)) = parse_io_flags(args) else {
        return diagnostic(
            stderr,
            "usage: fart archive migrate <legacy.fartevidence|-> --output <out.fart> [--force]\n",
        );
    };
    let bytes = match read_bounded_bytes(src.as_os_str(), stdin, MAX_ARCHIVE_BYTES) {
        Ok(b) => b,
        Err(_) => return diagnostic(stderr, "archive migrate could not read source\n"),
    };
    let migrated = match migrate_legacy_evidence(&bytes) {
        Ok(a) => a,
        Err(e) => return diagnostic(stderr, &format!("archive migrate failed: {e}\n")),
    };
    if let Err(e) = migrated.write_atomic(Path::new(dest), force, || false) {
        return diagnostic(stderr, &format!("archive migrate write failed: {e}\n"));
    }
    output(
        format!("{}\n", migrated.to_migrated_json()).as_bytes(),
        stdout,
        stderr,
    )
}

fn run_export(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if crate::has_help_flag(args) {
        return output(help::ARCHIVE.as_bytes(), stdout, stderr);
    }
    let Ok((src, dest, force)) = parse_io_flags(args) else {
        return diagnostic(
            stderr,
            "usage: fart archive export <in.fart|-> --output <privacy-safe.fart> [--force]\n",
        );
    };
    let bytes = match read_bounded_bytes(src.as_os_str(), stdin, MAX_ARCHIVE_BYTES) {
        Ok(b) => b,
        Err(_) => return diagnostic(stderr, "archive export could not read source\n"),
    };
    let archive = match FartArchive::from_bytes(&bytes) {
        Ok(a) => a,
        Err(e) => return diagnostic(stderr, &format!("archive export failed: {e}\n")),
    };
    let safe = match archive.export_privacy_safe() {
        Ok(a) => a,
        Err(e) => return diagnostic(stderr, &format!("archive export failed: {e}\n")),
    };
    if let Err(e) = safe.write_atomic(Path::new(dest), force, || false) {
        return diagnostic(stderr, &format!("archive export write failed: {e}\n"));
    }
    output(
        format!("{}\n", safe.to_exported_json()).as_bytes(),
        stdout,
        stderr,
    )
}
