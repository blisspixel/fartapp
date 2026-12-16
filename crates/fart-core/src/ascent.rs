//! Multi-stage gravity-turn rocket ascent ODE (RK4 with ISA/Mars atmospheres,
//! transonic Mach drag, Max-Q, and stage separation) plus universal-variable
//! Lambert solver and patched-conic interplanetary porkchop transfers.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero external dependencies.
//! Simulation and trajectory analysis only — not flight-certified guidance.

use std::f64::consts::PI;

use crate::propulsion::STANDARD_GRAVITY_M_S2;

/// Solar gravitational parameter `mu_sun` (IAU 2015 nominal, m^3/s^2).
pub const MU_SUN_M3_S2: f64 = 1.327_124_4e20;
/// Astronomical unit in metres (IAU 2012 exact).
pub const AU_M: f64 = 149_597_870_700.0;
/// Seconds per standard Earth day.
pub const SECONDS_PER_DAY: f64 = 86_400.0;

/// Atmospheric profile selector for ascent dynamics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtmosphereModel {
    /// Vacuum exterior (`rho = 0`, `P = 0`).
    Vacuum,
    /// US Standard Atmosphere 1976 piecewise model up to 120 km.
    EarthIsa1976,
    /// Mars exponential CO2 surface model (`P0 = 610 Pa`, `H = 11.1 km`).
    MarsExponential,
}

impl AtmosphereModel {
    /// Wire-stable identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Vacuum => "vacuum",
            Self::EarthIsa1976 => "earth-isa-1976",
            Self::MarsExponential => "mars-exponential",
        }
    }

    /// Evaluate `(pressure_pa, density_kg_m3, sound_speed_m_s)` at geometric altitude `h_m >= 0`.
    pub fn sample(self, h_m: f64) -> (f64, f64, f64) {
        let h = h_m.max(0.0);
        match self {
            Self::Vacuum => (0.0, 0.0, 1.0),
            Self::MarsExponential => {
                if h > 130_000.0 {
                    return (0.0, 0.0, 226.0);
                }
                let p = 610.0 * (-h / 11_100.0).exp();
                let t = (210.0 - 0.0012 * h).clamp(130.0, 220.0);
                let r_co2 = 188.92;
                let gamma_co2 = 1.289;
                let rho = p / (r_co2 * t);
                let a = (gamma_co2 * r_co2 * t).sqrt();
                (p, rho, a)
            }
            Self::EarthIsa1976 => {
                if h > 120_000.0 {
                    return (0.0, 0.0, 295.0);
                }
                // Piecewise US76 base layers including mesopause isothermal decay: (h_base_m, T_base_k, lapse_k_m, P_base_pa)
                const LAYERS: [(f64, f64, f64, f64); 8] = [
                    (0.0, 288.15, -0.0065, 101_325.0),
                    (11_000.0, 216.65, 0.0, 22_632.06),
                    (20_000.0, 216.65, 0.0010, 5_474.889),
                    (32_000.0, 228.65, 0.0028, 868.0187),
                    (47_000.0, 270.65, 0.0, 110.9063),
                    (51_000.0, 270.65, -0.0028, 66.93887),
                    (71_000.0, 214.65, -0.0020, 3.956420),
                    (84_852.0, 186.87, 0.0, 0.373_38),
                ];
                let r_air = 287.052_87;
                let g0 = STANDARD_GRAVITY_M_S2;
                let mut layer = LAYERS[0];
                for &cand in &LAYERS {
                    if h >= cand.0 {
                        layer = cand;
                    }
                }
                let dh = h - layer.0;
                let (t, p) = if layer.2.abs() < 1e-12 {
                    let t_val = layer.1;
                    let p_val = layer.3 * (-g0 * dh / (r_air * t_val)).exp();
                    (t_val, p_val)
                } else {
                    let t_val = (layer.1 + layer.2 * dh).max(165.0);
                    let p_val = layer.3 * (t_val / layer.1).powf(-g0 / (r_air * layer.2));
                    (t_val, p_val)
                };
                let rho = p / (r_air * t);
                let a = (1.4 * r_air * t).sqrt();
                (p, rho, a)
            }
        }
    }
}

/// Continuous slender-body transonic drag coefficient `C_D(M)` peaking smoothly at `M = 1.05`.
pub fn transonic_cd(mach: f64, cd_subsonic: f64) -> f64 {
    if !mach.is_finite() || mach <= 0.0 {
        return cd_subsonic;
    }
    if mach <= 0.8 {
        cd_subsonic
    } else if mach <= 1.05 {
        // C1-smooth rise from 1.0 at M=0.8 to peak 1.85 at M=1.05.
        let s = (0.5 * PI * (mach - 0.8) / 0.25).sin();
        cd_subsonic * (1.0 + 0.85 * s * s)
    } else {
        // Continuous supersonic decay from 1.85 at M=1.05 toward slender-cone asymptote 1.10.
        let decay = 0.75 / (1.0 + 1.8 * (mach - 1.05)).sqrt();
        cd_subsonic * (1.10 + decay)
    }
}

/// One propulsive stage of a multi-stage launch vehicle.
#[derive(Clone, Debug, PartialEq)]
pub struct StageSpec {
    /// Stage label (e.g., `"Booster S1"`, `"Upper S2"`).
    pub name: String,
    /// Structural dry mass jettisoned at burnout (kg).
    pub dry_mass_kg: f64,
    /// Usable propellant mass (kg).
    pub propellant_mass_kg: f64,
    /// Vacuum thrust (N).
    pub thrust_vac_n: f64,
    /// Sea-level specific impulse (s; <= `isp_vac_s`).
    pub isp_sl_s: f64,
    /// Vacuum specific impulse (s).
    pub isp_vac_s: f64,
    /// Aerodynamic reference cross-sectional area (m^2).
    pub reference_area_m2: f64,
    /// Baseline subsonic drag coefficient `C_D0`.
    pub cd_subsonic: f64,
}

/// Complete multi-stage launch vehicle and target orbit specification.
#[derive(Clone, Debug, PartialEq)]
pub struct LaunchVehicleSpec {
    /// Stable catalog identifier.
    pub id: String,
    /// Human-readable title.
    pub display_name: String,
    /// Launch body identifier (`"earth"`, `"mars"`, `"moon"`, `"silt-moonlet"`).
    pub body_id: String,
    /// Gravitational parameter `mu = G*M` (m^3/s^2).
    pub mu_m3_s2: f64,
    /// Mean launch-body radius (m).
    pub radius_m: f64,
    /// Atmospheric profile.
    pub atmosphere: AtmosphereModel,
    /// Payload mass carried above the final stage (kg).
    pub payload_mass_kg: f64,
    /// Ordered active stages (1..=3).
    pub stages: Vec<StageSpec>,
    /// Target circular orbit altitude (m).
    pub target_altitude_m: f64,
    /// Altitude to initiate gravity-turn pitch kick (m).
    pub pitchover_altitude_m: f64,
    /// Initial pitch kick away from vertical in degrees (`1..=45`).
    pub pitch_kick_deg: f64,
    /// Minimum safe periapsis altitude for orbit success (m).
    pub min_safe_periapsis_m: f64,
    /// Integration timestep (s).
    pub dt_s: f64,
}

