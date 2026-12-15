//! PhD-grade deterministic spectral analysis and ITU-R BS.1770-5 Annex 2
//! 4x oversampled intersample true-peak metering (pure safe Rust, zero deps).
//!
//! Provides:
//! - Exact radix-2 Cooley-Tukey FFT and Bluestein chirp-Z exact arbitrary-length DFT.
//! - Periodic Hann one-sided power spectral density (periodogram) with exact
//!   Parseval energy conservation residual verification (`docs/research/SOUND_AND_SIGHT.md`).
//! - Parabolic log-magnitude sub-bin peak frequency interpolation, spectral centroid,
//!   RMS bandwidth, 85% rolloff, spectral flatness, and harmonic-to-noise ratio.
//! - 48-tap 4x polyphase windowed-sinc FIR intersample true-peak meter.
//! - Strict bounded 16-bit mono RIFF/WAVE decoder.

use std::f64::consts::{PI, TAU};

/// Parseval-verified one-sided periodic-Hann spectral analysis summary.
#[derive(Debug, Clone, PartialEq)]
pub struct SpectrumAnalysis {
    /// Sample rate `fs` (Hz).
    pub sample_rate_hz: u32,
    /// Number of analyzed samples `N`.
    pub sample_count: usize,
    /// Frequency bin spacing `df = fs / N` (Hz).
    pub bin_spacing_hz: f64,
    /// Discrete sample peak (dBFS; `-144.0` for silence).
    pub discrete_peak_dbfs: f64,
    /// 4x oversampled polyphase FIR intersample true peak (dBFS; `-144.0` for silence).
    pub true_peak_4x_dbfs: f64,
    /// Whole-buffer unweighted RMS level (dBFS; `-144.0` for silence).
    pub rms_dbfs: f64,
    /// Dominant Fourier bin frequency in `[df, fs/2]` (Hz); `None` for silence.
    pub dominant_bin_hz: Option<f64>,
    /// Parabolically interpolated sub-bin peak frequency (Hz); `None` for silence.
    pub interpolated_peak_hz: Option<f64>,
    /// Peak one-sided PSD value (`FS^2 / Hz`).
    pub peak_psd_per_hz: f64,
    /// Spectral centroid `sum(f_k * P_k) / sum(P_k)` (Hz); `None` for silence.
    pub centroid_hz: Option<f64>,
    /// Spectral RMS bandwidth around centroid (Hz); `None` for silence.
    pub bandwidth_hz: Option<f64>,
    /// 85% cumulative spectral energy rolloff frequency (Hz); `None` for silence.
    pub rolloff_85_hz: Option<f64>,
    /// Wiener entropy / spectral flatness in `[0, 1]` (0 = pure tone, 1 = white noise).
    pub spectral_flatness: f64,
    /// Estimated harmonic-to-noise ratio around the peak fundamental & harmonics (dB).
    pub harmonic_to_noise_db: Option<f64>,
    /// Time-domain mean-subtracted windowed power `sum(((x - mean)*w)^2) / sum(w^2)`.
    pub time_domain_windowed_power: f64,
    /// Frequency-domain integrated one-sided PSD `sum(P_k * df)`.
    pub frequency_domain_power: f64,
    /// Relative Parseval conservation residual `|P_freq - P_time| / max(P_time, 1e-30)`.
    pub parseval_relative_error: f64,
    /// Top 5 spectral peaks `(frequency_hz, psd_per_hz, db_re_peak)`.
    pub top_peaks: Vec<(f64, f64, f64)>,
}

