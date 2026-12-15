//! Wave 3: Moving-boundary compressible thermodynamics and compliant-outlet
//! bellows solver (`p dV` boundary work, closed first-law energy ledger,
//! rigid-limit recovery, and step-refinement verification).
//!
//! Governing first-law equations for a well-mixed calorically perfect ideal gas
//! in a deforming control volume `V(t)` with outward quasi-steady restriction
//! mass flow `q(p, T, A(dp)) >= 0`:
//! - Mass conservation: `dm/dt = -q`
//! - Equation of state: `p = m * R * T / V(t)`
//! - First law (`U = m * cv * T`): `dU/dt = Q_dot - p * dV/dt - cp * T * q`
//!   - Isothermal (`dT/dt = 0`): `Q_dot = p * dV/dt + R * T * q`
//!   - Adiabatic (`Q_dot = 0`): `dT/dt = -(p * dV/dt + R * T * q) / (m * cv)`
//!
//! No empirical biological calibration is claimed. See `docs/research/ANATOMY.md`.

use fart_domain::restriction::{
    AreaLaw, DischargeCoefficient, HeatCapacityRatio, Pressure, Request, Stagnation,
};
use fart_domain::{Closure, SpecificGasConstant, Temperature};

use crate::restriction::evaluate as evaluate_flow;

/// Prescribed chamber volume history `V(t)` for a moving-boundary bellows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VolumeTrajectory {
    /// Constant volume `V(t) = V0` (`dV/dt = 0`), recovering the rigid limit.
    Rigid,
    /// Constant-rate compression/expansion from `V0` to `final_volume_m3` over
    /// `squeeze_duration_s`, then held rigid at `final_volume_m3`.
    LinearSqueeze {
        /// Final chamber volume `Vf > 0` (m^3).
        final_volume_m3: f64,
        /// Duration over which volume changes linearly (s).
        squeeze_duration_s: f64,
    },
    /// C^1-smooth raised-cosine transition `V(t) = Vf + 0.5*(V0 - Vf)*(1 + cos(pi*t/Ts))`
    /// with zero boundary velocity at `t = 0` and `t = Ts`.
    SmoothCosineSqueeze {
        /// Final chamber volume `Vf > 0` (m^3).
        final_volume_m3: f64,
        /// Duration of the smooth transition (s).
        squeeze_duration_s: f64,
    },
}

impl VolumeTrajectory {
    /// Evaluate `(V(t), dV/dt)` in `(m^3, m^3/s)` at time `t >= 0` (right-hand
    /// derivative at corners; see `evaluate_limit` for left-hand corner limits).
    pub fn evaluate(self, v0_m3: f64, t_s: f64) -> (f64, f64) {
        self.evaluate_limit(v0_m3, t_s, false)
    }

    /// Evaluate `(V(t), dV/dt)` with explicit corner limit selection (`left_limit = true`
    /// selects the active-motion left-hand derivative at `t == squeeze_duration_s`).
    pub fn evaluate_limit(self, v0_m3: f64, t_s: f64, left_limit: bool) -> (f64, f64) {
        match self {
            Self::Rigid => (v0_m3, 0.0),
            Self::LinearSqueeze {
                final_volume_m3,
                squeeze_duration_s,
            } => {
                if t_s <= 0.0 {
                    (v0_m3, (final_volume_m3 - v0_m3) / squeeze_duration_s)
                } else if t_s > squeeze_duration_s || (!left_limit && t_s >= squeeze_duration_s) {
                    (final_volume_m3, 0.0)
                } else {
                    let frac = (t_s / squeeze_duration_s).clamp(0.0, 1.0);
                    let v = v0_m3 + frac * (final_volume_m3 - v0_m3);
                    let dv_dt = (final_volume_m3 - v0_m3) / squeeze_duration_s;
                    (v, dv_dt)
                }
            }
            Self::SmoothCosineSqueeze {
                final_volume_m3,
                squeeze_duration_s,
            } => {
                if t_s <= 0.0 {
                    (v0_m3, 0.0)
                } else if t_s >= squeeze_duration_s {
                    (final_volume_m3, 0.0)
                } else {
                    let theta = std::f64::consts::PI * t_s / squeeze_duration_s;
                    let half = 0.5 * (v0_m3 - final_volume_m3);
                    let v = final_volume_m3 + half * (1.0 + theta.cos());
                    let dv_dt = -half * (std::f64::consts::PI / squeeze_duration_s) * theta.sin();
                    (v, dv_dt)
                }
            }
        }
    }

