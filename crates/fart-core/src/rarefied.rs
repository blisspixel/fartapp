//! Rarefied gas dynamics (#107): Knudsen classification, Maxwell velocity slip
//! and Smoluchowski temperature-jump conductance corrections, free-molecular
//! effusion with Clausing transmission factor, seeded MolFlow-style test-particle
//! Monte Carlo cross-check, honest transitional DSMC refusals, and MEMS/cryo presets
//! (`#![forbid(unsafe_code)]`, zero external crates).

use std::f64::consts::PI;

use crate::prng::{Philox4x32, Seed256};

/// Free-molecular / slip / transitional / continuum regime classification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KnudsenRegime {
    /// `Kn < 0.01`: classical Navier-Stokes continuum with negligible boundary slip.
    Continuum,
    /// `0.01 <= Kn < 0.1`: continuum interior with Maxwell velocity slip & temperature jump.
    SlipFlow,
    /// `0.1 <= Kn < 10.0`: translational/kinetic transition where DSMC is required.
    TransitionalDsmcRequired,
    /// `Kn >= 10.0`: collisionless effusion + geometry Clausing transmission.
    FreeMolecular,
}

impl KnudsenRegime {
    /// Stable wire identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Continuum => "continuum",
            Self::SlipFlow => "slip_flow",
            Self::TransitionalDsmcRequired => "transitional_dsmc_required",
            Self::FreeMolecular => "free_molecular",
        }
    }
}

/// Classify finite non-negative Knudsen number `Kn = lambda / L`.
pub fn classify_knudsen(kn: f64) -> Result<KnudsenRegime, String> {
    if !kn.is_finite() || kn < 0.0 {
        return Err("knudsen_number must be finite and >= 0".to_owned());
    }
    if kn < 0.01 {
        Ok(KnudsenRegime::Continuum)
    } else if kn < 0.1 {
        Ok(KnudsenRegime::SlipFlow)
    } else if kn < 10.0 {
        Ok(KnudsenRegime::TransitionalDsmcRequired)
    } else {
        Ok(KnudsenRegime::FreeMolecular)
    }
}

/// Request for Maxwell first-order slip and temperature-jump conductance correction (`Kn < 0.1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlipFlowRequest {
    /// Knudsen number `Kn = lambda / D` (must satisfy `0 <= Kn < 0.1`).
    pub knudsen_number: f64,
    /// Tangential momentum accommodation coefficient `sigma_v in (0.1, 1.0]`.
    pub tangential_momentum_accommodation: f64,
    /// Thermal accommodation coefficient `sigma_t in (0.1, 1.0]`.
    pub thermal_accommodation: f64,
    /// Adiabatic index `gamma > 1.0`.
    pub gamma: f64,
    /// Prandtl number `Pr > 0.1`.
    pub prandtl: f64,
    /// Uncorrected Poiseuille/orifice baseline conductance (m^3/s).
    pub continuum_conductance_m3_s: f64,
}

impl Default for SlipFlowRequest {
    fn default() -> Self {
        Self {
            knudsen_number: 0.03,
            tangential_momentum_accommodation: 1.0,
            thermal_accommodation: 1.0,
            gamma: 1.4,
            prandtl: 0.71,
            continuum_conductance_m3_s: 1.0e-4,
        }
    }
}

/// Output of Maxwell slip and Smoluchowski temperature-jump correction.
#[derive(Clone, Debug, PartialEq)]
pub struct SlipFlowReport {
    /// Classified regime (`"continuum"` or `"slip_flow"`).
    pub regime: &'static str,
    /// Input Knudsen number.
    pub knudsen_number: f64,
    /// First-order Maxwell conductance multiplier `1 + 4 * ((2 - sigma_v)/sigma_v) * Kn`.
    pub maxwell_slip_multiplier: f64,
    /// Relative conductance enhancement `maxwell_slip_multiplier - 1`.
    pub relative_conductance_correction: f64,
    /// Smoluchowski temperature-jump wall factor `1 + ((2-sigma_t)/sigma_t)*(2*gamma/(gamma+1))*(Kn/Pr)`.
    pub temperature_jump_factor: f64,
    /// Slip-corrected conductance (m^3/s).
    pub corrected_conductance_m3_s: f64,
}

