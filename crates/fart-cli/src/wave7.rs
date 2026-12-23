//! Native CLI adapters for Wave 7:
//! `fart symphony`, `fart radio`, `fart mcp`, and `fart a2a`.

use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;

use fart_services::agent_play::{
    MCP_PROTOCOL_VERSION, a2a_agent_card_json, handle_mcp_jsonrpc, run_a2a_task_json,
};
use fart_services::quick::write_wav_atomic;
use fart_services::symphony::{
    SymphonyMode, SymphonyPiece, offline_radio_stations, render_symphony_piece,
    synthesize_pressure_standard_ident, tune_offline_radio_json,
};
use fart_services::worlds::Seed256;

use crate::{diagnostic, help, output};

pub(super) fn run_symphony_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || (args.len() == 1 && matches!(args[0].to_str(), Some("-h" | "--help"))) {
        return output(help::SYMPHONY.as_bytes(), stdout, stderr);
    }
    let op = args[0].to_str().unwrap_or("");
    let mut mode = SymphonyMode::Evidence;
    let mut piece = SymphonyPiece::SnowflakeEtude;
    let mut tuning = 440.0_f64;
    let mut score_only_flag = false;
    let mut sample_rate = 16_000_u32;
    let mut wav_path: Option<&OsStr> = None;
    let mut force = false;
    let mut as_json = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::SYMPHONY.as_bytes(), stdout, stderr);
        } else if a == "--mode" {
            score_only_flag = true;
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(SymphonyMode::parse)
            {
                Some(m) => mode = m,
                None => {
                    return diagnostic(stderr, "invalid --mode; use evidence, concert, or split\n");
                }
            }
        } else if a == "--piece" {
            score_only_flag = true;
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(SymphonyPiece::parse)
            {
                Some(p) => piece = p,
                None => return diagnostic(stderr, "invalid --piece; use etude, canon, or fugue\n"),
            }
        } else if a == "--tuning" {
            score_only_flag = true;
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<f64>().ok())
            {
                Some(t) if t.is_finite() && (220.0..=880.0).contains(&t) => tuning = t,
                _ => return diagnostic(stderr, "invalid --tuning; use 220..880 Hz\n"),
            }
        } else if a == "--sample-rate" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<u32>().ok())
            {
                Some(sr) if (8_000..=48_000).contains(&sr) => sample_rate = sr,
                _ => return diagnostic(stderr, "invalid --sample-rate; use 8000..48000\n"),
            }
        } else if a == "--wav" {
            i += 1;
            let Some(p) = args
                .get(i)
                .map(OsString::as_os_str)
                .filter(|p| crate::is_valid_output_path(p))
            else {
                return diagnostic(stderr, "--wav requires a valid file path\n");
            };
            wav_path = Some(p);
        } else if a == "--force" {
            force = true;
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
        } else {
            return diagnostic(stderr, "unexpected argument for fart symphony\n");
        }
        i += 1;
    }

    let bundle = match op {
        "ident" => {
            if score_only_flag {
                return diagnostic(
                    stderr,
                    "fart symphony ident does not accept --mode, --piece, or --tuning\n",
                );
            }
            synthesize_pressure_standard_ident(sample_rate)
        }
        "score" => render_symphony_piece(mode, piece, tuning, sample_rate),
        _ => return diagnostic(stderr, "usage: fart symphony <ident|score> ...\n"),
    };
    let bundle = match bundle {
        Ok(b) => b,
        Err(e) => return diagnostic(stderr, &format!("symphony failed: {e}\n")),
    };
    if let Some(p) = wav_path
        && let Err(e) = write_wav_atomic(Path::new(p), &bundle.wav_bytes, force)
    {
        return diagnostic(stderr, &format!("symphony wav write failed: {e}\n"));
    }
    let body = if as_json {
        format!("{}\n", bundle.to_json())
    } else {
        bundle.to_text()
    };
    output(body.as_bytes(), stdout, stderr)
}

pub(super) fn run_radio_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::RADIO.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("list") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart radio list\n");
            }
            let mut text =
                String::from("Offline procedural radio stations (zero external APIs):\n");
            for st in offline_radio_stations() {
                text.push_str(&format!(
                    "  {} ({}) - {} ({} BPM)\n",
                    st.id, st.display_name, st.mood, st.bpm
                ));
            }
            output(text.as_bytes(), stdout, stderr)
        }
        Some("tune") => {
            let mut station = "drift".to_owned();
            let mut seed = Seed256::from_u64(937);
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--station" {
                    i += 1;
                    station = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_owned();
                } else if a == "--seed" {
                    i += 1;
                    let raw = args.get(i).and_then(|v| v.to_str()).unwrap_or("");
                    if let Ok(n) = raw.parse::<u64>() {
                        seed = Seed256::from_u64(n);
                    } else if let Ok(s) = Seed256::from_hex(raw) {
                        seed = s;
                    } else {
                        return diagnostic(stderr, "invalid --seed for radio tune\n");
                    }
                } else {
                    return diagnostic(
                        stderr,
                        "usage: fart radio tune [--station drift|night-side|local-medium] [--seed <n|hex>]\n",
                    );
                }
                i += 1;
            }
            match tune_offline_radio_json(&station, seed) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("radio tune failed: {e}\n")),
            }
        }
        _ => diagnostic(stderr, "usage: fart radio <list|tune> ...\n"),
    }
}

