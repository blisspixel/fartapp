//! Integration tests for Wave 8: Plumeprint 2D + terminal glyph, clean-room 3D
//! watertight manifold Fartflake meshes (Euler == 2, STL, GLB, orthographic SVG,
//! flat fallback), artifact comparison, and privacy-linted export cards.

use std::time::{SystemTime, UNIX_EPOCH};

use fart_services::artifact::{
    ExportCardKind, build_plumeprint, compare_fartflakes_json, export_ascii_stl, export_glb,
    export_orthographic_svg, grow_fartflake, privacy_lint, render_export_card, verify_mesh,
    write_artifact_atomic,
};
use fart_services::quick::AcousticPreset;

#[test]
fn plumeprint_fartflake_manifold_stl_glb_and_export_cards_verify() {
    let plume = build_plumeprint(AcousticPreset::ReferencePfft).expect("plume");
    assert_eq!(plume.contour.len(), 12);
    assert!(plume.svg.contains("<svg"));
    assert!(plume.terminal_glyph.contains('O'));
    assert!(plume.to_json().contains("plumeprint_2d"));

    let choked_plume = build_plumeprint(AcousticPreset::Intensity(5)).expect("choked plume");
    assert!(choked_plume.terminal_glyph.contains('#'));

    // Grow both standard and flat-fallback 3D Fartflake meshes and assert exact watertight manifold.
    for (preset, flat) in [
        (AcousticPreset::ReferencePfft, false),
        (AcousticPreset::Intensity(5), false),
        (AcousticPreset::SmallButt, true),
    ] {
        let mesh = grow_fartflake(preset, flat).expect("grow");
        assert!(mesh.verification.verified);
        assert!(mesh.verification.watertight_manifold);
        assert_eq!(mesh.verification.euler_characteristic, 2);
        assert!(mesh.verification.signed_volume_mm3 > 0.0);
        assert!(mesh.to_json().contains("fartflake_3d_manifold"));

        let stl = export_ascii_stl(&mesh);
        assert!(stl.starts_with("solid fartflake_"));
        assert!(stl.contains("endsolid fartflake_"));

        let glb = export_glb(&mesh);
        assert!(glb.starts_with(b"glTF"));
        let ortho = export_orthographic_svg(&mesh);
        assert!(ortho.contains("<svg"));
    }

    // Broken / open mesh must fail manifold verification.
    let bad = verify_mesh(
        &[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        &[[0, 1, 2]],
    );
    assert!(!bad.watertight_manifold);
    assert!(!bad.verified);

    let cmp = compare_fartflakes_json(AcousticPreset::ReferencePfft, AcousticPreset::BigButt)
        .expect("compare");
    assert!(cmp.contains("\"identical_geometry\":false"));

    // All 4 export card kinds pass privacy lint and carry alt text.
    for name in ["witness", "ledger", "boundary", "postcard"] {
        let kind = ExportCardKind::parse(name).expect("kind");
        let card = render_export_card(kind, AcousticPreset::ReferencePfft).expect("card");
        assert!(card.privacy_lint_passed);
        assert!(!card.alt_text.is_empty());
        assert!(card.to_json().contains("fart.export-card/v1"));
    }
    assert!(ExportCardKind::parse("nope").is_none());
    assert!(!privacy_lint("leaked C:\\Users\\secret\\file.json"));
    assert!(!privacy_lint("contact user@gmail.com"));

    // Atomic no-clobber / force publication.
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("fart-wave8-art-{unique}"));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("flake.glb");
    let mesh = grow_fartflake(AcousticPreset::ReferencePfft, false).unwrap();
    write_artifact_atomic(&out, &export_glb(&mesh), false).expect("write");
    assert!(write_artifact_atomic(&out, &export_glb(&mesh), false).is_err());
    write_artifact_atomic(&out, &export_glb(&mesh), true).expect("force");
    assert!(write_artifact_atomic(&dir, b"x", true).is_err());
    let _ = std::fs::remove_dir_all(&dir);
}
