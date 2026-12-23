//! Interactive comparison of retained quick runs and live off-grid bench settings.
//! No terminal mode changes.
use crate::render_sparkline;
use fart_services::missions::{
    builtin_escape_overlay_count, builtin_whatif_overlay_count, escape_overlay_line,
    whatif_overlay_line,
};
use fart_services::multiverse::{
    builtin_gas_overlay_count, builtin_universe_count, gas_overlay_line, universe_overlay_line,
};
use fart_services::profiles::{ViewDepth, builtin_world_profiles};
use fart_services::propulsion::{
    builtin_nozzle_count, nozzle_overlay_line, nozzle_pressure_overlay_line,
};
use fart_services::quick::{AcousticPreset, QuickRunReport, QuickRunRequest, run_quick};
use fart_services::workspace_catalog::{
    DisplayUnits, WorkspaceId, entries as catalog_entries, find_user_preset,
    format_bench_inputs_for_display,
};
use std::io::{self, BufRead, Read, Write};

#[derive(Clone, Copy)]
enum BaselineKind {
    Preset(u8),
    Custom(u64),
}

/// Run an Enter-driven bench. The same byte stream also drives scripted sessions.
/// Terminal controls are emitted only for an interactive color display.
pub fn session(
    input: &mut dyn Read,
    out: &mut dyn Write,
    reader: bool,
    unicode: bool,
    color: bool,
) -> io::Result<()> {
    session_with_units(input, out, reader, unicode, color, DisplayUnits::Si)
}

