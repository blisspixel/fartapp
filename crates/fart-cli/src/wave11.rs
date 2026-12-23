//! Native CLI adapters for Wave 11:
//! `fart enclosure` (3.0 Native Reference Enclosure bridge) and
//! `fart expand` (Multiphase/Underwater bubbles, 8-layer chemistry/hazard,
//! 8 universal/extreme packs, G5 Consortium, and Apocalypse Mode).

use std::ffi::OsString;
use std::io::Write;

use fart_gdext::{AutomationAction, EnclosureMode, NativeEnclosureBridge};
use fart_services::expansions::{
    apocalypse_budget_json, bubble_json, chemistry_hazard_json, extreme_pack_json,
    parker_wind_json, rarefied_pack_json, run_g5_consortium_json, strong_gravity_pack_json,
};

use crate::{diagnostic, help, output};

pub(super) fn run_enclosure_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::ENCLOSURE.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    let mut mode = EnclosureMode::ReferenceEnclosure;
    let mut automate = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "--mode" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(EnclosureMode::parse)
            {
                Some(m) => mode = m,
                None => {
                    return diagnostic(
                        stderr,
                        "invalid --mode; use reference, tiled-chamber, no-occurrence, chill, broadcast, freestyle, or campaign\n",
                    );
                }
            }
        } else if a == "--automate" {
            automate = true;
        } else {
            return diagnostic(stderr, "unexpected argument for fart enclosure\n");
        }
        i += 1;
    }

    let mut bridge = NativeEnclosureBridge::new(mode, automate || op == "automate");
    let frame = match op {
        "inspect" => bridge.render_frame(),
        "automate" => bridge
            .apply_automation(AutomationAction::TriggerDischarge)
            .map_err(str::to_owned),
        _ => {
            return diagnostic(
                stderr,
                "usage: fart enclosure <inspect|automate> [--mode ...]\n",
            );
        }
    };
    match frame {
        Ok(f) => output(
            format!("{}\n", NativeEnclosureBridge::frame_to_json(&f)).as_bytes(),
            stdout,
            stderr,
        ),
        Err(e) => diagnostic(stderr, &format!("enclosure failed: {e}\n")),
    }
}

