//! Physical room acoustics (Sabine/Eyring RT60, 3D Allen-Berkley image-source
//! early reflections, 4x4 Hadamard FDN late reverberation), retarded-time
//! Doppler flyby synthesis, and Woodworth-Schlosberg binaural stereo PCM16 WAV
//! encoding (`#![forbid(unsafe_code)]`, zero external crates).

use std::f64::consts::PI;

use crate::acoustics::{
    AudioRenderMode, SAFE_PEAK_CEILING_DBFS, SAFE_RMS_CEILING_DBFS, SafeListeningReceipt,
};

/// Maximum stereo/reverb buffer length (12 seconds at 48 kHz = 576k samples/ch).
const MAX_ROOM_SAMPLES: usize = 576_000;

/// Physical acoustic room or exterior environment specification.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPreset {
    /// Stable CLI identifier (`"anechoic"`, `"tiled-bathroom"`, `"concert-hall"`, `"quiet-library"`, `"outdoor-field"`, `"mars-canyon"`).
    pub id: String,
    /// Human-readable display label.
    pub display_name: String,
    /// Room length, width, height `[Lx, Ly, Lz]` in meters (`[0,0,0]` for free field).
    pub dimensions_m: [f64; 3],
    /// Mean wall energy absorption coefficient `alpha in (0, 1]`.
    pub wall_absorption: f64,
    /// Ambient sound speed `c` (m/s).
    pub sound_speed_m_s: f64,
    /// Source coordinates `[x, y, z]` inside room (m).
    pub source_pos_m: [f64; 3],
    /// Listener coordinates `[x, y, z]` inside room (m).
    pub listener_pos_m: [f64; 3],
    /// High-frequency air/wall absorption damping pole (`0.0..0.95`).
    pub hf_damping: f64,
    /// Late FDN wet mix gain (`0.0` for anechoic / free-field).
    pub fdn_wet_gain: f64,
}

impl RoomPreset {
    /// Room volume `V = Lx * Ly * Lz` (m^3).
    pub fn volume_m3(&self) -> f64 {
        self.dimensions_m[0] * self.dimensions_m[1] * self.dimensions_m[2]
    }

    /// Total interior surface area `S = 2*(Lx*Ly + Ly*Lz + Lz*Lx)` (m^2).
    pub fn surface_area_m2(&self) -> f64 {
        let [lx, ly, lz] = self.dimensions_m;
        2.0 * (lx * ly + ly * lz + lz * lx)
    }

    /// Exact Sabine reverberation time `RT60 = (24 * ln(10) / c) * V / (S * alpha)` (s).
    pub fn sabine_rt60_s(&self) -> f64 {
        let v = self.volume_m3();
        let s = self.surface_area_m2();
        if v <= 0.0 || s <= 0.0 || self.wall_absorption <= 0.0 || self.wall_absorption >= 0.999 {
            return 0.0;
        }
        let coeff = 24.0 * 10.0_f64.ln() / self.sound_speed_m_s.max(50.0);
        coeff * v / (s * self.wall_absorption)
    }

    /// Exact Eyring reverberation time `RT60 = (24 * ln(10) / c) * V / (-S * ln(1 - alpha))` (s).
    pub fn eyring_rt60_s(&self) -> f64 {
        let v = self.volume_m3();
        let s = self.surface_area_m2();
        if v <= 0.0 || s <= 0.0 || self.wall_absorption <= 0.0 || self.wall_absorption >= 0.999 {
            return 0.0;
        }
        let coeff = 24.0 * 10.0_f64.ln() / self.sound_speed_m_s.max(50.0);
        coeff * v / (-s * (1.0 - self.wall_absorption).ln())
    }
}