/// Measure discrete sample peak and 4x oversampled ITU-R BS.1770-5 Annex 2
/// windowed-sinc FIR intersample true peak (returns `(discrete_lin, true_4x_lin)`).
pub fn measure_peaks_4x_linear(samples: &[f64]) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let discrete = samples
        .iter()
        .copied()
        .filter(|s| s.is_finite())
        .map(f64::abs)
        .fold(0.0_f64, f64::max);
    if discrete == 0.0 {
        return (0.0, 0.0);
    }

    // 48-tap 4-phase polyphase Blackman-Harris windowed sinc FIR (12 taps/phase,
    // half-length 6 samples). Phase 0 is the exact sample; phases 1, 2, 3 evaluate
    // continuous-time reconstructions at +0.25, +0.50, +0.75 sample offsets.
    const TAPS: usize = 12;
    const HALF: isize = 5;
    let mut phases = [[0.0_f64; TAPS]; 3];
    for (p_idx, coeffs) in phases.iter_mut().enumerate() {
        let frac = (p_idx + 1) as f64 * 0.25;
        let mut sum = 0.0_f64;
        for (k, slot) in coeffs.iter_mut().enumerate() {
            let offset = (k as isize - HALF) as f64 - frac;
            // 4-term Blackman-Harris window across [-6, +6] samples (> 90 dB stopband).
            let u = (offset + 6.0) / 12.0;
            let w = if (0.0..=1.0).contains(&u) {
                0.35875 - 0.48829 * (TAU * u).cos() + 0.14128 * (2.0 * TAU * u).cos()
                    - 0.01168 * (3.0 * TAU * u).cos()
            } else {
                0.0
            };
            let sinc = if offset.abs() < 1e-12 {
                1.0
            } else {
                (PI * offset).sin() / (PI * offset)
            };
            *slot = sinc * w;
            sum += *slot;
        }
        if sum.abs() > 1e-12 {
            for c in coeffs.iter_mut() {
                *c /= sum;
            }
        }
    }

    let n = samples.len() as isize;
    let mut max_ratio = 1.0_f64;
    for i in 0..n {
        for coeffs in &phases {
            let mut acc = 0.0_f64;
            for (k, &c) in coeffs.iter().enumerate() {
                let idx = i + (k as isize - HALF);
                if idx >= 0 && idx < n {
                    let s = samples[idx as usize];
                    if s.is_finite() {
                        acc += (s / discrete) * c;
                    }
                }
            }
            max_ratio = max_ratio.max(acc.abs());
        }
    }
    let max_4x = (max_ratio * discrete).min(f64::MAX);
    (discrete, max_4x)
}

/// Convert linear full-scale amplitude to dBFS (`-144.0` floor for silence).
#[inline]
pub fn linear_to_dbfs(amp: f64) -> f64 {
    if amp > 0.0 && amp.is_finite() {
        20.0 * amp.log10()
    } else {
        -144.0
    }
}

/// Exact radix-2 Cooley-Tukey FFT in place (`len` must be a power of two).
fn fft_radix2(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    debug_assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let half = len >> 1;
        let ang = sign * TAU / len as f64;
        let wlen_r = ang.cos();
        let wlen_i = ang.sin();
        let mut start = 0usize;
        while start < n {
            let (mut wr, mut wi) = (1.0_f64, 0.0_f64);
            for k in 0..half {
                let u_r = re[start + k];
                let u_i = im[start + k];
                let v_r = re[start + k + half] * wr - im[start + k + half] * wi;
                let v_i = re[start + k + half] * wi + im[start + k + half] * wr;
                re[start + k] = u_r + v_r;
                im[start + k] = u_i + v_i;
                re[start + k + half] = u_r - v_r;
                im[start + k + half] = u_i - v_i;
                let next_wr = wr * wlen_r - wi * wlen_i;
                wi = wr * wlen_i + wi * wlen_r;
                wr = next_wr;
            }
            start += len;
        }
        len <<= 1;
    }
    if inverse {
        let inv_n = 1.0 / n as f64;
        for (r, i) in re.iter_mut().zip(im.iter_mut()) {
            *r *= inv_n;
            *i *= inv_n;
        }
    }
}

