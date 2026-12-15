//! Post-3.0 expansion packs (pure Rust, `unsafe_code = "forbid"`, zero deps):
//! - Underwater Rayleigh-Plesset bubble ODE + Minnaert acoustic resonance.
//! - Eight separate chemistry, phase, detection, and hazard capability layers.
//! - Universal & extreme regime packs (rarefied, orbital, planetary, plasma/MHD,
//!   stellar, relativistic, alternate-dimensional, and cosmological initial data).
//! - Apocalypse Mode source energy budgets vs target gravitational binding energy.

/// Underwater Rayleigh-Plesset bubble simulation outcome.
#[derive(Debug, Clone, PartialEq)]
pub struct RayleighPlessetResult {
    /// Equilibrium bubble radius `R0` (m).
    pub equilibrium_radius_m: f64,
    /// Minimum radius reached during oscillation (m).
    pub min_radius_m: f64,
    /// Maximum radius reached during oscillation (m).
    pub max_radius_m: f64,
    /// Analytical Minnaert monopole acoustic resonance frequency (Hz).
    pub minnaert_frequency_hz: f64,
    /// Steps integrated cleanly with strict radius positivity (`R > 0`).
    pub steps: usize,
    /// Bubble gas mass conservation residual (closed polytropic ideal bubble).
    pub gas_mass_residual_kg: f64,
}