/// Curated catalog of 6 physical room and outdoor acoustic environments.
pub fn builtin_room_presets() -> Vec<RoomPreset> {
    vec![
        RoomPreset {
            id: "anechoic".to_owned(),
            display_name: "Anechoic Chamber (Free-Field)".to_owned(),
            dimensions_m: [0.0, 0.0, 0.0],
            wall_absorption: 1.0,
            sound_speed_m_s: 343.2,
            source_pos_m: [0.0, 0.0, 0.0],
            listener_pos_m: [1.0, 0.0, 0.0],
            hf_damping: 0.0,
            fdn_wet_gain: 0.0,
        },
        RoomPreset {
            id: "tiled-bathroom".to_owned(),
            display_name: "Ceramic Tiled Bathroom (Bright Slapback)".to_owned(),
            dimensions_m: [2.4, 2.0, 2.5],
            wall_absorption: 0.06,
            sound_speed_m_s: 343.2,
            source_pos_m: [0.8, 0.7, 1.1],
            listener_pos_m: [1.7, 1.3, 1.5],
            hf_damping: 0.14,
            fdn_wet_gain: 0.42,
        },
        RoomPreset {
            id: "concert-hall".to_owned(),
            display_name: "Shoebox Concert Hall (Rich Warm Tail)".to_owned(),
            dimensions_m: [28.0, 16.0, 14.0],
            wall_absorption: 0.24,
            sound_speed_m_s: 343.2,
            source_pos_m: [6.0, 8.0, 2.0],
            listener_pos_m: [16.0, 8.5, 2.2],
            hf_damping: 0.45,
            fdn_wet_gain: 0.36,
        },
        RoomPreset {
            id: "quiet-library".to_owned(),
            display_name: "Absorptive Reading Room (Short Dry Decay)".to_owned(),
            dimensions_m: [9.0, 7.0, 3.6],
            wall_absorption: 0.48,
            sound_speed_m_s: 343.2,
            source_pos_m: [3.0, 3.0, 1.2],
            listener_pos_m: [5.2, 3.8, 1.4],
            hf_damping: 0.58,
            fdn_wet_gain: 0.18,
        },
        RoomPreset {
            id: "outdoor-field".to_owned(),
            display_name: "Open Grass Field (Ground Reflection Only)".to_owned(),
            dimensions_m: [0.0, 0.0, 0.0],
            wall_absorption: 0.72,
            sound_speed_m_s: 343.2,
            source_pos_m: [0.0, 0.0, 1.0],
            listener_pos_m: [2.5, 0.0, 1.5],
            hf_damping: 0.65,
            fdn_wet_gain: 0.0,
        },
        RoomPreset {
            id: "mars-canyon".to_owned(),
            display_name: "Jezero Crater Canyon (CO2 c=226 m/s Echo)".to_owned(),
            dimensions_m: [32.0, 22.0, 18.0],
            wall_absorption: 0.35,
            sound_speed_m_s: 226.1,
            source_pos_m: [8.0, 10.0, 1.5],
            listener_pos_m: [18.0, 11.0, 1.8],
            hf_damping: 0.72,
            fdn_wet_gain: 0.32,
        },
    ]
}

/// Lookup a room preset by ID.
pub fn find_room_preset(id: &str) -> Option<RoomPreset> {
    let key = id.trim().to_ascii_lowercase();
    builtin_room_presets().into_iter().find(|r| r.id == key)
}

/// Diagnostics for a rendered physical room/Doppler/binaural audio pass.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomRenderReport {
    /// Applied room preset ID.
    pub room_id: String,
    /// Analytical Sabine RT60 (s).
    pub sabine_rt60_s: f64,
    /// Analytical Eyring RT60 (s).
    pub eyring_rt60_s: f64,
    /// Number of 3D Allen-Berkley early reflection image sources summed.
    pub early_reflection_count: usize,
    /// Applied Doppler flyby source speed (m/s).
    pub flyby_speed_m_s: f64,
    /// Peak approaching Doppler frequency shift ratio `1 / (1 - M)`.
    pub doppler_approach_ratio: f64,
    /// Peak receding Doppler frequency shift ratio `1 / (1 + M)`.
    pub doppler_recede_ratio: f64,
    /// Listener azimuth angle for binaural stereo (degrees, `-90` left .. `+90` right).
    pub azimuth_deg: f64,
    /// Woodworth-Schlosberg interaural time difference (ms).
    pub binaural_itd_ms: f64,
    /// Channel count (`1` mono or `2` stereo).
    pub channels: u16,
    /// BS.1770-5 digital ceiling receipt after limiting.
    pub listening_receipt: SafeListeningReceipt,
}

