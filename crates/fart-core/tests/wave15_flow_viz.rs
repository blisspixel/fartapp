//! Verification tests for test-stand schlieren, synced replay, and valve topography (#105).

use fart_core::acoustics::{CoupledSynthesisOptions, SourceMorphology};
use fart_core::field::RiemannFlux;
use fart_core::flow_viz::{
    build_test_stand_replay, build_valve_pressure_topography, compute_schlieren_shadowgraph_2d,
    solve_field_schlieren,
};
use fart_core::png_encode::{Colormap, encode_rgb_png, encode_scalar_grid_png, render_ascii_grid};

fn verify_valid_png(bytes: &[u8]) {
    assert!(bytes.len() > 64);
    assert_eq!(&bytes[0..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
    assert_eq!(&bytes[12..16], b"IHDR");
    assert!(bytes.windows(4).any(|w| w == b"IDAT"));
    assert_eq!(&bytes[bytes.len() - 8..bytes.len() - 4], b"IEND");
}

#[test]
fn sod_schlieren_finds_contact_and_shock_and_uniform_is_blank() {
    let sod = solve_field_schlieren("sod-shock-tube", 120, RiemannFlux::Hllc, Colormap::Cividis)
        .expect("sod schlieren");
    assert_eq!(sod.feature_provenance, "computed-euler-density-gradient");
    verify_valid_png(&sod.png_bytes);
    assert!(sod.max_gradient > 1.0);
    // Exact Sod at t=0.2 has contact near x=0.685 and shock near x=0.850.
    assert!(
        sod.detected_peaks
            .iter()
            .any(|&(_, x, _)| (x - 0.685).abs() <= 2.0 / 120.0),
        "expected contact peak near x=0.685, got {:?}",
        sod.detected_peaks
    );
    assert!(
        sod.detected_peaks
            .iter()
            .any(|&(_, x, _)| (x - 0.850).abs() <= 2.0 / 120.0),
        "expected shock peak near x=0.850, got {:?}",
        sod.detected_peaks
    );

    let uniform =
        solve_field_schlieren("uniform", 80, RiemannFlux::Hllc, Colormap::Grayscale).unwrap();
    assert_eq!(uniform.max_gradient, 0.0);
    assert!(uniform.schlieren.iter().all(|&v| v == 0.0));
    verify_valid_png(&uniform.png_bytes);
}

#[test]
fn test_stand_replay_matches_underlying_trace_at_every_frame_and_topography_is_bounded() {
    let morph = SourceMorphology::reference_pfft();
    let opts = CoupledSynthesisOptions::default();
    let replay = build_test_stand_replay(&morph, &opts, 24).expect("replay");
    assert_eq!(replay.frames.len(), 24);
    for frame in &replay.frames {
        let idx = frame.sample_index;
        assert!((frame.audio_sample - replay.raw_audio_samples[idx]).abs() < 1e-12);
        assert!((frame.x1_um - replay.raw_displacements_m[idx][0] * 1.0e6).abs() < 1e-9);
        assert!((frame.x2_um - replay.raw_displacements_m[idx][1] * 1.0e6).abs() < 1e-9);
    }

    let topo = build_valve_pressure_topography(&morph, &opts, 16, 32, Colormap::HighContrast)
        .expect("topography");
    verify_valid_png(&topo.png_bytes);
    assert!(
        topo.nonclaim
            .contains("model-view-not-clinical-measurement")
    );
    assert!(topo.min_max_pressure_pa[0] >= morph.ambient_pressure_pa - 1.0);
}

#[test]
fn png_colormaps_ascii_and_schlieren_error_guards() {
    for (raw, expected) in [
        ("cividis", Colormap::Cividis),
        ("", Colormap::Cividis),
        ("viridis", Colormap::Viridis),
        ("grayscale", Colormap::Grayscale),
        ("gray", Colormap::Grayscale),
        ("high-contrast", Colormap::HighContrast),
        ("hc", Colormap::HighContrast),
    ] {
        let cmap = Colormap::parse(raw).expect(raw);
        assert_eq!(cmap, expected);
        assert!(!cmap.as_str().is_empty());
        let _ = cmap.sample(0.37);
        let _ = cmap.sample(f64::NAN);
    }
    assert!(Colormap::parse("rainbow").is_err());

    assert!(encode_rgb_png(0, 4, &[]).is_err());
    assert!(encode_rgb_png(2049, 1, &vec![0; 2049 * 3]).is_err());
    assert!(encode_rgb_png(1500, 1000, &[]).is_err());
    assert!(encode_rgb_png(2, 2, &[0; 9]).is_err());
    assert!(encode_scalar_grid_png(2049, 1, &vec![0.0; 2049], Colormap::Cividis).is_err());

    let scalar = vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    let png = encode_scalar_grid_png(3, 2, &scalar, Colormap::Viridis).expect("viridis png");
    verify_valid_png(&png);
    let uniform = vec![7.0; 6];
    let png_u = encode_scalar_grid_png(3, 2, &uniform, Colormap::Cividis).expect("uniform png");
    verify_valid_png(&png_u);
    assert!(encode_scalar_grid_png(0, 2, &uniform, Colormap::Cividis).is_err());
    assert!(
        encode_scalar_grid_png(
            3,
            2,
            &[1.0, f64::NAN, 0.0, 0.0, 0.0, 0.0],
            Colormap::Cividis
        )
        .is_err()
    );

    let ascii = render_ascii_grid(3, 2, &scalar, 3, 2);
    assert_eq!(ascii.lines().count(), 2);
    assert!(render_ascii_grid(0, 2, &scalar, 3, 2).is_empty());

    let rho = vec![1.0, 1.2, 1.5, 1.0, 1.0, 1.4, 2.0, 1.0, 1.0, 1.1, 1.3, 1.0];
    let sch = compute_schlieren_shadowgraph_2d(4, 3, 0.1, 0.1, &rho, 0.5).expect("2d schlieren");
    assert_eq!(sch.schlieren.len(), 12);
    assert_eq!(sch.shadowgraph.len(), 12);
    assert!(sch.max_gradient > 0.0);
    assert!(compute_schlieren_shadowgraph_2d(2, 3, 0.1, 0.1, &rho[..6], 0.5).is_err());
    assert!(compute_schlieren_shadowgraph_2d(4, 3, 0.0, 0.1, &rho, 0.5).is_err());
    assert!(compute_schlieren_shadowgraph_2d(4, 3, 0.1, 0.1, &rho, 0.0).is_err());
    let mut bad_rho = rho.clone();
    bad_rho[0] = f64::NAN;
    assert!(compute_schlieren_shadowgraph_2d(4, 3, 0.1, 0.1, &bad_rho, 0.5).is_err());

    assert!(solve_field_schlieren("bogus-case", 80, RiemannFlux::Hllc, Colormap::Cividis).is_err());
}
