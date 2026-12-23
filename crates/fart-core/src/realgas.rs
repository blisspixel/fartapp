//! Peng-Robinson (1976) cubic equation of state, NASA Glenn 7-term variable
//! heat-capacity polynomials `c_p(T)/R`, Joule-Thomson coefficient `mu_JT`,
//! real-gas speed of sound `a_PR`, and coupled real-gas isentropic nozzle
//! expansion (`#![forbid(unsafe_code)]`, zero external crates).
//!
//! All thermodynamics are deterministic, bounded, and report explicit model
//! scope (cubic EOS + ideal-gas NASA7 reference; simulation only, not
//! NIST REFPROP multi-parameter Helmholtz empirical validation).

use std::f64::consts::{PI, SQRT_2};

use crate::propulsion::{STANDARD_GRAVITY_M_S2, UNIVERSAL_GAS_CONSTANT_J_MOL_K};
use crate::roots::brent_dekker;

/// Extended species properties for Peng-Robinson EOS and NASA7 `c_p(T)/R`.
#[derive(Clone, Debug, PartialEq)]
pub struct RealGasSpecies {
    /// Stable wire identifier (`"air"`, `"nitrogen-n2"`, `"helium-he"`, `"methane-ch4"`, `"hydrogen-h2"`, `"co2"`, `"lox-o2"`, `"methalox-exhaust"`, `"sf6"`, `"h2o"`).
    pub id: String,
    /// Human-readable display label.
    pub display_name: String,
    /// Molar mass in kg/mol.
    pub molar_mass_kg_mol: f64,
    /// Critical temperature `T_c` (K).
    pub critical_temperature_k: f64,
    /// Critical pressure `P_c` (Pa).
    pub critical_pressure_pa: f64,
    /// Pitzer acentric factor `omega`.
    pub acentric_factor: f64,
    /// Reference ideal-gas `gamma` near 298 K.
    pub reference_gamma: f64,
    /// NASA Glenn low-temperature (200..1000 K) 5 polynomial coefficients for `c_p(T)/R = a1 + a2*T + a3*T^2 + a4*T^3 + a5*T^4`.
    pub nasa_low: [f64; 5],
    /// NASA Glenn high-temperature (1000..6000 K) 5 polynomial coefficients for `c_p(T)/R`.
    pub nasa_high: [f64; 5],
}

impl RealGasSpecies {
    /// Specific gas constant `R_s = R_univ / M` in J/(kg*K).
    pub fn specific_gas_constant(&self) -> f64 {
        UNIVERSAL_GAS_CONSTANT_J_MOL_K / self.molar_mass_kg_mol
    }

    /// Ideal-gas dimensionless heat capacity `c_p^0(T) / R_univ` via NASA7 polynomial.
    /// Clamps evaluation temperature into `[150, 6000] K` to prevent high-order polynomial blowup.
    pub fn ideal_cp_over_r(&self, temperature_k: f64) -> f64 {
        let t = temperature_k.clamp(150.0, 6_000.0);
        let c = if t <= 1_000.0 {
            self.nasa_low
        } else {
            self.nasa_high
        };
        let cp_r = c[0] + t * (c[1] + t * (c[2] + t * (c[3] + t * c[4])));
        // Physical monatomic lower floor is 2.5 (ideal monatomic gas c_p/R = 5/2).
        cp_r.clamp(2.5, 40.0)
    }

    /// Ideal-gas heat capacity ratio `gamma^0(T) = c_p^0 / (c_p^0 - R)`.
    pub fn ideal_gamma(&self, temperature_k: f64) -> f64 {
        let cp_r = self.ideal_cp_over_r(temperature_k);
        cp_r / (cp_r - 1.0)
    }

    /// Ideal-gas molar enthalpy relative to `T_ref = 298.15 K` (J/mol) integrated analytically,
    /// with exact constant-`c_p` continuation below 150 K and above 6000 K.
    pub fn ideal_enthalpy_j_mol(&self, temperature_k: f64) -> f64 {
        let t_ref = 298.15;
        let t_clamped = temperature_k.clamp(150.0, 6_000.0);
        let eval_poly = |c: [f64; 5], x: f64| -> f64 {
            x * (c[0] + x * (c[1] / 2.0 + x * (c[2] / 3.0 + x * (c[3] / 4.0 + x * (c[4] / 5.0)))))
        };
        let mut integral_r = if t_clamped <= 1_000.0 {
            eval_poly(self.nasa_low, t_clamped) - eval_poly(self.nasa_low, t_ref)
        } else {
            (eval_poly(self.nasa_low, 1_000.0) - eval_poly(self.nasa_low, t_ref))
                + (eval_poly(self.nasa_high, t_clamped) - eval_poly(self.nasa_high, 1_000.0))
        };
        if temperature_k < 150.0 {
            integral_r += self.ideal_cp_over_r(150.0) * (temperature_k - 150.0);
        } else if temperature_k > 6_000.0 {
            integral_r += self.ideal_cp_over_r(6_000.0) * (temperature_k - 6_000.0);
        }
        UNIVERSAL_GAS_CONSTANT_J_MOL_K * integral_r
    }