impl LaunchVehicleSpec {
    /// Validate physical bounds before integration.
    pub fn validate(&self) -> Result<(), String> {
        if !self.mu_m3_s2.is_finite() || self.mu_m3_s2 <= 0.0 {
            return Err("mu_m3_s2 must be finite and positive".to_owned());
        }
        if !self.radius_m.is_finite() || self.radius_m <= 0.0 {
            return Err("radius_m must be finite and positive".to_owned());
        }
        if !self.payload_mass_kg.is_finite() || !(1e-5..=1e7).contains(&self.payload_mass_kg) {
            return Err("payload_mass_kg must be finite in [1e-5, 1e7] kg".to_owned());
        }
        if self.stages.is_empty() || self.stages.len() > 3 {
            return Err("launch vehicle requires 1..=3 stages".to_owned());
        }
        if !self.target_altitude_m.is_finite() || !(1.0..=2e7).contains(&self.target_altitude_m) {
            return Err("target_altitude_m must be finite in [1, 2e7] m".to_owned());
        }
        if !self.pitch_kick_deg.is_finite() || !(0.5..=60.0).contains(&self.pitch_kick_deg) {
            return Err("pitch_kick_deg must be finite in [0.5, 60] deg".to_owned());
        }
        if !self.pitchover_altitude_m.is_finite() || self.pitchover_altitude_m < 0.0 {
            return Err("pitchover_altitude_m must be finite and non-negative".to_owned());
        }
        if !self.min_safe_periapsis_m.is_finite() || self.min_safe_periapsis_m < 0.0 {
            return Err("min_safe_periapsis_m must be finite and non-negative".to_owned());
        }
        if !self.dt_s.is_finite() || !(1e-3..=2.0).contains(&self.dt_s) {
            return Err("dt_s must be finite in [1e-3, 2.0] s".to_owned());
        }
        for (idx, st) in self.stages.iter().enumerate() {
            if !st.dry_mass_kg.is_finite() || !(1e-6..=1e8).contains(&st.dry_mass_kg) {
                return Err(format!("stage {} dry_mass_kg out of bounds", idx + 1));
            }
            if !st.propellant_mass_kg.is_finite() || !(1e-9..=1e9).contains(&st.propellant_mass_kg)
            {
                return Err(format!(
                    "stage {} propellant_mass_kg out of bounds",
                    idx + 1
                ));
            }
            if !st.thrust_vac_n.is_finite() || !(1e-9..=1e10).contains(&st.thrust_vac_n) {
                return Err(format!("stage {} thrust_vac_n out of bounds", idx + 1));
            }
            if !st.isp_vac_s.is_finite()
                || !(10.0..=5_000.0).contains(&st.isp_vac_s)
                || !st.isp_sl_s.is_finite()
                || st.isp_sl_s <= 0.0
                || st.isp_sl_s > st.isp_vac_s
            {
                return Err(format!(
                    "stage {} Isp must satisfy 0 < isp_sl <= isp_vac <= 5000 s",
                    idx + 1
                ));
            }
            if !st.reference_area_m2.is_finite() || !(0.0..=1e4).contains(&st.reference_area_m2) {
                return Err(format!("stage {} reference_area_m2 out of bounds", idx + 1));
            }
            if !st.cd_subsonic.is_finite() || !(0.0..=4.0).contains(&st.cd_subsonic) {
                return Err(format!("stage {} cd_subsonic out of bounds", idx + 1));
            }
        }
        Ok(())
    }

    /// Exact analytical vacuum Tsiolkovsky delta-v summed across all stages.
    pub fn ideal_vacuum_dv_m_s(&self) -> f64 {
        let mut total = 0.0;
        for i in 0..self.stages.len() {
            let upper_mass: f64 = self.payload_mass_kg
                + self.stages[(i + 1)..]
                    .iter()
                    .map(|s| s.dry_mass_kg + s.propellant_mass_kg)
                    .sum::<f64>();
            let m_final = upper_mass + self.stages[i].dry_mass_kg;
            let m_init = m_final + self.stages[i].propellant_mass_kg;
            total += self.stages[i].isp_vac_s * STANDARD_GRAVITY_M_S2 * (m_init / m_final).ln();
        }
        total
    }
}

/// Curated built-in multi-stage launch vehicles spanning Earth LEO, Mars MAV, Moon, and Silt.
pub fn builtin_launch_vehicles() -> Vec<LaunchVehicleSpec> {
    vec![
        LaunchVehicleSpec {
            id: "earth-leo-two-stage".to_owned(),
            display_name: "Earth 2-Stage Methalox LEO Launcher".to_owned(),
            body_id: "earth".to_owned(),
            mu_m3_s2: 3.986_004_418e14,
            radius_m: 6_371_000.0,
            atmosphere: AtmosphereModel::EarthIsa1976,
            payload_mass_kg: 12_000.0,
            stages: vec![
                StageSpec {
                    name: "Booster S1".to_owned(),
                    dry_mass_kg: 26_000.0,
                    propellant_mass_kg: 380_000.0,
                    thrust_vac_n: 7_200_000.0,
                    isp_sl_s: 315.0,
                    isp_vac_s: 348.0,
                    reference_area_m2: 11.0,
                    cd_subsonic: 0.30,
                },
                StageSpec {
                    name: "Upper S2".to_owned(),
                    dry_mass_kg: 5_000.0,
                    propellant_mass_kg: 92_000.0,
                    thrust_vac_n: 1_100_000.0,
                    isp_sl_s: 320.0,
                    isp_vac_s: 380.0,
                    reference_area_m2: 10.5,
                    cd_subsonic: 0.28,
                },
            ],
            target_altitude_m: 200_000.0,
            pitchover_altitude_m: 1_000.0,
            pitch_kick_deg: 9.0,
            min_safe_periapsis_m: 120_000.0,
            dt_s: 0.5,
        },
        LaunchVehicleSpec {
            id: "mars-ascent-vehicle".to_owned(),
            display_name: "Mars Ascent Vehicle (2-Stage LMO)".to_owned(),
            body_id: "mars".to_owned(),
            mu_m3_s2: 4.282_837e13,
            radius_m: 3_389_500.0,
            atmosphere: AtmosphereModel::MarsExponential,
            payload_mass_kg: 600.0,
            stages: vec![
                StageSpec {
                    name: "MAV S1".to_owned(),
                    dry_mass_kg: 550.0,
                    propellant_mass_kg: 3_600.0,
                    thrust_vac_n: 42_000.0,
                    isp_sl_s: 328.0,
                    isp_vac_s: 335.0,
                    reference_area_m2: 1.8,
                    cd_subsonic: 0.32,
                },
                StageSpec {
                    name: "MAV S2".to_owned(),
                    dry_mass_kg: 180.0,
                    propellant_mass_kg: 1_150.0,
                    thrust_vac_n: 11_000.0,
                    isp_sl_s: 340.0,
                    isp_vac_s: 345.0,
                    reference_area_m2: 1.5,
                    cd_subsonic: 0.28,
                },
            ],
            target_altitude_m: 250_000.0,
            pitchover_altitude_m: 600.0,
            pitch_kick_deg: 11.0,
            min_safe_periapsis_m: 110_000.0,
            dt_s: 0.5,
        },
        LaunchVehicleSpec {
            id: "lunar-ascent-stage".to_owned(),
            display_name: "Lunar Module Ascent Stage (100 km LLO)".to_owned(),
            body_id: "moon".to_owned(),
            mu_m3_s2: 4.904_869_5e12,
            radius_m: 1_737_400.0,
            atmosphere: AtmosphereModel::Vacuum,
            payload_mass_kg: 1_200.0,
            stages: vec![StageSpec {
                name: "Ascent Engine".to_owned(),
                dry_mass_kg: 1_100.0,
                propellant_mass_kg: 2_600.0,
                thrust_vac_n: 16_000.0,
                isp_sl_s: 311.0,
                isp_vac_s: 311.0,
                reference_area_m2: 0.0,
                cd_subsonic: 0.0,
            }],
            target_altitude_m: 100_000.0,
            pitchover_altitude_m: 150.0,
            pitch_kick_deg: 22.0,
            min_safe_periapsis_m: 15_000.0,
            dt_s: 0.5,
        },
        LaunchVehicleSpec {
            id: "silt-seed-hopper".to_owned(),
            display_name: "Silt Micro-Moon Seed Courier Hopper".to_owned(),
            body_id: "silt-moonlet".to_owned(),
            mu_m3_s2: 1.0e-3,
            radius_m: 10.0,
            atmosphere: AtmosphereModel::Vacuum,
            payload_mass_kg: 0.04,
            stages: vec![StageSpec {
                name: "Pneumatic Micro-Vent".to_owned(),
                dry_mass_kg: 0.01,
                propellant_mass_kg: 2.2e-6,
                thrust_vac_n: 8.0e-7,
                isp_sl_s: 50.0,
                isp_vac_s: 50.0,
                reference_area_m2: 0.0,
                cd_subsonic: 0.0,
            }],
            target_altitude_m: 1.0,
            pitchover_altitude_m: 0.05,
            pitch_kick_deg: 25.0,
            min_safe_periapsis_m: 0.3,
            dt_s: 0.5,
        },
    ]
}

