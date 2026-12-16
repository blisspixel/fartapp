//! Pure-Rust publication-grade vector SVG figure generator for laboratory
//! bench decay curves, De Laval supersonic nozzle cutaways, multi-stage rocket
//! ascents, and interplanetary Lambert porkchop contour grids
//! (`#![forbid(unsafe_code)]`, zero external crates).
//!
//! Uses the perceptually uniform, color-vision-deficiency-safe Cividis colormap
//! and strict XML attribute/text escaping.

use std::fmt::Write as _;

use crate::ascent::{AscentEvaluation, InterplanetaryTransferEvaluation};
use crate::propulsion::NozzleEvaluation;

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

fn xml_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if (c.is_control() && c != ' ') || is_bidi_control(c) {
            continue;
        }
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// Perceptually uniform Cividis CVD-safe colormap hex `#rrggbb` for `t in [0, 1]`.
pub fn cividis_hex(t: f64) -> String {
    const STOPS: [[f64; 3]; 5] = [
        [0.000, 0.135, 0.305],
        [0.259, 0.306, 0.422],
        [0.488, 0.486, 0.471],
        [0.735, 0.678, 0.424],
        [0.996, 0.910, 0.220],
    ];
    let safe_t = if t.is_finite() { t } else { 0.0 };
    let u = safe_t.clamp(0.0, 1.0) * 4.0;
    let i0 = (u.floor() as usize).min(3);
    let f = u - (i0 as f64);
    let r = ((STOPS[i0][0] * (1.0 - f) + STOPS[i0 + 1][0] * f) * 255.0).round() as u8;
    let g = ((STOPS[i0][1] * (1.0 - f) + STOPS[i0 + 1][1] * f) * 255.0).round() as u8;
    let b = ((STOPS[i0][2] * (1.0 - f) + STOPS[i0 + 1][2] * f) * 255.0).round() as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Render a publication-grade vector SVG of a calibrated bench pressure/flow trace.
/// `trace` slices contain `(time_s, gauge_pressure_pa, mass_flow_kg_s)`.
pub fn render_bench_svg(
    title: &str,
    trace: &[(f64, f64, f64)],
    t99_s: f64,
    sha256_short: &str,
) -> String {
    let mut svg = String::with_capacity(4096);
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 880 420\" width=\"880\" height=\"420\">\n");
    svg.push_str("<rect width=\"880\" height=\"420\" fill=\"#f8f8f7\"/>\n");
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"36\" font-family=\"sans-serif\" font-size=\"18\" font-weight=\"700\" fill=\"#1a1a19\">{}</text>",
        xml_escape(title)
    );
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"56\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#61615f\">t99 = {:.2} ms  ·  Provenance SHA-256: {}  ·  Simulation only</text>",
        t99_s * 1000.0,
        xml_escape(sha256_short)
    );
    svg.push_str("<rect x=\"56\" y=\"76\" width=\"788\" height=\"286\" rx=\"8\" fill=\"#ffffff\" stroke=\"#dededb\"/>\n");

    let bounded_trace = &trace[..trace.len().min(4_096)];
    let max_t = bounded_trace
        .iter()
        .filter(|x| x.0.is_finite())
        .map(|x| x.0)
        .fold(1e-6_f64, f64::max);
    let max_p = bounded_trace
        .iter()
        .filter(|x| x.1.is_finite())
        .map(|x| x.1)
        .fold(1.0_f64, f64::max);
    let max_m = bounded_trace
        .iter()
        .filter(|x| x.2.is_finite())
        .map(|x| x.2)
        .fold(1e-12_f64, f64::max);

    let mut p_pts = String::new();
    let mut m_pts = String::new();
    for &(t, p, m) in bounded_trace {
        if !(t.is_finite() && p.is_finite() && m.is_finite()) {
            continue;
        }
        let x = 76.0 + (t / max_t).clamp(0.0, 1.0) * 748.0;
        let yp = 342.0 - (p / max_p).clamp(0.0, 1.0) * 244.0;
        let ym = 342.0 - (m / max_m).clamp(0.0, 1.0) * 244.0;
        let _ = write!(p_pts, "{x:.1},{yp:.1} ");
        let _ = write!(m_pts, "{x:.1},{ym:.1} ");
    }
    if !p_pts.is_empty() {
        let _ = writeln!(
            svg,
            "<polyline fill=\"none\" stroke=\"#1a1a19\" stroke-width=\"2.4\" points=\"{}\"/>",
            p_pts.trim()
        );
    }
    if !m_pts.is_empty() {
        let _ = writeln!(
            svg,
            "<polyline fill=\"none\" stroke=\"#a33e0e\" stroke-width=\"2.2\" stroke-dasharray=\"6,4\" points=\"{}\"/>",
            m_pts.trim()
        );
    }
    let _ = writeln!(
        svg,
        "<text x=\"76\" y=\"388\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#1a1a19\">Solid: Gauge Pressure (peak {:.1} Pa)   ·   Dashed: Mass Flow (peak {:.3} mg/s)   ·   Span: {:.2} ms</text>",
        max_p,
        max_m * 1e6,
        max_t * 1000.0
    );
    svg.push_str("</svg>\n");
    svg
}

