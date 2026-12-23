//! Flagship Escape-Earth mission (`#103`) and What-If mission series (`#104`)
//! built directly on validated nozzle, mixture, ascent, Redlich-Kwong, and
//! special-relativistic solvers (`#![forbid(unsafe_code)]`, zero external crates).

use crate::ascent::{AtmosphereModel, LaunchVehicleSpec, StageSpec, simulate_multistage_ascent};
use crate::expansions::evaluate_apocalypse_budget;
use crate::mixture::{FlatusMixtureSpec, evaluate_flatus_mixture};
use crate::multiverse::CODATA_C_M_S;
use crate::propulsion::{
    NozzleSpec, STANDARD_GRAVITY_M_S2, UNIVERSAL_GAS_CONSTANT_J_MOL_K, find_gas_species,
    find_orbital_body, redlich_kwong_compressibility, solve_de_laval_nozzle,
};

/// Default human traveler + suit payload mass in kg for Escape-Earth comparisons.
pub const DEFAULT_TRAVELER_MASS_KG: f64 = 70.0;
/// Exact thermochemical definition: 1 kiloton TNT = `4.184e12` J.
pub const KILOTON_TNT_JOULES: f64 = 4.184e12;

/// Input configuration for `mission.escape-earth-by-nozzle/v1` (`#103`).
#[derive(Clone, Debug, PartialEq)]
pub struct EscapeEarthConfig {
    /// Origin body (`"earth"`, `"moon"`, `"mars"`, or `"silt-moonlet"`).
    pub origin: String,
    /// Target goal (`"orbit"` or `"escape"`).
    pub target_mode: String,
    /// Propellant preset (`"air"`, `"flatus-mixture"`, `"h2-rich"`, `"methalox"`, `"ntr-h2"`).
    pub composition: String,
    /// Stagnation chamber temperature `T_0` (K).
    pub source_temperature_k: f64,
    /// Chamber stagnation pressure `P_0` (Pa).
    pub source_pressure_pa: f64,
    /// Exterior back pressure `P_b` (Pa; `0.0` = vacuum expansion).
    pub ambient_pressure_pa: f64,
    /// Nozzle expansion area ratio `A_e / A_t >= 1.0`.
    pub nozzle_area_ratio: f64,
    /// Nozzle throat area `A_t` (m^2).
    pub throat_area_m2: f64,
    /// Payload mass `m_payload` (kg).
    pub payload_mass_kg: f64,
    /// Stage count (`1..=6`).
    pub stages: usize,
    /// Structural mass ratio `epsilon = m_struct / (m_struct + m_prop)` (`(0, 0.5)`).
    pub structural_ratio_eps: f64,
    /// Integration timestep `dt_s` (s) used when running gravity-turn ascent.
    pub dt_s: f64,
    /// Optional Predict-before-Run user guess for total required propellant mass (kg).
    pub predict_mass_kg: Option<f64>,
}

impl Default for EscapeEarthConfig {
    fn default() -> Self {
        Self {
            origin: "earth".to_owned(),
            target_mode: "orbit".to_owned(),
            composition: "flatus-mixture".to_owned(),
            source_temperature_k: 310.0,
            source_pressure_pa: 106_325.0,
            ambient_pressure_pa: 101_325.0,
            nozzle_area_ratio: 4.0,
            throat_area_m2: 1.0e-4,
            payload_mass_kg: DEFAULT_TRAVELER_MASS_KG,
            stages: 1,
            structural_ratio_eps: 0.08,
            dt_s: 0.5,
            predict_mass_kg: None,
        }
    }
}

impl EscapeEarthConfig {
    /// Construct a curated mission variation (`"cold-gas"`, `"vacuum-air"`,
    /// `"h2-rich"`, `"heated-gas"`, `"methalox"`, `"ntr-h2"`, `"lunar"`, `"silt-moonlet"`).
    pub fn from_variant(name: &str) -> Result<Self, String> {
        let base = Self::default();
        match name {
            "cold-gas" | "default" => Ok(base),
            "vacuum-air" => Ok(Self {
                composition: "air".to_owned(),
                source_pressure_pa: 200_000.0,
                ambient_pressure_pa: 0.0,
                ..base
            }),
            "h2-rich" => Ok(Self {
                composition: "h2-rich".to_owned(),
                source_pressure_pa: 200_000.0,
                ambient_pressure_pa: 0.0,
                ..base
            }),
            "heated-gas" => Ok(Self {
                composition: "flatus-mixture".to_owned(),
                source_temperature_k: 1_200.0,
                source_pressure_pa: 1_000_000.0,
                ambient_pressure_pa: 0.0,
                stages: 3,
                ..base
            }),
            "methalox" => Ok(Self {
                composition: "methalox".to_owned(),
                source_temperature_k: 3_400.0,
                source_pressure_pa: 1.0e7,
                ambient_pressure_pa: 101_325.0,
                nozzle_area_ratio: 16.0,
                throat_area_m2: 0.08,
                stages: 2,
                ..base
            }),
            "ntr-h2" => Ok(Self {
                composition: "ntr-h2".to_owned(),
                source_temperature_k: 2_700.0,
                source_pressure_pa: 5.0e6,
                ambient_pressure_pa: 0.0,
                nozzle_area_ratio: 45.0,
                throat_area_m2: 0.06,
                stages: 2,
                ..base
            }),
            "lunar" | "moon" => Ok(Self {
                origin: "moon".to_owned(),
                composition: "h2-rich".to_owned(),
                source_pressure_pa: 200_000.0,
                ambient_pressure_pa: 0.0,
                nozzle_area_ratio: 20.0,
                throat_area_m2: 0.02,
                stages: 2,
                ..base
            }),
            "silt-moonlet" => Ok(Self {
                origin: "silt-moonlet".to_owned(),
                composition: "flatus-mixture".to_owned(),
                source_temperature_k: 310.0,
                source_pressure_pa: 106_325.0,
                ambient_pressure_pa: 0.0,
                nozzle_area_ratio: 1.5,
                throat_area_m2: 1.0e-4,
                stages: 1,
                ..base
            }),
            other => Err(format!(
                "unknown escape-earth preset `{other}`; use cold-gas, vacuum-air, h2-rich, heated-gas, methalox, ntr-h2, lunar, or silt-moonlet"
            )),
        }
    }

