//! Native CLI adapters for Waves 5, 6, and 7:
//! - `fart profile`: saved world & character profiles, three-depth invariant
//!   Explorer/Lab/Research projections, mystery recipes, duet scores, equations.
//! - `fart data`: offline field harmonic WLS with resumable checkpoints,
//!   planetary radiometer channel comparisons, hidden-trace puzzles, bounded
//!   parallel streaming scale qualification, and local worker latency benchmark.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::Path;

use fart_services::field_data::{
    HarmonicCsvRequest, analyze_harmonic_csv, analyze_harmonic_csv_checkpointed,
    analyze_planetary_channels_csv, evaluate_hidden_trace_puzzle_csv,
};
use fart_services::profiles::{
    DepthSelection, ViewDepth, build_duet_pattern, builtin_character_profiles,
    builtin_world_profiles, create_mystery_recipe, evaluate_world_puff, find_character_profile,
    find_world_profile, parse_world_profile_json, project_depth_view, save_profile_atomic,
    search_equations,
};
use fart_services::scale::{
    ScaleQualificationRequest, benchmark_bench_worker, run_scale_qualification,
};

use crate::{diagnostic, has_help_flag, help, is_valid_output_path, open_regular_nonblock, output};

const MAX_CLI_PROFILE_BYTES: u64 = 32 * 1024;
const MAX_CLI_FIELD_CSV_BYTES: u64 = 32 * 1024 * 1024;

pub(super) fn run_profile_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::PROFILE.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("worlds") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart profile worlds\n");
            }
            let items: Vec<String> = builtin_world_profiles()
                .iter()
                .map(|w| w.to_json_value().to_string())
                .collect();
            let body = format!(
                "{{\"schema\":\"fart.world-profile-list/v1\",\"count\":{},\"worlds\":[{}]}}\n",
                items.len(),
                items.join(",")
            );
            output(body.as_bytes(), stdout, stderr)
        }
        Some("characters") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart profile characters\n");
            }
            let items: Vec<String> = builtin_character_profiles()
                .iter()
                .map(|c| c.to_json_value().to_string())
                .collect();
            let body = format!(
                "{{\"schema\":\"fart.character-profile-list/v1\",\"count\":{},\"characters\":[{}]}}\n",
                items.len(),
                items.join(",")
            );
            output(body.as_bytes(), stdout, stderr)
        }
        Some("eval") => run_profile_eval(&args[1..], stdout, stderr),
        Some("save") => run_profile_save(&args[1..], stdout, stderr),
        Some("depth") => run_profile_depth(&args[1..], stdout, stderr),
        Some("mystery") => run_profile_mystery(&args[1..], stdout, stderr),
        Some("duet") => run_profile_duet(&args[1..], stdout, stderr),
        Some("equations") => run_equations_query(&args[1..], stdout, stderr),
        _ => diagnostic(
            stderr,
            "usage: fart profile <worlds|characters|eval|save|depth|mystery|duet|equations> ...\n",
        ),
    }
}

fn run_profile_eval(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() || (args.len() != 1 && args.len() != 5) {
        return diagnostic(
            stderr,
            "usage: fart profile eval <world-id|JSON_PATH> [VOLUME_ML AREA_MM2 CD OVERPRESSURE_PA]\n",
        );
    }
    let world_arg = args[0].to_str().unwrap_or("");
    let world = if let Some(w) = find_world_profile(world_arg) {
        w
    } else {
        match read_regular_utf8(&args[0], MAX_CLI_PROFILE_BYTES) {
            Ok(raw) => match parse_world_profile_json(&raw) {
                Ok(w) => w,
                Err(e) => return diagnostic(stderr, &format!("profile eval failed: {e}\n")),
            },
            Err(e) => return diagnostic(stderr, &format!("profile eval: {e}\n")),
        }
    };
    let (v, a, cd, pa) = if args.len() == 5 {
        match parse_f64_quad(&args[1..5]) {
            Ok(q) => q,
            Err(e) => return diagnostic(stderr, &format!("profile eval: {e}\n")),
        }
    } else {
        (100.0, 1.0, 0.80, 930.0)
    };
    match evaluate_world_puff(&world, v, a, cd, pa) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("profile eval failed: {e}\n")),
    }
}

