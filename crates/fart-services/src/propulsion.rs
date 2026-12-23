//! Aerospace De Laval nozzle, Redlich-Kwong real-gas compressibility, and
//! Tsiolkovsky / Hohmann orbital propulsion JSON services.

use fart_core::ascent::{
    AU_M, AscentEvaluation, InterplanetaryTransferEvaluation, builtin_launch_vehicles,
    builtin_planets, evaluate_interplanetary_transfer, find_launch_vehicle, find_planet,
    simulate_multistage_ascent,
};
use fart_core::propulsion::{
    NozzleEvaluation, NozzleSpec, OrbitalMissionEvaluation, OrbitalMissionSpec, RealGasAudit,
    builtin_gas_species, builtin_nozzle_scenarios, builtin_orbital_bodies,
    evaluate_orbital_mission, find_gas_species, find_nozzle_scenario,
    redlich_kwong_compressibility, solve_de_laval_nozzle,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::profiles::sanitize_token;
use fart_core::realgas::{
    find_real_gas_species, peng_robinson_state, solve_coupled_realgas_nozzle,
};

/// Schema for `fart propulsion list`.
pub const PROPULSION_LIST_SCHEMA: &str = "fart.propulsion-list/v1";
/// Schema for `fart propulsion nozzle`.
pub const PROPULSION_NOZZLE_SCHEMA: &str = "fart.propulsion-nozzle/v1";
/// Schema for `fart propulsion mission`.
pub const PROPULSION_MISSION_SCHEMA: &str = "fart.propulsion-mission/v1";
/// Schema for `fart propulsion realgas`.
pub const PROPULSION_REALGAS_SCHEMA: &str = "fart.propulsion-realgas/v1";
/// Schema for `fart propulsion launch`.
pub const PROPULSION_LAUNCH_SCHEMA: &str = "fart.propulsion-launch/v1";
/// Schema for `fart propulsion transfer`.
pub const PROPULSION_TRANSFER_SCHEMA: &str = "fart.propulsion-transfer/v1";
/// Schema for `fart propulsion sweep`.
pub const PROPULSION_NOZZLE_SWEEP_SCHEMA: &str = "fart.propulsion-nozzle-sweep/v1";

/// Optional numeric overrides over a curated De Laval nozzle scenario.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NozzleOverrides {
    /// Override gas species from built-in catalog.
    pub gas_id: Option<String>,
    /// Override chamber stagnation pressure `P_0` (Pa).
    pub chamber_pressure_pa: Option<f64>,
    /// Override chamber stagnation temperature `T_0` (K).
    pub chamber_temperature_k: Option<f64>,
    /// Override exterior ambient pressure `P_b` (Pa, 0 for vacuum).
    pub ambient_pressure_pa: Option<f64>,
    /// Override throat area `A_t` (m^2).
    pub throat_area_m2: Option<f64>,
    /// Override nozzle expansion ratio `A_e / A_t >= 1`.
    pub area_ratio: Option<f64>,
    /// Override molar mass (kg/mol).
    pub molar_mass_kg_mol: Option<f64>,
    /// Override heat-capacity ratio `gamma`.
    pub gamma: Option<f64>,
}

impl NozzleOverrides {
    /// True if any override is set.
    pub fn any_set(&self) -> bool {
        self.gas_id.is_some()
            || self.chamber_pressure_pa.is_some()
            || self.chamber_temperature_k.is_some()
            || self.ambient_pressure_pa.is_some()
            || self.throat_area_m2.is_some()
            || self.area_ratio.is_some()
            || self.molar_mass_kg_mol.is_some()
            || self.gamma.is_some()
    }

    /// Apply overrides to a baseline `NozzleSpec`.
    pub fn apply_to(&self, base: &NozzleSpec) -> Result<NozzleSpec, String> {
        let mut out = base.clone();
        if let Some(ref gid) = self.gas_id {
            let sp = find_gas_species(gid).ok_or_else(|| {
                format!(
                    "unknown gas species '{}'; run `fart propulsion list`",
                    sanitize_token(gid)
                )
            })?;
            out.gas_id = sp.id;
            out.molar_mass_kg_mol = sp.molar_mass_kg_mol;
            out.gamma = sp.gamma;
            out.critical_temperature_k = Some(sp.critical_temperature_k);
            out.critical_pressure_pa = Some(sp.critical_pressure_pa);
        }
        if let Some(v) = self.chamber_pressure_pa {
            out.chamber_pressure_pa = v;
        }
        if let Some(v) = self.chamber_temperature_k {
            out.chamber_temperature_k = v;
        }
        if let Some(v) = self.ambient_pressure_pa {
            out.ambient_pressure_pa = v;
        }
        if let Some(v) = self.throat_area_m2 {
            out.throat_area_m2 = v;
        }
        if let Some(v) = self.area_ratio {
            out.area_ratio = v;
        }
        if let Some(v) = self.molar_mass_kg_mol {
            out.molar_mass_kg_mol = v;
            out.critical_temperature_k = None;
            out.critical_pressure_pa = None;
            out.gas_id = "custom".to_owned();
        }
        if let Some(v) = self.gamma {
            out.gamma = v;
        }
        if self.any_set() {
            out.display_name = format!("{} (Custom)", out.display_name);
        }
        Ok(out)
    }
}