    /// Validate all physical bounds.
    pub fn validate(&self) -> Result<(), String> {
        if !self.source_temperature_k.is_finite()
            || !(50.0..=6_000.0).contains(&self.source_temperature_k)
        {
            return Err("source_temperature_k must be finite in [50, 6000] K".to_owned());
        }
        if !self.source_pressure_pa.is_finite()
            || !(100.0..=1.0e9).contains(&self.source_pressure_pa)
        {
            return Err("source_pressure_pa must be finite in [100, 1e9] Pa".to_owned());
        }
        if !self.ambient_pressure_pa.is_finite()
            || !(0.0..self.source_pressure_pa).contains(&self.ambient_pressure_pa)
        {
            return Err(
                "ambient_pressure_pa must be finite in [0, source_pressure_pa) Pa".to_owned(),
            );
        }
        if !self.nozzle_area_ratio.is_finite() || !(1.0..=500.0).contains(&self.nozzle_area_ratio) {
            return Err("nozzle_area_ratio must be finite in [1, 500]".to_owned());
        }
        if !self.throat_area_m2.is_finite() || !(1.0e-8..=100.0).contains(&self.throat_area_m2) {
            return Err("throat_area_m2 must be finite in [1e-8, 100] m^2".to_owned());
        }
        if !self.payload_mass_kg.is_finite() || !(0.01..=1.0e6).contains(&self.payload_mass_kg) {
            return Err("payload_mass_kg must be finite in [0.01, 1e6] kg".to_owned());
        }
        if !(1..=6).contains(&self.stages) {
            return Err("stages must be in 1..=6".to_owned());
        }
        if !self.structural_ratio_eps.is_finite()
            || !(0.005..=0.45).contains(&self.structural_ratio_eps)
        {
            return Err("structural_ratio_eps must be finite in [0.005, 0.45]".to_owned());
        }
        if !self.dt_s.is_finite() || !(1.0e-3..=2.0).contains(&self.dt_s) {
            return Err("dt_s must be finite in [1e-3, 2.0] s".to_owned());
        }
        if let Some(p) = self.predict_mass_kg
            && (!p.is_finite() || p <= 0.0)
        {
            return Err("predict_mass_kg must be finite and > 0".to_owned());
        }
        Ok(())
    }
}

/// Comparison entry on the log-mass / log-energy ladder.
#[derive(Clone, Debug, PartialEq)]
pub struct ComparisonRung {
    /// Human label (`"70 kg human"`, `"Saturn V propellant"`, etc.).
    pub label: &'static str,
    /// Quantity value in the ladder's declared unit (`kg` or `J`).
    pub value: f64,
    /// Source / derivation note.
    pub citation: &'static str,
}

/// Complete verified evaluation for `mission.escape-earth-by-nozzle/v1`.
#[derive(Clone, Debug, PartialEq)]
pub struct EscapeEarthReport {
    /// Model identifier (`"mission.escape-earth-by-nozzle/v1"`).
    pub model_id: &'static str,
    /// Validated request.
    pub config: EscapeEarthConfig,
    /// Composition molar mass (kg/mol).
    pub molar_mass_kg_mol: f64,
    /// Specific gas constant `R` (J/(kg*K)).
    pub gas_constant_j_kg_k: f64,
    /// Heat-capacity ratio `gamma`.
    pub gamma: f64,
    /// Specific isobaric heat `c_p` (J/(kg*K)).
    pub cp_j_kg_k: f64,
    /// Closed-form ideal exhaust speed `sqrt(2*cp*T0*(1 - (pb/p0)^((gamma-1)/gamma)))` (m/s).
    pub ideal_exhaust_speed_m_s: f64,
    /// Ideal specific impulse `ideal_exhaust_speed_m_s / g_0` (s).
    pub ideal_isp_s: f64,
    /// Finite-area-ratio De Laval effective exhaust speed (m/s).
    pub nozzle_ve_m_s: f64,
    /// Nozzle sea-level / ambient thrust at declared `throat_area_m2` (N).
    pub nozzle_thrust_n: f64,
    /// Nozzle propellant mass flow (kg/s).
    pub nozzle_mass_flow_kg_s: f64,
    /// Pad thrust-to-weight ratio `F / (m_payload * g_origin)` before tank mass.
    pub payload_only_twr: f64,
    /// Ideal orbital/escape speed from origin surface plus nominal gravity/drag reserve (m/s).
    pub nominal_delta_v_m_s: f64,
    /// Natural log `delta_v / v_e` of ideal Tsiolkovsky mass ratio `m0/mf`.
    pub ideal_ln_mass_ratio: f64,
    /// Base-10 log `log10(m0/mf)` (stays finite even for `10^44`).
    pub ideal_log10_mass_ratio: f64,
    /// Single-stage structural cutoff `(1 + eps) / eps` (impossible above this mass ratio).
    pub single_stage_cutoff_ratio: f64,
    /// Multi-stage total initial mass / payload mass including structure (`None` if single/N stages impossible).
    pub staged_payload_ratio: Option<f64>,
    /// Required gas mass (kg) (`None` if infeasible or exceeds `1e300` kg).
    pub required_gas_mass_kg: Option<f64>,
    /// Log10 of required gas mass in kg (`log10(m_prop)`).
    pub log10_required_gas_mass_kg: Option<f64>,
    /// Integrated ascent gravity loss (m/s), when gravity-turn ascent ran.
    pub ascent_gravity_loss_m_s: Option<f64>,
    /// Integrated ascent drag loss (m/s), when gravity-turn ascent ran.
    pub ascent_drag_loss_m_s: Option<f64>,
    /// Integrated Max-Q (Pa), when gravity-turn ascent ran.
    pub ascent_max_q_pa: Option<f64>,
    /// Orbit achieved by simulated ascent (`false` on infeasible cases).
    pub ascent_orbit_achieved: bool,
    /// Honest verdict token (`"feasible-ascent"`, `"insufficient-thrust"`, `"structural-staging-impossible"`, `"absurd-mass-ratio"`).
    pub verdict: String,
    /// Cited comparison ladder around the gas mass scale.
    pub comparison_ladder: Vec<ComparisonRung>,
    /// Predict-before-Run error ratio `|log10(pred / actual)|` in decades (when `predict_mass_kg` supplied).
    pub prediction_log10_error: Option<f64>,
    /// Explicit assumptions string naming payload, gas, pressures, temperature, and eps.
    pub assumptions: String,
    /// Explicit simulation nonclaim.
    pub nonclaim: String,
    /// Deadpan read-only caption (identical numerics without it).
    pub humor_caption: String,
}

