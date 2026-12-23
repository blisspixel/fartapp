//! Pure safe Rust deterministic PNG encoder and CVD-safe colormaps
//! (`#![forbid(unsafe_code)]`, zero external crates).
//!
//! Uses zlib stored blocks (RFC 1950 / RFC 1951) with exact Adler-32 and
//! IEEE-802.3 CRC-32 checksums so emitted images are byte-identical across
//! platforms and bounded against oversized allocations.

const MAX_PNG_DIM: usize = 2048;
const MAX_PNG_PIXELS: usize = 1_048_576;
const ADLER_MOD: u32 = 65_521;

/// Perceptually uniform / color-vision-deficiency-safe colormaps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colormap {
    /// Cividis (blue-slate-yellow, deuteranopia/protanopia safe).
    Cividis,
    /// Viridis (purple-teal-yellow).
    Viridis,
    /// Linear grayscale intensity ramp.
    Grayscale,
    /// High-contrast monochrome step-enhanced ramp for accessibility.
    HighContrast,
}

impl Colormap {
    /// Parse a wire colormap identifier (`"cividis"`, `"viridis"`, `"grayscale"`, `"high-contrast"`).
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "cividis" | "" => Ok(Self::Cividis),
            "viridis" => Ok(Self::Viridis),
            "grayscale" | "gray" => Ok(Self::Grayscale),
            "high-contrast" | "hc" => Ok(Self::HighContrast),
            other => Err(format!(
                "unknown colormap `{other}`; use cividis, viridis, grayscale, or high-contrast"
            )),
        }
    }

    /// Stable wire identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cividis => "cividis",
            Self::Viridis => "viridis",
            Self::Grayscale => "grayscale",
            Self::HighContrast => "high-contrast",
        }
    }

    /// Sample RGB `[r, g, b]` for normalized scalar `t in [0, 1]`.
    pub fn sample(self, t: f64) -> [u8; 3] {
        let u = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let stops: &[[u8; 3]] = match self {
            Self::Cividis => &[
                [0, 32, 76],
                [26, 56, 110],
                [65, 77, 107],
                [102, 105, 112],
                [140, 136, 117],
                [182, 169, 110],
                [222, 204, 88],
                [253, 234, 69],
            ],
            Self::Viridis => &[
                [68, 1, 84],
                [72, 40, 120],
                [62, 74, 137],
                [49, 104, 142],
                [38, 130, 142],
                [31, 158, 137],
                [109, 205, 89],
                [253, 231, 37],
            ],
            Self::Grayscale => &[[0, 0, 0], [255, 255, 255]],
            Self::HighContrast => &[[0, 0, 0], [0, 90, 181], [220, 50, 32], [255, 255, 255]],
        };
        let segs = (stops.len() - 1) as f64;
        let scaled = u * segs;
        let idx = (scaled.floor() as usize).min(stops.len() - 2);
        let frac = scaled - idx as f64;
        let c0 = stops[idx];
        let c1 = stops[idx + 1];
        let lerp = |a: u8, b: u8| -> u8 {
            ((a as f64) + (b as f64 - a as f64) * frac)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        [lerp(c0[0], c1[0]), lerp(c0[1], c1[1]), lerp(c0[2], c1[2])]
    }
}