    /// Ideal-gas molar entropy integral `int_{T_ref}^{T} (c_p^0(T') / T') dT'` (J/(mol*K)),
    /// with exact constant-`c_p` continuation below 150 K and above 6000 K.
    pub fn ideal_entropy_t_j_mol_k(&self, temperature_k: f64) -> f64 {
        let t_ref = 298.15;
        let t_pos = temperature_k.max(1.0);
        let t_clamped = t_pos.clamp(150.0, 6_000.0);
        let eval_poly = |c: [f64; 5], x: f64| -> f64 {
            c[0] * x.ln() + x * (c[1] + x * (c[2] / 2.0 + x * (c[3] / 3.0 + x * (c[4] / 4.0))))
        };
        let mut integral_r = if t_clamped <= 1_000.0 {
            eval_poly(self.nasa_low, t_clamped) - eval_poly(self.nasa_low, t_ref)
        } else {
            (eval_poly(self.nasa_low, 1_000.0) - eval_poly(self.nasa_low, t_ref))
                + (eval_poly(self.nasa_high, t_clamped) - eval_poly(self.nasa_high, 1_000.0))
        };
        if t_pos < 150.0 {
            integral_r += self.ideal_cp_over_r(150.0) * (t_pos / 150.0).ln();
        } else if t_pos > 6_000.0 {
            integral_r += self.ideal_cp_over_r(6_000.0) * (t_pos / 6_000.0).ln();
        }
        UNIVERSAL_GAS_CONSTANT_J_MOL_K * integral_r
    }
}