fn resolve_mission_gas(cfg: &EscapeEarthConfig) -> Result<(f64, f64, f64), String> {
    match cfg.composition.as_str() {
        "air" => Ok((0.028_964_7, 287.052_87, 1.40)),
        "flatus-mixture" | "tomlin" | "suarez" => {
            let mut spec = FlatusMixtureSpec::from_preset_name("tomlin")?;
            spec.temperature_k = cfg.source_temperature_k;
            spec.pressure_pa = cfg.source_pressure_pa;
            spec.relative_humidity = 0.0;
            let st = evaluate_flatus_mixture(&spec)?;
            Ok((
                st.molar_mass_g_mol / 1000.0,
                st.specific_gas_constant_j_kg_k,
                st.gamma,
            ))
        }
        "h2-rich" => {
            // Illustrative hydrogen-rich gas (M = 20 g/mol, gamma = 1.38) giving ~968 m/s vacuum v_e at 310 K.
            let m_mol = 0.020;
            let r_s = UNIVERSAL_GAS_CONSTANT_J_MOL_K / m_mol;
            Ok((m_mol, r_s, 1.38))
        }
        "methalox" => {
            let m_mol = 0.022;
            let r_s = UNIVERSAL_GAS_CONSTANT_J_MOL_K / m_mol;
            Ok((m_mol, r_s, 1.24))
        }
        "ntr-h2" => {
            let h2 = find_gas_species("hydrogen-h2")
                .ok_or_else(|| "missing hydrogen-h2 species".to_owned())?;
            let r_s = UNIVERSAL_GAS_CONSTANT_J_MOL_K / h2.molar_mass_kg_mol;
            Ok((h2.molar_mass_kg_mol, r_s, h2.gamma))
        }
        other => Err(format!(
            "unknown mission composition `{other}`; use air, flatus-mixture, h2-rich, methalox, or ntr-h2"
        )),
    }
}

