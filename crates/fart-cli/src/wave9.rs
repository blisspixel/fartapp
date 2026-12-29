//! Native CLI adapters for Wave 9 (v0.17 Verified Field Solver & 1.0 CLI Lab):
//! `fart field`, `fart surrogate`, `fart doctor`, `fart config`, and `fart update`.

use std::ffi::OsString;
use std::io::Write;

use fart_services::lab10::{
    DepthView, RiemannFlux, decode_lower_hex_fixed, field_3d_json, field_abi_contract_json,
    field_benchmark_json, field_mpi_json, generate_config_asset, parse_ed25519_pubkey_hex,
    quadrature_certificate_json, render_depth_view, run_doctor_json, sign_tuf_update_bundle,
    surrogate_card_json, surrogate_predict_json, verify_tuf_update_bundle,
    verify_tuf_update_bundle_reader, verify_tuf_update_bundle_with_keys,
    verify_tuf_update_bundle_with_keys_reader,
};

use crate::{diagnostic, help, output};

pub(super) fn run_field_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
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
        Some("abi") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart field abi\n");
            }
            output(
                format!("{}\n", field_abi_contract_json()).as_bytes(),
                stdout,
                stderr,
            )
        }
        Some("3d") => {
            let (mut nx, mut ny, mut nz, mut steps) = (6usize, 6usize, 6usize, 4usize);
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--dims" {
                    i += 1;
                    let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
                    let tokens: Vec<&str> = raw.split(',').collect();
                    let parts: Option<Vec<usize>> =
                        tokens.iter().map(|p| p.parse::<usize>().ok()).collect();
                    let Some(parts) = parts.filter(|p| p.len() == 3) else {
                        return diagnostic(stderr, "invalid --dims; use nx,ny,nz\n");
                    };
                    nx = parts[0];
                    ny = parts[1];
                    nz = parts[2];
                } else if a == "--steps" {
                    i += 1;
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                    else {
                        return diagnostic(stderr, "invalid --steps for fart field 3d\n");
                    };
                    steps = v;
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
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                    else {
                        return diagnostic(stderr, "invalid --nx for fart field mpi\n");
                    };
                    nx = v;
                } else if a == "--ranks" {
                    i += 1;
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                    else {
                        return diagnostic(stderr, "invalid --ranks for fart field mpi\n");
                    };
                    ranks = v;
                } else if a == "--steps" {
                    i += 1;
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse().ok())
                    else {
                        return diagnostic(stderr, "invalid --steps for fart field mpi\n");
                    };
                    steps = v;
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
        Some("schlieren") => {
            let mut case_name = "sod-shock-tube".to_owned();
            let mut cells = 120usize;
            let mut flux = RiemannFlux::Hllc;
            let mut cmap = "cividis".to_owned();
            let mut png: Option<OsString> = None;
            let mut force = false;
            let mut ascii = false;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--case" {
                    i += 1;
                    let Some(c) = args.get(i).and_then(|v| v.to_str()) else {
                        return diagnostic(stderr, "field schlieren: --case requires name\n");
                    };
                    case_name = c.to_owned();
                } else if a == "--cells" {
                    i += 1;
                    let Some(Ok(v)) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(stderr, "field schlieren: --cells requires integer\n");
                    };
                    cells = v;
                } else if a == "--flux" {
                    i += 1;
                    match args.get(i).and_then(|v| v.to_str()) {
                        Some("hllc") => flux = RiemannFlux::Hllc,
                        Some("rusanov") => flux = RiemannFlux::Rusanov,
                        _ => return diagnostic(stderr, "invalid --flux; use hllc or rusanov\n"),
                    }
                } else if a == "--colormap" {
                    i += 1;
                    let Some(c) = args.get(i).and_then(|v| v.to_str()) else {
                        return diagnostic(stderr, "field schlieren: --colormap requires name\n");
                    };
                    cmap = c.to_owned();
                } else if a == "--png" {
                    i += 1;
                    let Some(p) = args
                        .get(i)
                        .filter(|p| crate::is_valid_output_path(p.as_os_str()))
                    else {
                        return diagnostic(
                            stderr,
                            "field schlieren: --png requires a valid path\n",
                        );
                    };
                    png = Some(p.clone());
                } else if a == "--force" {
                    force = true;
                } else if a == "--ascii" {
                    ascii = true;
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field schlieren\n");
                }
                i += 1;
            }
            let png_ref = png.as_deref().map(|p| (std::path::Path::new(p), force));
            match fart_services::acoustics_lab::field_schlieren_json(
                &case_name, cells, flux, &cmap, png_ref, ascii,
            ) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("field schlieren failed: {e}\n")),
            }
        }
        Some("replay") => {
            let mut frames = 24usize;
            let mut legacy_sine = false;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--frames" {
                    i += 1;
                    let Some(Ok(v)) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .map(str::parse::<usize>)
                    else {
                        return diagnostic(stderr, "field replay: --frames requires integer\n");
                    };
                    frames = v;
                } else if a == "--legacy-sine" {
                    legacy_sine = true;
                } else {
                    return diagnostic(stderr, "unexpected argument for fart field replay\n");
                }
                i += 1;
            }
            match fart_services::acoustics_lab::field_replay_json(frames, legacy_sine) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("field replay failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart field <benchmark|certify|abi|3d|mpi|schlieren|replay> ...\n",
        ),
    }
}

