//! Mucus/liquid thin-film lubrication, capillary liquid-bridge adhesion,
//! Pilch-Erdman/Ohnesorge entrainment screening, `DRO-001` isolated `d^2`
//! evaporation, and `DRO-002` sub-3-cell droplet refusal gate (`#101`).
//!
//! Literature references & nonclaims:
//! - Bhattacharya & Siegmund (2015), Biomech Model Mechanobiol (PMC4297746):
//!   contact + liquid-bridge adhesion in self-sustained oscillation
//!   (`phi_aq = 0.072 J/m^2`, `0.036 J/m^2` one-sided).
//! - Chan, Titze & Titze (1997), JASA: monotonic threshold pressure rise with
//!   mucosal fluid viscosity `mu_f`.
//! - Pilch & Erdman (1987) / NASA breakup criteria: `We_crit(Oh) = 12*(1 + 1.077*Oh^1.6)`.
//! - `h_f`, `mu_f`, `gamma_s`, `theta` are uncalibrated parameters with wide
//!   published vocal/soft-tissue spread (not measured anorectal clinical defaults).

use std::f64::consts::PI;

/// Physical benchmark constant: pure water surface tension at 293 K (`0.072 N/m`).
pub const AQUEOUS_SURFACE_TENSION_N_M: f64 = 0.072;

/// Thin-film & liquid-bridge interface parameters for wet compliant valves (`#101` Stage A).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WetFilmParams {
    /// Film thickness `h_f` on each contacting surface (m). `0.0` disables film forces.
    pub film_thickness_m: f64,
    /// Dynamic film viscosity `mu_f` (Pa*s). Typical airway mucus spread: `1e-3..1e-1` Pa*s.
    pub film_viscosity_pa_s: f64,
    /// Liquid-gas surface tension `gamma_s` (N/m). `0.0` disables capillary adhesion.
    pub surface_tension_n_m: f64,
    /// Equilibrium wetting contact angle `theta` (rad, in `[0, pi]`).
    pub contact_angle_rad: f64,
    /// Capillary contact-line length `L` (m, perimeter / slit length).
    pub wetting_length_m: f64,
    /// Axial contact strip width `w` along the channel flow direction (m).
    pub strip_width_m: f64,
    /// Wetted liquid-bridge planform area `A_w` (m^2).
    pub wetted_area_m2: f64,
    /// Critical bridge rupture gap `h_rupt` during separation (m).
    pub rupture_gap_m: f64,
    /// Film liquid density `rho_f` (kg/m^3).
    pub film_density_kg_m3: f64,
}

impl WetFilmParams {
    /// Dry zero-film configuration returning bit-exact zero capillary and squeeze-film forces.
    pub const fn dry() -> Self {
        Self {
            film_thickness_m: 0.0,
            film_viscosity_pa_s: 0.0,
            surface_tension_n_m: 0.0,
            contact_angle_rad: 0.0,
            wetting_length_m: 0.0,
            strip_width_m: 0.0,
            wetted_area_m2: 0.0,
            rupture_gap_m: 0.0,
            film_density_kg_m3: 1_000.0,
        }
    }

    /// Hydrated mucosal/aqueous teaching preset (`h_f = 15 um`, `mu_f = 12 mPa*s`, `gamma_s = 0.05 N/m`,
    /// uncalibrated soft-tissue range).
    pub fn mucosal_teaching_default(slit_length_m: f64, strip_width_m: f64) -> Self {
        let h_f = 1.5e-5;
        let l = slit_length_m.max(1.0e-4);
        let w = strip_width_m.max(1.0e-4);
        Self {
            film_thickness_m: h_f,
            film_viscosity_pa_s: 0.012,
            surface_tension_n_m: 0.050,
            contact_angle_rad: 0.45,
            wetting_length_m: l,
            strip_width_m: w,
            wetted_area_m2: l * w,
            rupture_gap_m: 6.0 * h_f,
            film_density_kg_m3: 1_000.0,
        }
    }