/// Evaluate `mission.escape-earth-by-nozzle/v1` (#103).
pub fn evaluate_escape_earth(cfg: &EscapeEarthConfig) -> Result<EscapeEarthReport, String> {
    cfg.validate()?;
    let (m_mol, r_s, gamma) = resolve_mission_gas(cfg)?;
    let cp = gamma * r_s / (gamma - 1.0);
    let pr = (cfg.ambient_pressure_pa / cfg.source_pressure_pa).clamp(0.0, 1.0);
    let thermal_frac = if pr == 0.0 {
        1.0
    } else {
        (1.0 - pr.powf((gamma - 1.0) / gamma)).max(0.0)
    };
    let ideal_ve = (2.0 * cp * cfg.source_temperature_k * thermal_frac).sqrt();
    let ideal_isp = ideal_ve / STANDARD_GRAVITY_M_S2;

    let nozzle_spec = NozzleSpec {
        id: "escape-earth-nozzle".to_owned(),
        display_name: "Escape-Earth Propulsion Nozzle".to_owned(),
        gas_id: cfg.composition.clone(),
        molar_mass_kg_mol: m_mol,
        gamma,
        critical_temperature_k: None,
        critical_pressure_pa: None,
        chamber_pressure_pa: cfg.source_pressure_pa,
        chamber_temperature_k: cfg.source_temperature_k,
        ambient_pressure_pa: cfg.ambient_pressure_pa,
        throat_area_m2: cfg.throat_area_m2,
        area_ratio: cfg.nozzle_area_ratio,
    };
    let nozzle_eval = solve_de_laval_nozzle(&nozzle_spec)?;

    let body = find_orbital_body(&cfg.origin).ok_or_else(|| {
        format!(
            "unknown origin `{}`; use earth, moon, mars, or silt-moonlet",
            cfg.origin
        )
    })?;
    let g_surf = body.mu_m3_s2 / (body.radius_m * body.radius_m);
    let atmo = match body.id.as_str() {
        "earth" => AtmosphereModel::EarthIsa1976,
        "mars" => AtmosphereModel::MarsExponential,
        _ => AtmosphereModel::Vacuum,
    };
    let target_alt_m = if body.id == "earth" {
        200_000.0
    } else {
        body.default_low_alt_m
    };
    let min_safe_pe_m = if body.id == "earth" {
        120_000.0
    } else {
        target_alt_m * 0.5
    };
    let v_orbit = (body.mu_m3_s2 / (body.radius_m + target_alt_m)).sqrt();
    let base_dv = match cfg.target_mode.as_str() {
        "orbit" => {
            if body.id == "earth" {
                v_orbit + 3_200.0 // nominal ~11.0 km/s LEO design budget covering gravity+drag+pressure losses
            } else {
                v_orbit * 1.15
            }
        }
        "escape" => {
            let v_esc = (2.0 * body.mu_m3_s2 / body.radius_m).sqrt();
            if body.id == "earth" {
                v_esc + 3_200.0
            } else {
                v_esc * 1.1
            }
        }
        other => {
            return Err(format!(
                "unknown target_mode `{other}`; use orbit or escape"
            ));
        }
    };

    // Run actual multistage gravity-turn ascent simulation when stage mass ratio is structurally possible.
    let n_stages = cfg.stages.min(3);
    let ve_vac = (2.0 * cp * cfg.source_temperature_k).sqrt();
    let isp_vac_upper = ve_vac / STANDARD_GRAVITY_M_S2;
    let ve_for_sizing =
        (0.35 * nozzle_eval.effective_exhaust_velocity_m_s.max(ideal_ve) + 0.65 * ve_vac).max(1.0);
    let per_stage_dv = base_dv / (n_stages as f64);
    let single_stage_cutoff = (1.0 + cfg.structural_ratio_eps) / cfg.structural_ratio_eps;
    let mr_stage = (per_stage_dv / ve_for_sizing).exp();

    let payload_only_twr = nozzle_eval.thrust_n / (cfg.payload_mass_kg * g_surf);

    let (ascent_gravity_loss, ascent_drag_loss, ascent_max_q, ascent_orbit) =
        if mr_stage.is_finite() && mr_stage < 0.92 * single_stage_cutoff {
            // Back-calculate bottom-up Tsiolkovsky stages using user eps and dt_s
            let mut m_above = cfg.payload_mass_kg;
            let mut stages_vec = Vec::with_capacity(n_stages);
            for idx in 0..n_stages {
                let stage_isp_vac = if idx == 0 {
                    isp_vac_upper
                } else {
                    0.5 * (ideal_isp.max(nozzle_eval.specific_impulse_s) + isp_vac_upper)
                };
                let stage_r = (per_stage_dv / (stage_isp_vac * STANDARD_GRAVITY_M_S2)).exp();
                if stage_r >= 0.98 * single_stage_cutoff {
                    break;
                }
                let denom = (1.0 - stage_r * cfg.structural_ratio_eps).max(1.0e-6);
                let m_prop = (m_above * (stage_r - 1.0) * (1.0 - cfg.structural_ratio_eps) / denom)
                    .max(1e-4);
                let m_struct = (m_prop * cfg.structural_ratio_eps
                    / (1.0 - cfg.structural_ratio_eps))
                    .max(1e-4);
                let total_below = m_above + m_prop + m_struct;
                let twr_target = if idx + 1 == n_stages { 1.45 } else { 1.05 };
                let f_stage = total_below * g_surf * twr_target;
                let ref_area = if body.id == "earth" {
                    (0.002 * total_below.powf(0.6)).clamp(0.05, 12.0)
                } else {
                    0.12
                };
                stages_vec.push(StageSpec {
                    name: format!("Stage {}", n_stages - idx),
                    dry_mass_kg: m_struct,
                    propellant_mass_kg: m_prop,
                    thrust_vac_n: f_stage,
                    isp_sl_s: nozzle_eval
                        .specific_impulse_s
                        .max(ideal_isp * 0.85)
                        .clamp(1.0, stage_isp_vac),
                    isp_vac_s: stage_isp_vac.max(1.0),
                    reference_area_m2: ref_area,
                    cd_subsonic: 0.25,
                });
                m_above = total_below;
            }
            if stages_vec.len() == n_stages {
                stages_vec.reverse();
                let vspec = LaunchVehicleSpec {
                    id: format!("escape-{}-{}", body.id, cfg.composition),
                    display_name: "Escape Mission Launch Profile".to_owned(),
                    body_id: body.id.clone(),
                    mu_m3_s2: body.mu_m3_s2,
                    radius_m: body.radius_m,
                    atmosphere: atmo,
                    payload_mass_kg: cfg.payload_mass_kg,
                    stages: stages_vec,
                    target_altitude_m: target_alt_m,
                    pitchover_altitude_m: if body.id == "earth" { 1_000.0 } else { 2.0 },
                    pitch_kick_deg: 9.0,
                    min_safe_periapsis_m: min_safe_pe_m,
                    dt_s: cfg.dt_s,
                };
                if let Ok(ev) = simulate_multistage_ascent(&vspec) {
                    (
                        Some(ev.gravity_loss_m_s),
                        Some(ev.drag_loss_m_s),
                        Some(ev.max_q_pa),
                        ev.orbit_achieved,
                    )
                } else {
                    (None, None, None, false)
                }
            } else {
                (None, None, None, false)
            }
        } else {
            (None, None, None, false)
        };

    let nominal_dv = if let (Some(gl), Some(dl)) = (ascent_gravity_loss, ascent_drag_loss) {
        let base_grav = v_orbit;
        if cfg.target_mode == "escape" {
            (2.0 * body.mu_m3_s2 / body.radius_m).sqrt() + gl + dl
        } else {
            base_grav + gl + dl
        }
    } else {
        base_dv
    };

    let ln_mr = nominal_dv / ideal_ve.max(1e-6);
    let log10_mr = ln_mr / std::f64::consts::LN_10;

    // Exact propellant requirement when structure-free Tsiolkovsky is representable,
    // and multi-stage mass ratio when structurally feasible.
    let (staged_payload_ratio, req_mass, log10_mass) = if log10_mr > 290.0 {
        (None, None, Some(log10_mr + cfg.payload_mass_kg.log10()))
    } else {
        let mr_total = ln_mr.exp();
        let ideal_prop = cfg.payload_mass_kg * (mr_total - 1.0);
        let stage_r = (ln_mr / (cfg.stages as f64)).exp();
        if stage_r < 0.999 * single_stage_cutoff {
            let single_factor =
                (stage_r - 1.0) / (1.0 - cfg.structural_ratio_eps * stage_r).max(1.0e-12);
            let m0_over_mpay = (1.0 + single_factor).powi(cfg.stages as i32);
            let prop_with_struct =
                cfg.payload_mass_kg * (m0_over_mpay - 1.0) * (1.0 - cfg.structural_ratio_eps);
            (
                Some(m0_over_mpay),
                Some(prop_with_struct),
                Some(prop_with_struct.max(1e-30).log10()),
            )
        } else {
            (None, Some(ideal_prop), Some(ideal_prop.max(1e-30).log10()))
        }
    };

    let verdict = if payload_only_twr <= 1.0 {
        "insufficient-thrust".to_owned()
    } else if mr_stage >= single_stage_cutoff && cfg.stages == 1 {
        "single-stage-impossible".to_owned()
    } else if staged_payload_ratio.is_none() || log10_mr > 6.0 {
        "absurd-mass-ratio".to_owned()
    } else if ascent_orbit {
        "feasible-ascent".to_owned()
    } else {
        "suborbital-or-high-cost".to_owned()
    };

    let ladder = vec![
        ComparisonRung {
            label: "Standard 100 mL reference puff (~0.12 g air)",
            value: 1.2e-4,
            citation: "F.A.R.T. Lab Reference Enclosure ref:rp1:v1",
        },
        ComparisonRung {
            label: "Abstract traveler payload mass",
            value: DEFAULT_TRAVELER_MASS_KG,
            citation: "Issue #103 baseline payload specification",
        },
        ComparisonRung {
            label: "Saturn V liftoff propellant (~2.6e6 kg)",
            value: 2.6e6,
            citation: "NASA Saturn V Flight Manual (reference scale)",
        },
        ComparisonRung {
            label: "Earth ocean mass (~1.4e21 kg)",
            value: 1.4e21,
            citation: "NOAA ocean volume order of magnitude",
        },
        ComparisonRung {
            label: "Solar mass (~1.989e30 kg)",
            value: 1.989e30,
            citation: "IAU nominal solar mass parameter",
        },
    ];

    let prediction_log10_error = cfg
        .predict_mass_kg
        .zip(log10_mass)
        .map(|(pred, act_log10)| (pred.log10() - act_log10).abs());

    let assumptions = format!(
        "payload={:.2} kg, composition={}, T0={:.1} K, P0={:.0} Pa, Pb={:.0} Pa, area_ratio={:.2}, stages={}, structural_eps={:.3}, origin={}",
        cfg.payload_mass_kg,
        cfg.composition,
        cfg.source_temperature_k,
        cfg.source_pressure_pa,
        cfg.ambient_pressure_pa,
        cfg.nozzle_area_ratio,
        cfg.stages,
        cfg.structural_ratio_eps,
        body.id
    );
    let humor_caption = match verdict.as_str() {
        "insufficient-thrust" => format!(
            "Pad thrust ({:.3} N) does not clear gravity ({:.1} N). The launch readiness board has adjourned to a lower-gravity moonlet.",
            nozzle_eval.thrust_n,
            cfg.payload_mass_kg * g_surf
        ),
        "feasible-ascent" => "Orbital insertion computed cleanly; invoicing departments still reviewing propellant requisition.".to_owned(),
        _ => format!(
            "Ideal mass ratio exceeds 10^{:.1}; even multi-stage aluminum tanks decline the structural bill.",
            log10_mr
        ),
    };

    Ok(EscapeEarthReport {
        model_id: "mission.escape-earth-by-nozzle/v1",
        config: cfg.clone(),
        molar_mass_kg_mol: m_mol,
        gas_constant_j_kg_k: r_s,
        gamma,
        cp_j_kg_k: cp,
        ideal_exhaust_speed_m_s: ideal_ve,
        ideal_isp_s: ideal_isp,
        nozzle_ve_m_s: nozzle_eval.effective_exhaust_velocity_m_s,
        nozzle_thrust_n: nozzle_eval.thrust_n,
        nozzle_mass_flow_kg_s: nozzle_eval.mass_flow_kg_s,
        payload_only_twr,
        nominal_delta_v_m_s: nominal_dv,
        ideal_ln_mass_ratio: ln_mr,
        ideal_log10_mass_ratio: log10_mr,
        single_stage_cutoff_ratio: single_stage_cutoff,
        staged_payload_ratio,
        required_gas_mass_kg: req_mass,
        log10_required_gas_mass_kg: log10_mass,
        ascent_gravity_loss_m_s: ascent_gravity_loss,
        ascent_drag_loss_m_s: ascent_drag_loss,
        ascent_max_q_pa: ascent_max_q,
        ascent_orbit_achieved: ascent_orbit,
        verdict,
        comparison_ladder: ladder,
        prediction_log10_error,
        assumptions,
        nonclaim: "Idealized cold-gas/propulsion and point-mass ascent study; not flight-certified launch guidance or empirical biomedical measurement.".to_owned(),
        humor_caption,
    })
}

