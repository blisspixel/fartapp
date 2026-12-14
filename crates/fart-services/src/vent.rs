//! Controlled isothermal discharge experiments. All rows use independent solves.
use fart_core::{
    acoustics::SourceMorphology, blowdown::simulate_accurate,
    diagnostics::compute_physical_milestones,
};
use fart_domain::blowdown::AccuracyOptions;
use serde_json::{Value, json};

/// One complete virtual bench run in SI units.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// Chamber volume.
    pub volume_m3: f64,
    /// Fixed geometric opening.
    pub area_m2: f64,
    /// Elapsed time until 99% of initial excess mass has left.
    pub t99_s: f64,
    /// Initial outward mass flux integrated over the aperture.
    pub flow_kg_s: f64,
    /// Mass available above equilibrium.
    pub excess_kg: f64,
    /// Signed closure residual.
    pub mass_residual_kg: f64,
    /// Solver estimate for total duration, distinct from interpolation error.
    pub elapsed_error_estimate_s: f64,
}

impl Reading {
    pub(crate) fn solve(volume_factor: f64, area_factor: f64) -> Result<Self, String> {
        let mut source = SourceMorphology::reference_pfft();
        source.reservoir_volume_m3 *= volume_factor;
        source.aperture_area_m2 *= area_factor;
        let config = source.to_blowdown_config()?;
        let opts = AccuracyOptions::new(1e-8, 0., 40000).map_err(|e| e.reason().to_owned())?;
        let (run, quality) = simulate_accurate(&config, opts).map_err(|e| e.to_string())?;
        if !quality.discharge_complete || !quality.tolerance_satisfied {
            return Err("incomplete vent run or unmet tolerance".into());
        }
        let times =
            compute_physical_milestones(&config, &run.samples).ok_or("missing release history")?;
        let t99_s = times.t_99_s.ok_or("missing crossing")?;
        let flow_kg_s = run
            .samples
            .first()
            .ok_or("missing initial flow")?
            .mass_flow_kg_per_s;
        Ok(Self {
            volume_m3: source.reservoir_volume_m3,
            area_m2: source.aperture_area_m2,
            flow_kg_s,
            t99_s,
            excess_kg: times.releasable_excess_mass_kg,
            mass_residual_kg: run.ledgers.mass_residual_kg,
            elapsed_error_estimate_s: quality.estimated_time_error_s,
        })
    }

    fn row(self, name: &str) -> Value {
        json!({"intervention":name,"volume_m3":self.volume_m3,"area_m2":self.area_m2,
            "t99_s":self.t99_s,"initial_flow_kg_s":self.flow_kg_s,"excess_kg":self.excess_kg,
            "mass_residual_kg":self.mass_residual_kg,"total_time_error_estimate_s":self.elapsed_error_estimate_s})
    }
}

/// Solve reference, volume-only and aperture-only interventions in that order.
pub fn experiment(ratio: f64) -> Result<[Reading; 3], String> {
    if !(0.5..=2.).contains(&ratio) {
        return Err("time ratio must be between 0.5 and 2".into());
    }
    Ok([
        Reading::solve(1., 1.)?,
        Reading::solve(ratio, 1.)?,
        Reading::solve(1., ratio.recip())?,
    ])
}

/// Present a controlled comparison. No audio or observer is inferred.
pub fn report(ratio: f64, machine: bool) -> Result<String, String> {
    let [base, tank, vent] = experiment(ratio)?;
    let source = SourceMorphology::reference_pfft();
    if machine {
        return Ok(format!(
            "{}\n",
            json!({
                "schema":"fart.vent/v1","requested_time_ratio":ratio,
                "conditions":{"closure":"rigid_isothermal","temperature_k":source.ambient_temperature_k,
                    "back_pressure_pa":source.ambient_pressure_pa,"overpressure_pa":source.overpressure_pa,
                    "discharge_coefficient":source.discharge_coefficient,"gas_constant_j_kg_k":287.05,"gamma":1.4},
                "clock_difference_s":tank.t99_s-vent.t99_s,
                "rows":[base.row("reference"),tank.row("volume"),vent.row("aperture")]
            })
        ));
    }
    let mut out = String::from(
        "CONTROLLED VENT   /   isothermal air   /   simulated\n\nChange        V (mL)   A (mm²)   t99 (ms)   Start (mg/s)   Excess (mg)\n",
    );
    for (label, row) in [("Reference", base), ("Volume", tank), ("Opening", vent)] {
        out.push_str(&format!(
            "{label:<12} {:7.2}   {:7.4}   {:8.4}   {:12.4}   {:11.5}\n",
            row.volume_m3 * 1e6,
            row.area_m2 * 1e6,
            row.t99_s * 1e3,
            row.flow_kg_s * 1e6,
            row.excess_kg * 1e6
        ));
    }
    out.push_str("\nt99 tracks 99% of excess mass released. Initial flow is mass per second.\n");
    out.push_str(if ratio == 1. {
        "Unity is the control. All settings are identical.\n"
    } else {
        "Same clock, different causes. Compare initial flow or excess mass.\n"
    });
    out.push_str("Timing alone identifies V/(Cd A) at fixed gas, temperature and pressures.\n");
    Ok(out)
}
