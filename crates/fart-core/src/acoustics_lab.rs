//! Acoustic measurement lab (`#106`): virtual microphone arrays with Delay-and-Sum
//! & Cross-Spectral Matrix beamforming (`ACO-001`), 2D 1/3-octave SPL maps, Mars CO2
//! vibrational relaxation & planetary sound propagation, and AES69 SOFA HRIR tables
//! with Woodworth-Schlosberg ITD/ILD fallback (`#![forbid(unsafe_code)]`, zero deps).

use std::f64::consts::PI;

use crate::png_encode::{Colormap, encode_scalar_grid_png, render_ascii_grid};
use crate::room_acoustics::encode_wav_pcm16_stereo;

/// Standard AES69-compatible JSON HRIR schema supported by the service SOFA loader.
pub const SOFA_HRIR_JSON_SCHEMA: &str = "sofa.hrir-table/v1";
/// Maximum accepted SOFA HRIR JSON file size (4 MiB).
pub const MAX_SOFA_JSON_BYTES: usize = 4 * 1024 * 1024;
const P_REF_PA: f64 = 20.0e-6;

/// Configuration for a virtual microphone array & beamforming scan (`ACO-001`).
#[derive(Clone, Debug, PartialEq)]
pub struct MicArrayConfig {
    /// Analytic source coordinates `[x, y, z]` (m).
    pub source_pos_m: [f64; 3],
    /// Monopole volume velocity amplitude `Q` (m^3/s).
    pub monopole_q_m3_s: f64,
    /// Dipole force vector `[Fx, Fy, Fz]` (N; zero for pure monopole).
    pub dipole_force_n: [f64; 3],
    /// Tone frequency `f` (Hz).
    pub freq_hz: f64,
    /// Ambient sound speed `c` (m/s).
    pub sound_speed_m_s: f64,
    /// Ambient gas density `rho` (kg/m^3).
    pub ambient_density_kg_m3: f64,
    /// Microphone 3D coordinates `[x, y, z]` (m).
    pub mics_m: Vec<[f64; 3]>,
    /// Scan grid bounds `[x_min, x_max]` and `[y_min, y_max]` at `source_pos_m[2]`.
    pub scan_x_m: [f64; 2],
    /// Scan grid y-axis bounds `[y_min, y_max]`.
    pub scan_y_m: [f64; 2],
    /// Grid resolution per axis (`scan_n x scan_n`).
    pub scan_n: usize,
}

impl Default for MicArrayConfig {
    fn default() -> Self {
        // 9-element spiral/cross phased array at z = 1.5 m looking down at source near [0.15, -0.10, 0.0]
        let mics = vec![
            [-0.40, 0.00, 1.5],
            [0.40, 0.00, 1.5],
            [0.00, -0.40, 1.5],
            [0.00, 0.40, 1.5],
            [-0.25, -0.25, 1.5],
            [0.25, -0.25, 1.5],
            [-0.25, 0.25, 1.5],
            [0.25, 0.25, 1.5],
            [0.00, 0.00, 1.5],
        ];
        Self {
            source_pos_m: [0.15, -0.10, 0.0],
            monopole_q_m3_s: 1.0e-4,
            dipole_force_n: [0.0, 0.0, 0.0],
            freq_hz: 2_000.0,
            sound_speed_m_s: 343.2,
            ambient_density_kg_m3: 1.204,
            mics_m: mics,
            scan_x_m: [-0.8, 0.8],
            scan_y_m: [-0.8, 0.8],
            scan_n: 33,
        }
    }
}

/// Complex pressure reading at one virtual microphone.
#[derive(Clone, Debug, PartialEq)]
pub struct MicReading {
    /// Microphone index.
    pub index: usize,
    /// Distance `r` from source (m).
    pub distance_m: f64,
    /// Cosine directivity angle relative to dipole vector (if dipole active).
    pub dipole_cos_theta: f64,
    /// Real part of complex pressure phasor (Pa).
    pub re_pa: f64,
    /// Imaginary part of complex pressure phasor (Pa).
    pub im_pa: f64,
    /// Pressure magnitude `|p|` (Pa).
    pub mag_pa: f64,
    /// Modeled SPL (dB re 20 uPa RMS).
    pub spl_db: f64,
}

