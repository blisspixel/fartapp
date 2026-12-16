//! Comprehensive cell-buffer snapshot, layout tier (`160x48`, `120x36`,
//! `80x24`, `60x18`, below-minimum), Unicode/ASCII fallback, screen-reader,
//! hostile escape sanitization, RAII terminal restoration, and no-occurrence
//! conformance tests for `fart-tui`.

use fart_tui::{
    CellBuffer, LayoutBand, TerminalGuard, TuiConfig, TuiScene, render_sparkline, render_tui_frame,
    sanitize_terminal_text,
};

#[test]
fn all_layouts_scenes_unicode_ascii_and_screen_reader_snapshots_work() {
    for (w, h, want_band) in [
        (160, 48, LayoutBand::Wide),
        (120, 36, LayoutBand::Wide),
        (80, 24, LayoutBand::Standard),
        (60, 18, LayoutBand::Compact),
        (36, 10, LayoutBand::Minimum),
    ] {
        assert_eq!(LayoutBand::from_width(w), want_band);
        for unicode in [true, false] {
            for scene in [
                TuiScene::ReferencePfft,
                TuiScene::NoOccurrence,
                TuiScene::Chill,
            ] {
                let frame = render_tui_frame(TuiConfig {
                    width: w,
                    height: h,
                    unicode,
                    screen_reader: false,
                    scene,
                    no_joke: false,
                })
                .expect("frame");
                assert!(
                    !frame.contains('\x1b'),
                    "raw escape leaked into cell buffer"
                );
                assert_eq!(frame.lines().count(), h);
                if scene == TuiScene::NoOccurrence && w >= 50 {
                    assert!(frame.contains("Omitted (not fabricated)"));
                    assert!(!frame.contains("Flow decay"));
                }
                // Border integrity: every boxed frame keeps its corner glyphs intact.
                if w >= 50 && h >= 10 {
                    let lines: Vec<&str> = frame.lines().collect();
                    let top = lines[1];
                    let bot = lines[h - 2];
                    let (tl, tr, bl, br) = if unicode {
                        ('┌', '┐', '└', '┘')
                    } else {
                        ('+', '+', '+', '+')
                    };
                    assert_eq!(top.chars().next(), Some(tl));
                    assert_eq!(top.chars().last(), Some(tr));
                    assert_eq!(bot.chars().next(), Some(bl));
                    assert_eq!(bot.chars().last(), Some(br));
                }
            }
        }
    }

    // Screen-reader append-only mode works for all 3 scenes with zero ANSI escapes.
    for scene in [
        TuiScene::ReferencePfft,
        TuiScene::NoOccurrence,
        TuiScene::Chill,
    ] {
        let sr = render_tui_frame(TuiConfig {
            screen_reader: true,
            scene,
            ..Default::default()
        })
        .expect("sr");
        assert!(sr.contains("Screen-Reader Mode"));
        assert!(!sr.contains('\x1b'));
    }

    assert_eq!(TuiScene::parse("rp1"), Some(TuiScene::ReferencePfft));
    assert_eq!(
        TuiScene::parse("no-occurrence"),
        Some(TuiScene::NoOccurrence)
    );
    assert_eq!(TuiScene::parse("chill"), Some(TuiScene::Chill));
    assert_eq!(TuiScene::parse("nope"), None);

    // Wave 11: `--no-joke` strips playful quadrant title without altering layout or telemetry.
    let no_joke_frame = render_tui_frame(TuiConfig {
        width: 120,
        height: 30,
        unicode: true,
        screen_reader: false,
        scene: TuiScene::ReferencePfft,
        no_joke: true,
    })
    .expect("no-joke wide");
    assert!(no_joke_frame.contains("Conservation & Audit"));
    assert!(!no_joke_frame.contains("Conservation of Ass"));
}

