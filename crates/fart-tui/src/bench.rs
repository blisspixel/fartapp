//! Interactive comparison of retained quick runs and live off-grid bench settings.
//! No terminal mode changes.
use crate::render_sparkline;
use fart_services::quick::{AcousticPreset, QuickRunReport, QuickRunRequest, run_quick};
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
    let mut input = io::BufReader::new(input);
    let mut records: Vec<Option<QuickRunReport>> = (0..5).map(|_| None).collect();
    let mut level = 3u8;
    let mut custom: Option<fart_services::bench::BenchSummary> = None;
    let mut custom_run_id = 0u64;
    let mut baseline: Option<(BaselineKind, f64, f64)> = None;
    let mut details = false;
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
        let (ms, hz, overpressure_pa, area_mm2, digest_prefix, replay_cmd, spark_ref) =
            if let Some(ref summary) = custom {
                (
                    summary.elapsed_s * 1000.0,
                    summary.fundamental_flutter_hz,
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
                    record.morphology.overpressure_pa,
                    record.morphology.aperture_area_m2 * 1e6,
                    record.physics_audio_digest[..16].to_owned(),
                    format!("fart quick --preset {level}"),
                    record.flow_sparkline_samples.as_slice(),
                )
            };
        if let Some(ref summary) = custom {
            writeln!(
                out,
                "{accent}F.A.R.T. LAB   /   DISCHARGE BENCH{reset}     CUSTOM #{}",
                summary.run_id
            )?;
        } else {
            writeln!(
                out,
                "{accent}F.A.R.T. LAB   /   DISCHARGE BENCH{reset}     RUN 0{level}"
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
        writeln!(
            out,
            "Discharge     {ms:9.3} ms    Spring scale  {hz:7.2} Hz"
        )?;
        writeln!(
            out,
            "Overpressure  {overpressure_pa:9.0} Pa    Opening       {area_mm2:7.2} mm2"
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
        if details {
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
        writeln!(
            out,
            "1-5 select   set V A Cd Pa   p pin   c clear   i inspect   ? help   q quit"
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
                notice = if details {
                    "Full details on. "
                } else {
                    "Full details off. "
                };
            }
            ["?"] | ["help"] => {
                notice = "Commands: 1..5 select preset, set V A Cd Pa live bench, p pin, c clear, i toggle details, q quit. ";
            }
            _ => notice = "Choose a listed command. ",
        }
    }
}
