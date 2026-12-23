//! Test-stand flow visualization (`#105`): numerical schlieren (`|grad rho|`),
//! shadowgraph (`laplacian rho`), synchronized run-digest replay overlays, and
//! space-time valve pressure topography (`#![forbid(unsafe_code)]`, zero deps).

use crate::acoustics::{
    AudioRenderMode, CoupledSynthesisOptions, SourceMorphology, synthesize_coupled_traced,
};
use crate::blowdown::simulate_accurate;
use crate::field::{Cons1D, RiemannFlux, evolve_euler_1d};
use crate::png_encode::{Colormap, encode_scalar_grid_png, render_ascii_grid};
use crate::valve_fsi::{ValveFsiConfig, evaluate_intragap_fluid_forces};

/// Result of a 2D numerical schlieren & shadowgraph evaluation.
#[derive(Clone, Debug, PartialEq)]
pub struct SchlierenField {
    /// Grid columns `nx`.
    pub nx: usize,
    /// Grid rows `ny`.
    pub ny: usize,
    /// Gradient magnitude `|grad(rho)|` (row-major).
    pub grad_mag: Vec<f64>,
    /// Exponential-contrast normalized schlieren intensity `S in [0, 1]` (`0` on uniform field).
    pub schlieren: Vec<f64>,
    /// Discrete Laplacian `nabla^2 rho` (shadowgraph, row-major).
    pub shadowgraph: Vec<f64>,
    /// Maximum gradient magnitude across the grid.
    pub max_gradient: f64,
    /// Column index of maximum gradient magnitude.
    pub peak_gradient_col: usize,
    /// All local column gradient peaks exceeding 15% of `max_gradient` along the centerline.
    pub centerline_peaks: Vec<(usize, f64, f64)>,
}

/// Complete test-stand field schlieren packet (`fart.field-schlieren/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSchlierenResult {
    /// Wire schema ID (`"fart.field-schlieren/v1"`).
    pub schema: &'static str,
    /// Case name (`"sod-shock-tube"` or `"uniform"`).
    pub case_name: String,
    /// Flux scheme name.
    pub flux: String,
    /// Grid columns `nx`.
    pub nx: usize,
    /// Grid rows `ny`.
    pub ny: usize,
    /// Simulated final time `t` (s).
    pub time_s: f64,
    /// Maximum density gradient magnitude (`0.0` for uniform field).
    pub max_gradient: f64,
    /// Spatial `x in [0, 1]` of peak gradient.
    pub peak_gradient_x: f64,
    /// Cell column of peak gradient.
    pub peak_gradient_col: usize,
    /// Detected centerline discontinuity/gradient peaks `(cell_col, x_norm, schlieren_value)`.
    pub detected_peaks: Vec<(usize, f64, f64)>,
    /// Normalized row-major schlieren array.
    pub schlieren: Vec<f64>,
    /// Colormap used for the encoded PNG.
    pub colormap: Colormap,
    /// Deterministic PNG image bytes.
    pub png_bytes: Vec<u8>,
    /// ASCII strip preview for terminal & screen-reader parity.
    pub ascii_preview: String,
    /// Explicit feature provenance distinguishing computed field gradients from schematics.
    pub feature_provenance: &'static str,
}