/// Request for `mission.containment-limit/v1` (#104 Mission 1).
#[derive(Clone, Debug, PartialEq)]
pub struct ContainmentRequest {
    /// Internal gauge overpressure `p` (Pa).
    pub internal_pressure_pa: f64,
    /// Vessel cylinder inner radius `r` (m).
    pub radius_m: f64,
    /// Wall thickness `t` (m; must satisfy `t/r <= 0.1` thin-wall domain).
    pub thickness_m: f64,
    /// Material ultimate/yield hoop stress threshold `sigma_ult` (Pa).
    pub failure_stress_pa: f64,
    /// Optional order-of-magnitude guess of hoop stress (Pa).
    pub predict_stress_pa: Option<f64>,
}

impl Default for ContainmentRequest {
    fn default() -> Self {
        Self {
            internal_pressure_pa: 25_000.0,
            radius_m: 0.025,
            thickness_m: 0.002,
            failure_stress_pa: 5.0e5,
            predict_stress_pa: None,
        }
    }
}

/// Verified thin-wall containment report (`mission.containment-limit/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct ContainmentReport {
    /// Model ID (`"mission.containment-limit/v1"`).
    pub model_id: &'static str,
    /// Hoop (circumferential) stress `sigma_hoop = p * r / t` (Pa).
    pub hoop_stress_pa: f64,
    /// Axial / spherical-cap stress `sigma_axial = p * r / (2 * t)` (Pa).
    pub axial_stress_pa: f64,
    /// Critical burst internal overpressure `p_burst = failure_stress * t / r` (Pa).
    pub burst_overpressure_pa: f64,
    /// Safety factor `failure_stress_pa / hoop_stress_pa`.
    pub safety_factor: f64,
    /// Abstract containment verdict (`"containment-within-limit"` or `"containment-limit-exceeded"`).
    pub verdict: &'static str,
    /// Log10 prediction error against `predict_stress_pa`.
    pub prediction_log10_error: Option<f64>,
    /// Cited engineering comparison points.
    pub comparison_ladder: Vec<ComparisonRung>,
    /// Explicit nonclaim & thick-wall boundary notice.
    pub nonclaim: String,
    /// Deadpan read-only caption.
    pub humor_caption: String,
}