/// Compute first-order Maxwell slip and temperature-jump conductance corrections (`0 <= Kn < 0.1`).
/// Refuses transitional (`0.1 <= Kn < 10`) naming DSMC, and free-molecular (`Kn >= 10`) naming effusion.
pub fn evaluate_slip_flow(req: &SlipFlowRequest) -> Result<SlipFlowReport, String> {
    let regime = classify_knudsen(req.knudsen_number)?;
    match regime {
        KnudsenRegime::TransitionalDsmcRequired => {
            return Err(format!(
                "refused in transitional regime (Kn={}): continuum slip model breaks down; DSMC method required",
                req.knudsen_number
            ));
        }
        KnudsenRegime::FreeMolecular => {
            return Err(format!(
                "refused in free-molecular regime (Kn={}): use evaluate_free_molecular_effusion",
                req.knudsen_number
            ));
        }
        KnudsenRegime::Continuum | KnudsenRegime::SlipFlow => {}
    }
    if !req.tangential_momentum_accommodation.is_finite()
        || !(0.1..=1.0).contains(&req.tangential_momentum_accommodation)
    {
        return Err("tangential_momentum_accommodation must be finite in [0.1, 1.0]".to_owned());
    }
    if !req.thermal_accommodation.is_finite() || !(0.1..=1.0).contains(&req.thermal_accommodation) {
        return Err("thermal_accommodation must be finite in [0.1, 1.0]".to_owned());
    }
    if !req.gamma.is_finite() || !(1.05..=2.0).contains(&req.gamma) {
        return Err("gamma must be finite in [1.05, 2.0]".to_owned());
    }
    if !req.prandtl.is_finite() || !(0.1..=2.0).contains(&req.prandtl) {
        return Err("prandtl must be finite in [0.1, 2.0]".to_owned());
    }
    if !req.continuum_conductance_m3_s.is_finite() || req.continuum_conductance_m3_s <= 0.0 {
        return Err("continuum_conductance_m3_s must be finite and > 0".to_owned());
    }

    let kn = req.knudsen_number;
    let slip_coeff =
        (2.0 - req.tangential_momentum_accommodation) / req.tangential_momentum_accommodation;
    let mult = 1.0 + 4.0 * slip_coeff * kn;
    let jump_coeff = ((2.0 - req.thermal_accommodation) / req.thermal_accommodation)
        * (2.0 * req.gamma / (req.gamma + 1.0))
        / req.prandtl;
    let temp_jump = 1.0 + jump_coeff * kn;
    Ok(SlipFlowReport {
        regime: regime.as_str(),
        knudsen_number: kn,
        maxwell_slip_multiplier: mult,
        relative_conductance_correction: mult - 1.0,
        temperature_jump_factor: temp_jump,
        corrected_conductance_m3_s: req.continuum_conductance_m3_s * mult,
    })
}

/// View factor between two unit-radius coaxial parallel disks separated by normalized distance `z = x / R`.
fn coaxial_disk_view_factor(z: f64) -> f64 {
    0.5 * (2.0 + z * z - z * (z * z + 4.0).sqrt())
}

/// Negative derivative `-Phi'(z)` = `2 * (ring -> disk view factor at distance z)`.
fn coaxial_neg_dphi(z: f64) -> f64 {
    (z * z + 2.0) / (z * z + 4.0).sqrt() - z
}

/// Second derivative `Phi''(z)` = `2 * (ring -> ring exchange kernel per unit length)`.
fn coaxial_d2phi(z: f64) -> f64 {
    1.0 - (z * z * z + 6.0 * z) / (z * z + 4.0).powf(1.5)
}

