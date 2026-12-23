//! Native CLI adapter for `fart quick`:
//! One exceptional ordinary pfft over `ref:rp1:v1` with neutral source
//! morphology, transparent comic presets, read-only `HumorCue` (`--no-joke`),
//! procedural physical acoustics (two-mass valve + monopole + ITU-T H.872),
//! vacuum silence proof, and atomic no-clobber WAV output.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use fart_services::quick::{
    AcousticPreset, AudioRenderMode, QuickRunRequest, run_quick, write_wav_atomic,
};

use crate::{diagnostic, help, output};

pub(super) fn run_quick_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    let mut req = QuickRunRequest::default();
    let mut wav_path: Option<&OsStr> = None;
    let mut force = false;
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::QUICK.as_bytes(), stdout, stderr);
        } else if a == "--no-joke" {
            req.no_joke = true;
        } else if a == "--vacuum" {
            req.vacuum = true;
        } else if a == "--stereo" {
            req.stereo = true;
        } else if a == "--room" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            if raw.is_empty() {
                return diagnostic(stderr, "--room requires a room preset name\n");
            }
            req.room_preset = Some(raw.to_owned());
        } else if a == "--flyby" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(v) if v.is_finite() => req.flyby_speed_m_s = Some(v),
                _ => return diagnostic(stderr, "invalid --flyby; expected finite m/s\n"),
            }
        } else if a == "--azimuth-deg" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(v) if v.is_finite() && (-90.0..=90.0).contains(&v) => req.azimuth_deg = v,
                _ => {
                    return diagnostic(
                        stderr,
                        "invalid --azimuth-deg; expected finite degrees in -90..=90\n",
                    );
                }
            }
        } else if a == "--force" {
            force = true;
        } else if a == "--preset" || a == "--intensity" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match AcousticPreset::parse(raw) {
                Some(p) => req.preset = p,
                None => {
                    return diagnostic(
                        stderr,
                        "invalid preset; use reference, big-butt, small-butt, 1..5, whoopee, squeaker, tuba, wet-splutter, bubble-pop, rocket-blast, ghost-whisper, or machine-gun\n",
                    );
                }
            }
        } else if a == "--mode" {
            i += 1;
            match args.get(i).and_then(|v| v.to_str()) {
                Some("physical") => req.audio_mode = AudioRenderMode::PhysicalAcoustics,
                Some("diagnostic") => req.audio_mode = AudioRenderMode::DiagnosticSonification,
                _ => return diagnostic(stderr, "invalid --mode; use physical or diagnostic\n"),
            }
        } else if a == "--sample-rate" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<u32>() {
                Ok(sr) if (8_000..=96_000).contains(&sr) => req.sample_rate_hz = sr,
                _ => return diagnostic(stderr, "invalid --sample-rate; use 8000..96000\n"),
            }
        } else if a == "--distance" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(d) if d.is_finite() && d > 0.0 => req.observer_distance_m = d,
                _ => return diagnostic(stderr, "invalid --distance; expected positive metres\n"),
            }
        } else if a == "--wav" || a == "--output" {
            i += 1;
            let Some(p) = args
                .get(i)
                .map(OsString::as_os_str)
                .filter(|p| crate::is_valid_output_path(p))
            else {
                return diagnostic(stderr, "--wav requires a valid output file path\n");
            };
            wav_path = Some(p);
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
        } else if a == "--gas" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            if raw.is_empty() {
                return diagnostic(stderr, "--gas requires a gas profile preset name\n");
            }
            req.gas_profile = Some(raw.to_owned());
        } else if a == "--rh" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(phi) if phi.is_finite() && (0.0..=1.0).contains(&phi) => {
                    req.relative_humidity = Some(phi);
                }
                _ => return diagnostic(stderr, "invalid --rh; expected finite number in 0..=1\n"),
            }
        } else if a == "--film-um" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(h) if h.is_finite() && (0.0..=1000.0).contains(&h) => {
                    req.film_thickness_um = h;
                }
                _ => {
                    return diagnostic(
                        stderr,
                        "invalid --film-um; expected finite number in 0..=1000\n",
                    );
                }
            }
        } else if a == "--film-viscosity" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.parse::<f64>() {
                Ok(mu) if mu.is_finite() && (0.0..=10.0).contains(&mu) => {
                    req.film_viscosity_pa_s = mu;
                }
                _ => {
                    return diagnostic(
                        stderr,
                        "invalid --film-viscosity; expected finite Pa*s in 0..=10\n",
                    );
                }
            }
        } else if a == "--fletcher" {
            i += 1;
            let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
            match raw.to_ascii_lowercase().as_str() {
                "outward" | "inward" | "sideways" => req.fletcher_class = raw.to_owned(),
                _ => {
                    return diagnostic(
                        stderr,
                        "invalid --fletcher; use outward, inward, or sideways\n",
                    );
                }
            }
        } else if a == "--collapsible" {
            req.collapsible_outlet = true;
        } else if a == "--legacy-sine" {
            req.legacy_sine = true;
        } else {
            return diagnostic(
                stderr,
                "usage: fart quick [--preset NAME|1..5] [--mode physical|diagnostic] [--sample-rate hz] [--gas NAME] [--rh 0..1] [--film-um um] [--film-viscosity Pa*s] [--fletcher outward|inward|sideways] [--collapsible] [--legacy-sine] [--room NAME] [--flyby m/s] [--azimuth-deg deg] [--stereo] [--wav out.wav] [--force] [--no-joke] [--vacuum] [--distance m] [--format text|json]\n",
            );
        }
        i += 1;
    }

    let report = match run_quick(&req) {
        Ok(r) => r,
        Err(e) => return diagnostic(stderr, &format!("quick run failed: {e}\n")),
    };
    if let Some(path) = wav_path
        && let Err(e) = write_wav_atomic(Path::new(path), &report.wav_bytes, force)
    {
        return diagnostic(stderr, &format!("wav write failed: {e}\n"));
    }
    let body = if as_json {
        format!("{}\n", report.to_json())
    } else {
        report.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}