/// Apply exact retarded-time Doppler flyby propagation for a source moving at
/// constant speed `flyby_speed_m_s` past an observer at closest approach `closest_m`.
pub fn apply_doppler_flyby(
    dry: &[f64],
    sample_rate_hz: u32,
    flyby_speed_m_s: f64,
    sound_speed_m_s: f64,
    closest_m: f64,
) -> Result<(Vec<f64>, f64, f64), String> {
    if sample_rate_hz == 0 {
        return Err("sample_rate_hz must be positive".to_owned());
    }
    if !flyby_speed_m_s.is_finite() {
        return Err("flyby_speed_m_s must be finite".to_owned());
    }
    let c = sound_speed_m_s.max(50.0);
    let beta = (flyby_speed_m_s / c).abs();
    if beta >= 0.85 {
        return Err("flyby speed must remain subsonic (|v| < 0.85 * c)".to_owned());
    }
    let dry_len = dry.len().min(MAX_ROOM_SAMPLES);
    let dry = &dry[..dry_len];
    if dry.is_empty() || flyby_speed_m_s.abs() < 1e-6 {
        return Ok((dry.to_vec(), 1.0, 1.0));
    }
    let sr = sample_rate_hz as f64;
    let dur = (dry.len() as f64) / sr;
    let t_mid = 0.5 * dur;
    let v = flyby_speed_m_s;
    let d = closest_m.max(0.5);

    // Solve c*(t_obs - t_e) = sqrt((v*(t_e - t_mid))^2 + d^2) for retarded emission time t_e <= t_obs.
    // Let tau = t_obs - t_mid, u = t_e - t_mid:
    // (c^2 - v^2)*u^2 - 2*c^2*tau*u + (c^2*tau^2 - d^2) = 0 -> smaller root u <= tau.
    let mut out = vec![0.0_f64; dry.len()];
    let a_q = c * c - v * v;
    for (idx, slot) in out.iter_mut().enumerate() {
        let t_obs = (idx as f64) / sr + d / c;
        let tau = t_obs - t_mid;
        let b_q = -2.0 * c * c * tau;
        let c_q = c * c * tau * tau - d * d;
        let disc = (b_q * b_q - 4.0 * a_q * c_q).max(0.0);
        let u = (-b_q - disc.sqrt()) / (2.0 * a_q);
        let t_emit = u + t_mid;
        let pos = t_emit * sr;
        if pos >= 0.0 && pos < (dry.len() - 1) as f64 {
            let i0 = pos.floor() as usize;
            let frac = pos - (i0 as f64);
            let sample = dry[i0] * (1.0 - frac) + dry[i0 + 1] * frac;
            let x = v * u;
            let r = x.hypot(d);
            // Distance attenuation normalized to closest approach d, plus convective Doppler factor.
            let radial_v = v * (x / r);
            let doppler_amp = 1.0 / (1.0 + radial_v / c).clamp(0.15, 4.0);
            *slot = sample * (d / r) * doppler_amp.sqrt();
        }
    }
    Ok((out, 1.0 / (1.0 - beta), 1.0 / (1.0 + beta)))
}