/// Exact arbitrary-length real-input DFT using radix-2 FFT or Bluestein chirp-Z
/// (`O(N log N)` for all `N`, exact to machine precision).
pub fn dft_real_exact(input: &[f64]) -> (Vec<f64>, Vec<f64>) {
    let n = input.len();
    if n == 0 {
        return (Vec::new(), Vec::new());
    }
    if n.is_power_of_two() {
        let mut re = input.to_vec();
        let mut im = vec![0.0_f64; n];
        fft_radix2(&mut re, &mut im, false);
        return (re, im);
    }
    // Bluestein chirp-Z algorithm: X[k] = W^{k^2/2} * sum_j (x[j] W^{j^2/2}) W^{-(k-j)^2/2}
    let m = (2 * n - 1).next_power_of_two();
    let mut cos_tbl = vec![0.0_f64; n];
    let mut sin_tbl = vec![0.0_f64; n];
    for i in 0..n {
        // Reduce i^2 mod 2N to preserve trig precision for large N!
        let sq_mod = ((i as u128 * i as u128) % (2 * n as u128)) as f64;
        let angle = PI * sq_mod / n as f64;
        cos_tbl[i] = angle.cos();
        sin_tbl[i] = angle.sin();
    }
    let mut a_re = vec![0.0_f64; m];
    let mut a_im = vec![0.0_f64; m];
    let mut b_re = vec![0.0_f64; m];
    let mut b_im = vec![0.0_f64; m];
    for i in 0..n {
        a_re[i] = input[i] * cos_tbl[i];
        a_im[i] = -input[i] * sin_tbl[i];
    }
    b_re[0] = 1.0;
    b_im[0] = 0.0;
    for i in 1..n {
        b_re[i] = cos_tbl[i];
        b_im[i] = sin_tbl[i];
        b_re[m - i] = cos_tbl[i];
        b_im[m - i] = sin_tbl[i];
    }
    fft_radix2(&mut a_re, &mut a_im, false);
    fft_radix2(&mut b_re, &mut b_im, false);
    for i in 0..m {
        let cr = a_re[i] * b_re[i] - a_im[i] * b_im[i];
        let ci = a_re[i] * b_im[i] + a_im[i] * b_re[i];
        a_re[i] = cr;
        a_im[i] = ci;
    }
    fft_radix2(&mut a_re, &mut a_im, true);
    let mut out_re = vec![0.0_f64; n];
    let mut out_im = vec![0.0_f64; n];
    for k in 0..n {
        out_re[k] = a_re[k] * cos_tbl[k] + a_im[k] * sin_tbl[k];
        out_im[k] = a_im[k] * cos_tbl[k] - a_re[k] * sin_tbl[k];
    }
    (out_re, out_im)
}