/// Render a publication-grade vector SVG of a Mach-colored De Laval nozzle cutaway + centerline profile.
pub fn render_nozzle_svg(ev: &NozzleEvaluation, sha256_short: &str) -> String {
    let mut svg = String::with_capacity(8192);
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 880 420\" width=\"880\" height=\"420\">\n");
    svg.push_str("<rect width=\"880\" height=\"420\" fill=\"#f8f8f7\"/>\n");
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"36\" font-family=\"sans-serif\" font-size=\"18\" font-weight=\"700\" fill=\"#1a1a19\">{} [{}]</text>",
        xml_escape(&ev.spec.display_name),
        xml_escape(ev.regime.as_str().to_uppercase().as_str())
    );
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"56\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#61615f\">Me = {:.3}  ·  Isp = {:.1} s  ·  c* = {:.1} m/s  ·  CF = {:.3}  ·  SHA-256: {}</text>",
        ev.exit_mach,
        ev.specific_impulse_s,
        ev.characteristic_velocity_c_star_m_s,
        ev.thrust_coefficient_cf,
        xml_escape(sha256_short)
    );
    svg.push_str("<rect x=\"32\" y=\"76\" width=\"520\" height=\"286\" rx=\"8\" fill=\"#ffffff\" stroke=\"#dededb\"/>\n");
    svg.push_str("<rect x=\"568\" y=\"76\" width=\"280\" height=\"286\" rx=\"8\" fill=\"#ffffff\" stroke=\"#dededb\"/>\n");

    let max_m = ev
        .axial_profile
        .iter()
        .map(|s| s.mach)
        .fold(1.2_f64, f64::max);
    let max_ar = ev
        .axial_profile
        .iter()
        .map(|s| s.area_ratio)
        .fold(1.05_f64, f64::max);
    let log_ar_max = max_ar.ln().max(0.15);

    let x0 = 56.0;
    let x_span = 440.0;
    let y_mid = 219.0;
    let mut upper = String::new();
    let mut lower = String::new();
    let mut m_pts = String::new();
    let mut p_pts = String::new();

    for i in 0..ev.axial_profile.len() {
        let s = &ev.axial_profile[i];
        let r_px = 18.0 + (s.area_ratio.max(1.0).ln() / log_ar_max).clamp(0.0, 1.0) * 86.0;
        let px = x0 + s.x_norm * x_span;
        let _ = write!(upper, "{px:.1},{:.1} ", y_mid - r_px);
        let _ = write!(lower, "{px:.1},{:.1} ", y_mid + r_px);

        let gx = 590.0 + s.x_norm * 236.0;
        let my = 336.0 - (s.mach / max_m).clamp(0.0, 1.0) * 224.0;
        let py = 336.0 - s.p_over_p0.clamp(0.0, 1.0) * 224.0;
        let _ = write!(m_pts, "{gx:.1},{my:.1} ");
        let _ = write!(p_pts, "{gx:.1},{py:.1} ");

        if i + 1 < ev.axial_profile.len() {
            let s2 = &ev.axial_profile[i + 1];
            let r_px2 = 18.0 + (s2.area_ratio.max(1.0).ln() / log_ar_max).clamp(0.0, 1.0) * 86.0;
            let px2 = x0 + s2.x_norm * x_span;
            let col = cividis_hex(0.5 * (s.mach + s2.mach) / max_m);
            let _ = writeln!(
                svg,
                "<polygon points=\"{px:.1},{:.1} {px2:.1},{:.1} {px2:.1},{:.1} {px:.1},{:.1}\" fill=\"{col}\" fill-opacity=\"0.9\"/>",
                y_mid - r_px,
                y_mid - r_px2,
                y_mid + r_px2,
                y_mid + r_px
            );
        }
    }
    let _ = writeln!(
        svg,
        "<polyline fill=\"none\" stroke=\"#1a1a19\" stroke-width=\"2.4\" points=\"{}\"/>",
        upper.trim()
    );
    let _ = writeln!(
        svg,
        "<polyline fill=\"none\" stroke=\"#1a1a19\" stroke-width=\"2.4\" points=\"{}\"/>",
        lower.trim()
    );
    if let Some(sh_ar) = ev.shock_area_ratio
        && let Some(st) = ev
            .axial_profile
            .iter()
            .find(|s| s.x_norm >= 0.3125 && s.area_ratio >= sh_ar)
    {
        let sx = x0 + st.x_norm * x_span;
        let _ = writeln!(
            svg,
            "<line x1=\"{sx:.1}\" y1=\"104\" x2=\"{sx:.1}\" y2=\"334\" stroke=\"#ff3b30\" stroke-width=\"3.2\"/>"
        );
        let _ = writeln!(
            svg,
            "<text x=\"{:.1}\" y=\"98\" font-family=\"sans-serif\" font-size=\"11\" font-weight=\"700\" fill=\"#ff3b30\">NORMAL SHOCK</text>",
            (sx - 36.0).clamp(190.0, 440.0)
        );
    }
    let _ = writeln!(
        svg,
        "<polyline fill=\"none\" stroke=\"#1a1a19\" stroke-width=\"1.8\" points=\"{}\"/>",
        p_pts.trim()
    );
    let _ = writeln!(
        svg,
        "<polyline fill=\"none\" stroke=\"#a33e0e\" stroke-width=\"2.4\" points=\"{}\"/>",
        m_pts.trim()
    );
    svg.push_str("<text x=\"586\" y=\"98\" font-family=\"sans-serif\" font-size=\"11\" font-weight=\"700\" fill=\"#1a1a19\">Centerline M(x) (accent) &amp; P/P0 (ink)</text>\n");
    svg.push_str("<text x=\"32\" y=\"392\" font-family=\"sans-serif\" font-size=\"11\" fill=\"#61615f\">Cividis CVD-safe Mach colormap (log-scaled nozzle bell)  ·  Quasi-1D adiabatic simulation</text>\n");
    svg.push_str("</svg>\n");
    svg
}

