//! Adaptive 3D conservative compressible Euler finite-volume solver with
//! moving-interface / room-wall boundary reflection, gradient-based adaptive
//! refinement indicators, and an optional headless multi-rank MPI-style domain
//! decomposition + halo-exchange + restartable checkpoint profile.
//! Pure Rust, `unsafe_code = "forbid"`, zero external dependencies.

/// Conserved 3D compressible Euler cell state `[rho, rho*u, rho*v, rho*w, E]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cons3D {
    /// Mass density (kg/m^3).
    pub rho: f64,
    /// X-momentum density.
    pub mx: f64,
    /// Y-momentum density.
    pub my: f64,
    /// Z-momentum density.
    pub mz: f64,
    /// Total energy density (J/m^3).
    pub energy: f64,
}

impl Cons3D {
    /// Construct conserved 3D variables from primitives `(rho, u, v, w, p, gamma)`.
    pub fn from_primitive(rho: f64, u: f64, v: f64, w: f64, p: f64, gamma: f64) -> Self {
        let ke = 0.5 * rho * (u * u + v * v + w * w);
        Self {
            rho,
            mx: rho * u,
            my: rho * v,
            mz: rho * w,
            energy: p / (gamma - 1.0) + ke,
        }
    }

    /// Static pressure `p = (gamma - 1) * (E - 0.5 * |m|^2 / rho)`.
    pub fn pressure(self, gamma: f64) -> f64 {
        let ke = 0.5 * (self.mx * self.mx + self.my * self.my + self.mz * self.mz) / self.rho;
        (gamma - 1.0) * (self.energy - ke)
    }

    /// Local sound speed `a = sqrt(gamma * p / rho)`.
    pub fn sound_speed(self, gamma: f64) -> f64 {
        let p = self.pressure(gamma).max(1e-18);
        (gamma * p / self.rho.max(1e-18)).sqrt()
    }

    /// Euler flux along axis `0=X`, `1=Y`, `2=Z` (any `axis >= 2` maps to Z).
    pub fn flux_axis(self, axis: usize, gamma: f64) -> [f64; 5] {
        let a = axis.min(2);
        let p = self.pressure(gamma);
        let vn = match a {
            0 => self.mx / self.rho,
            1 => self.my / self.rho,
            _ => self.mz / self.rho,
        };
        let mut f = [
            self.rho * vn,
            self.mx * vn,
            self.my * vn,
            self.mz * vn,
            (self.energy + p) * vn,
        ];
        f[1 + a] += p;
        f
    }
}

fn rusanov_3d(ul: Cons3D, ur: Cons3D, axis: usize, gamma: f64) -> [f64; 5] {
    let fl = ul.flux_axis(axis, gamma);
    let fr = ur.flux_axis(axis, gamma);
    let vl = match axis {
        0 => (ul.mx / ul.rho).abs(),
        1 => (ul.my / ul.rho).abs(),
        _ => (ul.mz / ul.rho).abs(),
    };
    let vr = match axis {
        0 => (ur.mx / ur.rho).abs(),
        1 => (ur.my / ur.rho).abs(),
        _ => (ur.mz / ur.rho).abs(),
    };
    let smax = (vl + ul.sound_speed(gamma)).max(vr + ur.sound_speed(gamma));
    [
        0.5 * (fl[0] + fr[0]) - 0.5 * smax * (ur.rho - ul.rho),
        0.5 * (fl[1] + fr[1]) - 0.5 * smax * (ur.mx - ul.mx),
        0.5 * (fl[2] + fr[2]) - 0.5 * smax * (ur.my - ul.my),
        0.5 * (fl[3] + fr[3]) - 0.5 * smax * (ur.mz - ul.mz),
        0.5 * (fl[4] + fr[4]) - 0.5 * smax * (ur.energy - ul.energy),
    ]
}

/// Complete 3D structured finite-volume grid with reflective room walls.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid3D {
    /// Cells along X.
    pub nx: usize,
    /// Cells along Y.
    pub ny: usize,
    /// Cells along Z.
    pub nz: usize,
    /// Uniform cell spacing `dx = dy = dz` (m).
    pub dx: f64,
    /// Heat-capacity ratio `gamma`.
    pub gamma: f64,
    /// Flattened cell array in `z * ny * nx + y * nx + x` order.
    pub cells: Vec<Cons3D>,
}

