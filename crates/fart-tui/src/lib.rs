//! F.A.R.T. Lab 2.0 Terminal Lab (`fart-tui`): pure-Rust htop-style live
//! instrument cell buffer over `fart-services`, supporting wide/standard/compact/
//! minimum layouts, Unicode & ASCII fallback glyphs, append-only screen-reader
//! mode, hostile escape sanitization, RAII terminal restoration, and both RP-1
//! and no-occurrence conformance scenes without inventing undeclared panes.

pub mod bench;
pub mod dock;

use std::io::Write;

use fart_services::artifact::build_plumeprint;
use fart_services::quick::{AcousticPreset, QuickRunRequest, run_quick};
use fart_services::workspace_catalog::{
    DisplayUnits, WorkspaceId, entries as catalog_entries, format_bench_inputs_for_display,
};
use fart_services::worlds::{Seed256, run_chill_stream};

/// Adaptive terminal layout width tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutBand {
    /// Wide multi-pane instrument (`>= 120` columns).
    Wide,
    /// Standard dual-column instrument (`80..119` columns).
    Standard,
    /// Compact stacked instrument (`50..79` columns).
    Compact,
    /// Minimum / below-minimum degraded banner (`< 50` columns).
    Minimum,
}

impl LayoutBand {
    /// Classify a terminal width in columns into its adaptive layout band.
    pub const fn from_width(cols: usize) -> Self {
        if cols >= 120 {
            Self::Wide
        } else if cols >= 80 {
            Self::Standard
        } else if cols >= 50 {
            Self::Compact
        } else {
            Self::Minimum
        }
    }

    /// Stable label.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wide => "wide",
            Self::Standard => "standard",
            Self::Compact => "compact",
            Self::Minimum => "minimum",
        }
    }
}

/// Terminal rendering scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiScene {
    /// Biology-neutral Reference Pfft (`ref:rp1:v1`) live instrument.
    ReferencePfft,
    /// Deliberate no-occurrence conformance scene: refuses to invent gas,
    /// geometry, acoustics, emitter, or narrative panes.
    NoOccurrence,
    /// Scoreless offline Chill Mode stream pane.
    Chill,
}

impl TuiScene {
    /// Parse a CLI scene token.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "rp1" | "reference" => Some(Self::ReferencePfft),
            "no-occurrence" => Some(Self::NoOccurrence),
            "chill" => Some(Self::Chill),
            _ => None,
        }
    }

    /// Copyable CLI equivalent command for this TUI view (every TUI action has a CLI equivalent).
    pub const fn cli_equivalent(self) -> &'static str {
        match self {
            Self::ReferencePfft => "fart quick --preset reference --format text",
            Self::NoOccurrence => "fart capability inspect conformance.no-occurrence@v0alpha1",
            Self::Chill => "fart chill --seed 4004 --count 3",
        }
    }
}

/// Configuration for rendering a single deterministic Terminal Lab frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TuiConfig {
    /// Viewport width in columns.
    pub width: usize,
    /// Viewport height in rows.
    pub height: usize,
    /// True to use Unicode box-drawing and sparkline blocks; false for explicit ASCII fallback.
    pub unicode: bool,
    /// True for append-only linear screen-reader output with zero box borders or cursor control.
    pub screen_reader: bool,
    /// Active Terminal Lab scene.
    pub scene: TuiScene,
    /// True to strip playful titles/labels without altering physics or telemetry.
    pub no_joke: bool,
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            width: 100,
            height: 28,
            unicode: true,
            screen_reader: false,
            scene: TuiScene::ReferencePfft,
            no_joke: false,
        }
    }
}