#[test]
fn hostile_escape_sanitization_cell_buffer_and_raii_terminal_restoration_hold() {
    let hostile = "safe\x1b[31mred\x1b]0;pwned\x07\x1bPdcs_payload\x1b\\\u{202E}bidi\r\n\ttext\x1b]2;osc\x1b\\end";
    let clean = sanitize_terminal_text(hostile);
    assert!(!clean.contains('\x1b'));
    assert!(!clean.contains('\r'));
    assert!(!clean.contains('\x07'));
    assert!(!clean.contains("dcs_payload"));
    assert!(!clean.contains('\u{202E}'));
    assert!(clean.contains("safe") && clean.contains("end"));

    // Huge CellBuffer dimensions clamp safely without overflow or OOM.
    let bounded = CellBuffer::new(usize::MAX, usize::MAX);
    assert_eq!(bounded.width(), fart_tui::MAX_BUFFER_WIDTH);
    assert_eq!(bounded.height(), fart_tui::MAX_BUFFER_HEIGHT);

    // Wide box titles clip cleanly inside the right border corner.
    let mut box_buf = CellBuffer::new(20, 4);
    box_buf.draw_box(0, 0, 10, 4, "VERY_LONG_BOX_TITLE", false);
    let first_line = box_buf.to_string_lines().lines().next().unwrap().to_owned();
    assert_eq!(first_line.chars().nth(9), Some('+'));
    assert_eq!(first_line.chars().nth(10), Some(' '));

    let mut buf = CellBuffer::new(20, 5);
    assert_eq!(buf.width(), 20);
    assert_eq!(buf.height(), 5);
    buf.put_str(0, 0, hostile);
    assert!(!buf.to_string_lines().contains('\x1b'));

    // Sparkline Unicode & ASCII fallback.
    assert_eq!(render_sparkline(&[0.0, 0.5, 1.0], false).len(), 3);
    assert_eq!(render_sparkline(&[0.0, 0.5, 1.0], true).chars().count(), 3);

    // RAII TerminalGuard restores cursor & alternate screen even when dropped cleanly or on unwind.
    let mut sink = Vec::new();
    {
        let mut guard = TerminalGuard::enter(&mut sink).expect("enter");
        guard.write_frame("hello\n").expect("write");
    }
    let bytes = String::from_utf8(sink).unwrap();
    assert!(bytes.starts_with("\x1b[?1049h\x1b[?25l"));
    assert!(bytes.ends_with("\x1b[?25h\x1b[?1049l"));
}

#[test]
fn comparison_bench_retains_results_and_bounds_input() {
    use fart_tui::bench::session;
    let mut bytes = Vec::new();
    session(
        &mut &b"p\n5\ni\n3\nc\n?\nz\nq\n"[..],
        &mut bytes,
        false,
        false,
        false,
    )
    .unwrap();
    let frames = String::from_utf8(bytes).unwrap();
    assert!(frames.contains("vs run 03") && frames.contains("Physics+Audio SHA"));
    assert!(frames.contains("Commands: 1..5"));
    assert!(frames.contains("Choose a listed command"));
    assert!(!frames.contains('\x1b'));
    let mut bytes = Vec::new();
    session(&mut &b"2\n"[..], &mut bytes, true, true, true).unwrap();
    assert!(bytes.is_ascii() && !bytes.contains(&27));
    session(&mut &b"q\n"[..], &mut bytes, false, true, true).unwrap();
    assert!(bytes.contains(&27));
    assert!(session(&mut &[b'x'; 65][..], &mut bytes, false, false, false).is_err());

    // Wave 10 live Multiverse (`u`) and De Laval Nozzle (`n`) TUI overlays cycle cleanly and hide on wrap.
    let mut wave10_out = Vec::new();
    session(
        &mut &b"u\nu\nu\nu\nu\nu\nu\nu\nu\nn\nn\nn\nn\nn\nn\nn\nn\nn\nq\n"[..],
        &mut wave10_out,
        false,
        true,
        false,
    )
    .unwrap();
    let w10 = String::from_utf8(wave10_out).unwrap();
    assert!(w10.contains("earth-standard") && w10.contains("cern-lhc-beamline"));
    assert!(w10.contains("shock-inside-bell") && w10.contains("vacuum-methalox-upper"));
    assert!(
        w10.contains("Hid multiverse overlay.") && w10.contains("Hid De Laval nozzle overlay.")
    );
}
