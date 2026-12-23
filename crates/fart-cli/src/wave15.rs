//! CLI subcommands for Wave 15 / Wave C1:
//! - `fart mission <list|escape-earth|run>` (#103, #104)
//! - `fart acoustics <array|map|planetary|hrtf>` (#106)

use std::ffi::OsString;
use std::io::Write;
use std::path::Path;

use fart_services::acoustics_lab::{
    MAX_SOFA_JSON_BYTES, acoustics_array_json, acoustics_hrtf_json, acoustics_map_json,
    acoustics_planetary_json,
};
use fart_services::missions::{
    EscapeEarthConfig, MissionFormat, mission_list, render_escape_earth, render_what_if,
};

use crate::{diagnostic, has_help_flag, help, is_valid_output_path, output};

fn parse_format_and_no_joke(
    args: &[OsString],
    idx: &mut usize,
) -> Result<Option<MissionFormat>, ()> {
    if args[*idx] == "--format" {
        *idx += 1;
        let fmt = match args.get(*idx).and_then(|v| v.to_str()) {
            Some("json") => MissionFormat::Json,
            Some("text") => MissionFormat::Text,
            Some("sr") | Some("screen-reader") => MissionFormat::ScreenReader,
            _ => return Err(()),
        };
        Ok(Some(fmt))
    } else {
        Ok(None)
    }
}

pub(super) fn run_mission_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::MISSION.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => {
            let mut fmt = MissionFormat::Text;
            let mut i = 1;
            while i < args.len() {
                if let Ok(Some(f)) = parse_format_and_no_joke(args, &mut i) {
                    fmt = f;
                } else {
                    return diagnostic(
                        stderr,
                        "usage: fart mission list [--format text|json|sr]\n",
                    );
                }
                i += 1;
            }
            output(
                format!("{}\n", mission_list(fmt)).as_bytes(),
                stdout,
                stderr,
            )
        }
        Some("escape-earth") => run_escape_earth_cmd(&args[1..], stdout, stderr),
        Some("run") => run_what_if_cmd(&args[1..], stdout, stderr),
        _ => diagnostic(stderr, "usage: fart mission <list|escape-earth|run> ...\n"),
    }
}

