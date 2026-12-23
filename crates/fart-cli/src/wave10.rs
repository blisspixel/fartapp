//! Native CLI adapter for Wave 10 (`fart tui` — 2.0 Terminal Lab).

use std::ffi::OsString;
use std::io::Write;

use fart_services::workspace_catalog::DisplayUnits;
use fart_tui::{TuiConfig, TuiScene, render_tui_frame_with_units, render_workspace_help};

use crate::{diagnostic, help, output};

pub(super) fn run_tui_cmd(
    args: &[OsString],
    stdin: &mut dyn std::io::Read,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if crate::has_help_flag(args) {
        return output(help::TUI.as_bytes(), stdout, stderr);
    }
    if args.iter().any(|v| v == "--live") {
        let mut units = DisplayUnits::Si;
        let mut i = 0usize;
        while i < args.len() {
            match args[i].to_str() {
                Some("--live" | "--ascii" | "--screen-reader") => i += 1,
                Some("--units") => {
                    i += 1;
                    let Some(u) = args
                        .get(i)
                        .and_then(|v| v.to_str())
                        .and_then(DisplayUnits::parse)
                    else {
                        return diagnostic(stderr, "invalid --units; use si or imperial\n");
                    };
                    units = u;
                    i += 1;
                }
                _ => {
                    return diagnostic(
                        stderr,
                        "usage: fart tui --live [--ascii] [--screen-reader] [--units si|imperial]\n",
                    );
                }
            }
        }
        use std::io::IsTerminal;
        let reader = args.iter().any(|v| v == "--screen-reader");
        let color = !reader
            && std::io::stdin().is_terminal()
            && std::io::stdout().is_terminal()
            && std::env::var_os("NO_COLOR").is_none();
        return match fart_tui::bench::session_with_units(
            stdin,
            stdout,
            reader,
            !args.iter().any(|v| v == "--ascii"),
            color,
            units,
        ) {
            Ok(()) => 0,
            Err(e) => diagnostic(stderr, &format!("terminal session: {e}\n")),
        };
    }
    let mut cfg = TuiConfig::default();
    let mut workspaces_view = false;
    let mut units = DisplayUnits::Si;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "--scene" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(TuiScene::parse)
            {
                Some(s) => cfg.scene = s,
                None => {
                    return diagnostic(
                        stderr,
                        "invalid --scene; use rp1, no-occurrence, or chill\n",
                    );
                }
            }
        } else if a == "--width" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(w) if (20..=240).contains(&w) => cfg.width = w,
                _ => return diagnostic(stderr, "invalid --width; use 20..240\n"),
            }
        } else if a == "--height" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(|v| v.parse::<usize>().ok())
            {
                Some(h) if (8..=120).contains(&h) => cfg.height = h,
                _ => return diagnostic(stderr, "invalid --height; use 8..120\n"),
            }
        } else if a == "--units" {
            i += 1;
            match args
                .get(i)
                .and_then(|v| v.to_str())
                .and_then(DisplayUnits::parse)
            {
                Some(u) => units = u,
                None => return diagnostic(stderr, "invalid --units; use si or imperial\n"),
            }
        } else if a == "--workspaces" {
            workspaces_view = true;
        } else if a == "--ascii" {
            cfg.unicode = false;
        } else if a == "--screen-reader" {
            cfg.screen_reader = true;
        } else if a == "--no-joke" {
            cfg.no_joke = true;
        } else {
            return diagnostic(
                stderr,
                "usage: fart tui [--dock | --live | --workspaces | --scene rp1|no-occurrence|chill] [--width cols] [--height rows] [--ascii] [--screen-reader] [--no-joke] [--units si|imperial]\n",
            );
        }
        i += 1;
    }

    if workspaces_view {
        let frame = render_workspace_help(cfg.width, cfg.height, cfg.unicode, cfg.screen_reader);
        return output(frame.as_bytes(), stdout, stderr);
    }

    match render_tui_frame_with_units(cfg, units) {
        Ok(frame) => output(frame.as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("tui render failed: {e}\n")),
    }
}
