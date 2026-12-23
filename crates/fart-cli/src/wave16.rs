//! CLI subcommand for Forensic Audio Lab (#109): `fart forensic <FILE.wav> ...`

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use fart_services::artifact::write_artifact_atomic;
use fart_services::forensic::{
    ForensicFormat, ForensicServiceConfig, MAX_FORENSIC_WAV_BYTES, analyze_forensic_wav_bytes,
};

use crate::{diagnostic, has_help_flag, help, is_valid_output_path, output};

pub(super) fn run_forensic_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::FORENSIC.as_bytes(), stdout, stderr);
    }

    let mut wav_path: Option<OsString> = None;
    let mut cfg = ForensicServiceConfig::default();
    let mut csv_out: Option<OsString> = None;
    let mut json_out: Option<OsString> = None;
    let mut force = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].to_str() {
            Some("--format") => {
                i += 1;
                let Some(fmt) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .and_then(ForensicFormat::parse)
                else {
                    return diagnostic(stderr, "forensic: --format requires text|json|sr\n");
                };
                cfg.format = fmt;
            }
            Some("--no-joke") => cfg.no_joke = true,
            Some("--seed") => {
                i += 1;
                let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<u64>)
                else {
                    return diagnostic(stderr, "forensic: --seed requires integer\n");
                };
                cfg.seed = v;
            }
            Some("--candidates") => {
                i += 1;
                let Some(Ok(v)) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .map(str::parse::<usize>)
                else {
                    return diagnostic(stderr, "forensic: --candidates requires integer 8..=96\n");
                };
                cfg.candidate_count = v;
            }
            Some("--csv") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "forensic: --csv requires valid output path\n");
                };
                csv_out = Some(p.clone());
            }
            Some("--json-out") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "forensic: --json-out requires valid output path\n");
                };
                json_out = Some(p.clone());
            }
            Some("--force") => force = true,
            Some(flag) if flag.starts_with('-') => {
                return diagnostic(stderr, &format!("forensic: unknown option `{flag}`\n"));
            }
            _ => {
                if wav_path.is_some() {
                    return diagnostic(stderr, "forensic: specify only one input WAV path\n");
                }
                wav_path = Some(args[i].clone());
            }
        }
        i += 1;
    }

    let Some(path) = wav_path else {
        return diagnostic(stderr, "usage: fart forensic <FILE.wav> [options]\n");
    };
    let file = match crate::open_regular_nonblock(path.as_os_str()) {
        Ok(f) => f,
        Err(e) => {
            return diagnostic(
                stderr,
                &format!("forensic: cannot open WAV file safely: {e}\n"),
            );
        }
    };
    let limit = MAX_FORENSIC_WAV_BYTES as u64;
    if file.metadata().is_ok_and(|m| m.len() > limit) {
        return diagnostic(
            stderr,
            &format!("forensic: WAV file exceeds {MAX_FORENSIC_WAV_BYTES} bytes\n"),
        );
    }
    let mut bytes = Vec::new();
    if let Err(e) = file.take(limit + 1).read_to_end(&mut bytes) {
        return diagnostic(stderr, &format!("forensic: read failed: {e}\n"));
    }
    if bytes.len() > MAX_FORENSIC_WAV_BYTES {
        return diagnostic(
            stderr,
            &format!("forensic: WAV file exceeds {MAX_FORENSIC_WAV_BYTES} bytes\n"),
        );
    }

    let res = match analyze_forensic_wav_bytes(&bytes, &cfg) {
        Ok(r) => r,
        Err(e) => return diagnostic(stderr, &format!("forensic: {e}\n")),
    };

    if let Some(p) = csv_out
        && let Err(e) = write_artifact_atomic(Path::new(&p), res.csv.as_bytes(), force)
    {
        return diagnostic(stderr, &format!("forensic --csv write failed: {e}\n"));
    }
    if let Some(p) = json_out
        && let Err(e) = write_artifact_atomic(Path::new(&p), res.json_string.as_bytes(), force)
    {
        return diagnostic(stderr, &format!("forensic --json-out write failed: {e}\n"));
    }

    output(res.rendered.as_bytes(), stdout, stderr)
}