    /// Final volume `Vf` reached once wall motion finishes (m^3).
    pub fn final_volume_m3(self, v0_m3: f64) -> f64 {
        match self {
            Self::Rigid => v0_m3,
            Self::LinearSqueeze {
                final_volume_m3, ..
            }
            | Self::SmoothCosineSqueeze {
                final_volume_m3, ..
            } => final_volume_m3,
        }
    }

    /// Wall motion duration (s), zero for rigid walls.
    pub fn motion_duration_s(self) -> f64 {
        match self {
            Self::Rigid => 0.0,
            Self::LinearSqueeze {
                squeeze_duration_s, ..
            }
            | Self::SmoothCosineSqueeze {
                squeeze_duration_s, ..
            } => squeeze_duration_s,
        }
    }

    /// Stable wire identifier.
    pub const fn kind_str(self) -> &'static str {
        match self {
            Self::Rigid => "rigid",
            Self::LinearSqueeze { .. } => "linear-squeeze",
            Self::SmoothCosineSqueeze { .. } => "smooth-cosine-squeeze",
        }
    }
}

/// Validated input configuration for a moving-boundary bellows simulation.
#[derive(Debug, Clone, PartialEq)]
pub struct BellowsConfig {
    /// Initial chamber volume `V0` (m^3).
    pub initial_volume_m3: f64,
    /// Initial chamber gauge overpressure `P0 - Pb` (Pa).
    pub initial_overpressure_pa: f64,
    /// Constant external back pressure `Pb` (Pa).
    pub ambient_pressure_pa: f64,
    /// Initial chamber gas temperature `T0` (K).
    pub initial_temperature_k: f64,
    /// Specific gas constant `R` (J/(kg*K)).
    pub gas_constant_j_per_kg_k: f64,
    /// Isochoric specific heat `cv` (J/(kg*K)).
    pub heat_cv_j_per_kg_k: f64,
    /// Thermodynamic closure (`RigidIsothermal` = isothermal moving boundary;
    /// `RigidAdiabatic` = adiabatic moving boundary).
    pub closure: Closure,
    /// Prescribed or pressure-compliant outlet area law.
    pub area_law: AreaLaw,
    /// Discharge coefficient `Cd` in `(0, 1]`.
    pub discharge_coefficient: DischargeCoefficient,
    /// Prescribed wall volume trajectory `V(t)`.
    pub trajectory: VolumeTrajectory,
    /// Maximum integration horizon (s).
    pub max_duration_s: f64,
    /// Number of RK4 integration steps (must be in `64..=100_000`).
    pub steps: usize,
}

impl BellowsConfig {
    /// Validate physical and numerical bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !(self.initial_volume_m3.is_finite()
            && self.initial_volume_m3 > 0.0
            && self.initial_overpressure_pa.is_finite()
            && self.initial_overpressure_pa >= 0.0
            && self.ambient_pressure_pa.is_finite()
            && self.ambient_pressure_pa > 0.0
            && self.initial_temperature_k.is_finite()
            && self.initial_temperature_k > 0.0
            && self.gas_constant_j_per_kg_k.is_finite()
            && self.gas_constant_j_per_kg_k > 0.0
            && self.heat_cv_j_per_kg_k.is_finite()
            && self.heat_cv_j_per_kg_k > 0.0
            && self.max_duration_s.is_finite()
            && self.max_duration_s > 0.0
            && self.max_duration_s <= 60.0)
        {
            return Err("invalid_bellows_physical_parameters".to_owned());
        }
        if !(64..=100_000).contains(&self.steps) {
            return Err("bellows_steps_must_be_in_64_to_100000".to_owned());
        }
        let vf = self.trajectory.final_volume_m3(self.initial_volume_m3);
        if !(vf.is_finite() && vf > 0.0 && vf <= self.initial_volume_m3 * 10.0) {
            return Err("invalid_bellows_final_volume".to_owned());
        }
        let dur = self.trajectory.motion_duration_s();
        if !matches!(self.trajectory, VolumeTrajectory::Rigid)
            && !(dur.is_finite() && dur > 0.0 && dur <= self.max_duration_s)
        {
            return Err("invalid_bellows_squeeze_duration".to_owned());
        }
        let gamma = 1.0 + self.gas_constant_j_per_kg_k / self.heat_cv_j_per_kg_k;
        HeatCapacityRatio::new(gamma).map_err(|e| e.reason().to_owned())?;
        Ok(())
    }
}