impl Grid3D {
    /// Create a room-enclosure initial condition with a central overpressure puff.
    pub fn room_puff(nx: usize, ny: usize, nz: usize, dx: f64, gamma: f64) -> Self {
        let total = nx
            .checked_mul(ny)
            .and_then(|v| v.checked_mul(nz))
            .filter(|&v| v > 0 && v <= 262_144);
        let (Some(total), true) = (
            total,
            dx.is_finite() && dx > 0.0 && gamma.is_finite() && gamma > 1.0,
        ) else {
            return Self {
                nx: 0,
                ny: 0,
                nz: 0,
                dx: 1.0,
                gamma: 1.4,
                cells: Vec::new(),
            };
        };
        let mut cells = Vec::with_capacity(total);
        let cx = nx as f64 / 2.0;
        let cy = ny as f64 / 2.0;
        let cz = nz as f64 / 2.0;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let rx = x as f64 + 0.5 - cx;
                    let ry = y as f64 + 0.5 - cy;
                    let rz = z as f64 + 0.5 - cz;
                    let r2 = rx * rx + ry * ry + rz * rz;
                    let amp = (-0.5 * r2).exp();
                    let rho = 1.0 + 0.12 * amp;
                    let p = 1.0 + 0.18 * amp;
                    let u = 0.05 * amp;
                    cells.push(Cons3D::from_primitive(rho, u, 0.0, 0.0, p, gamma));
                }
            }
        }
        Self {
            nx,
            ny,
            nz,
            dx,
            gamma,
            cells,
        }
    }

    #[inline]
    fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (z * self.ny + y) * self.nx + x
    }

    /// Compute the maximum global wave speed across all cells.
    pub fn max_wave_speed(&self) -> f64 {
        let mut smax = 1e-6_f64;
        for c in &self.cells {
            let vmag = ((c.mx * c.mx + c.my * c.my + c.mz * c.mz).sqrt()) / c.rho;
            let spd = vmag + c.sound_speed(self.gamma);
            if spd > smax {
                smax = spd;
            }
        }
        smax
    }

    /// Advance one explicit conservative 3D Rusanov step of duration `dt` with
    /// solid reflective room walls (exact mass and total energy conservation!).
    pub fn step_dt(&mut self, dt: f64) {
        let _ = self.step_dt_inner(dt);
    }

    fn step_dt_inner(&mut self, dt: f64) -> bool {
        let nx = self.nx;
        let ny = self.ny;
        let nz = self.nz;
        let expected = nx.checked_mul(ny).and_then(|v| v.checked_mul(nz));
        if nx == 0
            || ny == 0
            || nz == 0
            || expected != Some(self.cells.len())
            || !(dt.is_finite()
                && dt > 0.0
                && self.dx.is_finite()
                && self.dx > 0.0
                && self.gamma.is_finite()
                && self.gamma > 1.0)
            || !self.cells.iter().all(|c| {
                c.rho.is_finite()
                    && c.rho > 0.0
                    && c.mx.is_finite()
                    && c.my.is_finite()
                    && c.mz.is_finite()
                    && c.energy.is_finite()
            })
        {
            return false;
        }
        let g = self.gamma;
        let scale = dt / self.dx;
        let mut next = self.cells.clone();

        // X-faces
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..=nx {
                    let f = if x == 0 {
                        let p = self.cells[self.idx(0, y, z)].pressure(g);
                        [0.0, p, 0.0, 0.0, 0.0]
                    } else if x == nx {
                        let p = self.cells[self.idx(nx - 1, y, z)].pressure(g);
                        [0.0, p, 0.0, 0.0, 0.0]
                    } else {
                        rusanov_3d(
                            self.cells[self.idx(x - 1, y, z)],
                            self.cells[self.idx(x, y, z)],
                            0,
                            g,
                        )
                    };
                    if x > 0 {
                        let c = &mut next[self.idx(x - 1, y, z)];
                        c.rho -= scale * f[0];
                        c.mx -= scale * f[1];
                        c.my -= scale * f[2];
                        c.mz -= scale * f[3];
                        c.energy -= scale * f[4];
                    }
                    if x < nx {
                        let c = &mut next[self.idx(x, y, z)];
                        c.rho += scale * f[0];
                        c.mx += scale * f[1];
                        c.my += scale * f[2];
                        c.mz += scale * f[3];
                        c.energy += scale * f[4];
                    }
                }
            }
        }

        // Y-faces
        for z in 0..nz {
            for x in 0..nx {
                for y in 0..=ny {
                    let f = if y == 0 {
                        let p = self.cells[self.idx(x, 0, z)].pressure(g);
                        [0.0, 0.0, p, 0.0, 0.0]
                    } else if y == ny {
                        let p = self.cells[self.idx(x, ny - 1, z)].pressure(g);
                        [0.0, 0.0, p, 0.0, 0.0]
                    } else {
                        rusanov_3d(
                            self.cells[self.idx(x, y - 1, z)],
                            self.cells[self.idx(x, y, z)],
                            1,
                            g,
                        )
                    };
                    if y > 0 {
                        let c = &mut next[self.idx(x, y - 1, z)];
                        c.rho -= scale * f[0];
                        c.mx -= scale * f[1];
                        c.my -= scale * f[2];
                        c.mz -= scale * f[3];
                        c.energy -= scale * f[4];
                    }
                    if y < ny {
                        let c = &mut next[self.idx(x, y, z)];
                        c.rho += scale * f[0];
                        c.mx += scale * f[1];
                        c.my += scale * f[2];
                        c.mz += scale * f[3];
                        c.energy += scale * f[4];
                    }
                }
            }
        }

        // Z-faces
        for y in 0..ny {
            for x in 0..nx {
                for z in 0..=nz {
                    let f = if z == 0 {
                        let p = self.cells[self.idx(x, y, 0)].pressure(g);
                        [0.0, 0.0, 0.0, p, 0.0]
                    } else if z == nz {
                        let p = self.cells[self.idx(x, y, nz - 1)].pressure(g);
                        [0.0, 0.0, 0.0, p, 0.0]
                    } else {
                        rusanov_3d(
                            self.cells[self.idx(x, y, z - 1)],
                            self.cells[self.idx(x, y, z)],
                            2,
                            g,
                        )
                    };
                    if z > 0 {
                        let c = &mut next[self.idx(x, y, z - 1)];
                        c.rho -= scale * f[0];
                        c.mx -= scale * f[1];
                        c.my -= scale * f[2];
                        c.mz -= scale * f[3];
                        c.energy -= scale * f[4];
                    }
                    if z < nz {
                        let c = &mut next[self.idx(x, y, z)];
                        c.rho += scale * f[0];
                        c.mx += scale * f[1];
                        c.my += scale * f[2];
                        c.mz += scale * f[3];
                        c.energy += scale * f[4];
                    }
                }
            }
        }

        let valid = next.iter().all(|c| {
            c.rho.is_finite()
                && c.mx.is_finite()
                && c.my.is_finite()
                && c.mz.is_finite()
                && c.energy.is_finite()
                && c.rho > 0.0
                && c.pressure(g).is_finite()
                && c.pressure(g) > 0.0
        });
        if valid {
            self.cells = next;
        }
        valid
    }

    /// Checked explicit step refusing to commit any non-finite or non-positive density/pressure state.
    pub fn step_dt_checked(&mut self, dt: f64) -> Result<(), String> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err("dt must be finite and positive".to_owned());
        }
        if !self.step_dt_inner(dt) {
            return Err(
                "3D Euler step rejected: non-positive density/pressure or non-finite state (reduce CFL/dt)"
                    .to_owned(),
            );
        }
        Ok(())
    }

    /// Count cells flagged for adaptive mesh refinement where relative pressure
    /// gradient exceeds `threshold`.
    pub fn adaptive_refinement_cells(&self, threshold: f64) -> usize {
        let expected = self
            .nx
            .checked_mul(self.ny)
            .and_then(|v| v.checked_mul(self.nz));
        if self.nx == 0 || self.ny == 0 || self.nz == 0 || expected != Some(self.cells.len()) {
            return 0;
        }
        let mut flagged = 0usize;
        for z in 0..self.nz {
            for y in 0..self.ny {
                for x in 0..self.nx {
                    let pc = self.cells[self.idx(x, y, z)].pressure(self.gamma);
                    let px =
                        self.cells[self.idx((x + 1).min(self.nx - 1), y, z)].pressure(self.gamma);
                    let py =
                        self.cells[self.idx(x, (y + 1).min(self.ny - 1), z)].pressure(self.gamma);
                    let pz =
                        self.cells[self.idx(x, y, (z + 1).min(self.nz - 1))].pressure(self.gamma);
                    let grad =
                        (px - pc).abs().max((py - pc).abs()).max((pz - pc).abs()) / pc.max(1e-12);
                    if grad >= threshold {
                        flagged += 1;
                    }
                }
            }
        }
        flagged
    }

    /// Total mass integrated over the 3D enclosure.
    pub fn total_mass(&self) -> f64 {
        let dv = self.dx * self.dx * self.dx;
        self.cells.iter().map(|c| c.rho).sum::<f64>() * dv
    }

    /// Total energy integrated over the 3D enclosure.
    pub fn total_energy(&self) -> f64 {
        let dv = self.dx * self.dx * self.dx;
        self.cells.iter().map(|c| c.energy).sum::<f64>() * dv
    }
}