/// Compute 2D numerical schlieren `1 - exp(-k * |grad rho| / max)` and shadowgraph `nabla^2 rho`.
/// A uniform field guarantees strictly zero gradient and strictly zero schlieren output.
pub fn compute_schlieren_shadowgraph_2d(
    nx: usize,
    ny: usize,
    dx: f64,
    dy: f64,
    rho: &[f64],
    k_contrast: f64,
) -> Result<SchlierenField, String> {
    if nx < 3 || ny < 3 || rho.len() != nx * ny {
        return Err("schlieren grid requires nx, ny >= 3 and rho.len() == nx * ny".to_owned());
    }
    if !dx.is_finite() || dx <= 0.0 || !dy.is_finite() || dy <= 0.0 {
        return Err("grid spacing dx and dy must be finite and > 0".to_owned());
    }
    if !k_contrast.is_finite() || k_contrast <= 0.0 {
        return Err("k_contrast must be finite and > 0".to_owned());
    }
    if rho.iter().any(|v| !v.is_finite()) {
        return Err("density grid contains non-finite value".to_owned());
    }

    let n = nx * ny;
    let mut grad = vec![0.0_f64; n];
    let mut shadow = vec![0.0_f64; n];
    let mut max_g = 0.0_f64;
    let mut peak_col = 0usize;

    for y in 0..ny {
        for x in 0..nx {
            let idx = y * nx + x;
            let (gx, dxx) = if x == 0 {
                let d1 = (rho[idx + 1] - rho[idx]) / dx;
                (d1, 0.0)
            } else if x + 1 == nx {
                let d1 = (rho[idx] - rho[idx - 1]) / dx;
                (d1, 0.0)
            } else {
                let c = (rho[idx + 1] - rho[idx - 1]) / (2.0 * dx);
                let l = (rho[idx + 1] - 2.0 * rho[idx] + rho[idx - 1]) / (dx * dx);
                (c, l)
            };
            let (gy, dyy) = if y == 0 {
                ((rho[idx + nx] - rho[idx]) / dy, 0.0)
            } else if y + 1 == ny {
                ((rho[idx] - rho[idx - nx]) / dy, 0.0)
            } else {
                let c = (rho[idx + nx] - rho[idx - nx]) / (2.0 * dy);
                let l = (rho[idx + nx] - 2.0 * rho[idx] + rho[idx - nx]) / (dy * dy);
                (c, l)
            };
            let gmag = gx.hypot(gy);
            grad[idx] = gmag;
            shadow[idx] = dxx + dyy;
            if gmag > max_g {
                max_g = gmag;
                peak_col = x;
            }
        }
    }

    let schlieren: Vec<f64> = if max_g <= 1.0e-12 {
        max_g = 0.0;
        vec![0.0; n]
    } else {
        grad.iter()
            .map(|&g| 1.0 - (-k_contrast * (g / max_g)).exp())
            .collect()
    };

    let mid_y = ny / 2;
    let mut peaks = Vec::new();
    if max_g > 0.0 {
        for x in 1..(nx - 1) {
            let g_cur = grad[mid_y * nx + x];
            let g_l = grad[mid_y * nx + x - 1];
            let g_r = grad[mid_y * nx + x + 1];
            if g_cur >= g_l && g_cur >= g_r && g_cur > 0.15 * max_g {
                peaks.push((x, (x as f64 + 0.5) / nx as f64, schlieren[mid_y * nx + x]));
            }
        }
    }

    Ok(SchlierenField {
        nx,
        ny,
        grad_mag: grad,
        schlieren,
        shadowgraph: shadow,
        max_gradient: max_g,
        peak_gradient_col: peak_col,
        centerline_peaks: peaks,
    })
}