fn run_profile_save(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() < 4 {
        return diagnostic(
            stderr,
            "usage: fart profile save <world|character> <id> --output <PATH> [--force]\n",
        );
    }
    let kind = args[0].to_str().unwrap_or("");
    let id = args[1].to_str().unwrap_or("");
    let mut out_path: Option<&OsString> = None;
    let mut force = false;
    let mut i = 2;
    while i < args.len() {
        match args[i].to_str() {
            Some("--output") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "profile save: --output requires a valid path\n");
                };
                out_path = Some(p);
            }
            Some("--force") => force = true,
            _ => return diagnostic(stderr, "profile save: unexpected option\n"),
        }
        i += 1;
    }
    let Some(dest) = out_path else {
        return diagnostic(stderr, "profile save: missing --output <PATH>\n");
    };
    let (canon_id, val) = match kind {
        "world" => match find_world_profile(id) {
            Some(w) => (w.id.clone(), w.to_json_value()),
            None => return diagnostic(stderr, "profile save: unknown built-in world id\n"),
        },
        "character" => match find_character_profile(id) {
            Some(c) => (c.id.clone(), c.to_json_value()),
            None => return diagnostic(stderr, "profile save: unknown built-in character id\n"),
        },
        _ => {
            return diagnostic(
                stderr,
                "profile save: kind must be 'world' or 'character'\n",
            );
        }
    };
    match save_profile_atomic(Path::new(dest), &val, force) {
        Ok(sha) => output(
            format!(
                "{{\"saved\":true,\"kind\":\"{kind}\",\"id\":\"{canon_id}\",\"sha256\":\"{sha}\"}}\n"
            )
            .as_bytes(),
            stdout,
            stderr,
        ),
        Err(e) => diagnostic(stderr, &format!("profile save failed: {e}\n")),
    }
}

fn run_profile_depth(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() < 5 {
        return diagnostic(
            stderr,
            "usage: fart profile depth <explorer|lab|research> V A CD PA [--pin V2 A2 CD2 PA2] [--sample IDX] [--prediction primary|pinned|tie]\n",
        );
    }
    let Some(depth) = args[0].to_str().and_then(ViewDepth::parse) else {
        return diagnostic(
            stderr,
            "profile depth: view must be explorer, lab, or research\n",
        );
    };
    let primary = match parse_f64_quad(&args[1..5]) {
        Ok((v, a, cd, pa)) => [v, a, cd, pa],
        Err(e) => return diagnostic(stderr, &format!("profile depth: {e}\n")),
    };
    let mut pinned = None;
    let mut sample_idx = 0usize;
    let mut prediction = None;
    let mut i = 5;
    while i < args.len() {
        match args[i].to_str() {
            Some("--pin") => {
                if i + 4 >= args.len() {
                    return diagnostic(stderr, "profile depth: --pin requires V2 A2 CD2 PA2\n");
                }
                match parse_f64_quad(&args[i + 1..i + 5]) {
                    Ok((v, a, cd, pa)) => pinned = Some([v, a, cd, pa]),
                    Err(e) => return diagnostic(stderr, &format!("profile depth --pin: {e}\n")),
                }
                i += 5;
            }
            Some("--sample") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(idx) => sample_idx = idx,
                    None => return diagnostic(stderr, "profile depth: invalid --sample index\n"),
                }
                i += 1;
            }
            Some("--prediction") => {
                i += 1;
                match args.get(i).and_then(|v| v.to_str()) {
                    Some(p @ ("primary" | "pinned" | "tie")) => prediction = Some(p.to_owned()),
                    _ => {
                        return diagnostic(
                            stderr,
                            "profile depth: --prediction must be primary, pinned, or tie\n",
                        );
                    }
                }
                i += 1;
            }
            _ => return diagnostic(stderr, "profile depth: unexpected option\n"),
        }
    }
    let sel = DepthSelection {
        primary,
        pinned,
        selected_sample_idx: sample_idx,
        prediction,
        revealed_sensors: vec!["clock".to_owned(), "flow".to_owned()],
    };
    match project_depth_view(&sel, depth) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("profile depth failed: {e}\n")),
    }
}