pub(super) fn run_expand_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::EXPAND.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("bubble") => {
            let r_mm = if args.len() == 1 {
                2.0
            } else if args.len() == 3 && args[1] == "--radius-mm" {
                let Some(v) = args[2].to_str().and_then(|s| s.parse::<f64>().ok()) else {
                    return diagnostic(stderr, "invalid --radius-mm for fart expand bubble\n");
                };
                v
            } else {
                return diagnostic(stderr, "usage: fart expand bubble [--radius-mm <f64>]\n");
            };
            match bubble_json(r_mm) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("bubble failed: {e}\n")),
            }
        }
        Some("chemistry") => {
            let mut odor = 0.05_f64;
            let mut hazard = 0.0_f64;
            let mut i = 1;
            while i < args.len() {
                match args[i].to_str() {
                    Some("--odor-ppm") => {
                        i += 1;
                        let Some(v) = args
                            .get(i)
                            .and_then(|v| v.to_str())
                            .and_then(|v| v.parse().ok())
                        else {
                            return diagnostic(
                                stderr,
                                "invalid --odor-ppm for fart expand chemistry\n",
                            );
                        };
                        odor = v;
                    }
                    Some("--hazard-ppm") => {
                        i += 1;
                        let Some(v) = args
                            .get(i)
                            .and_then(|v| v.to_str())
                            .and_then(|v| v.parse().ok())
                        else {
                            return diagnostic(
                                stderr,
                                "invalid --hazard-ppm for fart expand chemistry\n",
                            );
                        };
                        hazard = v;
                    }
                    _ => {
                        return diagnostic(
                            stderr,
                            "unexpected argument for fart expand chemistry\n",
                        );
                    }
                }
                i += 1;
            }
            match chemistry_hazard_json(odor, hazard) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("chemistry failed: {e}\n")),
            }
        }
        Some("pack") => {
            let Some(name) = args.get(1).and_then(|v| v.to_str()) else {
                return diagnostic(stderr, "usage: fart expand pack <name> [options]\n");
            };
            match name {
                "rarefied" | "rarefied-knudsen" => {
                    if args.len() == 4 && args[2] == "--scale" {
                        let Some(v) = args[3].to_str().and_then(|s| s.parse::<f64>().ok()) else {
                            return diagnostic(stderr, "invalid --scale for fart expand pack\n");
                        };
                        return match extreme_pack_json("rarefied", v) {
                            Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                            Err(e) => diagnostic(stderr, &format!("expand pack failed: {e}\n")),
                        };
                    }
                    let mut kn = 0.03_f64;
                    let mut lr = 1.0_f64;
                    let mut run_tpmc = false;
                    let mut seed = 42_u64;
                    let mut preset: Option<&str> = None;
                    let mut i = 2usize;
                    while i < args.len() {
                        match args[i].to_str() {
                            Some("--kn") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack rarefied: --kn requires float\n",
                                    );
                                };
                                kn = v;
                            }
                            Some("--length-over-radius") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack rarefied: --length-over-radius requires float\n",
                                    );
                                };
                                lr = v;
                            }
                            Some("--tpmc") => run_tpmc = true,
                            Some("--seed") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<u64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack rarefied: --seed requires u64\n",
                                    );
                                };
                                seed = v;
                            }
                            Some("--preset") => {
                                i += 1;
                                let Some(p) = args.get(i).and_then(|s| s.to_str()) else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack rarefied: --preset requires name\n",
                                    );
                                };
                                preset = Some(p);
                            }
                            _ => {
                                return diagnostic(
                                    stderr,
                                    "usage: fart expand pack rarefied [--kn N] [--length-over-radius N] [--tpmc] [--seed U64] [--preset NAME]\n",
                                );
                            }
                        }
                        i += 1;
                    }
                    return match rarefied_pack_json(kn, lr, run_tpmc, seed, preset) {
                        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                        Err(e) => {
                            diagnostic(stderr, &format!("expand pack rarefied failed: {e}\n"))
                        }
                    };
                }
                "strong-gravity" => {
                    let mut mass_solar = 4.3e6_f64;
                    let mut r_over_rs = 10.0_f64;
                    let mut source_len = 0.1_f64;
                    let mut local_freq = 200.0_f64;
                    let mut local_dur = 0.5_f64;
                    let mut i = 2usize;
                    while i < args.len() {
                        match args[i].to_str() {
                            Some("--mass-solar") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack strong-gravity: --mass-solar requires float\n",
                                    );
                                };
                                mass_solar = v;
                            }
                            Some("--r-over-rs") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack strong-gravity: --r-over-rs requires float\n",
                                    );
                                };
                                r_over_rs = v;
                            }
                            Some("--source-length-m") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack strong-gravity: --source-length-m requires float\n",
                                    );
                                };
                                source_len = v;
                            }
                            Some("--local-freq-hz") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack strong-gravity: --local-freq-hz requires float\n",
                                    );
                                };
                                local_freq = v;
                            }
                            Some("--local-duration-s") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack strong-gravity: --local-duration-s requires float\n",
                                    );
                                };
                                local_dur = v;
                            }
                            _ => {
                                return diagnostic(
                                    stderr,
                                    "usage: fart expand pack strong-gravity [--mass-solar M] [--r-over-rs K] [--source-length-m L] [--local-freq-hz F] [--local-duration-s T]\n",
                                );
                            }
                        }
                        i += 1;
                    }
                    return match strong_gravity_pack_json(
                        mass_solar, r_over_rs, source_len, local_freq, local_dur,
                    ) {
                        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                        Err(e) => {
                            diagnostic(stderr, &format!("expand pack strong-gravity failed: {e}\n"))
                        }
                    };
                }
                "stellar" if args.iter().skip(2).any(|a| a == "--parker") => {
                    let mut mass_solar = 1.0_f64;
                    let mut temp_k = 1.5e6_f64;
                    let mut mu = 0.6_f64;
                    let mut i = 2usize;
                    while i < args.len() {
                        match args[i].to_str() {
                            Some("--parker") => {}
                            Some("--mass-solar") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack stellar: --mass-solar requires float\n",
                                    );
                                };
                                mass_solar = v;
                            }
                            Some("--temp-k") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack stellar: --temp-k requires float\n",
                                    );
                                };
                                temp_k = v;
                            }
                            Some("--mu") => {
                                i += 1;
                                let Some(v) = args
                                    .get(i)
                                    .and_then(|s| s.to_str())
                                    .and_then(|s| s.parse::<f64>().ok())
                                else {
                                    return diagnostic(
                                        stderr,
                                        "expand pack stellar: --mu requires float\n",
                                    );
                                };
                                mu = v;
                            }
                            _ => {
                                return diagnostic(
                                    stderr,
                                    "usage: fart expand pack stellar --parker [--mass-solar M] [--temp-k K] [--mu MU]\n",
                                );
                            }
                        }
                        i += 1;
                    }
                    return match parker_wind_json(mass_solar, temp_k, mu) {
                        Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                        Err(e) => diagnostic(stderr, &format!("expand pack stellar failed: {e}\n")),
                    };
                }
                _ => {}
            }
            let scale = if args.len() == 2 {
                1.0
            } else if args.len() == 4 && args[2] == "--scale" {
                let Some(v) = args[3].to_str().and_then(|s| s.parse::<f64>().ok()) else {
                    return diagnostic(stderr, "invalid --scale for fart expand pack\n");
                };
                v
            } else {
                return diagnostic(stderr, "usage: fart expand pack <name> [--scale <f64>]\n");
            };
            match extreme_pack_json(name, scale) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("expand pack failed: {e}\n")),
            }
        }
        Some("consortium") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart expand consortium\n");
            }
            match run_g5_consortium_json() {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("consortium failed: {e}\n")),
            }
        }
        Some("apocalypse") => {
            let tier = args.get(1).and_then(|v| v.to_str()).unwrap_or("planetary");
            let energy = if args.len() <= 2 {
                1.0
            } else if args.len() == 4 && args[2] == "--energy-j" {
                let Some(v) = args[3].to_str().and_then(|s| s.parse::<f64>().ok()) else {
                    return diagnostic(stderr, "invalid --energy-j for fart expand apocalypse\n");
                };
                v
            } else {
                return diagnostic(
                    stderr,
                    "usage: fart expand apocalypse <tier> [--energy-j <f64>]\n",
                );
            };
            match apocalypse_budget_json(tier, energy) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("apocalypse failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart expand <bubble|chemistry|pack|consortium|apocalypse> ...\n",
        ),
    }
}