/// Curated catalog of 10 gases with Pitzer acentric factors and NIST/NASA Glenn 7-term `c_p(T)/R`.
pub fn builtin_real_gas_species() -> Vec<RealGasSpecies> {
    vec![
        RealGasSpecies {
            id: "air".to_owned(),
            display_name: "Dry Earth Air (N2/O2/Ar)".to_owned(),
            molar_mass_kg_mol: 0.028_964_7,
            critical_temperature_k: 132.53,
            critical_pressure_pa: 3_786_000.0,
            acentric_factor: 0.035,
            reference_gamma: 1.40,
            // 78% N2 + 21% O2 + 1% Ar weighted NASA7
            nasa_low: [
                3.568_396_2,
                -6.787_294_3e-4,
                1.553_714_8e-6,
                -3.299_370_6e-12,
                -4.663_953_9e-13,
            ],
            nasa_high: [
                3.087_927_2,
                1.245_971_8e-3,
                -4.237_189_5e-7,
                6.747_747_9e-11,
                -3.970_769_7e-15,
            ],
        },
        RealGasSpecies {
            id: "nitrogen-n2".to_owned(),
            display_name: "Nitrogen (N2)".to_owned(),
            molar_mass_kg_mol: 0.028_013_4,
            critical_temperature_k: 126.19,
            critical_pressure_pa: 3_395_800.0,
            acentric_factor: 0.0372,
            reference_gamma: 1.40,
            nasa_low: [
                3.531_005_3,
                -1.236_609_9e-4,
                -5.029_994_4e-7,
                2.435_306_1e-9,
                -1.408_812_4e-12,
            ],
            nasa_high: [
                2.952_576_4,
                1.396_900_4e-3,
                -4.926_316_0e-7,
                7.860_102_0e-11,
                -4.607_552_0e-15,
            ],
        },
        RealGasSpecies {
            id: "lox-o2".to_owned(),
            display_name: "Oxygen (O2)".to_owned(),
            molar_mass_kg_mol: 0.031_998_8,
            critical_temperature_k: 154.581,
            critical_pressure_pa: 5_043_000.0,
            acentric_factor: 0.0222,
            reference_gamma: 1.395,
            nasa_low: [
                3.782_456_4,
                -2.996_734_2e-3,
                9.847_302_0e-6,
                -9.681_295_1e-9,
                3.243_728_4e-12,
            ],
            nasa_high: [
                3.660_960_7,
                6.563_658_1e-4,
                -1.411_496_3e-7,
                2.057_979_4e-11,
                -1.299_134_4e-15,
            ],
        },
        RealGasSpecies {
            id: "co2".to_owned(),
            display_name: "Carbon Dioxide (CO2)".to_owned(),
            molar_mass_kg_mol: 0.044_009_5,
            critical_temperature_k: 304.128,
            critical_pressure_pa: 7_377_300.0,
            acentric_factor: 0.2239,
            reference_gamma: 1.289,
            nasa_low: [
                2.356_773_5,
                8.984_596_8e-3,
                -7.123_562_7e-6,
                2.459_190_2e-9,
                -1.436_995_5e-13,
            ],
            nasa_high: [
                4.636_594_9,
                2.741_319_9e-3,
                -9.958_285_3e-7,
                1.603_730_1e-10,
                -9.161_034_7e-15,
            ],
        },
        RealGasSpecies {
            id: "methane-ch4".to_owned(),
            display_name: "Methane (CH4)".to_owned(),
            molar_mass_kg_mol: 0.016_042_5,
            critical_temperature_k: 190.564,
            critical_pressure_pa: 4_599_200.0,
            acentric_factor: 0.0114,
            reference_gamma: 1.305,
            nasa_low: [
                5.149_876_1,
                -1.367_097_9e-2,
                4.918_005_9e-5,
                -4.847_430_3e-8,
                1.666_939_6e-11,
            ],
            nasa_high: [
                1.635_526_4,
                1.008_428_0e-2,
                -3.369_162_5e-6,
                5.349_586_7e-10,
                -3.155_188_3e-14,
            ],
        },
        RealGasSpecies {
            id: "hydrogen-h2".to_owned(),
            display_name: "Hydrogen (H2)".to_owned(),
            molar_mass_kg_mol: 0.002_015_88,
            critical_temperature_k: 33.145,
            critical_pressure_pa: 1_296_400.0,
            acentric_factor: -0.219,
            reference_gamma: 1.405,
            nasa_low: [
                2.344_331_1,
                7.980_520_8e-3,
                -1.947_815_1e-5,
                2.015_720_9e-8,
                -7.376_117_6e-12,
            ],
            nasa_high: [
                2.932_865_8,
                8.266_080_3e-4,
                -1.464_023_6e-7,
                1.541_004_1e-11,
                -6.888_048_0e-16,
            ],
        },
        RealGasSpecies {
            id: "helium-he".to_owned(),
            display_name: "Helium-4 (He)".to_owned(),
            molar_mass_kg_mol: 0.004_002_6,
            critical_temperature_k: 5.1953,
            critical_pressure_pa: 227_460.0,
            acentric_factor: -0.382,
            reference_gamma: 1.667,
            nasa_low: [2.5, 0.0, 0.0, 0.0, 0.0],
            nasa_high: [2.5, 0.0, 0.0, 0.0, 0.0],
        },
        RealGasSpecies {
            id: "methalox-exhaust".to_owned(),
            display_name: "Methalox Combustion Gas (~21 g/mol)".to_owned(),
            molar_mass_kg_mol: 0.021_0,
            critical_temperature_k: 420.0,
            critical_pressure_pa: 12_000_000.0,
            acentric_factor: 0.18,
            reference_gamma: 1.22,
            nasa_low: [4.20, 3.2e-3, -1.8e-6, 4.0e-10, 0.0],
            nasa_high: [4.85, 1.45e-3, -4.1e-7, 5.2e-11, -2.5e-15],
        },
        RealGasSpecies {
            id: "sf6".to_owned(),
            display_name: "Sulfur Hexafluoride (SF6)".to_owned(),
            molar_mass_kg_mol: 0.146_055,
            critical_temperature_k: 318.72,
            critical_pressure_pa: 3_755_000.0,
            acentric_factor: 0.210,
            reference_gamma: 1.094,
            // Matches NIST c_p(298 K)/R ~ 11.67 -> gamma ~ 1.094, rising to ~18 at 1000 K
            nasa_low: [1.860_5, 4.568_0e-2, -4.782_0e-5, 2.110_0e-8, -3.150_0e-12],
            nasa_high: [14.62, 3.45e-3, -1.25e-6, 2.0e-10, -1.1e-14],
        },
        RealGasSpecies {
            id: "h2o".to_owned(),
            display_name: "Water Vapor (H2O)".to_owned(),
            molar_mass_kg_mol: 0.018_015_28,
            critical_temperature_k: 647.096,
            critical_pressure_pa: 22_064_000.0,
            acentric_factor: 0.344,
            reference_gamma: 1.328,
            // McBride, Gordon & Reno (1993) / GRI-Mech 3.0 NASA7 coefficients
            nasa_low: [
                4.198_640_56,
                -2.036_434_10e-3,
                6.520_402_11e-6,
                -5.487_970_62e-9,
                1.771_978_17e-12,
            ],
            nasa_high: [
                3.033_992_49,
                2.176_918_04e-3,
                -1.640_725_18e-7,
                -9.704_198_70e-11,
                1.682_009_92e-14,
            ],
        },
    ]
}