/// One retained trajectory sample from the moving-boundary solver.
#[derive(Debug, Clone, PartialEq)]
pub struct BellowsSample {
    /// Simulation time `t` (s).
    pub time_s: f64,
    /// Instantaneous chamber volume `V(t)` (m^3).
    pub volume_m3: f64,
    /// Retained gas mass `m(t)` (kg).
    pub mass_kg: f64,
    /// Chamber absolute pressure `p(t)` (Pa).
    pub pressure_pa: f64,
    /// Chamber temperature `T(t)` (K).
    pub temperature_k: f64,
    /// Instantaneous effective outlet area `A(dp)` (m^2).
    pub area_m2: f64,
    /// Instantaneous outward mass flow rate `q(t)` (kg/s).
    pub mass_flow_kg_per_s: f64,
    /// Instantaneous recoil thrust (N).
    pub thrust_n: f64,
}

/// Complete moving-boundary bellows simulation result with closed mass and
/// first-law energy ledgers (`p dV` boundary work explicit).
#[derive(Debug, Clone, PartialEq)]
pub struct BellowsResult {
    /// Model revision identifier.
    pub model_id: &'static str,
    /// Wall trajectory kind.
    pub trajectory_kind: &'static str,
    /// Selected thermal closure name.
    pub closure_name: &'static str,
    /// Initial retained mass `m0` (kg).
    pub initial_mass_kg: f64,
    /// Final retained mass `m_end` (kg).
    pub final_mass_kg: f64,
    /// Integrated emitted mass `m_out` (kg).
    pub emitted_mass_kg: f64,
    /// Emitted mass expressed as equivalent volume at `(Pb, T0)` (mL).
    pub emitted_ambient_equivalent_ml: f64,
    /// Exact isothermal equilibrium bellows identity `(V0*dp/Pb + (V0 - Vf))*1e6` (mL),
    /// matching `docs/research/ANATOMY.md` when isothermal and equalized.
    pub analytical_isothermal_identity_ml: f64,
    /// Integrated boundary work `W_bdry = integral p dV` (J); negative during compression.
    pub boundary_work_j: f64,
    /// Integrated enthalpy leaving the chamber `H_out = integral cp*T*q dt` (J).
    pub enthalpy_out_j: f64,
    /// Integrated heat supplied by thermostat `Q_in` (J; zero for adiabatic).
    pub heat_in_j: f64,
    /// Initial internal energy `U0 = m0*cv*T0` (J).
    pub initial_internal_energy_j: f64,
    /// Final internal energy `U_end = m_end*cv*T_end` (J).
    pub final_internal_energy_j: f64,
    /// First-law residual `(U_end - U0) - (Q_in - W_bdry - H_out)` (J).
    pub energy_residual_j: f64,
    /// Mass conservation residual `(m_end + m_out) - m0` (kg).
    pub mass_residual_kg: f64,
    /// Peak absolute chamber pressure reached during squeeze/discharge (Pa).
    pub peak_pressure_pa: f64,
    /// Peak chamber temperature reached (K).
    pub peak_temperature_k: f64,
    /// Peak outward mass flow rate (kg/s).
    pub peak_mass_flow_kg_per_s: f64,
    /// Total integrated recoil impulse (N*s).
    pub recoil_impulse_n_s: f64,
    /// Elapsed simulation time (s).
    pub elapsed_s: f64,
    /// Whether the chamber equalized to within `1e-6 * max(dp0, 1.0)` Pa after wall motion ended.
    pub equalized: bool,
    /// Downsampled trajectory history (at most 129 samples including endpoints).
    pub samples: Vec<BellowsSample>,
}