fn run_profile_mystery(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() < 8 {
        return diagnostic(
            stderr,
            "usage: fart profile mystery V1 A1 CD1 PA1 V2 A2 CD2 PA2 [--sensor clock|flow|both]\n",
        );
    }
    let run_a = match parse_f64_quad(&args[0..4]) {
        Ok((v, a, cd, pa)) => [v, a, cd, pa],
        Err(e) => return diagnostic(stderr, &format!("profile mystery run A: {e}\n")),
    };
    let run_b = match parse_f64_quad(&args[4..8]) {
        Ok((v, a, cd, pa)) => [v, a, cd, pa],
        Err(e) => return diagnostic(stderr, &format!("profile mystery run B: {e}\n")),
    };
    let mut sensor = "clock".to_owned();
    let mut i = 8;
    while i < args.len() {
        match args[i].to_str() {
            Some("--sensor") => {
                i += 1;
                match args.get(i).and_then(|v| v.to_str()) {
                    Some(s @ ("clock" | "flow" | "both")) => sensor = s.to_owned(),
                    _ => {
                        return diagnostic(
                            stderr,
                            "profile mystery: --sensor must be clock, flow, or both\n",
                        );
                    }
                }
            }
            _ => return diagnostic(stderr, "profile mystery: unexpected option\n"),
        }
        i += 1;
    }
    match create_mystery_recipe(run_a, run_b, &sensor) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("profile mystery failed: {e}\n")),
    }
}

fn run_profile_duet(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.len() < 8 {
        return diagnostic(
            stderr,
            "usage: fart profile duet V1 A1 CD1 PA1 V2 A2 CD2 PA2 [--pattern A-B-B-A] [--spacing S] [--observerless]\n",
        );
    }
    let run_a = match parse_f64_quad(&args[0..4]) {
        Ok((v, a, cd, pa)) => [v, a, cd, pa],
        Err(e) => return diagnostic(stderr, &format!("profile duet run A: {e}\n")),
    };
    let run_b = match parse_f64_quad(&args[4..8]) {
        Ok((v, a, cd, pa)) => [v, a, cd, pa],
        Err(e) => return diagnostic(stderr, &format!("profile duet run B: {e}\n")),
    };
    let mut pattern = "A-B-B-A".to_owned();
    let mut spacing = 0.5_f64;
    let mut observerless = false;
    let mut i = 8;
    while i < args.len() {
        match args[i].to_str() {
            Some("--pattern") => {
                i += 1;
                let Some(p) = args.get(i).and_then(|v| v.to_str()) else {
                    return diagnostic(stderr, "profile duet: --pattern requires value\n");
                };
                pattern = p.to_owned();
            }
            Some("--spacing") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(v) => spacing = v,
                    None => return diagnostic(stderr, "profile duet: invalid --spacing\n"),
                }
            }
            Some("--observerless") => observerless = true,
            _ => return diagnostic(stderr, "profile duet: unexpected option\n"),
        }
        i += 1;
    }
    match build_duet_pattern(run_a, run_b, &pattern, spacing, observerless) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("profile duet failed: {e}\n")),
    }
}

fn run_equations_query(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let query = if args.is_empty() {
        None
    } else {
        let joined: Vec<&str> = args.iter().filter_map(|a| a.to_str()).collect();
        if joined.len() != args.len() {
            return diagnostic(stderr, "equations query must be valid UTF-8\n");
        }
        let q = joined.join(" ");
        if q.len() > 128 {
            return diagnostic(stderr, "equations query exceeds 128 byte limit\n");
        }
        Some(q)
    };
    let body = search_equations(query.as_deref());
    output(format!("{body}\n").as_bytes(), stdout, stderr)
}

pub(super) fn run_data_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || has_help_flag(args) {
        return output(help::DATA.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("harmonic") => run_data_harmonic(&args[1..], stdout, stderr),
        Some("channels") => run_data_channels(&args[1..], stdout, stderr),
        Some("puzzle") => run_data_puzzle(&args[1..], stdout, stderr),
        Some("scale") => run_data_scale(&args[1..], stdout, stderr),
        Some("worker-bench") => run_data_worker_bench(&args[1..], stdout, stderr),
        Some("equations") => run_equations_query(&args[1..], stdout, stderr),
        _ => diagnostic(
            stderr,
            "usage: fart data <harmonic|channels|puzzle|scale|worker-bench|equations> ...\n",
        ),
    }
}

