//! Pure-Rust publication-grade Lab Report generator (`fart report`) producing
//! reproducible Markdown, ready-to-compile LaTeX (`booktabs`), and CVD-safe
//! Cividis vector SVG figures with canonical SHA-256 receipts and explicit
//! simulation-only nonclaims.

use std::fmt::Write as _;

use fart_core::ascent::{
    evaluate_interplanetary_transfer, find_launch_vehicle, simulate_multistage_ascent,
};
use fart_core::plot_svg::{
    render_bench_svg, render_launch_svg, render_nozzle_svg, render_transfer_svg,
};
use fart_core::propulsion::{find_nozzle_scenario, solve_de_laval_nozzle};
use serde_json::Value;

use crate::bench::capture as bench_capture;
use crate::profiles::sanitize_token;
use crate::propulsion::{
    NozzleOverrides, propulsion_launch_json, propulsion_nozzle_json, propulsion_transfer_json,
};

fn is_bidi_control(c: char) -> bool {
    matches!(
        c,
        '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

fn tex_escape(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for c in raw.chars() {
        if (c.is_control() && c != ' ') || is_bidi_control(c) {
            continue;
        }
        match c {
            '\\' => out.push_str("\\textbackslash{}"),
            '&' => out.push_str("\\&"),
            '%' => out.push_str("\\%"),
            '$' => out.push_str("\\$"),
            '#' => out.push_str("\\#"),
            '_' => out.push_str("\\_"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '~' => out.push_str("\\textasciitilde{}"),
            '^' => out.push_str("\\textasciicircum{}"),
            _ => out.push(c),
        }
    }
    out
}

/// Generate a standalone Markdown (`md`), LaTeX (`tex`), or vector SVG (`svg`)
/// scientific lab report for `kind` (`bench`, `nozzle`, `launch`, or `transfer`).
pub fn generate_lab_report(
    kind: &str,
    target: Option<&str>,
    format: &str,
) -> Result<String, String> {
    if !matches!(format, "md" | "tex" | "svg") {
        return Err(format!(
            "unsupported report format '{}'; expected md, tex, or svg",
            sanitize_token(format)
        ));
    }
    match kind {
        "bench" => report_bench(target, format),
        "nozzle" => report_nozzle(target.unwrap_or("shock-inside-bell"), format),
        "launch" => report_launch(target.unwrap_or("earth-leo-two-stage"), format),
        "transfer" => report_transfer(target.unwrap_or("earth-mars"), format),
        other => Err(format!(
            "unsupported report kind '{}'; expected bench, nozzle, launch, or transfer",
            sanitize_token(other)
        )),
    }
}

fn report_bench(target: Option<&str>, format: &str) -> Result<String, String> {
    // Parse optional "V,A,Cd,Pa" or default to Reference Pfft (100, 1.0, 0.80, 930)
    let settings = if let Some(spec) = target {
        let parts: Vec<&str> = spec.split(',').collect();
        if parts.len() != 4 {
            return Err(
                "bench target must be 'V_mL,A_mm2,Cd,Pa' (e.g. 100,1.0,0.8,930)".to_owned(),
            );
        }
        let mut arr = [0.0_f64; 4];
        for (i, p) in parts.iter().enumerate() {
            let v: f64 = p
                .trim()
                .parse()
                .map_err(|_| "bench target requires 4 finite numbers".to_owned())?;
            if !v.is_finite() {
                return Err("bench target values must be finite".to_owned());
            }
            arr[i] = v;
        }
        arr
    } else {
        [100.0, 1.0, 0.8, 930.0]
    };

    let cap = bench_capture(settings)?;
    let doc: Value = serde_json::from_str(&cap.report).map_err(|e| e.to_string())?;
    let t99 = doc["t99_s"].as_f64().unwrap_or(0.0);
    let impulse = doc["impulse_ns"].as_f64().unwrap_or(0.0);
    let sha = doc["wav_sha256"].as_str().unwrap_or("unknown");
    let sha_short = &sha[..sha.len().min(16)];
    let trace: Vec<(f64, f64, f64)> = doc["trace"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|pt| {
                    let a = pt.as_array()?;
                    Some((
                        a.first()?.as_f64()?,
                        a.get(1)?.as_f64()?,
                        a.get(2)?.as_f64()?,
                    ))
                })
                .collect()
        })
        .unwrap_or_default();

    let title = format!(
        "Calibrated Blowdown Bench ({:.1} mL, {:.2} mm2, Cd {:.2}, {:.0} Pa)",
        settings[0], settings[1], settings[2], settings[3]
    );
    match format {
        "svg" => Ok(render_bench_svg(&title, &trace, t99, sha_short)),
        "md" => {
            let mut out = String::new();
            let _ = writeln!(out, "# F.A.R.T. Lab Bench Report: {title}\n");
            let _ = writeln!(out, "| Quantity | Value | Unit |");
            let _ = writeln!(out, "| --- | ---: | --- |");
            let _ = writeln!(out, "| Reservoir volume $V$ | {:.3} | mL |", settings[0]);
            let _ = writeln!(out, "| Aperture area $A$ | {:.3} | mm² |", settings[1]);
            let _ = writeln!(
                out,
                "| Discharge coefficient $C_d$ | {:.3} | 1 |",
                settings[2]
            );
            let _ = writeln!(
                out,
                "| Initial gauge overpressure $\\Delta P_0$ | {:.1} | Pa |",
                settings[3]
            );
            let _ = writeln!(
                out,
                "| 99% pressure-decay milestone $t_{{99}}$ | {:.3} | ms |",
                t99 * 1000.0
            );
            let _ = writeln!(out, "| Recoil impulse $I$ | {:.6e} | N·s |", impulse);
            let _ = writeln!(out, "| Audio WAV SHA-256 | `{sha}` | hex |\n");
            let _ = writeln!(out, "## Model Scope & Scientific Honesty\n");
            let _ = writeln!(
                out,
                "Coupled continuum ideal-gas reservoir-restriction blowdown with two-mass acoustic synthesis. Software and numerical verification only; no empirical or biological validation is claimed."
            );
            Ok(out)
        }
        _ => {
            let mut out = String::new();
            let _ = writeln!(out, "\\documentclass[11pt]{{article}}");
            let _ = writeln!(out, "\\usepackage{{booktabs,amsmath}}");
            let _ = writeln!(out, "\\begin{{document}}");
            let _ = writeln!(
                out,
                "\\section*{{F.A.R.T. Lab Report: {}}}",
                tex_escape(&title)
            );
            let _ = writeln!(out, "\\begin{{tabular}}{{lrl}}");
            let _ = writeln!(out, "\\toprule");
            let _ = writeln!(out, "Quantity & Value & Unit \\\\");
            let _ = writeln!(out, "\\midrule");
            let _ = writeln!(out, "Reservoir volume $V$ & {:.3} & mL \\\\", settings[0]);
            let _ = writeln!(
                out,
                "Aperture area $A$ & {:.3} & $\\text{{mm}}^2$ \\\\",
                settings[1]
            );
            let _ = writeln!(
                out,
                "Discharge coefficient $C_d$ & {:.3} & 1 \\\\",
                settings[2]
            );
            let _ = writeln!(
                out,
                "Initial gauge overpressure $\\Delta P_0$ & {:.1} & Pa \\\\",
                settings[3]
            );
            let _ = writeln!(out, "Decay time $t_{{99}}$ & {:.3} & ms \\\\", t99 * 1000.0);
            let _ = writeln!(out, "Recoil impulse $I$ & {:.6e} & N\\,s \\\\", impulse);
            let _ = writeln!(out, "\\bottomrule");
            let _ = writeln!(out, "\\end{{tabular}}");
            let _ = writeln!(
                out,
                "\\par\\medskip\\noindent\\textbf{{Provenance SHA-256:}} \\texttt{{{}}}",
                tex_escape(sha)
            );
            let _ = writeln!(
                out,
                "\\par\\noindent\\textbf{{Scope:}} Deterministic continuum simulation only; not empirical validation."
            );
            let _ = writeln!(out, "\\end{{document}}");
            Ok(out)
        }
    }
}

fn report_nozzle(scenario_id: &str, format: &str) -> Result<String, String> {
    let raw = propulsion_nozzle_json(scenario_id, &NozzleOverrides::default())?;
    let doc: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let sha = doc["record_sha256"].as_str().unwrap_or("unknown");
    let sha_short = &sha[..sha.len().min(16)];
    let spec = find_nozzle_scenario(scenario_id)
        .ok_or_else(|| format!("unknown nozzle scenario '{}'", sanitize_token(scenario_id)))?;
    let ev = solve_de_laval_nozzle(&spec)?;

    match format {
        "svg" => Ok(render_nozzle_svg(&ev, sha_short)),
        "md" => {
            let mut out = String::new();
            let _ = writeln!(out, "# De Laval Nozzle Report: {}\n", ev.spec.display_name);
            let _ = writeln!(out, "| Metric | Value | Unit |");
            let _ = writeln!(out, "| --- | ---: | --- |");
            let _ = writeln!(out, "| Operating regime | `{}` | — |", ev.regime.as_str());
            let _ = writeln!(
                out,
                "| Area ratio $A_e/A_t$ | {:.3} | 1 |",
                ev.spec.area_ratio
            );
            let _ = writeln!(
                out,
                "| Chamber $(P_0, T_0)$ | {:.3e} / {:.1} | Pa / K |",
                ev.spec.chamber_pressure_pa, ev.spec.chamber_temperature_k
            );
            let _ = writeln!(out, "| Exit Mach $M_e$ | {:.4} | 1 |", ev.exit_mach);
            let _ = writeln!(
                out,
                "| Specific impulse $I_{{sp}}$ | {:.2} | s |",
                ev.specific_impulse_s
            );
            let _ = writeln!(
                out,
                "| Characteristic velocity $c^*$ | {:.2} | m/s |",
                ev.characteristic_velocity_c_star_m_s
            );
            let _ = writeln!(
                out,
                "| Thrust coefficient $C_F$ | {:.4} | 1 |",
                ev.thrust_coefficient_cf
            );
            let _ = writeln!(out, "| Thrust $F$ | {:.4e} | N |", ev.thrust_n);
            let _ = writeln!(
                out,
                "| Continuity residual | {:.3e} | rel |",
                ev.mass_continuity_residual_rel
            );
            let _ = writeln!(
                out,
                "| Entropy jump $\\Delta s/R$ | {:.5} | 1 |",
                ev.entropy_jump_over_r
            );
            let _ = writeln!(out, "| Record SHA-256 | `{sha}` | hex |\n");
            let _ = writeln!(out, "## Model Scope\n");
            let _ = writeln!(
                out,
                "Quasi-1D calorically perfect isentropic nozzle with adiabatic Rankine-Hugoniot normal shock and Redlich-Kwong departure audit. Simulation only; no hardware test-stand validation."
            );
            Ok(out)
        }
        _ => {
            let mut out = String::new();
            let _ = writeln!(out, "\\documentclass[11pt]{{article}}");
            let _ = writeln!(out, "\\usepackage{{booktabs,amsmath}}");
            let _ = writeln!(out, "\\begin{{document}}");
            let _ = writeln!(
                out,
                "\\section*{{De Laval Nozzle Report: {}}}",
                tex_escape(&ev.spec.display_name)
            );
            let _ = writeln!(out, "\\begin{{tabular}}{{lrl}}");
            let _ = writeln!(out, "\\toprule");
            let _ = writeln!(out, "Metric & Value & Unit \\\\");
            let _ = writeln!(out, "\\midrule");
            let _ = writeln!(
                out,
                "Regime & \\texttt{{{}}} & -- \\\\",
                tex_escape(ev.regime.as_str())
            );
            let _ = writeln!(
                out,
                "Area ratio $A_e/A_t$ & {:.3} & 1 \\\\",
                ev.spec.area_ratio
            );
            let _ = writeln!(out, "Exit Mach $M_e$ & {:.4} & 1 \\\\", ev.exit_mach);
            let _ = writeln!(
                out,
                "Specific impulse $I_{{\\mathrm{{sp}}}}$ & {:.2} & s \\\\",
                ev.specific_impulse_s
            );
            let _ = writeln!(
                out,
                "Characteristic velocity $c^*$ & {:.2} & m/s \\\\",
                ev.characteristic_velocity_c_star_m_s
            );
            let _ = writeln!(
                out,
                "Thrust coefficient $C_F$ & {:.4} & 1 \\\\",
                ev.thrust_coefficient_cf
            );
            let _ = writeln!(
                out,
                "Continuity residual & {:.3e} & rel \\\\",
                ev.mass_continuity_residual_rel
            );
            let _ = writeln!(
                out,
                "Entropy jump $\\Delta s / R$ & {:.5} & 1 \\\\",
                ev.entropy_jump_over_r
            );
            let _ = writeln!(out, "\\bottomrule");
            let _ = writeln!(out, "\\end{{tabular}}");
            let _ = writeln!(
                out,
                "\\par\\medskip\\noindent\\textbf{{Record SHA-256:}} \\texttt{{{}}}",
                tex_escape(sha)
            );
            let _ = writeln!(
                out,
                "\\par\\noindent\\textbf{{Scope:}} Quasi-1D adiabatic simulation only; not empirical engine validation."
            );
            let _ = writeln!(out, "\\end{{document}}");
            Ok(out)
        }
    }
}

fn report_launch(vehicle_id: &str, format: &str) -> Result<String, String> {
    let raw = propulsion_launch_json(vehicle_id, None, None)?;
    let doc: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let sha = doc["record_sha256"].as_str().unwrap_or("unknown");
    let sha_short = &sha[..sha.len().min(16)];
    let spec = find_launch_vehicle(vehicle_id)
        .ok_or_else(|| format!("unknown launch vehicle '{}'", sanitize_token(vehicle_id)))?;
    let ev = simulate_multistage_ascent(&spec)?;

    match format {
        "svg" => Ok(render_launch_svg(&ev, sha_short)),
        "md" => {
            let mut out = String::new();
            let _ = writeln!(
                out,
                "# Multi-Stage Ascent Report: {}\n",
                ev.spec.display_name
            );
            let _ = writeln!(out, "| Metric | Value | Unit |");
            let _ = writeln!(out, "| --- | ---: | --- |");
            let _ = writeln!(out, "| Orbit achieved | `{}` | bool |", ev.orbit_achieved);
            let _ = writeln!(out, "| Liftoff TWR | {:.3} | 1 |", ev.liftoff_twr);
            let _ = writeln!(
                out,
                "| Ideal vacuum $\\Delta v$ | {:.1} | m/s |",
                ev.ideal_vacuum_dv_m_s
            );
            let _ = writeln!(
                out,
                "| Delivered $\\Delta v$ | {:.1} | m/s |",
                ev.delivered_dv_m_s
            );
            let _ = writeln!(
                out,
                "| Gravity / Drag / Pressure loss | {:.1} / {:.1} / {:.1} | m/s |",
                ev.gravity_loss_m_s, ev.drag_loss_m_s, ev.pressure_loss_m_s
            );
            let _ = writeln!(
                out,
                "| Max-Q dynamic pressure | {:.2} | kPa |",
                ev.max_q_pa / 1000.0
            );
            let _ = writeln!(
                out,
                "| Final periapsis altitude | {:.1} | m |",
                ev.final_periapsis_altitude_m
            );
            let _ = writeln!(
                out,
                "| Final eccentricity $e$ | {:.5} | 1 |",
                ev.final_eccentricity
            );
            let _ = writeln!(out, "| Record SHA-256 | `{sha}` | hex |\n");
            let _ = writeln!(out, "## Model Scope\n");
            let _ = writeln!(
                out,
                "Planar 2D RK4 multi-stage gravity-turn ascent with US76/Mars atmosphere and smooth transonic drag; omits planetary rotation, winds, and 3D inclination."
            );
            Ok(out)
        }
        _ => {
            let mut out = String::new();
            let _ = writeln!(out, "\\documentclass[11pt]{{article}}");
            let _ = writeln!(out, "\\usepackage{{booktabs,amsmath}}");
            let _ = writeln!(out, "\\begin{{document}}");
            let _ = writeln!(
                out,
                "\\section*{{Multi-Stage Ascent Report: {}}}",
                tex_escape(&ev.spec.display_name)
            );
            let _ = writeln!(out, "\\begin{{tabular}}{{lrl}}");
            let _ = writeln!(out, "\\toprule");
            let _ = writeln!(out, "Metric & Value & Unit \\\\");
            let _ = writeln!(out, "\\midrule");
            let _ = writeln!(
                out,
                "Orbit achieved & \\texttt{{{}}} & bool \\\\",
                ev.orbit_achieved
            );
            let _ = writeln!(out, "Liftoff TWR & {:.3} & 1 \\\\", ev.liftoff_twr);
            let _ = writeln!(
                out,
                "Ideal vacuum $\\Delta v$ & {:.1} & m/s \\\\",
                ev.ideal_vacuum_dv_m_s
            );
            let _ = writeln!(
                out,
                "Delivered $\\Delta v$ & {:.1} & m/s \\\\",
                ev.delivered_dv_m_s
            );
            let _ = writeln!(out, "Gravity loss & {:.1} & m/s \\\\", ev.gravity_loss_m_s);
            let _ = writeln!(out, "Drag loss & {:.1} & m/s \\\\", ev.drag_loss_m_s);
            let _ = writeln!(out, "Max-Q & {:.2} & kPa \\\\", ev.max_q_pa / 1000.0);
            let _ = writeln!(
                out,
                "Final periapsis & {:.1} & m \\\\",
                ev.final_periapsis_altitude_m
            );
            let _ = writeln!(out, "\\bottomrule");
            let _ = writeln!(out, "\\end{{tabular}}");
            let _ = writeln!(
                out,
                "\\par\\medskip\\noindent\\textbf{{Record SHA-256:}} \\texttt{{{}}}",
                tex_escape(sha)
            );
            let _ = writeln!(out, "\\end{{document}}");
            Ok(out)
        }
    }
}

fn report_transfer(pair: &str, format: &str) -> Result<String, String> {
    let (from_id, to_id) = pair
        .split_once('-')
        .or_else(|| pair.split_once(':'))
        .ok_or_else(|| {
            format!(
                "invalid transfer target '{}'; expected '<from>-<to>' (e.g. earth-mars)",
                sanitize_token(pair)
            )
        })?;
    let raw = propulsion_transfer_json(from_id, to_id, None, None)?;
    let doc: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let sha = doc["record_sha256"].as_str().unwrap_or("unknown");
    let sha_short = &sha[..sha.len().min(16)];
    let ev = evaluate_interplanetary_transfer(from_id, to_id, None, None)?;

    match format {
        "svg" => Ok(render_transfer_svg(&ev, sha_short)),
        "md" => {
            let mut out = String::new();
            let _ = writeln!(
                out,
                "# Interplanetary Lambert Transfer: {} -> {}\n",
                ev.from.display_name, ev.to.display_name
            );
            let _ = writeln!(out, "| Metric | Value | Unit |");
            let _ = writeln!(out, "| --- | ---: | --- |");
            let _ = writeln!(
                out,
                "| Time of flight (Hohmann) | {:.2} | days |",
                ev.tof_days
            );
            let _ = writeln!(
                out,
                "| Synodic launch window | {:.1} | days |",
                ev.synodic_period_days
            );
            let _ = writeln!(
                out,
                "| Characteristic energy $C_3$ | {:.3} | km²/s² |",
                ev.c3_depart_km2_s2
            );
            let _ = writeln!(
                out,
                "| Departure $v_\\infty$ / Oberth $\\Delta v_1$ | {:.3} / {:.3} | km/s |",
                ev.v_inf_depart_m_s / 1000.0,
                ev.dv_depart_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "| Arrival $v_\\infty$ / Capture $\\Delta v_2$ | {:.3} / {:.3} | km/s |",
                ev.v_inf_arrive_m_s / 1000.0,
                ev.dv_arrive_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "| Total mission $\\Delta v$ | {:.3} | km/s |",
                ev.total_dv_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "| Lambert TOF residual | {:.3e} | rel |",
                ev.lambert_tof_residual_rel
            );
            let _ = writeln!(out, "| Record SHA-256 | `{sha}` | hex |\n");
            let _ = writeln!(out, "## Model Scope\n");
            let _ = writeln!(
                out,
                "Coplanar circular-planet patched-conic universal-variable Lambert transfer with Oberth hyperbolic burns; omits planetary eccentricity, inclination, and N-body gravity assists."
            );
            Ok(out)
        }
        _ => {
            let mut out = String::new();
            let _ = writeln!(out, "\\documentclass[11pt]{{article}}");
            let _ = writeln!(out, "\\usepackage{{booktabs,amsmath}}");
            let _ = writeln!(out, "\\begin{{document}}");
            let _ = writeln!(
                out,
                "\\section*{{Interplanetary Transfer: {} to {}}}",
                tex_escape(&ev.from.display_name),
                tex_escape(&ev.to.display_name)
            );
            let _ = writeln!(out, "\\begin{{tabular}}{{lrl}}");
            let _ = writeln!(out, "\\toprule");
            let _ = writeln!(out, "Metric & Value & Unit \\\\");
            let _ = writeln!(out, "\\midrule");
            let _ = writeln!(out, "Time of flight & {:.2} & days \\\\", ev.tof_days);
            let _ = writeln!(
                out,
                "Characteristic energy $C_3$ & {:.3} & $\\text{{km}}^2/\\text{{s}}^2$ \\\\",
                ev.c3_depart_km2_s2
            );
            let _ = writeln!(
                out,
                "Oberth departure $\\Delta v_1$ & {:.3} & km/s \\\\",
                ev.dv_depart_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "Capture arrival $\\Delta v_2$ & {:.3} & km/s \\\\",
                ev.dv_arrive_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "Total $\\Delta v$ & {:.3} & km/s \\\\",
                ev.total_dv_m_s / 1000.0
            );
            let _ = writeln!(
                out,
                "Lambert residual & {:.3e} & rel \\\\",
                ev.lambert_tof_residual_rel
            );
            let _ = writeln!(out, "\\bottomrule");
            let _ = writeln!(out, "\\end{{tabular}}");
            let _ = writeln!(
                out,
                "\\par\\medskip\\noindent\\textbf{{Record SHA-256:}} \\texttt{{{}}}",
                tex_escape(sha)
            );
            let _ = writeln!(out, "\\end{{document}}");
            Ok(out)
        }
    }
}