/// Apply 3D Allen-Berkley image-source early reflections + 4x4 Hadamard FDN late reverb.
pub fn apply_room_acoustics(
    dry: &[f64],
    sample_rate_hz: u32,
    room: &RoomPreset,
) -> (Vec<f64>, usize) {
    let dry_capped = &dry[..dry.len().min(MAX_ROOM_SAMPLES)];
    if dry_capped.is_empty() || sample_rate_hz == 0 || room.id == "anechoic" {
        return (dry_capped.to_vec(), 0);
    }
    let dry = dry_capped;
    let sr = sample_rate_hz as f64;
    let c = room.sound_speed_m_s.max(50.0);
    let rt60 = room.eyring_rt60_s();

    // Outdoor field: direct path + single ground bounce reflection
    if room.id == "outdoor-field" {
        let [sx, sy, sz] = room.source_pos_m;
        let [lx, ly, lz] = room.listener_pos_m;
        let d_direct = ((lx - sx).powi(2) + (ly - sy).powi(2) + (lz - sz).powi(2))
            .sqrt()
            .max(0.25);
        let d_ground = ((lx - sx).powi(2) + (ly - sy).powi(2) + (lz + sz).powi(2))
            .sqrt()
            .max(0.25);
        let delay_samps = ((d_ground - d_direct) / c * sr).max(0.0);
        let g_ref = (1.0 - room.wall_absorption).sqrt() * (d_direct / d_ground);
        let extra = (delay_samps.ceil() as usize).min(4800);
        let mut out = vec![0.0_f64; dry.len().saturating_add(extra).min(MAX_ROOM_SAMPLES)];
        let d_floor = delay_samps.floor() as usize;
        let frac = delay_samps - delay_samps.floor();
        for (i, &x) in dry.iter().enumerate() {
            if i < out.len() {
                out[i] += x;
            }
            if let Some(d_idx) = i.checked_add(d_floor)
                && let Some(d_next) = d_idx.checked_add(1)
                && d_next < out.len()
            {
                out[d_idx] += x * g_ref * (1.0 - frac);
                out[d_next] += x * g_ref * frac;
            }
        }
        return (out, 1);
    }

    let tail_s = (rt60 * 0.85).clamp(0.15, 2.5);
    let out_len = dry
        .len()
        .saturating_add((tail_s * sr) as usize)
        .min(MAX_ROOM_SAMPLES);
    let mut out = vec![0.0_f64; out_len];

    // 1. 3D Allen-Berkley Image-Source Method (orders -2..=2 across X, Y, Z)
    let [lx, ly, lz] = room.dimensions_m;
    let [sx, sy, sz] = room.source_pos_m;
    let [rx, ry, rz] = room.listener_pos_m;
    let d_direct = ((rx - sx).powi(2) + (ry - sy).powi(2) + (rz - sz).powi(2))
        .sqrt()
        .max(0.25);
    let refl_coeff = (1.0 - room.wall_absorption).clamp(0.0, 0.98).sqrt();

    let mut taps: Vec<(f64, f64)> = Vec::new();
    for nx in -2_i32..=2 {
        for ny in -2_i32..=2 {
            for nz in -2_i32..=2 {
                let order = (nx.abs() + ny.abs() + nz.abs()) as u32;
                if order == 0 || order > 3 {
                    continue;
                }
                let img_x = if nx % 2 == 0 {
                    (nx as f64) * lx + sx
                } else {
                    ((nx + 1) as f64) * lx - sx
                };
                let img_y = if ny % 2 == 0 {
                    (ny as f64) * ly + sy
                } else {
                    ((ny + 1) as f64) * ly - sy
                };
                let img_z = if nz % 2 == 0 {
                    (nz as f64) * lz + sz
                } else {
                    ((nz + 1) as f64) * lz - sz
                };
                let dist = ((rx - img_x).powi(2) + (ry - img_y).powi(2) + (rz - img_z).powi(2))
                    .sqrt()
                    .max(d_direct);
                let dt_samps = ((dist - d_direct) / c) * sr;
                if dt_samps >= 1.0 && (dt_samps as usize) < out_len {
                    let gain = refl_coeff.powi(order as i32) * (d_direct / dist) * 0.45;
                    taps.push((dt_samps, gain));
                }
            }
        }
    }

    // Sum direct + early reflections
    for (i, &x) in dry.iter().take(out_len).enumerate() {
        out[i] += x;
    }
    for &(delay_f, gain) in &taps {
        let d0 = delay_f.floor() as usize;
        let frac = delay_f - (d0 as f64);
        for (i, &x) in dry.iter().enumerate() {
            if let Some(idx) = i.checked_add(d0)
                && let Some(idx_next) = idx.checked_add(1)
                && idx_next < out_len
            {
                out[idx] += x * gain * (1.0 - frac);
                out[idx_next] += x * gain * frac;
            }
        }
    }

    // 2. 4x4 Orthogonal Hadamard Feedback Delay Network (FDN) late diffuse tail
    if room.fdn_wet_gain > 0.0 && rt60 > 0.05 {
        let mean_free_path = 4.0 * room.volume_m3() / room.surface_area_m2().max(1.0);
        let scale = (mean_free_path / c * sr / 480.0).clamp(0.45, 3.5);
        // Mutually prime base delay lengths to prevent metallic comb ringing
        let base_primes = [557_usize, 709, 883, 1069];
        let delays: [usize; 4] = [
            ((base_primes[0] as f64 * scale) as usize).clamp(127, 4093),
            ((base_primes[1] as f64 * scale) as usize).clamp(151, 5107),
            ((base_primes[2] as f64 * scale) as usize).clamp(193, 6133),
            ((base_primes[3] as f64 * scale) as usize).clamp(229, 7129),
        ];
        let mut lines = [
            vec![0.0_f64; delays[0]],
            vec![0.0_f64; delays[1]],
            vec![0.0_f64; delays[2]],
            vec![0.0_f64; delays[3]],
        ];
        let mut ptrs = [0usize; 4];
        let mut lp_state = [0.0_f64; 4];
        let damp = room.hf_damping.clamp(0.0, 0.9);
        let gains: [f64; 4] = [
            10.0_f64.powf(-3.0 * (delays[0] as f64 / sr) / rt60),
            10.0_f64.powf(-3.0 * (delays[1] as f64 / sr) / rt60),
            10.0_f64.powf(-3.0 * (delays[2] as f64 / sr) / rt60),
            10.0_f64.powf(-3.0 * (delays[3] as f64 / sr) / rt60),
        ];
        for n in 0..out_len {
            let x_in = if n < dry.len() { dry[n] } else { 0.0 };
            let mut y = [0.0_f64; 4];
            for ch in 0..4 {
                let raw = lines[ch][ptrs[ch]];
                lp_state[ch] = (1.0 - damp) * raw + damp * lp_state[ch];
                y[ch] = lp_state[ch] * gains[ch];
            }
            // Orthogonal 4x4 Hadamard matrix * 0.5 (norm-preserving!)
            let h0 = 0.5 * (y[0] + y[1] + y[2] + y[3]);
            let h1 = 0.5 * (y[0] - y[1] + y[2] - y[3]);
            let h2 = 0.5 * (y[0] + y[1] - y[2] - y[3]);
            let h3 = 0.5 * (y[0] - y[1] - y[2] + y[3]);
            let fb = [h0, h1, h2, h3];
            for ch in 0..4 {
                lines[ch][ptrs[ch]] = x_in * 0.5 + fb[ch];
                ptrs[ch] = (ptrs[ch] + 1) % delays[ch];
            }
            out[n] += room.fdn_wet_gain * 0.25 * (y[0] + y[1] + y[2] + y[3]);
        }
    }

    (out, taps.len())
}