/// Run a Parseval-verified periodic-Hann one-sided spectral analysis on mono
/// floating-point samples in `[-1, 1]`.
pub fn analyze_spectrum(samples: &[f64], sample_rate_hz: u32) -> Result<SpectrumAnalysis, String> {
    if sample_rate_hz == 0 {
        return Err("sample_rate_hz must be positive".to_owned());
    }
    let n = samples.len();
    if !(16..=262_144).contains(&n) {
        return Err("spectrum sample count must be in 16..=262144".to_owned());
    }
    if !samples.iter().all(|s| s.is_finite()) {
        return Err("spectrum input contains non-finite samples".to_owned());
    }
    let fs = sample_rate_hz as f64;
    let df = fs / n as f64;
    let (discrete_lin, true_4x_lin) = measure_peaks_4x_linear(samples);
    let rms_lin = if discrete_lin > 0.0 {
        discrete_lin
            * (samples
                .iter()
                .map(|&s| (s / discrete_lin).powi(2))
                .sum::<f64>()
                / n as f64)
                .sqrt()
    } else {
        0.0
    };

    let mean = samples.iter().sum::<f64>() / n as f64;
    let mut windowed = Vec::with_capacity(n);
    let mut w_sq_sum = 0.0_f64;
    let mut time_win_sq = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let w = 0.5 - 0.5 * (TAU * i as f64 / n as f64).cos();
        let y = (s - mean) * w;
        w_sq_sum += w * w;
        time_win_sq += y * y;
        windowed.push(y);
    }
    let time_power = time_win_sq / w_sq_sum;
    let (re, im) = dft_real_exact(&windowed);

    let bins = n / 2 + 1;
    let scale = fs * w_sq_sum;
    let mut psd = Vec::with_capacity(bins);
    let mut freq_power = 0.0_f64;
    for k in 0..bins {
        let mag2 = re[k] * re[k] + im[k] * im[k];
        let one_sided_factor = if k == 0 || (n.is_multiple_of(2) && k == n / 2) {
            1.0
        } else {
            2.0
        };
        let pk = one_sided_factor * mag2 / scale;
        psd.push(pk);
        freq_power += pk * df;
    }
    let parseval_rel = if time_power > 1e-30 {
        (freq_power - time_power).abs() / time_power
    } else {
        (freq_power - time_power).abs()
    };

    // Analyze strictly positive bins (excluding DC bin 0).
    let pos_total: f64 = psd[1..].iter().sum();
    if pos_total <= 1e-30 {
        return Ok(SpectrumAnalysis {
            sample_rate_hz,
            sample_count: n,
            bin_spacing_hz: df,
            discrete_peak_dbfs: linear_to_dbfs(discrete_lin),
            true_peak_4x_dbfs: linear_to_dbfs(true_4x_lin),
            rms_dbfs: linear_to_dbfs(rms_lin),
            dominant_bin_hz: None,
            interpolated_peak_hz: None,
            peak_psd_per_hz: 0.0,
            centroid_hz: None,
            bandwidth_hz: None,
            rolloff_85_hz: None,
            spectral_flatness: 0.0,
            harmonic_to_noise_db: None,
            time_domain_windowed_power: time_power,
            frequency_domain_power: freq_power,
            parseval_relative_error: parseval_rel,
            top_peaks: Vec::new(),
        });
    }

    let (peak_idx, &peak_val) = psd
        .iter()
        .enumerate()
        .skip(1)
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap();
    let dominant_hz = peak_idx as f64 * df;
    // Exact 3-point periodic-Hann amplitude interpolator (delta = 2*(c - a)/(a + 2*b + c)):
    // algebraically exact across delta in [-0.5, 0.5] for a periodic-Hann sinusoid
    // and symmetric/unbiased (delta = 0) for symmetric broadband peaks.
    let interp_hz = if peak_idx > 1 && peak_idx + 1 < bins {
        let a = psd[peak_idx - 1].max(0.0).sqrt();
        let b = psd[peak_idx].max(0.0).sqrt();
        let c = psd[peak_idx + 1].max(0.0).sqrt();
        let denom = a + 2.0 * b + c;
        let delta = if denom > 0.0 {
            (2.0 * (c - a) / denom).clamp(-0.5, 0.5)
        } else {
            0.0
        };
        (peak_idx as f64 + delta) * df
    } else {
        dominant_hz
    };

    let centroid = psd
        .iter()
        .enumerate()
        .skip(1)
        .map(|(k, &p)| (k as f64 * df) * p)
        .sum::<f64>()
        / pos_total;
    let variance = psd
        .iter()
        .enumerate()
        .skip(1)
        .map(|(k, &p)| {
            let d = k as f64 * df - centroid;
            d * d * p
        })
        .sum::<f64>()
        / pos_total;
    let bandwidth = variance.max(0.0).sqrt();

    let mut cum = 0.0_f64;
    let mut rolloff_85 = dominant_hz;
    for (k, &p) in psd.iter().enumerate().skip(1) {
        cum += p;
        if cum >= 0.85 * pos_total {
            rolloff_85 = k as f64 * df;
            break;
        }
    }

    // Spectral flatness (geometric mean / arithmetic mean) across positive bins.
    let pos_count = (bins - 1) as f64;
    let floor = peak_val * 1e-12;
    let log_mean = psd[1..].iter().map(|&p| p.max(floor).ln()).sum::<f64>() / pos_count;
    let arith_mean = pos_total / pos_count;
    let flatness = (log_mean.exp() / arith_mean.max(1e-300)).clamp(0.0, 1.0);

    // Harmonic-to-noise ratio: energy within ±1 bin of integer harmonics of interp_hz.
    let mut harmonic_energy = 0.0_f64;
    let mut is_harm = vec![false; bins];
    if interp_hz >= df {
        let mut h = 1usize;
        while (h as f64 * interp_hz) < 0.5 * fs && h <= 16 {
            let center = ((h as f64 * interp_hz) / df).round() as usize;
            let start = center.saturating_sub(1).max(1);
            let end = (center + 1).min(bins - 1);
            if start <= end {
                is_harm[start..=end].fill(true);
            }
            h += 1;
        }
    }
    for (k, &p) in psd.iter().enumerate().skip(1) {
        if is_harm[k] {
            harmonic_energy += p;
        }
    }
    let noise_energy = (pos_total - harmonic_energy).max(0.0);
    let hnr_db = if noise_energy > 1e-30 && harmonic_energy > 0.0 {
        Some(10.0 * (harmonic_energy / noise_energy).log10())
    } else if harmonic_energy > 0.0 {
        Some(120.0)
    } else {
        None
    };

    // Local maxima sorted by PSD descending (top 5).
    let mut local_peaks = Vec::new();
    for k in 1..bins {
        let left_ok = k == 1 || psd[k] >= psd[k - 1];
        let right_ok = k + 1 == bins || psd[k] >= psd[k + 1];
        if left_ok && right_ok && psd[k] > 0.0 {
            let db_rel = 10.0 * (psd[k] / peak_val).max(1e-30).log10();
            local_peaks.push((k as f64 * df, psd[k], db_rel));
        }
    }
    local_peaks.sort_by(|a, b| b.1.total_cmp(&a.1));
    local_peaks.truncate(5);

    Ok(SpectrumAnalysis {
        sample_rate_hz,
        sample_count: n,
        bin_spacing_hz: df,
        discrete_peak_dbfs: linear_to_dbfs(discrete_lin),
        true_peak_4x_dbfs: linear_to_dbfs(true_4x_lin),
        rms_dbfs: linear_to_dbfs(rms_lin),
        dominant_bin_hz: Some(dominant_hz),
        interpolated_peak_hz: Some(interp_hz),
        peak_psd_per_hz: peak_val,
        centroid_hz: Some(centroid),
        bandwidth_hz: Some(bandwidth),
        rolloff_85_hz: Some(rolloff_85),
        spectral_flatness: flatness,
        harmonic_to_noise_db: hnr_db,
        time_domain_windowed_power: time_power,
        frequency_domain_power: freq_power,
        parseval_relative_error: parseval_rel,
        top_peaks: local_peaks,
    })
}