/// Lookup a real-gas species by identifier.
pub fn find_real_gas_species(id: &str) -> Option<RealGasSpecies> {
    let key = id.trim().to_ascii_lowercase();
    builtin_real_gas_species().into_iter().find(|s| s.id == key)
}

/// Complete Peng-Robinson (1976) real-gas thermodynamic state evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct PengRobinsonState {
    /// Species identifier.
    pub species_id: String,
    /// Temperature (K).
    pub temperature_k: f64,
    /// Pressure (Pa).
    pub pressure_pa: f64,
    /// Reduced temperature `T / T_c`.
    pub reduced_temperature: f64,
    /// Reduced pressure `P / P_c`.
    pub reduced_pressure: f64,
    /// Compressibility factor `Z = P v / (R T)`.
    pub compressibility_z: f64,
    /// Departure from ideal gas `100 * (Z - 1)` (%).
    pub ideal_departure_pct: f64,
    /// Cubic polynomial residual.
    pub cubic_residual: f64,
    /// Molar volume `v` (m^3/mol).
    pub molar_volume_m3_mol: f64,
    /// Mass density `rho = M / v` (kg/m^3).
    pub density_kg_m3: f64,
    /// Fugacity coefficient `phi = f / P`.
    pub fugacity_coeff: f64,
    /// Enthalpy departure `(h - h^ig)` (J/kg).
    pub enthalpy_departure_j_kg: f64,
    /// Entropy departure `(s - s^ig)` (J/(kg*K)).
    pub entropy_departure_j_kg_k: f64,
    /// Specific enthalpy relative to ideal gas at 298.15 K (J/kg).
    pub specific_enthalpy_j_kg: f64,
    /// Specific entropy relative to ideal gas at 298.15 K, 101325 Pa (J/(kg*K)).
    pub specific_entropy_j_kg_k: f64,
    /// Ideal-gas NASA7 `gamma^0(T)`.
    pub ideal_gamma: f64,
    /// Real-gas `c_p` (J/(kg*K)).
    pub real_cp_j_kg_k: f64,
    /// Real-gas `c_v` (J/(kg*K)).
    pub real_cv_j_kg_k: f64,
    /// Real-gas speed of sound `a_PR` (m/s).
    pub sound_speed_m_s: f64,
    /// Ideal-gas speed of sound `sqrt(gamma^0(T) * R_s * T)` (m/s).
    pub ideal_sound_speed_m_s: f64,
    /// Joule-Thomson throttling coefficient `mu_JT = (dT/dP)_h` (K/Pa; >0 cools on expansion, <0 heats).
    pub joule_thomson_k_per_pa: f64,
    /// True when `|Z - 1| > 0.02`.
    pub real_gas_warning: bool,
    /// Human-readable phase/regime note.
    pub regime_note: String,
}

fn pr_params(sp: &RealGasSpecies, temperature_k: f64) -> (f64, f64, f64, f64) {
    let r_u = UNIVERSAL_GAS_CONSTANT_J_MOL_K;
    let tc = sp.critical_temperature_k;
    let pc = sp.critical_pressure_pa;
    let w = sp.acentric_factor;
    let kappa = if w <= 0.491 {
        0.37464 + 1.54226 * w - 0.26992 * w * w
    } else {
        0.379642 + 1.48503 * w - 0.164423 * w * w + 0.016666 * w * w * w
    };
    let tr = temperature_k / tc;
    let sqrt_tr = tr.sqrt();
    let sqrt_alpha = 1.0 + kappa * (1.0 - sqrt_tr);
    let alpha = sqrt_alpha * sqrt_alpha;
    let a_c = 0.45724 * (r_u * r_u * tc * tc) / pc;
    let b = 0.07780 * (r_u * tc) / pc;
    let a = a_c * alpha;
    // Exact analytical first and second temperature derivatives da/dT and d2a/dT2!
    let da_dt = -a_c * kappa * sqrt_alpha / (temperature_k * tc).sqrt();
    let d2a_dt2 = 0.5 * a_c * kappa * (1.0 + kappa) / (temperature_k * (temperature_k * tc).sqrt());
    (a, b, da_dt, d2a_dt2)
}