/// Output of `simulate_mic_array` (`ACO-001` & beamforming source localization).
#[derive(Clone, Debug, PartialEq)]
pub struct MicArrayResult {
    /// Schema ID (`"fart.acoustics-array/v1"`).
    pub schema: &'static str,
    /// Acoustic wavelength `lambda = c / f` (m).
    pub wavelength_m: f64,
    /// Array aperture diameter `D` (m).
    pub aperture_diameter_m: f64,
    /// Diffraction Rayleigh resolution limit `lambda * R / D` (m).
    pub rayleigh_resolution_m: f64,
    /// Per-microphone analytic readings.
    pub readings: Vec<MicReading>,
    /// Delay-and-Sum normalized power grid (`scan_n x scan_n`, row-major).
    pub das_map: Vec<f64>,
    /// Cross-Spectral Matrix (diagonal-removed) power grid (`scan_n x scan_n`).
    pub csm_map: Vec<f64>,
    /// Localized `[x, y]` peak from DAS beamformer (m).
    pub das_peak_xy_m: [f64; 2],
    /// Localized `[x, y]` peak from CSM beamformer (m).
    pub csm_peak_xy_m: [f64; 2],
    /// Localization distance error from true source XY (m).
    pub das_error_m: f64,
    /// CSM localization error (m).
    pub csm_error_m: f64,
    /// Encoded PNG beamform map bytes.
    pub png_bytes: Vec<u8>,
    /// Coarse ASCII grid preview.
    pub ascii_preview: String,
    /// Nonclaim distinguishing modeled pressure from calibrated physical measurement.
    pub nonclaim: &'static str,
}