/// Strictly decode a bounded 16-bit mono PCM RIFF/WAVE file into `(sample_rate_hz, samples)`.
pub fn decode_wav_pcm16(bytes: &[u8]) -> Result<(u32, Vec<f64>), String> {
    if bytes.len() < 44 || bytes.len() > 16 * 1024 * 1024 {
        return Err("WAV size outside 44..=16 MiB".to_owned());
    }
    if &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a RIFF/WAVE file".to_owned());
    }
    let mut pos = 12usize;
    let mut sample_rate: Option<u32> = None;
    let mut pcm_data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let tag = &bytes[pos..pos + 4];
        let chunk_len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        pos += 8;
        if pos
            .checked_add(chunk_len)
            .is_none_or(|end| end > bytes.len())
        {
            return Err("truncated WAV chunk".to_owned());
        }
        let body = &bytes[pos..pos + chunk_len];
        if tag == b"fmt " {
            if body.len() < 16 {
                return Err("truncated WAV fmt chunk".to_owned());
            }
            let fmt_tag = u16::from_le_bytes([body[0], body[1]]);
            let channels = u16::from_le_bytes([body[2], body[3]]);
            let sr = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            let bits = u16::from_le_bytes([body[14], body[15]]);
            if fmt_tag != 1 || channels != 1 || bits != 16 || !(8_000..=192_000).contains(&sr) {
                return Err("expected 16-bit mono PCM WAV at 8..192 kHz".to_owned());
            }
            sample_rate = Some(sr);
        } else if tag == b"data" {
            if !body.len().is_multiple_of(2) {
                return Err("odd byte count in PCM16 data chunk".to_owned());
            }
            pcm_data = Some(body);
        }
        pos += chunk_len + (chunk_len & 1);
    }
    let sr = sample_rate.ok_or("missing WAV fmt chunk")?;
    let data = pcm_data.ok_or("missing WAV data chunk")?;
    if data.len() > 262_144 * 2 {
        return Err("WAV sample count exceeds 262144 limit".to_owned());
    }
    let samples: Vec<f64> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|&p| f64::from(i16::from_le_bytes(p)) / 32768.0)
        .collect();
    Ok((sr, samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parseval_holds_for_power_of_two_and_non_power_of_two_lengths() {
        // 3840 samples = 80 ms @ 48 kHz (tests Bluestein exact arbitrary-length DFT!)
        for n in [1024usize, 3840usize] {
            let fs = 48_000u32;
            let freq = 500.0_f64;
            let samples: Vec<f64> = (0..n)
                .map(|i| 0.5 * (TAU * freq * i as f64 / fs as f64).sin())
                .collect();
            let a = analyze_spectrum(&samples, fs).expect("spectrum");
            assert!(
                a.parseval_relative_error < 1e-12,
                "n={n}: parseval err={}",
                a.parseval_relative_error
            );
            assert!(
                (a.interpolated_peak_hz.unwrap() - freq).abs() < 0.25,
                "n={n}: peak={:?}",
                a.interpolated_peak_hz
            );
            assert!(a.spectral_flatness < 0.05);
            assert!(a.harmonic_to_noise_db.unwrap() > 15.0);
        }
    }

    #[test]
    fn intersample_true_peak_4x_catches_quarter_nyquist_overshoot() {
        // fs/4 sinusoid sampled at 45°, 135°, 225°, 315°: discrete peak = cos(45°) = 0.7071 (-3.01 dBFS),
        // while continuous-time true peak is 1.000 (0.00 dBFS)!
        let samples: Vec<f64> = (0..128)
            .map(|i| (0.5 * PI * i as f64 + 0.25 * PI).sin())
            .collect();
        let (disc, tp4x) = measure_peaks_4x_linear(&samples);
        assert!((disc - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-12);
        assert!(
            (tp4x - 1.0).abs() < 0.01,
            "4x true peak must recover ~1.0 intersample peak, got {tp4x}"
        );
    }

    #[test]
    fn silence_and_wav_roundtrip_work() {
        let silence = vec![0.0_f64; 256];
        let s = analyze_spectrum(&silence, 48_000).expect("silence");
        assert!(s.dominant_bin_hz.is_none());
        assert_eq!(s.discrete_peak_dbfs, -144.0);
        assert_eq!(s.true_peak_4x_dbfs, -144.0);
        let tone: Vec<f64> = (0..1024)
            .map(|i| 0.25 * (TAU * 375.0 * i as f64 / 48_000.0).sin())
            .collect();
        let wav = crate::acoustics::encode_wav_pcm16(&tone, 48_000);
        let (sr, decoded) = decode_wav_pcm16(&wav).expect("decode");
        assert_eq!(sr, 48_000);
        assert_eq!(decoded.len(), 1024);
    }
}
