//! Native CLI adapters for Wave 9 (v0.17 Verified Field Solver & 1.0 CLI Lab):
//! `fart field`, `fart surrogate`, `fart doctor`, `fart config`, and `fart update`.

use std::ffi::OsString;
use std::io::Write;

use fart_services::lab10::{
    DepthView, RiemannFlux, field_3d_json, field_abi_contract_json, field_benchmark_json,
    field_mpi_json, generate_config_asset, quadrature_certificate_json, render_depth_view,
    run_doctor_json, surrogate_card_json, surrogate_predict_json, verify_tuf_update_bundle,
};

use crate::{diagnostic, help, output};

pub(super) fn run_field_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::FIELD.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("benchmark") => {
            let mut name = "sod-shock-tube".to_owned();
            let mut flux = RiemannFlux::Hllc;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--name" {
                    i += 1;
                    name = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_owned();
                } else if a == "--flux" {
                    i += 1;
                    match args.get(i).and_then(|v| v.to_str()) {
                        Some("hllc") => flux = RiemannFlux::Hllc,
                        Some("rusanov") => flux = RiemannFlux::Rusanov,
                        _ => return diagnostic(stderr, "invalid --flux; use hllc or rusanov\n"),
                    }
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field benchmark\n");
                }
                i += 1;
            }
            match field_benchmark_json(&name, flux) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("field benchmark failed: {e}\n")),
            }
        }
        Some("certify") => {
            let mut rho = 15.0_f64;
            let mut points = 7usize;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--rho" {
                    i += 1;
                    rho = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                        .unwrap_or(-1.0);
                } else if a == "--points" {
                    i += 1;
                    points = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(0);
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field certify\n");
                }
                i += 1;
            }
            match quadrature_certificate_json(rho, points) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("quadrature certify failed: {e}\n")),
            }
        }
        Some("abi") => output(
            format!("{}\n", field_abi_contract_json()).as_bytes(),
            stdout,
            stderr,
        ),
        Some("3d") => {
            let (mut nx, mut ny, mut nz, mut steps) = (6usize, 6usize, 6usize, 4usize);
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--dims" {
                    i += 1;
                    let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
                    let parts: Vec<usize> = raw.split(',').filter_map(|p| p.parse().ok()).collect();
                    if parts.len() != 3 {
                        return diagnostic(stderr, "invalid --dims; use nx,ny,nz\n");
                    }
                    nx = parts[0];
                    ny = parts[1];
                    nz = parts[2];
                } else if a == "--steps" {
                    i += 1;
                    steps = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field 3d\n");
                }
                i += 1;
            }
            match field_3d_json(nx, ny, nz, steps) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("field 3d failed: {e}\n")),
            }
        }
        Some("mpi") => {
            let (mut nx, mut ranks, mut steps) = (16usize, 4usize, 6usize);
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--nx" {
                    i += 1;
                    nx = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                } else if a == "--ranks" {
                    i += 1;
                    ranks = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                } else if a == "--steps" {
                    i += 1;
                    steps = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(0);
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field mpi\n");
                }
                i += 1;
            }
            match field_mpi_json(nx, ranks, steps) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("field mpi failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart field <benchmark|certify|abi|3d|mpi> ...\n",
        ),
    }
}

pub(super) fn run_surrogate_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::SURROGATE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("card") => output(
            format!("{}\n", surrogate_card_json()).as_bytes(),
            stdout,
            stderr,
        ),
        Some("predict") => {
            let mut pi = 0.95_f64;
            let mut gamma = 1.4_f64;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--pi" {
                    i += 1;
                    pi = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                        .unwrap_or(f64::NAN);
                } else if a == "--gamma" {
                    i += 1;
                    gamma = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                        .unwrap_or(f64::NAN);
                } else {
                    return diagnostic(stderr, "unexpected argument for fart surrogate predict\n");
                }
                i += 1;
            }
            output(
                format!("{}\n", surrogate_predict_json(pi, gamma)).as_bytes(),
                stdout,
                stderr,
            )
        }
        _ => diagnostic(stderr, "usage: fart surrogate <card|predict> ...\n"),
    }
}

pub(super) fn run_doctor_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help")) {
        return output(help::DOCTOR.as_bytes(), stdout, stderr);
    }
    if args.len() == 2 && args[0] == "--view" {
        let Some(view) = args[1].to_str().and_then(DepthView::parse) else {
            return diagnostic(stderr, "invalid --view; use explorer, lab, or research\n");
        };
        return match render_depth_view(view) {
            Ok(txt) => output(txt.as_bytes(), stdout, stderr),
            Err(e) => diagnostic(stderr, &format!("view render failed: {e}\n")),
        };
    }
    output(
        format!("{}\n", run_doctor_json()).as_bytes(),
        stdout,
        stderr,
    )
}

pub(super) fn run_config_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::CONFIG.as_bytes(), stdout, stderr);
    }
    let kind = args[0].to_str().unwrap_or("");
    match generate_config_asset(kind) {
        Ok(body) => output(format!("{body}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("config failed: {e}\n")),
    }
}

pub(super) fn run_update_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::UPDATE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("check") => {
            let msg = format!(
                "{{\"schema\":\"fart.update-check/v1\",\"current_version\":\"{}\",\"offline\":true,\"auto_elevation\":false,\"trust_model\":\"tuf-hierarchy\"}}\n",
                env!("CARGO_PKG_VERSION")
            );
            output(msg.as_bytes(), stdout, stderr)
        }
        Some("verify") => {
            // Self-contained TUF verification probe with explicit metadata JSON or built-in self-check.
            let payload = b"fart-release-self-check";
            let meta = r#"{"root":{"version":1},"timestamp":{"expires_tick":100},"snapshot":{"version":1},"targets":{"version":1,"sha256":"a9d76d03d9c5530df80005166041a8ec0f2238282089242f65f214f660573f33"}}"#;
            let res = if args.len() == 3 && args[1] == "--meta" {
                verify_tuf_update_bundle(args[2].to_str().unwrap_or(""), payload, 1, 50)
            } else {
                verify_tuf_update_bundle(meta, payload, 1, 50)
            };
            match res {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("update verify failed: {e}\n")),
            }
        }
        _ => diagnostic(stderr, "usage: fart update <check|verify [--meta json]>\n"),
    }
}
