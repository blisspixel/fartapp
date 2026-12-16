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