/// Evaluate thin-wall cylindrical/spherical vessel containment stress (`#104`).
pub fn evaluate_containment_limit(req: &ContainmentRequest) -> Result<ContainmentReport, String> {
    if !req.internal_pressure_pa.is_finite() || req.internal_pressure_pa < 0.0 {
        return Err("internal_pressure_pa must be finite and >= 0".to_owned());
    }
    if !req.radius_m.is_finite() || req.radius_m <= 0.0 {
        return Err("radius_m must be finite and > 0".to_owned());
    }
    if !req.thickness_m.is_finite() || req.thickness_m <= 0.0 {
        return Err("thickness_m must be finite and > 0".to_owned());
    }
    if !req.failure_stress_pa.is_finite() || req.failure_stress_pa <= 0.0 {
        return Err("failure_stress_pa must be finite and > 0".to_owned());
    }
    if req.thickness_m / req.radius_m > 0.1 {
        return Err(format!(
            "thin-wall hoop approximation refused for t/r={:.3} > 0.1; thick-wall Lame stress theory required",
            req.thickness_m / req.radius_m
        ));
    }
    let hoop = req.internal_pressure_pa * req.radius_m / req.thickness_m;
    let axial = 0.5 * hoop;
    let burst_p = req.failure_stress_pa * req.thickness_m / req.radius_m;
    let sf = if hoop > 0.0 {
        req.failure_stress_pa / hoop
    } else {
        f64::INFINITY
    };
    let verdict = if hoop <= req.failure_stress_pa {
        "containment-within-limit"
    } else {
        "containment-limit-exceeded"
    };
    let pred_err = req
        .predict_stress_pa
        .filter(|p| p.is_finite() && *p > 0.0)
        .map(|p| (p.log10() - hoop.max(1e-12).log10()).abs());

    Ok(ContainmentReport {
        model_id: "mission.containment-limit/v1",
        hoop_stress_pa: hoop,
        axial_stress_pa: axial,
        burst_overpressure_pa: burst_p,
        safety_factor: sf,
        verdict,
        prediction_log10_error: pred_err,
        comparison_ladder: vec![
            ComparisonRung {
                label: "NASA vacuum-exposure summary (skin/circulation contain ~1 atm)",
                value: 101_325.0,
                citation: "NASA Imagine the Universe: Humans in Vacuum Q&A",
            },
            ComparisonRung {
                label: "Aluminum soda can internal burst (~620 kPa gauge scale)",
                value: 6.2e5,
                citation: "Standard thin-wall aluminum can benchmark",
            },
            ComparisonRung {
                label: "Spaceflight COPV tank liner yield stress (~3e8 Pa)",
                value: 3.0e8,
                citation: "Aerospace thin-wall propellant tank alloy scale",
            },
        ],
        nonclaim: "Abstract thin-wall pressure-vessel mechanics only; never calibrated as biological tissue burst prediction.".to_owned(),
        humor_caption: if verdict == "containment-within-limit" {
            "Container seam integrity holds; aerospace tank safety inspector signs off reluctantly.".to_owned()
        } else {
            "Containment gauge exceeded! Recommend thicker pressure shell or lower chamber ambition.".to_owned()
        },
    })
}

/// Request for `mission.fifteen-kiloton-gap/v1` (#104 Mission 2).
#[derive(Clone, Debug, PartialEq)]
pub struct FifteenKilotonRequest {
    /// Reservoir volume `V_0` (m^3).
    pub volume_m3: f64,
    /// Gauge overpressure `dp = p_0 - p_amb` (Pa).
    pub overpressure_pa: f64,
    /// Exterior ambient pressure `p_amb` (Pa).
    pub ambient_pressure_pa: f64,
    /// Gas temperature `T` (K).
    pub temperature_k: f64,
    /// Yield target in kilotons TNT (`15.0` default = `6.276e13 J`).
    pub target_kilotons: f64,
    /// Optional user order-of-magnitude guess of expansion work (J).
    pub predict_energy_j: Option<f64>,
}

