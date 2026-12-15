//! Aerospace De Laval nozzle, Redlich-Kwong real-gas compressibility, and
//! Tsiolkovsky / Hohmann orbital propulsion JSON services.

use fart_core::propulsion::{
    NozzleEvaluation, NozzleSpec, OrbitalMissionEvaluation, OrbitalMissionSpec, RealGasAudit,
    builtin_gas_species, builtin_nozzle_scenarios, builtin_orbital_bodies,
    evaluate_orbital_mission, find_gas_species, find_nozzle_scenario,
    redlich_kwong_compressibility, solve_de_laval_nozzle,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::profiles::sanitize_token;

/// Schema for `fart propulsion list`.
pub const PROPULSION_LIST_SCHEMA: &str = "fart.propulsion-list/v1";
/// Schema for `fart propulsion nozzle`.
pub const PROPULSION_NOZZLE_SCHEMA: &str = "fart.propulsion-nozzle/v1";
/// Schema for `fart propulsion mission`.
pub const PROPULSION_MISSION_SCHEMA: &str = "fart.propulsion-mission/v1";
/// Schema for `fart propulsion realgas`.
pub const PROPULSION_REALGAS_SCHEMA: &str = "fart.propulsion-realgas/v1";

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

/// Format a concise one-line TUI summary for built-in De Laval nozzle scenario `index`.
pub fn nozzle_overlay_line(index: usize) -> Option<String> {
    let list = builtin_nozzle_scenarios();
    let ns = list.get(index)?;
    let nev = solve_de_laval_nozzle(ns).ok()?;
    let z_str = nev
        .real_gas_chamber
        .as_ref()
        .map(|rg| format!(" Z={:.3}", rg.compressibility_z))
        .unwrap_or_default();
    Some(format!(
        "{} [{}] Me={:.2}  Isp={:.1} s  c*={:.0} m/s  CF={:.2}{}",
        ns.id,
        nev.regime.as_str(),
        nev.exit_mach,
        nev.specific_impulse_s,
        nev.characteristic_velocity_c_star_m_s,
        nev.thrust_coefficient_cf,
        z_str
    ))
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
    json!({
        "schema": PROPULSION_LIST_SCHEMA,
        "default_nozzle": "earth-bench-de-laval",
        "nozzle_count": nozzles.len(),
        "gas_count": gases.len(),
        "body_count": bodies.len(),
        "nozzles": nozzles,
        "gases": gases,
        "bodies": bodies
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