pub(super) fn run_surrogate_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::SURROGATE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("card") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart surrogate card\n");
            }
            output(
                format!("{}\n", surrogate_card_json()).as_bytes(),
                stdout,
                stderr,
            )
        }
        Some("predict") => {
            let mut pi = 0.95_f64;
            let mut gamma = 1.4_f64;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "-h" || a == "--help" {
                    return output(help::SURROGATE.as_bytes(), stdout, stderr);
                } else if a == "--pi" {
                    i += 1;
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                    else {
                        return diagnostic(stderr, "invalid --pi for fart surrogate predict\n");
                    };
                    pi = v;
                } else if a == "--gamma" {
                    i += 1;
                    let Some(v) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                    else {
                        return diagnostic(stderr, "invalid --gamma for fart surrogate predict\n");
                    };
                    gamma = v;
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
    if crate::has_help_flag(args) {
        return output(help::DOCTOR.as_bytes(), stdout, stderr);
    }
    if args
        .first()
        .is_some_and(|a| a == "--repo-check" || a == "--rust-coverage")
    {
        return run_doctor_repoquality(args, stdout, stderr);
    }
    let view_arg = if args.len() == 2 && args[0] == "--view" {
        Some(args[1].to_str().unwrap_or(""))
    } else if args.len() == 1 {
        args[0].to_str().and_then(|s| s.strip_prefix("--view="))
    } else {
        None
    };
    if let Some(raw_view) = view_arg {
        let Some(view) = DepthView::parse(raw_view) else {
            return diagnostic(stderr, "invalid --view; use explorer, lab, or research\n");
        };
        return match render_depth_view(view) {
            Ok(txt) => output(txt.as_bytes(), stdout, stderr),
            Err(e) => diagnostic(stderr, &format!("view render failed: {e}\n")),
        };
    }
    if !args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart doctor [--view explorer|lab|research | --repo-check | --rust-coverage FILE]\n",
        );
    }
    let doc = run_doctor_json();
    let code = output(format!("{doc}\n").as_bytes(), stdout, stderr);
    if code != 0 {
        return code;
    }
    if doc.contains("\"healthy\":true") {
        0
    } else {
        1
    }
}