/// Apply Woodworth-Schlosberg ITD + single-pole head-shadow ILD binaural panning
/// (`azimuth_deg` in `-90..=+90`, negative = left, positive = right).
pub fn binaural_pan_stereo(
    mono: &[f64],
    sample_rate_hz: u32,
    azimuth_deg: f64,
    sound_speed_m_s: f64,
) -> (Vec<f64>, Vec<f64>, f64) {
    let az_deg = if azimuth_deg.is_finite() {
        azimuth_deg.clamp(-90.0, 90.0)
    } else {
        0.0
    };
    let sr = sample_rate_hz.clamp(8_000, 96_000);
    let theta = az_deg.to_radians();
    let head_radius_m = 0.0875;
    let c = sound_speed_m_s.max(50.0);
    // Exact Woodworth-Schlosberg formula: ITD = (a / c) * (|theta| + sin(|theta|))
    let itd_s = (head_radius_m / c) * (theta.abs() + theta.abs().sin());
    let delay_samps = itd_s * (sr as f64);
    let d0 = delay_samps.floor() as usize;
    let frac = delay_samps - (d0 as f64);

    // Near ear gets slight boost, far ear gets head-shadow lowpass + level attenuation.
    let shadow_alpha = (0.48 * theta.abs() / (0.5 * PI)).clamp(0.0, 0.55);
    let near_gain = 1.0 + 0.12 * theta.abs().sin();
    let far_gain = 1.0 - 0.34 * theta.abs().sin();

    let n = mono.len();
    let mut left = vec![0.0_f64; n];
    let mut right = vec![0.0_f64; n];
    let mut lp_far = 0.0_f64;

    for i in 0..n {
        let near = mono[i] * near_gain;
        let del = if i > d0 {
            mono[i - d0] * (1.0 - frac) + mono[i - d0 - 1] * frac
        } else if i == d0 {
            mono[0] * (1.0 - frac)
        } else {
            0.0
        };
        lp_far = (1.0 - shadow_alpha) * del + shadow_alpha * lp_far;
        let far = lp_far * far_gain;
        if theta >= 0.0 {
            // Source to the right: right ear is near, left ear is far
            right[i] = near;
            left[i] = far;
        } else {
            left[i] = near;
            right[i] = far;
        }
    }
    (left, right, itd_s * 1000.0 * theta.signum())
}

