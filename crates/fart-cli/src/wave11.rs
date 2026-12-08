//! Native CLI adapters for Wave 11:
//! `fart enclosure` (3.0 Native Reference Enclosure bridge) and
//! `fart expand` (Multiphase/Underwater bubbles, 8-layer chemistry/hazard,
//! 8 universal/extreme packs, G5 Consortium, and Apocalypse Mode).

use std::ffi::OsString;
use std::io::Write;

use fart_gdext::{AutomationAction, EnclosureMode, NativeEnclosureBridge};
use fart_services::expansions::{
    apocalypse_budget_json, bubble_json, chemistry_hazard_json, extreme_pack_json,
    run_g5_consortium_json,
};

use crate::{diagnostic, help, output};

pub(super) fn run_enclosure_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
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
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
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
                return diagnostic(stderr, "usage: fart expand pack <name> [--scale <f64>]\n");
            };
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
