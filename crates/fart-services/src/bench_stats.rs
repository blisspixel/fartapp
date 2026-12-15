//! Offline, bounded analysis of one numeric column in flat CSV.
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader, Read};

const MAX_ROW: u64 = 65536;
const MAX_BYTES: u64 = 1 << 30;

fn has_unsafe_text_char(c: char) -> bool {
    c.is_control()
        || matches!(
            c as u32,
            0x200E | 0x200F | 0x061C | 0x202A..=0x202E | 0x2066..=0x2069
        )
}

fn field(s: &str) -> Result<&str, &'static str> {
    let raw = s
        .strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .unwrap_or(s);
    if raw.contains('"') || raw.chars().any(has_unsafe_text_char) {
        return Err("expected flat CSV without embedded quotes, commas or control characters");
    }
    Ok(raw)
}

/// Hash exact bytes while computing centered moments in a single pass.
/// Reject missing and invalid observations rather than silently dropping rows.
pub fn summarize(reader: &mut dyn Read, column: &str) -> Result<String, String> {
    if column.trim().is_empty() || column.len() > 256 || column.chars().any(has_unsafe_text_char) {
        return Err("expected a safe column name of 1..256 bytes".into());
    }
    let mut buf = BufReader::new(reader);
    let mut hash = Sha256::new();
    let mut line = Vec::new();
    let (mut width, mut pos, mut bytes, mut count) = (0, None, 0u64, 0u64);
    let (mut origin, mut mean, mut m2) = (0., 0., 0.);
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    loop {
        line.clear();
        let n = buf
            .by_ref()
            .take(MAX_ROW + 1)
            .read_until(b'\n', &mut line)
            .map_err(|e| e.to_string())? as u64;
        if n == 0 {
            break;
        }
        bytes += n;
        if n > MAX_ROW || bytes > MAX_BYTES {
            return Err("CSV exceeds 64 KiB per line or 1 GiB total".into());
        }
        hash.update(&line);
        let text = std::str::from_utf8(&line).map_err(|_| "expected UTF-8 CSV")?;
        let text = text.strip_suffix('\n').unwrap_or(text);
        let text = text.strip_suffix('\r').unwrap_or(text);
        if width == 0 {
            for (i, cell) in text.trim_start_matches('\u{feff}').split(',').enumerate() {
                if field(cell)? == column && pos.replace(i).is_some() {
                    return Err("ambiguous column name".into());
                }
                width += 1;
            }
            if pos.is_none() {
                return Err("column not found".into());
            }
            continue;
        }
        let mut raw = "";
        let mut cells = 0;
        for (i, cell) in text.split(',').enumerate() {
            let cell = field(cell)?;
            if Some(i) == pos {
                raw = cell;
            }
            cells += 1;
        }
        if cells != width {
            return Err(format!("wrong field count on line {}", count + 2));
        }
        let x = raw
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite())
            .ok_or_else(|| format!("expected finite numeric value on line {}", count + 2))?;
        if count == 0 {
            origin = x;
        }
        count += 1;
        low = low.min(x);
        high = high.max(x);
        let centered = x - origin;
        let delta = centered - mean;
        mean += delta / count as f64;
        m2 += delta * (centered - mean);
        if !m2.is_finite() || !(origin + mean).is_finite() {
            return Err("numeric range exceeded".into());
        }
    }
    if count == 0 {
        return Err("no observations".into());
    }
    let sd = (count > 1).then(|| (m2 / (count - 1) as f64).sqrt());
    if m2 < 0. || (high > low && m2 == 0.) || sd == Some(0.) && high > low {
        return Err("insufficient precision for variance".into());
    }
    Ok(json!({"schema":"fart.bench.stats/v1","column":column,"sha256":hash.finalize().iter().map(|b|format!("{b:02x}")).collect::<String>(),
        "bytes":bytes,"count":count,"min":low,"max":high,"mean":origin+mean,"sample_stddev":sd}).to_string())
}