/// Lookup a built-in launch vehicle by identifier.
pub fn find_launch_vehicle(id: &str) -> Option<LaunchVehicleSpec> {
    let key = id.trim().to_ascii_lowercase();
    builtin_launch_vehicles().into_iter().find(|v| v.id == key)
}

/// Logged stage-separation milestone.
#[derive(Clone, Debug, PartialEq)]
pub struct StageEvent {
    /// 1-based stage index.
    pub stage_index: usize,
    /// Stage display name.
    pub stage_name: String,
    /// Burnout / separation timestamp (s).
    pub time_s: f64,
    /// Altitude at burnout (m).
    pub altitude_m: f64,
    /// Speed at burnout (m/s).
    pub speed_m_s: f64,
    /// Remaining total vehicle mass after jettisoning stage dry mass (kg).
    pub mass_after_sep_kg: f64,
}

/// Downsampled ascent telemetry point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AscentSample {
    /// Elapsed mission time (s).
    pub time_s: f64,
    /// Altitude above launch radius (m).
    pub altitude_m: f64,
    /// Downrange ground distance along surface arc (m).
    pub downrange_m: f64,
    /// Inertial speed magnitude (m/s).
    pub speed_m_s: f64,
    /// Local Mach number (`0` in vacuum).
    pub mach: f64,
    /// Dynamic pressure `q = 0.5 * rho * v^2` (Pa).
    pub dynamic_pressure_pa: f64,
    /// Total vehicle mass (kg).
    pub mass_kg: f64,
    /// Active stage index (1-based).
    pub stage_index: usize,
    /// Thrust pitch angle above local horizontal (degrees, 90 = straight up).
    pub pitch_deg: f64,
}

/// Complete multi-stage ascent simulation result with closed loss ledger and final orbit.
#[derive(Clone, Debug, PartialEq)]
pub struct AscentEvaluation {
    /// Validated vehicle specification.
    pub spec: LaunchVehicleSpec,
    /// Initial liftoff mass (kg).
    pub liftoff_mass_kg: f64,
    /// Initial surface thrust-to-weight ratio.
    pub liftoff_twr: f64,
    /// Analytical vacuum Tsiolkovsky delta-v sum across all stages (m/s).
    pub ideal_vacuum_dv_m_s: f64,
    /// Total actual delivered velocity impulse (m/s).
    pub delivered_dv_m_s: f64,
    /// Integrated gravity loss `integral(g * sin(gamma) dt)` (m/s).
    pub gravity_loss_m_s: f64,
    /// Integrated aerodynamic drag loss `integral((D/m) dt)` (m/s).
    pub drag_loss_m_s: f64,
    /// Integrated atmospheric back-pressure thrust loss (m/s).
    pub pressure_loss_m_s: f64,
    /// Peak dynamic pressure Max-Q (Pa).
    pub max_q_pa: f64,
    /// Time of Max-Q (s).
    pub max_q_time_s: f64,
    /// Altitude of Max-Q (m).
    pub max_q_altitude_m: f64,
    /// Mach number at Max-Q.
    pub max_q_mach: f64,
    /// Total powered flight time until MECO/SECO or orbital target cutoff (s).
    pub burnout_time_s: f64,
    /// Final altitude (m).
    pub final_altitude_m: f64,
    /// Final inertial speed (m/s).
    pub final_speed_m_s: f64,
    /// Final periapsis altitude (m; negative means suborbital impact).
    pub final_periapsis_altitude_m: f64,
    /// Final apoapsis altitude (m; `None` if hyperbolic `e >= 1`).
    pub final_apoapsis_altitude_m: Option<f64>,
    /// Final Keplerian eccentricity.
    pub final_eccentricity: f64,
    /// True if vehicle achieved safe bound orbit (`periapsis >= min_safe_periapsis_m && e < 1`).
    pub orbit_achieved: bool,
    /// Stage burnout / jettison events.
    pub stage_events: Vec<StageEvent>,
    /// Downsampled ascent telemetry (up to 48 points).
    pub trajectory: Vec<AscentSample>,
}