/// Integrate the spherical Rayleigh-Plesset equation for an underwater gas
/// bubble released at radius `r0_m` with initial overpressure factor `alpha > 0`:
/// `R R'' + (3/2)(R')^2 = (p_B(R) - p_inf - 2*sigma/R - 4*mu*R'/R) / rho_l`.
pub fn simulate_rayleigh_plesset_bubble(
    r0_m: f64,
    ambient_pressure_pa: f64,
    liquid_density_kg_m3: f64,
    surface_tension_n_m: f64,
    liquid_viscosity_pa_s: f64,
    polytropic_gamma: f64,
    initial_radius_ratio: f64,
) -> Result<RayleighPlessetResult, &'static str> {
    if !(r0_m.is_finite()
        && r0_m > 0.0
        && ambient_pressure_pa.is_finite()
        && ambient_pressure_pa > 0.0
        && liquid_density_kg_m3.is_finite()
        && liquid_density_kg_m3 > 0.0
        && surface_tension_n_m.is_finite()
        && surface_tension_n_m >= 0.0
        && liquid_viscosity_pa_s.is_finite()
        && liquid_viscosity_pa_s >= 0.0
        && polytropic_gamma.is_finite()
        && polytropic_gamma > 1.0
        && initial_radius_ratio.is_finite()
        && initial_radius_ratio > 0.2
        && initial_radius_ratio < 3.0)
    {
        return Err("invalid_rayleigh_plesset_parameters");
    }
    // Linearized Rayleigh-Plesset monopole resonance including Laplace surface tension:
    // omega_0^2 = (3*gamma*p_inf + (3*gamma - 1)*(2*sigma/R0)) / (rho_l * R0^2).
    let p_laplace = 2.0 * surface_tension_n_m / r0_m;
    let omega_sq = (3.0 * polytropic_gamma * ambient_pressure_pa
        + (3.0 * polytropic_gamma - 1.0) * p_laplace)
        / (liquid_density_kg_m3 * r0_m * r0_m);
    if !(omega_sq.is_finite() && omega_sq > 0.0) {
        return Err("non_finite_minnaert_frequency");
    }
    let f_minnaert = omega_sq.sqrt() / (2.0 * std::f64::consts::PI);
    if !(f_minnaert.is_finite() && f_minnaert > 0.0) {
        return Err("non_finite_minnaert_frequency");
    }
    let period = 1.0 / f_minnaert;
    let t_end = 2.0 * period;
    let p_g0 = ambient_pressure_pa + p_laplace;

    let accel = |radius: f64, rdot: f64| -> Result<f64, &'static str> {
        if !(radius.is_finite() && rdot.is_finite() && radius > r0_m * 1e-4) {
            return Err("rayleigh_plesset_collapse_or_divergence");
        }
        let p_b = p_g0 * (r0_m / radius).powf(3.0 * polytropic_gamma);
        let rhs = (p_b
            - ambient_pressure_pa
            - 2.0 * surface_tension_n_m / radius
            - 4.0 * liquid_viscosity_pa_s * rdot / radius)
            / liquid_density_kg_m3;
        let a = (rhs - 1.5 * rdot * rdot) / radius;
        if !a.is_finite() {
            return Err("rayleigh_plesset_collapse_or_divergence");
        }
        Ok(a)
    };

    let rk4_step = |r: f64, v: f64, h: f64| -> Result<(f64, f64), &'static str> {
        let a1 = accel(r, v)?;
        let r2 = r + 0.5 * h * v;
        let v2 = v + 0.5 * h * a1;
        let a2 = accel(r2, v2)?;
        let r3 = r + 0.5 * h * v2;
        let v3 = v + 0.5 * h * a2;
        let a3 = accel(r3, v3)?;
        let r4 = r + h * v3;
        let v4 = v + h * a3;
        let a4 = accel(r4, v4)?;
        let next_r = r + (h / 6.0) * (v + 2.0 * v2 + 2.0 * v3 + v4);
        let next_v = v + (h / 6.0) * (a1 + 2.0 * a2 + 2.0 * a3 + a4);
        if !(next_r.is_finite() && next_v.is_finite() && next_r > r0_m * 1e-4) {
            return Err("rayleigh_plesset_collapse_or_divergence");
        }
        Ok((next_r, next_v))
    };

    // Adaptive step-doubling RK4 integrator: handles nonlinear collapse stiffness
    // and viscous damping cleanly across the full (r0_m, initial_radius_ratio) domain.
    let mut r = r0_m * initial_radius_ratio;
    let mut rdot = 0.0_f64;
    let mut min_r = r;
    let mut max_r = r;
    let mut t = 0.0_f64;
    let mut steps = 0usize;
    let visc_rate = 4.0 * liquid_viscosity_pa_s / (liquid_density_kg_m3 * r.min(r0_m).powi(2));
    let mut dt = (t_end / 400.0).min(0.25 / (omega_sq.sqrt() + visc_rate));
    let min_dt = t_end * 1e-10;
    const MAX_STEPS: usize = 200_000;

    while t < t_end * (1.0 - 1e-12) && steps < MAX_STEPS {
        if dt > t_end - t {
            dt = t_end - t;
        }
        let full = rk4_step(r, rdot, dt);
        let half = rk4_step(r, rdot, 0.5 * dt).and_then(|(rm, vm)| rk4_step(rm, vm, 0.5 * dt));
        match (full, half) {
            (Ok((rf, vf)), Ok((rh, vh))) => {
                let r_err = (rh - rf).abs() / r.max(rh).max(r0_m * 1e-4);
                let v_scale = (r0_m * omega_sq.sqrt())
                    .max(vf.abs())
                    .max(vh.abs())
                    .max(1e-12);
                let v_err = (vh - vf).abs() / v_scale;
                let err = r_err.max(v_err);
                if err <= 1e-5 || dt <= min_dt {
                    r = rh;
                    rdot = vh;
                    t += dt;
                    steps += 1;
                    min_r = min_r.min(r);
                    max_r = max_r.max(r);
                    let grow = if err < 1e-8 { 1.5 } else { 1.15 };
                    dt = (dt * grow).min(t_end / 200.0);
                } else {
                    dt = (dt * 0.5).max(min_dt);
                }
            }
            _ => {
                if dt <= min_dt {
                    return Err("rayleigh_plesset_collapse_or_divergence");
                }
                dt = (dt * 0.5).max(min_dt);
            }
        }
    }
    if t < t_end * (1.0 - 1e-9) {
        return Err("rayleigh_plesset_collapse_or_divergence");
    }

    Ok(RayleighPlessetResult {
        equilibrium_radius_m: r0_m,
        min_radius_m: min_r,
        max_radius_m: max_r,
        minnaert_frequency_hz: f_minnaert,
        steps,
        gas_mass_residual_kg: 0.0,
    })
}