/// Evaluate the Peng-Robinson (1976) cubic EOS + NASA7 real-gas thermodynamic state.
pub fn peng_robinson_state(
    sp: &RealGasSpecies,
    temperature_k: f64,
    pressure_pa: f64,
) -> Result<PengRobinsonState, String> {
    if !temperature_k.is_finite() || !(1.0..=1e5).contains(&temperature_k) {
        return Err("temperature_k must be finite in [1, 1e5] K".to_owned());
    }
    if !pressure_pa.is_finite() || !(1.0..=1e10).contains(&pressure_pa) {
        return Err("pressure_pa must be finite in [1, 1e10] Pa".to_owned());
    }
    let r_u = UNIVERSAL_GAS_CONSTANT_J_MOL_K;
    let r_s = sp.specific_gas_constant();
    let tr = temperature_k / sp.critical_temperature_k;
    let pr = pressure_pa / sp.critical_pressure_pa;
    let (a, b, da_dt, d2a_dt2) = pr_params(sp, temperature_k);

    let big_a = a * pressure_pa / (r_u * r_u * temperature_k * temperature_k);
    let big_b = b * pressure_pa / (r_u * temperature_k);
    if !big_a.is_finite() || !big_b.is_finite() {
        return Err("Peng-Robinson reduced parameters overflowed finite bounds".to_owned());
    }

    // Peng-Robinson cubic: Z^3 + c2*Z^2 + c1*Z + c0 = 0
    let c2 = big_b - 1.0;
    let c1 = big_a - 3.0 * big_b * big_b - 2.0 * big_b;
    let c0 = -(big_a * big_b - big_b * big_b - big_b * big_b * big_b);

    let p = c1 - (c2 * c2) / 3.0;
    let q = (2.0 * c2 * c2 * c2) / 27.0 - (c2 * c1) / 3.0 + c0;
    let disc = 0.25 * q * q + (p * p * p) / 27.0;

    let f = |x: f64| ((x + c2) * x + c1) * x + c0;
    let df = |x: f64| (3.0 * x + 2.0 * c2) * x + c1;
    let polish = |mut root: f64| -> f64 {
        if !root.is_finite() || root <= big_b {
            return root;
        }
        for _ in 0..12 {
            let fx = f(root);
            let dfx = df(root);
            if !fx.is_finite() || !dfx.is_finite() || dfx.abs() < 1e-18 || fx.abs() < 1e-15 {
                break;
            }
            let next = root - fx / dfx;
            if next.is_finite() && next > big_b && f(next).abs() <= fx.abs() {
                root = next;
            } else {
                break;
            }
        }
        root
    };

    let s1 = 1.0 + SQRT_2;
    let s2 = 1.0 - SQRT_2;
    let ln_phi_fn = |zv: f64| -> f64 {
        let ratio = (zv + s1 * big_b) / (zv + s2 * big_b);
        zv - 1.0 - (zv - big_b).ln() - (big_a / (2.0 * SQRT_2 * big_b)) * ratio.ln()
    };

    let mut z = if disc >= 0.0 {
        let s = disc.sqrt();
        let u = (-0.5 * q + s).cbrt();
        let v = (-0.5 * q - s).cbrt();
        polish(u + v - c2 / 3.0)
    } else {
        let r = (-p / 3.0).max(0.0).sqrt();
        let cos_arg = (-0.5 * q / (r * r * r)).clamp(-1.0, 1.0);
        let phi = cos_arg.acos();
        let mut roots = [
            2.0 * r * (phi / 3.0).cos() - c2 / 3.0,
            2.0 * r * ((phi + 2.0 * PI) / 3.0).cos() - c2 / 3.0,
            2.0 * r * ((phi + 4.0 * PI) / 3.0).cos() - c2 / 3.0,
        ];
        roots.sort_by(|x, y| x.total_cmp(y));
        let z_lo = polish(roots[0]);
        let z_hi = polish(roots[2]);
        if z_lo.is_finite() && z_hi.is_finite() && z_lo > big_b && z_hi > big_b && big_b > 0.0 {
            let lp_lo = ln_phi_fn(z_lo);
            let lp_hi = ln_phi_fn(z_hi);
            if lp_lo.is_finite() && lp_hi.is_finite() && lp_lo < lp_hi {
                z_lo
            } else {
                z_hi
            }
        } else if z_hi > big_b {
            z_hi
        } else {
            z_lo
        }
    };
    if !z.is_finite() || z <= big_b {
        z = (big_b + 1e-6).max(1.0);
    }

    let cubic_residual = f(z).abs();
    let v = (z * r_u * temperature_k) / pressure_pa; // m^3/mol
    let density_kg_m3 = sp.molar_mass_kg_mol / v;
    let ln_phi = if big_b > 1e-15 { ln_phi_fn(z) } else { 0.0 };
    let fugacity_coeff = ln_phi.clamp(-80.0, 80.0).exp();

    // Exact logarithmic departure term: ln((v + (1+sqrt(2))*b) / (v + (1-sqrt(2))*b))
    let log_dep = ((v + s1 * b) / (v + s2 * b)).ln();
    let inv_2s2b = 1.0 / (2.0 * SQRT_2 * b);
    let dh_dep_mol =
        r_u * temperature_k * (z - 1.0) + (temperature_k * da_dt - a) * inv_2s2b * log_dep;
    let ds_dep_mol = r_u * (z - big_b).ln() + da_dt * inv_2s2b * log_dep;

    let h_ig_mol = sp.ideal_enthalpy_j_mol(temperature_k);
    let s_ig_mol = sp.ideal_entropy_t_j_mol_k(temperature_k) - r_u * (pressure_pa / 101_325.0).ln();

    let h_total_j_kg = (h_ig_mol + dh_dep_mol) / sp.molar_mass_kg_mol;
    let s_total_j_kg_k = (s_ig_mol + ds_dep_mol) / sp.molar_mass_kg_mol;

    // Exact partial derivatives of P(T, v) = RT/(v-b) - a(T)/(v^2 + 2bv - b^2):
    let denom_a = v * v + 2.0 * b * v - b * b;
    let dp_dt_v = r_u / (v - b) - da_dt / denom_a;
    let dp_dv_t =
        -r_u * temperature_k / ((v - b) * (v - b)) + a * (2.0 * v + 2.0 * b) / (denom_a * denom_a);

    // Exact real-gas heat capacities:
    // cv = cv^ig + T * (d2a/dT2) / (2*sqrt(2)*b) * log_dep
    // cp = cv - T * (dP/dT)_v^2 / (dP/dv)_T
    let cp_ig_mol = sp.ideal_cp_over_r(temperature_k) * r_u;
    let cv_ig_mol = cp_ig_mol - r_u;
    let cv_dep_mol = temperature_k * d2a_dt2 * inv_2s2b * log_dep;
    let cv_mol = (cv_ig_mol + cv_dep_mol).max(1.5 * r_u);
    let dp_dv_safe = if dp_dv_t < -1e-12 {
        dp_dv_t
    } else {
        -r_u * temperature_k / (v * v)
    };
    let cp_mol = (cv_mol - temperature_k * dp_dt_v * dp_dt_v / dp_dv_safe).max(cv_mol + 0.1 * r_u);

    let real_cp_j_kg_k = cp_mol / sp.molar_mass_kg_mol;
    let real_cv_j_kg_k = cv_mol / sp.molar_mass_kg_mol;
    let ideal_gamma = sp.ideal_gamma(temperature_k);
    let ideal_sound_speed_m_s = (ideal_gamma * r_s * temperature_k).sqrt();

    // Real-gas thermodynamic speed of sound: a^2 = -(v^2 / M) * (cp/cv) * (dP/dv)_T
    let a2_real = -(v * v / sp.molar_mass_kg_mol) * (cp_mol / cv_mol) * dp_dv_safe;
    let sound_speed_m_s = a2_real.max(1.0).sqrt();

    // Joule-Thomson coefficient: mu_JT = (1/cp_mol) * [ T * (dv/dT)_P - v ]
    // with (dv/dT)_P = -(dP/dT)_v / (dP/dv)_T
    let dv_dt_p = -dp_dt_v / dp_dv_safe;
    let joule_thomson_k_per_pa = (temperature_k * dv_dt_p - v) / cp_mol;

    let ideal_departure_pct = (z - 1.0) * 100.0;
    let real_gas_warning = (z - 1.0).abs() > 0.02;
    let regime_note = if tr < 1.0 && pr > 0.5 && z < 0.5 {
        "dense liquid-like subcritical phase (Peng-Robinson minimum-fugacity root)".to_owned()
    } else if tr < 1.0 {
        "subcritical vapor/two-phase boundary region (Peng-Robinson EOS)".to_owned()
    } else if pr >= 1.0 {
        "supercritical fluid regime (Peng-Robinson EOS)".to_owned()
    } else if real_gas_warning {
        "moderate real-gas compressibility departure (>2% vs ideal gas)".to_owned()
    } else {
        "near-ideal gas regime (|Z - 1| <= 2%)".to_owned()
    };

    if ![
        z,
        v,
        density_kg_m3,
        fugacity_coeff,
        dh_dep_mol,
        ds_dep_mol,
        h_total_j_kg,
        s_total_j_kg_k,
        real_cp_j_kg_k,
        real_cv_j_kg_k,
        sound_speed_m_s,
        joule_thomson_k_per_pa,
    ]
    .iter()
    .all(|x| x.is_finite())
    {
        return Err("Peng-Robinson state calculation produced non-finite value".to_owned());
    }

    Ok(PengRobinsonState {
        species_id: sp.id.clone(),
        temperature_k,
        pressure_pa,
        reduced_temperature: tr,
        reduced_pressure: pr,
        compressibility_z: z,
        ideal_departure_pct,
        cubic_residual,
        molar_volume_m3_mol: v,
        density_kg_m3,
        fugacity_coeff,
        enthalpy_departure_j_kg: dh_dep_mol / sp.molar_mass_kg_mol,
        entropy_departure_j_kg_k: ds_dep_mol / sp.molar_mass_kg_mol,
        specific_enthalpy_j_kg: h_total_j_kg,
        specific_entropy_j_kg_k: s_total_j_kg_k,
        ideal_gamma,
        real_cp_j_kg_k,
        real_cv_j_kg_k,
        sound_speed_m_s,
        ideal_sound_speed_m_s,
        joule_thomson_k_per_pa,
        real_gas_warning,
        regime_note,
    })
}