/// Evaluate exact complex analytical monopole + dipole pressure at N virtual microphones
/// and localize the source via Delay-and-Sum & diagonal-removed Cross-Spectral beamforming.
pub fn simulate_mic_array(
    cfg: &MicArrayConfig,
    colormap: Colormap,
) -> Result<MicArrayResult, String> {
    if cfg.mics_m.len() < 2 || cfg.mics_m.len() > 256 {
        return Err("mic array requires 2..=256 microphones".to_owned());
    }
    if !cfg.freq_hz.is_finite() || !(10.0..=50_000.0).contains(&cfg.freq_hz) {
        return Err("freq_hz must be finite in [10, 50000] Hz".to_owned());
    }
    if !cfg.sound_speed_m_s.is_finite() || cfg.sound_speed_m_s <= 10.0 {
        return Err("sound_speed_m_s must be finite and > 10 m/s".to_owned());
    }
    if !cfg.ambient_density_kg_m3.is_finite() || cfg.ambient_density_kg_m3 <= 0.0 {
        return Err("ambient_density_kg_m3 must be finite and > 0".to_owned());
    }
    if !cfg.monopole_q_m3_s.is_finite() || !cfg.dipole_force_n.iter().all(|v| v.is_finite()) {
        return Err("source amplitudes must be finite".to_owned());
    }
    if !cfg.source_pos_m.iter().all(|v| v.is_finite())
        || cfg.mics_m.iter().any(|p| !p.iter().all(|v| v.is_finite()))
    {
        return Err("source and microphone coordinates must be finite".to_owned());
    }
    let scan_n = cfg.scan_n.clamp(9, 129);
    let omega = 2.0 * PI * cfg.freq_hz;
    let k = omega / cfg.sound_speed_m_s;
    let lambda = cfg.sound_speed_m_s / cfg.freq_hz;
    let f_mag = (cfg.dipole_force_n[0].powi(2)
        + cfg.dipole_force_n[1].powi(2)
        + cfg.dipole_force_n[2].powi(2))
    .sqrt();

    let mut readings = Vec::with_capacity(cfg.mics_m.len());
    let mut phasors = Vec::with_capacity(cfg.mics_m.len());
    let mut mean_r = 0.0_f64;

    for (idx, &mpos) in cfg.mics_m.iter().enumerate() {
        let dx = mpos[0] - cfg.source_pos_m[0];
        let dy = mpos[1] - cfg.source_pos_m[1];
        let dz = mpos[2] - cfg.source_pos_m[2];
        let r = (dx * dx + dy * dy + dz * dz).sqrt();
        if !r.is_finite() || r < 1.0e-3 {
            return Err(format!("microphone {idx} distance r={r} must be >= 1 mm"));
        }
        mean_r += r;
        let cos_theta = if f_mag > 0.0 {
            (dx * cfg.dipole_force_n[0] + dy * cfg.dipole_force_n[1] + dz * cfg.dipole_force_n[2])
                / (r * f_mag)
        } else {
            0.0
        };
        // Analytic time-harmonic e^{-i omega t} Green's function (retarded wave e^{+i k r} or e^{-i k r}):
        // Use consistent convention p(r) = amplitude * e^{-i k r}:
        // Monopole: p_mono = (omega * rho * Q / (4*pi*r)) * (-i) * e^{-i k r}
        let inv_4pi_r = 1.0 / (4.0 * PI * r);
        let (sin_kr, cos_kr) = (k * r).sin_cos();
        // e^{-i k r} = cos_kr - i * sin_kr;  -i * e^{-i k r} = -sin_kr - i * cos_kr
        let mono_scale = omega * cfg.ambient_density_kg_m3 * cfg.monopole_q_m3_s * inv_4pi_r;
        let re_m = -mono_scale * sin_kr;
        let im_m = -mono_scale * cos_kr;

        // Dipole radial complex pressure factor along cos_theta:
        // p_dip = cos_theta * F / (4*pi*r) * (1/r + i*k) * e^{-i k r}
        let dip_scale = cos_theta * f_mag * inv_4pi_r;
        let a_d = 1.0 / r;
        let b_d = k;
        // (a_d + i*b_d) * (cos_kr - i*sin_kr) = (a_d*cos_kr + b_d*sin_kr) + i*(b_d*cos_kr - a_d*sin_kr)
        let re_d = dip_scale * (a_d * cos_kr + b_d * sin_kr);
        let im_d = dip_scale * (b_d * cos_kr - a_d * sin_kr);

        let re = re_m + re_d;
        let im = im_m + im_d;
        let mag = re.hypot(im);
        let rms = mag / std::f64::consts::SQRT_2;
        let spl = if rms > 1.0e-18 {
            20.0 * (rms / P_REF_PA).log10()
        } else {
            -144.0
        };
        phasors.push((re, im));
        readings.push(MicReading {
            index: idx,
            distance_m: r,
            dipole_cos_theta: cos_theta,
            re_pa: re,
            im_pa: im,
            mag_pa: mag,
            spl_db: spl,
        });
    }
    mean_r /= cfg.mics_m.len() as f64;

    let mut aperture_d = 0.0_f64;
    for i in 0..cfg.mics_m.len() {
        for j in (i + 1)..cfg.mics_m.len() {
            let a = cfg.mics_m[i];
            let b = cfg.mics_m[j];
            let d = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
            aperture_d = aperture_d.max(d);
        }
    }
    let rayleigh = lambda * mean_r / aperture_d.max(1.0e-4);

    // Beamform over XY grid on the source Z plane using conjugate steering g_m = r_m * e^{-i k r_m}:
    // steering inner product = sum p_m * conj(steering_m) = sum (p_m * r_m * e^{+i k r_m})
    let n_mics = cfg.mics_m.len();
    let mut das_map = vec![0.0_f64; scan_n * scan_n];
    let mut csm_map = vec![0.0_f64; scan_n * scan_n];
    let mut best_das = (f64::NEG_INFINITY, [0.0, 0.0]);
    let mut best_csm = (f64::NEG_INFINITY, [0.0, 0.0]);

    for iy in 0..scan_n {
        let gy = cfg.scan_y_m[0]
            + (cfg.scan_y_m[1] - cfg.scan_y_m[0]) * (iy as f64 / (scan_n - 1) as f64);
        for ix in 0..scan_n {
            let gx = cfg.scan_x_m[0]
                + (cfg.scan_x_m[1] - cfg.scan_x_m[0]) * (ix as f64 / (scan_n - 1) as f64);
            let mut sum_re = 0.0_f64;
            let mut sum_im = 0.0_f64;
            let mut auto_pow = 0.0_f64;
            let mut weight_sq = 0.0_f64;
            for (m_idx, &mpos) in cfg.mics_m.iter().enumerate() {
                let r_g = ((mpos[0] - gx).powi(2)
                    + (mpos[1] - gy).powi(2)
                    + (mpos[2] - cfg.source_pos_m[2]).powi(2))
                .sqrt()
                .max(1.0e-3);
                let (s_g, c_g) = (k * r_g).sin_cos();
                let (pr, pi) = phasors[m_idx];
                // Compensate spreading r_g and phase e^{+i k r_g}: (pr + i*pi)*(c_g + i*s_g) * r_g
                let wr = r_g * (pr * c_g - pi * s_g);
                let wi = r_g * (pr * s_g + pi * c_g);
                sum_re += wr;
                sum_im += wi;
                auto_pow += wr * wr + wi * wi;
                weight_sq += r_g * r_g;
            }
            let total_pow = sum_re * sum_re + sum_im * sum_im;
            let norm = (n_mics as f64 * weight_sq).max(1.0e-18);
            let das_p = total_pow / norm;
            let csm_p = ((total_pow - auto_pow) / norm).max(0.0);
            das_map[iy * scan_n + ix] = das_p;
            csm_map[iy * scan_n + ix] = csm_p;
            if das_p > best_das.0 {
                best_das = (das_p, [gx, gy]);
            }
            if csm_p > best_csm.0 {
                best_csm = (csm_p, [gx, gy]);
            }
        }
    }

    let das_err = (best_das.1[0] - cfg.source_pos_m[0]).hypot(best_das.1[1] - cfg.source_pos_m[1]);
    let csm_err = (best_csm.1[0] - cfg.source_pos_m[0]).hypot(best_csm.1[1] - cfg.source_pos_m[1]);
    let png = encode_scalar_grid_png(scan_n, scan_n, &das_map, colormap)?;
    let ascii = render_ascii_grid(scan_n, scan_n, &das_map, 40, 14);

    Ok(MicArrayResult {
        schema: "fart.acoustics-array/v1",
        wavelength_m: lambda,
        aperture_diameter_m: aperture_d,
        rayleigh_resolution_m: rayleigh,
        readings,
        das_map,
        csm_map,
        das_peak_xy_m: best_das.1,
        csm_peak_xy_m: best_csm.1,
        das_error_m: das_err,
        csm_error_m: csm_err,
        png_bytes: png,
        ascii_preview: ascii,
        nonclaim: "modeled-uncalibrated-array: synthetic free-field pressure phasors only; does not represent physical hardware calibration",
    })
}