fn run_doctor_repoquality(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let is_cov = args[0] == "--rust-coverage";
    let mut profile: Option<&OsString> = None;
    let mut root_arg: Option<&OsString> = None;
    let mut format = "text";
    let mut aggregate = 90.0_f64;
    let mut package = 80.0_f64;
    let mut i = if is_cov {
        let Some(p) = args.get(1) else {
            return diagnostic(stderr, "doctor --rust-coverage: missing <PROFILE.json>\n");
        };
        profile = Some(p);
        2usize
    } else {
        1usize
    };
    while i < args.len() {
        match args[i].to_str() {
            Some("--root") => {
                i += 1;
                let Some(p) = args.get(i) else {
                    return diagnostic(stderr, "doctor: --root requires directory path\n");
                };
                root_arg = Some(p);
            }
            Some("--format") if !is_cov => {
                i += 1;
                match args.get(i).and_then(|s| s.to_str()) {
                    Some("text") => format = "text",
                    Some("json") => format = "json",
                    _ => return diagnostic(stderr, "doctor --repo-check: --format text|json\n"),
                }
            }
            Some("--aggregate") if is_cov => {
                i += 1;
                let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                else {
                    return diagnostic(stderr, "doctor --rust-coverage: invalid --aggregate\n");
                };
                aggregate = v;
            }
            Some("--package") if is_cov => {
                i += 1;
                let Some(Ok(v)) = args.get(i).and_then(|s| s.to_str()).map(str::parse::<f64>)
                else {
                    return diagnostic(stderr, "doctor --rust-coverage: invalid --package\n");
                };
                package = v;
            }
            _ => {
                return diagnostic(
                    stderr,
                    "usage: fart doctor [--repo-check [--root PATH] [--format text|json] | --rust-coverage FILE [--root PATH] [--aggregate 90] [--package 80]]\n",
                );
            }
        }
        i += 1;
    }

    let root_pb = match root_arg {
        Some(p) => std::path::PathBuf::from(p),
        None => match fart_services::repoquality::find_repository_root(std::path::Path::new(".")) {
            Ok(r) => r,
            Err(e) => return diagnostic(stderr, &format!("doctor: {e}\n")),
        },
    };
    if is_cov {
        let p_path = std::path::Path::new(profile.unwrap().as_os_str());
        return match fart_services::repoquality::check_rust_coverage(
            &root_pb, p_path, aggregate, package,
        ) {
            Ok(res) => {
                let code = output(res.report.as_bytes(), stdout, stderr);
                if code != 0 {
                    return code;
                }
                if res.failures.is_empty() {
                    0
                } else {
                    diagnostic(
                        stderr,
                        &format!("Rust coverage policy failed: {}\n", res.failures.join("; ")),
                    )
                }
            }
            Err(e) => diagnostic(stderr, &format!("rust-coverage: {e}\n")),
        };
    }

    match fart_services::repoquality::check_repository(&root_pb) {
        Ok(res) => {
            if format == "json" {
                let j = fart_services::repoquality::repository_report_json(&root_pb, &res);
                let code = output(format!("{j}\n").as_bytes(), stdout, stderr);
                if code != 0 {
                    return code;
                }
            } else {
                let code = output(res.report.as_bytes(), stdout, stderr);
                if code != 0 {
                    return code;
                }
                if !res.failures.is_empty() {
                    let _ = stderr.write_all(
                        format!("repository policy failed: {}\n", res.failures.join("; "))
                            .as_bytes(),
                    );
                }
            }
            if res.failures.is_empty() { 0 } else { 1 }
        }
        Err(e) => diagnostic(stderr, &format!("repository check failed: {e}\n")),
    }
}

pub(super) fn run_config_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::CONFIG.as_bytes(), stdout, stderr);
    }
    if args.len() > 1 {
        return diagnostic(stderr, "unexpected extra argument for fart config\n");
    }
    let kind = args[0].to_str().unwrap_or("");
    match generate_config_asset(kind) {
        Ok(body) => {
            let out = if body.ends_with('\n') {
                body
            } else {
                format!("{body}\n")
            };
            output(out.as_bytes(), stdout, stderr)
        }
        Err(e) => diagnostic(stderr, &format!("config failed: {e}\n")),
    }
}

// Release sequence is independent of the pre-release spelling. Increment with
// each distribution and match [workspace.metadata.release].sequence in Cargo.toml.
const RELEASE_SEQUENCE: u64 = 12;
// Minimum plausible UTC epoch (2025-12-01T00:00:00Z) to reject severe clock rollback.
const BUILD_EPOCH_FLOOR: u64 = 1_764_547_200;

fn open_bounded_regular_file(path: &OsString, limit: u64) -> Result<std::fs::File, String> {
    let file = crate::open_regular_nonblock(path.as_os_str())
        .map_err(|_| "cannot open regular update file".to_owned())?;
    let meta = file
        .metadata()
        .map_err(|_| "cannot inspect update file metadata".to_owned())?;
    if meta.len() == 0 || meta.len() > limit {
        return Err("empty or oversized update file".to_owned());
    }
    Ok(file)
}

fn verify_download(
    meta: &OsString,
    archive: &OsString,
    pubkey_hex: Option<&str>,
) -> Result<String, String> {
    use std::io::Read as _;
    let mut meta_file = open_bounded_regular_file(meta, 65_536)?;
    let mut metadata = Vec::new();
    (&mut meta_file)
        .take(65_537)
        .read_to_end(&mut metadata)
        .map_err(|_| "cannot read update metadata file".to_owned())?;
    if metadata.is_empty() || metadata.len() > 65_536 {
        return Err("empty or oversized update metadata file".to_owned());
    }
    let text = std::str::from_utf8(&metadata).map_err(|_| "invalid metadata encoding")?;
    let archive_file = open_bounded_regular_file(archive, 128 * 1024 * 1024)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "invalid system clock")?
        .as_secs();
    if now < BUILD_EPOCH_FLOOR {
        return Err("system clock predates build epoch floor".to_owned());
    }
    if let Some(hex) = pubkey_hex {
        let key = parse_ed25519_pubkey_hex(hex)?;
        verify_tuf_update_bundle_with_keys_reader(
            text,
            archive_file,
            128 * 1024 * 1024,
            RELEASE_SEQUENCE,
            now,
            &[key],
            "explicit-caller-pubkey",
        )
    } else {
        verify_tuf_update_bundle_reader(
            text,
            archive_file,
            128 * 1024 * 1024,
            RELEASE_SEQUENCE,
            now,
        )
    }
}

