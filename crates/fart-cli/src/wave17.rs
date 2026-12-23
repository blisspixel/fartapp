//! CLI adapter for `fart batch` (#117): deterministic parallel physics batch
//! solver keyed by canonical `input_digest` with optional cache resume and tolerance stop.

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use fart_services::artifact::write_artifact_atomic;
use fart_services::batch::{
    BatchMode, BatchObservable, BatchRequest, BatchSampler, batch_report_json, parse_row_cache,
    run_batch_design, serialize_row_cache,
};

use crate::{diagnostic, has_help_flag, help, is_valid_output_path, output};

pub(super) fn run_batch_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if has_help_flag(args) {
        return output(help::BATCH.as_bytes(), stdout, stderr);
    }

    let mut req = BatchRequest::default();
    let mut cache_path: Option<OsString> = None;
    let mut out_path: Option<OsString> = None;
    let mut force = false;

    let mut i = 0usize;
    while i < args.len() {
        match args[i].to_str() {
            Some("--count") => {
                i += 1;
                let Some(Ok(v)) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .map(str::parse::<usize>)
                else {
                    return diagnostic(stderr, "batch: --count requires integer\n");
                };
                req.count = v;
            }
            Some("--sampler") => {
                i += 1;
                let Some(raw) = args.get(i).and_then(|s| s.to_str()) else {
                    return diagnostic(stderr, "batch: --sampler requires sobol|philox\n");
                };
                match BatchSampler::parse(raw) {
                    Ok(s) => req.sampler = s,
                    Err(e) => return diagnostic(stderr, &format!("batch: {e}\n")),
                }
            }
            Some("--observable") => {
                i += 1;
                let Some(raw) = args.get(i).and_then(|s| s.to_str()) else {
                    return diagnostic(stderr, "batch: --observable requires name\n");
                };
                match BatchObservable::parse(raw) {
                    Ok(o) => req.observable = o,
                    Err(e) => return diagnostic(stderr, &format!("batch: {e}\n")),
                }
            }
            Some("--mode") => {
                i += 1;
                let Some(raw) = args.get(i).and_then(|s| s.to_str()) else {
                    return diagnostic(stderr, "batch: --mode requires physics|full\n");
                };
                match BatchMode::parse(raw) {
                    Ok(m) => req.mode = m,
                    Err(e) => return diagnostic(stderr, &format!("batch: {e}\n")),
                }
            }
            Some("--seed") => {
                i += 1;
                let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<u64>)
                else {
                    return diagnostic(stderr, "batch: --seed requires u64\n");
                };
                req.seed = v;
            }
            Some("--threads") => {
                i += 1;
                let Some(Ok(v)) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .map(str::parse::<usize>)
                else {
                    return diagnostic(stderr, "batch: --threads requires integer 1..=32\n");
                };
                req.threads = v;
            }
            Some("--block-size") => {
                i += 1;
                let Some(Ok(v)) = args
                    .get(i)
                    .and_then(|s| s.to_str())
                    .map(str::parse::<usize>)
                else {
                    return diagnostic(stderr, "batch: --block-size requires integer >= 1\n");
                };
                req.block_size = v;
            }
            Some("--tolerance") => {
                i += 1;
                let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                else {
                    return diagnostic(stderr, "batch: --tolerance requires float in (0, 1)\n");
                };
                req.tolerance_rel = Some(v);
            }
            Some("--cache") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "batch: --cache requires valid path\n");
                };
                cache_path = Some(p.clone());
            }
            Some("--output") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "batch: --output requires valid path\n");
                };
                out_path = Some(p.clone());
            }
            Some("--force") => force = true,
            _ => {
                return diagnostic(
                    stderr,
                    "usage: fart batch [--count N] [--sampler sobol|philox] [--observable NAME] [--mode physics|full] [--seed U64] [--threads N] [--block-size N] [--tolerance F] [--cache PATH] [--output PATH] [--force]\n",
                );
            }
        }
        i += 1;
    }

    let mut cache = HashMap::new();
    let mut existing_regular_cache = false;
    if let Some(ref cp) = cache_path {
        let p = Path::new(cp);
        match std::fs::symlink_metadata(p) {
            Ok(meta) => {
                if meta.file_type().is_symlink() || !meta.is_file() {
                    return diagnostic(
                        stderr,
                        "batch: --cache path must be a regular non-symlink file\n",
                    );
                }
                existing_regular_cache = true;
                const MAX_CACHE: u64 = 64 * 1024 * 1024;
                let f = match crate::open_regular_nonblock(cp.as_os_str()) {
                    Ok(f) => f,
                    Err(e) => {
                        return diagnostic(
                            stderr,
                            &format!("batch: cannot open cache cleanly: {e}\n"),
                        );
                    }
                };
                let mut raw = String::new();
                if let Err(e) = f.take(MAX_CACHE + 1).read_to_string(&mut raw) {
                    return diagnostic(stderr, &format!("batch: cache read failed: {e}\n"));
                }
                if raw.len() as u64 > MAX_CACHE {
                    return diagnostic(stderr, "batch: cache exceeds 64 MiB limit\n");
                }
                match parse_row_cache(&raw) {
                    Ok(parsed) => cache = parsed,
                    Err(e) => return diagnostic(stderr, &format!("batch: {e}\n")),
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                return diagnostic(stderr, &format!("batch: cannot inspect cache path: {e}\n"));
            }
        }
    }

    let report = match run_batch_design(&req, &mut cache) {
        Ok(r) => r,
        Err(e) => return diagnostic(stderr, &format!("batch: {e}\n")),
    };
    let rendered = format!("{}\n", batch_report_json(&report));

    if let Some(ref cp) = cache_path {
        let p = Path::new(cp);
        if let Ok(meta) = std::fs::symlink_metadata(p)
            && (meta.file_type().is_symlink() || !meta.is_file())
        {
            return diagnostic(
                stderr,
                "batch: refusing to replace non-regular --cache path\n",
            );
        }
        let text = serialize_row_cache(&cache);
        if let Err(e) = write_artifact_atomic(p, text.as_bytes(), force || existing_regular_cache) {
            return diagnostic(stderr, &format!("batch --cache save failed: {e}\n"));
        }
    }
    if let Some(ref op) = out_path
        && let Err(e) = write_artifact_atomic(Path::new(op), rendered.as_bytes(), force)
    {
        return diagnostic(stderr, &format!("batch --output write failed: {e}\n"));
    }
    output(rendered.as_bytes(), stdout, stderr)
}