/// Configuration for a 2D modeled SPL observer grid (`fart acoustics map`).
#[derive(Clone, Debug, PartialEq)]
pub struct SplMapConfig {
    /// World ID (`"earth-standard"`, `"mars-jezero"`, `"titan-cryo"`, `"everest-summit"`).
    pub world_id: String,
    /// Monopole volume velocity amplitude `Q` (m^3/s).
    pub monopole_q_m3_s: f64,
    /// Dipole force vector `[Fx, Fy, Fz]` (N).
    pub dipole_force_n: [f64; 3],
    /// 1/3-octave band center frequency (Hz).
    pub band_hz: f64,
    /// Grid X bounds (m).
    pub x_range_m: [f64; 2],
    /// Grid Y bounds (m).
    pub y_range_m: [f64; 2],
    /// Grid height Z offset (m).
    pub z_offset_m: f64,
    /// Samples per axis.
    pub grid_n: usize,
}

impl Default for SplMapConfig {
    fn default() -> Self {
        Self {
            world_id: "earth-standard".to_owned(),
            monopole_q_m3_s: 2.0e-5,
            dipole_force_n: [0.002, 0.0, 0.0],
            band_hz: 500.0,
            x_range_m: [-3.0, 3.0],
            y_range_m: [-3.0, 3.0],
            z_offset_m: 0.5,
            grid_n: 48,
        }
    }
}

/// Modeled 2D SPL grid result (`fart.acoustics-spl-map/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct SplMapResult {
    /// Wire schema ID (`"fart.acoustics-spl-map/v1"`).
    pub schema: &'static str,
    /// World ID.
    pub world_id: String,
    /// 1/3-octave band center frequency (Hz).
    pub band_hz: f64,
    /// Propagation speed `c(f)` used (m/s).
    pub sound_speed_m_s: f64,
    /// Attenuation (dB/m).
    pub attenuation_db_per_m: f64,
    /// Grid dimension (`grid_n x grid_n`).
    pub grid_n: usize,
    /// Modeled dB re 20 uPa values (row-major).
    pub spl_db: Vec<f64>,
    /// Min & max SPL across grid (dB).
    pub min_max_spl_db: [f64; 2],
    /// Encoded PNG bytes.
    pub png_bytes: Vec<u8>,
    /// Coarse ASCII grid preview.
    pub ascii_preview: String,
    /// Nonclaim explicitly keeping modeled pressure separate from playback exposure.
    pub nonclaim: &'static str,
}

/// Compute a 2D modeled SPL field at one 1/3-octave band center frequency.
pub fn compute_spl_map(cfg: &SplMapConfig, colormap: Colormap) -> Result<SplMapResult, String> {
    let prop = evaluate_planetary_propagation(&cfg.world_id, cfg.band_hz, 1.0)?;
    if prop.vacuum_silence {
        return Err("cannot compute continuum SPL map in vacuum world".to_owned());
    }
    let n = cfg.grid_n.clamp(8, 128);
    let rho = prop.density_kg_m3;
    let omega = 2.0 * PI * cfg.band_hz;
    let k = omega / prop.phase_speed_m_s;
    let f_mag = (cfg.dipole_force_n[0].powi(2)
        + cfg.dipole_force_n[1].powi(2)
        + cfg.dipole_force_n[2].powi(2))
    .sqrt();

    let mut grid = Vec::with_capacity(n * n);
    let mut smin = f64::INFINITY;
    let mut smax = f64::NEG_INFINITY;
    for iy in 0..n {
        let y =
            cfg.y_range_m[0] + (cfg.y_range_m[1] - cfg.y_range_m[0]) * (iy as f64 / (n - 1) as f64);
        for ix in 0..n {
            let x = cfg.x_range_m[0]
                + (cfg.x_range_m[1] - cfg.x_range_m[0]) * (ix as f64 / (n - 1) as f64);
            let r = (x * x + y * y + cfg.z_offset_m * cfg.z_offset_m)
                .sqrt()
                .max(0.1);
            let cos_t = if f_mag > 0.0 {
                (x * cfg.dipole_force_n[0]
                    + y * cfg.dipole_force_n[1]
                    + cfg.z_offset_m * cfg.dipole_force_n[2])
                    / (r * f_mag)
            } else {
                0.0
            };
            let inv_4pi_r = 1.0 / (4.0 * PI * r);
            let p_m = omega * rho * cfg.monopole_q_m3_s * inv_4pi_r;
            let p_d = cos_t * f_mag * inv_4pi_r * (1.0 / r).hypot(k);
            let atten_lin = 10.0_f64.powf(-prop.attenuation_db_per_m * r / 20.0);
            let p_rms = ((p_m + p_d).abs() * atten_lin) / std::f64::consts::SQRT_2;
            let spl = if p_rms > 1.0e-18 {
                20.0 * (p_rms / P_REF_PA).log10()
            } else {
                -144.0
            };
            grid.push(spl);
            smin = smin.min(spl);
            smax = smax.max(spl);
        }
    }
    let png = encode_scalar_grid_png(n, n, &grid, colormap)?;
    let ascii = render_ascii_grid(n, n, &grid, 48, 16);
    Ok(SplMapResult {
        schema: "fart.acoustics-spl-map/v1",
        world_id: prop.world_id,
        band_hz: cfg.band_hz,
        sound_speed_m_s: prop.phase_speed_m_s,
        attenuation_db_per_m: prop.attenuation_db_per_m,
        grid_n: n,
        spl_db: grid,
        min_max_spl_db: [smin, smax],
        png_bytes: png,
        ascii_preview: ascii,
        nonclaim: "modeled-uncalibrated-spl-not-exposure-certified: distinct from BS.1770-5 normalized audio playback",
    })
}