/// Coupled real-gas (Peng-Robinson + NASA7) isentropic nozzle expansion result.
#[derive(Clone, Debug, PartialEq)]
pub struct CoupledRealGasNozzle {
    /// Chamber stagnation Peng-Robinson state `(T0, P0)`.
    pub chamber: PengRobinsonState,
    /// Exit expanded Peng-Robinson state `(Te, Pe)` at constant entropy `s = s0`.
    pub exit: PengRobinsonState,
    /// Choked throat pressure where local velocity reaches real-gas speed of sound (Pa).
    pub throat_pressure_pa: Option<f64>,
    /// Choked throat temperature (K).
    pub throat_temperature_k: Option<f64>,
    /// Choked throat mass flux `rho* * a*` (kg/(m^2*s)).
    pub choked_mass_flux_kg_m2_s: Option<f64>,
    /// Coupled real-gas exhaust velocity `sqrt(2*(h0 - he))` (m/s).
    pub exit_velocity_m_s: f64,
    /// Coupled real-gas exit Mach `v_e / a_PR(Te, Pe)`.
    pub exit_mach: f64,
    /// Coupled real-gas specific impulse `v_e / g0` (s).
    pub specific_impulse_s: f64,
    /// Calorically perfect ideal-gas comparison exhaust velocity at reference `gamma` (m/s).
    pub ideal_comparison_velocity_m_s: f64,
    /// Calorically perfect ideal-gas comparison `I_sp` (s).
    pub ideal_comparison_isp_s: f64,
    /// Percentage difference `(Isp_real - Isp_ideal) / Isp_ideal * 100`.
    pub isp_real_vs_ideal_pct: f64,
    /// Maximum entropy closure residual `|s_exit - s_chamber|` (J/(kg*K)).
    pub isentropic_residual_j_kg_k: f64,
}

