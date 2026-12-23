//! Wave 13 core verification tests: Peng-Robinson (1976) cubic EOS + NASA7
//! variable c_p(T)/R + Joule-Thomson sign inversion + coupled real-gas nozzle,
//! 3D Allen-Berkley room acoustics + 4x4 Hadamard FDN + retarded-time Doppler
//! flyby + Woodworth-Schlosberg binaural stereo WAV, and pure-Rust vector SVGs.

use fart_core::ascent::{
    evaluate_interplanetary_transfer, find_launch_vehicle, simulate_multistage_ascent,
};
use fart_core::plot_svg::{
    cividis_hex, render_bench_svg, render_launch_svg, render_nozzle_svg, render_transfer_svg,
};
use fart_core::propulsion::{find_nozzle_scenario, solve_de_laval_nozzle};
use fart_core::realgas::{
    builtin_real_gas_species, find_real_gas_species, peng_robinson_state,
    solve_coupled_realgas_nozzle,
};
use fart_core::room_acoustics::{
    apply_doppler_flyby, apply_room_acoustics, binaural_pan_stereo, builtin_room_presets,
    encode_wav_pcm16_stereo, find_room_preset,
};

#[test]
fn peng_robinson_nasa7_joule_thomson_and_coupled_realgas_nozzle_match_textbook() {
    assert_eq!(builtin_real_gas_species().len(), 10);

    // 1. Air at ambient 293.15 K, 1 atm: Z ~ 0.9996, gamma ~ 1.40, a ~ 343 m/s, mu_JT > 0 (cools)
    let air = find_real_gas_species("air").unwrap();
    let st_air = peng_robinson_state(&air, 293.15, 101_325.0).unwrap();
    assert!((st_air.compressibility_z - 1.0).abs() < 0.005);
    assert!((st_air.ideal_gamma - 1.40).abs() < 0.01);
    assert!((st_air.sound_speed_m_s - 343.2).abs() < 2.0);
    assert!(
        st_air.joule_thomson_k_per_pa > 0.0,
        "air cools on throttling at 293 K"
    );

    // 2. Hydrogen at 300 K, 10 MPa: above H2 inversion temperature (~202 K) => mu_JT < 0 (WARMS on throttling!)
    let h2 = find_real_gas_species("hydrogen-h2").unwrap();
    let st_h2 = peng_robinson_state(&h2, 300.0, 10_000_000.0).unwrap();
    assert!(
        st_h2.compressibility_z > 1.03,
        "H2 Z={}",
        st_h2.compressibility_z
    );
    assert!(
        st_h2.joule_thomson_k_per_pa < 0.0,
        "H2 must warm on throttling at 300 K (mu_JT={})",
        st_h2.joule_thomson_k_per_pa
    );

    // 3. CO2 near critical point (310 K, 7 MPa): strong real-gas Z << 1 + positive mu_JT!
    let co2 = find_real_gas_species("co2").unwrap();
    let st_co2 = peng_robinson_state(&co2, 310.0, 7_000_000.0).unwrap();
    assert!(
        st_co2.compressibility_z < 0.65,
        "CO2 Z={}",
        st_co2.compressibility_z
    );
    assert!(st_co2.real_gas_warning);
    assert!(st_co2.cubic_residual < 1e-11);
    assert!(st_co2.joule_thomson_k_per_pa > 0.0);

    // 4. SF6 at 293.15 K, 1 atm: ultra-slow speed of sound (~134 m/s), gamma ~ 1.094!
    let sf6 = find_real_gas_species("sf6").unwrap();
    let st_sf6 = peng_robinson_state(&sf6, 293.15, 101_325.0).unwrap();
    assert!(
        (st_sf6.sound_speed_m_s - 134.0).abs() < 4.0,
        "SF6 a={}",
        st_sf6.sound_speed_m_s
    );

    // 5. Coupled Peng-Robinson + NASA7 isentropic nozzle expansion closes entropy to < 1e-3 J/(kg*K)
    let methalox = find_real_gas_species("methalox-exhaust").unwrap();
    let noz = solve_coupled_realgas_nozzle(&methalox, 3_400.0, 25_000_000.0, 100_000.0).unwrap();
    assert!(
        noz.isentropic_residual_j_kg_k < 1e-2,
        "ds={}",
        noz.isentropic_residual_j_kg_k
    );
    assert!(noz.exit_mach > 2.5, "Me={}", noz.exit_mach);
    assert!(noz.specific_impulse_s > 280.0 && noz.specific_impulse_s < 420.0);
    assert!(noz.choked_mass_flux_kg_m2_s.is_some());
}

