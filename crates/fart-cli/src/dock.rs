//! Both surfaces advance the same bounded, local role-scoped lesson.
use crate::{diagnostic, help, output};
use fart_services::{agent_play::PlayRole, dock::Dock};
use std::{
    ffi::OsString,
    io::{self, BufRead, Read, Write},
};

pub(super) fn run(
    args: &[OsString],
    input: &mut dyn Read,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    if crate::has_help_flag(args) {
        return output(help::DOCK.as_bytes(), out, err);
    }
    let flags: Vec<_> = args.iter().map(|a| a.to_str()).collect();
    let (role, json) = match flags.as_slice() {
        [] => (PlayRole::Operator, false),
        [Some("--jsonl")] => (PlayRole::Challenger, true),
        [Some("--spectator")] => (PlayRole::Spectator, true),
        _ => return diagnostic(err, help::DOCK),
    };
    match session(role, json, input, out) {
        Ok(()) => 0,
        Err(e) => diagnostic(err, &format!("dock: {e}\n")),
    }
}

fn session(
    role: PlayRole,
    json: bool,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> io::Result<()> {
    let mut dock = Dock::new(role).map_err(io::Error::other)?;
    let mut reader = io::BufReader::new(input);
    let mut notice: Option<String> = None;
    for _ in 0..32 {
        let obs = dock.observe();
        if json {
            writeln!(out, "{}", obs.json())?;
        } else {
            write!(out, "{}", fart_tui::dock::frame(&obs))?;
            if let Some(msg) = notice.take() {
                write!(out, "({msg}) > ")?;
            }
        }
        out.flush()?;
        if obs.choices.is_empty() {
            return Ok(());
        }
        let mut line = Vec::new();
        let n = reader.by_ref().take(65).read_until(b'\n', &mut line)?;
        if n > 64 {
            return Err(io::Error::other("action exceeds 64 bytes"));
        }
        let trimmed = line.trim_ascii();
        if n == 0 || (!json && trimmed.eq_ignore_ascii_case(b"q")) || (json && trimmed == b"q") {
            return Ok(());
        }
        let choice_raw = std::str::from_utf8(trimmed).unwrap_or("");
        let choice = if json {
            choice_raw.to_owned()
        } else {
            choice_raw.to_ascii_lowercase()
        };
        if let Err(reason) = dock.choose(&choice) {
            if json {
                return Err(io::Error::other(reason));
            }
            notice = Some(reason.to_owned());
        }
    }
    Err(io::Error::other("attempt budget exhausted"))
}
