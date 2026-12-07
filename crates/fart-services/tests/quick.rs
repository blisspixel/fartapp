//! Integration tests for `fart quick`: read-only `HumorCue` mutation-isolation
//! proof, vacuum silence proof, atomic WAV publication, and JSON/text output.

use std::time::{SystemTime, UNIX_EPOCH};

use fart_services::quick::{
    AcousticPreset, AudioRenderMode, QuickRunRequest, run_quick, write_wav_atomic,
};

#[test]
fn humor_cue_mutation_isolation_and_vacuum_silence_hold() {
    for preset in [
        AcousticPreset::ReferencePfft,
        AcousticPreset::BigButt,
        AcousticPreset::SmallButt,
        AcousticPreset::Intensity(5),
    ] {
        let with_joke = run_quick(&QuickRunRequest {
            preset,
            no_joke: false,
            sample_rate_hz: 16_000,
            ..Default::default()
        })
        .expect("with joke");
        let without_joke = run_quick(&QuickRunRequest {
            preset,
            no_joke: true,
            sample_rate_hz: 16_000,
            ..Default::default()
        })
        .expect("without joke");

        // Strict mutation-isolation proof: physics and audio digests are bit-identical.
        assert_eq!(
            with_joke.physics_audio_digest,
            without_joke.physics_audio_digest
        );
        assert_eq!(with_joke.wav_sha256, without_joke.wav_sha256);
        assert_eq!(with_joke.wav_bytes, without_joke.wav_bytes);
        assert!(with_joke.humor.caption.is_some());
        assert!(without_joke.humor.caption.is_none());
        assert!(without_joke.humor.suppressed);
        assert!(with_joke.to_json().contains("fart.quick-pfft/v1"));
        assert!(with_joke.to_text().contains("F.A.R.T. Lab Quick Run"));
        for line in with_joke.to_text().lines() {
            assert!(line.len() <= 100, "line too wide: {line}");
            assert!(!line.contains('\x1b'));
        }
    }

    // Vacuum silence proof + diagnostic mode + invalid distance refusal.
    let vac = run_quick(&QuickRunRequest {
        vacuum: true,
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .expect("vacuum");
    assert!(vac.oscillator.vacuum_silence);
    assert!(vac.to_text().contains("vacuum silence"));

    let diag = run_quick(&QuickRunRequest {
        audio_mode: AudioRenderMode::DiagnosticSonification,
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .expect("diagnostic");
    assert!(diag.listening.compliant);

    assert!(
        run_quick(&QuickRunRequest {
            observer_distance_m: 0.0,
            ..Default::default()
        })
        .is_err()
    );
}

#[test]
fn quick_wav_atomic_no_clobber_and_force_work() {
    let report = run_quick(&QuickRunRequest {
        sample_rate_hz: 16_000,
        ..Default::default()
    })
    .expect("quick");
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave5-wav-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let wav_path = dir.join("pfft.wav");

    write_wav_atomic(&wav_path, &report.wav_bytes, false).expect("first write");
    assert!(write_wav_atomic(&wav_path, &report.wav_bytes, false).is_err());
    write_wav_atomic(&wav_path, &report.wav_bytes, true).expect("force replace");
    assert!(write_wav_atomic(&dir, &report.wav_bytes, true).is_err());

    let _ = std::fs::remove_dir_all(&dir);
}