/// Strip ANSI CSI/OSC/DCS/SOS/PM/APC escape sequences, C0/C1 control chars,
/// and Unicode BiDi override/isolate controls so hostile untrusted strings can
/// never inject terminal control codes or spoof display order.
pub fn sanitize_terminal_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{009B}' {
            // 8-bit C1 CSI sequence ends at byte 0x40..=0x7E.
            for next in chars.by_ref() {
                if ('@'..='~').contains(&next) {
                    break;
                }
            }
            continue;
        }
        if matches!(
            c,
            '\u{0090}' | '\u{0098}' | '\u{009D}' | '\u{009E}' | '\u{009F}'
        ) {
            // 8-bit C1 DCS/SOS/OSC/PM/APC ends at BEL, ST (ESC \), or 8-bit ST (\u{009C}).
            while let Some(next) = chars.next() {
                if next == '\x07' || next == '\u{009C}' {
                    break;
                }
                if next == '\x1b' && chars.peek() == Some(&'\\') {
                    chars.next();
                    break;
                }
            }
            continue;
        }
        if c == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    chars.next();
                    // CSI sequence ends at byte 0x40..=0x7E.
                    for next in chars.by_ref() {
                        if ('@'..='~').contains(&next) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | 'X' | '^' | '_') => {
                    chars.next();
                    // OSC/DCS/SOS/PM/APC ends at BEL (\x07), ST (ESC \), or 8-bit ST.
                    while let Some(next) = chars.next() {
                        if next == '\x07' || next == '\u{009C}' {
                            break;
                        }
                        if next == '\x1b' && chars.peek() == Some(&'\\') {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            }
            continue;
        }
        if matches!(
            c,
            '\u{202A}'..='\u{202E}'
                | '\u{2066}'..='\u{2069}'
                | '\u{200E}'
                | '\u{200F}'
                | '\u{061C}'
        ) {
            continue;
        }
        if c.is_control() {
            if c == '\t' {
                out.push(' ');
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Maximum cell-buffer width to guard against unbounded allocation DoS.
pub const MAX_BUFFER_WIDTH: usize = 512;
/// Maximum cell-buffer height to guard against unbounded allocation DoS.
pub const MAX_BUFFER_HEIGHT: usize = 256;

/// Deterministic 2D character cell buffer for snapshot testing and native TTY output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBuffer {
    width: usize,
    height: usize,
    cells: Vec<char>,
}

impl CellBuffer {
    /// Allocate a space-filled `width x height` cell buffer, bounded cleanly to
    /// `1..=MAX_BUFFER_WIDTH` by `1..=MAX_BUFFER_HEIGHT`.
    pub fn new(width: usize, height: usize) -> Self {
        let w = width.clamp(1, MAX_BUFFER_WIDTH);
        let h = height.clamp(1, MAX_BUFFER_HEIGHT);
        let total = w
            .checked_mul(h)
            .unwrap_or(MAX_BUFFER_WIDTH * MAX_BUFFER_HEIGHT);
        Self {
            width: w,
            height: h,
            cells: vec![' '; total],
        }
    }

    /// Viewport width in columns.
    pub const fn width(&self) -> usize {
        self.width
    }

    /// Viewport height in rows.
    pub const fn height(&self) -> usize {
        self.height
    }

    /// Set a single character cell if within bounds (replacing control/BiDi chars with space).
    pub fn set(&mut self, col: usize, row: usize, ch: char) {
        if col < self.width && row < self.height {
            let safe = if ch.is_control()
                || matches!(
                    ch,
                    '\u{202A}'..='\u{202E}'
                        | '\u{2066}'..='\u{2069}'
                        | '\u{200E}'
                        | '\u{200F}'
                        | '\u{061C}'
                ) {
                ' '
            } else {
                ch
            };
            self.cells[row * self.width + col] = safe;
        }
    }

    /// Write sanitized single-line text clipped cleanly to the row width.
    pub fn put_str(&mut self, col: usize, row: usize, text: &str) {
        self.put_str_clipped(col, row, self.width.saturating_sub(col), text, true);
    }

    /// Write sanitized single-line text strictly clipped inside `max_cols`
    /// (with ellipsis when truncated) so text never overwrites box borders.
    pub fn put_str_clipped(
        &mut self,
        col: usize,
        row: usize,
        max_cols: usize,
        text: &str,
        unicode: bool,
    ) {
        if row >= self.height || col >= self.width || max_cols == 0 {
            return;
        }
        let avail = max_cols.min(self.width.saturating_sub(col));
        let clean: Vec<char> = sanitize_terminal_text(text).chars().collect();
        if clean.len() <= avail {
            for (i, ch) in clean.into_iter().enumerate() {
                self.set(col + i, row, ch);
            }
        } else if avail == 1 {
            self.set(col, row, if unicode { '…' } else { '.' });
        } else if unicode {
            for (i, ch) in clean.into_iter().take(avail - 1).enumerate() {
                self.set(col + i, row, ch);
            }
            self.set(col + avail - 1, row, '…');
        } else {
            let keep = avail.saturating_sub(2);
            for (i, ch) in clean.into_iter().take(keep).enumerate() {
                self.set(col + i, row, ch);
            }
            if avail >= 2 {
                self.set(col + keep, row, '.');
                self.set(col + keep + 1, row, '.');
            }
        }
    }

    /// Draw a titled box frame using either Unicode or ASCII borders.
    pub fn draw_box(&mut self, x: usize, y: usize, w: usize, h: usize, title: &str, unicode: bool) {
        if w < 2 || h < 2 || x >= self.width || y >= self.height {
            return;
        }
        let (tl, tr, bl, br, hz, vt) = if unicode {
            ('┌', '┐', '└', '┘', '─', '│')
        } else {
            ('+', '+', '+', '+', '-', '|')
        };
        let x2 = x.saturating_add(w).saturating_sub(1).min(self.width - 1);
        let y2 = y.saturating_add(h).saturating_sub(1).min(self.height - 1);
        self.set(x, y, tl);
        self.set(x2, y, tr);
        self.set(x, y2, bl);
        self.set(x2, y2, br);
        for cx in (x + 1)..x2 {
            self.set(cx, y, hz);
            self.set(cx, y2, hz);
        }
        for cy in (y + 1)..y2 {
            self.set(x, cy, vt);
            self.set(x2, cy, vt);
        }
        if x + 2 < x2 {
            let max_title_cols = x2.saturating_sub(x + 2);
            let clean_title: String = sanitize_terminal_text(&format!(" {title} "))
                .chars()
                .take(max_title_cols)
                .collect();
            self.put_str_clipped(x + 2, y, max_title_cols, &clean_title, unicode);
        }
    }

    /// Render the cell buffer to a multi-line UTF-8 string with no ANSI escapes.
    pub fn to_string_lines(&self) -> String {
        let mut out = String::with_capacity((self.width + 1) * self.height);
        for r in 0..self.height {
            let start = r * self.width;
            for c in 0..self.width {
                out.push(self.cells[start + c]);
            }
            out.push('\n');
        }
        out
    }
}

/// RAII terminal restoration guard guaranteeing cursor visibility and
/// alternate-screen exit on normal return, error, or panic unwind.
pub struct TerminalGuard<'a, W: Write> {
    writer: &'a mut W,
    active: bool,
}

impl<'a, W: Write> TerminalGuard<'a, W> {
    /// Enter alternate screen and hide cursor cleanly.
    pub fn enter(writer: &'a mut W) -> std::io::Result<Self> {
        writer.write_all(b"\x1b[?1049h\x1b[?25l")?;
        writer.flush()?;
        Ok(Self {
            writer,
            active: true,
        })
    }

    /// Write a rendered frame into the managed terminal stream.
    pub fn write_frame(&mut self, frame: &str) -> std::io::Result<()> {
        self.writer.write_all(b"\x1b[H")?;
        self.writer.write_all(frame.as_bytes())?;
        self.writer.flush()
    }
}

impl<W: Write> Drop for TerminalGuard<'_, W> {
    fn drop(&mut self) {
        if self.active {
            let _ = self.writer.write_all(b"\x1b[?25h\x1b[?1049l");
            let _ = self.writer.flush();
            self.active = false;
        }
    }
}

