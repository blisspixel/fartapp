//! Pure Rust coupled rigid-reservoir + converging-restriction blowdown
//! integrators (both legacy left-endpoint and opt-in regularized 7/15
//! Gauss-Kronrod quadrature with fixed-time inversion).

use fart_domain::blowdown::{AccuracyOptions, BlowdownConfig, BlowdownError, StopReason};
use fart_domain::restriction::{
    AreaLaw, FlowError, HeatCapacityRatio, Pressure, Request, Stagnation,
};
use fart_domain::{
    Closure, Component, Mass, ModelError, ReservoirState, Temperature, WithdrawalFraction,
};

use crate::numeric::{product_over, product_ratio};
use crate::restriction::{FlowResult, Regime, evaluate};
use crate::{StateSummary, summarize, withdraw_fraction};

// QUADPACK DQK15 Gauss-Kronrod 7/15 nodes and weights.
const GK_NODES: [f64; 8] = [
    0.991_455_371_120_812_6,
    0.949_107_912_342_758_5,
    0.864_864_423_359_769_1,
    0.741_531_185_599_394_4,
    0.586_087_235_467_691_1,
    0.405_845_151_377_397_2,
    0.207_784_955_007_898_5,
    0.0,
];

const GK_KRONROD_WEIGHTS: [f64; 8] = [
    0.022_935_322_010_529_224,
    0.063_092_092_629_978_56,
    0.104_790_010_322_250_18,
    0.140_653_259_715_525_92,
    0.169_004_726_639_267_9,
    0.190_350_578_064_785_4,
    0.204_432_940_075_298_9,
    0.209_482_141_084_727_82,
];

const GK_GAUSS_WEIGHTS: [f64; 4] = [
    0.129_484_966_168_869_7,
    0.279_705_391_489_276_64,
    0.381_830_050_505_118_9,
    0.417_959_183_673_469_4,
];

/// Retained coupled-blowdown history sample at one time instant.
#[derive(Clone, Debug, PartialEq)]
pub struct BlowdownSample {
    /// Elapsed time in seconds.
    pub time_s: f64,
    /// Total retained reservoir mass in kilograms.
    pub mass_kg: f64,
    /// Reservoir stagnation pressure in pascals.
    pub pressure_pa: f64,
    /// Reservoir stagnation temperature in kelvin.
    pub temperature_k: f64,
    /// Instantaneous mass flow in kg/s.
    pub mass_flow_kg_per_s: f64,
    /// Source stagnation enthalpy flow rate in watts.
    pub enthalpy_flow_w: f64,
    /// Exit speed in m/s.
    pub exit_speed_m_per_s: f64,
    /// Exit static pressure in pascals.
    pub exit_pressure_pa: f64,
    /// Exit static temperature in kelvin.
    pub exit_temperature_k: f64,
    /// Effective restriction area in m^2.
    pub effective_area_m2: f64,
    /// Thrust force in newtons.
    pub thrust_n: f64,
    /// Recoil force in newtons (`-thrust_n`).
    pub recoil_n: f64,
    /// Instantaneous flow regime.
    pub regime: Regime,
    /// Component masses retained in the reservoir in kg.
    pub component_masses_kg: Vec<f64>,
    /// Cumulative component mass transferred out in kg.
    pub component_mass_out_kg: Vec<f64>,
}

/// Mass, energy, and impulse double-entry ledger residuals.
#[derive(Clone, Debug, PartialEq)]
pub struct BlowdownLedgers {
    /// Total mass balance residual in kg.
    pub mass_residual_kg: f64,
    /// Total internal-energy balance residual in J.
    pub energy_residual_j: f64,
    /// Equal-and-opposite impulse balance residual in N s.
    pub impulse_residual_n_s: f64,
    /// Component-wise mass balance residuals in kg.
    pub component_mass_residuals_kg: Vec<f64>,
}

/// Active Earth dry-flow similarity signature beyond `L/D`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlowdownSignature {
    /// Circular-equivalent diameter `sqrt(4 A_rest / pi)` in metres.
    pub equivalent_diameter_m: f64,
    /// Integrated exit stroke length `integral u dt` in metres.
    pub stroke_length_m: f64,
    /// Formation number `L/D`, when `A_rest > 0`.
    pub formation_number: Option<f64>,
    /// Whether sonic choking occurred at any point in the run.
    pub choked_occurred: bool,
    /// Initial stagnation-to-ambient pressure ratio `P0 / Pb`.
    pub initial_pressure_ratio: Option<f64>,
    /// Analytical critical pressure ratio `(2/(gamma+1))^(gamma/(gamma-1))`.
    pub critical_pressure_ratio: f64,
    /// Maximum exit Mach number observed across the run.
    pub peak_exit_mach: f64,
    /// Constant mixture heat-capacity ratio `gamma`.
    pub heat_capacity_ratio: f64,
    /// Restriction discharge coefficient `Cd`.
    pub discharge_coefficient: f64,
    /// Compliance number `C * (P0 - Pb) / A_rest`, when `A_rest > 0`.
    pub compliance_number: Option<f64>,
    /// Maximum-to-rest area expansion ratio `A_max / A_rest`, when `A_rest > 0`.
    pub area_expansion_ratio: Option<f64>,
    /// Dimensionless duration `t * sqrt(R * T0) / D_eq`, when `A_rest > 0`.
    pub dimensionless_duration: Option<f64>,
}