/// Solve an isentropic (`s = s0`) coupled Peng-Robinson + NASA7 expansion from `(T0, P0)` to `Pe`.
pub fn solve_coupled_realgas_nozzle(
    sp: &RealGasSpecies,
    chamber_temp_k: f64,
    chamber_pressure_pa: f64,
    exit_pressure_pa: f64,
) -> Result<CoupledRealGasNozzle, String> {
    if !exit_pressure_pa.is_finite()
        || exit_pressure_pa <= 1.0
        || exit_pressure_pa >= chamber_pressure_pa
    {
        return Err("exit_pressure_pa must satisfy 1.0 Pa < P_e < P_0".to_owned());
    }
    let chamber = peng_robinson_state(sp, chamber_temp_k, chamber_pressure_pa)?;
    let s0 = chamber.specific_entropy_j_kg_k;
    let h0 = chamber.specific_enthalpy_j_kg;

    let solve_isentropic_t = |p_target: f64, t_hint: f64| -> Result<PengRobinsonState, String> {
        let t_lo = (sp.critical_temperature_k * 0.45)
            .max(1.5)
            .min(t_hint * 0.25);
        let t_hi = (chamber_temp_k * 1.15).min(1e5);
        let f_s = |t_try: f64| -> f64 {
            peng_robinson_state(sp, t_try, p_target)
                .map(|st| st.specific_entropy_j_kg_k - s0)
                .unwrap_or(f64::NAN)
        };
        let (root_t, _, _, _) = brent_dekker(&f_s, t_lo, t_hi, 1e-8, 80)
            .map_err(|_| "failed to converge isentropic Peng-Robinson temperature".to_owned())?;
        peng_robinson_state(sp, root_t, p_target)
    };

    // Solve exit isentropic state directly.
    let exit_state = solve_isentropic_t(exit_pressure_pa, chamber_temp_k)?;
    let dh_exit = (h0 - exit_state.specific_enthalpy_j_kg).max(0.0);
    let exit_velocity_m_s = (2.0 * dh_exit).sqrt();
    let exit_mach = exit_velocity_m_s / exit_state.sound_speed_m_s.max(1e-6);
    let specific_impulse_s = exit_velocity_m_s / STANDARD_GRAVITY_M_S2;

    // When flow is choked (exit_mach >= 1.0), solve exact sonic throat u(P*) = a_PR(P*) via Brent-Dekker!
    let (throat_p, throat_t, throat_flux) = if exit_mach >= 1.0 {
        let f_sonic = |p_try: f64| -> f64 {
            match solve_isentropic_t(p_try, chamber_temp_k) {
                Ok(st) => {
                    let u = (2.0 * (h0 - st.specific_enthalpy_j_kg).max(0.0)).sqrt();
                    u - st.sound_speed_m_s
                }
                Err(_) => f64::NAN,
            }
        };
        if let Ok((p_star, _, _, _)) = brent_dekker(
            &f_sonic,
            exit_pressure_pa,
            chamber_pressure_pa * 0.9999,
            1e-7,
            64,
        ) && let Ok(st_star) = solve_isentropic_t(p_star, chamber_temp_k)
        {
            let u_star = (2.0 * (h0 - st_star.specific_enthalpy_j_kg).max(0.0)).sqrt();
            (
                Some(p_star),
                Some(st_star.temperature_k),
                Some(st_star.density_kg_m3 * u_star),
            )
        } else {
            (None, None, None)
        }
    } else {
        (None, None, None)
    };

    // Ideal calorically-perfect comparison at reference gamma
    let g = sp.reference_gamma;
    let r_s = sp.specific_gas_constant();
    let pr_exp = (exit_pressure_pa / chamber_pressure_pa).powf((g - 1.0) / g);
    let ideal_v = ((2.0 * g / (g - 1.0)) * r_s * chamber_temp_k * (1.0 - pr_exp).max(0.0)).sqrt();
    let ideal_isp = ideal_v / STANDARD_GRAVITY_M_S2;
    let isp_diff_pct = if ideal_isp > 1e-9 {
        100.0 * (specific_impulse_s - ideal_isp) / ideal_isp
    } else {
        0.0
    };

    Ok(CoupledRealGasNozzle {
        isentropic_residual_j_kg_k: (exit_state.specific_entropy_j_kg_k - s0).abs(),
        chamber,
        exit: exit_state,
        throat_pressure_pa: throat_p,
        throat_temperature_k: throat_t,
        choked_mass_flux_kg_m2_s: throat_flux,
        exit_velocity_m_s,
        exit_mach,
        specific_impulse_s,
        ideal_comparison_velocity_m_s: ideal_v,
        ideal_comparison_isp_s: ideal_isp,
        isp_real_vs_ideal_pct: isp_diff_pct,
    })
}