/// Encode a row-major 8-bit RGB image (`rgb.len() == 3 * width * height`) as a valid PNG.
pub fn encode_rgb_png(width: u32, height: u32, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || w > MAX_PNG_DIM || h > MAX_PNG_DIM {
        return Err(format!(
            "PNG dimensions {w}x{h} must be within 1..={MAX_PNG_DIM}"
        ));
    }
    let pixels = w
        .checked_mul(h)
        .filter(|&p| p <= MAX_PNG_PIXELS)
        .ok_or_else(|| format!("PNG pixel count exceeds {MAX_PNG_PIXELS}"))?;
    let expected_rgb = pixels
        .checked_mul(3)
        .ok_or_else(|| "PNG buffer size overflow".to_owned())?;
    if rgb.len() != expected_rgb {
        return Err(format!(
            "RGB buffer length {} does not match {}x{}*3={expected_rgb}",
            rgb.len(),
            w,
            h
        ));
    }

    let stride = 1 + w * 3;
    let raw_len = stride * h;
    let mut raw = Vec::with_capacity(raw_len);
    for row in rgb.chunks_exact(w * 3) {
        raw.push(0); // Filter type 0 (None)
        raw.extend_from_slice(row);
    }

    let zlib = wrap_zlib_stored(&raw);
    let mut png = Vec::with_capacity(8 + 25 + 12 + zlib.len() + 12);
    png.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = [0_u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8; // bit depth
    ihdr[9] = 2; // color type: RGB
    ihdr[10] = 0; // compression
    ihdr[11] = 0; // filter
    ihdr[12] = 0; // interlace
    write_chunk(&mut png, *b"IHDR", &ihdr);
    write_chunk(&mut png, *b"IDAT", &zlib);
    write_chunk(&mut png, *b"IEND", &[]);
    Ok(png)
}

/// Normalize a row-major `width * height` scalar grid and encode it as a PNG.
pub fn encode_scalar_grid_png(
    width: usize,
    height: usize,
    values: &[f64],
    colormap: Colormap,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > MAX_PNG_DIM || height > MAX_PNG_DIM {
        return Err(format!(
            "PNG dimensions {width}x{h} must be within 1..={MAX_PNG_DIM}",
            h = height
        ));
    }
    if width.checked_mul(height) != Some(values.len()) {
        return Err("scalar grid length must equal non-zero width*height".to_owned());
    }
    let mut vmin = f64::INFINITY;
    let mut vmax = f64::NEG_INFINITY;
    for &v in values {
        if !v.is_finite() {
            return Err("scalar grid contains non-finite value".to_owned());
        }
        vmin = vmin.min(v);
        vmax = vmax.max(v);
    }
    let span = vmax - vmin;
    let mut rgb = Vec::with_capacity(values.len() * 3);
    for &v in values {
        let norm = if span > 1.0e-30 {
            (v - vmin) / span
        } else {
            0.0
        };
        rgb.extend_from_slice(&colormap.sample(norm));
    }
    encode_rgb_png(width as u32, height as u32, &rgb)
}

/// Downsample a row-major scalar grid into an ASCII art table for CLI/TUI/screen-reader previews.
pub fn render_ascii_grid(
    width: usize,
    height: usize,
    values: &[f64],
    cols: usize,
    rows: usize,
) -> String {
    if width == 0 || height == 0 || cols == 0 || rows == 0 || values.len() != width * height {
        return String::new();
    }
    const RAMP: &[u8] = b" .:-=+*#%@";
    let mut vmin = f64::INFINITY;
    let mut vmax = f64::NEG_INFINITY;
    for &v in values {
        if v.is_finite() {
            vmin = vmin.min(v);
            vmax = vmax.max(v);
        }
    }
    let span = if vmax > vmin { vmax - vmin } else { 0.0 };
    let mut out = String::with_capacity((cols + 1) * rows);
    for r in 0..rows {
        let y = (r * height) / rows;
        for c in 0..cols {
            let x = (c * width) / cols;
            let v = values[y * width + x];
            let t = if span > 1.0e-30 && v.is_finite() {
                ((v - vmin) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let idx = (t * (RAMP.len() - 1) as f64).round() as usize;
            out.push(RAMP[idx.min(RAMP.len() - 1)] as char);
        }
        out.push('\n');
    }
    out
}

fn wrap_zlib_stored(raw: &[u8]) -> Vec<u8> {
    let blocks = raw.len().div_ceil(65_535).max(1);
    let mut out = Vec::with_capacity(2 + raw.len() + blocks * 5 + 4);
    out.extend_from_slice(&[0x78, 0x01]); // zlib CMF/FLG with valid FCHECK
    if raw.is_empty() {
        out.push(0x01);
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&(!0_u16).to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < raw.len() {
            let end = (offset + 65_535).min(raw.len());
            let bfinal = u8::from(end == raw.len());
            let len = (end - offset) as u16;
            let nlen = !len;
            out.push(bfinal);
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&nlen.to_le_bytes());
            out.extend_from_slice(&raw[offset..end]);
            offset = end;
        }
    }
    let adler = adler32(raw);
    out.extend_from_slice(&adler.to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let mut s1 = 1_u32;
    let mut s2 = 0_u32;
    for &b in data {
        s1 = (s1 + b as u32) % ADLER_MOD;
        s2 = (s2 + s1) % ADLER_MOD;
    }
    (s2 << 16) | s1
}

fn crc32(tag: [u8; 4], data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in tag.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn write_chunk(dst: &mut Vec<u8>, tag: [u8; 4], data: &[u8]) {
    let len = data.len() as u32;
    dst.extend_from_slice(&len.to_be_bytes());
    dst.extend_from_slice(&tag);
    dst.extend_from_slice(data);
    dst.extend_from_slice(&crc32(tag, data).to_be_bytes());
}
