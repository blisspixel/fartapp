//! Native CLI adapter for Wave 10 (`fart tui` — 2.0 Terminal Lab).

use std::ffi::OsString;
use std::io::Write;

use fart_tui::{TuiConfig, TuiScene, render_tui_frame};

use crate::{diagnostic, help, output};

pub(super) fn run_tui_cmd(args: &[OsString], stdout: &mut dyn Write, stderr: &mut dyn Write) -> u8 {
    let mut cfg = TuiConfig::default();
    let mut i = 0;
    while i < args.len() {
        let a = args[i].to_str().unwrap_or("");
        if a == "-h" || a == "--help" {
            return output(help::TUI.as_bytes(), stdout, stderr);
        } else if a == "--scene" {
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
        } else if a == "--ascii" {
            cfg.unicode = false;
        } else if a == "--screen-reader" {
            cfg.screen_reader = true;
        } else {
            return diagnostic(
                stderr,
                "usage: fart tui [--scene rp1|no-occurrence|chill] [--width cols] [--height rows] [--ascii] [--screen-reader]\n",
            );
        }
        i += 1;
    }

    match render_tui_frame(cfg) {
        Ok(frame) => output(frame.as_bytes(), stdout, stderr),
        Err(e) => diagnostic(stderr, &format!("tui render failed: {e}\n")),
    }
}