/// Frequency-dependent planetary acoustic propagation packet (`fart.planetary-propagation/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlanetaryPropagation {
    /// Wire schema ID (`"fart.planetary-propagation/v1"`).
    pub schema: &'static str,
    /// Planetary world ID.
    pub world_id: String,
    /// Probe frequency (Hz).
    pub freq_hz: f64,
    /// Path distance (m).
    pub distance_m: f64,
    /// Phase sound speed at `freq_hz` (m/s).
    pub phase_speed_m_s: f64,
    /// Low-frequency equilibrium sound speed (m/s).
    pub low_freq_speed_m_s: f64,
    /// High-frequency frozen sound speed (m/s).
    pub high_freq_speed_m_s: f64,
    /// Vibrational relaxation crossover frequency (Hz; `Some(240.0)` on Mars).
    pub relaxation_freq_hz: Option<f64>,
    /// Classical Stokes-Kirchhoff attenuation (dB/m).
    pub classical_attenuation_db_per_m: f64,
    /// Molecular vibrational-relaxation attenuation (dB/m).
    pub molecular_attenuation_db_per_m: f64,
    /// Total path attenuation coefficient (dB/m).
    pub attenuation_db_per_m: f64,
    /// Total transmission loss over `distance_m` including geometric spreading + absorption (dB).
    pub total_loss_db: f64,
    /// Ambient medium density (kg/m^3).
    pub density_kg_m3: f64,
    /// True in vacuum exteriors (`moon-vacuum`).
    pub vacuum_silence: bool,
    /// Reference citation.
    pub citation: &'static str,
}