    /// Validate physical bounds (`NaN`, negative lengths/viscosity, out-of-range angles rejected).
    pub fn validate(&self) -> Result<(), String> {
        let checks = [
            ("film_thickness_m", self.film_thickness_m),
            ("film_viscosity_pa_s", self.film_viscosity_pa_s),
            ("surface_tension_n_m", self.surface_tension_n_m),
            ("contact_angle_rad", self.contact_angle_rad),
            ("wetting_length_m", self.wetting_length_m),
            ("strip_width_m", self.strip_width_m),
            ("wetted_area_m2", self.wetted_area_m2),
            ("rupture_gap_m", self.rupture_gap_m),
            ("film_density_kg_m3", self.film_density_kg_m3),
        ];
        for (name, val) in checks {
            if !val.is_finite() || val < 0.0 {
                return Err(format!(
                    "wet film parameter {name}={val} must be finite and >= 0"
                ));
            }
        }
        if self.contact_angle_rad > PI {
            return Err(format!(
                "contact_angle_rad={} must be in [0, pi]",
                self.contact_angle_rad
            ));
        }
        if self.film_density_kg_m3 <= 0.0 {
            return Err("film_density_kg_m3 must be > 0".to_owned());
        }
        Ok(())
    }

    /// True if all active wet-film effects are identically zero (`dry` limit).
    #[inline]
    pub fn is_dry(&self) -> bool {
        self.film_thickness_m == 0.0
            && self.film_viscosity_pa_s == 0.0
            && self.surface_tension_n_m == 0.0
    }

    /// Formation threshold when wetted surface layers merge (`2 * h_f`).
    #[inline]
    pub fn formation_gap_m(&self) -> f64 {
        2.0 * self.film_thickness_m.max(0.0)
    }

    /// Effective rupture gap (`>= formation_gap_m`), creating capillary hysteresis when stretched.
    #[inline]
    pub fn effective_rupture_gap_m(&self) -> f64 {
        self.rupture_gap_m.max(self.formation_gap_m() * 1.05)
    }

    /// Regularization gap height `h_min` preventing singular `1 / h^3` divergence during contact.
    #[inline]
    pub fn regularization_gap_m(&self) -> f64 {
        if self.film_thickness_m > 0.0 {
            self.film_thickness_m
        } else {
            1.0e-6
        }
    }
}

/// Static attractive capillary liquid-bridge force magnitude `F_cap >= 0` pulling the walls together:
/// `F_cap(h) = (2 * gamma_s * cos(theta) / h_reg) * A_w + 2 * gamma_s * L * cos(theta)`.
///
/// The Laplace pressure term `(2 * gamma_s * cos(theta) / h) * A_w` dominates over the
/// contact-line perimeter term `2 * gamma_s * L * cos(theta)` by `A_w / (h * L) >> 1`.
#[inline]
pub fn static_capillary_bridge_force_n(params: &WetFilmParams, gap_m: f64) -> f64 {
    if params.is_dry() || params.surface_tension_n_m == 0.0 {
        return 0.0;
    }
    let cos_theta = params.contact_angle_rad.cos();
    if cos_theta <= 0.0 {
        // Non-wetting angle does not form a tensile liquid bridge
        return 0.0;
    }
    let h_reg = gap_m.max(params.regularization_gap_m());
    let laplace_n = (2.0 * params.surface_tension_n_m * cos_theta / h_reg) * params.wetted_area_m2;
    let line_n = 2.0 * params.surface_tension_n_m * params.wetting_length_m * cos_theta;
    (laplace_n + line_n).max(0.0)
}