pub(super) fn run_mcp_cmd(
    args: &[OsString],
    stdin: &mut dyn Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::MCP.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("describe") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart mcp describe\n");
            }
            let line = format!(
                "{{\"protocolVersion\":\"{MCP_PROTOCOL_VERSION}\",\"transport\":\"stdio\",\"offline\":true}}\n"
            );
            output(line.as_bytes(), stdout, stderr)
        }
        Some("stdio") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart mcp stdio\n");
            }
            const MAX_LINE_BYTES: usize = 65_536;
            const MAX_STREAM_BYTES: usize = 1_048_576;
            const MAX_STDOUT_BYTES: usize = 8 * 1024 * 1024;
            const MAX_MESSAGES: usize = 128;
            const MAX_AUDIO_CALLS: usize = 8;
            const MAX_HEAVY_CALLS: usize = 8;
            const MAX_HEAVY_EVALS: usize = 65_536;
            let mut reader = BufReader::new(stdin);
            let mut total_bytes = 0usize;
            let mut total_out_bytes = 0usize;
            let mut msg_count = 0usize;
            let mut audio_calls = 0usize;
            let mut heavy_calls = 0usize;
            let mut heavy_evals = 0usize;
            let mut buf = Vec::new();
            loop {
                buf.clear();
                let mut limited = (&mut reader).take((MAX_LINE_BYTES + 1) as u64);
                let Ok(n) = limited.read_until(b'\n', &mut buf) else {
                    return diagnostic(stderr, "mcp stdio read failed\n");
                };
                if n == 0 {
                    break;
                }
                if n > MAX_LINE_BYTES {
                    return diagnostic(stderr, "mcp stdio line exceeds 64 KiB limit\n");
                }
                total_bytes += n;
                if total_bytes > MAX_STREAM_BYTES {
                    return diagnostic(stderr, "mcp stdio stream exceeds 1 MiB limit\n");
                }
                let Ok(line) = std::str::from_utf8(&buf) else {
                    return diagnostic(stderr, "mcp stdio input must be valid UTF-8\n");
                };
                if line.trim().is_empty() {
                    continue;
                }
                msg_count += 1;
                if msg_count > MAX_MESSAGES {
                    return diagnostic(stderr, "mcp stdio message count exceeds 128 limit\n");
                }
                if fart_services::agent_play::mcp_requests_audio(line) {
                    audio_calls += 1;
                    if audio_calls > MAX_AUDIO_CALLS {
                        return diagnostic(
                            stderr,
                            "mcp stdio audio tool call budget (8) exceeded\n",
                        );
                    }
                }
                let eval_units = fart_services::agent_play::mcp_heavy_eval_units(line);
                if eval_units > 0 {
                    heavy_calls += 1;
                    heavy_evals = heavy_evals.saturating_add(eval_units);
                    if heavy_calls > MAX_HEAVY_CALLS || heavy_evals > MAX_HEAVY_EVALS {
                        return diagnostic(
                            stderr,
                            "mcp stdio heavy compute tool budget exceeded\n",
                        );
                    }
                }
                let reply = handle_mcp_jsonrpc(line);
                if reply.is_empty() {
                    continue;
                }
                let framed = format!("{reply}\n");
                total_out_bytes = total_out_bytes.saturating_add(framed.len());
                if total_out_bytes > MAX_STDOUT_BYTES {
                    return diagnostic(stderr, "mcp stdio output exceeds 8 MiB limit\n");
                }
                if output(framed.as_bytes(), stdout, stderr) != 0 {
                    return 1;
                }
            }
            0
        }
        _ => diagnostic(stderr, "usage: fart mcp <describe|stdio>\n"),
    }
}

pub(super) fn run_a2a_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    if args.is_empty() || crate::has_help_flag(args) {
        return output(help::A2A.as_bytes(), stdout, stderr);
    }
    match args[0].to_str() {
        Some("card") => {
            if args.len() > 1 {
                return diagnostic(stderr, "unexpected argument for fart a2a card\n");
            }
            output(
                format!("{}\n", a2a_agent_card_json()).as_bytes(),
                stdout,
                stderr,
            )
        }
        Some("task") => {
            let mut method = "tasks/send".to_owned();
            let mut challenge = "G0".to_owned();
            let mut overpressure = 930.0_f64;
            let mut i = 1;
            while i < args.len() {
                let a = args[i].to_str().unwrap_or("");
                if a == "--method" {
                    i += 1;
                    method = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_owned();
                } else if a == "--challenge" {
                    i += 1;
                    challenge = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .unwrap_or("")
                        .to_owned();
                } else if a == "--overpressure" {
                    i += 1;
                    match args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(|v| v.parse::<f64>().ok())
                    {
                        Some(p) if p.is_finite() && p > 0.0 => overpressure = p,
                        _ => {
                            return diagnostic(
                                stderr,
                                "invalid --overpressure; expected finite positive Pa\n",
                            );
                        }
                    }
                } else {
                    return diagnostic(stderr, "unexpected argument for fart a2a task\n");
                }
                i += 1;
            }
            match run_a2a_task_json(&method, &challenge, overpressure) {
                Ok(j) => output(format!("{j}\n").as_bytes(), stdout, stderr),
                Err(e) => diagnostic(stderr, &format!("a2a task failed: {e}\n")),
            }
        }
        _ => diagnostic(stderr, "usage: fart a2a <card|task> ...\n"),
    }
}