/// Evaluate frequency-dependent planetary propagation including Maurice et al. (2022) CO2
/// dual-speed vibrational relaxation for Mars, ISO-9613-style relaxation on Earth, and Titan cryo-N2.
pub fn evaluate_planetary_propagation(
    world_id: &str,
    freq_hz: f64,
    distance_m: f64,
) -> Result<PlanetaryPropagation, String> {
    if !freq_hz.is_finite() || !(1.0..=50_000.0).contains(&freq_hz) {
        return Err("freq_hz must be finite in [1, 50000] Hz".to_owned());
    }
    if !distance_m.is_finite() || distance_m <= 0.0 || distance_m > 1.0e5 {
        return Err("distance_m must be finite in (0, 1e5] m".to_owned());
    }
    let w_id = match world_id {
        "earth" | "earth-standard" | "earth-sea-level" => "earth-standard",
        "everest" | "everest-summit" | "everest-8849m" => "everest-summit",
        "mars" | "mars-jezero" => "mars-jezero",
        "titan" | "titan-cryo" | "titan-surface" => "titan-cryo",
        "moon" | "moon-vacuum" => "moon-vacuum",
        other => {
            return Err(format!(
                "unknown world `{other}`; use earth-standard, everest-summit, mars-jezero, titan-cryo, or moon-vacuum"
            ));
        }
    };

    if w_id == "moon-vacuum" {
        return Ok(PlanetaryPropagation {
            schema: "fart.planetary-propagation/v1",
            world_id: w_id.to_owned(),
            freq_hz,
            distance_m,
            phase_speed_m_s: 0.0,
            low_freq_speed_m_s: 0.0,
            high_freq_speed_m_s: 0.0,
            relaxation_freq_hz: None,
            classical_attenuation_db_per_m: f64::INFINITY,
            molecular_attenuation_db_per_m: 0.0,
            attenuation_db_per_m: f64::INFINITY,
            total_loss_db: f64::INFINITY,
            density_kg_m3: 0.0,
            vacuum_silence: true,
            citation: "Vacuum boundary: continuum acoustic propagation is zero.",
        });
    }

    let db_per_np = 20.0 / 10.0_f64.ln();
    let geom_db = 20.0 * distance_m.max(1.0e-3).log10();

    match w_id {
        "mars-jezero" => {
            // Maurice et al. (2022, Nature 605:653): Martian CO2 exhibits ~10 m/s dispersion
            // across vibrational relaxation crossover ~240 Hz (c_eq ~ 240 m/s, c_frozen ~ 250 m/s).
            let c_eq = 240.0_f64;
            let c_fr = 250.2_f64;
            let f_r = 240.0_f64;
            let r = freq_hz / f_r;
            let r2 = r * r;
            let c_phase = (c_eq * c_eq + (c_fr * c_fr - c_eq * c_eq) * (r2 / (1.0 + r2))).sqrt();
            // Dispersion absorption (alpha_vib in Np/m) plus classical Stokes-Kirchhoff
            let mu = 1.07e-5;
            let rho = 0.0154;
            let gamma = 1.289;
            let omega = 2.0 * PI * freq_hz;
            let alpha_cl_np =
                (omega * omega * mu / (rho * c_phase.powi(3))) * (4.0 / 3.0 + (gamma - 1.0) / 0.71);
            let alpha_vib_np = (omega / c_phase)
                * ((c_fr * c_fr - c_eq * c_eq) / (2.0 * c_phase * c_phase))
                * (r / (1.0 + r2));
            let a_cl_db = alpha_cl_np * db_per_np;
            let a_vib_db = alpha_vib_np * db_per_np;
            let a_tot_db = a_cl_db + a_vib_db;
            Ok(PlanetaryPropagation {
                schema: "fart.planetary-propagation/v1",
                world_id: w_id.to_owned(),
                freq_hz,
                distance_m,
                phase_speed_m_s: c_phase,
                low_freq_speed_m_s: c_eq,
                high_freq_speed_m_s: c_fr,
                relaxation_freq_hz: Some(f_r),
                classical_attenuation_db_per_m: a_cl_db,
                molecular_attenuation_db_per_m: a_vib_db,
                attenuation_db_per_m: a_tot_db,
                total_loss_db: geom_db + a_tot_db * distance_m,
                density_kg_m3: rho,
                vacuum_silence: false,
                citation: "Maurice et al. (2022) Nature 605:653 Martian CO2 dual-speed vibrational relaxation (~240->250 m/s across ~240 Hz)",
            })
        }
        "titan-cryo" => {
            let c = 198.0_f64;
            let rho = 5.26_f64;
            let mu = 6.5e-6;
            let omega = 2.0 * PI * freq_hz;
            let a_cl_db = (omega * omega * mu / (rho * c.powi(3))) * 1.9 * db_per_np;
            // Trace CH4 vibrational relaxation weakly damped at 94 K
            let f_r = 12_000.0;
            let r = freq_hz / f_r;
            let a_vib_db = (omega / c) * 5.0e-4 * (r / (1.0 + r * r)) * db_per_np;
            let a_tot = a_cl_db + a_vib_db;
            Ok(PlanetaryPropagation {
                schema: "fart.planetary-propagation/v1",
                world_id: w_id.to_owned(),
                freq_hz,
                distance_m,
                phase_speed_m_s: c,
                low_freq_speed_m_s: c,
                high_freq_speed_m_s: c,
                relaxation_freq_hz: Some(f_r),
                classical_attenuation_db_per_m: a_cl_db,
                molecular_attenuation_db_per_m: a_vib_db,
                attenuation_db_per_m: a_tot,
                total_loss_db: geom_db + a_tot * distance_m,
                density_kg_m3: rho,
                vacuum_silence: false,
                citation: "Cryogenic N2/CH4 Titan atmosphere model (94 K, 146.7 kPa)",
            })
        }
        "everest-summit" => {
            let c = 304.4_f64;
            let rho = 0.475_f64;
            let mu = 1.50e-5;
            let omega = 2.0 * PI * freq_hz;
            let a_cl_db = (omega * omega * mu / (rho * c.powi(3))) * 1.9 * db_per_np;
            let a_vib_db =
                0.002 * (freq_hz / 1_000.0).powi(2) / (1.0 + (freq_hz / 15_000.0).powi(2));
            let a_tot = a_cl_db + a_vib_db;
            Ok(PlanetaryPropagation {
                schema: "fart.planetary-propagation/v1",
                world_id: w_id.to_owned(),
                freq_hz,
                distance_m,
                phase_speed_m_s: c,
                low_freq_speed_m_s: c,
                high_freq_speed_m_s: c,
                relaxation_freq_hz: Some(15_000.0),
                classical_attenuation_db_per_m: a_cl_db,
                molecular_attenuation_db_per_m: a_vib_db,
                attenuation_db_per_m: a_tot,
                total_loss_db: geom_db + a_tot * distance_m,
                density_kg_m3: rho,
                vacuum_silence: false,
                citation: "Low-pressure high-altitude dry air (ISA 8849 m, 31.4 kPa, 230.6 K)",
            })
        }
        _ => {
            // Earth sea-level 288.15 K ISO 9613-1 O2/N2 vibrational + classical term
            let c = 340.3_f64;
            let rho = 1.225_f64;
            let mu = 1.81e-5;
            let omega = 2.0 * PI * freq_hz;
            let a_cl_db = (omega * omega * mu / (rho * c.powi(3))) * 1.9 * db_per_np;
            let f_ro = 24_000.0;
            let f_rn = 420.0;
            let a_o2 = 0.01275 * freq_hz * freq_hz / (f_ro + freq_hz * freq_hz / f_ro);
            let a_n2 = 0.1068 * freq_hz * freq_hz / (f_rn + freq_hz * freq_hz / f_rn);
            let a_vib_db = (a_o2 + a_n2) * 0.04;
            let a_tot = a_cl_db + a_vib_db;
            Ok(PlanetaryPropagation {
                schema: "fart.planetary-propagation/v1",
                world_id: w_id.to_owned(),
                freq_hz,
                distance_m,
                phase_speed_m_s: c,
                low_freq_speed_m_s: c,
                high_freq_speed_m_s: c,
                relaxation_freq_hz: Some(f_ro),
                classical_attenuation_db_per_m: a_cl_db,
                molecular_attenuation_db_per_m: a_vib_db,
                attenuation_db_per_m: a_tot,
                total_loss_db: geom_db + a_tot * distance_m,
                density_kg_m3: rho,
                vacuum_silence: false,
                citation: "ISO 9613-1 style Earth O2/N2 vibrational relaxation + Stokes-Kirchhoff",
            })
        }
    }
}