/// Instantaneous Reynolds parallel-strip squeeze-film damping coefficient `C_sq(h) = mu_f * L * w^3 / h_reg^3`
/// (`N*s/m`), such that `F_sq = C_sq(h) * h_dot` resists closing (`h_dot < 0`) and resists opening (`h_dot > 0`).
#[inline]
pub fn reynolds_squeeze_damping_n_s_m(params: &WetFilmParams, gap_m: f64) -> f64 {
    if params.is_dry() || params.film_viscosity_pa_s == 0.0 {
        return 0.0;
    }
    // Squeeze film turns off once gap grows well beyond lubrication regime (> 20 * max(h_rupt, w))
    let cutoff = (params.effective_rupture_gap_m() * 4.0).max(params.strip_width_m * 0.5);
    if cutoff <= 0.0 || gap_m > cutoff {
        return 0.0;
    }
    let h_reg = gap_m.max(params.regularization_gap_m());
    params.film_viscosity_pa_s * params.wetting_length_m * params.strip_width_m.powi(3)
        / h_reg.powi(3)
}

/// Instantaneous Reynolds squeeze-film force resisting relative motion (`N`, opposing `gap_vel_m_s`).
#[inline]
pub fn reynolds_squeeze_film_force_n(params: &WetFilmParams, gap_m: f64, gap_vel_m_s: f64) -> f64 {
    reynolds_squeeze_damping_n_s_m(params, gap_m) * gap_vel_m_s
}

/// Hysteretic liquid-bridge tracker across approach, contact, and separation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CapillaryBridgeTracker {
    /// True while a continuous liquid meniscus connects the walls.
    pub bridge_active: bool,
    /// Minimum gap observed since last rupture.
    pub min_gap_m: f64,
}

impl Default for CapillaryBridgeTracker {
    fn default() -> Self {
        Self {
            bridge_active: false,
            min_gap_m: f64::INFINITY,
        }
    }
}

impl CapillaryBridgeTracker {
    /// Advance bridge formation/rupture state at `(gap_m, gap_vel_m_s)` and return active inward
    /// capillary force `F_cap >= 0` (pulling the gap closed).
    pub fn evaluate_and_update(
        &mut self,
        params: &WetFilmParams,
        gap_m: f64,
        gap_vel_m_s: f64,
    ) -> f64 {
        if params.is_dry() || params.surface_tension_n_m == 0.0 {
            self.bridge_active = false;
            return 0.0;
        }
        let h_form = params.formation_gap_m();
        let h_rupt = params.effective_rupture_gap_m();
        if gap_m <= h_form {
            self.bridge_active = true;
            if gap_m < self.min_gap_m {
                self.min_gap_m = gap_m;
            }
        } else if self.bridge_active && gap_m > h_rupt && gap_vel_m_s >= 0.0 {
            self.bridge_active = false;
            self.min_gap_m = f64::INFINITY;
        }
        if self.bridge_active {
            static_capillary_bridge_force_n(params, gap_m)
        } else {
            0.0
        }
    }
}

/// Nondimensional wet-interface diagnostic groups (`#101` section 3).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WetFilmGroups {
    /// Capillary number `Ca = mu_f * |h_dot| / gamma_s`.
    pub capillary_number: f64,
    /// Squeeze number `sigma_sq = 12 * mu_f * omega * w^2 / (p_a * h_f^2)`.
    pub squeeze_number: f64,
    /// Film Ohnesorge number `Oh = mu_f / sqrt(rho_f * gamma_s * l_char)`.
    pub ohnesorge_number: f64,
    /// Gas-on-film aerodynamic Weber number `We = rho_g * U_g^2 * l_char / gamma_s`.
    pub weber_number: f64,
    /// Ratio of Laplace term to perimeter contact-line term `(A_w / h) / L`.
    pub laplace_to_line_ratio: f64,
}