fn run_data_harmonic(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart data harmonic <CSV_PATH> --time COL --value COL --period P [options]\n",
        );
    }
    let csv_path = &args[0];
    let mut time_col: Option<String> = None;
    let mut value_col: Option<String> = None;
    let mut sigma_col: Option<String> = None;
    let mut quality_col: Option<String> = None;
    let mut time_unit: Option<String> = None;
    let mut value_unit: Option<String> = None;
    let mut period: Option<f64> = None;
    let mut harmonics = 2usize;
    let mut drift = false;
    let mut holdout: Option<f64> = None;
    let mut gap_threshold = 0.05_f64;
    let mut checkpoint: Option<OsString> = None;
    let mut chunk_rows = 32usize;
    let mut interrupt_after: Option<usize> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("--time") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => time_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data harmonic: --time requires column name\n");
                    }
                }
            }
            Some("--value") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => value_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data harmonic: --value requires column name\n");
                    }
                }
            }
            Some("--sigma") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => sigma_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data harmonic: --sigma requires column name\n");
                    }
                }
            }
            Some("--quality") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => quality_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(
                            stderr,
                            "data harmonic: --quality requires column name\n",
                        );
                    }
                }
            }
            Some("--time-unit") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => time_unit = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data harmonic: --time-unit requires a unit\n");
                    }
                }
            }
            Some("--value-unit") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => value_unit = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data harmonic: --value-unit requires a unit\n");
                    }
                }
            }
            Some("--period") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(p) if p.is_finite() && p > 0.0 => period = Some(p),
                    _ => {
                        return diagnostic(
                            stderr,
                            "data harmonic: --period must be positive finite\n",
                        );
                    }
                }
            }
            Some("--harmonics") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(h) if (1..=6).contains(&h) => harmonics = h,
                    _ => return diagnostic(stderr, "data harmonic: --harmonics must be 1..=6\n"),
                }
            }
            Some("--drift") => drift = true,
            Some("--holdout") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(v) if v.is_finite() => holdout = Some(v),
                    _ => return diagnostic(stderr, "data harmonic: invalid --holdout value\n"),
                }
            }
            Some("--gap-threshold") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(v) if v.is_finite() && v > 0.0 => gap_threshold = v,
                    _ => return diagnostic(stderr, "data harmonic: invalid --gap-threshold\n"),
                }
            }
            Some("--checkpoint") => {
                i += 1;
                let Some(p) = args.get(i).filter(|p| is_valid_output_path(p.as_os_str())) else {
                    return diagnostic(stderr, "data harmonic: --checkpoint requires valid path\n");
                };
                checkpoint = Some(p.clone());
            }
            Some("--chunk-rows") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(n) if (1..=1_000_000).contains(&n) => chunk_rows = n,
                    _ => return diagnostic(stderr, "data harmonic: invalid --chunk-rows\n"),
                }
            }
            Some("--interrupt-after") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(k) if k > 0 => interrupt_after = Some(k),
                    _ => return diagnostic(stderr, "data harmonic: invalid --interrupt-after\n"),
                }
            }
            _ => return diagnostic(stderr, "data harmonic: unexpected option\n"),
        }
        i += 1;
    }

    let (Some(time_column), Some(value_column), Some(period)) = (time_col, value_col, period)
    else {
        return diagnostic(
            stderr,
            "data harmonic: --time, --value, and --period are required\n",
        );
    };
    let bytes = match read_regular_bytes(csv_path, MAX_CLI_FIELD_CSV_BYTES) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("data harmonic: {e}\n")),
    };
    let label = Path::new(csv_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("input.csv");
    let req = HarmonicCsvRequest {
        time_column,
        value_column,
        sigma_column: sigma_col,
        quality_column: quality_col,
        time_unit,
        value_unit,
        period,
        harmonics,
        include_linear_drift: drift,
        holdout_start_time: holdout,
        gap_threshold,
    };

    if let Some(cp_path) = checkpoint {
        match analyze_harmonic_csv_checkpointed(
            &bytes,
            label,
            &req,
            Path::new(&cp_path),
            chunk_rows,
            interrupt_after,
        ) {
            Ok((json, _completed)) => output(format!("{json}\n").as_bytes(), stdout, stderr),
            Err(e) => diagnostic(stderr, &format!("data harmonic checkpoint failed: {e}\n")),
        }
    } else {
        match analyze_harmonic_csv(&bytes, label, &req) {
            Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
            Err(e) => diagnostic(stderr, &format!("data harmonic failed: {e}\n")),
        }
    }
}