impl Default for FifteenKilotonRequest {
    fn default() -> Self {
        Self {
            volume_m3: 1.0e-4, // 100 mL
            overpressure_pa: 1_000.0,
            ambient_pressure_pa: 101_325.0,
            temperature_k: 310.0,
            target_kilotons: 15.0,
            predict_energy_j: None,
        }
    }
}

/// Verified stored expansion exergy comparison (`mission.fifteen-kiloton-gap/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct FifteenKilotonReport {
    /// Model ID (`"mission.fifteen-kiloton-gap/v1"`).
    pub model_id: &'static str,
    /// Isothermal expansion availability `W = p0*V0*ln(p0/pb) - (p0-pb)*V0` (J).
    pub expansion_work_j: f64,
    /// Target TNT energy (`target_kilotons * 4.184e12` J).
    pub target_energy_j: f64,
    /// Gap `log10(target_energy_j / expansion_work_j)` in decades (~17 for 100 mL @ 1 kPa vs 15 kt).
    pub gap_decades: f64,
    /// Required gas volume at 300 bar (30 MPa) to store `target_energy_j` ideally (m^3).
    pub volume_needed_at_300bar_m3: f64,
    /// Redlich-Kwong compressibility factor `Z` at source pressure/temperature (dry N2 reference).
    pub redlich_kwong_z: f64,
    /// Verdict (`"ideal-gas-domain"` or `"ideal-gas-refused-real-gas-departure"`).
    pub verdict: &'static str,
    /// Log10 prediction error against `predict_energy_j`.
    pub prediction_log10_error: Option<f64>,
    /// Cited comparison points.
    pub comparison_ladder: Vec<ComparisonRung>,
    /// Explicit nonclaim.
    pub nonclaim: String,
    /// Deadpan read-only caption.
    pub humor_caption: String,
}

/// Evaluate the stored expansion work vs 15 kt TNT energy gap (`#104`).
pub fn evaluate_fifteen_kiloton_gap(
    req: &FifteenKilotonRequest,
) -> Result<FifteenKilotonReport, String> {
    if !req.volume_m3.is_finite() || req.volume_m3 <= 0.0 {
        return Err("volume_m3 must be finite and > 0".to_owned());
    }
    if !req.overpressure_pa.is_finite() || req.overpressure_pa <= 0.0 {
        return Err("overpressure_pa must be finite and > 0".to_owned());
    }
    if !req.ambient_pressure_pa.is_finite() || req.ambient_pressure_pa <= 0.0 {
        return Err("ambient_pressure_pa must be finite and > 0".to_owned());
    }
    if !req.temperature_k.is_finite() || req.temperature_k < 50.0 {
        return Err("temperature_k must be finite and >= 50 K".to_owned());
    }
    if !req.target_kilotons.is_finite() || req.target_kilotons <= 0.0 {
        return Err("target_kilotons must be finite and > 0".to_owned());
    }
    let p0 = req.ambient_pressure_pa + req.overpressure_pa;
    let pb = req.ambient_pressure_pa;
    // Exact isothermal Helmholtz/exergy work against constant ambient pb:
    // W = p0*V0*ln(p0/pb) - (p0 - pb)*V0  (equals 0.5*dp^2*V0/pb to second order!)
    let work = p0 * req.volume_m3 * (p0 / pb).ln() - req.overpressure_pa * req.volume_m3;
    let target_j = req.target_kilotons * KILOTON_TNT_JOULES;
    let gap = (target_j / work.max(1e-30)).log10();

    // Volume at 300 bar (3e7 Pa) relative to 1 atm (101,325 Pa):
    let p_300bar = 3.0e7_f64;
    let w_per_m3_300bar = p_300bar * (p_300bar / pb).ln() - (p_300bar - pb);
    let vol_300bar = target_j / w_per_m3_300bar;

    // Redlich-Kwong compressibility check on N2 reference (Tc=126.19, Pc=3.3958 MPa)
    let rk = redlich_kwong_compressibility(req.temperature_k, p0, 126.19, 3_395_800.0)?;
    let z = rk.compressibility_z;
    if (z - 1.0).abs() > 0.15 {
        return Err(format!(
            "ideal-gas expansion work refused at P0={:.2e} Pa: Redlich-Kwong Z={z:.3} departs > 15% from unity",
            p0
        ));
    }

    let pred_err = req
        .predict_energy_j
        .filter(|p| p.is_finite() && *p > 0.0)
        .map(|p| (p.log10() - work.max(1e-30).log10()).abs());

    Ok(FifteenKilotonReport {
        model_id: "mission.fifteen-kiloton-gap/v1",
        expansion_work_j: work,
        target_energy_j: target_j,
        gap_decades: gap,
        volume_needed_at_300bar_m3: vol_300bar,
        redlich_kwong_z: z,
        verdict: "ideal-gas-domain",
        prediction_log10_error: pred_err,
        comparison_ladder: vec![
            ComparisonRung {
                label: "Isothermal expansion work of this chamber",
                value: work,
                citation: "Closed-form ideal availability p0*V0*ln(p0/pb) - (p0-pb)*V0",
            },
            ComparisonRung {
                label: "Apple lifted 1 metre (~1 J)",
                value: 1.0,
                citation: "Classical 100 g mass against 9.81 m/s^2",
            },
            ComparisonRung {
                label: "Target kiloton-class yield",
                value: target_j,
                citation: "Exact 1 kt TNT = 4.184e12 J definition",
            },
        ],
        nonclaim: "Thermodynamic reversible-work upper bound; real orifices lose energy to friction and mixing.".to_owned(),
        humor_caption: format!(
            "You are {:.1} orders of magnitude short of 15 kt—roughly {} Olympic pools at 300 bar to make up the gap.",
            gap,
            (vol_300bar / 2_500.0).round()
        ),
    })
}