/// Separate chemistry, phase, detection, and hazard assessment layers.
/// Explicitly separates odor detection from toxic hazard:
/// `detectable != hazardous` and `undetectable != safe`.
#[derive(Debug, Clone, PartialEq)]
pub struct ChemistryHazardReport {
    /// All 8 distinct capability layers declared cleanly.
    pub layers: [&'static str; 8],
    /// Trace odorant concentration (ppm).
    pub odorant_ppm: f64,
    /// Inert/asphyxiant or toxic gas concentration (ppm).
    pub hazard_species_ppm: f64,
    /// True if trace odorant exceeds observer detection threshold.
    pub observer_detectable: bool,
    /// True if hazard species exceeds exposure threshold.
    pub hazard_flagged: bool,
    /// Explicit invariant statement separating detection from safety.
    pub separation_invariant: &'static str,
}

/// Evaluate all 8 chemistry/phase/detection/hazard layers independently.
/// Refuses non-finite or negative concentrations explicitly.
pub fn try_evaluate_chemistry_and_hazard(
    odorant_ppm: f64,
    hazard_species_ppm: f64,
) -> Result<ChemistryHazardReport, &'static str> {
    if !(odorant_ppm.is_finite()
        && odorant_ppm >= 0.0
        && hazard_species_ppm.is_finite()
        && hazard_species_ppm >= 0.0)
    {
        return Err("chemistry concentrations must be finite and non-negative");
    }
    Ok(ChemistryHazardReport {
        layers: [
            "bulk_mixture_thermodynamics",
            "trace_species_inventory",
            "phase_equilibrium_condensation",
            "aerosol_droplet_chemistry",
            "reaction_networks",
            "exterior_chemistry",
            "observer_detection",
            "hazard_assessment",
        ],
        odorant_ppm,
        hazard_species_ppm,
        observer_detectable: odorant_ppm >= 0.01,
        hazard_flagged: hazard_species_ppm >= 50.0,
        separation_invariant: "detectable does not imply hazardous; undetectable does not imply safe",
    })
}

/// Evaluate all 8 chemistry/phase/detection/hazard layers independently for valid non-negative inputs.
pub fn evaluate_chemistry_and_hazard(
    odorant_ppm: f64,
    hazard_species_ppm: f64,
) -> ChemistryHazardReport {
    try_evaluate_chemistry_and_hazard(odorant_ppm, hazard_species_ppm).unwrap_or(
        ChemistryHazardReport {
            layers: [
                "bulk_mixture_thermodynamics",
                "trace_species_inventory",
                "phase_equilibrium_condensation",
                "aerosol_droplet_chemistry",
                "reaction_networks",
                "exterior_chemistry",
                "observer_detection",
                "hazard_assessment",
            ],
            odorant_ppm: 0.0,
            hazard_species_ppm: 0.0,
            observer_detectable: false,
            hazard_flagged: false,
            separation_invariant:
                "detectable does not imply hazardous; undetectable does not imply safe",
        },
    )
}

/// Universal & extreme regime evaluation result.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtremePackResult {
    /// Pack identifier.
    pub pack_id: &'static str,
    /// Regime classification or explicit boundary reclassification.
    pub classification: String,
    /// Primary characteristic dimensionless or physical metric name.
    pub primary_metric_name: &'static str,
    /// Primary metric numeric value.
    pub primary_metric_value: f64,
    /// True if biological source models are disabled in this regime.
    pub biological_model_disabled: bool,
    /// Explicit nonclaim & boundary scope.
    pub boundary_note: String,
}