/// Run an Enter-driven bench with explicit initial display-only units (`Si` or `Imperial`).
pub fn session_with_units(
    input: &mut dyn Read,
    out: &mut dyn Write,
    reader: bool,
    unicode: bool,
    color: bool,
    initial_units: DisplayUnits,
) -> io::Result<()> {
    let mut input = io::BufReader::new(input);
    let mut records: Vec<Option<QuickRunReport>> = (0..5).map(|_| None).collect();
    let mut level = 3u8;
    let mut custom: Option<fart_services::bench::BenchSummary> = None;
    let mut custom_run_id = 0u64;
    let mut baseline: Option<(BaselineKind, f64, f64)> = None;
    let mut details = false;
    let mut depth = ViewDepth::Lab;
    let mut display_units = initial_units;
    let mut active_preset: Option<&'static str> = None;
    let mut show_workspace_help = false;
    let worlds = builtin_world_profiles();
    let mut world_idx = 0usize;
    let universe_count = builtin_universe_count();
    let mut universe_idx: Option<usize> = None;
    let nozzle_count = builtin_nozzle_count();
    let mut nozzle_idx: Option<usize> = None;
    let escape_count = builtin_escape_overlay_count();
    let mut escape_idx: Option<usize> = None;
    let whatif_count = builtin_whatif_overlay_count();
    let mut whatif_idx: Option<usize> = None;
    let gas_count = builtin_gas_overlay_count();
    let mut gas_idx: Option<usize> = None;
    let mut live_nozzle_line: Option<String> = None;
    let mut notice = "";
    let mut turns = 0usize;
    const MAX_SESSION_TURNS: usize = 512;
    let (accent, reset) = if color && !reader {
        ("\x1b[1m", "\x1b[0m")
    } else {
        ("", "")
    };
    loop {
        turns += 1;
        if turns > MAX_SESSION_TURNS {
            return Err(io::Error::other("interactive session turn budget exceeded"));
        }
        let slot = &mut records[usize::from(level - 1)];
        if slot.is_none() {
            *slot = Some(
                run_quick(&QuickRunRequest {
                    preset: AcousticPreset::Intensity(level),
                    ..Default::default()
                })
                .map_err(io::Error::other)?,
            );
        }
        let record = slot.as_ref().expect("initialized above");
        if color && !reader {
            write!(out, "\x1b[2J\x1b[H")?;
        }
        // Keep presets 1..5 and live `set` runs strictly apples-to-apples:
        // both display full equalization `elapsed_s` (ms) and first-spring scale `Hz`.
        let (
            ms,
            hz,
            volume_ml,
            cd,
            overpressure_pa,
            area_mm2,
            digest_prefix,
            replay_cmd,
            spark_ref,
        ) = if let Some(ref summary) = custom {
            (
                summary.elapsed_s * 1000.0,
                summary.fundamental_flutter_hz,
                summary.volume_ml,
                summary.cd,
                summary.overpressure_pa,
                summary.area_mm2,
                summary.record_sha256.chars().take(16).collect::<String>(),
                format!(
                    "fart bench {} {} {} {}",
                    summary.volume_ml, summary.area_mm2, summary.cd, summary.overpressure_pa
                ),
                summary.sparkline_samples.as_slice(),
            )
        } else {
            (
                1000.0 * record.accurate_elapsed_s,
                record.oscillator.fundamental_flutter_hz,
                record.morphology.reservoir_volume_m3 * 1e6,
                record.morphology.discharge_coefficient,
                record.morphology.overpressure_pa,
                record.morphology.aperture_area_m2 * 1e6,
                record.physics_audio_digest[..16].to_owned(),
                format!("fart quick --preset {level}"),
                record.flow_sparkline_samples.as_slice(),
            )
        };
        let world = &worlds[world_idx];
        let depth_tag = depth.as_str().to_ascii_uppercase();
        let unit_tag = match display_units {
            DisplayUnits::Si => "SI",
            DisplayUnits::Imperial => "IMPERIAL",
        };
        let preset_tag = active_preset.unwrap_or("custom");
        if let Some(ref summary) = custom {
            writeln!(
                out,
                "{accent}F.A.R.T. LAB   /   DISCHARGE BENCH{reset}     CUSTOM #{}   [{depth_tag} | {} | {unit_tag} | preset:{preset_tag}]",
                summary.run_id, world.id
            )?;
        } else {
            writeln!(
                out,
                "{accent}F.A.R.T. LAB   /   DISCHARGE BENCH{reset}     RUN 0{level}      [{depth_tag} | {} | {unit_tag} | preset:{preset_tag}]",
                world.id
            )?;
        }
        if depth == ViewDepth::Explorer {
            let current_kind = match custom {
                Some(ref summary) => BaselineKind::Custom(summary.run_id),
                None => BaselineKind::Preset(level),
            };
            let speed_note = if let Some((base_kind, dur, _)) = baseline {
                let same_run = match (base_kind, current_kind) {
                    (BaselineKind::Preset(a), BaselineKind::Preset(b)) => a == b,
                    (BaselineKind::Custom(a), BaselineKind::Custom(b)) => a == b,
                    _ => false,
                };
                let dt = ms - dur;
                if same_run {
                    "Pinned! Now select another preset (1-5) or run `set V A Cd Pa` to race."
                } else if dt.abs() <= 1.0 {
                    "Photo finish! Both distinct chambers arrived together."
                } else if dt < 0.0 {
                    "Current chamber finished faster than your pin."
                } else {
                    "Pinned chamber finished faster than current."
                }
            } else {
                "Tap p to pin a reference chamber, then pick another preset or set V A Cd Pa."
            };
            writeln!(out, "Explorer      {speed_note}")?;
        }
        if world.ambient_pressure_pa == 0.0 {
            writeln!(
                out,
                "World note    Vacuum exterior: no airborne sound (bench numbers below: Earth ISA ref; run `fart profile eval moon-vacuum`)."
            )?;
        } else if world.id != "earth-sea-level" {
            let crit = (2.0 / (world.gamma + 1.0)).powf(world.gamma / (world.gamma - 1.0));
            let pr = world.ambient_pressure_pa / (world.ambient_pressure_pa + overpressure_pa);
            let regime = if pr <= crit { "CHOKED" } else { "subsonic" };
            writeln!(
                out,
                "World note    {} ({:.0} Pa, {:.0} K, c={:.0} m/s -> {}; bench numbers below: Earth ISA ref)",
                world.display_name,
                world.ambient_pressure_pa,
                world.ambient_temperature_k,
                world.sound_speed_m_s(),
                regime
            )?;
        }
        if !reader {
            writeln!(
                out,
                "{accent}{}  {}{reset}",
                (1..=5)
                    .map(|n| if custom.is_none() && n == level {
                        format!("[{n}]")
                    } else {
                        format!(" {n} ")
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                render_sparkline(spark_ref, unicode)
            )?;
        }
        let (vol_disp, area_disp, _cd_disp, press_disp) = format_bench_inputs_for_display(
            volume_ml,
            area_mm2,
            cd,
            overpressure_pa,
            display_units,
        )
        .map_err(io::Error::other)?;
        writeln!(
            out,
            "Discharge     {ms:9.3} ms    Spring scale  {hz:7.2} Hz"
        )?;
        writeln!(
            out,
            "Overpressure  {press_disp:<17} Volume {vol_disp:<11} Opening {area_disp}"
        )?;
        if let Some((kind, duration, frequency)) = baseline {
            let label = match kind {
                BaselineKind::Preset(id) => format!("vs run 0{id}"),
                BaselineKind::Custom(id) => format!("vs custom #{id}"),
            };
            writeln!(
                out,
                "{label:<13} {:+9.3} ms                  {:+7.2} Hz",
                ms - duration,
                hz - frequency
            )?;
        }
        writeln!(out, "Model only    {digest_prefix}    {replay_cmd}")?;
        if details || depth == ViewDepth::Research {
            if let Some(ref summary) = custom {
                writeln!(
                    out,
                    "Custom bench #{}: V={:.2} mL, A={:.3} mm2, Cd={:.3}, gauge={:.1} Pa\n  t99={:.3} ms, elapsed={:.3} ms, lower_damped={:.2} Hz, 4x_TP={:.1} dBFS\n  Record SHA-256: {}",
                    summary.run_id,
                    summary.volume_ml,
                    summary.area_mm2,
                    summary.cd,
                    summary.overpressure_pa,
                    summary.t99_s * 1000.0,
                    summary.elapsed_s * 1000.0,
                    summary.lower_damped_hz,
                    summary.intersample_true_peak_dbfs,
                    summary.record_sha256
                )?;
            } else {
                writeln!(out, "{}", record.to_text())?;
            }
        }
        if let Some(ui) = universe_idx
            && let Some(line) = universe_overlay_line(ui, volume_ml, area_mm2, cd, overpressure_pa)
        {
            writeln!(out, "Universe      {line}")?;
        }
        if let Some(ni) = nozzle_idx
            && let Some(line) = nozzle_overlay_line(ni)
        {
            writeln!(out, "De Laval      {line}")?;
        }
        if let Some(ref line) = live_nozzle_line {
            writeln!(out, "Live nozzle   {line}")?;
        }
        if let Some(ei) = escape_idx
            && let Some(line) = escape_overlay_line(ei)
        {
            writeln!(out, "Escape Earth  {line}")?;
        }
        if let Some(ki) = whatif_idx
            && let Some(line) = whatif_overlay_line(ki)
        {
            writeln!(out, "What-If       {line}")?;
        }
        if let Some(gi) = gas_idx
            && let Some(line) = gas_overlay_line(gi)
        {
            writeln!(out, "Gas voice     {line}")?;
        }
        if show_workspace_help {
            writeln!(out, "Workspaces & CLI equivalents (fart catalog):")?;
            for ws in WorkspaceId::ALL {
                let sample = catalog_entries()
                    .iter()
                    .filter(|e| e.workspace == ws)
                    .take(3)
                    .map(|e| e.command)
                    .collect::<Vec<_>>()
                    .join(", ");
                writeln!(
                    out,
                    "  - {}: {} [{}]  |  fart catalog --workspace {}",
                    ws.title(),
                    sample,
                    ws.as_str(),
                    ws.as_str()
                )?;
            }
            writeln!(
                out,
                "  Presets: preset player|student|biologist|propulsion|educator|researcher|accessible"
            )?;
            writeln!(
                out,
                "  Wave 14-18 overlays: e escape | k whatif | g gas | nozzle <id> <chamber_pa>"
            )?;
        }
        writeln!(
            out,
            "1-5 select   set V A Cd Pa   d depth   m units   preset <id>   w world   u univ   n nozzle   nozzle <id> <pa>   e esc   k whatif   g gas   p pin   c clear   i inspect   ? help   q quit"
        )?;
        write!(out, "{notice}> ")?;
        out.flush()?;
        let mut line = Vec::new();
        let n = input.by_ref().take(65).read_until(b'\n', &mut line)?;
        if n == 0 {
            return Ok(());
        }
        if n > 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "command exceeds 64 bytes",
            ));
        }
        notice = "";
        let cmd = std::str::from_utf8(line.trim_ascii())
            .unwrap_or("")
            .to_ascii_lowercase();
        let parts: Vec<&str> = cmd.split_whitespace().collect();
        match parts.as_slice() {
            ["q"] | ["quit"] | ["exit"] => return Ok(()),
            ["1"] | ["2"] | ["3"] | ["4"] | ["5"] => {
                level = parts[0].as_bytes()[0] - b'0';
                custom = None;
            }
            ["set", v, a, c, p] => {
                if let (Ok(vf), Ok(af), Ok(cf), Ok(pf)) = (
                    v.parse::<f64>(),
                    a.parse::<f64>(),
                    c.parse::<f64>(),
                    p.parse::<f64>(),
                ) {
                    let next_id = custom_run_id + 1;
                    let req = fart_services::bench::BenchRequest {
                        run_id: next_id,
                        volume_ml: vf,
                        area_mm2: af,
                        cd: cf,
                        overpressure_pa: pf,
                    };
                    match fart_services::bench::summarize_cancellable(&req, None) {
                        Ok(summary) => {
                            custom_run_id = next_id;
                            custom = Some(summary);
                            notice = "Solved live custom bench point. ";
                        }
                        Err(_) => {
                            notice = "Out of bounds (50..200 mL, 0.5..2 mm2, Cd 0.6..0.9, 350..4200 Pa). ";
                        }
                    }
                } else {
                    notice = "Usage: set V_ML A_MM2 CD PA. ";
                }
            }
            ["d"] | ["depth"] => {
                show_workspace_help = false;
                depth = match depth {
                    ViewDepth::Explorer => ViewDepth::Lab,
                    ViewDepth::Lab => ViewDepth::Research,
                    ViewDepth::Research => ViewDepth::Explorer,
                };
                notice = match depth {
                    ViewDepth::Explorer => "Depth: Explorer (plain comparison). ",
                    ViewDepth::Lab => "Depth: Lab (linked metrics). ",
                    ViewDepth::Research => "Depth: Research (full residuals & SHA). ",
                };
            }
            ["m"] | ["units"] => {
                show_workspace_help = false;
                display_units = match display_units {
                    DisplayUnits::Si => DisplayUnits::Imperial,
                    DisplayUnits::Imperial => DisplayUnits::Si,
                };
                notice = match display_units {
                    DisplayUnits::Si => "Display units: SI (exports and solver remain SI). ",
                    DisplayUnits::Imperial => {
                        "Display units: Imperial labels (exports and solver remain SI). "
                    }
                };
            }
            ["preset", name] => {
                show_workspace_help = false;
                if let Some(p) = find_user_preset(name) {
                    active_preset = Some(p.id);
                    if let Some(v) = ViewDepth::parse(p.depth) {
                        depth = v;
                    }
                    if p.units == "si" {
                        display_units = DisplayUnits::Si;
                    }
                    notice = "Applied preset (workspace/depth/units only; digest unchanged). ";
                } else {
                    notice = "Unknown preset; use player|student|biologist|propulsion|educator|researcher|accessible. ";
                }
            }
            ["w"] | ["world"] => {
                world_idx = (world_idx + 1) % worlds.len();
                notice = "Switched world reference profile. ";
            }
            ["u"] | ["universe"] => {
                universe_idx = match universe_idx {
                    None => Some(0),
                    Some(k) if k + 1 < universe_count => Some(k + 1),
                    Some(_) => None,
                };
                notice = if universe_idx.is_some() {
                    "Cycled multiverse constants overlay. "
                } else {
                    "Hid multiverse overlay. "
                };
            }
            ["n"] | ["nozzle"] => {
                nozzle_idx = match nozzle_idx {
                    None => Some(0),
                    Some(k) if k + 1 < nozzle_count => Some(k + 1),
                    Some(_) => None,
                };
                if nozzle_idx.is_none() {
                    live_nozzle_line = None;
                }
                notice = if nozzle_idx.is_some() {
                    "Cycled De Laval nozzle overlay. "
                } else {
                    "Hid De Laval nozzle overlay. "
                };
            }
            ["nozzle", id, pa_str] => match pa_str.parse::<f64>() {
                Ok(pa) => match nozzle_pressure_overlay_line(id, pa) {
                    Ok(line) => {
                        live_nozzle_line = Some(line);
                        notice = "Evaluated live nozzle P0 overlay. ";
                    }
                    Err(_) => {
                        notice = "Invalid nozzle id or P0 (100..1e9 Pa); try nozzle shock-inside-bell 6075000. ";
                    }
                },
                Err(_) => {
                    notice = "Usage: nozzle <scenario-id> <chamber_pa>. ";
                }
            },
            ["e"] | ["escape"] => {
                escape_idx = match escape_idx {
                    None => Some(0),
                    Some(k) if k + 1 < escape_count => Some(k + 1),
                    Some(_) => None,
                };
                notice = if escape_idx.is_some() {
                    "Cycled Escape-Earth overlay. "
                } else {
                    "Hid Escape-Earth overlay. "
                };
            }
            ["k"] | ["whatif"] => {
                whatif_idx = match whatif_idx {
                    None => Some(0),
                    Some(k) if k + 1 < whatif_count => Some(k + 1),
                    Some(_) => None,
                };
                notice = if whatif_idx.is_some() {
                    "Cycled What-If budget overlay. "
                } else {
                    "Hid What-If budget overlay. "
                };
            }
            ["g"] | ["gas"] => {
                gas_idx = match gas_idx {
                    None => Some(0),
                    Some(k) if k + 1 < gas_count => Some(k + 1),
                    Some(_) => None,
                };
                notice = if gas_idx.is_some() {
                    "Cycled 5-gas voice overlay. "
                } else {
                    "Hid 5-gas voice overlay. "
                };
            }
            ["p"] | ["pin"] => {
                let kind = match custom {
                    Some(ref summary) => BaselineKind::Custom(summary.run_id),
                    None => BaselineKind::Preset(level),
                };
                baseline = Some((kind, ms, hz));
                notice = "Pinned current run. ";
            }
            ["c"] | ["clear"] => {
                baseline = None;
                notice = "Cleared pinned run. ";
            }
            ["i"] | ["inspect"] => {
                details = !details;
                notice = if depth == ViewDepth::Research {
                    "Details stay visible in Research depth (press d to switch). "
                } else if details {
                    "Full details on. "
                } else {
                    "Full details off. "
                };
            }
            ["?"] | ["help"] => {
                show_workspace_help = !show_workspace_help;
                notice = "Commands: 1..5, set V A Cd Pa, d depth, m units, preset <id>, w world, u univ, n/nozzle, e/k/g overlays, p pin, c clear, i inspect, q quit. ";
            }
            _ => notice = "Choose a listed command. ",
        }
    }
}