fn measure_4x_true_peak(samples: &[f64]) -> f64 {
    let mut tp = 0.0_f64;
    for i in 0..samples.len() {
        let s0 = samples[i];
        tp = tp.max(s0.abs());
        if i + 2 < samples.len() && i >= 1 {
            let xm1 = samples[i - 1];
            let x0 = samples[i];
            let x1 = samples[i + 1];
            let x2 = samples[i + 2];
            for k in 1..4 {
                let t = (k as f64) * 0.25;
                // Catmull-Rom 4x intersample peak estimate
                let a0 = -0.5 * xm1 + 1.5 * x0 - 1.5 * x1 + 0.5 * x2;
                let a1 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
                let a2 = -0.5 * xm1 + 0.5 * x1;
                let y = ((a0 * t + a1) * t + a2) * t + x0;
                tp = tp.max(y.abs());
            }
        }
    }
    tp
}

/// Apply dual-channel BS.1770-5 digital peak (`<= -1.0 dBFS`) and RMS (`<= -18.0 dBFS`)
/// ceiling limiting and encode an interleaved 16-bit PCM Stereo WAV file.
pub fn encode_wav_pcm16_stereo(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
) -> (Vec<u8>, SafeListeningReceipt) {
    encode_wav_pcm16_stereo_with_mode(
        left,
        right,
        sample_rate_hz,
        AudioRenderMode::PhysicalAcoustics,
    )
}