fn run_escape_earth_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut cfg = EscapeEarthConfig::default();
    let mut fmt = MissionFormat::Json;
    let mut no_joke = false;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "--variant" {
            i += 1;
            let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(stderr, "mission escape-earth: --variant requires a name\n");
            };
            match EscapeEarthConfig::from_variant(v) {
                Ok(c) => cfg = c,
                Err(e) => return diagnostic(stderr, &format!("mission escape-earth: {e}\n")),
            }
        } else if a == "--origin" {
            i += 1;
            let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(stderr, "mission escape-earth: --origin requires a body\n");
            };
            cfg.origin = v.to_owned();
        } else if a == "--target" {
            i += 1;
            let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --target requires orbit|escape\n",
                );
            };
            cfg.target_mode = v.to_owned();
        } else if a == "--gas" {
            i += 1;
            let Some(v) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --gas requires a composition\n",
                );
            };
            cfg.composition = v.to_owned();
        } else if a == "--temp" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --temp requires Kelvin number\n",
                );
            };
            cfg.source_temperature_k = v;
        } else if a == "--pressure" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --pressure requires Pa number\n",
                );
            };
            cfg.source_pressure_pa = v;
        } else if a == "--ambient" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --ambient requires Pa number\n",
                );
            };
            cfg.ambient_pressure_pa = v;
        } else if a == "--area-ratio" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --area-ratio requires a number\n",
                );
            };
            cfg.nozzle_area_ratio = v;
        } else if a == "--stages" {
            i += 1;
            let Some(Ok(v)) = args
                .get(i)
                .and_then(|s| s.to_str())
                .map(str::parse::<usize>)
            else {
                return diagnostic(stderr, "mission escape-earth: --stages requires 1..=6\n");
            };
            cfg.stages = v;
        } else if a == "--eps" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --eps requires structural ratio\n",
                );
            };
            cfg.structural_ratio_eps = v;
        } else if a == "--dt" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(stderr, "mission escape-earth: --dt requires seconds\n");
            };
            cfg.dt_s = v;
        } else if a == "--payload" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(stderr, "mission escape-earth: --payload requires kg\n");
            };
            cfg.payload_mass_kg = v;
        } else if a == "--predict" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(
                    stderr,
                    "mission escape-earth: --predict requires kg estimate\n",
                );
            };
            cfg.predict_mass_kg = Some(v);
        } else if a == "--no-joke" {
            no_joke = true;
        } else if let Ok(Some(f)) = parse_format_and_no_joke(args, &mut i) {
            fmt = f;
        } else {
            return diagnostic(
                stderr,
                "unexpected argument for fart mission escape-earth\n",
            );
        }
        i += 1;
    }
    match render_escape_earth(&cfg, fmt, no_joke) {
        Ok(s) => output(format!("{s}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("mission escape-earth: {e}\n")),
    }
}

fn run_what_if_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let Some(id) = args.first().and_then(|s| s.to_str()) else {
        return diagnostic(
            stderr,
            "usage: fart mission run <containment|15kt|planet-binding> ...\n",
        );
    };
    let mut fmt = MissionFormat::Json;
    let mut no_joke = false;
    let mut predict: Option<f64> = None;
    let mut body: Option<String> = None;
    let mut pressure: Option<f64> = None;
    let mut i = 1usize;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "--no-joke" {
            no_joke = true;
        } else if a == "--predict" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(stderr, "mission run: --predict requires a number\n");
            };
            predict = Some(v);
        } else if a == "--body" {
            i += 1;
            let Some(b) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(stderr, "mission run: --body requires a name\n");
            };
            body = Some(b.to_owned());
        } else if a == "--pressure" {
            i += 1;
            let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>) else {
                return diagnostic(stderr, "mission run: --pressure requires Pa\n");
            };
            pressure = Some(v);
        } else if let Ok(Some(f)) = parse_format_and_no_joke(args, &mut i) {
            fmt = f;
        } else {
            return diagnostic(stderr, "unexpected argument for fart mission run\n");
        }
        i += 1;
    }
    match render_what_if(id, fmt, no_joke, predict, body.as_deref(), pressure) {
        Ok(s) => output(format!("{s}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("mission run: {e}\n")),
    }
}

pub(super) fn run_acoustics_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::ACOUSTICS.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("array") => {
            let mut freq_hz = 2_000.0_f64;
            let mut dipole_x = 0.0_f64;
            let mut src_x = 0.15_f64;
            let mut src_y = -0.10_f64;
            let mut cmap = "viridis".to_owned();
            let mut png: Option<OsString> = None;
            let mut force = false;
            let mut ascii = false;
            let mut i = 1usize;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--freq" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics array: --freq requires Hz\n");
                    };
                    freq_hz = v;
                } else if a == "--dipole-x" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics array: --dipole-x requires N\n");
                    };
                    dipole_x = v;
                } else if a == "--x" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics array: --x requires m\n");
                    };
                    src_x = v;
                } else if a == "--y" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics array: --y requires m\n");
                    };
                    src_y = v;
                } else if a == "--colormap" {
                    i += 1;
                    let Some(c) = args.get(i).and_then(|s| s.to_str()) else {
                        return diagnostic(stderr, "acoustics array: --colormap requires a name\n");
                    };
                    cmap = c.to_owned();
                } else if a == "--png" {
                    i += 1;
                    let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str()))
                    else {
                        return diagnostic(
                            stderr,
                            "acoustics array: --png requires a valid path\n",
                        );
                    };
                    png = Some(p.clone());
                } else if a == "--force" {
                    force = true;
                } else if a == "--ascii" {
                    ascii = true;
                } else {
                    return diagnostic(stderr, "unexpected argument for fart acoustics array\n");
                }
                i += 1;
            }
            let png_ref = png.as_deref().map(|p| (Path::new(p), force));
            match acoustics_array_json([src_x, src_y], freq_hz, dipole_x, &cmap, png_ref, ascii) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("acoustics array: {e}\n")),
            }
        }
        Some("map") => {
            let mut world = "earth-standard".to_owned();
            let mut band_hz = 500.0_f64;
            let mut grid_n = 48usize;
            let mut cmap = "cividis".to_owned();
            let mut png: Option<OsString> = None;
            let mut force = false;
            let mut ascii = false;
            let mut i = 1usize;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--world" {
                    i += 1;
                    let Some(w) = args.get(i).and_then(|s| s.to_str()) else {
                        return diagnostic(stderr, "acoustics map: --world requires a world ID\n");
                    };
                    world = w.to_owned();
                } else if a == "--band-hz" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics map: --band-hz requires Hz\n");
                    };
                    band_hz = v;
                } else if a == "--grid" {
                    i += 1;
                    let Some(Ok(v)) = args
                        .get(i)
                        .and_then(|s| s.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(stderr, "acoustics map: --grid requires integer\n");
                    };
                    grid_n = v;
                } else if a == "--colormap" {
                    i += 1;
                    let Some(c) = args.get(i).and_then(|s| s.to_str()) else {
                        return diagnostic(stderr, "acoustics map: --colormap requires name\n");
                    };
                    cmap = c.to_owned();
                } else if a == "--png" {
                    i += 1;
                    let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str()))
                    else {
                        return diagnostic(stderr, "acoustics map: --png requires a valid path\n");
                    };
                    png = Some(p.clone());
                } else if a == "--force" {
                    force = true;
                } else if a == "--ascii" {
                    ascii = true;
                } else {
                    return diagnostic(stderr, "unexpected argument for fart acoustics map\n");
                }
                i += 1;
            }
            let png_ref = png.as_deref().map(|p| (Path::new(p), force));
            match acoustics_map_json(&world, band_hz, grid_n, &cmap, png_ref, ascii) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("acoustics map: {e}\n")),
            }
        }
        Some("planetary") => {
            let mut world = "mars-jezero".to_owned();
            let mut freq_hz = 240.0_f64;
            let mut distance_m = 10.0_f64;
            let mut i = 1usize;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--world" {
                    i += 1;
                    let Some(w) = args.get(i).and_then(|s| s.to_str()) else {
                        return diagnostic(stderr, "acoustics planetary: --world requires ID\n");
                    };
                    world = w.to_owned();
                } else if a == "--freq" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics planetary: --freq requires Hz\n");
                    };
                    freq_hz = v;
                } else if a == "--distance" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics planetary: --distance requires m\n");
                    };
                    distance_m = v;
                } else {
                    return diagnostic(
                        stderr,
                        "unexpected argument for fart acoustics planetary\n",
                    );
                }
                i += 1;
            }
            match acoustics_planetary_json(&world, freq_hz, distance_m) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("acoustics planetary: {e}\n")),
            }
        }
        Some("hrtf") => {
            let mut sofa_path: Option<OsString> = None;
            let mut use_builtin = false;
            let mut az = 90.0_f64;
            let mut el = 0.0_f64;
            let mut i = 1usize;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--sofa" {
                    i += 1;
                    let Some(p) = args.get(i) else {
                        return diagnostic(
                            stderr,
                            "acoustics hrtf: --sofa requires JSON file path\n",
                        );
                    };
                    sofa_path = Some(p.clone());
                } else if a == "--builtin" {
                    use_builtin = true;
                } else if a == "--azimuth" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(stderr, "acoustics hrtf: --azimuth requires degrees\n");
                    };
                    az = v;
                } else if a == "--elevation" {
                    i += 1;
                    let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                    else {
                        return diagnostic(
                            stderr,
                            "acoustics hrtf: --elevation requires degrees\n",
                        );
                    };
                    el = v;
                } else {
                    return diagnostic(stderr, "unexpected argument for fart acoustics hrtf\n");
                }
                i += 1;
            }
            let sofa_raw = if let Some(p) = sofa_path {
                use std::io::Read as _;
                let file = match crate::open_regular_nonblock(p.as_os_str()) {
                    Ok(f) => f,
                    Err(e) => {
                        return diagnostic(
                            stderr,
                            &format!("acoustics hrtf: cannot open SOFA file cleanly: {e}\n"),
                        );
                    }
                };
                let limit = MAX_SOFA_JSON_BYTES;
                let mut buf = String::new();
                if let Err(e) = file.take(limit as u64 + 1).read_to_string(&mut buf) {
                    return diagnostic(stderr, &format!("acoustics hrtf: read failed: {e}\n"));
                }
                if buf.len() > limit {
                    return diagnostic(
                        stderr,
                        &format!("acoustics hrtf: SOFA file exceeds {limit} bytes\n"),
                    );
                }
                Some(buf)
            } else {
                None
            };
            match acoustics_hrtf_json(sofa_raw.as_deref(), use_builtin, az, el) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("acoustics hrtf: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart acoustics <array|map|planetary|hrtf> ...\n",
        ),
    }
}