/// Integrate a multi-stage planar gravity-turn launch via 4th-order Runge-Kutta.
pub fn simulate_multistage_ascent(spec: &LaunchVehicleSpec) -> Result<AscentEvaluation, String> {
    spec.validate()?;

    let mu = spec.mu_m3_s2;
    let r0 = spec.radius_m;
    let g_surf = mu / (r0 * r0);
    let ideal_vacuum_dv_m_s = spec.ideal_vacuum_dv_m_s();

    let liftoff_mass_kg: f64 = spec.payload_mass_kg
        + spec
            .stages
            .iter()
            .map(|s| s.dry_mass_kg + s.propellant_mass_kg)
            .sum::<f64>();
    let (p_surf, _, _) = spec.atmosphere.sample(0.0);
    let s0 = &spec.stages[0];
    let isp0_surf =
        s0.isp_vac_s - (s0.isp_vac_s - s0.isp_sl_s) * (p_surf / 101_325.0).clamp(0.0, 1.0);
    let f0_surf = s0.thrust_vac_n * (isp0_surf / s0.isp_vac_s);
    let liftoff_twr = f0_surf / (liftoff_mass_kg * g_surf);
    if liftoff_twr <= 1.0 {
        return Err(format!(
            "liftoff TWR = {liftoff_twr:.3} <= 1.0: vehicle cannot lift off surface"
        ));
    }

    // Polar state: (r, theta, vr, vtheta)
    let mut r = r0;
    let mut theta = 0.0_f64;
    let mut vr = 0.0_f64;
    let mut vt = 0.0_f64;
    let mut t = 0.0_f64;

    let mut stage_idx = 0usize;
    let mut stage_prop = spec.stages[0].propellant_mass_kg;
    let mut mass = liftoff_mass_kg;
    let mut kicked = false;

    let mut delivered_dv = 0.0_f64;
    let mut gravity_loss = 0.0_f64;
    let mut drag_loss = 0.0_f64;
    let mut pressure_loss = 0.0_f64;
    let mut max_q_pa = 0.0_f64;
    let mut max_q_time_s = 0.0_f64;
    let mut max_q_altitude_m = 0.0_f64;
    let mut max_q_mach = 0.0_f64;

    let mut stage_events = Vec::new();
    let mut raw_trace = Vec::with_capacity(512);
    let target_r = r0 + spec.target_altitude_m;
    let target_v_circ = (mu / target_r).sqrt();
    let max_steps: usize = 8_000;

    let compute_pitch = |r_cur: f64, vr_cur: f64, vt_cur: f64, kicked_flag: bool| -> f64 {
        let h_cur = (r_cur - r0).max(0.0);
        if !kicked_flag {
            return PI * 0.5; // straight up
        }
        let v_cur = vr_cur.hypot(vt_cur);
        // Smooth closed-loop pitch program transitioning from gravity turn to horizontal insertion.
        let alt_frac = (h_cur / spec.target_altitude_m).clamp(0.0, 1.0);
        let speed_frac = (v_cur / target_v_circ).clamp(0.0, 1.0);
        if alt_frac < 0.12 && v_cur < 0.20 * target_v_circ {
            // Initial pitch kick from vertical
            let kick_rad = spec.pitch_kick_deg.to_radians();
            (PI * 0.5 - kick_rad).max(0.15)
        } else if alt_frac < 0.72 {
            // Follow prograde flight path blended gently toward smooth pitch-over curve
            let fpa = vr_cur.atan2(vt_cur.max(1e-9)).clamp(0.0, PI * 0.5);
            let guide = (PI * 0.5 * (1.0 - alt_frac.powf(0.55))).max(0.0);
            (0.65 * fpa + 0.35 * guide).clamp(0.0, PI * 0.5)
        } else {
            // Near target orbital altitude: level out to circularize & dampen radial velocity
            let vr_trim = (-0.85 * vr_cur / target_v_circ.max(1e-6)).clamp(-0.45, 0.30);
            let base = (0.14 * (1.0 - speed_frac)).clamp(0.0, 0.14);
            (base + vr_trim).clamp(-0.45, 0.35)
        }
    };

    for step in 0..max_steps {
        let st = &spec.stages[stage_idx];
        let h = (r - r0).max(0.0);
        let v = vr.hypot(vt);
        let (_p_amb, rho_amb, a_snd) = spec.atmosphere.sample(h);
        let mach = if rho_amb > 0.0 && a_snd > 0.0 {
            v / a_snd
        } else {
            0.0
        };
        let q_pa = 0.5 * rho_amb * v * v;
        if q_pa > max_q_pa {
            max_q_pa = q_pa;
            max_q_time_s = t;
            max_q_altitude_m = h;
            max_q_mach = mach;
        }
        if !kicked && h >= spec.pitchover_altitude_m {
            kicked = true;
        }
        let pitch_rad = compute_pitch(r, vr, vt, kicked);

        if step % 4 == 0 {
            raw_trace.push(AscentSample {
                time_s: t,
                altitude_m: h,
                downrange_m: r0 * theta,
                speed_m_s: v,
                mach,
                dynamic_pressure_pa: q_pa,
                mass_kg: mass,
                stage_index: stage_idx + 1,
                pitch_deg: pitch_rad.to_degrees(),
            });
        }

        // Check orbital cutoff (SECO) when vehicle has reached safe target orbit.
        if r >= r0 + spec.min_safe_periapsis_m && vt > 0.85 * target_v_circ {
            let (pe_alt, ap_alt_opt, ecc) = kepler_apsides(r, vr, vt, mu, r0);
            let circular_hit = pe_alt >= spec.target_altitude_m * 0.85
                && ecc < 0.08
                && ap_alt_opt.is_some_and(|ap| ap >= spec.target_altitude_m * 0.92);
            let safe_orbit_hit = pe_alt >= spec.min_safe_periapsis_m
                && ecc < 0.35
                && ap_alt_opt.is_some_and(|ap| ap >= spec.target_altitude_m * 1.05);
            if circular_hit || safe_orbit_hit {
                break;
            }
        }

        let mdot = st.thrust_vac_n / (st.isp_vac_s * STANDARD_GRAVITY_M_S2);
        let dt = spec.dt_s.min((stage_prop / mdot).max(1e-12));

        // RK4 integration over (r, theta, vr, vtheta, m)
        let deriv = |y: [f64; 5]| -> [f64; 5] {
            let (ri, _thi, vri, vti, mi) = (y[0].max(r0 * 0.5), y[1], y[2], y[3], y[4].max(1e-9));
            let hi = (ri - r0).max(0.0);
            let vi = vri.hypot(vti);
            let (pi, rhoi, ai) = spec.atmosphere.sample(hi);
            let mi_mach = if rhoi > 0.0 && ai > 0.0 { vi / ai } else { 0.0 };
            let isp_i =
                st.isp_vac_s - (st.isp_vac_s - st.isp_sl_s) * (pi / 101_325.0).clamp(0.0, 1.0);
            let thrust_i = st.thrust_vac_n * (isp_i / st.isp_vac_s);
            let cd_i = transonic_cd(mi_mach, st.cd_subsonic);
            let drag_i = 0.5 * rhoi * vi * vi * cd_i * st.reference_area_m2;
            let pitch_i = compute_pitch(ri, vri, vti, kicked);

            let (dr_drag, dt_drag) = if vi > 1e-12 {
                (-drag_i * (vri / vi), -drag_i * (vti / vi))
            } else {
                (0.0, 0.0)
            };
            let g_i = mu / (ri * ri);
            let ar = (thrust_i * pitch_i.sin() + dr_drag) / mi - g_i + (vti * vti) / ri;
            let at = (thrust_i * pitch_i.cos() + dt_drag) / mi - (vri * vti) / ri;
            [vri, vti / ri, ar, at, -mdot]
        };

        let y0 = [r, theta, vr, vt, mass];
        let k1 = deriv(y0);
        let y1 = [
            y0[0] + 0.5 * dt * k1[0],
            y0[1] + 0.5 * dt * k1[1],
            y0[2] + 0.5 * dt * k1[2],
            y0[3] + 0.5 * dt * k1[3],
            y0[4] + 0.5 * dt * k1[4],
        ];
        let k2 = deriv(y1);
        let y2 = [
            y0[0] + 0.5 * dt * k2[0],
            y0[1] + 0.5 * dt * k2[1],
            y0[2] + 0.5 * dt * k2[2],
            y0[3] + 0.5 * dt * k2[3],
            y0[4] + 0.5 * dt * k2[4],
        ];
        let k3 = deriv(y2);
        let y3 = [
            y0[0] + dt * k3[0],
            y0[1] + dt * k3[1],
            y0[2] + dt * k3[2],
            y0[3] + dt * k3[3],
            y0[4] + dt * k3[4],
        ];
        let k4 = deriv(y3);

        // Accumulate physical loss ledgers using midpoint state.
        let m_mid = (mass - 0.5 * mdot * dt).max(1e-9);
        let h_mid = (y1[0] - r0).max(0.0);
        let v_mid = y1[2].hypot(y1[3]);
        let (p_mid, rho_mid, a_mid) = spec.atmosphere.sample(h_mid);
        let m_mach_mid = if rho_mid > 0.0 && a_mid > 0.0 {
            v_mid / a_mid
        } else {
            0.0
        };
        let isp_mid =
            st.isp_vac_s - (st.isp_vac_s - st.isp_sl_s) * (p_mid / 101_325.0).clamp(0.0, 1.0);
        let f_mid = st.thrust_vac_n * (isp_mid / st.isp_vac_s);
        let drag_mid = 0.5
            * rho_mid
            * v_mid
            * v_mid
            * transonic_cd(m_mach_mid, st.cd_subsonic)
            * st.reference_area_m2;
        let g_mid = mu / (y1[0].max(r0) * y1[0].max(r0));
        let sin_gamma = if v_mid > 1e-9 {
            (y1[2] / v_mid).clamp(-1.0, 1.0)
        } else {
            1.0
        };

        delivered_dv += (f_mid / m_mid) * dt;
        pressure_loss += ((st.thrust_vac_n - f_mid) / m_mid).max(0.0) * dt;
        drag_loss += (drag_mid / m_mid) * dt;
        gravity_loss += (g_mid * sin_gamma).max(0.0) * dt;

        r += (dt / 6.0) * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]);
        theta += (dt / 6.0) * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]);
        vr += (dt / 6.0) * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]);
        vt += (dt / 6.0) * (k1[3] + 2.0 * k2[3] + 2.0 * k3[3] + k4[3]);
        t += dt;
        stage_prop = (stage_prop - mdot * dt).max(0.0);
        mass = (mass - mdot * dt).max(spec.payload_mass_kg);

        if r < r0 && t > 2.0 {
            r = r0;
            break;
        }

        if stage_prop <= st.propellant_mass_kg * 1e-9 {
            let dry_drop = st.dry_mass_kg;
            mass = (mass - dry_drop).max(spec.payload_mass_kg);
            stage_events.push(StageEvent {
                stage_index: stage_idx + 1,
                stage_name: st.name.clone(),
                time_s: t,
                altitude_m: (r - r0).max(0.0),
                speed_m_s: vr.hypot(vt),
                mass_after_sep_kg: mass,
            });
            stage_idx += 1;
            if stage_idx >= spec.stages.len() {
                break;
            }
            stage_prop = spec.stages[stage_idx].propellant_mass_kg;
        }
    }

    // Record final point in trace
    let final_alt = (r - r0).max(0.0);
    let final_spd = vr.hypot(vt);
    let (_, rho_f, a_f) = spec.atmosphere.sample(final_alt);
    raw_trace.push(AscentSample {
        time_s: t,
        altitude_m: final_alt,
        downrange_m: r0 * theta,
        speed_m_s: final_spd,
        mach: if rho_f > 0.0 && a_f > 0.0 {
            final_spd / a_f
        } else {
            0.0
        },
        dynamic_pressure_pa: 0.5 * rho_f * final_spd * final_spd,
        mass_kg: mass,
        stage_index: stage_idx.min(spec.stages.len().saturating_sub(1)) + 1,
        pitch_deg: compute_pitch(r, vr, vt, kicked).to_degrees(),
    });

    // Downsample cleanly to at most 48 points keeping first and last exact.
    let trajectory = downsample_ascent(&raw_trace, 48);
    let (final_periapsis_altitude_m, final_apoapsis_altitude_m, final_eccentricity) =
        kepler_apsides(r, vr, vt, mu, r0);
    let orbit_achieved =
        final_periapsis_altitude_m >= spec.min_safe_periapsis_m && final_eccentricity < 1.0;

    if ![
        liftoff_mass_kg,
        liftoff_twr,
        ideal_vacuum_dv_m_s,
        delivered_dv,
        gravity_loss,
        drag_loss,
        pressure_loss,
        max_q_pa,
        final_alt,
        final_spd,
        final_periapsis_altitude_m,
        final_eccentricity,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err("ascent simulation produced non-finite output".to_owned());
    }

    Ok(AscentEvaluation {
        spec: spec.clone(),
        liftoff_mass_kg,
        liftoff_twr,
        ideal_vacuum_dv_m_s,
        delivered_dv_m_s: delivered_dv,
        gravity_loss_m_s: gravity_loss,
        drag_loss_m_s: drag_loss,
        pressure_loss_m_s: pressure_loss,
        max_q_pa,
        max_q_time_s,
        max_q_altitude_m,
        max_q_mach,
        burnout_time_s: t,
        final_altitude_m: final_alt,
        final_speed_m_s: final_spd,
        final_periapsis_altitude_m,
        final_apoapsis_altitude_m,
        final_eccentricity,
        orbit_achieved,
        stage_events,
        trajectory,
    })
}