/// Render a sparkline string of length `len` from normalized values in `[0, 1]`.
pub fn render_sparkline(values: &[f64], unicode: bool) -> String {
    let glyphs: &[char] = if unicode {
        &['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
    } else {
        &['.', '_', '-', '=', '+', '*', '#', '@']
    };
    values
        .iter()
        .map(|&v| {
            let idx = ((v.clamp(0.0, 1.0) * (glyphs.len() - 1) as f64).round() as usize)
                .min(glyphs.len() - 1);
            glyphs[idx]
        })
        .collect()
}

/// Render one complete deterministic Terminal Lab frame (either append-only
/// screen-reader transcript or spatial htop-style `CellBuffer`).
pub fn render_tui_frame(config: TuiConfig) -> Result<String, String> {
    render_tui_frame_with_units(config, DisplayUnits::Si)
}

/// Render one complete deterministic Terminal Lab frame with explicit display-only
/// unit selection (`Si` or `Imperial`); solver physics and digests stay strictly SI.
pub fn render_tui_frame_with_units(
    config: TuiConfig,
    units: DisplayUnits,
) -> Result<String, String> {
    let cli_eq = config.scene.cli_equivalent();
    let mut buf = CellBuffer::new(config.width, config.height);
    let w = buf.width();
    let h = buf.height();
    let band = LayoutBand::from_width(w);

    if config.screen_reader {
        return render_screen_reader(config.scene, band, cli_eq, units, config.no_joke);
    }

    let u = config.unicode;
    let glyph_label = if u { "Unicode" } else { "ASCII" };
    let scene_badge = match config.scene {
        TuiScene::ReferencePfft => "RP-1",
        TuiScene::NoOccurrence => "NO-OCC",
        TuiScene::Chill => "CHILL",
    };
    let left_hdr = format!("F.A.R.T. LAB 2.0 [{scene_badge}]");
    let right_hdr = format!("{w}x{h} {} {glyph_label}", band.as_str());
    buf.put_str_clipped(0, 0, w, &left_hdr, u);
    if w > left_hdr.len() + right_hdr.len() + 2 {
        buf.put_str_clipped(w - right_hdr.len(), 0, right_hdr.len(), &right_hdr, u);
    }

    if band == LayoutBand::Minimum || h < 10 {
        buf.put_str_clipped(0, 2, w, "Minimum viewport (need >= 50x10).", u);
        if h > 3 {
            buf.put_str_clipped(0, 3, w, "Resize or pass --screen-reader.", u);
        }
        if h > 5 {
            buf.put_str_clipped(0, 5, w, &format!("CLI: {cli_eq}"), u);
        }
        return Ok(buf.to_string_lines());
    }

    let put_in_box =
        |buf: &mut CellBuffer, bx: usize, bw: usize, row: usize, max_row: usize, text: &str| {
            if row < max_row && bw > 4 {
                buf.put_str_clipped(bx + 2, row, bw - 4, text, u);
            }
        };

    let body_h = h - 2; // rows 1..=(h-2); row h-1 is dedicated footer bar
    let box_bottom = 1 + body_h - 1; // exclusive inner bottom border row

    match config.scene {
        TuiScene::NoOccurrence => {
            buf.draw_box(0, 1, w, body_h, "No-Occurrence Conformance Scene", u);
            put_in_box(
                &mut buf,
                0,
                w,
                3,
                box_bottom,
                "Status: deliberate no-occurrence conformance case",
            );
            put_in_box(
                &mut buf,
                0,
                w,
                4,
                box_bottom,
                "Declared capabilities: outer-report only",
            );
            put_in_box(&mut buf, 0, w, 6, box_bottom, "Omitted (not fabricated):");
            put_in_box(
                &mut buf,
                0,
                w,
                7,
                box_bottom,
                "  gas, geometry, acoustics, emitter, solver, narrative",
            );
            put_in_box(
                &mut buf,
                0,
                w,
                9,
                box_bottom,
                &format!("CLI equivalent: {cli_eq}"),
            );
        }
        TuiScene::Chill => {
            let stream = run_chill_stream(Seed256::from_u64(4004), 3, "en")?;
            buf.draw_box(0, 1, w, body_h, "Chill Mode (Scoreless, Offline)", u);
            put_in_box(
                &mut buf,
                0,
                w,
                3,
                box_bottom,
                "Policy: ephemeral | Scoring: disabled | Offline",
            );
            put_in_box(
                &mut buf,
                0,
                w,
                5,
                box_bottom,
                "#    Habitat                Stop        Elapsed    Digest",
            );
            for (idx, ep) in stream.episodes.iter().enumerate() {
                let row = 6 + idx;
                put_in_box(
                    &mut buf,
                    0,
                    w,
                    row,
                    box_bottom,
                    &format!(
                        "[{:>2}] {:<22} {:<11} {:>7.4} s  {}",
                        idx + 1,
                        ep.world.habitat.as_deref().unwrap_or("vacuum"),
                        ep.stop,
                        ep.elapsed_s,
                        &ep.case_result_digest[..12]
                    ),
                );
            }
            put_in_box(
                &mut buf,
                0,
                w,
                10,
                box_bottom,
                "Re-enactments are distinct encounters; no score retained.",
            );
        }
        TuiScene::ReferencePfft => {
            let rep = run_quick(&QuickRunRequest {
                sample_rate_hz: 16_000,
                no_joke: config.no_joke,
                ..Default::default()
            })?;
            let plume = build_plumeprint(AcousticPreset::ReferencePfft)?;
            let make_spark = |len: usize| -> String {
                let n = len.max(6);
                let src = &rep.flow_sparkline_samples;
                if src.is_empty() {
                    return render_sparkline(&vec![0.0; n], u);
                }
                let vals: Vec<f64> = (0..n)
                    .map(|i| {
                        let pos = (i as f64 / (n - 1) as f64) * (src.len() - 1) as f64;
                        let lo = pos.floor() as usize;
                        let hi = (lo + 1).min(src.len() - 1);
                        let frac = pos - lo as f64;
                        src[lo] + frac * (src[hi] - src[lo])
                    })
                    .collect();
                render_sparkline(&vals, u)
            };

            if band == LayoutBand::Wide && body_h >= 18 {
                // Full 2x2 htop-style quadrant layout.
                let left_w = w / 2;
                let right_w = w - left_w;
                let top_h = body_h / 2;
                let bot_h = body_h - top_h;
                let top_bot = 1 + top_h - 1;
                let bot_y = 1 + top_h;
                let bot_bot = bot_y + bot_h - 1;
                let spark = make_spark(left_w.saturating_sub(20).clamp(12, 28));

                buf.draw_box(0, 1, left_w, top_h, "RP-1 Live Instrument", u);
                buf.draw_box(left_w, 1, right_w, top_h, "Ledger & Plumeprint", u);
                buf.draw_box(0, bot_y, left_w, bot_h, "Acoustics & Safe Listening", u);
                let audit_title = if config.no_joke {
                    "Conservation & Audit"
                } else {
                    "Conservation of Ass & Audit"
                };
                buf.draw_box(left_w, bot_y, right_w, bot_h, audit_title, u);

                // Top-left: Blowdown + milestones + sparkline + regime
                let (_vol_lbl, _area_lbl, _cd_lbl, press_lbl) = format_bench_inputs_for_display(
                    rep.morphology.reservoir_volume_m3 * 1e6,
                    rep.morphology.aperture_area_m2 * 1e6,
                    rep.morphology.discharge_coefficient,
                    rep.morphology.overpressure_pa,
                    units,
                )?;
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    3,
                    top_bot,
                    &format!(
                        "Elapsed (acc): {:.6} s  (legacy: {:.6} s)",
                        rep.accurate_elapsed_s, rep.legacy_elapsed_s
                    ),
                );
                if let Some(ms) = &rep.milestones {
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        4,
                        top_bot,
                        &format!(
                            "Milestones:    t90={:.4}s  t99={:.4}s  t999={:.4}s",
                            ms.t_90_s.unwrap_or(0.0),
                            ms.t_99_s.unwrap_or(0.0),
                            ms.t_999_s.unwrap_or(0.0)
                        ),
                    );
                }
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    5,
                    top_bot,
                    &format!("Flow decay:    {spark}"),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    6,
                    top_bot,
                    &format!("Inputs:        {press_lbl} | {_vol_lbl}"),
                );
                if let Some(reg) = &rep.flow_regime {
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        7,
                        top_bot,
                        &format!(
                            "Regime:        Re_D={:.0}  L/D={:.1}  M0={:.3}",
                            reg.reynolds_d, reg.formation_number_l_d, reg.initial_mach
                        ),
                    );
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        8,
                        top_bot,
                        &format!(
                            "Wave/Vortex:   f_H*t={:.1}  ring_frac={:.4}",
                            reg.helmholtz_periods, reg.gharib_ring_fraction
                        ),
                    );
                }

                // Top-right: Plumeprint glyph + exterior plume
                put_in_box(
                    &mut buf,
                    left_w,
                    right_w,
                    2,
                    top_bot,
                    &format!(
                        "Reach x10%: {:.2} m | Jet power: {:.2e} W",
                        rep.exterior.tenth_velocity_reach_m, rep.exterior.initial_jet_power_w
                    ),
                );
                let glyph_lines: Vec<&str> = plume
                    .terminal_glyph
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .collect();
                let avail_rows = top_bot.saturating_sub(3);
                let start_idx = glyph_lines.len().saturating_sub(avail_rows) / 2;
                for (i, line) in glyph_lines
                    .iter()
                    .skip(start_idx)
                    .take(avail_rows)
                    .enumerate()
                {
                    put_in_box(&mut buf, left_w, right_w, 3 + i, top_bot, line);
                }

                // Bottom-left: Acoustics & Safe Listening
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    bot_y + 2,
                    bot_bot,
                    &format!(
                        "Spring scale:  {:.1} Hz ({})",
                        rep.oscillator.fundamental_flutter_hz, rep.oscillator.model_id
                    ),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    bot_y + 3,
                    bot_bot,
                    &format!(
                        "Radiation:     {:.1} dB SPL at {:.2} m",
                        rep.oscillator.estimated_spl_db.unwrap_or(0.0),
                        rep.oscillator.observer_distance_m
                    ),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    bot_y + 4,
                    bot_bot,
                    &format!(
                        "Sample peak {:.1} dBFS | RMS {:.1} dBFS",
                        rep.listening.true_peak_dbfs, rep.listening.rms_dbfs
                    ),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    bot_y + 5,
                    bot_bot,
                    &format!(
                        "WAV SHA-256:   {} ({:.3} s)",
                        &rep.wav_sha256[..16],
                        rep.listening.duration_s
                    ),
                );

                // Bottom-right: Conservation Audit + uncertainty + digest + nonclaim
                if let Some(audit) = &rep.physics_audit {
                    let st = if audit.textbook_mass_flow_passed {
                        "PASS"
                    } else {
                        "FAIL"
                    };
                    put_in_box(
                        &mut buf,
                        left_w,
                        right_w,
                        bot_y + 2,
                        bot_bot,
                        &format!(
                            "Textbook Phi(r): {st} (rel err {:.1e})",
                            audit.textbook_mass_flow_rel_err
                        ),
                    );
                }
                if let Some(br) = rep
                    .flow_regime
                    .as_ref()
                    .and_then(|r| r.uncertainty_bracket.as_ref())
                {
                    put_in_box(
                        &mut buf,
                        left_w,
                        right_w,
                        bot_y + 3,
                        bot_bot,
                        &format!(
                            "Cd uncertainty:  [{:.4} .. {:.4}] s",
                            br.min_elapsed_s, br.max_elapsed_s
                        ),
                    );
                }
                put_in_box(
                    &mut buf,
                    left_w,
                    right_w,
                    bot_y + 4,
                    bot_bot,
                    &format!("Physics+Audio:   {}", &rep.physics_audio_digest[..16]),
                );
                if let Some(cap) = &rep.humor.caption {
                    put_in_box(
                        &mut buf,
                        left_w,
                        right_w,
                        bot_y + 5,
                        bot_bot,
                        &format!("Cue:             {cap}"),
                    );
                }
                put_in_box(
                    &mut buf,
                    left_w,
                    right_w,
                    bot_y + 6,
                    bot_bot,
                    "Nonclaim:        Verified continuum model; no bio claim.",
                );
            } else if matches!(band, LayoutBand::Wide | LayoutBand::Standard) {
                let left_w = w / 2;
                let right_w = w - left_w;
                let spark = make_spark(left_w.saturating_sub(18).clamp(10, 20));
                buf.draw_box(0, 1, left_w, body_h, "RP-1 Live Instrument", u);
                buf.draw_box(left_w, 1, right_w, body_h, "Ledger & Plumeprint", u);

                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    3,
                    box_bottom,
                    &format!("Elapsed (acc): {:.6} s", rep.accurate_elapsed_s),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    4,
                    box_bottom,
                    &format!("Elapsed (leg): {:.6} s", rep.legacy_elapsed_s),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    5,
                    box_bottom,
                    &format!("Flow decay:    {spark}"),
                );
                if let Some(reg) = &rep.flow_regime {
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        7,
                        box_bottom,
                        &format!(
                            "Re_D={:.0}  L/D={:.1}",
                            reg.reynolds_d, reg.formation_number_l_d
                        ),
                    );
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        8,
                        box_bottom,
                        &format!(
                            "f_H*t={:.1}  ring={:.4}",
                            reg.helmholtz_periods, reg.gharib_ring_fraction
                        ),
                    );
                }
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    10,
                    box_bottom,
                    &format!(
                        "Acoustics:     {:.1} Hz, {:.1} dB",
                        rep.oscillator.fundamental_flutter_hz,
                        rep.oscillator.estimated_spl_db.unwrap_or(0.0)
                    ),
                );
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    11,
                    box_bottom,
                    &format!("Sample peak: {:.1} dBFS", rep.listening.true_peak_dbfs),
                );
                if let Some(audit) = &rep.physics_audit {
                    let st = if audit.textbook_mass_flow_passed {
                        "PASS"
                    } else {
                        "FAIL"
                    };
                    put_in_box(
                        &mut buf,
                        0,
                        left_w,
                        12,
                        box_bottom,
                        &format!(
                            "Phi(r) audit:  {st} ({:.1e})",
                            audit.textbook_mass_flow_rel_err
                        ),
                    );
                }
                put_in_box(
                    &mut buf,
                    0,
                    left_w,
                    14,
                    box_bottom,
                    "Nonclaim: verified model only.",
                );

                put_in_box(
                    &mut buf,
                    left_w,
                    right_w,
                    3,
                    box_bottom,
                    &format!("Digest: {}", &rep.physics_audio_digest[..16]),
                );
                for (i, line) in plume.terminal_glyph.lines().enumerate() {
                    let row = 5 + i;
                    if row >= box_bottom {
                        break;
                    }
                    put_in_box(&mut buf, left_w, right_w, row, box_bottom, line);
                }
            } else {
                let spark = make_spark(w.saturating_sub(16).clamp(10, 18));
                buf.draw_box(0, 1, w, body_h, "RP-1 Compact", u);
                put_in_box(
                    &mut buf,
                    0,
                    w,
                    3,
                    box_bottom,
                    &format!(
                        "Elapsed: {:.6} s (leg {:.6} s)",
                        rep.accurate_elapsed_s, rep.legacy_elapsed_s
                    ),
                );
                if let Some(ms) = &rep.milestones
                    && let Some(t99) = ms.t_99_s
                {
                    put_in_box(
                        &mut buf,
                        0,
                        w,
                        4,
                        box_bottom,
                        &format!("t_0.99:  {t99:.6} s"),
                    );
                }
                put_in_box(&mut buf, 0, w, 5, box_bottom, &format!("Decay:   {spark}"));
                if let Some(reg) = &rep.flow_regime {
                    put_in_box(
                        &mut buf,
                        0,
                        w,
                        6,
                        box_bottom,
                        &format!(
                            "Regime:  Re_D={:.0} L/D={:.1} ring={:.3}",
                            reg.reynolds_d, reg.formation_number_l_d, reg.gharib_ring_fraction
                        ),
                    );
                }
                put_in_box(
                    &mut buf,
                    0,
                    w,
                    7,
                    box_bottom,
                    &format!(
                        "Spring: {:.0} Hz | {:.1} dB SPL | RMS {:.1} dBFS",
                        rep.oscillator.fundamental_flutter_hz,
                        rep.oscillator.estimated_spl_db.unwrap_or(0.0),
                        rep.listening.rms_dbfs
                    ),
                );
                put_in_box(
                    &mut buf,
                    0,
                    w,
                    8,
                    box_bottom,
                    &format!("Digest:  {}", &rep.physics_audio_digest[..16]),
                );
                put_in_box(
                    &mut buf,
                    0,
                    w,
                    9,
                    box_bottom,
                    "Nonclaim: verified model only; no bio claim.",
                );
            }
        }
    }

    // Dedicated bottom status bar with full copyable CLI equivalent.
    let footer = if w >= cli_eq.len() + 42 {
        format!("CLI: {cli_eq}  |  --scene rp1|no-occurrence|chill")
    } else {
        format!("CLI: {cli_eq}")
    };
    buf.put_str_clipped(0, h - 1, w, &footer, u);

    Ok(buf.to_string_lines())
}

