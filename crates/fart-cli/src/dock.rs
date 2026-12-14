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
    let flags: Vec<_> = args.iter().map(|a| a.to_str()).collect();
    let (role, json) = match flags.as_slice() {
        [Some("--help" | "-h")] => return output(help::DOCK.as_bytes(), out, err),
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
    for _ in 0..32 {
        let obs = dock.observe();
        if json {
            writeln!(out, "{}", obs.json())?;
        } else {
            write!(out, "{}", fart_tui::dock::frame(&obs))?;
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
        if n == 0 || line.trim_ascii() == b"q" {
            return Ok(());
        }
        if let Err(reason) = dock.choose(std::str::from_utf8(line.trim_ascii()).unwrap_or("")) {
            if json {
                return Err(io::Error::other(reason));
            }
            writeln!(out, "{reason}")?;
        }
    }
    Err(io::Error::other("attempt budget exhausted"))
}
