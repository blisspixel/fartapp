//! Tests for `fart-gdext` (3.0 Native Reference Enclosure bridge).

use fart_gdext::{AutomationAction, EnclosureMode, NativeEnclosureBridge};

#[test]
fn reference_enclosure_tiled_chamber_chill_no_occurrence_and_automation_work() {
    for (name, mode) in [
        ("reference", EnclosureMode::ReferenceEnclosure),
        ("tiled-chamber", EnclosureMode::TiledChamber),
        ("no-occurrence", EnclosureMode::NoOccurrenceConformance),
        ("chill", EnclosureMode::NativeChill),
        ("broadcast", EnclosureMode::NativeBroadcast),
        ("freestyle", EnclosureMode::NativeFreestyle),
        ("campaign", EnclosureMode::NativeCampaign),
    ] {
        assert_eq!(EnclosureMode::parse(name), Some(mode));
        let mut bridge = NativeEnclosureBridge::new(mode, false);
        let frame = bridge.render_frame().expect("frame");
        assert_eq!(frame.presentation_revision, 1);
        assert!(!frame.automation_indicator_visible);
        assert!(!frame.accessibility_tree.is_empty());
        let json = NativeEnclosureBridge::frame_to_json(&frame);
        assert!(json.contains("\"browser_shell\":false"));

        if matches!(
            mode,
            EnclosureMode::NativeBroadcast
                | EnclosureMode::NativeFreestyle
                | EnclosureMode::NativeCampaign
        ) {
            let staging = frame
                .staging
                .as_ref()
                .expect("broadcast/freestyle/campaign staging");
            assert!(!staging.native_only_narrative_truth);
            assert!(!staging.spatial_stage.is_empty());
            assert!(!staging.translation_card_ref.is_empty());
            assert!(!staging.replay_exhibit_ref.is_empty());
            assert!(json.contains("\"native_only_narrative_truth\":false"));
        }

        if mode == EnclosureMode::NoOccurrenceConformance {
            assert!(!frame.spatial_room_active);
            assert!(!frame.audio_active);
            assert!(frame.source_physics_digest.is_none());
        } else {
            assert!(frame.spatial_room_active);
            assert!(frame.source_physics_digest.is_some());
        }
        // Disabled automation driver must refuse actions explicitly.
        assert_eq!(
            bridge.apply_automation(AutomationAction::TriggerDischarge),
            Err("automation_driver_disabled")
        );
    }
    assert!(EnclosureMode::parse("electron").is_none());

    // Opt-in automation driver visibly indicates status and advances synchronized revision.
    let mut auto = NativeEnclosureBridge::new(EnclosureMode::ReferenceEnclosure, true);
    let f1 = auto
        .apply_automation(AutomationAction::TriggerDischarge)
        .unwrap();
    let f2 = auto
        .apply_automation(AutomationAction::ToggleReducedMotion)
        .unwrap();
    let f3 = auto.apply_automation(AutomationAction::StepChill).unwrap();
    assert!(f1.automation_indicator_visible);
    assert_eq!(f2.presentation_revision, 2);
    assert_eq!(f3.mode, EnclosureMode::NativeChill);

    // JSON escaping protects against quotes, backslashes, and control characters in frame fields.
    let mut hostile = f1;
    hostile.projection_label = "label \"quoted\" \\ \n\t\x07".to_owned();
    let escaped = NativeEnclosureBridge::frame_to_json(&hostile);
    assert!(escaped.contains("\\\"quoted\\\" \\\\ \\n\\t\\u0007"));

    // Direct GDExtension off-grid bench, universe, and De Laval nozzle bridge parity.
    let offgrid = NativeEnclosureBridge::eval_offgrid_bench_json(7, 123.5, 1.15, 0.77, 1450.0)
        .expect("offgrid bench");
    assert!(offgrid.contains("\"t99_s\"") && offgrid.contains("\"record_sha256\""));
    let bad_offgrid = NativeEnclosureBridge::eval_offgrid_bench_json(8, 999.0, 0.1, 0.77, 1450.0);
    assert!(bad_offgrid.unwrap_err().contains("out_of_domain"));

    let univ = NativeEnclosureBridge::eval_universe_json(
        "cern-lhc-beamline",
        &Default::default(),
        [100.0, 1.0, 0.8, 930.0],
    )
    .expect("gdext universe");
    assert!(univ.contains("\"continuum_solver_valid\":false"));

    let nozzle = NativeEnclosureBridge::eval_nozzle_json("shock-inside-bell", &Default::default())
        .expect("gdext nozzle");
    assert!(nozzle.contains("\"shock-inside-nozzle\""));
}