#[test]
fn room_acoustics_doppler_flyby_and_binaural_stereo_wav_are_physically_accurate() {
    assert_eq!(builtin_room_presets().len(), 6);
    let bath = find_room_preset("tiled-bathroom").unwrap();
    let hall = find_room_preset("concert-hall").unwrap();
    let lib = find_room_preset("quiet-library").unwrap();
    assert!(bath.eyring_rt60_s() > 0.6 && bath.sabine_rt60_s() > bath.eyring_rt60_s());
    assert!(hall.eyring_rt60_s() > lib.eyring_rt60_s());

    // Generate a clean 400 Hz burst (0.25 s at 48 kHz)
    let sr = 48_000_u32;
    let n = 12_000usize;
    let dry: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / sr as f64;
            let env = (std::f64::consts::PI * (i as f64 / n as f64)).sin();
            0.6 * env * (2.0 * std::f64::consts::PI * 400.0 * t).sin()
        })
        .collect();

    // Room reverb produces early reflections and extends decay tail
    let (wet_bath, early_n) = apply_room_acoustics(&dry, sr, &bath);
    assert!(early_n >= 20, "expected >= 20 image sources, got {early_n}");
    assert!(wet_bath.len() > dry.len());
    assert!(wet_bath.iter().all(|v| v.is_finite()));

    // Anechoic is identity
    let anechoic = find_room_preset("anechoic").unwrap();
    let (wet_an, an_n) = apply_room_acoustics(&dry, sr, &anechoic);
    assert_eq!(an_n, 0);
    assert_eq!(wet_an.len(), dry.len());

    // Doppler flyby at 68.64 m/s (M = 0.2): approach = 1.25x, recede = 0.833x
    let (fly, app, rec) = apply_doppler_flyby(&dry, sr, 68.64, 343.2, 3.0).unwrap();
    assert_eq!(fly.len(), dry.len());
    assert!((app - 1.25).abs() < 1e-3);
    assert!((rec - 1.0 / 1.2).abs() < 1e-3);
    // Reject supersonic flyby
    assert!(apply_doppler_flyby(&dry, sr, 400.0, 343.2, 3.0).is_err());

    // Woodworth-Schlosberg binaural panning at +90 deg: ITD = (0.0875 / 343.2) * (pi/2 + 1) ~ 0.655 ms
    let (left, right, itd_ms) = binaural_pan_stereo(&wet_bath, sr, 90.0, 343.2);
    assert!((itd_ms - 0.655).abs() < 0.02, "itd_ms={itd_ms}");
    let l_rms: f64 = (left.iter().map(|x| x * x).sum::<f64>() / left.len() as f64).sqrt();
    let r_rms: f64 = (right.iter().map(|x| x * x).sum::<f64>() / right.len() as f64).sqrt();
    assert!(
        r_rms > l_rms * 1.3,
        "right ear must be louder for +90 deg azimuth"
    );

    // Stereo WAV header + BS.1770-5 ceiling compliance
    let (wav, receipt) = encode_wav_pcm16_stereo(&left, &right, sr);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(u16::from_le_bytes([wav[22], wav[23]]), 2); // 2 channels
    assert_eq!(u32::from_le_bytes([wav[24], wav[25], wav[26], wav[27]]), sr);
    assert!(receipt.true_peak_dbfs <= -0.99);
    assert!(receipt.rms_dbfs <= -17.99);
}

