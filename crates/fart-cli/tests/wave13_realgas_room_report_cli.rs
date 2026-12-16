//! Wave 13 end-to-end CLI tests: Peng-Robinson + NASA7 coupled real-gas nozzle,
//! 5-gas laboratory voices (`fart universe gases`), room acoustics + Doppler
//! flyby + binaural stereo WAV on `fart quick`, and `fart report` (md/tex/svg).

use std::ffi::OsString;
use std::io::Cursor;

use serde_json::Value;

fn run_fart(args: &[&str]) -> (u8, String, String) {
    let os_args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::<u8>::new();
    let mut stderr = Vec::<u8>::new();
    let code = fart_cli::run(&os_args, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn peng_robinson_coupled_realgas_and_five_gas_voices_cli() {
    // Peng-Robinson + coupled isentropic nozzle on supercritical methalox
    let (c, o, e) = run_fart(&[
        "propulsion",
        "realgas",
        "methalox-exhaust",
        "--temp-k",
        "3400",
        "--pressure-pa",
        "25000000",
        "--eos",
        "peng-robinson",
        "--coupled",
        "--exit-pa",
        "100000",
    ]);
    assert_eq!(c, 0, "stderr={e}");
    let doc: Value = serde_json::from_str(&o).unwrap();
    assert_eq!(doc["audit"]["eos"], "peng-robinson-1976-nasa7");
    assert!(
        doc["coupled_nozzle"]["specific_impulse_s"]
            .as_f64()
            .unwrap()
            > 280.0
    );
    assert!(
        doc["coupled_nozzle"]["isentropic_residual_j_kg_k"]
            .as_f64()
            .unwrap()
            < 1e-2
    );

    // Hydrogen Joule-Thomson heating (mu_JT < 0 at 300 K)
    let (c2, o2, e2) = run_fart(&[
        "propulsion",
        "realgas",
        "hydrogen-h2",
        "--temp-k",
        "300",
        "--pressure-pa",
        "10000000",
        "--eos",
        "peng-robinson",
    ]);
    assert_eq!(c2, 0, "stderr={e2}");
    let h2: Value = serde_json::from_str(&o2).unwrap();
    assert!(h2["audit"]["joule_thomson_k_per_pa"].as_f64().unwrap() < 0.0);

    // 5-gas laboratory voices (Air, Helium, Methane, CO2, SF6)
    let (cg, og, eg) = run_fart(&["universe", "gases"]);
    assert_eq!(cg, 0, "stderr={eg}");
    let gv: Value = serde_json::from_str(&og).unwrap();
    assert_eq!(gv["schema"], "fart.gas-voices/v1");
    assert_eq!(gv["count"], 5);
    let gases = gv["gases"].as_array().unwrap();
    let he_c = gases.iter().find(|g| g["id"] == "helium-he").unwrap()["sound_speed_m_s"]
        .as_f64()
        .unwrap();
    let sf6_c = gases.iter().find(|g| g["id"] == "sf6").unwrap()["sound_speed_m_s"]
        .as_f64()
        .unwrap();
    assert!(he_c > 950.0 && sf6_c < 145.0, "he={he_c}, sf6={sf6_c}");
    for gas in gases {
        let fun_title = gas["fun_title"].as_str().unwrap();
        let science_title = gas["science_title"].as_str().unwrap();
        let fun_caption = gas["fun_caption"].as_str().unwrap();
        assert_ne!(fun_title, science_title);
        let blob = format!("{fun_title} {fun_caption}").to_ascii_lowercase();
        for word in ["cartoon", "kid", "buddy", "chipmunk", "darth", "monster"] {
            assert!(!blob.contains(word), "{blob} contains {word}");
        }
    }
}

#[test]
fn quick_room_doppler_binaural_stereo_and_lab_report_cli() {
    let dir = std::env::temp_dir().join(format!("fart-wave13-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let wav_path = dir.join("bathroom-flyby-stereo.wav");
    let svg_path = dir.join("nozzle.svg");

    let (cq, oq, eq) = run_fart(&[
        "quick",
        "--preset",
        "whoopee",
        "--room",
        "tiled-bathroom",
        "--flyby",
        "45.0",
        "--azimuth-deg",
        "60.0",
        "--stereo",
        "--wav",
        wav_path.to_str().unwrap(),
        "--force",
        "--format",
        "json",
    ]);
    assert_eq!(cq, 0, "stderr={eq}");
    let qdoc: Value = serde_json::from_str(&oq).unwrap();
    assert_eq!(qdoc["room_acoustics"]["room_id"], "tiled-bathroom");
    assert_eq!(qdoc["room_acoustics"]["channels"], 2);
    assert!(qdoc["room_acoustics"]["eyring_rt60_s"].as_f64().unwrap() > 0.6);
    assert!(
        qdoc["room_acoustics"]["doppler_approach_ratio"]
            .as_f64()
            .unwrap()
            > 1.1
    );
    assert!(qdoc["room_acoustics"]["binaural_itd_ms"].as_f64().unwrap() > 0.3);
    let wav_bytes = std::fs::read(&wav_path).unwrap();
    assert_eq!(&wav_bytes[0..4], b"RIFF");
    assert_eq!(u16::from_le_bytes([wav_bytes[22], wav_bytes[23]]), 2);

    // Publication reports: md, tex, svg across bench, nozzle, launch, transfer
    for (kind, target) in [
        ("bench", "100,1.0,0.8,930"),
        ("nozzle", "shock-inside-bell"),
        ("launch", "earth-leo-two-stage"),
        ("transfer", "earth-mars"),
    ] {
        for fmt in ["md", "tex", "svg"] {
            let (cr, or, er) = run_fart(&["report", kind, target, "--format", fmt]);
            assert_eq!(cr, 0, "report {kind}/{fmt}: {er}");
            match fmt {
                "md" => assert!(or.starts_with("# ") && or.contains("SHA-256")),
                "tex" => assert!(or.contains("\\documentclass") && or.contains("\\toprule")),
                "svg" => assert!(or.starts_with("<svg ") && or.contains("</svg>")),
                _ => unreachable!(),
            }
        }
    }

    // Write atomic SVG report to file
    let (cf, _, ef) = run_fart(&[
        "report",
        "nozzle",
        "shock-inside-bell",
        "--format",
        "svg",
        "--output",
        svg_path.to_str().unwrap(),
        "--force",
    ]);
    assert_eq!(cf, 0, "stderr={ef}");
    assert!(
        std::fs::read_to_string(&svg_path)
            .unwrap()
            .contains("NORMAL SHOCK")
    );

    // Help routing for `fart report --help` and `fart help report`
    assert_eq!(run_fart(&["report", "--help"]).0, 0);
    assert_eq!(run_fart(&["help", "report"]).0, 0);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn round7_quick_and_report_regressions() {
    // 1. Bench report prints real non-zero recoil impulse (not 0.0000e0)
    let (cr, or, er) = run_fart(&["report", "bench", "100,1.0,0.8,930", "--format", "md"]);
    assert_eq!(cr, 0, "stderr={er}");
    assert!(
        !or.contains("| Recoil impulse | 0.0000e0 N"),
        "recoil impulse must be non-zero:\n{or}"
    );

    // 2. Malformed transfer target without '-' or ':' fails closed
    let (cb, _, eb) = run_fart(&["report", "transfer", "earthmars", "--format", "md"]);
    assert_ne!(cb, 0);
    assert!(eb.contains("<from>-<to>"), "stderr={eb}");

    // 3. Invalid --room fails closed even when --vacuum is set
    let (cv, _, ev) = run_fart(&[
        "quick",
        "--vacuum",
        "--room",
        "bogus-room",
        "--format",
        "json",
    ]);
    assert_ne!(cv, 0);
    assert!(ev.contains("unknown room preset"), "stderr={ev}");

    // 4. --vacuum --stereo writes a 2-channel silent WAV
    let dir = std::env::temp_dir().join(format!("fart-r7-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let vac_wav = dir.join("vac-stereo.wav");
    let (cvs, ovs, evs) = run_fart(&[
        "quick",
        "--vacuum",
        "--stereo",
        "--wav",
        vac_wav.to_str().unwrap(),
        "--force",
        "--format",
        "json",
    ]);
    assert_eq!(cvs, 0, "stderr={evs}");
    let vdoc: Value = serde_json::from_str(&ovs).unwrap();
    assert_eq!(vdoc["oscillator"]["vacuum_silence"], true);
    let wbytes = std::fs::read(&vac_wav).unwrap();
    assert_eq!(u16::from_le_bytes([wbytes[22], wbytes[23]]), 2);

    // 5. --mode diagnostic --stereo preserves diagnostic-sonification in listening receipt
    let (cd, od, ed) = run_fart(&[
        "quick",
        "--mode",
        "diagnostic",
        "--stereo",
        "--format",
        "json",
    ]);
    assert_eq!(cd, 0, "stderr={ed}");
    let ddoc: Value = serde_json::from_str(&od).unwrap();
    assert_eq!(ddoc["listening"]["audio_mode"], "diagnostic_sonification");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn wave12_and_wave13_cli_flag_validation_and_help_matrix() {
    // Valid help / short routes
    for args in [
        &["propulsion", "launch", "--help"][..],
        &["propulsion", "transfer", "--help"],
        &["propulsion", "sweep", "--help"],
        &["propulsion", "realgas", "--help"],
        &["propulsion", "list", "--help"],
        &["universe", "gases", "--help"],
        &["report", "nozzle", "--help"],
        &["propulsion", "transfer"],
        &["propulsion", "sweep"],
        &["propulsion", "launch"],
    ] {
        let (c, _, e) = run_fart(args);
        assert_eq!(c, 0, "expected 0 for {args:?}, stderr={e}");
    }

    // Invalid / duplicate / missing-arg / unknown-flag routes fail closed cleanly
    for args in [
        &["propulsion", "bogus"][..],
        &["propulsion", "list", "extra"],
        &["universe", "gases", "extra"],
        &["propulsion", "launch", "v1", "v2"],
        &["propulsion", "launch", "--unknown", "1"],
        &[
            "propulsion",
            "launch",
            "--pitch-kick-deg",
            "5",
            "--pitch-kick-deg",
            "6",
        ],
        &[
            "propulsion",
            "launch",
            "--target-alt-m",
            "200000",
            "--target-alt-m",
            "250000",
        ],
        &["propulsion", "launch", "--pitch-kick-deg", "notnum"],
        &["propulsion", "launch", "no-such-vehicle"],
        &["propulsion", "transfer", "earth"],
        &["propulsion", "transfer", "earth", "mars", "extra"],
        &["propulsion", "transfer", "--unknown", "1"],
        &[
            "propulsion",
            "transfer",
            "--tof-days",
            "200",
            "--tof-days",
            "210",
        ],
        &[
            "propulsion",
            "transfer",
            "--transfer-angle-deg",
            "120",
            "--transfer-angle-deg",
            "130",
        ],
        &["propulsion", "transfer", "--tof-days", "nan"],
        &["propulsion", "transfer", "earth", "earth"],
        &["propulsion", "sweep", "s1", "s2"],
        &["propulsion", "sweep", "--unknown", "1"],
        &["propulsion", "sweep", "--steps", "5", "--steps", "7"],
        &["propulsion", "sweep", "--steps", "abc"],
        &["propulsion", "sweep", "--steps", "99"],
        &["propulsion", "realgas"],
        &[
            "propulsion",
            "realgas",
            "air",
            "extra",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--coupled=yes",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--eos",
            "peng-robinson",
            "--eos",
            "redlich-kwong",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--temp-k",
            "300",
            "--temp-k",
            "350",
            "--pressure-pa",
            "101325",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
            "--pressure-pa",
            "200000",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
            "--exit-pa",
            "50000",
            "--exit-pa",
            "60000",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
            "--bogus",
            "1",
        ],
        &[
            "propulsion",
            "realgas",
            "air",
            "--temp-k",
            "300",
            "--pressure-pa",
            "101325",
            "--eos",
            "bogus",
        ],
        &["report", "nozzle", "t1", "t2"],
        &["report", "nozzle", "--format", "md", "--format", "svg"],
        &["report", "nozzle", "--output", "a.md", "--output", "b.md"],
        &["report", "nozzle", "--output", ""],
        &["report", "nozzle", "--force=1"],
        &["report", "nozzle", "--unknown", "1"],
        &["report", "bogus"],
        &["report", "nozzle", "--format", "pdf"],
        &["quick", "--room", ""],
        &["quick", "--flyby", "nan"],
        &["quick", "--azimuth-deg", "999"],
        &["quick", "--bogus-flag"],
    ] {
        let (c, _, _) = run_fart(args);
        assert_ne!(c, 0, "expected non-zero for {args:?}");
    }
}