fn run_data_channels(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart data channels <CSV_PATH> [--bin-width HR] [--expected N] [--min-coverage F]\n",
        );
    }
    let csv_path = &args[0];
    let mut bin_width = 6u32;
    let mut expected = 10usize;
    let mut min_cov = 0.5_f64;
    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("--bin-width") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<u32>().ok())
                {
                    Some(v) => bin_width = v,
                    None => return diagnostic(stderr, "data channels: invalid --bin-width\n"),
                }
            }
            Some("--expected") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(v) => expected = v,
                    None => return diagnostic(stderr, "data channels: invalid --expected\n"),
                }
            }
            Some("--min-coverage") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(v) => min_cov = v,
                    None => return diagnostic(stderr, "data channels: invalid --min-coverage\n"),
                }
            }
            _ => return diagnostic(stderr, "data channels: unexpected option\n"),
        }
        i += 1;
    }
    let bytes = match read_regular_bytes(csv_path, MAX_CLI_FIELD_CSV_BYTES) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("data channels: {e}\n")),
    };
    let label = Path::new(csv_path)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("channels.csv");
    match analyze_planetary_channels_csv(&bytes, label, bin_width, expected, min_cov) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("data channels failed: {e}\n")),
    }
}

fn run_data_puzzle(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() {
        return diagnostic(
            stderr,
            "usage: fart data puzzle <CSV_PATH> --time COL --value COL --period P --cutoff T [--harmonics 1..6] [--drift] [--sigma COL] [--quality COL]\n",
        );
    }
    let csv_path = &args[0];
    let mut time_col: Option<String> = None;
    let mut value_col: Option<String> = None;
    let mut sigma_col: Option<String> = None;
    let mut quality_col: Option<String> = None;
    let mut time_unit: Option<String> = None;
    let mut value_unit: Option<String> = None;
    let mut period: Option<f64> = None;
    let mut cutoff: Option<f64> = None;
    let mut harmonics = 2usize;
    let mut drift = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].to_str() {
            Some("--time") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => time_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --time requires column name\n");
                    }
                }
            }
            Some("--value") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => value_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --value requires column name\n");
                    }
                }
            }
            Some("--sigma") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => sigma_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --sigma requires column name\n");
                    }
                }
            }
            Some("--quality") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => quality_col = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --quality requires column name\n");
                    }
                }
            }
            Some("--time-unit") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => time_unit = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --time-unit requires a unit\n");
                    }
                }
            }
            Some("--value-unit") => {
                i += 1;
                match next_non_flag_str(args, i) {
                    Some(s) => value_unit = Some(s.to_owned()),
                    None => {
                        return diagnostic(stderr, "data puzzle: --value-unit requires a unit\n");
                    }
                }
            }
            Some("--period") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(p) if p.is_finite() && p > 0.0 => period = Some(p),
                    _ => {
                        return diagnostic(
                            stderr,
                            "data puzzle: --period must be positive finite\n",
                        );
                    }
                }
            }
            Some("--cutoff") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<f64>().ok())
                {
                    Some(c) if c.is_finite() => cutoff = Some(c),
                    _ => return diagnostic(stderr, "data puzzle: --cutoff must be finite\n"),
                }
            }
            Some("--harmonics") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(h) if (1..=6).contains(&h) => harmonics = h,
                    _ => return diagnostic(stderr, "data puzzle: --harmonics must be 1..=6\n"),
                }
            }
            Some("--drift") => drift = true,
            _ => return diagnostic(stderr, "data puzzle: unexpected option\n"),
        }
        i += 1;
    }
    let (Some(time_column), Some(value_column), Some(period), Some(cutoff)) =
        (time_col, value_col, period, cutoff)
    else {
        return diagnostic(
            stderr,
            "data puzzle: --time, --value, --period, and --cutoff are required\n",
        );
    };
    let bytes = match read_regular_bytes(csv_path, MAX_CLI_FIELD_CSV_BYTES) {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("data puzzle: {e}\n")),
    };
    let req = HarmonicCsvRequest {
        time_column,
        value_column,
        sigma_column: sigma_col,
        quality_column: quality_col,
        time_unit,
        value_unit,
        period,
        harmonics,
        include_linear_drift: drift,
        holdout_start_time: None,
        gap_threshold: 0.05,
    };
    match evaluate_hidden_trace_puzzle_csv(&bytes, &req, cutoff, None) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("data puzzle failed: {e}\n")),
    }
}

