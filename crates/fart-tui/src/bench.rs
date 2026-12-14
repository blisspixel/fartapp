//! Interactive comparison of retained quick runs. No terminal mode changes.
use crate::render_sparkline;
use fart_services::quick::{AcousticPreset, QuickRunReport, QuickRunRequest, run_quick};
use std::io::{self, BufRead, Read, Write};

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
    let mut baseline = None;
    let mut details = false;
    let mut notice = "";
    let (accent, reset) = if color && !reader {
        ("\x1b[38;2;88;214;208m", "\x1b[0m")
    } else {
        ("", "")
    };
    loop {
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
        writeln!(
            out,
            "{accent}F.A.R.T. LAB   /   DISCHARGE BENCH{reset}     RUN 0{level}"
        )?;
        if !reader {
            writeln!(
                out,
                "{accent}{}  {}{reset}",
                (1..=5)
                    .map(|n| if n == level {
                        format!("[{n}]")
                    } else {
                        format!(" {n} ")
                    })
                    .collect::<Vec<_>>()
                    .join(" "),
                render_sparkline(&record.flow_sparkline_samples, unicode)
            )?;
        }
        let ms = 1000.0 * record.accurate_elapsed_s;
        let hz = record.oscillator.fundamental_flutter_hz;
        writeln!(
            out,
            "Discharge     {ms:9.3} ms    Spring scale  {hz:7.2} Hz"
        )?;
        writeln!(
            out,
            "Overpressure  {:9.0} Pa    Opening       {:7.2} mm2",
            record.morphology.overpressure_pa,
            record.morphology.aperture_area_m2 * 1e6
        )?;
        if let Some((id, duration, frequency)) = baseline {
            writeln!(
                out,
                "vs run 0{id}     {:+9.3} ms                  {:+7.2} Hz",
                ms - duration,
                hz - frequency
            )?;
        }
        writeln!(
            out,
            "Model only    {}    fart quick --preset {level}",
            &record.physics_audio_digest[..16]
        )?;
        if details {
            writeln!(out, "{}", record.to_text())?;
        }
        writeln!(out, "1-5 select   p pin   c clear   i inspect   q quit")?;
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
        match line.trim_ascii() {
            b"q" => return Ok(()),
            [value @ b'1'..=b'5'] => level = value - b'0',
            b"p" => baseline = Some((level, ms, hz)),
            b"c" => baseline = None,
            b"i" => details = !details,
            _ => notice = "Choose a listed command. ",
        }
    }
}