/// Exact numerical solution of Clausing's (1932) integral equation for the
/// free-molecular transmission probability `W(L/R)` through a circular cylinder
/// (`0.0` gives `1.0` for an ideal thin orifice).
pub fn clausing_factor_cylinder(length_over_radius: f64) -> Result<f64, String> {
    if !length_over_radius.is_finite() || length_over_radius < 0.0 || length_over_radius > 10_000.0
    {
        return Err("length_over_radius must be finite in [0, 10000]".to_owned());
    }
    if length_over_radius == 0.0 {
        return Ok(1.0);
    }
    if length_over_radius > 100.0 {
        // Long-tube Knudsen asymptotic limit W ~ 8 / (3 * L/R).
        return Ok(8.0 / (3.0 * length_over_radius + 8.0));
    }

    let l = length_over_radius;
    let n = 48usize;
    let h = l / n as f64;
    let mut mat = vec![vec![0.0_f64; n]; n];
    let mut rhs = vec![0.0_f64; n];
    for (i, row) in mat.iter_mut().enumerate() {
        let xi = (i as f64 + 0.5) * h;
        rhs[i] = 0.5 * coaxial_neg_dphi(l - xi);
        for (j, cell) in row.iter_mut().enumerate() {
            let mut k_ij = if i == j {
                // Exact integral of 0.5 * Phi''(|x - y|) over [-h/2, +h/2] around singularity-free peak.
                coaxial_neg_dphi(0.0) - coaxial_neg_dphi(0.5 * h)
            } else {
                let xj = (j as f64 + 0.5) * h;
                0.5 * coaxial_d2phi((xi - xj).abs()) * h
            };
            if i != j {
                // Midpoint agrees to O(h^2); clamp positive kernel weight cleanly.
                k_ij = k_ij.max(0.0);
            }
            *cell = if i == j { 1.0 - k_ij } else { -k_ij };
        }
    }

    // Gauss-Seidel / damped Jacobi converges in < 30 sweeps since spectral radius <= 1 - exit_prob < 1.
    let mut p_wall = vec![0.5_f64; n];
    for _ in 0..400 {
        let mut max_diff = 0.0_f64;
        for i in 0..n {
            let mut sum = rhs[i];
            for j in 0..n {
                if i != j {
                    sum -= mat[i][j] * p_wall[j];
                }
            }
            let next = (sum / mat[i][i]).clamp(0.0, 1.0);
            max_diff = max_diff.max((next - p_wall[i]).abs());
            p_wall[i] = next;
        }
        if max_diff < 1e-12 {
            break;
        }
    }

    let mut w = coaxial_disk_view_factor(l);
    for (i, &pi) in p_wall.iter().enumerate() {
        let xi = (i as f64 + 0.5) * h;
        let dphi_l = coaxial_neg_dphi(xi - 0.0);
        let _ = dphi_l;
        let w_cell =
            coaxial_disk_view_factor(i as f64 * h) - coaxial_disk_view_factor((i as f64 + 1.0) * h);
        w += w_cell * pi;
    }
    Ok(w.clamp(0.0, 1.0))
}

/// Request for free-molecular effusion blowdown (`Kn >= 10`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FreeMolecularRequest {
    /// Knudsen number `Kn >= 10.0`.
    pub knudsen_number: f64,
    /// Upstream reservoir pressure `p` (Pa).
    pub upstream_pressure_pa: f64,
    /// Downstream pressure `p_amb >= 0` (Pa).
    pub downstream_pressure_pa: f64,
    /// Gas temperature `T` (K).
    pub temperature_k: f64,
    /// Specific gas constant `R_s = R_univ / M` (J/(kg*K)).
    pub specific_gas_constant_j_kg_k: f64,
    /// Opening cross-sectional area `A` (m^2).
    pub area_m2: f64,
    /// Reservoir volume `V` (m^3).
    pub volume_m3: f64,
    /// Cylindrical channel length-to-radius `L/R` (`0.0` for thin ideal orifice).
    pub length_over_radius: f64,
}

impl Default for FreeMolecularRequest {
    fn default() -> Self {
        Self {
            knudsen_number: 50.0,
            upstream_pressure_pa: 1.0,
            downstream_pressure_pa: 0.0,
            temperature_k: 293.15,
            specific_gas_constant_j_kg_k: 287.05,
            area_m2: 1.0e-6,
            volume_m3: 1.0e-4,
            length_over_radius: 0.0,
        }
    }
}