fn ensure_finite_all(label: &str, values: &[f64]) -> Result<(), String> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(format!(
            "refusing to sign non-finite floating-point value in {label}"
        ))
    }
}

fn ensure_finite_real_gas(rg: &RealGasAudit) -> Result<(), String> {
    ensure_finite_all(
        "real_gas_audit",
        &[
            rg.compressibility_z,
            rg.ideal_departure_pct,
            rg.reduced_temperature,
            rg.reduced_pressure,
            rg.cubic_residual,
        ],
    )
}

fn canonical_sha256(val: &Value) -> Result<String, String> {
    let bytes = serde_json_canonicalizer::to_vec(val)
        .map_err(|e| format!("failed to canonicalize propulsion JSON: {e}"))?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn real_gas_json(rg: &RealGasAudit) -> Value {
    json!({
        "eos": "redlich-kwong-1949",
        "compressibility_z": rg.compressibility_z,
        "ideal_departure_pct": rg.ideal_departure_pct,
        "reduced_temperature": rg.reduced_temperature,
        "reduced_pressure": rg.reduced_pressure,
        "cubic_residual": rg.cubic_residual,
        "real_gas_warning": rg.real_gas_warning,
        "regime_note": rg.regime_note
    })
}

fn nozzle_eval_value(ev: &NozzleEvaluation) -> Result<Value, String> {
    ensure_finite_all(
        "nozzle_evaluation",
        &[
            ev.spec.molar_mass_kg_mol,
            ev.spec.gamma,
            ev.spec.chamber_pressure_pa,
            ev.spec.chamber_temperature_k,
            ev.spec.ambient_pressure_pa,
            ev.spec.throat_area_m2,
            ev.spec.area_ratio,
            ev.specific_gas_constant_j_kg_k,
            ev.chamber_sound_speed_m_s,
            ev.throat_mach,
            ev.exit_mach,
            ev.design_exit_mach,
            ev.design_exit_pressure_pa,
            ev.subsonic_choke_pressure_pa,
            ev.exit_shock_pressure_pa,
            ev.exit_pressure_pa,
            ev.exit_temperature_k,
            ev.exit_velocity_m_s,
            ev.mass_flow_kg_s,
            ev.thrust_n,
            ev.momentum_thrust_n,
            ev.pressure_thrust_n,
            ev.effective_exhaust_velocity_m_s,
            ev.specific_impulse_s,
            ev.characteristic_velocity_c_star_m_s,
            ev.thrust_coefficient_cf,
            ev.mass_continuity_residual_rel,
            ev.entropy_jump_over_r,
        ],
    )?;
    if let Some(ref rg) = ev.real_gas_chamber {
        ensure_finite_real_gas(rg)?;
    }
    if let Some(ar) = ev.shock_area_ratio {
        ensure_finite_all("nozzle_shock_area_ratio", &[ar])?;
    }
    if let Some(s) = ev.shock {
        ensure_finite_all(
            "nozzle_shock",
            &[
                s.upstream_mach,
                s.downstream_mach,
                s.p2_over_p1,
                s.rho2_over_rho1,
                s.t2_over_t1,
                s.p02_over_p01,
                s.entropy_jump_over_r,
            ],
        )?;
    }
    if let Some(pm) = ev.prandtl_meyer_turn_deg {
        ensure_finite_all("prandtl_meyer_turn_deg", &[pm])?;
    }
    for s in &ev.axial_profile {
        ensure_finite_all(
            "nozzle_axial_station",
            &[s.x_norm, s.area_ratio, s.mach, s.p_over_p0, s.t_over_t0],
        )?;
    }
    let profile: Vec<Value> = ev
        .axial_profile
        .iter()
        .map(|s| {
            json!({
                "x_norm": s.x_norm,
                "area_ratio": s.area_ratio,
                "mach": s.mach,
                "p_over_p0": s.p_over_p0,
                "t_over_t0": s.t_over_t0
            })
        })
        .collect();
    let payload = json!({
        "schema": PROPULSION_NOZZLE_SCHEMA,
        "spec": {
            "id": ev.spec.id,
            "display_name": ev.spec.display_name,
            "gas_id": ev.spec.gas_id,
            "molar_mass_kg_mol": ev.spec.molar_mass_kg_mol,
            "gamma": ev.spec.gamma,
            "chamber_pressure_pa": ev.spec.chamber_pressure_pa,
            "chamber_temperature_k": ev.spec.chamber_temperature_k,
            "ambient_pressure_pa": ev.spec.ambient_pressure_pa,
            "throat_area_m2": ev.spec.throat_area_m2,
            "area_ratio": ev.spec.area_ratio
        },
        "thermodynamics": {
            "specific_gas_constant_j_kg_k": ev.specific_gas_constant_j_kg_k,
            "chamber_sound_speed_m_s": ev.chamber_sound_speed_m_s,
            "real_gas_chamber": ev.real_gas_chamber.as_ref().map(real_gas_json)
        },
        "regime": {
            "id": ev.regime.as_str(),
            "choked": ev.choked,
            "throat_mach": ev.throat_mach,
            "exit_mach": ev.exit_mach,
            "design_exit_mach": ev.design_exit_mach,
            "design_exit_pressure_pa": ev.design_exit_pressure_pa,
            "subsonic_choke_pressure_pa": ev.subsonic_choke_pressure_pa,
            "exit_shock_pressure_pa": ev.exit_shock_pressure_pa,
            "shock_area_ratio": ev.shock_area_ratio,
            "shock": ev.shock.map(|s| json!({
                "upstream_mach": s.upstream_mach,
                "downstream_mach": s.downstream_mach,
                "p2_over_p1": s.p2_over_p1,
                "rho2_over_rho1": s.rho2_over_rho1,
                "t2_over_t1": s.t2_over_t1,
                "p02_over_p01": s.p02_over_p01,
                "entropy_jump_over_r": s.entropy_jump_over_r
            })),
            "prandtl_meyer_turn_deg": ev.prandtl_meyer_turn_deg,
            "summerfield_separation_warning": ev.summerfield_separation_warning
        },
        "performance": {
            "exit_pressure_pa": ev.exit_pressure_pa,
            "exit_temperature_k": ev.exit_temperature_k,
            "exit_velocity_m_s": ev.exit_velocity_m_s,
            "mass_flow_kg_s": ev.mass_flow_kg_s,
            "thrust_n": ev.thrust_n,
            "momentum_thrust_n": ev.momentum_thrust_n,
            "pressure_thrust_n": ev.pressure_thrust_n,
            "effective_exhaust_velocity_m_s": ev.effective_exhaust_velocity_m_s,
            "specific_impulse_s": ev.specific_impulse_s,
            "characteristic_velocity_c_star_m_s": ev.characteristic_velocity_c_star_m_s,
            "thrust_coefficient_cf": ev.thrust_coefficient_cf
        },
        "verification": {
            "mass_continuity_residual_rel": ev.mass_continuity_residual_rel,
            "entropy_jump_over_r": ev.entropy_jump_over_r,
            "second_law_satisfied": ev.entropy_jump_over_r >= 0.0,
            "model_scope": "quasi-1D calorically perfect isentropic nozzle + adiabatic Rankine-Hugoniot normal shock + Redlich-Kwong departure audit; simulation only, no empirical engine hardware validation"
        },
        "axial_profile": profile,
        "notes": ev.notes
    });
    let sha = canonical_sha256(&payload)?;
    let mut obj = payload;
    obj["record_sha256"] = json!(sha);
    Ok(obj)
}

fn mission_eval_value(ev: &OrbitalMissionEvaluation) -> Result<Value, String> {
    ensure_finite_all(
        "orbital_mission_evaluation",
        &[
            ev.body.mu_m3_s2,
            ev.body.radius_m,
            ev.dry_mass_kg,
            ev.wet_mass_kg,
            ev.mass_ratio,
            ev.delta_v_available_m_s,
            ev.start_circular_speed_m_s,
            ev.target_circular_speed_m_s,
            ev.start_escape_speed_m_s,
            ev.hohmann_dv1_m_s,
            ev.hohmann_dv2_m_s,
            ev.hohmann_total_dv_m_s,
            ev.transfer_eccentricity,
            ev.transfer_time_s,
            ev.delta_v_margin_m_s,
        ],
    )?;
    if let Some(twr) = ev.initial_twr_surface {
        ensure_finite_all("initial_twr_surface", &[twr])?;
    }
    if let Some(burn) = ev.full_burn_time_s {
        ensure_finite_all("full_burn_time_s", &[burn])?;
    }
    let payload = json!({
        "schema": PROPULSION_MISSION_SCHEMA,
        "body": {
            "id": ev.body.id,
            "display_name": ev.body.display_name,
            "mu_m3_s2": ev.body.mu_m3_s2,
            "radius_m": ev.body.radius_m
        },
        "vehicle": {
            "dry_mass_kg": ev.dry_mass_kg,
            "wet_mass_kg": ev.wet_mass_kg,
            "mass_ratio": ev.mass_ratio,
            "delta_v_available_m_s": ev.delta_v_available_m_s,
            "initial_twr_surface": ev.initial_twr_surface,
            "full_burn_time_s": ev.full_burn_time_s
        },
        "transfer": {
            "start_circular_speed_m_s": ev.start_circular_speed_m_s,
            "target_circular_speed_m_s": ev.target_circular_speed_m_s,
            "start_escape_speed_m_s": ev.start_escape_speed_m_s,
            "hohmann_dv1_m_s": ev.hohmann_dv1_m_s,
            "hohmann_dv2_m_s": ev.hohmann_dv2_m_s,
            "hohmann_total_dv_m_s": ev.hohmann_total_dv_m_s,
            "transfer_eccentricity": ev.transfer_eccentricity,
            "transfer_time_s": ev.transfer_time_s,
            "delta_v_margin_m_s": ev.delta_v_margin_m_s,
            "transfer_feasible": ev.transfer_feasible,
            "escape_feasible": ev.escape_feasible
        },
        "model_scope": "Keplerian two-body impulsive Hohmann transfer + Tsiolkovsky rocket equation; omits finite-burn gravity losses, drag, and N-body perturbations"
    });
    let sha = canonical_sha256(&payload)?;
    let mut obj = payload;
    obj["record_sha256"] = json!(sha);
    Ok(obj)
}

/// Number of built-in De Laval nozzle showcase scenarios.
pub fn builtin_nozzle_count() -> usize {
    builtin_nozzle_scenarios().len()
}

fn format_nozzle_overlay(id: &str, chamber_pa: f64, nev: &NozzleEvaluation) -> String {
    let z_str = nev
        .real_gas_chamber
        .as_ref()
        .map(|rg| format!(" Z={:.3}", rg.compressibility_z))
        .unwrap_or_default();
    format!(
        "{id} [{}] P0={:.0} Pa  Me={:.2}  Isp={:.1} s  c*={:.0} m/s  CF={:.2}  F={:.1} N{z_str}",
        nev.regime.as_str(),
        chamber_pa,
        nev.exit_mach,
        nev.specific_impulse_s,
        nev.characteristic_velocity_c_star_m_s,
        nev.thrust_coefficient_cf,
        nev.thrust_n
    )
}

/// Format a concise one-line TUI summary for built-in De Laval nozzle scenario `index`.
pub fn nozzle_overlay_line(index: usize) -> Option<String> {
    let list = builtin_nozzle_scenarios();
    let ns = list.get(index)?;
    let nev = solve_de_laval_nozzle(ns).ok()?;
    Some(format_nozzle_overlay(&ns.id, ns.chamber_pressure_pa, &nev))
}

/// Solve an explicit nozzle scenario at overridden chamber stagnation pressure `chamber_pa` (Pa)
/// and return a concise one-line TUI summary (`fart_services` backed, bounded).
pub fn nozzle_pressure_overlay_line(scenario_id: &str, chamber_pa: f64) -> Result<String, String> {
    if !chamber_pa.is_finite() || !(100.0..=1e9).contains(&chamber_pa) {
        return Err("chamber pressure must be finite in [100, 1e9] Pa".to_owned());
    }
    let base = find_nozzle_scenario(scenario_id)
        .ok_or_else(|| format!("unknown nozzle scenario '{}'", sanitize_token(scenario_id)))?;
    let spec = NozzleOverrides {
        chamber_pressure_pa: Some(chamber_pa),
        ..NozzleOverrides::default()
    }
    .apply_to(&base)?;
    let nev = solve_de_laval_nozzle(&spec)?;
    Ok(format_nozzle_overlay(&base.id, chamber_pa, &nev))
}

/// List curated nozzle scenarios, real-gas species, and orbital transfer bodies.
pub fn propulsion_list_json() -> String {
    let nozzles: Vec<Value> = builtin_nozzle_scenarios()
        .into_iter()
        .map(|n| {
            json!({
                "id": n.id,
                "display_name": n.display_name,
                "gas_id": n.gas_id,
                "chamber_pressure_pa": n.chamber_pressure_pa,
                "chamber_temperature_k": n.chamber_temperature_k,
                "ambient_pressure_pa": n.ambient_pressure_pa,
                "area_ratio": n.area_ratio
            })
        })
        .collect();
    let gases: Vec<Value> = builtin_gas_species()
        .into_iter()
        .map(|g| {
            json!({
                "id": g.id,
                "display_name": g.display_name,
                "molar_mass_kg_mol": g.molar_mass_kg_mol,
                "gamma": g.gamma,
                "critical_temperature_k": g.critical_temperature_k,
                "critical_pressure_pa": g.critical_pressure_pa
            })
        })
        .collect();
    let bodies: Vec<Value> = builtin_orbital_bodies()
        .into_iter()
        .map(|b| {
            json!({
                "id": b.id,
                "display_name": b.display_name,
                "mu_m3_s2": b.mu_m3_s2,
                "radius_m": b.radius_m,
                "default_low_alt_m": b.default_low_alt_m,
                "default_target_alt_m": b.default_target_alt_m
            })
        })
        .collect();
    let vehicles: Vec<Value> = builtin_launch_vehicles()
        .into_iter()
        .map(|v| {
            let dv = v.ideal_vacuum_dv_m_s();
            json!({
                "id": v.id,
                "display_name": v.display_name,
                "body_id": v.body_id,
                "stage_count": v.stages.len(),
                "payload_mass_kg": v.payload_mass_kg,
                "target_altitude_m": v.target_altitude_m,
                "ideal_vacuum_dv_m_s": dv
            })
        })
        .collect();
    let planets: Vec<Value> = builtin_planets()
        .into_iter()
        .map(|p| {
            json!({
                "id": p.id,
                "display_name": p.display_name,
                "semi_major_axis_au": p.semi_major_axis_m / AU_M,
                "semi_major_axis_m": p.semi_major_axis_m,
                "mu_m3_s2": p.mu_m3_s2,
                "radius_m": p.radius_m,
                "parking_alt_m": p.parking_altitude_m
            })
        })
        .collect();
    json!({
        "schema": PROPULSION_LIST_SCHEMA,
        "default_nozzle": "earth-bench-de-laval",
        "default_vehicle": "earth-leo-two-stage",
        "nozzle_count": nozzles.len(),
        "gas_count": gases.len(),
        "body_count": bodies.len(),
        "vehicle_count": vehicles.len(),
        "planet_count": planets.len(),
        "nozzles": nozzles,
        "gases": gases,
        "bodies": bodies,
        "vehicles": vehicles,
        "planets": planets
    })
    .to_string()
}

/// Evaluate a curated or custom-overridden De Laval nozzle in canonical JSON.
pub fn propulsion_nozzle_json(
    scenario_id: &str,
    overrides: &NozzleOverrides,
) -> Result<String, String> {
    let base = find_nozzle_scenario(scenario_id).ok_or_else(|| {
        format!(
            "unknown nozzle scenario '{}'; run `fart propulsion list`",
            sanitize_token(scenario_id)
        )
    })?;
    let spec = overrides.apply_to(&base)?;
    let ev = solve_de_laval_nozzle(&spec)?;
    Ok(nozzle_eval_value(&ev)?.to_string())
}

/// Evaluate a Tsiolkovsky + Hohmann orbital mission in canonical JSON.
pub fn propulsion_mission_json(spec: &OrbitalMissionSpec) -> Result<String, String> {
    let ev = evaluate_orbital_mission(spec)?;
    Ok(mission_eval_value(&ev)?.to_string())
}

/// Evaluate an orbital mission by body identifier with optional altitude defaults from the catalog.
pub fn propulsion_mission_for_body_json(
    body_id: &str,
    dry_mass_kg: f64,
    propellant_mass_kg: f64,
    specific_impulse_s: f64,
    thrust_n: Option<f64>,
    start_altitude_m: Option<f64>,
    target_altitude_m: Option<f64>,
) -> Result<String, String> {
    let body = fart_core::propulsion::find_orbital_body(body_id).ok_or_else(|| {
        format!(
            "unknown orbital body '{}'; run `fart propulsion list`",
            sanitize_token(body_id)
        )
    })?;
    let spec = OrbitalMissionSpec {
        body_id: body.id,
        dry_mass_kg,
        propellant_mass_kg,
        specific_impulse_s,
        thrust_n,
        start_altitude_m: start_altitude_m.unwrap_or(body.default_low_alt_m),
        target_altitude_m: target_altitude_m.unwrap_or(body.default_target_alt_m),
    };
    propulsion_mission_json(&spec)
}

/// Evaluate Redlich-Kwong real-gas compressibility `Z` for one catalog gas species.
pub fn propulsion_realgas_json(
    gas_id: &str,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<String, String> {
    let sp = find_gas_species(gas_id).ok_or_else(|| {
        format!(
            "unknown gas species '{}'; run `fart propulsion list`",
            sanitize_token(gas_id)
        )
    })?;
    let audit = redlich_kwong_compressibility(
        temperature_k,
        pressure_pa,
        sp.critical_temperature_k,
        sp.critical_pressure_pa,
    )?;
    ensure_finite_all("realgas_state", &[temperature_k, pressure_pa])?;
    ensure_finite_real_gas(&audit)?;
    let payload = json!({
        "schema": PROPULSION_REALGAS_SCHEMA,
        "gas": {
            "id": sp.id,
            "display_name": sp.display_name,
            "molar_mass_kg_mol": sp.molar_mass_kg_mol,
            "gamma": sp.gamma,
            "critical_temperature_k": sp.critical_temperature_k,
            "critical_pressure_pa": sp.critical_pressure_pa
        },
        "state": {
            "temperature_k": temperature_k,
            "pressure_pa": pressure_pa
        },
        "audit": real_gas_json(&audit)
    });
    let sha = canonical_sha256(&payload)?;
    let mut out = payload;
    out["record_sha256"] = json!(sha);
    Ok(out.to_string())
}

/// Evaluate real-gas EOS (`redlich-kwong` or `peng-robinson` with NASA7 `c_p(T)/R`,
/// Joule-Thomson `mu_JT`, real-gas speed of sound, and optional coupled isentropic nozzle expansion).
pub fn propulsion_realgas_eos_json(
    gas_id: &str,
    temperature_k: f64,
    pressure_pa: f64,
    eos: &str,
    coupled_exit_pa: Option<f64>,
) -> Result<String, String> {
    match eos {
        "redlich-kwong" | "rk" => {
            if coupled_exit_pa.is_some() {
                return Err(
                    "--coupled real-gas nozzle expansion requires --eos peng-robinson".to_owned(),
                );
            }
            propulsion_realgas_json(gas_id, temperature_k, pressure_pa)
        }
        "peng-robinson" | "pr" => {
            let sp = find_real_gas_species(gas_id).ok_or_else(|| {
                format!(
                    "unknown real-gas species '{}'; supported: air, nitrogen-n2, lox-o2, co2, methane-ch4, hydrogen-h2, helium-he, methalox-exhaust, sf6, h2o",
                    sanitize_token(gas_id)
                )
            })?;
            let st = peng_robinson_state(&sp, temperature_k, pressure_pa)?;
            let coupled = if let Some(pe) = coupled_exit_pa {
                let nz = solve_coupled_realgas_nozzle(&sp, temperature_k, pressure_pa, pe)?;
                Some(json!({
                    "exit_pressure_pa": pe,
                    "exit_temperature_k": nz.exit.temperature_k,
                    "exit_compressibility_z": nz.exit.compressibility_z,
                    "throat_pressure_pa": nz.throat_pressure_pa,
                    "throat_temperature_k": nz.throat_temperature_k,
                    "choked_mass_flux_kg_m2_s": nz.choked_mass_flux_kg_m2_s,
                    "exit_velocity_m_s": nz.exit_velocity_m_s,
                    "exit_mach": nz.exit_mach,
                    "specific_impulse_s": nz.specific_impulse_s,
                    "ideal_comparison_velocity_m_s": nz.ideal_comparison_velocity_m_s,
                    "ideal_comparison_isp_s": nz.ideal_comparison_isp_s,
                    "isp_real_vs_ideal_pct": nz.isp_real_vs_ideal_pct,
                    "isentropic_residual_j_kg_k": nz.isentropic_residual_j_kg_k
                }))
            } else {
                None
            };
            let payload = json!({
                "schema": PROPULSION_REALGAS_SCHEMA,
                "gas": {
                    "id": sp.id,
                    "display_name": sp.display_name,
                    "molar_mass_kg_mol": sp.molar_mass_kg_mol,
                    "critical_temperature_k": sp.critical_temperature_k,
                    "critical_pressure_pa": sp.critical_pressure_pa,
                    "acentric_factor": sp.acentric_factor
                },
                "state": {
                    "temperature_k": temperature_k,
                    "pressure_pa": pressure_pa
                },
                "audit": {
                    "eos": "peng-robinson-1976-nasa7",
                    "compressibility_z": st.compressibility_z,
                    "ideal_departure_pct": st.ideal_departure_pct,
                    "reduced_temperature": st.reduced_temperature,
                    "reduced_pressure": st.reduced_pressure,
                    "cubic_residual": st.cubic_residual,
                    "density_kg_m3": st.density_kg_m3,
                    "fugacity_coeff": st.fugacity_coeff,
                    "enthalpy_departure_j_kg": st.enthalpy_departure_j_kg,
                    "entropy_departure_j_kg_k": st.entropy_departure_j_kg_k,
                    "ideal_gamma_nasa7": st.ideal_gamma,
                    "real_cp_j_kg_k": st.real_cp_j_kg_k,
                    "real_cv_j_kg_k": st.real_cv_j_kg_k,
                    "sound_speed_m_s": st.sound_speed_m_s,
                    "ideal_sound_speed_m_s": st.ideal_sound_speed_m_s,
                    "joule_thomson_k_per_pa": st.joule_thomson_k_per_pa,
                    "real_gas_warning": st.real_gas_warning,
                    "regime_note": st.regime_note
                },
                "coupled_nozzle": coupled,
                "model_scope": "Peng-Robinson (1976) cubic EOS with minimum-fugacity root selection and NASA7 ideal-gas heat capacity polynomials; simulation only, not NIST REFPROP multi-parameter empirical validation"
            });
            let sha = canonical_sha256(&payload)?;
            let mut out = payload;
            out["record_sha256"] = json!(sha);
            Ok(out.to_string())
        }
        other => Err(format!(
            "unsupported EOS '{}'; expected redlich-kwong or peng-robinson",
            sanitize_token(other)
        )),
    }
}

fn ascent_eval_value(ev: &AscentEvaluation) -> Result<Value, String> {
    ensure_finite_all(
        "ascent_evaluation",
        &[
            ev.liftoff_mass_kg,
            ev.liftoff_twr,
            ev.ideal_vacuum_dv_m_s,
            ev.delivered_dv_m_s,
            ev.gravity_loss_m_s,
            ev.drag_loss_m_s,
            ev.pressure_loss_m_s,
            ev.max_q_pa,
            ev.max_q_time_s,
            ev.max_q_altitude_m,
            ev.max_q_mach,
            ev.burnout_time_s,
            ev.final_altitude_m,
            ev.final_speed_m_s,
            ev.final_periapsis_altitude_m,
            ev.final_eccentricity,
        ],
    )?;
    if let Some(ap) = ev.final_apoapsis_altitude_m {
        ensure_finite_all("final_apoapsis_altitude_m", &[ap])?;
    }
    let events: Vec<Value> = ev
        .stage_events
        .iter()
        .map(|se| {
            json!({
                "stage_index": se.stage_index,
                "stage_name": se.stage_name,
                "time_s": se.time_s,
                "altitude_m": se.altitude_m,
                "speed_m_s": se.speed_m_s,
                "mass_after_sep_kg": se.mass_after_sep_kg
            })
        })
        .collect();
    let trace: Vec<Value> = ev
        .trajectory
        .iter()
        .map(|s| {
            json!({
                "time_s": s.time_s,
                "altitude_m": s.altitude_m,
                "downrange_m": s.downrange_m,
                "speed_m_s": s.speed_m_s,
                "mach": s.mach,
                "dynamic_pressure_pa": s.dynamic_pressure_pa,
                "mass_kg": s.mass_kg,
                "stage_index": s.stage_index,
                "pitch_deg": s.pitch_deg
            })
        })
        .collect();
    let payload = json!({
        "schema": PROPULSION_LAUNCH_SCHEMA,
        "vehicle": {
            "id": ev.spec.id,
            "display_name": ev.spec.display_name,
            "body_id": ev.spec.body_id,
            "stage_count": ev.spec.stages.len(),
            "payload_mass_kg": ev.spec.payload_mass_kg,
            "target_altitude_m": ev.spec.target_altitude_m,
            "pitch_kick_deg": ev.spec.pitch_kick_deg,
            "liftoff_mass_kg": ev.liftoff_mass_kg,
            "liftoff_twr": ev.liftoff_twr
        },
        "losses": {
            "ideal_vacuum_dv_m_s": ev.ideal_vacuum_dv_m_s,
            "delivered_dv_m_s": ev.delivered_dv_m_s,
            "gravity_loss_m_s": ev.gravity_loss_m_s,
            "drag_loss_m_s": ev.drag_loss_m_s,
            "pressure_loss_m_s": ev.pressure_loss_m_s
        },
        "max_q": {
            "dynamic_pressure_pa": ev.max_q_pa,
            "time_s": ev.max_q_time_s,
            "altitude_m": ev.max_q_altitude_m,
            "mach": ev.max_q_mach
        },
        "orbit": {
            "burnout_time_s": ev.burnout_time_s,
            "final_altitude_m": ev.final_altitude_m,
            "final_speed_m_s": ev.final_speed_m_s,
            "final_periapsis_altitude_m": ev.final_periapsis_altitude_m,
            "final_apoapsis_altitude_m": ev.final_apoapsis_altitude_m,
            "final_eccentricity": ev.final_eccentricity,
            "orbit_achieved": ev.orbit_achieved
        },
        "stage_events": events,
        "trajectory": trace,
        "model_scope": "planar 2D RK4 multi-stage gravity-turn ascent with US76/Mars atmosphere and smooth transonic Cd(M); omits Earth rotation, winds, 3D inclination, and structural aeroelasticity"
    });
    let sha = canonical_sha256(&payload)?;
    let mut out = payload;
    out["record_sha256"] = json!(sha);
    Ok(out)
}

/// Simulate a curated multi-stage rocket ascent with optional pitch-kick and target-altitude overrides.
pub fn propulsion_launch_json(
    vehicle_id: &str,
    pitch_kick_deg: Option<f64>,
    target_altitude_m: Option<f64>,
) -> Result<String, String> {
    let mut spec = find_launch_vehicle(vehicle_id).ok_or_else(|| {
        format!(
            "unknown launch vehicle '{}'; run `fart propulsion list`",
            sanitize_token(vehicle_id)
        )
    })?;
    if let Some(pk) = pitch_kick_deg {
        spec.pitch_kick_deg = pk;
    }
    if let Some(alt) = target_altitude_m {
        spec.target_altitude_m = alt;
    }
    let ev = simulate_multistage_ascent(&spec)?;
    Ok(ascent_eval_value(&ev)?.to_string())
}

fn transfer_eval_value(ev: &InterplanetaryTransferEvaluation) -> Result<Value, String> {
    let min_dv = ev
        .porkchop_grid
        .iter()
        .map(|c| c.total_dv_m_s)
        .fold(f64::INFINITY, f64::min);
    let max_dv = ev
        .porkchop_grid
        .iter()
        .map(|c| c.total_dv_m_s)
        .fold(0.0_f64, f64::max);
    let min_dv = if min_dv.is_finite() {
        min_dv
    } else {
        ev.total_dv_m_s
    };
    let max_dv = if max_dv > min_dv { max_dv } else { min_dv };
    ensure_finite_all(
        "interplanetary_transfer",
        &[
            ev.synodic_period_days,
            ev.hohmann_tof_days,
            ev.tof_days,
            ev.transfer_angle_deg,
            ev.v_inf_depart_m_s,
            ev.c3_depart_km2_s2,
            ev.dv_depart_m_s,
            ev.v_inf_arrive_m_s,
            ev.dv_arrive_m_s,
            ev.total_dv_m_s,
            ev.lambert_tof_residual_rel,
            min_dv,
            max_dv,
        ],
    )?;
    let grid: Vec<Value> = ev
        .porkchop_grid
        .iter()
        .map(|cell| {
            json!({
                "row": cell.row,
                "col": cell.col,
                "departure_offset_days": cell.departure_offset_days,
                "tof_days": cell.tof_days,
                "transfer_angle_deg": cell.transfer_angle_deg,
                "c3_km2_s2": cell.c3_km2_s2,
                "total_dv_m_s": cell.total_dv_m_s
            })
        })
        .collect();
    let payload = json!({
        "schema": PROPULSION_TRANSFER_SCHEMA,
        "from_planet": {
            "id": ev.from.id,
            "display_name": ev.from.display_name,
            "semi_major_axis_au": ev.from.semi_major_axis_m / AU_M,
            "parking_alt_m": ev.from.parking_altitude_m
        },
        "to_planet": {
            "id": ev.to.id,
            "display_name": ev.to.display_name,
            "semi_major_axis_au": ev.to.semi_major_axis_m / AU_M,
            "parking_alt_m": ev.to.parking_altitude_m
        },
        "transfer": {
            "synodic_period_days": ev.synodic_period_days,
            "hohmann_tof_days": ev.hohmann_tof_days,
            "tof_days": ev.tof_days,
            "transfer_angle_deg": ev.transfer_angle_deg,
            "tof_residual_rel": ev.lambert_tof_residual_rel,
            "departure_v_inf_m_s": ev.v_inf_depart_m_s,
            "departure_c3_km2_s2": ev.c3_depart_km2_s2,
            "departure_burn_dv_m_s": ev.dv_depart_m_s,
            "arrival_v_inf_m_s": ev.v_inf_arrive_m_s,
            "arrival_capture_dv_m_s": ev.dv_arrive_m_s,
            "total_dv_m_s": ev.total_dv_m_s
        },
        "porkchop": {
            "grid_size": 9,
            "min_dv_m_s": min_dv,
            "max_dv_m_s": max_dv,
            "optimal": {
                "departure_offset_days": ev.optimal_cell.departure_offset_days,
                "tof_days": ev.optimal_cell.tof_days,
                "transfer_angle_deg": ev.optimal_cell.transfer_angle_deg,
                "c3_km2_s2": ev.optimal_cell.c3_km2_s2,
                "total_dv_m_s": ev.optimal_cell.total_dv_m_s
            },
            "cells": grid
        },
        "model_scope": "coplanar circular-planet patched-conic universal-variable Lambert transfer with Oberth hyperbolic burns; omits planetary eccentricity, inclination, and N-body gravity assists"
    });
    let sha = canonical_sha256(&payload)?;
    let mut out = payload;
    out["record_sha256"] = json!(sha);
    Ok(out)
}

/// Evaluate a patched-conic universal-variable Lambert interplanetary transfer and 9x9 porkchop grid.
pub fn propulsion_transfer_json(
    from_id: &str,
    to_id: &str,
    tof_days: Option<f64>,
    transfer_angle_deg: Option<f64>,
) -> Result<String, String> {
    if find_planet(from_id).is_none() {
        return Err(format!(
            "unknown departure planet '{}'; run `fart propulsion list`",
            sanitize_token(from_id)
        ));
    }
    if find_planet(to_id).is_none() {
        return Err(format!(
            "unknown arrival planet '{}'; run `fart propulsion list`",
            sanitize_token(to_id)
        ));
    }
    let ev = evaluate_interplanetary_transfer(from_id, to_id, tof_days, transfer_angle_deg)?;
    Ok(transfer_eval_value(&ev)?.to_string())
}

/// Sweep `P_0 / P_b` across subsonic, standing normal-shock, overexpanded, adapted, and
/// underexpanded Prandtl-Meyer regimes for a De Laval nozzle scenario (bounded 3..=25 points).
pub fn propulsion_nozzle_sweep_json(scenario_id: &str, steps: usize) -> Result<String, String> {
    if !(3..=25).contains(&steps) {
        return Err("nozzle sweep steps must be in 3..=25".to_owned());
    }
    let base = find_nozzle_scenario(scenario_id).ok_or_else(|| {
        format!(
            "unknown nozzle scenario '{}'; run `fart propulsion list`",
            sanitize_token(scenario_id)
        )
    })?;
    let ref_ev = solve_de_laval_nozzle(&base)?;
    // Anchor sweep cleanly from subsonic choking boundary across exit shock to 3x adapted pressure ratio.
    let p_choke_ratio =
        (base.chamber_pressure_pa / ref_ev.subsonic_choke_pressure_pa.max(1.0)).clamp(1.02, 10.0);
    let p_design_ratio = (base.chamber_pressure_pa / ref_ev.design_exit_pressure_pa.max(1e-3))
        .clamp(p_choke_ratio * 1.5, 1.0e6);
    let r_min = (p_choke_ratio * 0.96).max(1.03);
    let r_max = (p_design_ratio * 3.0).min(1.0e7);
    let log_min = r_min.ln();
    let log_max = r_max.ln();

    let mut frames = Vec::with_capacity(steps);
    for idx in 0..steps {
        let frac = (idx as f64) / ((steps - 1) as f64);
        let pr = (log_min + frac * (log_max - log_min)).exp();
        let mut spec = base.clone();
        spec.ambient_pressure_pa = spec.chamber_pressure_pa / pr;
        let ev = solve_de_laval_nozzle(&spec)?;
        let mut frame = nozzle_eval_value(&ev)?;
        frame["pressure_ratio_p0_over_pb"] = json!(pr);
        frames.push(frame);
    }
    let payload = json!({
        "schema": PROPULSION_NOZZLE_SWEEP_SCHEMA,
        "scenario_id": base.id,
        "display_name": base.display_name,
        "design_pressure_ratio": p_design_ratio,
        "step_count": frames.len(),
        "frames": frames
    });
    let sha = canonical_sha256(&payload)?;
    let mut out = payload;
    out["record_sha256"] = json!(sha);
    Ok(out.to_string())
}