/// Complete coupled-blowdown simulation result.
#[derive(Clone, Debug, PartialEq)]
pub struct BlowdownResult {
    /// Initial reservoir summary.
    pub initial: StateSummary,
    /// Final reservoir summary.
    pub final_summary: StateSummary,
    /// Final validated reservoir state.
    pub final_state: ReservoirState,
    /// Initial restriction evaluation.
    pub initial_restriction: FlowResult,
    /// Retained history samples (initial + each completed step).
    pub samples: Vec<BlowdownSample>,
    /// Total mass discharged in kg.
    pub mass_out_kg: f64,
    /// Component-wise discharged mass in kg.
    pub component_mass_out_kg: Vec<f64>,
    /// Total stagnation enthalpy discharged in J.
    pub enthalpy_out_j: f64,
    /// Total isothermal thermostat heat input in J (0 for adiabatic).
    pub heat_in_j: f64,
    /// Total forward thrust impulse in N s.
    pub impulse_n_s: f64,
    /// Total recoil impulse in N s (`-impulse_n_s`).
    pub recoil_impulse_n_s: f64,
    /// Total elapsed model time in seconds.
    pub elapsed_s: f64,
    /// Number of retained mass steps completed.
    pub steps: usize,
    /// Stop reason.
    pub stop: StopReason,
    /// Pressure equalization tolerance in pascals.
    pub equalization_pressure_tolerance_pa: f64,
    /// Double-entry conservation ledgers.
    pub ledgers: BlowdownLedgers,
    /// Active dry-flow similarity signature.
    pub signature: BlowdownSignature,
}

/// A posteriori quadrature accuracy and work evidence for `simulate_accurate`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccuracyEvidence {
    /// Estimated elapsed-time numerical error in seconds (includes fixed-time inversion residual).
    pub estimated_time_error_s: f64,
    /// Estimated impulse error in N s.
    pub estimated_impulse_error_n_s: f64,
    /// Estimated stroke length error in m.
    pub estimated_stroke_error_m: f64,
    /// Requested combined time tolerance `abs + rel * elapsed`.
    pub requested_time_tolerance_s: f64,
    /// Total integrand evaluations performed.
    pub evaluations: usize,
    /// Total accepted adaptive subintervals.
    pub accepted_intervals: usize,
    /// Total bisection refinements performed.
    pub refinements: usize,
    /// Whether all requested tolerances were met.
    pub tolerance_satisfied: bool,
    /// Whether complete equalization was reached (`StopReason::Equalized`).
    pub discharge_complete: bool,
}

#[derive(Clone, Copy, Default)]
struct Accumulator {
    sum: f64,
    comp: f64,
}

impl Accumulator {
    fn add(&mut self, value: f64) {
        let t = self.sum + value;
        if self.sum.abs() >= value.abs() {
            self.comp += (self.sum - t) + value;
        } else {
            self.comp += (value - t) + self.sum;
        }
        self.sum = t;
    }

    fn value(self) -> f64 {
        self.sum + self.comp
    }
}

pub(crate) fn pressure_tolerance(back_pa: f64) -> f64 {
    16.0 * f64::EPSILON * back_pa
}

fn evaluate_state(
    state: &ReservoirState,
    summary: &StateSummary,
    config: &BlowdownConfig,
) -> Result<FlowResult, BlowdownError> {
    let _ = state;
    let p0 = Pressure::new(summary.pressure_pa)?;
    let t0 = Temperature::new(summary.temperature_k)?;
    let r = fart_domain::SpecificGasConstant::new(summary.gas_constant)?;
    let gamma = HeatCapacityRatio::new(summary.gamma)?;
    let stag = Stagnation::new(p0, t0, r, gamma)?;
    let req = Request::new(
        stag,
        config.back_pressure(),
        config.area_law(),
        config.discharge_coefficient(),
    );
    Ok(evaluate(&req)?)
}

fn equalization_fraction(p0: f64, pb: f64, gamma: f64, closure: Closure) -> f64 {
    if p0 <= pb {
        return 0.0;
    }
    let mut log_ratio = if pb > p0 * 0.5 {
        (-(p0 - pb) / p0).ln_1p()
    } else {
        pb.ln() - p0.ln()
    };
    if closure == Closure::RigidAdiabatic {
        log_ratio /= gamma;
    }
    -log_ratio.exp_m1()
}

fn make_sample(
    time_s: f64,
    state: &ReservoirState,
    summary: &StateSummary,
    flow: &FlowResult,
    comp_out: &[Accumulator],
) -> Result<BlowdownSample, BlowdownError> {
    let enthalpy_flow = flow.mass_flow_kg_per_s * summary.heat_cp * summary.temperature_k;
    if !enthalpy_flow.is_finite() {
        return Err(BlowdownError::NoRepresentableStep);
    }
    Ok(BlowdownSample {
        time_s,
        mass_kg: summary.total_mass_kg,
        pressure_pa: summary.pressure_pa,
        temperature_k: summary.temperature_k,
        mass_flow_kg_per_s: flow.mass_flow_kg_per_s,
        enthalpy_flow_w: enthalpy_flow,
        exit_speed_m_per_s: flow.exit_speed_m_per_s,
        exit_pressure_pa: flow.exit_pressure_pa,
        exit_temperature_k: flow.exit_temperature_k,
        effective_area_m2: flow.effective_area_m2,
        thrust_n: flow.thrust_n,
        recoil_n: flow.recoil_n,
        regime: flow.regime,
        component_masses_kg: state.components().iter().map(|c| c.mass().get()).collect(),
        component_mass_out_kg: comp_out.iter().map(|a| a.value()).collect(),
    })
}

fn area_parts(law: AreaLaw) -> (f64, f64, f64) {
    (
        law.prescribed_area().get(),
        law.compliance().get(),
        law.maximum().get(),
    )
}