/// Render a publication-grade vector SVG of a multi-stage rocket ascent + Max-Q trajectory.
pub fn render_launch_svg(ev: &AscentEvaluation, sha256_short: &str) -> String {
    let mut svg = String::with_capacity(6144);
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 880 420\" width=\"880\" height=\"420\">\n");
    svg.push_str("<rect width=\"880\" height=\"420\" fill=\"#f8f8f7\"/>\n");
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"36\" font-family=\"sans-serif\" font-size=\"18\" font-weight=\"700\" fill=\"#1a1a19\">{} [{}]</text>",
        xml_escape(&ev.spec.display_name),
        if ev.orbit_achieved {
            "ORBIT ACHIEVED"
        } else {
            "SUBORBITAL"
        }
    );
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"56\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#61615f\">Max-Q = {:.1} kPa  ·  Pe = {:.1} km  ·  e = {:.4}  ·  SHA-256: {}</text>",
        ev.max_q_pa / 1000.0,
        ev.final_periapsis_altitude_m / 1000.0,
        ev.final_eccentricity,
        xml_escape(sha256_short)
    );
    svg.push_str("<rect x=\"32\" y=\"76\" width=\"816\" height=\"286\" rx=\"8\" fill=\"#ffffff\" stroke=\"#dededb\"/>\n");

    let max_dr = ev
        .trajectory
        .iter()
        .map(|s| s.downrange_m)
        .fold(1.0_f64, f64::max);
    let max_alt = ev
        .trajectory
        .iter()
        .map(|s| s.altitude_m)
        .fold(1.0_f64, f64::max);

    let mut s1 = String::new();
    let mut s2 = String::new();
    for pt in &ev.trajectory {
        if !(pt.downrange_m.is_finite() && pt.altitude_m.is_finite()) {
            continue;
        }
        let x = 58.0 + (pt.downrange_m / max_dr).clamp(0.0, 1.0) * 760.0;
        let y = 342.0 - (pt.altitude_m / max_alt).clamp(0.0, 1.0) * 240.0;
        if pt.stage_index <= 1 {
            let _ = write!(s1, "{x:.1},{y:.1} ");
        } else {
            let _ = write!(s2, "{x:.1},{y:.1} ");
        }
    }
    if !s1.is_empty() {
        let _ = writeln!(
            svg,
            "<polyline fill=\"none\" stroke=\"#a33e0e\" stroke-width=\"2.8\" points=\"{}\"/>",
            s1.trim()
        );
    }
    if !s2.is_empty() {
        let _ = writeln!(
            svg,
            "<polyline fill=\"none\" stroke=\"#1a1a19\" stroke-width=\"2.6\" points=\"{}\"/>",
            s2.trim()
        );
    }
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"392\" font-family=\"sans-serif\" font-size=\"11\" fill=\"#61615f\">Stage 1 (accent) &amp; Stage 2 (ink)  ·  Gravity loss {:.0} m/s  ·  Drag loss {:.0} m/s  ·  Delivered dv {:.0} m/s</text>",
        ev.gravity_loss_m_s, ev.drag_loss_m_s, ev.delivered_dv_m_s
    );
    svg.push_str("</svg>\n");
    svg
}