/// Compute nondimensional wet-interface numbers given representative jet & oscillation scales.
pub fn compute_wet_film_groups(
    params: &WetFilmParams,
    gap_speed_m_s: f64,
    angular_freq_rad_s: f64,
    ambient_pressure_pa: f64,
    gas_density_kg_m3: f64,
    gas_velocity_m_s: f64,
    char_length_m: f64,
) -> WetFilmGroups {
    let gamma = params.surface_tension_n_m.max(1.0e-12);
    let l_char = char_length_m.max(1.0e-9);
    let h_ref = params.regularization_gap_m();
    let ca = if params.surface_tension_n_m > 0.0 {
        params.film_viscosity_pa_s * gap_speed_m_s.abs() / gamma
    } else {
        0.0
    };
    let sigma_sq = if params.film_thickness_m > 0.0 && ambient_pressure_pa > 0.0 {
        12.0 * params.film_viscosity_pa_s * angular_freq_rad_s.abs() * params.strip_width_m.powi(2)
            / (ambient_pressure_pa * h_ref * h_ref)
    } else {
        0.0
    };
    let oh = if params.surface_tension_n_m > 0.0 {
        params.film_viscosity_pa_s / (params.film_density_kg_m3 * gamma * l_char).sqrt()
    } else {
        0.0
    };
    let we = if params.surface_tension_n_m > 0.0 {
        gas_density_kg_m3.max(0.0) * gas_velocity_m_s * gas_velocity_m_s * l_char / gamma
    } else {
        0.0
    };
    let ratio = if params.wetting_length_m > 0.0 {
        params.wetted_area_m2 / (h_ref * params.wetting_length_m)
    } else {
        0.0
    };
    WetFilmGroups {
        capillary_number: ca,
        squeeze_number: sigma_sq,
        ohnesorge_number: oh,
        weber_number: we,
        laplace_to_line_ratio: ratio,
    }
}

/// Manufactured-solution / closed-cycle verification result for squeeze film & capillary hysteresis.
#[derive(Clone, Debug, PartialEq)]
pub struct SqueezeFilmMmsReport {
    /// Step size `dt` used (s).
    pub dt_s: f64,
    /// Relative L2 force error against analytic Reynolds formula on prescribed gap `h(t)`.
    pub relative_l2_force_error: f64,
    /// Integrated cyclic squeeze-film energy dissipation (J) strictly > 0.
    pub cyclic_squeeze_dissipation_j: f64,
    /// Integrated closed-loop capillary hysteresis work `\oint F_cap dh` (J) strictly > 0 when wet.
    pub cyclic_capillary_hysteresis_j: f64,
    /// Analytic trapezoid value of `\int_{h_form}^{h_rupt} F_cap(h) dh` for exact check (J).
    pub analytic_capillary_hysteresis_j: f64,
}