fn build_signature(
    config: &BlowdownConfig,
    initial: &StateSummary,
    initial_flow: &FlowResult,
    stroke: f64,
    elapsed: f64,
    choked: bool,
    mut peak_mach: f64,
) -> BlowdownSignature {
    let (rest_area, compliance, cap_area) = area_parts(config.area_law());
    if choked && peak_mach < 1.0 {
        peak_mach = 1.0;
    }
    let pb = config.back_pressure().get();
    let pr = initial.pressure_pa / pb;
    let initial_pressure_ratio = (pr.is_finite() && pr > 0.0).then_some(pr);
    let mut sig = BlowdownSignature {
        equivalent_diameter_m: 0.0,
        stroke_length_m: stroke,
        formation_number: None,
        choked_occurred: choked,
        initial_pressure_ratio,
        critical_pressure_ratio: initial_flow.critical_pressure_ratio,
        peak_exit_mach: peak_mach,
        heat_capacity_ratio: initial.gamma,
        discharge_coefficient: config.discharge_coefficient().get(),
        compliance_number: None,
        area_expansion_ratio: None,
        dimensionless_duration: None,
    };
    if rest_area > 0.0 {
        let d_eq = 2.0 / std::f64::consts::PI.sqrt() * rest_area.sqrt();
        sig.equivalent_diameter_m = d_eq;
        let f_num = stroke / d_eq;
        if f_num.is_finite() {
            sig.formation_number = Some(f_num);
        }
        let c_num = compliance * (initial.pressure_pa - pb) / rest_area;
        if c_num.is_finite() && c_num >= 0.0 {
            sig.compliance_number = Some(c_num);
        }
        let exp = cap_area / rest_area;
        if exp.is_finite() && exp >= 1.0 {
            sig.area_expansion_ratio = Some(exp);
        }
        let tau = product_ratio(
            &[
                elapsed,
                initial.gas_constant.sqrt(),
                initial.temperature_k.sqrt(),
            ],
            &[d_eq],
        );
        if tau.is_finite() && tau >= 0.0 {
            sig.dimensionless_duration = Some(tau);
        }
    }
    sig
}

fn bounded_withdrawal(
    state: &ReservoirState,
    mut fraction: f64,
    config: &BlowdownConfig,
) -> Result<crate::Transition, BlowdownError> {
    if fraction <= 0.0 {
        return Err(BlowdownError::Reservoir(
            ModelError::NoRepresentableProgress,
        ));
    }
    for _ in 0..16 {
        let w = WithdrawalFraction::new(fraction)?;
        let tr = withdraw_fraction(state, w, config.closure())?;
        if tr.final_state.pressure_pa >= config.back_pressure().get() {
            return Ok(tr);
        }
        fraction -= (fraction * 0.5).min(4.0 * f64::EPSILON);
    }
    Err(BlowdownError::Reservoir(
        ModelError::NoRepresentableProgress,
    ))
}