/// Render a publication-grade vector SVG of a 9x9 interplanetary Lambert porkchop delta-v grid.
pub fn render_transfer_svg(ev: &InterplanetaryTransferEvaluation, sha256_short: &str) -> String {
    let mut svg = String::with_capacity(8192);
    svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 880 420\" width=\"880\" height=\"420\">\n");
    svg.push_str("<rect width=\"880\" height=\"420\" fill=\"#f8f8f7\"/>\n");
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"36\" font-family=\"sans-serif\" font-size=\"18\" font-weight=\"700\" fill=\"#1a1a19\">Interplanetary Lambert Porkchop: {} -&gt; {}</text>",
        xml_escape(&ev.from.display_name),
        xml_escape(&ev.to.display_name)
    );
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"56\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#61615f\">TOF = {:.1} d  ·  C3 = {:.2} km2/s2  ·  Total dv = {:.3} km/s  ·  SHA-256: {}</text>",
        ev.tof_days,
        ev.c3_depart_km2_s2,
        ev.total_dv_m_s / 1000.0,
        xml_escape(sha256_short)
    );
    svg.push_str("<rect x=\"32\" y=\"76\" width=\"816\" height=\"286\" rx=\"8\" fill=\"#ffffff\" stroke=\"#dededb\"/>\n");

    let finite_dvs = ev
        .porkchop_grid
        .iter()
        .map(|c| c.total_dv_m_s)
        .filter(|v| v.is_finite());
    let min_dv = finite_dvs.clone().fold(f64::INFINITY, f64::min);
    let min_dv = if min_dv.is_finite() {
        min_dv
    } else if ev.total_dv_m_s.is_finite() {
        ev.total_dv_m_s
    } else {
        0.0
    };
    let max_dv = finite_dvs.fold(min_dv + 1.0, f64::max);
    let span = (max_dv - min_dv).max(1.0);
    let gx0 = 72.0;
    let gy0 = 96.0;
    let cw = 720.0 / 9.0;
    let ch = 234.0 / 9.0;

    for cell in ev.porkchop_grid.iter().take(81) {
        if !cell.total_dv_m_s.is_finite() || cell.row >= 9 || cell.col >= 9 {
            continue;
        }
        let norm = 1.0 - ((cell.total_dv_m_s - min_dv) / span).clamp(0.0, 1.0);
        let col_hex = cividis_hex(norm);
        let rx = gx0 + (cell.col as f64) * cw;
        let ry = gy0 + ((8 - cell.row) as f64) * ch;
        let _ = writeln!(
            svg,
            "<rect x=\"{rx:.1}\" y=\"{ry:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{col_hex}\"/>",
            cw - 1.5,
            ch - 1.5
        );
    }
    let _ = writeln!(
        svg,
        "<text x=\"32\" y=\"392\" font-family=\"sans-serif\" font-size=\"11\" fill=\"#61615f\">Cividis CVD-safe contour (bright = minimum dv {:.2} km/s; dark = {:.2} km/s)  ·  Patched-conic universal Lambert</text>",
        min_dv / 1000.0,
        max_dv / 1000.0
    );
    svg.push_str("</svg>\n");
    svg
}