/// Timestep refinement verification report comparing `N` vs `2N` RK4 grids.
#[derive(Debug, Clone, PartialEq)]
pub struct BellowsRefinementReport {
    /// Coarse step count `N`.
    pub coarse_steps: usize,
    /// Fine step count `2N`.
    pub fine_steps: usize,
    /// Absolute difference in emitted mass between grids (kg).
    pub emitted_mass_diff_kg: f64,
    /// Absolute difference in `p dV` boundary work between grids (J).
    pub boundary_work_diff_j: f64,
    /// Absolute difference in elapsed equalization time between grids (s).
    pub elapsed_diff_s: f64,
    /// First-law energy residual on the fine grid (J).
    pub fine_energy_residual_j: f64,
    /// Complete fine-grid simulation result.
    pub fine_result: BellowsResult,
}

/// Simulate a moving-boundary compressible bellows with 4th-order Runge-Kutta
/// integration and closed mass/first-law energy accounting.
pub fn simulate_bellows(cfg: &BellowsConfig) -> Result<BellowsResult, String> {
    cfg.validate()?;
    let r_gas = cfg.gas_constant_j_per_kg_k;
    let cv = cfg.heat_cv_j_per_kg_k;
    let cp = cv + r_gas;
    let gamma = cp / cv;
    let pb = cfg.ambient_pressure_pa;
    let p0 = pb + cfg.initial_overpressure_pa;
    let t0 = cfg.initial_temperature_k;
    let v0 = cfg.initial_volume_m3;
    let m0 = p0 * v0 / (r_gas * t0);
    let u0 = m0 * cv * t0;

    let gas_const = SpecificGasConstant::new(r_gas).map_err(|e| e.reason().to_owned())?;
    let gamma_q = HeatCapacityRatio::new(gamma).map_err(|e| e.reason().to_owned())?;
    let back_p = Pressure::new(pb).map_err(|e| e.reason().to_owned())?;
    let isothermal = matches!(cfg.closure, Closure::RigidIsothermal);

    // Evaluate instantaneous derivatives (dm/dt, dT/dt, dW_bdry/dt, dH_out/dt, dQ_in/dt, dI/dt, dm_out/dt)
    // plus diagnostics (p, area, q, thrust).
    let eval_rhs = |t_s: f64,
                    m: f64,
                    temp: f64,
                    left_limit: bool|
     -> Result<([f64; 7], f64, f64, f64, f64), String> {
        let (vol, dv_dt) = cfg.trajectory.evaluate_limit(v0, t_s, left_limit);
        if !(m.is_finite() && m > 0.0 && temp.is_finite() && temp > 0.0 && vol > 0.0) {
            return Err("bellows_state_non_positive".to_owned());
        }
        let p = m * r_gas * temp / vol;
        let (q, area, thrust) = if p > pb {
            let stag = Stagnation::new(
                Pressure::new(p).map_err(|e| e.reason().to_owned())?,
                Temperature::new(temp).map_err(|e| e.reason().to_owned())?,
                gas_const,
                gamma_q,
            )
            .map_err(|e| e.reason().to_owned())?;
            let inp = Request::new(stag, back_p, cfg.area_law, cfg.discharge_coefficient);
            let flow = evaluate_flow(&inp).map_err(|e| e.reason().to_owned())?;
            (
                flow.mass_flow_kg_per_s,
                flow.effective_area_m2,
                flow.thrust_n,
            )
        } else {
            (0.0, cfg.area_law.prescribed_area().get(), 0.0)
        };
        let dm_dt = -q;
        let dw_dt = p * dv_dt;
        let dh_dt = cp * temp * q;
        let (dt_dt, dq_dt) = if isothermal {
            (0.0, dw_dt + r_gas * temp * q)
        } else {
            (-(dw_dt + r_gas * temp * q) / (m * cv), 0.0)
        };
        Ok((
            [dm_dt, dt_dt, dw_dt, dh_dt, dq_dt, thrust, q],
            p,
            area,
            q,
            thrust,
        ))
    };

    let dt = cfg.max_duration_s / cfg.steps as f64;
    let motion_end = cfg.trajectory.motion_duration_s();
    let eq_tol = 1e-6 * cfg.initial_overpressure_pa.max(1.0);
    let sample_stride = (cfg.steps / 128).max(1);

    let mut t = 0.0_f64;
    let mut y = [m0, t0, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64];
    let (_, p_init, a_init, q_init, f_init) = eval_rhs(0.0, m0, t0, false)?;
    let mut peak_p = p_init;
    let mut peak_t = t0;
    let mut peak_q = q_init;
    let mut equalized = false;
    let mut samples = Vec::with_capacity(130);
    samples.push(BellowsSample {
        time_s: 0.0,
        volume_m3: v0,
        mass_kg: m0,
        pressure_pa: p_init,
        temperature_k: t0,
        area_m2: a_init,
        mass_flow_kg_per_s: q_init,
        thrust_n: f_init,
    });

    for step in 1..=cfg.steps {
        // Clamp step endpoint to motion_end if crossing it so C^0 LinearSqueeze
        // corner never spans an RK4 stage!
        let mut sub_dt = dt;
        let crossing_corner =
            motion_end > 0.0 && t < motion_end && (t + sub_dt) > motion_end + 1e-15;
        let sub_intervals = if crossing_corner {
            [(t, motion_end - t), (motion_end, t + sub_dt - motion_end)]
        } else {
            [(t, sub_dt), (t + sub_dt, 0.0)]
        };

        for (t_start, h) in sub_intervals {
            if h <= 0.0 {
                continue;
            }
            sub_dt = h;
            let pre_corner = motion_end > 0.0 && t_start < motion_end - 1e-15;
            let (vol_pre, _) = cfg.trajectory.evaluate(v0, t_start);
            let p_pre = y[0] * r_gas * y[1] / vol_pre;
            let (k1, _, _, _, _) = eval_rhs(t_start, y[0], y[1], false)?;
            let (k2, _, _, _, _) = eval_rhs(
                t_start + 0.5 * sub_dt,
                y[0] + 0.5 * sub_dt * k1[0],
                y[1] + 0.5 * sub_dt * k1[1],
                pre_corner,
            )?;
            let (k3, _, _, _, _) = eval_rhs(
                t_start + 0.5 * sub_dt,
                y[0] + 0.5 * sub_dt * k2[0],
                y[1] + 0.5 * sub_dt * k2[1],
                pre_corner,
            )?;
            let (k4, _, _, _, _) = eval_rhs(
                t_start + sub_dt,
                y[0] + sub_dt * k3[0],
                y[1] + sub_dt * k3[1],
                pre_corner,
            )?;
            let mut dy = [0.0_f64; 7];
            for i in 0..7 {
                dy[i] = (sub_dt / 6.0) * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
            }
            // Event-clamp post-motion discharge overshoot across the one-way equilibrium
            // manifold p = pb (never clamps genuine sub-ambient expansion when wall moves).
            let mut frac = 1.0_f64;
            if !pre_corner && p_pre > pb {
                let p_post = (y[0] + dy[0]) * r_gas * (y[1] + dy[1]) / vol_pre;
                if p_post < pb {
                    let target_mt = pb * vol_pre / r_gas;
                    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
                    for _ in 0..48 {
                        let mid = 0.5 * (lo + hi);
                        if (y[0] + mid * dy[0]) * (y[1] + mid * dy[1]) > target_mt {
                            lo = mid;
                        } else {
                            hi = mid;
                        }
                    }
                    frac = 0.5 * (lo + hi);
                }
            }
            for i in 0..7 {
                y[i] += frac * dy[i];
            }
            if !y.iter().all(|v| v.is_finite()) || y[0] <= 0.0 || y[1] <= 0.0 {
                return Err("bellows_integrator_non_finite".to_owned());
            }
            t = t_start + frac * sub_dt;
        }

        let (vol, _) = cfg.trajectory.evaluate(v0, t);
        let (_, p, area, q, thrust) = eval_rhs(t, y[0], y[1], false)?;
        peak_p = peak_p.max(p);
        peak_t = peak_t.max(y[1]);
        peak_q = peak_q.max(q);

        let done_now = t >= motion_end && (p - pb).abs() <= eq_tol;
        if step % sample_stride == 0 || done_now || step == cfg.steps {
            samples.push(BellowsSample {
                time_s: t,
                volume_m3: vol,
                mass_kg: y[0],
                pressure_pa: p,
                temperature_k: y[1],
                area_m2: area,
                mass_flow_kg_per_s: q,
                thrust_n: thrust,
            });
        }
        if done_now {
            equalized = true;
            break;
        }
    }

    let m_end = y[0];
    let t_end = y[1];
    let w_bdry = y[2];
    let h_out = y[3];
    let q_in = y[4];
    let impulse = y[5];
    let m_out = y[6];
    let u_end = m_end * cv * t_end;
    let energy_residual = (u_end - u0) - (q_in - w_bdry - h_out);
    let mass_residual = (m_end + m_out) - m0;
    let rho_amb = pb / (r_gas * t0);
    let emitted_ambient_ml = (m_out / rho_amb) * 1e6;
    let vf = cfg.trajectory.final_volume_m3(v0);
    let analytical_identity_ml =
        ((v0 * cfg.initial_overpressure_pa / pb + (v0 - vf)) * 1e6).max(0.0);

    Ok(BellowsResult {
        model_id: "continuum.moving-boundary-bellows/v1",
        trajectory_kind: cfg.trajectory.kind_str(),
        closure_name: if isothermal {
            "moving-isothermal"
        } else {
            "moving-adiabatic"
        },
        initial_mass_kg: m0,
        final_mass_kg: m_end,
        emitted_mass_kg: m_out,
        emitted_ambient_equivalent_ml: emitted_ambient_ml,
        analytical_isothermal_identity_ml: analytical_identity_ml,
        boundary_work_j: w_bdry,
        enthalpy_out_j: h_out,
        heat_in_j: q_in,
        initial_internal_energy_j: u0,
        final_internal_energy_j: u_end,
        energy_residual_j: energy_residual,
        mass_residual_kg: mass_residual,
        peak_pressure_pa: peak_p,
        peak_temperature_k: peak_t,
        peak_mass_flow_kg_per_s: peak_q,
        recoil_impulse_n_s: impulse,
        elapsed_s: t,
        equalized,
        samples,
    })
}