/// One measured HRIR direction entry `(azimuth_deg, elevation_deg, left_ir, right_ir)`.
#[derive(Clone, Debug, PartialEq)]
pub struct HrirEntry {
    /// Azimuth in degrees (`-180..=180`, positive = left).
    pub azimuth_deg: f64,
    /// Elevation in degrees (`-90..=90`).
    pub elevation_deg: f64,
    /// Left-ear impulse response samples.
    pub left_ir: Vec<f64>,
    /// Right-ear impulse response samples.
    pub right_ir: Vec<f64>,
}

/// AES69 SOFA-aligned HRIR table loaded offline (`sofa.hrir-table/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct HrtfTable {
    /// Convention identifier.
    pub convention: String,
    /// Dataset license (must remain Apache-2.0 compatible / documented).
    pub license: String,
    /// Sample rate in Hz.
    pub sample_rate_hz: u32,
    /// Impulse responses per measurement direction.
    pub entries: Vec<HrirEntry>,
}

impl HrtfTable {
    /// Select nearest spherical HRIR direction by squared angular distance.
    pub fn nearest_entry(&self, azimuth_deg: f64, elevation_deg: f64) -> Option<&HrirEntry> {
        let az = normalize_deg(azimuth_deg);
        let el = elevation_deg.clamp(-90.0, 90.0);
        self.entries.iter().min_by(|a, b| {
            let da = angular_dist_sq(az, el, a.azimuth_deg, a.elevation_deg);
            let db = angular_dist_sq(az, el, b.azimuth_deg, b.elevation_deg);
            da.total_cmp(&db)
        })
    }

    /// Measured sample delay ITD `(left_peak_idx - right_peak_idx) / fs` in seconds at direction.
    pub fn expected_itd_seconds(&self, azimuth_deg: f64, elevation_deg: f64) -> Option<f64> {
        let entry = self.nearest_entry(azimuth_deg, elevation_deg)?;
        let l_pk = peak_index(&entry.left_ir);
        let r_pk = peak_index(&entry.right_ir);
        Some((l_pk as f64 - r_pk as f64) / self.sample_rate_hz as f64)
    }
}

fn normalize_deg(a: f64) -> f64 {
    let mut x = a % 360.0;
    if x > 180.0 {
        x -= 360.0;
    } else if x < -180.0 {
        x += 360.0;
    }
    x
}

fn angular_dist_sq(az1: f64, el1: f64, az2: f64, el2: f64) -> f64 {
    let daz = normalize_deg(az1 - normalize_deg(az2));
    let del = el1 - el2;
    daz * daz + del * del
}

fn peak_index(ir: &[f64]) -> usize {
    ir.iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
        .map_or(0, |(i, _)| i)
}

/// Built-in Apache-2.0 synthetic KEMAR-geometry free-field HRIR table (`48 kHz`),
/// paired with documentation explaining why binary HDF5 SOFA blobs are excluded in zero-dep Rust.
pub fn builtin_reference_hrtf_table() -> HrtfTable {
    let sr = 48_000_u32;
    let ir_len = 96usize;
    let head_r = 0.0875_f64;
    let c = 343.2_f64;
    let base_delay_samp = 20_usize;
    let mut entries = Vec::new();
    for step in -6..=6 {
        let az = (step * 15) as f64;
        let theta = az.to_radians().abs().min(PI * 0.5);
        let itd_s = (head_r / c) * (theta + theta.sin());
        let half_dt = 0.5 * itd_s * (sr as f64);
        // Positive azimuth = source on left => left ear arrives earlier (-half_dt), louder (+ILD)
        let sign = if az >= 0.0 { -1.0 } else { 1.0 };
        let l_pos = (base_delay_samp as f64 + sign * half_dt).clamp(1.0, (ir_len - 2) as f64);
        let r_pos = (base_delay_samp as f64 - sign * half_dt).clamp(1.0, (ir_len - 2) as f64);
        let g_l = 1.0 + (-sign) * 0.28 * theta.sin();
        let g_r = 1.0 + sign * 0.28 * theta.sin();
        let mut l_ir = vec![0.0_f64; ir_len];
        let mut r_ir = vec![0.0_f64; ir_len];
        l_ir[l_pos.round() as usize] = g_l;
        r_ir[r_pos.round() as usize] = g_r;
        entries.push(HrirEntry {
            azimuth_deg: az,
            elevation_deg: 0.0,
            left_ir: l_ir,
            right_ir: r_ir,
        });
    }
    HrtfTable {
        convention: "AES69-SimpleFreeFieldHRIR-JSON (Woodworth spherical reference)".to_owned(),
        license: "Apache-2.0 (repository native generated free-field HRIR; external HDF5 SOFA files converted to sofa.hrir-table/v1 JSON)".to_owned(),
        sample_rate_hz: sr,
        entries,
    }
}