fn render_screen_reader(
    scene: TuiScene,
    band: LayoutBand,
    cli_eq: &str,
    units: DisplayUnits,
    no_joke: bool,
) -> Result<String, String> {
    let mut out = format!(
        "Terminal Lab Screen-Reader Mode (layout={}, units={})\nCLI equivalent: {cli_eq}\n",
        band.as_str(),
        units.as_str()
    );
    match scene {
        TuiScene::NoOccurrence => {
            out.push_str("Scene: no-occurrence conformance case. No gas, geometry, sound, or emitter panes invented.\n");
        }
        TuiScene::Chill => {
            let stream = run_chill_stream(Seed256::from_u64(4004), 3, "en")?;
            out.push_str(&stream.to_text());
        }
        TuiScene::ReferencePfft => {
            let rep = run_quick(&QuickRunRequest {
                sample_rate_hz: 16_000,
                no_joke,
                ..Default::default()
            })?;
            if units == DisplayUnits::Imperial {
                let (v, a, cd, p) = format_bench_inputs_for_display(
                    rep.morphology.reservoir_volume_m3 * 1e6,
                    rep.morphology.aperture_area_m2 * 1e6,
                    rep.morphology.discharge_coefficient,
                    rep.morphology.overpressure_pa,
                    units,
                )?;
                out.push_str(&format!(
                    "Display units (Imperial, solver SI): volume={v}, area={a}, {cd}, overpressure={p}\n"
                ));
            }
            out.push_str(&rep.to_text());
        }
    }
    let sanitized: String = out
        .lines()
        .map(sanitize_terminal_text)
        .collect::<Vec<_>>()
        .join("\n");
    Ok(format!("{sanitized}\n"))
}

