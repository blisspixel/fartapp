//! CLI integration tests for Wave 10 (`fart tui` — 2.0 Terminal Lab).

use std::ffi::OsString;
use std::io::Cursor;

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = fart_cli::run(&os, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn wave10_tui_cli_renders_all_scenes_layouts_ascii_and_screen_reader() {
    assert_eq!(run_cli(&["help", "tui"]).0, 0);
    assert_eq!(run_cli(&["tui", "--help"]).0, 0);

    let (c1, o1, _) = run_cli(&["tui", "--scene", "rp1", "--width", "120", "--height", "30"]);
    assert_eq!(c1, 0);
    assert!(o1.contains("RP-1 Live Instrument"));

    let (c2, o2, _) = run_cli(&[
        "tui",
        "--scene",
        "no-occurrence",
        "--width",
        "80",
        "--height",
        "24",
        "--ascii",
    ]);
    assert_eq!(c2, 0);
    assert!(o2.contains("Omitted (not fabricated)"));

    let (c3, o3, _) = run_cli(&["tui", "--scene", "chill", "--screen-reader"]);
    assert_eq!(c3, 0);
    assert!(o3.contains("Screen-Reader Mode"));

    for bad in [
        vec!["tui", "--scene", "bad"],
        vec!["tui", "--width", "5"],
        vec!["tui", "--height", "2"],
        vec!["tui", "--unknown"],
    ] {
        assert_ne!(run_cli(&bad).0, 0);
    }
}

#[test]
fn interactive_commands_use_the_supplied_stream_and_match_quick() {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let args = ["tui", "--live", "--screen-reader"].map(OsString::from);
    let mut input = Cursor::new(b"p\n4\ni\nq\n");
    assert_eq!(fart_cli::run(&args, &mut input, &mut out, &mut err), 0);
    let text = String::from_utf8(out).unwrap();
    let json = run_cli(&["quick", "--preset", "4", "--format", "json"]).1;
    let data: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(text.contains(&data["physics_audio_digest"].as_str().unwrap()[..16]));
    assert!(text.contains("vs run 03"));
    assert!(!text.contains("H.872 compliant"));
    assert_ne!(run_cli(&["tui", "--live", "--unknown"]).0, 0);
}