/// Output of HRTF / fallback binaural render.
#[derive(Clone, Debug, PartialEq)]
pub struct BinauralHrtfResult {
    /// Mode used (`"sofa-hrir"` or `"woodworth-fallback"`).
    pub mode: &'static str,
    /// Matched azimuth/elevation `[az, el]` (deg).
    pub matched_direction_deg: [f64; 2],
    /// Expected signed ITD `(left_arrival - right_arrival)` in seconds (negative = left arrives first).
    pub expected_itd_s: f64,
    /// Rendered left channel.
    pub left: Vec<f64>,
    /// Rendered right channel.
    pub right: Vec<f64>,
    /// BS.1770-5 ceiling-limited stereo PCM16 WAV bytes.
    pub wav_bytes: Vec<u8>,
}

/// Convolve mono audio with measured SOFA HRIR table, falling back cleanly to
/// Woodworth-Schlosberg spherical ITD/ILD if no table is supplied.
pub fn render_binaural_hrtf_or_fallback(
    mono: &[f64],
    sample_rate_hz: u32,
    azimuth_deg: f64,
    elevation_deg: f64,
    hrtf: Option<&HrtfTable>,
) -> Result<BinauralHrtfResult, String> {
    if mono.is_empty() {
        return Err("mono audio input must be non-empty".to_owned());
    }
    let n = mono.len().min(480_000);
    if let Some(tbl) = hrtf {
        if tbl.sample_rate_hz != sample_rate_hz {
            return Err(format!(
                "SOFA table sample_rate_hz={} mismatches render rate {sample_rate_hz}",
                tbl.sample_rate_hz
            ));
        }
        let entry = tbl
            .nearest_entry(azimuth_deg, elevation_deg)
            .ok_or_else(|| "SOFA table has no HRIR entries".to_owned())?;
        let out_len = n + entry.left_ir.len().max(entry.right_ir.len()) - 1;
        let mut left = vec![0.0_f64; out_len];
        let mut right = vec![0.0_f64; out_len];
        for (i, &x) in mono[..n].iter().enumerate() {
            for (k, &h) in entry.left_ir.iter().enumerate() {
                left[i + k] += x * h;
            }
            for (k, &h) in entry.right_ir.iter().enumerate() {
                right[i + k] += x * h;
            }
        }
        let l_pk = peak_index(&entry.left_ir) as f64;
        let r_pk = peak_index(&entry.right_ir) as f64;
        let itd_s = (l_pk - r_pk) / sample_rate_hz as f64;
        let (wav_bytes, _) = encode_wav_pcm16_stereo(&left, &right, sample_rate_hz);
        return Ok(BinauralHrtfResult {
            mode: "sofa-hrir",
            matched_direction_deg: [entry.azimuth_deg, entry.elevation_deg],
            expected_itd_s: itd_s,
            left,
            right,
            wav_bytes,
        });
    }

    // Fallback: Woodworth ITD + head-shadow ILD (front-back symmetric across +/-90 deg).
    let az = normalize_deg(azimuth_deg);
    let abs_rad = az.to_radians().abs();
    let theta = abs_rad.min(PI - abs_rad);
    let itd_mag = (0.0875 / 343.2) * (theta + theta.sin());
    let sign = if az >= 0.0 { -1.0 } else { 1.0 };
    let dt_samps = (itd_mag * sample_rate_hz as f64).round() as usize;
    let out_len = n + dt_samps;
    let mut left = vec![0.0_f64; out_len];
    let mut right = vec![0.0_f64; out_len];
    let (l_delay, r_delay) = if sign < 0.0 {
        (0, dt_samps)
    } else {
        (dt_samps, 0)
    };
    let g_l = 1.0 + (-sign) * 0.25 * theta.sin();
    let g_r = 1.0 + sign * 0.25 * theta.sin();
    for (i, &x) in mono[..n].iter().enumerate() {
        left[i + l_delay] += x * g_l;
        right[i + r_delay] += x * g_r;
    }
    let (wav_bytes, _) = encode_wav_pcm16_stereo(&left, &right, sample_rate_hz);
    Ok(BinauralHrtfResult {
        mode: "woodworth-fallback",
        matched_direction_deg: [az, elevation_deg],
        expected_itd_s: sign * itd_mag,
        left,
        right,
        wav_bytes,
    })
}