fn kepler_apsides(r: f64, vr: f64, vt: f64, mu: f64, r_body: f64) -> (f64, Option<f64>, f64) {
    let v2 = vr * vr + vt * vt;
    let h_ang = r * vt;
    let eps = 0.5 * v2 - mu / r;
    let e_sq = (1.0 + (2.0 * eps * h_ang * h_ang) / (mu * mu)).max(0.0);
    let e = e_sq.sqrt();
    let p_latus = (h_ang * h_ang) / mu;
    let r_pe = p_latus / (1.0 + e);
    let pe_alt = r_pe - r_body;
    let ap_alt = if e < 1.0 - 1e-12 && eps < 0.0 {
        let r_ap = p_latus / (1.0 - e);
        Some(r_ap - r_body)
    } else {
        None
    };
    (pe_alt, ap_alt, e)
}

fn downsample_ascent(src: &[AscentSample], max_pts: usize) -> Vec<AscentSample> {
    if src.len() <= max_pts || max_pts < 2 {
        return src.to_vec();
    }
    let mut out = Vec::with_capacity(max_pts);
    let last = src.len() - 1;
    for i in 0..max_pts {
        let idx = (i * last) / (max_pts - 1);
        out.push(src[idx]);
    }
    out
}

// ---------------------------------------------------------------------------
// Universal-variable Lambert solver & Patched-Conic Interplanetary Porkchop
// ---------------------------------------------------------------------------

/// Stumpff function `C(z)` across elliptic (`z > 0`), parabolic (`|z| <= 1e-6`), and hyperbolic (`z < 0`).
fn stumpff_c(z: f64) -> f64 {
    if z > 1e-6 {
        let sz = z.sqrt();
        (1.0 - sz.cos()) / z
    } else if z < -1e-6 {
        let sz = (-z).sqrt();
        (sz.cosh() - 1.0) / (-z)
    } else {
        // Exact Taylor expansion around z = 0: 1/2! - z/4! + z^2/6! - z^3/8!
        0.5 - z / 24.0 + (z * z) / 720.0 - (z * z * z) / 40_320.0
    }
}

/// Stumpff function `S(z)` across elliptic, parabolic, and hyperbolic regimes.
fn stumpff_s(z: f64) -> f64 {
    if z > 1e-6 {
        let sz = z.sqrt();
        (sz - sz.sin()) / (sz * sz * sz)
    } else if z < -1e-6 {
        let sz = (-z).sqrt();
        (sz.sinh() - sz) / (sz * sz * sz)
    } else {
        // Exact Taylor expansion around z = 0: 1/3! - z/5! + z^2/7! - z^3/9!
        1.0 / 6.0 - z / 120.0 + (z * z) / 5_040.0 - (z * z * z) / 362_880.0
    }
}

/// 2D heliocentric vector solution from universal-variable Lambert's problem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LambertSolution {
    /// Departure heliocentric velocity vector `(vx, vy)` in m/s.
    pub v1_m_s: [f64; 2],
    /// Arrival heliocentric velocity vector `(vx, vy)` in m/s.
    pub v2_m_s: [f64; 2],
    /// Universal anomaly parameter `z`.
    pub universal_z: f64,
    /// Relative time-of-flight convergence residual `|t(z) - tof| / tof`.
    pub tof_residual_rel: f64,
}