/// Verify squeeze-film dynamics and capillary bridge hysteresis on a prescribed smooth cycle
/// `h(t) = h_mid - amp * cos(omega * t)` spanning `t in [0, 2*pi/omega]` (starts at `h_min`, opens to `h_max`, closes to `h_min`).
pub fn verify_squeeze_film_and_hysteresis(
    params: &WetFilmParams,
    h_min_m: f64,
    h_max_m: f64,
    freq_hz: f64,
    steps_per_cycle: usize,
) -> Result<SqueezeFilmMmsReport, String> {
    params.validate()?;
    if steps_per_cycle < 16 || !(h_max_m > h_min_m && h_min_m > 0.0 && freq_hz > 0.0) {
        return Err("invalid MMS oscillation parameters".to_owned());
    }
    let omega = 2.0 * PI * freq_hz;
    let h_mid = 0.5 * (h_min_m + h_max_m);
    let amp = 0.5 * (h_max_m - h_min_m);
    let period = 1.0 / freq_hz;
    let dt = period / steps_per_cycle as f64;

    let h_of = |t: f64| -> f64 { h_mid - amp * (omega * t).cos() };
    let hdot_of = |t: f64| -> f64 { amp * omega * (omega * t).sin() };

    let mut tracker = CapillaryBridgeTracker::default();
    // Seed initial closed state at t=0 (h = h_min)
    let _ = tracker.evaluate_and_update(params, h_of(0.0), 0.0);

    let mut l2_err_sq = 0.0;
    let mut l2_ref_sq = 0.0;
    let mut d_sq = 0.0;
    let mut w_cap = 0.0;

    for i in 0..steps_per_cycle {
        let t0 = i as f64 * dt;
        let tm = t0 + 0.5 * dt;
        let h0 = h_of(t0);
        let h1 = h_of(t0 + dt);
        let hm = h_of(tm);
        // Discrete finite-difference velocity vs exact derivative checks order-2 convergence
        let v_fd = (h1 - h0) / dt;
        let v_exact = hdot_of(tm);
        let f_num = reynolds_squeeze_film_force_n(params, hm, v_fd);
        let f_exact = reynolds_squeeze_film_force_n(params, hm, v_exact);
        l2_err_sq += (f_num - f_exact).powi(2);
        l2_ref_sq += f_exact.powi(2);

        d_sq += f_exact * (h1 - h0);
        let f_cap = tracker.evaluate_and_update(params, hm, v_exact);
        w_cap += f_cap * (h1 - h0);
    }

    // Analytic closed-loop integral \int_{h_form}^{h_rupt} F_cap(h) dh when loop crosses both
    let h_form = params.formation_gap_m().clamp(h_min_m, h_max_m);
    let h_rupt = params.effective_rupture_gap_m().clamp(h_min_m, h_max_m);
    let analytic_hyst =
        if params.is_dry() || params.contact_angle_rad.cos() <= 0.0 || h_rupt <= h_form {
            0.0
        } else {
            let cos_t = params.contact_angle_rad.cos();
            let a = 2.0 * params.surface_tension_n_m * cos_t * params.wetted_area_m2;
            let b = 2.0 * params.surface_tension_n_m * cos_t * params.wetting_length_m;
            // Closed cycle integrates f_cap on opening (h_min -> h_rupt) minus closing (h_form -> h_min), leaving [h_form, h_rupt]
            a * (h_rupt.max(params.regularization_gap_m())
                / h_form.max(params.regularization_gap_m()))
            .ln()
                + b * (h_rupt - h_form)
        };

    Ok(SqueezeFilmMmsReport {
        dt_s: dt,
        relative_l2_force_error: if l2_ref_sq > 0.0 {
            (l2_err_sq / l2_ref_sq).sqrt()
        } else {
            0.0
        },
        cyclic_squeeze_dissipation_j: d_sq,
        cyclic_capillary_hysteresis_j: w_cap,
        analytic_capillary_hysteresis_j: analytic_hyst,
    })
}

/// Stage B probabilistic aerodynamic film entrainment / droplet breakup screening (`#101`).
#[derive(Clone, Debug, PartialEq)]
pub struct EntrainmentBreakupScreening {
    /// Aerodynamic gas Weber number `We = rho_g * U_g^2 * ell / gamma_s`.
    pub weber_number: f64,
    /// Film Ohnesorge number `Oh = mu_f / sqrt(rho_f * gamma_s * ell)`.
    pub ohnesorge_number: f64,
    /// Pilch-Erdman viscosity-modified critical Weber number `12 * (1 + 1.077 * Oh^1.6)`.
    pub critical_weber_number: f64,
    /// Smooth probabilistic entrainment likelihood `[0, 1]` (never a sharp Boolean wall).
    pub breakup_probability: f64,
    /// Declared probabilistic regime label.
    pub regime_label: String,
    /// Cutoff and physics nonclaim statement.
    pub nonclaim: String,
}