/// First-order left-endpoint coupled blowdown stepper matching the Go legacy
/// `coupledblowdown.Simulate` method.
pub fn simulate_legacy(config: &BlowdownConfig) -> Result<BlowdownResult, BlowdownError> {
    let initial = summarize(config.reservoir())?;
    if initial.pressure_pa < config.back_pressure().get() {
        return Err(BlowdownError::Restriction(FlowError::AdversePressure));
    }
    let initial_flow = evaluate_state(config.reservoir(), &initial, config)?;
    let mut state = config.reservoir().clone();
    let mut summary = initial;
    let mut flow = initial_flow.clone();
    let mut comp_out = vec![Accumulator::default(); state.components().len()];
    let mut samples = vec![make_sample(0.0, &state, &summary, &flow, &comp_out)?];

    let mut mass_out = Accumulator::default();
    let mut enthalpy_out = Accumulator::default();
    let mut heat_in = Accumulator::default();
    let mut impulse = Accumulator::default();
    let mut recoil = Accumulator::default();
    let mut stroke = Accumulator::default();
    let mut elapsed = 0.0;
    let mut steps = 0usize;
    let mut stop = StopReason::MaxSteps;
    let mut choked = flow.regime == Regime::Choked;
    let mut peak_mach = flow.throat_mach;
    let (rest_area, compliance, _) = area_parts(config.area_law());
    let asymptotic = rest_area == 0.0 && compliance > 0.0;

    while steps < config.max_steps() {
        if flow.mass_flow_kg_per_s == 0.0 {
            stop = StopReason::NoFlow;
            break;
        }
        let eq = equalization_fraction(
            summary.pressure_pa,
            config.back_pressure().get(),
            summary.gamma,
            config.closure(),
        );
        let mut fraction = config.max_withdrawal_fraction_per_step().min(eq);
        if asymptotic {
            fraction = fraction.min(eq * 0.5);
        }
        let mut time_limited = false;
        if config.max_time_s() > 0.0 {
            let remaining = config.max_time_s() - elapsed;
            if remaining <= 0.0 {
                stop = StopReason::MaxTime;
                break;
            }
            let limit = product_over(&[flow.mass_flow_kg_per_s, remaining], summary.total_mass_kg);
            if limit <= fraction {
                fraction = limit;
                time_limited = true;
            }
        }
        let tr = match bounded_withdrawal(&state, fraction, config) {
            Ok(tr) => tr,
            Err(BlowdownError::Reservoir(ModelError::NoRepresentableProgress)) => {
                stop = StopReason::NoProgress;
                if steps > 0
                    && summary.pressure_pa - config.back_pressure().get()
                        <= pressure_tolerance(config.back_pressure().get())
                {
                    stop = if asymptotic {
                        StopReason::PressureTolerance
                    } else {
                        StopReason::Equalized
                    };
                }
                break;
            }
            Err(err) => return Err(err),
        };
        let mut dt = tr.total_mass_out_kg / flow.mass_flow_kg_per_s;
        let mut next_elapsed = elapsed + dt;
        if config.max_time_s() > 0.0 && next_elapsed >= config.max_time_s() {
            time_limited = true;
        }
        if time_limited {
            dt = config.max_time_s() - elapsed;
            next_elapsed = config.max_time_s();
        }
        if !dt.is_finite() || !next_elapsed.is_finite() || dt <= 0.0 || next_elapsed <= elapsed {
            stop = StopReason::NoProgress;
            break;
        }
        mass_out.add(tr.total_mass_out_kg);
        enthalpy_out.add(tr.enthalpy_out_j);
        heat_in.add(tr.heat_in_j);
        let mom_imp = tr.total_mass_out_kg * flow.exit_speed_m_per_s;
        let press_imp =
            (flow.exit_pressure_pa - config.back_pressure().get()) * flow.effective_area_m2 * dt;
        let step_imp = mom_imp + press_imp;
        impulse.add(step_imp);
        recoil.add(-step_imp);
        stroke.add(flow.exit_speed_m_per_s * dt);
        for (i, comp) in tr.components.iter().enumerate() {
            comp_out[i].add(comp.mass_out_kg);
        }
        if !mass_out.value().is_finite()
            || !enthalpy_out.value().is_finite()
            || !heat_in.value().is_finite()
            || !impulse.value().is_finite()
            || !stroke.value().is_finite()
        {
            return Err(BlowdownError::NoRepresentableStep);
        }
        state = tr.after;
        summary = tr.final_state;
        elapsed = next_elapsed;
        steps += 1;
        flow = evaluate_state(&state, &summary, config)?;
        samples.push(make_sample(elapsed, &state, &summary, &flow, &comp_out)?);
        choked = choked || flow.regime == Regime::Choked;
        if flow.throat_mach > peak_mach {
            peak_mach = flow.throat_mach;
        }
        let gap = summary.pressure_pa - config.back_pressure().get();
        if gap <= pressure_tolerance(config.back_pressure().get()) {
            stop = if asymptotic {
                StopReason::PressureTolerance
            } else {
                StopReason::Equalized
            };
            break;
        }
        if time_limited {
            stop = StopReason::MaxTime;
            break;
        }
    }

    let comp_mass_out: Vec<f64> = comp_out.iter().map(|a| a.value()).collect();
    let comp_residuals: Vec<f64> = state
        .components()
        .iter()
        .enumerate()
        .map(|(i, c)| {
            signed_sum(&[
                c.mass().get(),
                comp_mass_out[i],
                -config.reservoir().components()[i].mass().get(),
            ])
        })
        .collect();
    let ledgers = BlowdownLedgers {
        mass_residual_kg: signed_sum(&[
            summary.total_mass_kg,
            mass_out.value(),
            -initial.total_mass_kg,
        ]),
        energy_residual_j: signed_sum(&[
            summary.internal_energy_j,
            enthalpy_out.value(),
            -heat_in.value(),
            -initial.internal_energy_j,
        ]),
        impulse_residual_n_s: signed_sum(&[recoil.value(), impulse.value()]),
        component_mass_residuals_kg: comp_residuals,
    };
    let signature = build_signature(
        config,
        &initial,
        &initial_flow,
        stroke.value(),
        elapsed,
        choked,
        peak_mach,
    );
    verify_ledgers_and_signature(
        &ledgers,
        &signature,
        config.area_law().prescribed_area().get(),
        BlowdownError::NoRepresentableStep,
    )?;
    Ok(BlowdownResult {
        initial,
        final_summary: summary,
        final_state: state,
        initial_restriction: initial_flow,
        samples,
        mass_out_kg: mass_out.value(),
        component_mass_out_kg: comp_mass_out,
        enthalpy_out_j: enthalpy_out.value(),
        heat_in_j: heat_in.value(),
        impulse_n_s: impulse.value(),
        recoil_impulse_n_s: recoil.value(),
        elapsed_s: elapsed,
        steps,
        stop,
        equalization_pressure_tolerance_pa: pressure_tolerance(config.back_pressure().get()),
        ledgers,
        signature,
    })
}

fn signed_sum(values: &[f64]) -> f64 {
    let mut scale = 0.0_f64;
    for &value in values {
        if !value.is_finite() {
            return f64::NAN;
        }
        scale = scale.max(value.abs());
    }
    if scale == 0.0 {
        return 0.0;
    }
    let mut sum = Accumulator::default();
    for &value in values {
        sum.add(value / scale);
    }
    sum.value() * scale
}

fn verify_ledgers_and_signature(
    ledgers: &BlowdownLedgers,
    signature: &BlowdownSignature,
    rest_area: f64,
    err: BlowdownError,
) -> Result<(), BlowdownError> {
    if !ledgers.mass_residual_kg.is_finite()
        || !ledgers.energy_residual_j.is_finite()
        || !ledgers.impulse_residual_n_s.is_finite()
        || !ledgers
            .component_mass_residuals_kg
            .iter()
            .all(|v| v.is_finite())
        || !signature.equivalent_diameter_m.is_finite()
        || !signature.stroke_length_m.is_finite()
        || (rest_area > 0.0 && signature.formation_number.is_none())
    {
        return Err(err);
    }
    Ok(())
}

struct AccuratePath<'a> {
    config: &'a BlowdownConfig,
    initial: StateSummary,
    n: f64,
    equal_mass_ratio: f64,
    excess_mass_ratio: f64,
    log_equal_mass_ratio: f64,
    critical_log: f64,
    sonic_factor: f64,
    back: f64,
    rest_area: f64,
    compliance: f64,
    cap: f64,
    discharge: f64,
    breaks: Vec<f64>,
}