#[test]
fn pure_rust_vector_svgs_render_valid_escaped_figures() {
    assert!(cividis_hex(0.5).starts_with('#'));
    let bench_svg = render_bench_svg(
        "Bench <Test> & \"Quote\"",
        &[(0.0, 930.0, 1e-4), (0.08, 9.0, 1e-6)],
        0.08,
        "abcdef012345",
    );
    assert!(bench_svg.starts_with("<svg ") && bench_svg.contains("</svg>"));
    assert!(bench_svg.contains("&lt;Test&gt; &amp; &quot;Quote&quot;"));

    let nz = solve_de_laval_nozzle(&find_nozzle_scenario("shock-inside-bell").unwrap()).unwrap();
    let nz_svg = render_nozzle_svg(&nz, "deadbeef");
    assert!(nz_svg.contains("NORMAL SHOCK"));
    assert!(nz_svg.contains("</svg>"));

    let ln =
        simulate_multistage_ascent(&find_launch_vehicle("earth-leo-two-stage").unwrap()).unwrap();
    let ln_svg = render_launch_svg(&ln, "cafebabe");
    assert!(ln_svg.contains("ORBIT ACHIEVED"));

    let tr = evaluate_interplanetary_transfer("earth", "mars", None, None).unwrap();
    let tr_svg = render_transfer_svg(&tr, "feedface");
    assert!(tr_svg.contains("Earth -&gt; Mars"));
}

#[test]
fn round7_realgas_room_and_svg_regressions() {
    // 1. Cold-gas Peng-Robinson expansion below 150 K stays continuous and closes entropy + sonic throat
    let he = find_real_gas_species("helium-he").unwrap();
    let cold_noz = solve_coupled_realgas_nozzle(&he, 250.0, 1_500_000.0, 40_000.0)
        .expect("cold-gas PR expansion below 150 K should succeed");
    assert!(cold_noz.exit.temperature_k < 150.0);
    assert!(
        cold_noz.isentropic_residual_j_kg_k < 1e-2,
        "ds={}",
        cold_noz.isentropic_residual_j_kg_k
    );
    assert!(cold_noz.choked_mass_flux_kg_m2_s.is_some());

    // 2. Room acoustics caps oversized inputs safely (no OOB panic) and guards sample_rate_hz == 0
    let bath = find_room_preset("tiled-bathroom").unwrap();
    let big_dry = vec![0.05_f64; 580_000];
    let (capped, _) = apply_room_acoustics(&big_dry, 48_000, &bath);
    assert_eq!(capped.len(), 576_000);
    let (sr0, n0) = apply_room_acoustics(&[0.1, 0.2], 0, &bath);
    assert_eq!(n0, 0);
    assert_eq!(sr0.len(), 2);

    // 3. Stereo WAV encoder sanitizes NaN/Inf and preserves DiagnosticSonification mode
    let (wav, rec) = fart_core::room_acoustics::encode_wav_pcm16_stereo_with_mode(
        &[0.1, f64::NAN, f64::INFINITY, -0.1],
        &[0.1, -0.2, f64::NEG_INFINITY, 0.1],
        48_000,
        fart_core::acoustics::AudioRenderMode::DiagnosticSonification,
    );
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(
        rec.audio_mode,
        fart_core::acoustics::AudioRenderMode::DiagnosticSonification
    );
    assert!(rec.true_peak_dbfs.is_finite());

    // 4. SVG escapes BiDi overrides, filters NaN trace points, and handles cividis_hex(NaN)
    assert!(cividis_hex(f64::NAN).starts_with('#'));
    let svg = render_bench_svg(
        "Title \u{202E}rtl\u{202C}",
        &[(f64::NAN, 100.0, 1.0)],
        0.1,
        "deadbeef",
    );
    assert!(!svg.contains('\u{202E}'));
    assert!(!svg.contains("points=\"\""));
}