fn run_data_scale(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut req = ScaleQualificationRequest::default();
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--rows") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<u64>().ok())
                {
                    Some(n) => req.total_rows = n,
                    None => return diagnostic(stderr, "data scale: invalid --rows\n"),
                }
            }
            Some("--partitions") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(n) => req.num_partitions = n,
                    None => return diagnostic(stderr, "data scale: invalid --partitions\n"),
                }
            }
            Some("--workers") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(n) => req.workers = n,
                    None => return diagnostic(stderr, "data scale: invalid --workers\n"),
                }
            }
            Some("--tiles") => {
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(n) => req.tile_count = n,
                    None => return diagnostic(stderr, "data scale: invalid --tiles\n"),
                }
            }
            Some("--no-faults") => req.inject_faults = false,
            Some("--no-serial-check") => req.verify_against_serial = false,
            _ => return diagnostic(stderr, "data scale: unexpected option\n"),
        }
        i += 1;
    }
    match run_scale_qualification(&req) {
        Ok(json) => output(format!("{json}\n").as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("data scale failed: {e}\n")),
    }
}

fn extract_json_string_field<'a>(doc: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("\"{key}\":\"");
    let (_, tail) = doc.split_once(&needle)?;
    let (val, _) = tail.split_once('"')?;
    Some(val)
}

fn benchmark_in_process_gdext(
    iterations: usize,
    expected_cold_sha: Option<&str>,
) -> Result<String, String> {
    let n = iterations.clamp(1, 2000);
    let cold_t0 = std::time::Instant::now();
    let cold_json =
        fart_gdext::NativeEnclosureBridge::eval_offgrid_bench_json(1, 123.5, 1.15, 0.77, 1_045.0)?;
    let gdext_cold_ms = cold_t0.elapsed().as_secs_f64() * 1000.0;
    let cold_sha = extract_json_string_field(&cold_json, "record_sha256")
        .filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| "gdext eval missing valid 64-hex record_sha256".to_owned())?
        .to_owned();
    let parity = expected_cold_sha.is_some_and(|w| w == cold_sha);
    if !parity {
        return Err("gdext payload SHA-256 diverged from worker cold_record_sha256".to_owned());
    }

    let mut latencies_ms = Vec::with_capacity(n);
    for i in 0..n {
        let frac = (i as f64) / (n.max(1) as f64);
        let t0 = std::time::Instant::now();
        let _ = fart_gdext::NativeEnclosureBridge::eval_offgrid_bench_json(
            (i as u64) + 2,
            60.0 + 130.0 * frac,
            0.6 + 1.3 * frac,
            0.65 + 0.2 * frac,
            500.0 + 2_500.0 * frac,
        )?;
        latencies_ms.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    latencies_ms.sort_by(f64::total_cmp);
    let median_ms = latencies_ms[latencies_ms.len() / 2];
    let p95_idx = (((latencies_ms.len() as f64) * 0.95).ceil() as usize).saturating_sub(1);
    let p95_ms = latencies_ms[p95_idx.min(latencies_ms.len() - 1)];
    let max_ms = *latencies_ms.last().unwrap_or(&median_ms);
    let raw_list = latencies_ms
        .iter()
        .map(|v| format!("{v:.6}"))
        .collect::<Vec<_>>()
        .join(",");

    Ok(format!(
        "\"compare_gdext\":{{\"iterations\":{n},\"gdext_cold_ms\":{gdext_cold_ms:.6},\"gdext_median_ms\":{median_ms:.6},\"gdext_p95_ms\":{p95_ms:.6},\"gdext_max_ms\":{max_ms:.6},\"gdext_cold_record_sha256\":\"{cold_sha}\",\"gdext_payload_parity\":{parity},\"raw_latencies_ms\":[{raw_list}]}}"
    ))
}

