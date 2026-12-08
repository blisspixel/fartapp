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
            let r_mm = args
                .get(2)
                .filter(|_| args.get(1).is_some_and(|a| a == "--radius-mm"))
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(2.0);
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
                        odor = args
                            .get(i)
                            .and_then(|v| v.to_str())
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0.0);
                    }
                    Some("--hazard-ppm") => {
                        i += 1;
                        hazard = args
                            .get(i)
                            .and_then(|v| v.to_str())
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(0.0);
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
            output(
                format!("{}\n", chemistry_hazard_json(odor, hazard)).as_bytes(),
                stdout,
                stderr,
            )
        }
        Some("pack") => {
            let name = args.get(1).and_then(|v| v.to_str()).unwrap_or("");
            let scale = args
                .get(3)
                .filter(|_| args.get(2).is_some_and(|a| a == "--scale"))
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.0);
            match extreme_pack_json(name, scale) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("expand pack failed: {e}\n")),
            }
        }
        Some("consortium") => match run_g5_consortium_json() {
            Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
            Err(e) => diagnostic(stderr, &format!("consortium failed: {e}\n")),
        },
        Some("apocalypse") => {
            let tier = args.get(1).and_then(|v| v.to_str()).unwrap_or("planetary");
            let energy = args
                .get(3)
                .filter(|_| args.get(2).is_some_and(|a| a == "--energy-j"))
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.0);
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