fn sign_update_metadata(
    meta_arg: &OsString,
    out_arg: &OsString,
    key_env: &str,
    force: bool,
) -> Result<String, String> {
    use std::io::Read as _;
    if key_env.is_empty()
        || !key_env
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err("invalid --key-env variable name".to_owned());
    }
    let out_path = std::path::Path::new(out_arg.as_os_str());
    if !crate::is_valid_output_path(out_arg.as_os_str()) {
        return Err("invalid --output file path".to_owned());
    }
    let mut raw_seed_bytes = std::env::var(key_env)
        .map_err(|_| format!("signing seed environment variable {key_env} is not set"))?
        .into_bytes();
    let seed_res = std::str::from_utf8(&raw_seed_bytes)
        .map_err(|_| "signing seed must be UTF-8".to_owned())
        .and_then(|s| decode_lower_hex_fixed::<32>(s.trim()));
    fart_services::ed25519::zeroize_bytes(&mut raw_seed_bytes);
    let mut seed = seed_res?;

    let mut meta_file = open_bounded_regular_file(meta_arg, 65_536)?;
    let mut metadata = Vec::new();
    (&mut meta_file)
        .take(65_537)
        .read_to_end(&mut metadata)
        .map_err(|_| "cannot read update metadata file".to_owned())?;
    if metadata.is_empty() || metadata.len() > 65_536 {
        fart_services::ed25519::zeroize_bytes(&mut seed);
        return Err("empty or oversized update metadata file".to_owned());
    }
    let text = match std::str::from_utf8(&metadata) {
        Ok(t) => t,
        Err(_) => {
            fart_services::ed25519::zeroize_bytes(&mut seed);
            return Err("invalid metadata encoding".to_owned());
        }
    };
    let signed_res = sign_tuf_update_bundle(text, &seed);
    fart_services::ed25519::zeroize_bytes(&mut seed);
    let (signed_json, pubkey_hex, key_id) = signed_res?;
    let body = format!("{signed_json}\n");
    fart_services::quick::write_wav_atomic(out_path, body.as_bytes(), force)?;
    Ok(format!(
        "{{\"schema\":\"fart.tuf-signature-receipt/v1\",\"key_id\":\"{key_id}\",\"pubkey\":\"{pubkey_hex}\"}}"
    ))
}