fn run_data_worker_bench(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut iterations = 10usize;
    let mut compare_gdext = false;
    let mut seen_iterations = false;
    let mut seen_compare_gdext = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].to_str() {
            Some("--iterations") => {
                if seen_iterations {
                    return diagnostic(stderr, "data worker-bench: duplicate --iterations\n");
                }
                seen_iterations = true;
                i += 1;
                match args
                    .get(i)
                    .and_then(|v| v.to_str())
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    Some(n) => iterations = n,
                    None => return diagnostic(stderr, "data worker-bench: invalid --iterations\n"),
                }
            }
            Some("--compare-gdext") => {
                if seen_compare_gdext {
                    return diagnostic(stderr, "data worker-bench: duplicate --compare-gdext\n");
                }
                seen_compare_gdext = true;
                compare_gdext = true;
            }
            _ => return diagnostic(stderr, "data worker-bench: unexpected option\n"),
        }
        i += 1;
    }
    match benchmark_bench_worker(iterations) {
        Ok(json) => {
            if !compare_gdext {
                return output(format!("{json}\n").as_bytes(), stdout, stderr);
            }
            let expected_sha = extract_json_string_field(&json, "cold_record_sha256");
            match benchmark_in_process_gdext(iterations, expected_sha) {
                Ok(cmp_fragment) => {
                    let trimmed = json.trim_end();
                    let Some(prefix) = trimmed.strip_suffix('}') else {
                        return diagnostic(stderr, "data worker-bench: malformed base JSON\n");
                    };
                    let combined = format!("{prefix},{cmp_fragment}}}\n");
                    output(combined.as_bytes(), stdout, stderr)
                }
                Err(e) => diagnostic(
                    stderr,
                    &format!("data worker-bench --compare-gdext failed: {e}\n"),
                ),
            }
        }
        Err(e) => diagnostic(stderr, &format!("data worker-bench failed: {e}\n")),
    }
}

fn next_non_flag_str(args: &[OsString], idx: usize) -> Option<&str> {
    args.get(idx)
        .and_then(|v| v.to_str())
        .filter(|s| !s.is_empty() && !s.starts_with("--"))
}

fn parse_f64_quad(slice: &[OsString]) -> Result<(f64, f64, f64, f64), String> {
    if slice.len() != 4 {
        return Err("expected 4 numeric values: VOLUME_ML AREA_MM2 CD OVERPRESSURE_PA".to_owned());
    }
    let mut out = [0.0_f64; 4];
    for (idx, raw) in slice.iter().enumerate() {
        let v = raw
            .to_str()
            .and_then(|s| s.parse::<f64>().ok())
            .filter(|x| x.is_finite())
            .ok_or_else(|| format!("invalid finite numeric argument at position {}", idx + 1))?;
        out[idx] = v;
    }
    Ok((out[0], out[1], out[2], out[3]))
}

fn read_regular_bytes(path: &OsString, max_bytes: u64) -> Result<Vec<u8>, String> {
    let file = open_regular_nonblock(path.as_os_str())
        .map_err(|e| format!("cannot open regular input file: {e}"))?;
    let mut buf = Vec::new();
    file.take(max_bytes + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read input file: {e}"))?;
    if (buf.len() as u64) > max_bytes {
        return Err(format!("input file exceeds {max_bytes} byte limit"));
    }
    Ok(buf)
}

fn read_regular_utf8(path: &OsString, max_bytes: u64) -> Result<String, String> {
    let bytes = read_regular_bytes(path, max_bytes)?;
    String::from_utf8(bytes).map_err(|_| "input file is not valid UTF-8".to_owned())
}