/// Assess Stage B droplet breakup / entrainment likelihood using Pilch-Erdman `We_crit(Oh)`.
pub fn evaluate_entrainment_breakup(
    params: &WetFilmParams,
    gas_density_kg_m3: f64,
    gas_velocity_m_s: f64,
    char_length_m: f64,
) -> Result<EntrainmentBreakupScreening, String> {
    params.validate()?;
    if params.is_dry() || params.surface_tension_n_m == 0.0 {
        return Ok(EntrainmentBreakupScreening {
            weber_number: 0.0,
            ohnesorge_number: 0.0,
            critical_weber_number: 12.0,
            breakup_probability: 0.0,
            regime_label: "not-applicable-dry-interface".to_owned(),
            nonclaim: "Zero surface film; Stage B droplet entrainment not active.".to_owned(),
        });
    }
    let l_char = char_length_m.max(params.film_thickness_m).max(1.0e-7);
    let we = gas_density_kg_m3.max(0.0) * gas_velocity_m_s * gas_velocity_m_s * l_char
        / params.surface_tension_n_m;
    let oh = params.film_viscosity_pa_s
        / (params.film_density_kg_m3 * params.surface_tension_n_m * l_char).sqrt();
    // Pilch & Erdman (1987) viscosity-damped breakup threshold
    let we_crit = 12.0 * (1.0 + 1.077 * oh.powf(1.6));
    let scale = (0.3 * we_crit).max(1.0);
    let prob = 1.0 / (1.0 + (-(we - we_crit) / scale).exp());
    let regime = if we < 0.5 * we_crit {
        "subcritical-attached-film"
    } else if we < we_crit {
        "transitional-oscillatory-ligament"
    } else if we < 4.0 * we_crit {
        "bag-and-stamen-breakup-likely"
    } else {
        "stripping-mist-breakup-likely"
    };
    Ok(EntrainmentBreakupScreening {
        weber_number: we,
        ohnesorge_number: oh,
        critical_weber_number: we_crit,
        breakup_probability: prob,
        regime_label: regime.to_owned(),
        nonclaim: "Probabilistic We_crit(Oh) correlation (Pilch & Erdman 1987; NASA breakup memo); viscosity shifts breakup continuously so Weber alone is not a Boolean cutoff, and sub-grid droplet counts below 3 cells are refused per DRO-002.".to_owned(),
    })
}

/// Result of `DRO-001` isolated `d^2`-law droplet evaporation verification.
#[derive(Clone, Debug, PartialEq)]
pub struct DropletEvaporationResult {
    /// Initial droplet diameter `d0` (m).
    pub initial_diameter_m: f64,
    /// Final droplet diameter `d(t)` (m).
    pub final_diameter_m: f64,
    /// Analytic `d^2(t) = max(d0^2 - K*t, 0)` (m^2).
    pub analytic_d2_m2: f64,
    /// Integrated `d^2(t)` from RK4/midpoint `d(d^2)/dt = -K` (m^2).
    pub numerical_d2_m2: f64,
    /// Relative error `|d^2_num - d^2_analytic| / d0^2`.
    pub relative_d2_error: f64,
    /// Total evaporated liquid mass (kg).
    pub evaporated_mass_kg: f64,
    /// Total latent energy absorbed `m_evap * h_fg` (J).
    pub latent_energy_j: f64,
    /// Relative discrepancy between discrete latent heat and `delta_m * h_fg`.
    pub latent_energy_residual_rel: f64,
}

/// Verify `DRO-001` isolated droplet `d^2`-law evaporation and latent-heat transfer budget.
pub fn simulate_isolated_droplet_evaporation_dro001(
    initial_diameter_m: f64,
    evaporation_constant_m2_s: f64,
    liquid_density_kg_m3: f64,
    latent_heat_j_kg: f64,
    duration_s: f64,
    steps: usize,
) -> Result<DropletEvaporationResult, String> {
    if !(initial_diameter_m.is_finite()
        && initial_diameter_m > 0.0
        && evaporation_constant_m2_s.is_finite()
        && evaporation_constant_m2_s >= 0.0
        && liquid_density_kg_m3.is_finite()
        && liquid_density_kg_m3 > 0.0
        && latent_heat_j_kg.is_finite()
        && latent_heat_j_kg >= 0.0
        && duration_s.is_finite()
        && duration_s >= 0.0
        && steps >= 1)
    {
        return Err("invalid DRO-001 evaporation inputs".to_owned());
    }
    let dt = duration_s / steps as f64;
    let d0_sq = initial_diameter_m * initial_diameter_m;
    let mut d_sq = d0_sq;
    let mut latent_acc = 0.0;
    let mass_of_d2 = |ds: f64| -> f64 {
        let d = ds.max(0.0).sqrt();
        liquid_density_kg_m3 * (PI / 6.0) * d * d * d
    };
    let m0 = mass_of_d2(d0_sq);
    for _ in 0..steps {
        let prev_m = mass_of_d2(d_sq);
        d_sq = (d_sq - evaporation_constant_m2_s * dt).max(0.0);
        let new_m = mass_of_d2(d_sq);
        latent_acc += (prev_m - new_m) * latent_heat_j_kg;
    }
    let analytic_d2 = (d0_sq - evaporation_constant_m2_s * duration_s).max(0.0);
    let final_d = d_sq.sqrt();
    let m_final = mass_of_d2(d_sq);
    let evap_mass = (m0 - m_final).max(0.0);
    let exact_latent = evap_mass * latent_heat_j_kg;
    let rel_lat = if exact_latent > 0.0 {
        (latent_acc - exact_latent).abs() / exact_latent
    } else {
        0.0
    };
    Ok(DropletEvaporationResult {
        initial_diameter_m,
        final_diameter_m: final_d,
        analytic_d2_m2: analytic_d2,
        numerical_d2_m2: d_sq,
        relative_d2_error: (d_sq - analytic_d2).abs() / d0_sq.max(1.0e-30),
        evaporated_mass_kg: evap_mass,
        latent_energy_j: latent_acc,
        latent_energy_residual_rel: rel_lat,
    })
}

