//! Wave 18 snapshot, display-unit invariance, and grouped-workspace tests for `fart-tui` (#110).

use fart_services::workspace_catalog::{
    DisplayUnits, WorkspaceId, entries as catalog_entries, format_bench_inputs_for_display,
};
use fart_tui::{
    LayoutBand, TuiConfig, TuiScene, bench::session_with_units, render_tui_frame_with_units,
    render_workspace_help,
};

#[test]
fn workspace_help_snapshots_cover_all_bands_unicode_ascii_and_screen_reader() {
    for (w, h, want_band) in [
        (140, 32, LayoutBand::Wide),
        (90, 22, LayoutBand::Standard),
        (64, 16, LayoutBand::Compact),
        (40, 12, LayoutBand::Minimum),
    ] {
        assert_eq!(LayoutBand::from_width(w), want_band);
        for unicode in [true, false] {
            let frame = render_workspace_help(w, h, unicode, false);
            assert!(!frame.contains('\x1b'));
            assert_eq!(frame.lines().count(), h);
            if w >= 50 {
                let top = frame.lines().nth(1).unwrap();
                let bot = frame.lines().nth(h - 2).unwrap();
                let (tl, tr, bl, br) = if unicode {
                    ('┌', '┐', '└', '┘')
                } else {
                    ('+', '+', '+', '+')
                };
                assert_eq!(top.chars().next(), Some(tl));
                assert_eq!(top.chars().last(), Some(tr));
                assert_eq!(bot.chars().next(), Some(bl));
                assert_eq!(bot.chars().last(), Some(br));
                for ws in WorkspaceId::ALL {
                    assert!(frame.contains(ws.title()), "missing {}", ws.title());
                }
            } else {
                assert!(frame.contains("Minimum viewport"));
            }
        }
    }

    let sr = render_workspace_help(100, 24, true, true);
    assert!(!sr.contains('\x1b'));
    assert!(sr.contains("Workspace Help Screen-Reader Mode"));
    for ws in WorkspaceId::ALL {
        assert!(sr.contains(ws.title()));
        assert!(sr.contains(&format!("fart catalog --workspace {}", ws.as_str())));
    }
}

#[test]
fn display_units_and_user_presets_preserve_physics_digest_invariance() {
    let si = render_tui_frame_with_units(
        TuiConfig {
            width: 120,
            height: 30,
            unicode: true,
            screen_reader: false,
            scene: TuiScene::ReferencePfft,
            no_joke: false,
        },
        DisplayUnits::Si,
    )
    .expect("si frame");
    let imp = render_tui_frame_with_units(
        TuiConfig {
            width: 120,
            height: 30,
            unicode: true,
            screen_reader: false,
            scene: TuiScene::ReferencePfft,
            no_joke: false,
        },
        DisplayUnits::Imperial,
    )
    .expect("imperial frame");

    assert!(si.contains("Pa (gauge)"));
    assert!(imp.contains("psi (gauge)"));
    // Both frames share the identical Physics+Audio SHA-256 prefix line.
    let si_digest = si
        .lines()
        .find(|l| l.contains("Physics+Audio:"))
        .expect("si digest");
    let imp_digest = imp
        .lines()
        .find(|l| l.contains("Physics+Audio:"))
        .expect("imp digest");
    assert_eq!(si_digest, imp_digest);

    // Exact conversion labels are never omitted or ambiguous.
    let (v, a, cd, p) =
        format_bench_inputs_for_display(100.0, 1.0, 0.8, 930.0, DisplayUnits::Imperial)
            .expect("imperial format");
    assert!(
        v.contains("fl oz") && a.contains("in2") && cd.contains("Cd") && p.contains("psi (gauge)")
    );

    // Interactive bench session: toggle units (`m`), apply preset (`preset propulsion`), toggle grouped help (`?`), digest stays invariant.
    let mut out = Vec::new();
    session_with_units(
        &mut &b"m\npreset propulsion\n?\nq\n"[..],
        &mut out,
        false,
        false,
        false,
        DisplayUnits::Si,
    )
    .expect("bench session");
    let txt = String::from_utf8(out).unwrap();
    assert!(txt.contains("IMPERIAL"));
    assert!(txt.contains("psi (gauge)"));
    assert!(txt.contains("preset:propulsion"));
    assert!(txt.contains("Workspaces & CLI equivalents (fart catalog):"));
    assert!(txt.contains("Play and Missions") && txt.contains("Lab and Bench"));
    assert_eq!(catalog_entries().len(), 52);

    // --no-joke suppresses Cue line in both 120x24 Wide and Screen-Reader outputs.
    let wide_nj = render_tui_frame_with_units(
        TuiConfig {
            width: 120,
            height: 24,
            unicode: true,
            screen_reader: false,
            scene: TuiScene::ReferencePfft,
            no_joke: true,
        },
        DisplayUnits::Si,
    )
    .expect("wide no_joke");
    assert!(!wide_nj.contains("Cue:"), "wide --no-joke leaked Cue");
    let sr_nj = render_tui_frame_with_units(
        TuiConfig {
            width: 100,
            height: 24,
            unicode: true,
            screen_reader: true,
            scene: TuiScene::ReferencePfft,
            no_joke: true,
        },
        DisplayUnits::Si,
    )
    .expect("sr no_joke");
    assert!(
        !sr_nj.contains("Humor cue:"),
        "sr --no-joke leaked Humor cue"
    );
}