/// Result of free-molecular effusion clock with Clausing transmission factor.
#[derive(Clone, Debug, PartialEq)]
pub struct FreeMolecularReport {
    /// Classified regime (`"free_molecular"`).
    pub regime: &'static str,
    /// Analytic Clausing transmission probability `W in (0, 1]` (`1.0` for thin orifice).
    pub clausing_transmission_prob: f64,
    /// Initial mass effusion rate `dm/dt = W * (p - p_amb) * A / sqrt(2 * pi * R_s * T)` (kg/s).
    pub initial_mass_flux_kg_s: f64,
    /// Isothermal free-molecular pumpdown time constant `tau = V / (W * A) * sqrt(2 * pi / (R_s * T))` (s).
    pub tau_effusion_s: f64,
    /// `t_90 = tau * ln(10)` (s).
    pub t_90_s: f64,
    /// `t_99 = tau * ln(100)` (s).
    pub t_99_s: f64,
}

/// Compute exact free-molecular effusion rate and exponential pumpdown milestones (`Kn >= 10`).
/// Refuses transitional (`0.1 <= Kn < 10`) naming DSMC.
pub fn evaluate_free_molecular_effusion(
    req: &FreeMolecularRequest,
) -> Result<FreeMolecularReport, String> {
    match classify_knudsen(req.knudsen_number)? {
        KnudsenRegime::FreeMolecular => {}
        KnudsenRegime::TransitionalDsmcRequired => {
            return Err(format!(
                "refused in transitional regime (Kn={}): DSMC solver required before effusion approximation applies",
                req.knudsen_number
            ));
        }
        other => {
            return Err(format!(
                "free-molecular effusion requires Kn >= 10 (got regime {} at Kn={})",
                other.as_str(),
                req.knudsen_number
            ));
        }
    }
    if !req.upstream_pressure_pa.is_finite() || req.upstream_pressure_pa <= 0.0 {
        return Err("upstream_pressure_pa must be finite and > 0".to_owned());
    }
    if !req.downstream_pressure_pa.is_finite()
        || req.downstream_pressure_pa < 0.0
        || req.downstream_pressure_pa >= req.upstream_pressure_pa
    {
        return Err(
            "downstream_pressure_pa must be finite in [0, upstream_pressure_pa)".to_owned(),
        );
    }
    if !req.temperature_k.is_finite() || req.temperature_k <= 0.0 {
        return Err("temperature_k must be finite and > 0".to_owned());
    }
    if !req.specific_gas_constant_j_kg_k.is_finite() || req.specific_gas_constant_j_kg_k <= 0.0 {
        return Err("specific_gas_constant_j_kg_k must be finite and > 0".to_owned());
    }
    if !req.area_m2.is_finite() || req.area_m2 <= 0.0 {
        return Err("area_m2 must be finite and > 0".to_owned());
    }
    if !req.volume_m3.is_finite() || req.volume_m3 <= 0.0 {
        return Err("volume_m3 must be finite and > 0".to_owned());
    }

    let w = clausing_factor_cylinder(req.length_over_radius)?;
    let dp = req.upstream_pressure_pa - req.downstream_pressure_pa;
    let denom = (2.0 * PI * req.specific_gas_constant_j_kg_k * req.temperature_k).sqrt();
    let mdot = w * dp * req.area_m2 / denom;
    let tau = (req.volume_m3 / (w * req.area_m2))
        * (2.0 * PI / (req.specific_gas_constant_j_kg_k * req.temperature_k)).sqrt();
    Ok(FreeMolecularReport {
        regime: KnudsenRegime::FreeMolecular.as_str(),
        clausing_transmission_prob: w,
        initial_mass_flux_kg_s: mdot,
        tau_effusion_s: tau,
        t_90_s: tau * 10.0_f64.ln(),
        t_99_s: tau * 100.0_f64.ln(),
    })
}

/// Request for seeded MolFlow-style test-particle Monte Carlo (TPMC) check of cylindrical transmission.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TpmcRequest {
    /// Channel length-to-radius `L/R >= 0`.
    pub length_over_radius: f64,
    /// Number of test particles to simulate (`100..=200_000`).
    pub particle_count: usize,
    /// Deterministic Philox seed.
    pub seed: u64,
}