/// Run a coarse (`steps`) and refined (`2 * steps`) moving-boundary simulation
/// to quantify discretization error on emitted mass, `p dV` work, and clock.
pub fn verify_bellows_refinement(cfg: &BellowsConfig) -> Result<BellowsRefinementReport, String> {
    let coarse = simulate_bellows(cfg)?;
    let mut fine_cfg = cfg.clone();
    fine_cfg.steps = (cfg.steps.saturating_mul(2)).min(100_000);
    if fine_cfg.steps == cfg.steps {
        return Err("steps too large to double within 100000 limit".to_owned());
    }
    let fine = simulate_bellows(&fine_cfg)?;
    Ok(BellowsRefinementReport {
        coarse_steps: cfg.steps,
        fine_steps: fine_cfg.steps,
        emitted_mass_diff_kg: (fine.emitted_mass_kg - coarse.emitted_mass_kg).abs(),
        boundary_work_diff_j: (fine.boundary_work_j - coarse.boundary_work_j).abs(),
        elapsed_diff_s: (fine.elapsed_s - coarse.elapsed_s).abs(),
        fine_energy_residual_j: fine.energy_residual_j,
        fine_result: fine,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::blowdown::simulate_accurate;
    use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig};
    use fart_domain::restriction::{Area, AreaCompliance};
    use fart_domain::{Component, IsochoricHeatCapacity, Mass, ReservoirState, Volume};

    fn default_air_bellows(closure: Closure, trajectory: VolumeTrajectory) -> BellowsConfig {
        BellowsConfig {
            initial_volume_m3: 2.0e-4,
            initial_overpressure_pa: 930.0,
            ambient_pressure_pa: 101_325.0,
            initial_temperature_k: 293.15,
            gas_constant_j_per_kg_k: 287.05,
            heat_cv_j_per_kg_k: 717.625,
            closure,
            area_law: AreaLaw::prescribed(Area::new(1.0e-6).unwrap()),
            discharge_coefficient: DischargeCoefficient::new(0.8).unwrap(),
            trajectory,
            max_duration_s: 0.5,
            steps: 2000,
        }
    }

    #[test]
    fn rigid_limit_matches_exact_blowdown_and_closes_ledgers() {
        let cfg = default_air_bellows(Closure::RigidIsothermal, VolumeTrajectory::Rigid);
        let res = simulate_bellows(&cfg).expect("rigid bellows");
        assert!(res.equalized);
        assert!(res.boundary_work_j.abs() == 0.0);
        assert!(res.mass_residual_kg.abs() < 1e-18);
        assert!(res.energy_residual_j.abs() < 1e-12);
        // Compare against independent exact rigid blowdown oracle.
        let p0 = cfg.ambient_pressure_pa + cfg.initial_overpressure_pa;
        let m0 =
            p0 * cfg.initial_volume_m3 / (cfg.gas_constant_j_per_kg_k * cfg.initial_temperature_k);
        let comp = Component::new(
            "air",
            Mass::new(m0).unwrap(),
            SpecificGasConstant::new(cfg.gas_constant_j_per_kg_k).unwrap(),
            IsochoricHeatCapacity::new(cfg.heat_cv_j_per_kg_k).unwrap(),
        )
        .unwrap();
        let state = ReservoirState::new(
            vec![comp],
            Volume::new(cfg.initial_volume_m3).unwrap(),
            Temperature::new(cfg.initial_temperature_k).unwrap(),
        )
        .unwrap();
        let bd_cfg = BlowdownConfig::new(
            state,
            Closure::RigidIsothermal,
            Pressure::new(cfg.ambient_pressure_pa).unwrap(),
            cfg.area_law,
            cfg.discharge_coefficient,
            5e-4,
            2048,
            0.0,
        )
        .unwrap();
        let (bd, _) =
            simulate_accurate(&bd_cfg, AccuracyOptions::new(1e-9, 0.0, 40_000).unwrap()).unwrap();
        let rel_m = (res.emitted_mass_kg - bd.mass_out_kg).abs() / bd.mass_out_kg;
        assert!(rel_m < 1e-5, "rigid mass mismatch: {rel_m}");
        assert!(
            (res.emitted_ambient_equivalent_ml - res.analytical_isothermal_identity_ml).abs()
                < 1e-4
        );
    }

    #[test]
    fn isothermal_and_adiabatic_squeeze_satisfy_anatomy_identity_and_first_law() {
        // 200 mL chamber squeezed to 100 mL over 80 ms: matches V_out = V0*dp/pb + (V0 - Vf) = 101.8356 mL!
        let mut iso_cfg = default_air_bellows(
            Closure::RigidIsothermal,
            VolumeTrajectory::SmoothCosineSqueeze {
                final_volume_m3: 1.0e-4,
                squeeze_duration_s: 0.08,
            },
        );
        iso_cfg.max_duration_s = 2.0;
        iso_cfg.steps = 4000;
        let iso_ref = verify_bellows_refinement(&iso_cfg).expect("iso refinement");
        let iso = &iso_ref.fine_result;
        assert!(iso.equalized);
        assert!(
            iso.boundary_work_j < 0.0,
            "compression does work ON gas (p dV < 0)"
        );
        assert!(iso.energy_residual_j.abs() < 1e-10);
        assert!(
            (iso.emitted_ambient_equivalent_ml - iso.analytical_isothermal_identity_ml).abs()
                < 0.01,
            "emitted={} vs analytical={}",
            iso.emitted_ambient_equivalent_ml,
            iso.analytical_isothermal_identity_ml
        );
        assert!(iso_ref.boundary_work_diff_j < 1e-4);

        // Adiabatic squeeze with compliant outlet genuinely heats gas (T_peak > T0)
        // and closes the adiabatic first-law energy ledger (Q_in = 0).
        let mut adia_cfg = default_air_bellows(
            Closure::RigidAdiabatic,
            VolumeTrajectory::LinearSqueeze {
                final_volume_m3: 1.2e-4,
                squeeze_duration_s: 0.05,
            },
        );
        adia_cfg.area_law = AreaLaw::linear_compliance(
            Area::new(1.0e-6).unwrap(),
            AreaCompliance::new(5.0e-11).unwrap(),
            Area::new(4.0e-6).unwrap(),
        )
        .unwrap();
        let adia = simulate_bellows(&adia_cfg).expect("adiabatic squeeze");
        assert_eq!(adia.heat_in_j, 0.0);
        assert!(adia.peak_temperature_k > adia_cfg.initial_temperature_k);
        assert!(adia.boundary_work_j < 0.0);
        assert!(
            adia.energy_residual_j.abs() < 1e-4,
            "adiabatic energy residual too large: {}",
            adia.energy_residual_j
        );
    }
}