/// Solve planar prograde universal-variable Lambert's problem (`r1 -> r2` in `tof_s` around `mu`).
///
/// Uses Bate-Mueller-White universal variables with bracketed bisection/Newton refinement.
pub fn solve_lambert_universal(
    r1_vec: [f64; 2],
    r2_vec: [f64; 2],
    tof_s: f64,
    mu: f64,
) -> Result<LambertSolution, String> {
    if !tof_s.is_finite() || tof_s <= 0.0 || !mu.is_finite() || mu <= 0.0 {
        return Err("tof_s and mu must be finite and positive".to_owned());
    }
    let r1 = r1_vec[0].hypot(r1_vec[1]);
    let r2 = r2_vec[0].hypot(r2_vec[1]);
    if !r1.is_finite() || !r2.is_finite() || r1 <= 0.0 || r2 <= 0.0 {
        return Err("position vectors must be finite and non-zero".to_owned());
    }
    let dot = r1_vec[0] * r2_vec[0] + r1_vec[1] * r2_vec[1];
    let cross_z = r1_vec[0] * r2_vec[1] - r1_vec[1] * r2_vec[0];
    let cos_dnu = (dot / (r1 * r2)).clamp(-1.0, 1.0);
    let mut dnu = cos_dnu.acos();
    if cross_z < 0.0 {
        dnu = 2.0 * PI - dnu;
    }
    if dnu.abs() < 1e-6 || (2.0 * PI - dnu).abs() < 1e-6 {
        return Err("transfer angle too close to 0 or 360 deg (degenerate Lambert arc)".to_owned());
    }
    // Exact 180-deg planar transfer (Hohmann when tof == t_h; general 2D planar elliptic/hyperbolic otherwise).
    if (dnu - PI).abs() < 1e-7 {
        let a_h = 0.5 * (r1 + r2);
        let t_h = PI * a_h * (a_h / mu).sqrt();
        let t1 = [-r1_vec[1] / r1, r1_vec[0] / r1];
        let t2 = [-r2_vec[1] / r2, r2_vec[0] / r2];
        let r1_hat = [r1_vec[0] / r1, r1_vec[1] / r1];
        let r2_hat = [r2_vec[0] / r2, r2_vec[1] / r2];
        if (tof_s - t_h).abs() / t_h < 1e-4 {
            let v1_mag = (2.0 * mu * r2 / (r1 * (r1 + r2))).sqrt();
            let v2_mag = (2.0 * mu * r1 / (r2 * (r1 + r2))).sqrt();
            return Ok(LambertSolution {
                v1_m_s: [t1[0] * v1_mag, t1[1] * v1_mag],
                v2_m_s: [t2[0] * v2_mag, t2[1] * v2_mag],
                universal_z: PI * PI,
                tof_residual_rel: (tof_s - t_h).abs() / t_h,
            });
        }
        // For exact 180-deg transfer with arbitrary TOF: A = 0, y = r1 + r2, p = 2*r1*r2/(r1+r2).
        let y = r1 + r2;
        let eval_t180 = |z: f64| -> Option<f64> {
            let c = stumpff_c(z);
            let s = stumpff_s(z);
            if c <= 0.0 || !c.is_finite() || !s.is_finite() {
                return None;
            }
            let chi = (y / c).sqrt();
            let tv = (chi.powi(3) * s) / mu.sqrt();
            if tv.is_finite() && tv > 0.0 {
                Some(tv)
            } else {
                None
            }
        };
        let z_max = 4.0 * PI * PI - 1e-5;
        let mut lo = -20.0_f64;
        while let Some(tl) = eval_t180(lo) {
            if tl <= tof_s || lo <= -1e4 {
                break;
            }
            lo = lo * 2.0 - 1.0;
        }
        let mut hi = PI * PI;
        while hi < z_max {
            if eval_t180(hi).is_some_and(|th| th >= tof_s) {
                break;
            }
            hi = 0.5 * (hi + z_max);
            if (z_max - hi) < 1e-11 {
                break;
            }
        }
        let tl = eval_t180(lo).ok_or("failed to bracket 180-deg Lambert lower TOF")?;
        let th = eval_t180(hi).ok_or("failed to bracket 180-deg Lambert upper TOF")?;
        if tof_s < tl || tof_s > th {
            return Err(
                "requested TOF outside single-revolution 180-deg Lambert bracket".to_owned(),
            );
        }
        let mut z = 0.5 * (lo + hi);
        for _ in 0..96 {
            z = 0.5 * (lo + hi);
            let tz = eval_t180(z).ok_or("180-deg Lambert evaluation failed")?;
            if (tz - tof_s).abs() / tof_s < 1e-12 || (hi - lo).abs() < 1e-13 {
                break;
            }
            if tz < tof_s {
                lo = z;
            } else {
                hi = z;
            }
        }
        let t_final = eval_t180(z).ok_or("180-deg Lambert final evaluation failed")?;
        let p_latus = (2.0 * r1 * r2) / y;
        let vt1 = (mu * p_latus).sqrt() / r1;
        let vt2 = (mu * p_latus).sqrt() / r2;
        let vr_mag = (mu * (2.0 - z * stumpff_c(z)).max(0.0) / y).sqrt();
        // Shorter-than-Hohmann dives inward (vr1 < 0) then outward (vr2 > 0); longer rises outward then falls.
        let sign = if tof_s < t_h { -1.0 } else { 1.0 };
        let vr1 = sign * vr_mag;
        let vr2 = -sign * vr_mag;
        return Ok(LambertSolution {
            v1_m_s: [t1[0] * vt1 + r1_hat[0] * vr1, t1[1] * vt1 + r1_hat[1] * vr1],
            v2_m_s: [t2[0] * vt2 + r2_hat[0] * vr2, t2[1] * vt2 + r2_hat[1] * vr2],
            universal_z: z,
            tof_residual_rel: (t_final - tof_s).abs() / tof_s,
        });
    }

    let sin_dnu = dnu.sin();
    let a_geom = sin_dnu * ((r1 * r2) / (1.0 - cos_dnu)).sqrt();
    if !a_geom.is_finite() || a_geom.abs() < 1e-12 {
        return Err("degenerate Lambert geometry parameter A".to_owned());
    }

    let eval_y = |z: f64| -> Option<f64> {
        let c = stumpff_c(z);
        let s = stumpff_s(z);
        if c <= 0.0 || !c.is_finite() || !s.is_finite() {
            return None;
        }
        let y = r1 + r2 + a_geom * (z * s - 1.0) / c.sqrt();
        if y.is_finite() && y > 0.0 {
            Some(y)
        } else {
            None
        }
    };

    let eval_tof = |z: f64| -> Option<f64> {
        let y = eval_y(z)?;
        let c = stumpff_c(z);
        let s = stumpff_s(z);
        let chi = (y / c).sqrt();
        let t_val = (chi.powi(3) * s + a_geom * y.sqrt()) / mu.sqrt();
        if t_val.is_finite() && t_val > 0.0 {
            Some(t_val)
        } else {
            None
        }
    };

    // Find valid lower bound z_lo where y(z) > 0 and t(z_lo) <= tof_s, and upper bound z_hi < 4*pi^2.
    let z_max = 4.0 * PI * PI - 1e-5;
    let mut z_lo = -20.0_f64;
    let mut z_invalid: Option<f64> = None;
    while z_lo < z_max && eval_y(z_lo).is_none() {
        z_invalid = Some(z_lo);
        z_lo += 0.25;
    }
    if eval_y(z_lo).is_none() {
        // Refine lower bound with bisection from -20 upward to 0
        let mut lo = -20.0;
        let mut hi = 0.0;
        for _ in 0..48 {
            let mid = 0.5 * (lo + hi);
            if eval_y(mid).is_some() {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        z_invalid = Some(lo);
        z_lo = hi;
    }
    while let Some(t_lo) = eval_tof(z_lo) {
        if t_lo <= tof_s || z_lo <= -1e4 {
            break;
        }
        let next = z_lo * 2.0 - 1.0;
        if eval_y(next).is_some() {
            z_lo = next;
        } else {
            z_invalid = Some(next);
            break;
        }
    }
    // If t(z_lo) is still > tof_s because y(z) crosses zero between z_invalid and z_lo,
    // bisect cleanly toward z_zero where t(z) -> 0+!
    if let Some(mut bad_z) = z_invalid {
        for _ in 0..64 {
            if eval_tof(z_lo).is_some_and(|tl| tl <= tof_s) {
                break;
            }
            let mid = 0.5 * (bad_z + z_lo);
            if eval_y(mid).is_some() {
                z_lo = mid;
            } else {
                bad_z = mid;
            }
        }
    }
    let mut z_hi = 0.0_f64.max(z_lo + 0.1);
    while z_hi < z_max {
        if let Some(t_hi) = eval_tof(z_hi)
            && t_hi >= tof_s
        {
            break;
        }
        z_hi = 0.5 * (z_hi + z_max);
        if (z_max - z_hi) < 1e-11 {
            break;
        }
    }
    let t_lo = eval_tof(z_lo).ok_or("failed to bracket Lambert lower TOF")?;
    let t_hi = eval_tof(z_hi).ok_or("failed to bracket Lambert upper TOF")?;
    if tof_s < t_lo || tof_s > t_hi {
        return Err("requested TOF outside single-revolution Lambert bracket".to_owned());
    }

    // Monotone bisection on strictly increasing t(z) guarantees rock-solid convergence to <1e-11!
    let mut lo = z_lo;
    let mut hi = z_hi;
    let mut z = 0.5 * (lo + hi);
    for _ in 0..96 {
        z = 0.5 * (lo + hi);
        let tz = eval_tof(z).ok_or("Lambert interior evaluation failed")?;
        if (tz - tof_s).abs() / tof_s < 1e-12 || (hi - lo).abs() < 1e-13 {
            break;
        }
        if tz < tof_s {
            lo = z;
        } else {
            hi = z;
        }
    }

    let y = eval_y(z).ok_or("Lambert final y invalid")?;
    let t_final = eval_tof(z).ok_or("Lambert final tof invalid")?;
    let f = 1.0 - y / r1;
    let g_dot = 1.0 - y / r2;
    let g = a_geom * (y / mu).sqrt();
    if !g.is_finite() || g.abs() < 1e-15 {
        return Err("Lambert Lagrange g coefficient singular".to_owned());
    }
    let v1_m_s = [
        (r2_vec[0] - f * r1_vec[0]) / g,
        (r2_vec[1] - f * r1_vec[1]) / g,
    ];
    let v2_m_s = [
        (g_dot * r2_vec[0] - r1_vec[0]) / g,
        (g_dot * r2_vec[1] - r1_vec[1]) / g,
    ];
    if !v1_m_s.iter().chain(v2_m_s.iter()).all(|v| v.is_finite()) {
        return Err("Lambert velocity output non-finite".to_owned());
    }
    Ok(LambertSolution {
        v1_m_s,
        v2_m_s,
        universal_z: z,
        tof_residual_rel: (t_final - tof_s).abs() / tof_s,
    })
}

/// Coplanar circular Solar System planet entry for patched-conic interplanetary transfers.
#[derive(Clone, Debug, PartialEq)]
pub struct PlanetOrbit {
    /// Stable planet ID (`"venus"`, `"earth"`, `"mars"`, `"jupiter"`).
    pub id: String,
    /// Display name.
    pub display_name: String,
    /// Heliocentric semi-major axis (m).
    pub semi_major_axis_m: f64,
    /// Planet gravitational parameter `mu` (m^3/s^2).
    pub mu_m3_s2: f64,
    /// Planet mean radius (m).
    pub radius_m: f64,
    /// Default circular parking orbit altitude (m).
    pub parking_altitude_m: f64,
}

/// Curated Solar System planets for interplanetary patched-conic Lambert transfers.
pub fn builtin_planets() -> Vec<PlanetOrbit> {
    vec![
        PlanetOrbit {
            id: "venus".to_owned(),
            display_name: "Venus".to_owned(),
            semi_major_axis_m: 0.723_332 * AU_M,
            mu_m3_s2: 3.248_59e14,
            radius_m: 6_051_800.0,
            parking_altitude_m: 300_000.0,
        },
        PlanetOrbit {
            id: "earth".to_owned(),
            display_name: "Earth".to_owned(),
            semi_major_axis_m: 1.0 * AU_M,
            mu_m3_s2: 3.986_004_418e14,
            radius_m: 6_371_000.0,
            parking_altitude_m: 250_000.0,
        },
        PlanetOrbit {
            id: "mars".to_owned(),
            display_name: "Mars".to_owned(),
            semi_major_axis_m: 1.523_679 * AU_M,
            mu_m3_s2: 4.282_837e13,
            radius_m: 3_389_500.0,
            parking_altitude_m: 250_000.0,
        },
        PlanetOrbit {
            id: "jupiter".to_owned(),
            display_name: "Jupiter".to_owned(),
            semi_major_axis_m: 5.204_4 * AU_M,
            mu_m3_s2: 1.266_865_34e17,
            radius_m: 69_911_000.0,
            parking_altitude_m: 2_000_000.0,
        },
    ]
}

/// Lookup a planet by ID.
pub fn find_planet(id: &str) -> Option<PlanetOrbit> {
    let key = id.trim().to_ascii_lowercase();
    builtin_planets().into_iter().find(|p| p.id == key)
}

/// One cell of a deterministic interplanetary porkchop delta-v grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PorkchopCell {
    /// Grid row index (`0..9`, departure offset axis).
    pub row: u8,
    /// Grid column index (`0..9`, time-of-flight axis).
    pub col: u8,
    /// Departure offset relative to ideal Hohmann launch window (days).
    pub departure_offset_days: f64,
    /// Time of flight (days).
    pub tof_days: f64,
    /// Transfer angle swept around the Sun (degrees).
    pub transfer_angle_deg: f64,
    /// Departure `C_3 = v_inf^2` (km^2/s^2).
    pub c3_km2_s2: f64,
    /// Total patched-conic Oberth departure + capture delta-v (m/s).
    pub total_dv_m_s: f64,
}

/// Complete patched-conic interplanetary transfer evaluation with 9×9 porkchop window grid.
#[derive(Clone, Debug, PartialEq)]
pub struct InterplanetaryTransferEvaluation {
    /// Departure planet.
    pub from: PlanetOrbit,
    /// Arrival planet.
    pub to: PlanetOrbit,
    /// Selected time of flight (days).
    pub tof_days: f64,
    /// Heliocentric transfer sweep angle (degrees).
    pub transfer_angle_deg: f64,
    /// Synodic launch window repetition period (days).
    pub synodic_period_days: f64,
    /// Exact Hohmann reference time of flight (days).
    pub hohmann_tof_days: f64,
    /// Departure hyperbolic excess speed `v_inf1` (m/s).
    pub v_inf_depart_m_s: f64,
    /// Arrival hyperbolic excess speed `v_inf2` (m/s).
    pub v_inf_arrive_m_s: f64,
    /// Departure characteristic energy `C_3 = v_inf1^2` (km^2/s^2).
    pub c3_depart_km2_s2: f64,
    /// Oberth departure burn from circular parking orbit (m/s).
    pub dv_depart_m_s: f64,
    /// Oberth capture burn into circular parking orbit at target (m/s).
    pub dv_arrive_m_s: f64,
    /// Total mission delta-v `dv_depart + dv_arrive` (m/s).
    pub total_dv_m_s: f64,
    /// Lambert time-of-flight relative residual.
    pub lambert_tof_residual_rel: f64,
    /// Deterministic 9×9 porkchop grid around the optimal Hohmann launch window.
    pub porkchop_grid: Vec<PorkchopCell>,
    /// Minimum total delta-v cell in the porkchop grid.
    pub optimal_cell: PorkchopCell,
}

fn eval_patched_conic_point(
    from: &PlanetOrbit,
    to: &PlanetOrbit,
    tof_days: f64,
    transfer_angle_deg: f64,
) -> Result<(f64, f64, f64, f64, f64, f64), String> {
    let r1 = from.semi_major_axis_m;
    let r2 = to.semi_major_axis_m;
    let dnu = transfer_angle_deg.to_radians();
    let r1_vec = [r1, 0.0];
    let r2_vec = [r2 * dnu.cos(), r2 * dnu.sin()];
    let tof_s = tof_days * SECONDS_PER_DAY;
    let sol = solve_lambert_universal(r1_vec, r2_vec, tof_s, MU_SUN_M3_S2)?;

    let v_p1 = (MU_SUN_M3_S2 / r1).sqrt();
    let v_p2 = (MU_SUN_M3_S2 / r2).sqrt();
    let v1_planet = [0.0, v_p1];
    let v2_planet = [-v_p2 * dnu.sin(), v_p2 * dnu.cos()];

    let v_inf1 = (sol.v1_m_s[0] - v1_planet[0]).hypot(sol.v1_m_s[1] - v1_planet[1]);
    let v_inf2 = (sol.v2_m_s[0] - v2_planet[0]).hypot(sol.v2_m_s[1] - v2_planet[1]);

    // Oberth hyperbolic excess insertion from circular parking orbits.
    let rp1 = from.radius_m + from.parking_altitude_m;
    let rp2 = to.radius_m + to.parking_altitude_m;
    let vc1 = (from.mu_m3_s2 / rp1).sqrt();
    let vc2 = (to.mu_m3_s2 / rp2).sqrt();
    let dv1 = (v_inf1 * v_inf1 + 2.0 * from.mu_m3_s2 / rp1).sqrt() - vc1;
    let dv2 = (v_inf2 * v_inf2 + 2.0 * to.mu_m3_s2 / rp2).sqrt() - vc2;
    let c3 = (v_inf1 / 1000.0).powi(2);
    Ok((v_inf1, v_inf2, c3, dv1, dv2, sol.tof_residual_rel))
}

/// Evaluate a patched-conic interplanetary transfer and generate its deterministic 9×9 porkchop grid.
pub fn evaluate_interplanetary_transfer(
    from_id: &str,
    to_id: &str,
    tof_days_opt: Option<f64>,
    transfer_angle_deg_opt: Option<f64>,
) -> Result<InterplanetaryTransferEvaluation, String> {
    let from = find_planet(from_id).ok_or_else(|| {
        "unknown departure planet; expected venus, earth, mars, or jupiter".to_owned()
    })?;
    let to = find_planet(to_id).ok_or_else(|| {
        "unknown arrival planet; expected venus, earth, mars, or jupiter".to_owned()
    })?;
    if from.id == to.id {
        return Err("departure and arrival planets must differ".to_owned());
    }
    let r1 = from.semi_major_axis_m;
    let r2 = to.semi_major_axis_m;
    let a_h = 0.5 * (r1 + r2);
    let hohmann_tof_days = (PI * a_h * (a_h / MU_SUN_M3_S2).sqrt()) / SECONDS_PER_DAY;
    let n1 = (MU_SUN_M3_S2 / r1.powi(3)).sqrt();
    let n2 = (MU_SUN_M3_S2 / r2.powi(3)).sqrt();
    let synodic_period_days = (2.0 * PI / (n1 - n2).abs()) / SECONDS_PER_DAY;

    let tof_days = tof_days_opt.unwrap_or(hohmann_tof_days);
    let transfer_angle_deg = transfer_angle_deg_opt.unwrap_or(180.0);
    if !tof_days.is_finite() || !(10.0..=5_000.0).contains(&tof_days) {
        return Err("tof_days must be finite in [10, 5000] days".to_owned());
    }
    if !transfer_angle_deg.is_finite() || !(15.0..=345.0).contains(&transfer_angle_deg) {
        return Err("transfer_angle_deg must be finite in [15, 345] deg".to_owned());
    }

    let (v_inf1, v_inf2, c3, dv1, dv2, res_rel) =
        eval_patched_conic_point(&from, &to, tof_days, transfer_angle_deg)?;

    // Build deterministic 9×9 porkchop grid spanning +/- 40% around Hohmann TOF and +/- 30 deg departure phase.
    // Relative angular rate (n2 - n1) converts departure offset days into arrival transfer angle shift!
    let mut grid = Vec::with_capacity(81);
    let dep_span_days = (synodic_period_days * 0.08).clamp(20.0, 90.0);
    let mut best: Option<PorkchopCell> = None;
    for di in 0..9 {
        let dep_frac = (di as f64 - 4.0) / 4.0; // -1 .. +1
        let dep_off_days = dep_frac * dep_span_days;
        for ti in 0..9 {
            let tof_scale = 0.65 + (ti as f64) * (0.70 / 8.0); // 0.65 .. 1.35 * Hohmann TOF
            let cell_tof = hohmann_tof_days * tof_scale;
            // Ideal arrival planet phase at Hohmann window is phi0 = pi - n2 * t_H.
            // Swept heliocentric transfer angle at departure offset `dep_off` and flight `cell_tof`:
            // dnu = pi + n2 * (cell_tof - t_H) + (n2 - n1) * dep_off
            let dnu_rad = PI
                + n2 * ((cell_tof - hohmann_tof_days) * SECONDS_PER_DAY)
                + (n2 - n1) * (dep_off_days * SECONDS_PER_DAY);
            let dnu_deg = dnu_rad.to_degrees().rem_euclid(360.0);
            if !(20.0..=340.0).contains(&dnu_deg) {
                continue;
            }
            if let Ok((_, _, cell_c3, c_dv1, c_dv2, _)) =
                eval_patched_conic_point(&from, &to, cell_tof, dnu_deg)
            {
                let total = c_dv1 + c_dv2;
                if total.is_finite() && cell_c3.is_finite() {
                    let cell = PorkchopCell {
                        row: di as u8,
                        col: ti as u8,
                        departure_offset_days: dep_off_days,
                        tof_days: cell_tof,
                        transfer_angle_deg: dnu_deg,
                        c3_km2_s2: cell_c3,
                        total_dv_m_s: total,
                    };
                    if best.is_none_or(|b| cell.total_dv_m_s < b.total_dv_m_s) {
                        best = Some(cell);
                    }
                    grid.push(cell);
                }
            }
        }
    }
    let optimal_cell = best.unwrap_or(PorkchopCell {
        row: 4,
        col: 4,
        departure_offset_days: 0.0,
        tof_days,
        transfer_angle_deg,
        c3_km2_s2: c3,
        total_dv_m_s: dv1 + dv2,
    });

    Ok(InterplanetaryTransferEvaluation {
        from,
        to,
        tof_days,
        transfer_angle_deg,
        synodic_period_days,
        hohmann_tof_days,
        v_inf_depart_m_s: v_inf1,
        v_inf_arrive_m_s: v_inf2,
        c3_depart_km2_s2: c3,
        dv_depart_m_s: dv1,
        dv_arrive_m_s: dv2,
        total_dv_m_s: dv1 + dv2,
        lambert_tof_residual_rel: res_rel,
        porkchop_grid: grid,
        optimal_cell,
    })
}