/// Solve an Euler field case (`"sod-shock-tube"` or `"uniform"`) and produce numerical
/// schlieren, shadowgraph, PNG bytes, and detected gradient peaks.
pub fn solve_field_schlieren(
    case_name: &str,
    cells: usize,
    flux: RiemannFlux,
    colormap: Colormap,
) -> Result<FieldSchlierenResult, String> {
    let nx = cells.clamp(40, 800);
    let ny = 48usize;
    let gamma = 1.4_f64;
    let flux_name = match flux {
        RiemannFlux::Rusanov => "rusanov",
        RiemannFlux::Hllc => "hllc",
    }
    .to_owned();

    let (rho_1d, final_t) = match case_name {
        "sod-shock-tube" | "sod" => {
            let init: Vec<Cons1D> = (0..nx)
                .map(|i| {
                    if i < nx / 2 {
                        Cons1D::from_primitive(1.0, 0.0, 1.0, gamma)
                    } else {
                        Cons1D::from_primitive(0.125, 0.0, 0.1, gamma)
                    }
                })
                .collect();
            let (fin, _steps, t, _mr, _mp) =
                evolve_euler_1d(init, 1.0, gamma, 0.2, 0.35, false, false, flux);
            (fin.into_iter().map(|c| c.rho).collect::<Vec<_>>(), t)
        }
        "uniform" => (vec![1.0_f64; nx], 0.2),
        other => {
            return Err(format!(
                "unknown schlieren case `{other}`; use sod-shock-tube or uniform"
            ));
        }
    };

    let mut rho_2d = Vec::with_capacity(nx * ny);
    for _y in 0..ny {
        rho_2d.extend_from_slice(&rho_1d);
    }
    let dx = 1.0 / nx as f64;
    let field = compute_schlieren_shadowgraph_2d(nx, ny, dx, dx, &rho_2d, 5.0)?;
    let png = encode_scalar_grid_png(nx, ny, &field.schlieren, colormap)?;
    let ascii = render_ascii_grid(nx, ny, &field.schlieren, 60, 10);

    Ok(FieldSchlierenResult {
        schema: "fart.field-schlieren/v1",
        case_name: case_name.to_owned(),
        flux: flux_name,
        nx,
        ny,
        time_s: final_t,
        max_gradient: field.max_gradient,
        peak_gradient_x: (field.peak_gradient_col as f64 + 0.5) / nx as f64,
        peak_gradient_col: field.peak_gradient_col,
        detected_peaks: field.centerline_peaks,
        schlieren: field.schlieren,
        colormap,
        png_bytes: png,
        ascii_preview: ascii,
        feature_provenance: "computed-euler-density-gradient",
    })
}

/// One synchronized test-stand replay overlay frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ReplayOverlayFrame {
    /// Sample index in the 48 kHz run trace.
    pub sample_index: usize,
    /// Elapsed simulation time (s).
    pub time_s: f64,
    /// Upstream reservoir pressure `P(t)` (Pa).
    pub reservoir_pressure_pa: f64,
    /// Exit mass flow rate (kg/s).
    pub mass_flow_kg_s: f64,
    /// Section-1 displacement `x1` (um).
    pub x1_um: f64,
    /// Section-2 displacement `x2` (um).
    pub x2_um: f64,
    /// Signed net gap `h0 + x1 + x2` (um).
    pub gap_um: f64,
    /// Normalized acoustic sample at `sample_index`.
    pub audio_sample: f64,
}

/// Complete synchronized test-stand replay bundle (`fart.test-stand-replay/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct TestStandReplay {
    /// Schema ID (`"fart.test-stand-replay/v1"`).
    pub schema: &'static str,
    /// Underlying radiator model ID.
    pub radiator_model: String,
    /// Sample rate (Hz).
    pub sample_rate_hz: u32,
    /// Total generated PCM samples.
    pub total_samples: usize,
    /// Synchronized scrubbed overlay frames across the entire trace.
    pub frames: Vec<ReplayOverlayFrame>,
    /// Underlying displacement trace at every sample index `(x1_m, x2_m)` for exact verification.
    pub raw_displacements_m: Vec<[f64; 2]>,
    /// Underlying audio buffer values for exact verification.
    pub raw_audio_samples: Vec<f64>,
}