impl Default for TpmcRequest {
    fn default() -> Self {
        Self {
            length_over_radius: 1.0,
            particle_count: 10_000,
            seed: 42,
        }
    }
}

/// Outcome of seeded TPMC cosine-law check alongside Clausing analytical value.
#[derive(Clone, Debug, PartialEq)]
pub struct TpmcReport {
    /// Channel length-to-radius `L/R`.
    pub length_over_radius: f64,
    /// Deterministic seed recorded for replay.
    pub seed: u64,
    /// Particle count launched.
    pub particle_count: usize,
    /// Transmitted particle count.
    pub transmitted_count: usize,
    /// Binomial TPMC transmission estimate.
    pub transmission_prob: f64,
    /// Standard error `sqrt(p*(1-p)/N)`.
    pub std_error: f64,
    /// Analytical Clausing transmission factor `W(L/R)`.
    pub clausing_analytic: f64,
    /// Deviation `(transmission_prob - clausing_analytic) / max(std_error, 1e-6)`.
    pub z_score: f64,
    /// Clear provenance note: independent seeded TPMC check, not a MolFlow port.
    pub attribution_note: &'static str,
}

/// Seeded collisionless TPMC check: uniform circular entrance disk + Lambertian cosine-law
/// diffuse emission & wall re-emission through a tube of normalized radius `1.0` and length `L/R`.
pub fn run_tpmc_cylinder_transmission(req: &TpmcRequest) -> Result<TpmcReport, String> {
    if !(100..=200_000).contains(&req.particle_count) {
        return Err("particle_count must lie in 100..=200000".to_owned());
    }
    let clausing = clausing_factor_cylinder(req.length_over_radius)?;
    let l = req.length_over_radius;
    if l == 0.0 {
        return Ok(TpmcReport {
            length_over_radius: 0.0,
            seed: req.seed,
            particle_count: req.particle_count,
            transmitted_count: req.particle_count,
            transmission_prob: 1.0,
            std_error: 0.0,
            clausing_analytic: 1.0,
            z_score: 0.0,
            attribution_note: "Independent collisionless cosine-law TPMC check (method-equivalent to CERN MolFlow+, not a MolFlow port).",
        });
    }

    let rng = Philox4x32::from_seed_and_tag(Seed256::from_u64(req.seed), "fart.rarefied.tpmc/v1");
    let mut ctr = 0_u64;
    let mut next_u = || -> f64 {
        let u = rng.unit_f64(ctr);
        ctr += 1;
        u
    };

    let mut transmitted = 0usize;
    const MAX_BOUNCES: usize = 8192;

    for _ in 0..req.particle_count {
        let r = next_u().sqrt() * 0.999_999_999;
        let phi0 = 2.0 * PI * next_u();
        let mut x = r * phi0.cos();
        let mut y = r * phi0.sin();
        let mut z = 0.0_f64;

        // Cosine-law inward emission from z=0 disk.
        let cos_t_sq = next_u();
        let sin_t = (1.0 - cos_t_sq).sqrt();
        let alpha = 2.0 * PI * next_u();
        let mut vx = sin_t * alpha.cos();
        let mut vy = sin_t * alpha.sin();
        let mut vz = cos_t_sq.sqrt();

        for _bounce in 0..MAX_BOUNCES {
            let a = vx * vx + vy * vy;
            if a <= 1e-14 {
                if vz > 0.0 {
                    transmitted += 1;
                }
                break;
            }
            let b = x * vx + y * vy;
            let c = (x * x + y * y - 1.0).min(0.0);
            let disc = (b * b - a * c).max(0.0).sqrt();
            let t_wall = ((-b + disc) / a).max(0.0);
            let z_hit = z + t_wall * vz;
            if vz >= 0.0 && z_hit >= l {
                transmitted += 1;
                break;
            }
            if vz <= 0.0 && z_hit <= 0.0 {
                break;
            }
            // Land on cylinder wall and re-emit diffusely inward with cosine law.
            let xw = x + t_wall * vx;
            let yw = y + t_wall * vy;
            let rnorm = (xw * xw + yw * yw).sqrt().max(1e-12);
            x = xw / rnorm;
            y = yw / rnorm;
            z = z_hit.clamp(0.0, l);

            let cos_n_sq = next_u();
            let sin_n = (1.0 - cos_n_sq).sqrt();
            let beta = 2.0 * PI * next_u();
            let v_norm = cos_n_sq.sqrt();
            let v_tan_phi = sin_n * beta.cos();
            let v_tan_z = sin_n * beta.sin();

            // Inward normal (-x, -y, 0), azimuthal tangent (-y, x, 0), axial (0, 0, 1).
            vx = v_norm * (-x) + v_tan_phi * (-y);
            vy = v_norm * (-y) + v_tan_phi * x;
            vz = v_tan_z;
        }
    }

    let p = transmitted as f64 / req.particle_count as f64;
    let se = (p * (1.0 - p) / req.particle_count as f64).sqrt();
    let z_score = (p - clausing) / se.max(1e-6);
    Ok(TpmcReport {
        length_over_radius: l,
        seed: req.seed,
        particle_count: req.particle_count,
        transmitted_count: transmitted,
        transmission_prob: p,
        std_error: se,
        clausing_analytic: clausing,
        z_score,
        attribution_note: "Independent collisionless cosine-law TPMC check (method-equivalent to CERN MolFlow+, not a MolFlow port).",
    })
}