/// Request for `mission.planet-binding-budget/v1` (#104 Mission 3).
#[derive(Clone, Debug, PartialEq)]
pub struct PlanetBindingRequest {
    /// Target gravitational body tier (`"earth"`, `"moon"`, `"silt-moonlet"`, or `"laboratory"`).
    pub target_body: String,
    /// Released gas mass `m` (kg; default `1.2e-4` = 0.12 g).
    pub gas_mass_kg: f64,
    /// Optional Newtonian exit speed guess (m/s) — refused if superluminal.
    pub newtonian_exit_speed_m_s: Option<f64>,
}

impl Default for PlanetBindingRequest {
    fn default() -> Self {
        Self {
            target_body: "earth".to_owned(),
            gas_mass_kg: 1.2e-4,
            newtonian_exit_speed_m_s: None,
        }
    }
}

/// Verified binding-energy + relativistic budget (`mission.planet-binding-budget/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct PlanetBindingReport {
    /// Model ID (`"mission.planet-binding-budget/v1"`).
    pub model_id: &'static str,
    /// Target binding energy `U` (J).
    pub binding_energy_j: f64,
    /// Naive Newtonian speed `sqrt(2 U / m)` (m/s).
    pub naive_newtonian_speed_m_s: f64,
    /// Ratio `v_newton / c`.
    pub newtonian_beta_ratio: f64,
    /// Exact relativistic Lorentz factor `gamma = 1 + U / (m * c^2)`.
    pub required_lorentz_gamma: f64,
    /// Ordinary puff kinetic energy (J) at 30 m/s for comparison.
    pub ordinary_kinetic_energy_j: f64,
    /// Log10 ratio `log10(U / ordinary_ke)`.
    pub gap_decades: f64,
    /// Verdict (`"relativistic-required"` or `"subrelativistic-budget"`).
    pub verdict: &'static str,
    /// Cited comparison ladder.
    pub comparison_ladder: Vec<ComparisonRung>,
    /// Explicit nonclaim.
    pub nonclaim: String,
    /// Deadpan read-only caption.
    pub humor_caption: String,
}

/// Evaluate gravitational binding budget and Newtonian refusal (`#104`).
pub fn evaluate_planet_binding_budget(
    req: &PlanetBindingRequest,
) -> Result<PlanetBindingReport, String> {
    if !req.gas_mass_kg.is_finite() || req.gas_mass_kg <= 0.0 {
        return Err("gas_mass_kg must be finite and > 0".to_owned());
    }
    if let Some(v) = req.newtonian_exit_speed_m_s {
        if !v.is_finite() || v <= 0.0 {
            return Err("newtonian_exit_speed_m_s must be finite and > 0".to_owned());
        }
        if v >= CODATA_C_M_S {
            return Err(format!(
                "Newtonian exit speed v={v:.3e} m/s >= c ({CODATA_C_M_S:.3e} m/s) refused; special-relativistic pack required"
            ));
        }
    }

    let u_j = match req.target_body.as_str() {
        "earth" => evaluate_apocalypse_budget("planetary", 1.0)?.target_binding_energy_j,
        "laboratory" => evaluate_apocalypse_budget("laboratory", 1.0)?.target_binding_energy_j,
        "moon" => {
            // (3/5) G M^2 / R for Moon (M = 7.342e22 kg, R = 1.7374e6 m)
            0.6 * 6.67430e-11 * (7.342e22_f64).powi(2) / 1.7374e6
        }
        "silt-moonlet" => {
            // (3/5) mu * M / R with mu = 1e-3, M = mu / G, R = 10 m
            let g_grav = 6.67430e-11;
            let m = 1.0e-3 / g_grav;
            0.6 * 1.0e-3 * m / 10.0
        }
        other => {
            return Err(format!(
                "unknown target_body `{other}`; use earth, moon, silt-moonlet, or laboratory"
            ));
        }
    };

    let v_newt = (2.0 * u_j / req.gas_mass_kg).sqrt();
    let beta_newt = v_newt / CODATA_C_M_S;
    let rest_energy = req.gas_mass_kg * CODATA_C_M_S * CODATA_C_M_S;
    let gamma_rel = 1.0 + u_j / rest_energy;
    let ord_ke = 0.5 * req.gas_mass_kg * 30.0 * 30.0;
    let gap = (u_j / ord_ke.max(1e-30)).log10();
    let verdict = if beta_newt >= 0.1 {
        "relativistic-required"
    } else {
        "subrelativistic-budget"
    };

    Ok(PlanetBindingReport {
        model_id: "mission.planet-binding-budget/v1",
        binding_energy_j: u_j,
        naive_newtonian_speed_m_s: v_newt,
        newtonian_beta_ratio: beta_newt,
        required_lorentz_gamma: gamma_rel,
        ordinary_kinetic_energy_j: ord_ke,
        gap_decades: gap,
        verdict,
        comparison_ladder: vec![
            ComparisonRung {
                label: "0.12 g puff kinetic energy at 30 m/s",
                value: ord_ke,
                citation: "0.5 * m * v^2 at reference exit speed",
            },
            ComparisonRung {
                label: "Target uniform-sphere gravitational binding energy U",
                value: u_j,
                citation: "expansions.rs: U = (3/5) G M^2 / R",
            },
        ],
        nonclaim: "First-order binding energy ratio only; no weapon, breakup, or relativistic plume hydrodynamical claim.".to_owned(),
        humor_caption: if beta_newt >= 1.0 {
            format!(
                "Galilean physics returned {:.2e}x the speed of light and filed an ethics grievance. Lorentz gamma {:.2e} required.",
                beta_newt, gamma_rel
            )
        } else {
            format!(
                "Binding gap {:.1} decades; subrelativistic but still firmly beyond the reference nozzle.",
                gap
            )
        },
    })
}
