//! F.A.R.T. Lab 2.0 Terminal Lab (`fart-tui`): pure-Rust htop-style live
//! instrument cell buffer over `fart-services`, supporting wide/standard/compact/
//! minimum layouts, Unicode & ASCII fallback glyphs, append-only screen-reader
//! mode, hostile escape sanitization, RAII terminal restoration, and both RP-1
//! and no-occurrence conformance scenes without inventing undeclared panes.

use std::io::Write;

use fart_services::artifact::build_plumeprint;
use fart_services::quick::{AcousticPreset, QuickRunRequest, run_quick};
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
}

impl Default for TuiConfig {
    fn default() -> Self {
        Self {
            width: 100,
            height: 28,
            unicode: true,
            screen_reader: false,
            scene: TuiScene::ReferencePfft,
        }
    }
}

/// Strip ANSI CSI/OSC escape sequences and C0/C1 control characters so hostile
/// untrusted strings can never inject terminal control codes.
pub fn sanitize_terminal_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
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
                Some(']') => {
                    chars.next();
                    // OSC sequence ends at BEL (\x07) or ST (ESC \).
                    while let Some(next) = chars.next() {
                        if next == '\x07' {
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

/// Deterministic 2D character cell buffer for snapshot testing and native TTY output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellBuffer {
    width: usize,
    height: usize,
    cells: Vec<char>,
}

impl CellBuffer {
    /// Allocate a space-filled `width x height` cell buffer.
    pub fn new(width: usize, height: usize) -> Self {
        let w = width.max(1);
        let h = height.max(1);
        Self {
            width: w,
            height: h,
            cells: vec![' '; w * h],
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

    /// Set a single character cell if within bounds.
    pub fn set(&mut self, col: usize, row: usize, ch: char) {
        if col < self.width && row < self.height {
            self.cells[row * self.width + col] = ch;
        }
    }

    /// Write sanitized single-line text clipped cleanly to the row width.
    pub fn put_str(&mut self, col: usize, row: usize, text: &str) {
        if row >= self.height || col >= self.width {
            return;
        }
        let clean = sanitize_terminal_text(text);
        for (i, ch) in clean.chars().enumerate() {
            if col + i >= self.width {
                break;
            }
            self.set(col + i, row, ch);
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
        let x2 = (x + w - 1).min(self.width - 1);
        let y2 = (y + h - 1).min(self.height - 1);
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
            self.put_str(x + 2, y, &format!(" {title} "));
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
    let band = LayoutBand::from_width(config.width);
    let cli_eq = config.scene.cli_equivalent();

    if config.screen_reader {
        return render_screen_reader(config.scene, band, cli_eq);
    }

    let mut buf = CellBuffer::new(config.width, config.height);
    let glyph_label = if config.unicode {
        "Unicode"
    } else {
        "ASCII-fallback"
    };
    buf.put_str(
        0,
        0,
        &format!(
            "F.A.R.T. Lab 2.0 Terminal Lab | layout={} | {} | CLI: {}",
            band.as_str(),
            glyph_label,
            cli_eq
        ),
    );

    if band == LayoutBand::Minimum || config.height < 10 {
        buf.put_str(
            0,
            2,
            "Minimum viewport: resize >= 50x10 or use --screen-reader.",
        );
        buf.put_str(0, 3, &format!("CLI equivalent: {cli_eq}"));
        return Ok(buf.to_string_lines());
    }

    match config.scene {
        TuiScene::NoOccurrence => {
            buf.draw_box(
                0,
                1,
                config.width,
                config.height - 2,
                "No-Occurrence Conformance Scene",
                config.unicode,
            );
            buf.put_str(2, 3, "Status: deliberate no-occurrence conformance case");
            buf.put_str(2, 4, "Declared capabilities: outer-report only");
            buf.put_str(
                2,
                6,
                "Omitted (not fabricated): gas, geometry, acoustics, emitter, solver, narrative",
            );
            buf.put_str(2, 8, &format!("CLI equivalent: {cli_eq}"));
        }
        TuiScene::Chill => {
            let stream = run_chill_stream(Seed256::from_u64(4004), 3, "en")?;
            buf.draw_box(
                0,
                1,
                config.width,
                config.height - 2,
                "Chill Mode (Scoreless, Offline)",
                config.unicode,
            );
            buf.put_str(
                2,
                3,
                "Policy: ephemeral | Scoring: disabled | Radio: optional",
            );
            for (idx, ep) in stream.episodes.iter().enumerate() {
                buf.put_str(
                    2,
                    5 + idx * 2,
                    &format!(
                        "[{}] {} | stop={} | {:.4}s | {}",
                        idx + 1,
                        ep.world.habitat.as_deref().unwrap_or("vacuum"),
                        ep.stop,
                        ep.elapsed_s,
                        &ep.case_result_digest[..12]
                    ),
                );
            }
        }
        TuiScene::ReferencePfft => {
            let rep = run_quick(&QuickRunRequest {
                sample_rate_hz: 16_000,
                ..Default::default()
            })?;
            let plume = build_plumeprint(AcousticPreset::ReferencePfft)?;
            let spark_vals = [
                1.0, 0.86, 0.72, 0.59, 0.47, 0.36, 0.26, 0.17, 0.09, 0.03, 0.0,
            ];
            let spark = render_sparkline(&spark_vals, config.unicode);

            if matches!(band, LayoutBand::Wide | LayoutBand::Standard) {
                let left_w = config.width / 2;
                let right_w = config.width - left_w;
                buf.draw_box(
                    0,
                    1,
                    left_w,
                    config.height - 2,
                    "RP-1 Live Instrument",
                    config.unicode,
                );
                buf.draw_box(
                    left_w,
                    1,
                    right_w,
                    config.height - 2,
                    "Ledger & Plumeprint",
                    config.unicode,
                );
                buf.put_str(
                    2,
                    3,
                    &format!("Elapsed (acc): {:.6} s", rep.accurate_elapsed_s),
                );
                buf.put_str(
                    2,
                    4,
                    &format!("Elapsed (leg): {:.6} s", rep.legacy_elapsed_s),
                );
                buf.put_str(2, 5, &format!("Flow decay:    {spark}"));
                if let Some(reg) = &rep.flow_regime {
                    buf.put_str(
                        2,
                        7,
                        &format!(
                            "Re_D={:.0}  L/D={:.1}",
                            reg.reynolds_d, reg.formation_number_l_d
                        ),
                    );
                    buf.put_str(
                        2,
                        8,
                        &format!(
                            "f_H*t={:.1}  ring={:.4}",
                            reg.helmholtz_periods, reg.gharib_ring_fraction
                        ),
                    );
                }
                buf.put_str(
                    2,
                    10,
                    &format!("ITU-T H.872:   compliant={}", rep.listening.compliant),
                );
                buf.put_str(
                    left_w + 2,
                    3,
                    &format!("Digest: {}", &rep.physics_audio_digest[..16]),
                );
                for (i, line) in plume
                    .terminal_glyph
                    .lines()
                    .take(config.height.saturating_sub(7))
                    .enumerate()
                {
                    buf.put_str(left_w + 2, 5 + i, line);
                }
            } else {
                buf.draw_box(
                    0,
                    1,
                    config.width,
                    config.height - 2,
                    "RP-1 Compact",
                    config.unicode,
                );
                buf.put_str(2, 3, &format!("Elapsed: {:.6} s", rep.accurate_elapsed_s));
                buf.put_str(2, 4, &format!("Decay:   {spark}"));
                buf.put_str(2, 5, &format!("H.872:   {}", rep.listening.compliant));
                buf.put_str(
                    2,
                    6,
                    &format!("Digest:  {}", &rep.physics_audio_digest[..12]),
                );
            }
        }
    }

    Ok(buf.to_string_lines())
}

fn render_screen_reader(scene: TuiScene, band: LayoutBand, cli_eq: &str) -> Result<String, String> {
    let mut out = format!(
        "Terminal Lab Screen-Reader Mode (layout={})\nCLI equivalent: {cli_eq}\n",
        band.as_str()
    );
    match scene {
        TuiScene::NoOccurrence => {
            out.push_str("Scene: no-occurrence conformance case. No gas, geometry, sound, or emitter panes invented.\n");
        }
        TuiScene::Chill => {
            let stream = run_chill_stream(Seed256::from_u64(4004), 2, "en")?;
            out.push_str(&stream.to_text());
        }
        TuiScene::ReferencePfft => {
            let rep = run_quick(&QuickRunRequest {
                sample_rate_hz: 16_000,
                ..Default::default()
            })?;
            out.push_str(&rep.to_text());
        }
    }
    Ok(out)
}