/// Curated MEMS, microfluidic, and cryogenic rarefied probe presets (#107).
#[derive(Clone, Debug, PartialEq)]
pub struct MemsValvePreset {
    /// Preset ID (`"mems-micro-orifice"`, `"mems-squeeze-film-reed"`, `"cryo-he-lhc-beamline"`).
    pub id: &'static str,
    /// Characteristic opening length scale `D` (m).
    pub characteristic_scale_m: f64,
    /// Knudsen number at operating state.
    pub knudsen_number: f64,
    /// Whether classical blowdown solver applies cleanly (`false` for transitional/cryo-He UHV).
    pub classical_blowdown_allowed: bool,
    /// Operating regime string.
    pub regime: &'static str,
    /// Squeeze-film gap ratio or contextual boundary note (names He II two-fluid model as context only).
    pub notes: &'static str,
}

/// Lookup one MEMS/microfluidic or CERN cryo-He probe preset (`"mems-micro-orifice"`,
/// `"mems-squeeze-film-reed"`, or `"cryo-he-lhc-beamline"`).
pub fn mems_valve_preset(name: &str) -> Result<MemsValvePreset, String> {
    match name {
        "mems-micro-orifice" => Ok(MemsValvePreset {
            id: "mems-micro-orifice",
            characteristic_scale_m: 1.5e-6,
            knudsen_number: 0.045,
            classical_blowdown_allowed: true,
            regime: "slip_flow",
            notes: "1.5 um silicon MEMS micro-orifice at 1 atm air (Kn = 0.045): first-order Maxwell slip increases effective conductance by ~18%.",
        }),
        "mems-squeeze-film-reed" => Ok(MemsValvePreset {
            id: "mems-squeeze-film-reed",
            characteristic_scale_m: 8.0e-7,
            knudsen_number: 0.085,
            classical_blowdown_allowed: true,
            regime: "slip_flow_squeeze_film",
            notes: "0.8 um MEMS compliant reed gap (Kn = 0.085): combines Maxwell rarefied slip with incompressible squeeze-film damping from wet_interface.",
        }),
        "cryo-he-lhc-beamline" => Ok(MemsValvePreset {
            id: "cryo-he-lhc-beamline",
            characteristic_scale_m: 0.04,
            knudsen_number: 1.0e8,
            classical_blowdown_allowed: false,
            regime: "free_molecular_uhv_cryo_refusal",
            notes: "CERN LHC 1.9 K UHV beam pipe refuses classical continuum blowdown (free-molecular UHV; bulk liquid He II two-fluid picture is context only, zero solver claim).",
        }),
        other => Err(format!(
            "unknown rarefied preset `{other}`; use mems-micro-orifice, mems-squeeze-film-reed, or cryo-he-lhc-beamline"
        )),
    }
}