pub(super) fn run_update_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::UPDATE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("check") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected extra argument for fart update check\n");
            }
            let msg = format!(
                "{{\"schema\":\"fart.update-check/v1\",\"current_version\":\"{}\",\"offline\":true,\"auto_elevation\":false,\"trust_model\":\"tuf-ed25519-and-anti-rollback\"}}\n",
                env!("CARGO_PKG_VERSION")
            );
            output(msg.as_bytes(), stdout, stderr)
        }
        Some("policy") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected extra argument for fart update policy\n");
            }
            let msg = format!("{}\n", fart_services::tuf_agile::tuf_agility_policy_json());
            output(msg.as_bytes(), stdout, stderr)
        }
        Some("sign") => {
            let mut meta_arg: Option<&OsString> = None;
            let mut out_arg: Option<&OsString> = None;
            let mut key_env: Option<&str> = None;
            let mut force = false;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].to_str() {
                    Some("--meta") if i + 1 < args.len() && meta_arg.is_none() => {
                        meta_arg = Some(&args[i + 1]);
                        i += 2;
                    }
                    Some("--output") if i + 1 < args.len() && out_arg.is_none() => {
                        out_arg = Some(&args[i + 1]);
                        i += 2;
                    }
                    Some("--key-env") if i + 1 < args.len() && key_env.is_none() => {
                        key_env = args[i + 1].to_str();
                        i += 2;
                    }
                    Some("--force") => {
                        force = true;
                        i += 1;
                    }
                    _ => {
                        return diagnostic(
                            stderr,
                            "usage: fart update sign --meta <file> --output <signed.json> --key-env <ENV_VAR> [--force]\n",
                        );
                    }
                }
            }
            let (Some(m), Some(o), Some(env_name)) = (meta_arg, out_arg, key_env) else {
                return diagnostic(
                    stderr,
                    "usage: fart update sign --meta <file> --output <signed.json> --key-env <ENV_VAR> [--force]\n",
                );
            };
            match sign_update_metadata(m, o, env_name, force) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("update sign failed: {e}\n")),
            }
        }
        Some("verify") => {
            let payload = b"fart-release-self-check";
            let targets_canon = r#"{"expires_tick":100,"sha256":"e5f3aad9cc0a24d0ca5a372be6d93470c6678c887c719aacf484f5b69bf212fa","version":1}"#;
            let targets_sha = fart_services::agent_play::sha256_hex(targets_canon.as_bytes());
            let snapshot_canon =
                format!(r#"{{"expires_tick":100,"targets_sha256":"{targets_sha}","version":1}}"#);
            let snapshot_sha = fart_services::agent_play::sha256_hex(snapshot_canon.as_bytes());
            let unsigned_meta = format!(
                r#"{{"root":{{"expires_tick":100,"version":1}},"timestamp":{{"expires_tick":100,"snapshot_sha256":"{snapshot_sha}","version":1}},"snapshot":{snapshot_canon},"targets":{targets_canon}}}"#
            );
            let mut meta_arg: Option<&OsString> = None;
            let mut artifact_arg: Option<&OsString> = None;
            let mut pubkey_arg: Option<&str> = None;
            let mut i = 1usize;
            while i < args.len() {
                match args[i].to_str() {
                    Some("--meta") if i + 1 < args.len() && meta_arg.is_none() => {
                        meta_arg = Some(&args[i + 1]);
                        i += 2;
                    }
                    Some("--artifact") if i + 1 < args.len() && artifact_arg.is_none() => {
                        artifact_arg = Some(&args[i + 1]);
                        i += 2;
                    }
                    Some("--pubkey") if i + 1 < args.len() && pubkey_arg.is_none() => {
                        let Some(pk) = args[i + 1].to_str() else {
                            return diagnostic(stderr, "invalid --pubkey UTF-8\n");
                        };
                        pubkey_arg = Some(pk);
                        i += 2;
                    }
                    _ => {
                        return diagnostic(
                            stderr,
                            "usage: fart update verify [--meta <tuf.json|json>] [--artifact <archive>] [--pubkey <64-hex>]\n",
                        );
                    }
                }
            }
            let res = match (meta_arg, artifact_arg) {
                (None, None) => {
                    if pubkey_arg.is_some() {
                        Err("--pubkey requires --meta".to_owned())
                    } else {
                        let seed = *b"fartapp-self-test-ed25519-seed01";
                        match sign_tuf_update_bundle(&unsigned_meta, &seed).and_then(
                            |(signed, pk_hex, _)| {
                                parse_ed25519_pubkey_hex(&pk_hex).map(|k| (signed, k))
                            },
                        ) {
                            Ok((signed, key)) => verify_tuf_update_bundle_with_keys_reader(
                                &signed,
                                std::io::Cursor::new(payload),
                                128 * 1024 * 1024,
                                1,
                                50,
                                &[key],
                                "ephemeral-self-test",
                            ),
                            Err(e) => Err(e),
                        }
                    }
                }
                (Some(m), Some(a)) => verify_download(m, a, pubkey_arg),
                (Some(m), None) => {
                    let raw = m.to_str().unwrap_or("");
                    let verify_text = |text: &str| -> Result<String, String> {
                        if let Some(hex) = pubkey_arg {
                            let key = parse_ed25519_pubkey_hex(hex)?;
                            verify_tuf_update_bundle_with_keys(text, payload, 1, 50, &[key])
                        } else {
                            verify_tuf_update_bundle(text, payload, 1, 50)
                        }
                    };
                    if raw.trim_start().starts_with('{') {
                        verify_text(raw)
                    } else {
                        use std::io::Read as _;
                        match open_bounded_regular_file(m, 65_536) {
                            Ok(mut f) => {
                                let mut buf = Vec::new();
                                if (&mut f).take(65_537).read_to_end(&mut buf).is_err() {
                                    Err("could not read TUF metadata file".to_owned())
                                } else if buf.len() > 65_536 {
                                    Err("TUF metadata exceeds 64 KiB limit".to_owned())
                                } else {
                                    match std::str::from_utf8(&buf) {
                                        Ok(text) => verify_text(text),
                                        Err(_) => {
                                            Err("TUF metadata file must be valid UTF-8".to_owned())
                                        }
                                    }
                                }
                            }
                            Err(e) => Err(e),
                        }
                    }
                }
                (None, Some(_)) => Err("--artifact requires --meta <tuf.json>".to_owned()),
            };
            match res {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("update verify failed: {e}\n")),
            }
        }
        _ => diagnostic(
            stderr,
            "usage: fart update <check|policy|verify|sign> ...\n",
        ),
    }
}