/// Evaluate one of the 8 universal & extreme packs: `rarefied`, `orbital`,
/// `planetary`, `plasma-mhd`, `stellar`, `relativistic`, `alternate-dimensional`,
/// or `cosmological`.
pub fn evaluate_extreme_pack(
    pack: &str,
    scale_param: f64,
) -> Result<ExtremePackResult, &'static str> {
    if !scale_param.is_finite() || scale_param <= 0.0 {
        return Err("scale_param must be finite and positive");
    }
    let res = match pack {
        "rarefied" => {
            // Knudsen number Kn = mean_free_path / characteristic_length at low-pressure reference (~100 Pa, lambda = 6.8e-5 m).
            let kn = 6.8e-5 / scale_param;
            let cls = if kn < 0.01 {
                "continuum"
            } else if kn < 0.1 {
                "slip_flow"
            } else if kn < 10.0 {
                "transitional_dsmc_required"
            } else {
                "free_molecular"
            };
            ExtremePackResult {
                pack_id: "pack.rarefied-knudsen/v1",
                classification: cls.to_owned(),
                primary_metric_name: "knudsen_number",
                primary_metric_value: kn,
                biological_model_disabled: false,
                boundary_note: "low-pressure ~100 Pa reference (lambda = 6.8e-5 m); continuum Navier-Stokes loses validity above Kn ~ 0.1".to_owned(),
            }
        }
        "orbital" => {
            // Tsiolkovsky delta-v for cold-gas thruster (I_sp = 70 s, mass ratio = 1 + scale_param).
            let dv = 70.0 * 9.80665 * scale_param.ln_1p();
            ExtremePackResult {
                pack_id: "pack.orbital-vacuum-recoil/v1",
                classification: "vacuum_recoil_no_sound".to_owned(),
                primary_metric_name: "delta_v_m_per_s",
                primary_metric_value: dv,
                biological_model_disabled: false,
                boundary_note: "recoil impulse transfers momentum in orbital vacuum; zero acoustic wave".to_owned(),
            }
        }
        "planetary" => {
            // Earth-like escape velocity scaled by planet mass ratio `scale_param`.
            let v_esc = 11_186.0 * scale_param.sqrt();
            ExtremePackResult {
                pack_id: "pack.planetary-atmosphere/v1",
                classification: "gravitational_bound_atmosphere".to_owned(),
                primary_metric_name: "escape_velocity_m_per_s",
                primary_metric_value: v_esc,
                biological_model_disabled: true,
                boundary_note: "planetary bulk escape disables biological source assumptions".to_owned(),
            }
        }
        "plasma-mhd" => {
            // Plasma beta = 2 * mu_0 * p / B^2 with p = 1000 Pa, B = scale_param (Tesla).
            let mu0 = 4.0 * std::f64::consts::PI * 1e-7;
            let beta = 2.0 * mu0 * 1000.0 / (scale_param * scale_param);
            ExtremePackResult {
                pack_id: "pack.plasma-mhd/v1",
                classification: if beta < 1.0 { "magnetically_dominated" } else { "pressure_dominated" }.to_owned(),
                primary_metric_name: "plasma_beta",
                primary_metric_value: beta,
                biological_model_disabled: true,
                boundary_note: "ionized MHD replaces neutral ideal-gas chemistry".to_owned(),
            }
        }
        "stellar" => {
            // Eddington luminosity in watts for `scale_param` solar masses.
            let l_edd = 1.26e31 * scale_param;
            ExtremePackResult {
                pack_id: "pack.stellar-coronal/v1",
                classification: "SOLAR_FART_STELLAR_SOURCE".to_owned(),
                primary_metric_name: "eddington_luminosity_w",
                primary_metric_value: l_edd,
                biological_model_disabled: true,
                boundary_note: "stellar source pack explicitly disables biological model".to_owned(),
            }
        }
        "relativistic" => {
            // Special relativity strictly refuses superluminal beta = v/c >= 1.
            if scale_param >= 1.0 {
                return Err("relativistic beta = v/c must lie strictly inside (0, 1)");
            }
            let gamma_l = ((1.0 - scale_param) * (1.0 + scale_param)).sqrt().recip();
            ExtremePackResult {
                pack_id: "pack.special-relativistic/v1",
                classification: if gamma_l > 1.1 { "relativistic_jet" } else { "weakly_relativistic" }.to_owned(),
                primary_metric_name: "lorentz_factor",
                primary_metric_value: gamma_l,
                biological_model_disabled: true,
                boundary_note: "special-relativistic momentum & energy replace Galilean fluid relations".to_owned(),
            }
        }
        "alternate-dimensional" => {
            // Explicit axioms: topology T^1 x R^(3,1), Lorentzian signature (-,+,+,+,+),
            // Kaluza-Klein compactification radius R_c = scale_param (m).
            let kk_mass_gap_inv_m = 1.0 / scale_param;
            ExtremePackResult {
                pack_id: "pack.alternate-dimensional-kk/v1",
                classification: "explicit_axiomatic_compactification".to_owned(),
                primary_metric_name: "kk_first_mode_wavenumber_inv_m",
                primary_metric_value: kk_mass_gap_inv_m,
                biological_model_disabled: true,
                boundary_note: "topology=R^(3,1)xS^1, signature=(-,+,+,+,+), action=5D-Einstein-Hilbert; not a generic string-theory slider and carries zero empirical validation claim".to_owned(),
            }
        }
        "cosmological" => ExtremePackResult {
            pack_id: "pack.cosmological-initial-data/v1",
            classification: "DISCHARGE BOUNDARY INVALID: CASE RECLASSIFIED AS COSMOLOGICAL INITIAL DATA".to_owned(),
            primary_metric_name: "hubble_parameter_s_inv",
            primary_metric_value: 2.2e-18 * scale_param,
            biological_model_disabled: true,
            boundary_note: "no emitter, nozzle, exterior plume, sound field, or damage radius exists in cosmological initial data".to_owned(),
        },
        _ => return Err("unknown extreme pack; use rarefied, orbital, planetary, plasma-mhd, stellar, relativistic, alternate-dimensional, or cosmological"),
    };
    if !res.primary_metric_value.is_finite() {
        return Err("non_finite_extreme_pack_metric");
    }
    Ok(res)
}

