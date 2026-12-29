//! Parity and negative-control tests for the layered acoustic instrument stage
//! and truthful replay contract (Issue #143).

use std::fs;
use std::path::PathBuf;

use fart_services::multiverse::{soundboard_bundle_json, world_voices_bundle_json};
use serde_json::Value;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn verify_stage_script_contract(src: &str) -> Result<(), String> {
    let required_tokens = [
        "stage_layer_housing",
        "stage_layer_depth",
        "stage_layer_trace",
        "effective_stage_layers",
        "toggle_soundboard_stage",
        "toggle_stage_layer",
        "replay_clock_state",
        "soundboard_parity_snapshot",
        "\"silent-vacuum\"",
        "\"static-reduced-motion\"",
        "\"audio-est\"",
        "\"viewer-preview\"",
        "SCHEMATIC CUTAWAY",
        "NO ACOUSTIC MEDIUM",
        "Normalized Peak Envelope",
        "get_playback_position",
    ];
    for tok in required_tokens {
        if !src.contains(tok) {
            return Err(format!("missing required stage contract token: {tok}"));
        }
    }
    let forbidden = ["googly", "cartoon puff"];
    let lower = src.to_ascii_lowercase();
    for bad in forbidden {
        if lower.contains(bad) {
            return Err(format!("forbidden cartoon token found: {bad}"));
        }
    }
    Ok(())
}

#[test]
fn soundboard_quiet_loud_and_vacuum_artifacts_are_deterministic_and_bounded() {
    let sb_raw_a = soundboard_bundle_json().expect("soundboard bundle A");
    let sb_raw_b = soundboard_bundle_json().expect("soundboard bundle B");
    assert_eq!(
        sb_raw_a, sb_raw_b,
        "soundboard bundle must be deterministic"
    );

    let sb: Value = serde_json::from_str(&sb_raw_a).expect("parse soundboard json");
    let presets = sb["presets"].as_array().expect("presets array");
    assert_eq!(presets.len(), 6);

    let quiet = presets
        .iter()
        .find(|p| p["id"] == "stealth-poot")
        .expect("quiet preset stealth-poot");
    let loud = presets
        .iter()
        .find(|p| p["id"] == "rocket-pfft")
        .expect("loud preset rocket-pfft");

    for entry in [quiet, loud] {
        let digest = entry["record_sha256"].as_str().expect("64-hex digest");
        assert_eq!(digest.len(), 64);
        let peaks = entry["waveform_peaks"].as_array().expect("64 peaks");
        assert_eq!(peaks.len(), 64);
        let mut max_peak = 0.0_f64;
        for v in peaks {
            let x = v.as_f64().expect("numeric peak");
            assert!((0.0..=1.0).contains(&x), "peak out of [0, 1]: {x}");
            max_peak = max_peak.max(x);
        }
        assert!(max_peak > 0.05, "active preset must carry non-silent peaks");
        assert!(entry["fundamental_hz"].as_f64().unwrap_or(0.0) > 10.0);
        assert!(
            entry["intersample_true_peak_dbfs"]
                .as_f64()
                .unwrap_or(-200.0)
                > -100.0,
            "active preset must expose unnormalized 4x true peak"
        );
    }

    assert_ne!(
        quiet["record_sha256"], loud["record_sha256"],
        "quiet and loud presets must have distinct acoustic digests"
    );

    let voices_raw = world_voices_bundle_json().expect("world voices bundle");
    let voices_doc: Value = serde_json::from_str(&voices_raw).expect("parse voices json");
    let voices = voices_doc["voices"].as_array().expect("voices array");
    let moon = voices
        .iter()
        .find(|v| v["id"] == "moon-vacuum")
        .expect("moon-vacuum voice");
    assert_eq!(moon["vacuum_silence"].as_bool(), Some(true));
    let moon_peaks = moon["waveform_peaks"].as_array().expect("moon peaks");
    assert_eq!(moon_peaks.len(), 64);
    assert!(
        moon_peaks
            .iter()
            .all(|v| v.as_f64().is_some_and(|x| x == 0.0)),
        "lunar vacuum must carry exact all-zero waveform peaks"
    );
    assert!(
        moon["intersample_true_peak_dbfs"].as_f64().unwrap_or(0.0) <= -140.0,
        "lunar vacuum must report exact digital silence floor"
    );
}

#[test]
fn godot_enclosure_stage_contract_and_planted_negative_controls() {
    let gd_path = repo_root().join("native/godot/scripts/enclosure.gd");
    let src = fs::read_to_string(&gd_path).expect("read enclosure.gd");
    verify_stage_script_contract(&src).expect("enclosure.gd satisfies #143 stage contract");

    // Planted negative controls: removing an honest clock label or injecting cartoon text fails closed.
    let missing_preview = src.replace("\"viewer-preview\"", "\"live-fake\"");
    assert!(
        verify_stage_script_contract(&missing_preview).is_err(),
        "removing viewer-preview clock state must fail contract verification"
    );

    let missing_hc_cutaway = src.replace("SCHEMATIC CUTAWAY", "PHOTO");
    assert!(
        verify_stage_script_contract(&missing_hc_cutaway).is_err(),
        "removing schematic cutaway label must fail contract verification"
    );

    let with_cartoon = format!("{src}\n# googly eyes\n");
    assert!(
        verify_stage_script_contract(&with_cartoon).is_err(),
        "reintroducing cartoon art terms must fail contract verification"
    );
}