/// Resolution check verdict for `DRO-002` droplet breakup reporting.
#[derive(Clone, Debug, PartialEq)]
pub struct DropletResolutionGateDro002 {
    /// Representative droplet diameter `d_32` (m).
    pub droplet_diameter_m: f64,
    /// Grid / parcel resolution cell spacing `dx` (m).
    pub grid_cell_size_m: f64,
    /// Cells per representative droplet `d_32 / dx`.
    pub cells_per_droplet: f64,
    /// True iff `cells_per_droplet >= 3.0` (minimum non-artifactual resolution).
    pub resolved: bool,
    /// Estimated parcel/droplet count when resolved (`None` / refused below 3 grid cells).
    pub droplet_count_estimate: Option<f64>,
    /// Explicit refusal or acceptance explanation citing `DRO-002`.
    pub verdict_reason: String,
}

/// Enforce `DRO-002`: refuse any numerical droplet count when a droplet spans fewer than `3.0` grid cells,
/// preventing nonconvergent three-cell grid-peak artifacts from claiming physical validation.
pub fn gate_droplet_count_dro002(
    droplet_diameter_m: f64,
    grid_cell_size_m: f64,
    entrained_liquid_volume_m3: f64,
) -> Result<DropletResolutionGateDro002, String> {
    if !(droplet_diameter_m.is_finite()
        && droplet_diameter_m > 0.0
        && grid_cell_size_m.is_finite()
        && grid_cell_size_m > 0.0
        && entrained_liquid_volume_m3.is_finite()
        && entrained_liquid_volume_m3 >= 0.0)
    {
        return Err("invalid DRO-002 droplet resolution inputs".to_owned());
    }
    let cells = droplet_diameter_m / grid_cell_size_m;
    if cells < 3.0 {
        return Ok(DropletResolutionGateDro002 {
            droplet_diameter_m,
            grid_cell_size_m,
            cells_per_droplet: cells,
            resolved: false,
            droplet_count_estimate: None,
            verdict_reason: format!(
                "DRO-002 refusal: feature spans {cells:.2} cells (< 3.0 minimum reliable feature size); droplet count withheld to avoid numerical grid-peak artifact"
            ),
        });
    }
    let single_vol = (PI / 6.0) * droplet_diameter_m.powi(3);
    let count = entrained_liquid_volume_m3 / single_vol.max(1.0e-30);
    Ok(DropletResolutionGateDro002 {
        droplet_diameter_m,
        grid_cell_size_m,
        cells_per_droplet: cells,
        resolved: true,
        droplet_count_estimate: Some(count),
        verdict_reason: format!("DRO-002 resolved: {cells:.2} cells/droplet (>= 3.0 threshold)"),
    })
}