/// Apply dual-channel BS.1770-5 digital ceiling limiting and encode stereo PCM16 WAV,
/// preserving the caller's declared `AudioRenderMode`.
pub fn encode_wav_pcm16_stereo_with_mode(
    left: &[f64],
    right: &[f64],
    sample_rate_hz: u32,
    audio_mode: AudioRenderMode,
) -> (Vec<u8>, SafeListeningReceipt) {
    let sr = sample_rate_hz.clamp(8_000, 96_000);
    let max_frames = ((u32::MAX as usize - 44) / 4).min(MAX_ROOM_SAMPLES);
    let n = left.len().min(right.len()).min(max_frames);
    let mut l_buf: Vec<f64> = left[..n]
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();
    let mut r_buf: Vec<f64> = right[..n]
        .iter()
        .map(|&v| if v.is_finite() { v } else { 0.0 })
        .collect();

    let peak_limit = 10.0_f64.powf(SAFE_PEAK_CEILING_DBFS / 20.0);
    let rms_limit = 10.0_f64.powf(SAFE_RMS_CEILING_DBFS / 20.0);

    let tp_raw = measure_4x_true_peak(&l_buf).max(measure_4x_true_peak(&r_buf));
    let mut energy = 0.0_f64;
    for i in 0..n {
        energy += l_buf[i] * l_buf[i] + r_buf[i] * r_buf[i];
    }
    let rms_raw = if n > 0 {
        (energy / (2.0 * n as f64)).sqrt()
    } else {
        0.0
    };

    let mut gain = 1.0_f64;
    if tp_raw > peak_limit {
        gain = gain.min((peak_limit * 0.995) / tp_raw);
    }
    if rms_raw * gain > rms_limit && rms_raw > 0.0 {
        gain = gain.min((rms_limit * 0.995) / rms_raw);
    }
    let limiter_engaged = gain < 0.999_999;
    if limiter_engaged {
        for i in 0..n {
            l_buf[i] *= gain;
            r_buf[i] *= gain;
        }
    }

    let final_disc_peak = l_buf
        .iter()
        .chain(r_buf.iter())
        .fold(0.0_f64, |acc, &x| acc.max(x.abs()));
    let final_tp = measure_4x_true_peak(&l_buf).max(measure_4x_true_peak(&r_buf));
    let mut final_e = 0.0_f64;
    for i in 0..n {
        final_e += l_buf[i] * l_buf[i] + r_buf[i] * r_buf[i];
    }
    let final_rms = if n > 0 {
        (final_e / (2.0 * n as f64)).sqrt()
    } else {
        0.0
    };
    let to_dbfs = |v: f64| {
        if v <= 1e-12 { -144.0 } else { 20.0 * v.log10() }
    };
    let peak_db = to_dbfs(final_disc_peak);
    let tp_db = to_dbfs(final_tp);
    let rms_db = to_dbfs(final_rms);

    let data_bytes = (n as u32).saturating_mul(4);
    let riff_size = 36_u32.saturating_add(data_bytes);
    let byte_rate = sr.saturating_mul(4);
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&riff_size.to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2_u16.to_le_bytes()); // Stereo (2 channels)
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&byte_rate.to_le_bytes());
    wav.extend_from_slice(&4_u16.to_le_bytes()); // block align
    wav.extend_from_slice(&16_u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..n {
        let li = (l_buf[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let ri = (r_buf[i].clamp(-1.0, 1.0) * 32767.0).round() as i16;
        wav.extend_from_slice(&li.to_le_bytes());
        wav.extend_from_slice(&ri.to_le_bytes());
    }

    let receipt = SafeListeningReceipt {
        standard: "BS.1770-5 digital ceiling (not ITU-T H.872 ear exposure)".to_owned(),
        audio_mode,
        sample_rate_hz: sr,
        duration_s: (n as f64) / (sr as f64),
        true_peak_dbfs: peak_db,
        intersample_true_peak_dbfs: tp_db,
        rms_dbfs: rms_db,
        limiter_engaged,
        compliant: peak_db <= SAFE_PEAK_CEILING_DBFS + 0.05
            && tp_db <= SAFE_PEAK_CEILING_DBFS + 0.05
            && rms_db <= SAFE_RMS_CEILING_DBFS + 0.05,
        nonclaim: "local digital sample/4x-oversampled ceiling only; does not measure physical ear SPL or headphone sensitivity".to_owned(),
    };
    (wav, receipt)
}
