//! Native CLI adapters for Wave 8:
//! `fart artifact <plumeprint|grow|verify|compare>` and `fart card <witness|ledger|boundary|postcard>`.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use fart_services::artifact::{
    ExportCardKind, build_plumeprint, compare_fartflakes_json, export_ascii_stl, export_glb,
    export_orthographic_svg, grow_fartflake, render_export_card, write_artifact_atomic,
};
use fart_services::quick::AcousticPreset;

use crate::{diagnostic, help, output};

pub(super) fn run_artifact_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::ARTIFACT.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    let mut preset = AcousticPreset::ReferencePfft;
    let mut preset_b = AcousticPreset::BigButt;
    let mut other_set = false;
    let mut flat = false;
    let mut format = "json".to_owned();
    let mut format_set = false;
    let mut out_path: Option<&OsStr> = None;
    let mut force = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::ARTIFACT.as_bytes(), stdout, stderr);
        } else if a == "--preset" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(AcousticPreset::parse)
            {
                Some(p) => preset = p,
                None => return diagnostic(stderr, "invalid --preset for artifact\n"),
            }
        } else if a == "--other" {
            other_set = true;
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(AcousticPreset::parse)
            {
                Some(p) => preset_b = p,
                None => return diagnostic(stderr, "invalid --other preset for artifact compare\n"),
            }
        } else if a == "--flat" {
            flat = true;
        } else if a == "--format" {
            format_set = true;
            i += 1;
            format = args
                .get(i)
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_owned();
        } else if let Some(v) = a.strip_prefix("--format=") {
            format_set = true;
            format = v.to_owned();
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
        } else {
            return diagnostic(stderr, "unexpected argument for fart artifact\n");
        }
        i += 1;
    }

    match op {
        "plumeprint" => {
            if other_set || flat {
                return diagnostic(
                    stderr,
                    "fart artifact plumeprint does not accept --other or --flat\n",
                );
            }
            let p = match build_plumeprint(preset) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("plumeprint failed: {e}\n")),
            };
            let export_bytes: Vec<u8> = match format.as_str() {
                "json" => format!("{}\n", p.to_json()).into_bytes(),
                "svg" => format!("{}\n", p.svg).into_bytes(),
                "text" => p.terminal_glyph.as_bytes().to_vec(),
                _ => return diagnostic(stderr, "invalid --format; use text, json, or svg\n"),
            };
            if let Some(dest) = out_path {
                let dest_is_svg = Path::new(dest)
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
                let to_write = if format == "json" && dest_is_svg {
                    p.svg.as_bytes()
                } else {
                    export_bytes.as_slice()
                };
                if let Err(e) = write_artifact_atomic(Path::new(dest), to_write, force) {
                    return diagnostic(stderr, &format!("artifact write failed: {e}\n"));
                }
                if format == "svg" {
                    return output(format!("{}\n", p.to_json()).as_bytes(), stdout, stderr);
                }
            }
            output(&export_bytes, stdout, stderr)
        }
        "grow" | "verify" => {
            if other_set {
                return diagnostic(
                    stderr,
                    "fart artifact grow/verify does not accept --other\n",
                );
            }
            if op == "verify" && (out_path.is_some() || force) {
                return diagnostic(
                    stderr,
                    "fart artifact verify is read-only; use grow to write files\n",
                );
            }
            let m = match grow_fartflake(preset, flat) {
                Ok(v) => v,
                Err(e) => return diagnostic(stderr, &format!("fartflake failed: {e}\n")),
            };
            let export_bytes: Vec<u8> = match format.as_str() {
                "stl" => export_ascii_stl(&m).into_bytes(),
                "glb" => export_glb(&m),
                "svg" => export_orthographic_svg(&m).into_bytes(),
                "json" => format!("{}\n", m.to_json()).into_bytes(),
                _ => return diagnostic(stderr, "invalid --format; use json, svg, stl, or glb\n"),
            };
            if let Some(dest) = out_path {
                if let Err(e) = write_artifact_atomic(Path::new(dest), &export_bytes, force) {
                    return diagnostic(stderr, &format!("artifact write failed: {e}\n"));
                }
                return output(format!("{}\n", m.to_json()).as_bytes(), stdout, stderr);
            }
            if format == "glb" {
                return output(format!("{}\n", m.to_json()).as_bytes(), stdout, stderr);
            }
            output(&export_bytes, stdout, stderr)
        }
        "compare" => {
            if out_path.is_some() || force || flat || format_set {
                return diagnostic(
                    stderr,
                    "fart artifact compare only accepts --preset and --other\n",
                );
            }
            match compare_fartflakes_json(preset, preset_b) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("artifact compare failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart artifact <plumeprint|grow|verify|compare> ...\n",
        ),
    }
}

pub(super) fn run_card_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::CARD.as_bytes(), stdout, stderr);
    }
    let Some(kind) = args[0].to_str().and_then(ExportCardKind::parse) else {
        return diagnostic(
            stderr,
            "usage: fart card <witness|ledger|boundary|postcard> ...\n",
        );
    };
    let mut preset = AcousticPreset::ReferencePfft;
    let mut format = "json".to_owned();
    let mut out_path: Option<&OsStr> = None;
    let mut force = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::CARD.as_bytes(), stdout, stderr);
        } else if a == "--preset" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(AcousticPreset::parse)
            {
                Some(p) => preset = p,
                None => return diagnostic(stderr, "invalid --preset for card\n"),
            }
        } else if a == "--format" {
            i += 1;
            format = args
                .get(i)
                .and_then(|v| v.to_str())
                .unwrap_or("")
                .to_owned();
        } else if let Some(v) = a.strip_prefix("--format=") {
            format = v.to_owned();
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
        } else {
            return diagnostic(stderr, "unexpected argument for fart card\n");
        }
        i += 1;
    }
    let card = match render_export_card(kind, preset) {
        Ok(c) => c,
        Err(e) => return diagnostic(stderr, &format!("card failed: {e}\n")),
    };
    let export_bytes: Vec<u8> = match format.as_str() {
        "json" => format!("{}\n", card.to_json()).into_bytes(),
        "svg" => format!("{}\n", card.svg).into_bytes(),
        "text" => format!("{}\n", card.alt_text).into_bytes(),
        _ => return diagnostic(stderr, "invalid --format; use text, json, or svg\n"),
    };
    if let Some(dest) = out_path {
        let dest_is_svg = Path::new(dest)
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("svg"));
        let to_write = if format == "json" && dest_is_svg {
            card.svg.as_bytes()
        } else {
            export_bytes.as_slice()
        };
        if let Err(e) = write_artifact_atomic(Path::new(dest), to_write, force) {
            return diagnostic(stderr, &format!("card write failed: {e}\n"));
        }
        if format == "svg" {
            return output(format!("{}\n", card.to_json()).as_bytes(), stdout, stderr);
        }
    }
    output(&export_bytes, stdout, stderr)
}