impl<'a> AccuratePath<'a> {
    fn new(config: &'a BlowdownConfig, initial: StateSummary) -> Result<Self, BlowdownError> {
        let (rest_area, compliance, cap) = area_parts(config.area_law());
        let n = match config.closure() {
            Closure::RigidIsothermal => 1.0,
            Closure::RigidAdiabatic => initial.gamma,
        };
        let back = config.back_pressure().get();
        let p0 = initial.pressure_pa;
        let log_pr = if back > p0 * 0.5 {
            ((p0 - back) / back).ln_1p()
        } else {
            p0.ln() - back.ln()
        };
        let log_xe = -log_pr / n;
        let xe = log_xe.exp();
        let d = -log_xe.exp_m1();
        let g = initial.gamma;
        let critical_log = g / (g - 1.0) * ((g - 1.0) * 0.5).ln_1p();
        let sonic_factor = g.sqrt() * (-(0.5 + 1.0 / (g - 1.0)) * ((g - 1.0) * 0.5).ln_1p()).exp();
        if xe <= 0.0
            || !(d / xe).is_finite()
            || d < 128.0 * f64::EPSILON
            || sonic_factor <= 0.0
            || !sonic_factor.is_finite()
        {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        let mut path = Self {
            config,
            initial,
            n,
            equal_mass_ratio: xe,
            excess_mass_ratio: d,
            log_equal_mass_ratio: log_xe,
            critical_log,
            sonic_factor,
            back,
            rest_area,
            compliance,
            cap,
            discharge: config.discharge_coefficient().get(),
            breaks: Vec::new(),
        };
        path.add_break(critical_log);
        if compliance > 0.0 {
            for delta in [(cap - rest_area) / compliance, rest_area / compliance] {
                if delta > 0.0 && delta < p0 - back {
                    let lr = (delta / back).ln_1p();
                    let lr = if lr.is_finite() {
                        lr
                    } else {
                        (back + delta).ln() - back.ln()
                    };
                    path.add_break(lr);
                }
            }
        }
        path.breaks.sort_by(f64::total_cmp);
        Ok(path)
    }

    fn add_break(&mut self, log_pr: f64) {
        let excess = (log_pr / self.n).exp_m1();
        let z = product_ratio(&[self.equal_mass_ratio, excess], &[self.excess_mass_ratio]).sqrt();
        if z > 0.0 && z < 1.0 {
            self.breaks.push(z);
        }
    }

    fn integrand(&self, z: f64) -> Result<[f64; 3], BlowdownError> {
        let v = (self.excess_mass_ratio / self.equal_mass_ratio) * z * z;
        let h = v.ln_1p();
        let log_pr = self.n * h;
        let log_x = (self.log_equal_mass_ratio + h).min(0.0);
        let temp = self.initial.temperature_k * ((self.n - 1.0) * log_x).exp();
        let delta = if log_pr > 1.0 {
            self.initial.pressure_pa * (self.n * log_x).exp() - self.back
        } else {
            self.back * log_pr.exp_m1()
        };
        let area = self.cap.min(self.rest_area + self.compliance * delta);
        let (jt, speed, press_imp) = if log_pr <= self.critical_log {
            let a = (self.initial.gamma - 1.0) / self.initial.gamma;
            let w = a * log_pr;
            let log_factor = if v > 0.0 { h / v } else { 1.0 };
            let exp_factor = if w > 0.0 { -(-w).exp_m1() / w } else { 1.0 };
            let speed_over_z = product_ratio(
                &[
                    2.0_f64.sqrt(),
                    self.initial.gas_constant.sqrt(),
                    temp.sqrt(),
                    self.n.sqrt(),
                    self.excess_mass_ratio.sqrt(),
                    log_factor.sqrt(),
                    exp_factor.sqrt(),
                ],
                &[self.equal_mass_ratio.sqrt()],
            );
            let exit_temp = temp * (-w).exp();
            let jt = product_ratio(
                &[
                    2.0,
                    self.initial.total_mass_kg,
                    self.excess_mass_ratio,
                    self.initial.gas_constant,
                    exit_temp,
                ],
                &[self.discharge, area, self.back, speed_over_z],
            );
            (jt, z * speed_over_z, 0.0)
        } else {
            let p = self.initial.pressure_pa * (self.n * log_x).exp();
            let jt = product_ratio(
                &[
                    2.0,
                    self.initial.total_mass_kg,
                    self.excess_mass_ratio,
                    z,
                    self.initial.gas_constant.sqrt(),
                    temp.sqrt(),
                ],
                &[self.discharge, area, p, self.sonic_factor],
            );
            let g = self.initial.gamma;
            let speed =
                (2.0 * (g / (g + 1.0))).sqrt() * self.initial.gas_constant.sqrt() * temp.sqrt();
            let exit_p = p * (-self.critical_log).exp();
            let press_imp = (exit_p - self.back).max(0.0) * area * jt;
            (jt, speed, press_imp)
        };
        let val = [
            jt,
            2.0 * self.initial.total_mass_kg * self.excess_mass_ratio * z * speed + press_imp,
            speed * jt,
        ];
        if !temp.is_finite()
            || temp <= 0.0
            || !area.is_finite()
            || area <= 0.0
            || !speed.is_finite()
            || speed < 0.0
            || !val[0].is_finite()
            || val[0] <= 0.0
            || !val[1].is_finite()
            || val[1] < 0.0
            || !val[2].is_finite()
            || val[2] < 0.0
        {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        Ok(val)
    }

    fn state(
        &self,
        mut x: f64,
        endpoint: bool,
    ) -> Result<(ReservoirState, StateSummary, f64), BlowdownError> {
        for _ in 0..16 {
            let mut comps = Vec::with_capacity(self.config.reservoir().components().len());
            for c in self.config.reservoir().components() {
                let m = Mass::new(c.mass().get() * x)
                    .map_err(|_| BlowdownError::AccuracyNotAchieved)?;
                comps.push(Component::new(
                    c.id(),
                    m,
                    c.gas_constant(),
                    c.heat_capacity(),
                )?);
            }
            let temp =
                Temperature::new(self.initial.temperature_k * ((self.n - 1.0) * x.ln()).exp())
                    .map_err(|_| BlowdownError::AccuracyNotAchieved)?;
            let st = ReservoirState::new(comps, self.config.reservoir().volume(), temp)?;
            let sum = summarize(&st)?;
            if sum.pressure_pa >= self.back {
                if endpoint && sum.pressure_pa - self.back > pressure_tolerance(self.back) {
                    return Err(BlowdownError::AccuracyNotAchieved);
                }
                return Ok((st, sum, x));
            }
            if !endpoint {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
            x = f64::from_bits(x.to_bits() + 1);
        }
        Err(BlowdownError::AccuracyNotAchieved)
    }
}

struct Quadrature<'a> {
    path: &'a AccuratePath<'a>,
    options: AccuracyOptions,
    evidence: &'a mut AccuracyEvidence,
}

impl<'a> Quadrature<'a> {
    fn integrate(&mut self, lower: f64, upper: f64) -> Result<([f64; 3], [f64; 3]), BlowdownError> {
        let mut total = [Accumulator::default(); 3];
        let mut errs = [Accumulator::default(); 3];
        let mut start = lower;
        let mut cuts = self.path.breaks.clone();
        cuts.push(upper);
        for cut in cuts {
            if cut <= start || cut > upper {
                continue;
            }
            let (val, est) = self.adaptive(start, cut, 0)?;
            for i in 0..3 {
                total[i].add(val[i]);
                errs[i].add(est[i]);
            }
            start = cut;
        }
        Ok((
            [total[0].value(), total[1].value(), total[2].value()],
            [errs[0].value(), errs[1].value(), errs[2].value()],
        ))
    }

    fn adaptive(
        &mut self,
        lower: f64,
        upper: f64,
        depth: usize,
    ) -> Result<([f64; 3], [f64; 3]), BlowdownError> {
        let (val, est) = self.rule(lower, upper)?;
        let mut accepted = true;
        for i in 0..3 {
            let mut tol = self.options.relative_tolerance() * val[i];
            if i == 0 {
                tol += self.options.absolute_time_tolerance_s() * (upper - lower);
            }
            if !val[i].is_finite() || !est[i].is_finite() || !tol.is_finite() {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
            if val[i] > 0.0 && tol < f64::from_bits(1) {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
            accepted = accepted && est[i] <= tol;
        }
        if accepted {
            self.evidence.accepted_intervals += 1;
            return Ok((val, est));
        }
        let middle = lower + (upper - lower) * 0.5;
        if depth >= 48 || middle <= lower || middle >= upper {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        self.evidence.refinements += 1;
        let (mut left, mut left_err) = self.adaptive(lower, middle, depth + 1)?;
        let (right, right_err) = self.adaptive(middle, upper, depth + 1)?;
        for i in 0..3 {
            left[i] += right[i];
            left_err[i] += right_err[i];
        }
        Ok((left, left_err))
    }

    fn rule(&mut self, lower: f64, upper: f64) -> Result<([f64; 3], [f64; 3]), BlowdownError> {
        if self.evidence.evaluations > self.options.max_evaluations() - 15 {
            return Err(BlowdownError::AccuracyBudgetExhausted);
        }
        let half = (upper - lower) * 0.5;
        let middle = lower + half;
        let mut samples = [[0.0_f64; 3]; 15];
        let mut kronrod = [Accumulator::default(); 3];
        let mut gauss = [Accumulator::default(); 3];
        for (node, &offset) in GK_NODES.iter().enumerate() {
            for side in 0..2 {
                if node == 7 && side == 1 {
                    continue;
                }
                let z = if side == 0 {
                    middle - half * offset
                } else {
                    middle + half * offset
                };
                self.evidence.evaluations += 1;
                let value = self.path.integrand(z)?;
                for i in 0..3 {
                    let scaled = half * value[i];
                    samples[2 * node + side][i] = scaled;
                    kronrod[i].add(GK_KRONROD_WEIGHTS[node] * scaled);
                    if node % 2 == 1 {
                        gauss[i].add(GK_GAUSS_WEIGHTS[node / 2] * scaled);
                    }
                }
            }
        }
        let mut val = [0.0_f64; 3];
        let mut est = [0.0_f64; 3];
        for i in 0..3 {
            val[i] = kronrod[i].value();
            let mut dev = Accumulator::default();
            for (node, &w) in GK_KRONROD_WEIGHTS.iter().enumerate() {
                dev.add(w * (samples[2 * node][i] - val[i] * 0.5).abs());
                if node < 7 {
                    dev.add(w * (samples[2 * node + 1][i] - val[i] * 0.5).abs());
                }
            }
            let mut diff = (val[i] - gauss[i].value()).abs();
            let dev_val = dev.value();
            if dev_val > 0.0 && diff > 0.0 {
                diff = dev_val * (200.0 * (diff / dev_val)).min(1.0).powf(1.5);
            }
            est[i] = diff.max(50.0 * f64::EPSILON * val[i]);
            if val[i] > 0.0 {
                est[i] = est[i].max(f64::from_bits(1));
            }
        }
        Ok((val, est))
    }
}

fn invert_accurate_time(
    quad: &mut Quadrature<'_>,
    lower: f64,
    upper: f64,
    full_time: f64,
    remaining: f64,
    target_time: f64,
) -> Result<(f64, [f64; 3], [f64; 3], f64), BlowdownError> {
    let time_tol = (0.25
        * (quad.options.absolute_time_tolerance_s()
            + quad.options.relative_tolerance() * target_time))
        .max(64.0 * f64::EPSILON * target_time);
    let eff_tol = time_tol
        .min(0.25 * remaining)
        .max(64.0 * f64::EPSILON * remaining);
    let mut lo = lower;
    let mut hi = upper;
    let mut lo_time = full_time;
    let mut acc_val = [Accumulator::default(); 3];
    let mut acc_err = [Accumulator::default(); 3];
    for _ in 0..64 {
        if hi - lo <= 8.0 * f64::EPSILON * hi.max(1.0) {
            break;
        }
        let need = remaining - acc_val[0].value();
        if hi < upper && need <= eff_tol {
            break;
        }
        if quad.evidence.evaluations >= quad.options.max_evaluations() {
            return Err(BlowdownError::AccuracyBudgetExhausted);
        }
        quad.evidence.evaluations += 1;
        let deriv = quad.path.integrand(hi)?;
        let margin = 0.05 * (hi - lo);
        let mut z_try = lo + (hi - lo) * 0.5;
        if deriv[0] > 0.0 {
            let newton = hi - need / deriv[0];
            if newton.is_finite() && newton >= lo + margin && newton <= hi - margin {
                z_try = newton;
            }
        }
        let (seg, seg_err) = quad.integrate(z_try, hi)?;
        let cand_time = acc_val[0].value() + seg[0];
        if cand_time <= remaining {
            for i in 0..3 {
                acc_val[i].add(seg[i]);
                acc_err[i].add(seg_err[i]);
            }
            hi = z_try;
            if remaining - acc_val[0].value() <= eff_tol {
                break;
            }
        } else {
            lo = z_try;
            lo_time = cand_time;
        }
        if hi < upper && lo_time - acc_val[0].value() <= eff_tol {
            break;
        }
    }
    if hi >= upper || hi <= lower {
        return Err(BlowdownError::AccuracyNotAchieved);
    }
    let val = [acc_val[0].value(), acc_val[1].value(), acc_val[2].value()];
    let est = [acc_err[0].value(), acc_err[1].value(), acc_err[2].value()];
    let residual = (remaining - val[0]).abs();
    if !residual.is_finite() || val[0] <= 0.0 || val[1] <= 0.0 || val[2] <= 0.0 {
        return Err(BlowdownError::AccuracyNotAchieved);
    }
    Ok((hi, val, est, residual))
}

/// Opt-in regularized mass-coordinate adaptive 7/15 Gauss-Kronrod coupled
/// blowdown integrator supporting both complete discharge (`max_time_s == 0`)
/// and controlled fixed-time inversion (`max_time_s > 0`).
pub fn simulate_accurate(
    config: &BlowdownConfig,
    options: AccuracyOptions,
) -> Result<(BlowdownResult, AccuracyEvidence), BlowdownError> {
    let mut evidence = AccuracyEvidence {
        estimated_time_error_s: 0.0,
        estimated_impulse_error_n_s: 0.0,
        estimated_stroke_error_m: 0.0,
        requested_time_tolerance_s: options.absolute_time_tolerance_s(),
        evaluations: 0,
        accepted_intervals: 0,
        refinements: 0,
        tolerance_satisfied: false,
        discharge_complete: false,
    };
    let initial = summarize(config.reservoir())?;
    if initial.pressure_pa < config.back_pressure().get() {
        return Err(BlowdownError::Restriction(FlowError::AdversePressure));
    }
    let initial_flow = evaluate_state(config.reservoir(), &initial, config)?;
    if initial_flow.mass_flow_kg_per_s == 0.0 {
        let res = simulate_legacy(config)?;
        evidence.tolerance_satisfied = true;
        return Ok((res, evidence));
    }
    let (rest_area, _, _) = area_parts(config.area_law());
    if rest_area == 0.0 {
        return Err(BlowdownError::UnsupportedAccuracyConfig);
    }
    let path = AccuratePath::new(config, initial)?;
    let mut quad = Quadrature {
        path: &path,
        options,
        evidence: &mut evidence,
    };

    let init_comps = config.reservoir().components();
    let mut comp_out = vec![Accumulator::default(); init_comps.len()];
    let mut samples = vec![make_sample(
        0.0,
        config.reservoir(),
        &initial,
        &initial_flow,
        &comp_out,
    )?];
    let mut choked = initial_flow.regime == Regime::Choked;
    let mut peak_mach = initial_flow.throat_mach;
    let mut x = 1.0_f64;
    let mut z = 1.0_f64;
    let mut totals = [Accumulator::default(); 3];
    let mut estimated = [Accumulator::default(); 3];
    let mut final_state = config.reservoir().clone();
    let mut final_summary = initial;
    let mut elapsed = 0.0_f64;
    let mut steps = 0usize;
    let mut stop = StopReason::MaxSteps;

    while steps < config.max_steps() {
        let mut next_x = path
            .equal_mass_ratio
            .max(x * (1.0 - config.max_withdrawal_fraction_per_step()));
        if next_x >= x {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        let mut next_z = ((next_x - path.equal_mass_ratio) / path.excess_mass_ratio).sqrt();
        if next_z >= z || !next_z.is_finite() {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        let (mut integral, mut estimate) = quad.integrate(next_z, z)?;
        let mut hit_max_time = false;
        if config.max_time_s() > 0.0 && totals[0].value() + integral[0] > config.max_time_s() {
            let remaining = config.max_time_s() - totals[0].value();
            if remaining <= 0.0 {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
            let (z_star, val, est, inv_res) = invert_accurate_time(
                &mut quad,
                next_z,
                z,
                integral[0],
                remaining,
                config.max_time_s(),
            )?;
            next_z = z_star;
            integral = val;
            estimate = est;
            estimate[0] += inv_res;
            next_x = path.equal_mass_ratio + path.excess_mass_ratio * next_z * next_z;
            hit_max_time = true;
        } else if config.max_time_s() > 0.0
            && next_z > 0.0
            && totals[0].value() + integral[0] == config.max_time_s()
        {
            hit_max_time = true;
        }
        for i in 0..3 {
            totals[i].add(integral[i]);
            estimated[i].add(estimate[i]);
            if !totals[i].value().is_finite() || !estimated[i].value().is_finite() {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
        }
        let (next_state, next_summary, realized_x) =
            path.state(next_x, next_z == 0.0 && !hit_max_time)?;
        if next_summary.total_mass_kg >= final_summary.total_mass_kg || totals[0].value() <= elapsed
        {
            return Err(BlowdownError::AccuracyNotAchieved);
        }
        for (i, c) in next_state.components().iter().enumerate() {
            let out = init_comps[i].mass().get() - c.mass().get();
            if out <= comp_out[i].value() {
                return Err(BlowdownError::AccuracyNotAchieved);
            }
            comp_out[i] = Accumulator {
                sum: out,
                comp: 0.0,
            };
        }
        let flow = evaluate_state(&next_state, &next_summary, config)?;
        if flow.regime == Regime::Choked {
            choked = true;
        }
        if flow.throat_mach > peak_mach {
            peak_mach = flow.throat_mach;
        }
        samples.push(make_sample(
            totals[0].value(),
            &next_state,
            &next_summary,
            &flow,
            &comp_out,
        )?);
        final_state = next_state;
        final_summary = next_summary;
        elapsed = totals[0].value();
        steps += 1;
        x = realized_x;
        z = next_z;
        if hit_max_time {
            stop = StopReason::MaxTime;
            break;
        }
        if z == 0.0 {
            stop = StopReason::Equalized;
            break;
        }
    }

    let impulse = totals[1].value();
    let stroke = totals[2].value();
    if impulse <= 0.0 || stroke <= 0.0 {
        return Err(BlowdownError::AccuracyNotAchieved);
    }

    let mut mass_acc = Accumulator::default();
    let mut enth_acc = Accumulator::default();
    let mut heat_acc = Accumulator::default();
    let mut comp_mass_out = Vec::with_capacity(init_comps.len());
    let mut comp_res = Vec::with_capacity(init_comps.len());
    for (i, c) in final_state.components().iter().enumerate() {
        let out = comp_out[i].value();
        comp_mass_out.push(out);
        comp_res.push(signed_sum(&[
            c.mass().get(),
            out,
            -init_comps[i].mass().get(),
        ]));
        mass_acc.add(out);
        if config.closure() == Closure::RigidIsothermal {
            let r = init_comps[i].gas_constant().get();
            let cv = init_comps[i].heat_capacity().get();
            enth_acc.add(product_over(&[out, r + cv, initial.temperature_k], 1.0));
            heat_acc.add(product_over(&[out, r, initial.temperature_k], 1.0));
        }
    }
    let mass_out = mass_acc.value();
    let heat_in = heat_acc.value();
    let enthalpy_out = match config.closure() {
        Closure::RigidIsothermal => enth_acc.value(),
        Closure::RigidAdiabatic => product_over(
            &[
                initial.internal_energy_j,
                -(initial.gamma * x.ln()).exp_m1(),
            ],
            1.0,
        ),
    };
    if !enthalpy_out.is_finite()
        || enthalpy_out <= 0.0
        || (config.closure() == Closure::RigidIsothermal
            && (!heat_in.is_finite() || heat_in <= 0.0))
    {
        return Err(BlowdownError::AccuracyNotAchieved);
    }
    let ledgers = BlowdownLedgers {
        mass_residual_kg: signed_sum(&[
            final_summary.total_mass_kg,
            mass_out,
            -initial.total_mass_kg,
        ]),
        energy_residual_j: signed_sum(&[
            final_summary.internal_energy_j,
            enthalpy_out,
            -heat_in,
            -initial.internal_energy_j,
        ]),
        impulse_residual_n_s: 0.0,
        component_mass_residuals_kg: comp_res,
    };
    let signature = build_signature(
        config,
        &initial,
        &initial_flow,
        stroke,
        elapsed,
        choked,
        peak_mach,
    );
    verify_ledgers_and_signature(
        &ledgers,
        &signature,
        config.area_law().prescribed_area().get(),
        BlowdownError::AccuracyNotAchieved,
    )?;

    evidence.estimated_time_error_s = estimated[0].value();
    evidence.estimated_impulse_error_n_s = estimated[1].value();
    evidence.estimated_stroke_error_m = estimated[2].value();
    evidence.requested_time_tolerance_s =
        options.absolute_time_tolerance_s() + options.relative_tolerance() * elapsed;
    evidence.tolerance_satisfied = evidence.requested_time_tolerance_s.is_finite()
        && evidence.estimated_time_error_s <= evidence.requested_time_tolerance_s
        && evidence.estimated_impulse_error_n_s <= options.relative_tolerance() * impulse
        && evidence.estimated_stroke_error_m <= options.relative_tolerance() * stroke;
    if !evidence.tolerance_satisfied {
        return Err(BlowdownError::AccuracyNotAchieved);
    }
    evidence.discharge_complete = stop == StopReason::Equalized;

    Ok((
        BlowdownResult {
            initial,
            final_summary,
            final_state,
            initial_restriction: initial_flow,
            samples,
            mass_out_kg: mass_out,
            component_mass_out_kg: comp_mass_out,
            enthalpy_out_j: enthalpy_out,
            heat_in_j: heat_in,
            impulse_n_s: impulse,
            recoil_impulse_n_s: -impulse,
            elapsed_s: elapsed,
            steps,
            stop,
            equalization_pressure_tolerance_pa: pressure_tolerance(config.back_pressure().get()),
            ledgers,
            signature,
        },
        evidence,
    ))
}