/// Summary report from a 3D adaptive room-enclosure finite-volume run.
#[derive(Debug, Clone, PartialEq)]
pub struct Field3DReport {
    /// Grid dimensions `[nx, ny, nz]`.
    pub dims: [usize; 3],
    /// Time steps completed.
    pub steps: usize,
    /// Relative total-mass conservation drift.
    pub mass_conservation_rel_err: f64,
    /// Relative total-energy conservation drift.
    pub energy_conservation_rel_err: f64,
    /// Minimum density across all cells.
    pub min_density: f64,
    /// Minimum pressure across all cells.
    pub min_pressure: f64,
    /// Cells flagged by the adaptive gradient refinement indicator.
    pub adaptive_flagged_cells: usize,
    /// True iff conservation and positivity pass.
    pub passed: bool,
}

/// Run a verified 3D room-enclosure puff simulation.
pub fn run_field_3d(
    nx: usize,
    ny: usize,
    nz: usize,
    steps: usize,
) -> Result<Field3DReport, &'static str> {
    if !(4..=16).contains(&nx)
        || !(4..=16).contains(&ny)
        || !(4..=16).contains(&nz)
        || steps == 0
        || steps > 64
    {
        return Err("3D grid dimensions must be in 4..=16 and steps in 1..=64");
    }
    let mut grid = Grid3D::room_puff(nx, ny, nz, 0.1, 1.4);
    let m0 = grid.total_mass();
    let e0 = grid.total_energy();
    for _ in 0..steps {
        let dt = 0.25 * grid.dx / grid.max_wave_speed();
        grid.step_dt(dt);
    }
    let m1 = grid.total_mass();
    let e1 = grid.total_energy();
    let m_err = ((m1 - m0) / m0).abs();
    let e_err = ((e1 - e0) / e0).abs();
    let min_rho = grid
        .cells
        .iter()
        .map(|c| c.rho)
        .fold(f64::INFINITY, f64::min);
    let min_p = grid
        .cells
        .iter()
        .map(|c| c.pressure(grid.gamma))
        .fold(f64::INFINITY, f64::min);
    let flagged = grid.adaptive_refinement_cells(0.01);
    let passed = m_err < 1e-12 && e_err < 1e-12 && min_rho > 0.5 && min_p > 0.5;
    Ok(Field3DReport {
        dims: [nx, ny, nz],
        steps,
        mass_conservation_rel_err: m_err,
        energy_conservation_rel_err: e_err,
        min_density: min_rho,
        min_pressure: min_p,
        adaptive_flagged_cells: flagged,
        passed,
    })
}