/// Build a synchronized test-stand replay bundle from the exact same coupled solver run
/// so scrubbed visual overlays and audio never diverge.
pub fn build_test_stand_replay(
    morphology: &SourceMorphology,
    coupled_opts: &CoupledSynthesisOptions,
    frame_count: usize,
) -> Result<TestStandReplay, String> {
    let n_frames = frame_count.clamp(8, 256);
    let cfg = morphology.to_blowdown_config()?;
    let acc = fart_domain::blowdown::AccuracyOptions::new(1e-8, 0.0, 40_000)
        .map_err(|e| e.reason().to_owned())?;
    let (blow, _) = simulate_accurate(&cfg, acc).map_err(|e| e.to_string())?;

    let mut displacements = Vec::new();
    let audio = synthesize_coupled_traced(
        morphology,
        AudioRenderMode::PhysicalAcoustics,
        48_000,
        coupled_opts,
        |_i, x1, x2| displacements.push([x1, x2]),
    )?;
    let total = audio.samples.len().min(displacements.len());
    if total == 0 {
        return Err("empty synthesis run".to_owned());
    }

    let rest_gap_um = (morphology.aperture_area_m2 / 0.005) * 1.0e6;
    let sr = 48_000.0;
    let mut frames = Vec::with_capacity(n_frames);
    for k in 0..n_frames {
        let idx = if n_frames == 1 {
            0
        } else {
            (k * (total - 1)) / (n_frames - 1)
        };
        let t = idx as f64 / sr;
        let b_sample = sample_blowdown_at(&blow.samples, t);
        let [x1, x2] = displacements[idx];
        frames.push(ReplayOverlayFrame {
            sample_index: idx,
            time_s: t,
            reservoir_pressure_pa: b_sample.0,
            mass_flow_kg_s: b_sample.1,
            x1_um: x1 * 1.0e6,
            x2_um: x2 * 1.0e6,
            gap_um: rest_gap_um + (x1 + x2) * 1.0e6,
            audio_sample: audio.samples[idx],
        });
    }

    Ok(TestStandReplay {
        schema: "fart.test-stand-replay/v1",
        radiator_model: audio.oscillator.model_id,
        sample_rate_hz: 48_000,
        total_samples: total,
        frames,
        raw_displacements_m: displacements,
        raw_audio_samples: audio.samples,
    })
}

fn sample_blowdown_at(samples: &[crate::blowdown::BlowdownSample], t: f64) -> (f64, f64) {
    if samples.is_empty() {
        return (0.0, 0.0);
    }
    let pos = samples.partition_point(|s| s.time_s < t);
    if pos == 0 {
        return (samples[0].pressure_pa, samples[0].mass_flow_kg_per_s);
    }
    if pos >= samples.len() {
        let last = &samples[samples.len() - 1];
        return (last.pressure_pa, last.mass_flow_kg_per_s);
    }
    let a = &samples[pos - 1];
    let b = &samples[pos];
    let dt = (b.time_s - a.time_s).max(1e-12);
    let u = ((t - a.time_s) / dt).clamp(0.0, 1.0);
    (
        a.pressure_pa + u * (b.pressure_pa - a.pressure_pa),
        a.mass_flow_kg_per_s + u * (b.mass_flow_kg_per_s - a.mass_flow_kg_per_s),
    )
}

/// Space-time valve intragap pressure topography (`fart.valve-topography/v1`).
#[derive(Clone, Debug, PartialEq)]
pub struct ValveTopographyResult {
    /// Wire schema ID (`"fart.valve-topography/v1"`).
    pub schema: &'static str,
    /// Axial stations along slit channel (`rows`).
    pub nx_axial: usize,
    /// Time frames across release (`cols`).
    pub nt_frames: usize,
    /// Simulated duration (s).
    pub duration_s: f64,
    /// Row-major intragap static pressure `(pa)` `[axial_row * nt_frames + time_col]`.
    pub pressure_pa: Vec<f64>,
    /// Minimum & maximum grid pressures (Pa).
    pub min_max_pressure_pa: [f64; 2],
    /// Encoded PNG image bytes.
    pub png_bytes: Vec<u8>,
    /// Coarse ASCII grid preview for accessibility / TUI.
    pub ascii_preview: String,
    /// Explicit clinical disclaimer.
    pub nonclaim: &'static str,
}