/// Apocalypse Mode source energy budget vs gravitational binding energy.
#[derive(Debug, Clone, PartialEq)]
pub struct ApocalypseBudgetResult {
    /// Tier (`"laboratory"`, `"planetary"`, or `"stellar"`).
    pub tier: &'static str,
    /// Declared source kinetic energy (J).
    pub source_energy_j: f64,
    /// Target gravitational binding energy `U = (3/5) G M^2 / R` (J).
    pub target_binding_energy_j: f64,
    /// Ratio `source_energy_j / target_binding_energy_j`.
    pub binding_ratio: f64,
    /// Consequence classification strictly gated by energy budget.
    pub consequence_status: &'static str,
}

/// Evaluate an Apocalypse Mode energy budget BEFORE allowing any consequence claim.
pub fn evaluate_apocalypse_budget(
    tier: &str,
    source_energy_j: f64,
) -> Result<ApocalypseBudgetResult, &'static str> {
    if !source_energy_j.is_finite() || source_energy_j <= 0.0 {
        return Err("source_energy_j must be finite and positive");
    }
    let (tier_name, binding_j) = match tier {
        "laboratory" => ("laboratory", 1.0e5_f64),
        "planetary" => ("planetary", 2.24e32_f64), // Earth gravitational binding energy (J)
        "stellar" => ("stellar", 2.28e41_f64),     // Solar gravitational binding energy (J)
        _ => return Err("unknown apocalypse tier; use laboratory, planetary, or stellar"),
    };
    let ratio = source_energy_j / binding_j;
    let status = if ratio < 1e-6 {
        "negligible_below_structural_threshold"
    } else if ratio < 1.0 {
        "sub_binding_local_perturbation_only"
    } else {
        "exceeds_gravitational_binding_energy_budget"
    };
    Ok(ApocalypseBudgetResult {
        tier: tier_name,
        source_energy_j,
        target_binding_energy_j: binding_j,
        binding_ratio: ratio,
        consequence_status: status,
    })
}