/// Render the five-workspace help overlay across `CellBuffer` layout tiers or screen-reader mode.
pub fn render_workspace_help(
    width: usize,
    height: usize,
    unicode: bool,
    screen_reader: bool,
) -> String {
    let mut buf = CellBuffer::new(width, height);
    let w = buf.width();
    let h = buf.height();
    let band = LayoutBand::from_width(w);
    if screen_reader {
        let mut out = format!(
            "Terminal Lab Workspace Help Screen-Reader Mode (layout={})\nCLI equivalent: fart catalog --format text\n",
            band.as_str()
        );
        for ws in WorkspaceId::ALL {
            let cmds = catalog_entries()
                .iter()
                .filter(|e| e.workspace == ws)
                .map(|e| e.command)
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!(
                "Workspace {} ({}): {}. Commands: {}. CLI: fart catalog --workspace {}\n",
                ws.title(),
                ws.as_str(),
                ws.summary(),
                cmds,
                ws.as_str()
            ));
        }
        return out;
    }

    let glyph_label = if unicode { "Unicode" } else { "ASCII" };
    let hdr = "F.A.R.T. LAB [WORKSPACES]";
    let right = format!("{w}x{h} {} {glyph_label}", band.as_str());
    buf.put_str_clipped(0, 0, w, hdr, unicode);
    if w > hdr.len() + right.len() + 2 {
        buf.put_str_clipped(w - right.len(), 0, right.len(), &right, unicode);
    }
    if band == LayoutBand::Minimum || h < 10 {
        buf.put_str_clipped(0, 2, w, "Minimum viewport (need >= 50x10).", unicode);
        if h > 4 {
            buf.put_str_clipped(0, 4, w, "CLI: fart catalog --format text", unicode);
        }
        return buf.to_string_lines();
    }

    let body_h = h - 2;
    let box_bottom = 1 + body_h - 1;
    buf.draw_box(
        0,
        1,
        w,
        body_h,
        "Five Task Workspaces (Ctrl+K / ?)",
        unicode,
    );
    let mut row = 3usize;
    for ws in WorkspaceId::ALL {
        if row >= box_bottom {
            break;
        }
        let cmds = catalog_entries()
            .iter()
            .filter(|e| e.workspace == ws)
            .take(5)
            .map(|e| e.command)
            .collect::<Vec<_>>()
            .join(", ");
        let line = format!("{:<23} | {}", ws.title(), cmds);
        buf.put_str_clipped(2, row, w.saturating_sub(4), &line, unicode);
        row += 1;
        if row < box_bottom && band != LayoutBand::Compact {
            let sub = format!(
                "  CLI: fart catalog --workspace {:<8} | {}",
                ws.as_str(),
                ws.summary()
            );
            buf.put_str_clipped(2, row, w.saturating_sub(4), &sub, unicode);
            row += 1;
        }
    }
    buf.put_str_clipped(
        0,
        h - 1,
        w,
        "CLI: fart catalog --format json  |  --workspaces --units si|imperial",
        unicode,
    );
    buf.to_string_lines()
}