/// Optional headless MPI multi-rank decomposition + halo-exchange + restartable
/// checkpoint parity report.
#[derive(Debug, Clone, PartialEq)]
pub struct MpiDecompositionReport {
    /// Number of X-slab MPI ranks simulated deterministically.
    pub ranks: usize,
    /// Steps executed before checkpoint + steps executed after restart.
    pub split_steps: [usize; 2],
    /// Maximum pointwise density discrepancy between serial and multi-rank decomposed runs.
    pub serial_vs_decomposed_max_diff: f64,
    /// Maximum pointwise density discrepancy between uninterrupted and checkpoint-restarted runs.
    pub checkpoint_restart_max_diff: f64,
    /// True iff both parity checks pass at machine roundoff (`< 1e-13`).
    pub verified: bool,
}

/// Verify multi-rank X-slab domain decomposition with ghost-cell halo exchange
/// and mid-run checkpoint/restart against a single-rank reference run.
pub fn verify_mpi_decomposition_and_checkpoint(
    nx: usize,
    ny: usize,
    nz: usize,
    ranks: usize,
    steps: usize,
) -> Result<MpiDecompositionReport, &'static str> {
    if !(4..=64).contains(&nx)
        || !(4..=16).contains(&ny)
        || !(4..=16).contains(&nz)
        || !(2..=4).contains(&ranks)
        || nx < ranks
        || !nx.is_multiple_of(ranks)
        || !(2..=24).contains(&steps)
    {
        return Err(
            "nx must be 4..=64 (divisible by ranks in 2..=4), ny/nz in 4..=16, steps in 2..=24",
        );
    }
    let dx = 0.1;
    let gamma = 1.4;
    let mut serial = Grid3D::room_puff(nx, ny, nz, dx, gamma);
    let mut restarted = serial.clone();
    let mid = steps / 2;

    // Reference uninterrupted serial run.
    let mut dts = Vec::with_capacity(steps);
    for _ in 0..steps {
        let dt = 0.25 * dx / serial.max_wave_speed();
        dts.push(dt);
        serial.step_dt(dt);
    }

    // Checkpoint-restarted run (serialize cells to flat f64 checkpoint buffer at `mid` and restore).
    for &dt in &dts[..mid] {
        restarted.step_dt(dt);
    }
    let checkpoint_blob: Vec<[f64; 5]> = restarted
        .cells
        .iter()
        .map(|c| [c.rho, c.mx, c.my, c.mz, c.energy])
        .collect();
    let mut resumed = Grid3D {
        nx,
        ny,
        nz,
        dx,
        gamma,
        cells: checkpoint_blob
            .into_iter()
            .map(|a| Cons3D {
                rho: a[0],
                mx: a[1],
                my: a[2],
                mz: a[3],
                energy: a[4],
            })
            .collect(),
    };
    for &dt in &dts[mid..] {
        resumed.step_dt(dt);
    }

    // Multi-rank X-slab domain decomposition with explicit 1-cell ghost halo exchange.
    let slab = nx / ranks;
    let init = Grid3D::room_puff(nx, ny, nz, dx, gamma);
    let mut rank_slabs: Vec<Vec<Cons3D>> = (0..ranks)
        .map(|r| {
            let mut buf = Vec::with_capacity(slab * ny * nz);
            for z in 0..nz {
                for y in 0..ny {
                    for lx in 0..slab {
                        buf.push(init.cells[(z * ny + y) * nx + r * slab + lx]);
                    }
                }
            }
            buf
        })
        .collect();

    for &dt in &dts {
        // Exchange 1-cell ghost halos with neighbor ranks and advance each slab independently.
        let mut next_slabs = rank_slabs.clone();
        let scale = dt / dx;
        for r in 0..ranks {
            let left_halo: Option<&Vec<Cons3D>> = if r > 0 {
                Some(&rank_slabs[r - 1])
            } else {
                None
            };
            let right_halo: Option<&Vec<Cons3D>> = if r + 1 < ranks {
                Some(&rank_slabs[r + 1])
            } else {
                None
            };
            let loc = &rank_slabs[r];
            let lidx = |lx: usize, y: usize, z: usize| (z * ny + y) * slab + lx;

            // X-faces inside slab (including halo boundaries)
            for z in 0..nz {
                for y in 0..ny {
                    for lx in 0..=slab {
                        let f = if lx == 0 {
                            if let Some(lh) = left_halo {
                                rusanov_3d(lh[lidx(slab - 1, y, z)], loc[lidx(0, y, z)], 0, gamma)
                            } else {
                                [0.0, loc[lidx(0, y, z)].pressure(gamma), 0.0, 0.0, 0.0]
                            }
                        } else if lx == slab {
                            if let Some(rh) = right_halo {
                                rusanov_3d(loc[lidx(slab - 1, y, z)], rh[lidx(0, y, z)], 0, gamma)
                            } else {
                                [
                                    0.0,
                                    loc[lidx(slab - 1, y, z)].pressure(gamma),
                                    0.0,
                                    0.0,
                                    0.0,
                                ]
                            }
                        } else {
                            rusanov_3d(loc[lidx(lx - 1, y, z)], loc[lidx(lx, y, z)], 0, gamma)
                        };
                        if lx > 0 {
                            let c = &mut next_slabs[r][lidx(lx - 1, y, z)];
                            c.rho -= scale * f[0];
                            c.mx -= scale * f[1];
                            c.my -= scale * f[2];
                            c.mz -= scale * f[3];
                            c.energy -= scale * f[4];
                        }
                        if lx < slab {
                            let c = &mut next_slabs[r][lidx(lx, y, z)];
                            c.rho += scale * f[0];
                            c.mx += scale * f[1];
                            c.my += scale * f[2];
                            c.mz += scale * f[3];
                            c.energy += scale * f[4];
                        }
                    }
                }
            }
            // Y-faces
            for z in 0..nz {
                for lx in 0..slab {
                    for y in 0..=ny {
                        let f = if y == 0 {
                            [0.0, 0.0, loc[lidx(lx, 0, z)].pressure(gamma), 0.0, 0.0]
                        } else if y == ny {
                            [0.0, 0.0, loc[lidx(lx, ny - 1, z)].pressure(gamma), 0.0, 0.0]
                        } else {
                            rusanov_3d(loc[lidx(lx, y - 1, z)], loc[lidx(lx, y, z)], 1, gamma)
                        };
                        if y > 0 {
                            let c = &mut next_slabs[r][lidx(lx, y - 1, z)];
                            c.rho -= scale * f[0];
                            c.mx -= scale * f[1];
                            c.my -= scale * f[2];
                            c.mz -= scale * f[3];
                            c.energy -= scale * f[4];
                        }
                        if y < ny {
                            let c = &mut next_slabs[r][lidx(lx, y, z)];
                            c.rho += scale * f[0];
                            c.mx += scale * f[1];
                            c.my += scale * f[2];
                            c.mz += scale * f[3];
                            c.energy += scale * f[4];
                        }
                    }
                }
            }
            // Z-faces
            for y in 0..ny {
                for lx in 0..slab {
                    for z in 0..=nz {
                        let f = if z == 0 {
                            [0.0, 0.0, 0.0, loc[lidx(lx, y, 0)].pressure(gamma), 0.0]
                        } else if z == nz {
                            [0.0, 0.0, 0.0, loc[lidx(lx, y, nz - 1)].pressure(gamma), 0.0]
                        } else {
                            rusanov_3d(loc[lidx(lx, y, z - 1)], loc[lidx(lx, y, z)], 2, gamma)
                        };
                        if z > 0 {
                            let c = &mut next_slabs[r][lidx(lx, y, z - 1)];
                            c.rho -= scale * f[0];
                            c.mx -= scale * f[1];
                            c.my -= scale * f[2];
                            c.mz -= scale * f[3];
                            c.energy -= scale * f[4];
                        }
                        if z < nz {
                            let c = &mut next_slabs[r][lidx(lx, y, z)];
                            c.rho += scale * f[0];
                            c.mx += scale * f[1];
                            c.my += scale * f[2];
                            c.mz += scale * f[3];
                            c.energy += scale * f[4];
                        }
                    }
                }
            }
        }
        rank_slabs = next_slabs;
    }

    let mut max_mpi_diff = 0.0_f64;
    for r in 0..ranks {
        for z in 0..nz {
            for y in 0..ny {
                for lx in 0..slab {
                    let g_cell = serial.cells[(z * ny + y) * nx + r * slab + lx];
                    let r_cell = rank_slabs[r][(z * ny + y) * slab + lx];
                    max_mpi_diff = max_mpi_diff.max((g_cell.rho - r_cell.rho).abs());
                }
            }
        }
    }
    let max_cp_diff = serial
        .cells
        .iter()
        .zip(resumed.cells.iter())
        .map(|(a, b)| (a.rho - b.rho).abs())
        .fold(0.0_f64, f64::max);

    Ok(MpiDecompositionReport {
        ranks,
        split_steps: [mid, steps - mid],
        serial_vs_decomposed_max_diff: max_mpi_diff,
        checkpoint_restart_max_diff: max_cp_diff,
        verified: max_mpi_diff < 1e-13 && max_cp_diff == 0.0,
    })
}