/// Build space-time axial pressure topography over the coupled FSI valve gap.
pub fn build_valve_pressure_topography(
    morphology: &SourceMorphology,
    coupled_opts: &CoupledSynthesisOptions,
    nx_axial: usize,
    nt_frames: usize,
    colormap: Colormap,
) -> Result<ValveTopographyResult, String> {
    let nx = nx_axial.clamp(8, 64);
    let nt = nt_frames.clamp(16, 256);
    let slit_l = 0.005_f64;
    let h0 = (morphology.aperture_area_m2 / slit_l).max(1.0e-5);
    let fsi_cfg = ValveFsiConfig {
        reservoir_volume_m3: morphology.reservoir_volume_m3,
        overpressure_pa: morphology.overpressure_pa,
        ambient_pressure_pa: morphology.ambient_pressure_pa,
        initial_temperature_k: morphology.ambient_temperature_k,
        ambient_temperature_k: morphology.ambient_temperature_k,
        gas_constant_j_kg_k: morphology.gas_constant_j_kg_k,
        gamma: morphology.gamma,
        resting_area_m2: morphology.aperture_area_m2,
        slit_length_m: slit_l,
        rest_gap_m: h0,
        pre_convergence_offset_m: (0.05 * h0).min(2.0e-5),
        discharge_coefficient: morphology.discharge_coefficient,
        valve_mass_kg: morphology.valve_mass_kg,
        stiffness_k1_n_m: morphology.stiffness_k1_n_m,
        stiffness_k2_n_m: morphology.stiffness_k2_n_m,
        coupling_stiffness_n_m: morphology.coupling_stiffness_n_m,
        damping_ratio: morphology.damping_ratio,
        pressure_area_m2: morphology.pressure_area_m2,
        contact_penalty_k_n_m: 40.0 * morphology.stiffness_k1_n_m,
        fletcher_class: coupled_opts.fletcher_class,
        wet_film: coupled_opts.wet_film,
        starling_tube: coupled_opts.starling_tube,
        constant_upstream_pressure: coupled_opts.constant_upstream_pressure,
        ..ValveFsiConfig::reference_default()
    };
    let sim =
        crate::valve_fsi::simulate_valve_fsi(&fsi_cfg, 0.15, 24_000, [2.0e-6, 0.0, 1.0e-6, 0.0])?;
    let _ = evaluate_intragap_fluid_forces; // documented physics alignment
    if sim.samples.is_empty() {
        return Err("empty valve FSI trace".to_owned());
    }
    let pb = morphology.ambient_pressure_pa;
    let mut grid = vec![0.0_f64; nx * nt];
    let mut pmin = f64::INFINITY;
    let mut pmax = f64::NEG_INFINITY;

    for col in 0..nt {
        let s_idx = if nt == 1 {
            0
        } else {
            (col * (sim.samples.len() - 1)) / (nt - 1)
        };
        let smp = &sim.samples[s_idx];
        let p_in = smp.reservoir_pressure_pa;
        let h1 = (0.5 * fsi_cfg.rest_gap_m + smp.x1_m).max(1.0e-6);
        let h2 = (0.5 * fsi_cfg.rest_gap_m + smp.x2_m).max(1.0e-6);
        let p_throat = pb + 0.5 * (p_in - pb) * (h2 / (h1 + h2)).clamp(0.1, 0.9);
        for row in 0..nx {
            let z = row as f64 / (nx - 1) as f64;
            let p_loc = if z <= 0.5 {
                let u = z * 2.0;
                p_in + u * (p_throat - p_in)
            } else {
                let u = (z - 0.5) * 2.0;
                p_throat + u * (pb - p_throat)
            };
            grid[row * nt + col] = p_loc;
            pmin = pmin.min(p_loc);
            pmax = pmax.max(p_loc);
        }
    }

    let png = encode_scalar_grid_png(nt, nx, &grid, colormap)?;
    let ascii = render_ascii_grid(nt, nx, &grid, 60, 12);
    Ok(ValveTopographyResult {
        schema: "fart.valve-topography/v1",
        nx_axial: nx,
        nt_frames: nt,
        duration_s: sim.samples.last().map_or(0.0, |s| s.time_s),
        pressure_pa: grid,
        min_max_pressure_pa: [pmin, pmax],
        png_bytes: png,
        ascii_preview: ascii,
        nonclaim: "model-view-not-clinical-measurement: space-time continuum model output, not anorectal manometry clinical data",
    })
}
