/*
 * Clean-room C11 reference implementation of fart-field-cabi/v1
 * (include/fart_field_cabi.h). Provides a portable CPU reference for
 * optional C++20 Kokkos backend parity testing without external dependencies.
 */
#include "../../include/fart_field_cabi.h"

#include <math.h>
#include <stdlib.h>

static double cell_velocity(fart_cons1d_t c) {
    return c.mom / c.rho;
}

static double cell_pressure(fart_cons1d_t c, double gamma) {
    double u = cell_velocity(c);
    return (gamma - 1.0) * (c.energy - 0.5 * c.rho * u * u);
}

static double cell_sound_speed(fart_cons1d_t c, double gamma) {
    double p = cell_pressure(c, gamma);
    if (p < 1e-18) {
        p = 1e-18;
    }
    double rho = c.rho > 1e-18 ? c.rho : 1e-18;
    return sqrt(gamma * p / rho);
}

static void rusanov_interface(
    fart_cons1d_t ul,
    fart_cons1d_t ur,
    double gamma,
    double out_flux[3]
) {
    double u_l = cell_velocity(ul);
    double u_r = cell_velocity(ur);
    double p_l = cell_pressure(ul, gamma);
    double p_r = cell_pressure(ur, gamma);
    double fl[3] = { ul.mom, ul.mom * u_l + p_l, u_l * (ul.energy + p_l) };
    double fr[3] = { ur.mom, ur.mom * u_r + p_r, u_r * (ur.energy + p_r) };
    double sl = fabs(u_l) + cell_sound_speed(ul, gamma);
    double sr = fabs(u_r) + cell_sound_speed(ur, gamma);
    double smax = sl > sr ? sl : sr;
    out_flux[0] = 0.5 * (fl[0] + fr[0]) - 0.5 * smax * (ur.rho - ul.rho);
    out_flux[1] = 0.5 * (fl[1] + fr[1]) - 0.5 * smax * (ur.mom - ul.mom);
    out_flux[2] = 0.5 * (fl[2] + fr[2]) - 0.5 * smax * (ur.energy - ul.energy);
}

int32_t fart_field_evolve_1d(
    fart_cons1d_t* cells,
    size_t cell_count,
    double length_m,
    double gamma,
    double t_end,
    double cfl,
    uint8_t periodic,
    uint8_t axisymmetric,
    fart_flux_scheme_t flux,
    fart_field_step_receipt_t* out_receipt
) {
    (void)flux;
    if (cells == NULL || out_receipt == NULL || cell_count < 2 || cell_count > 65536u) {
        return 1;
    }
    if (!(length_m > 0.0 && gamma > 1.0 && t_end >= 0.0 && cfl > 0.0 && cfl <= 0.5)) {
        return 2;
    }

    fart_cons1d_t* next = (fart_cons1d_t*)calloc(cell_count, sizeof(fart_cons1d_t));
    double (*fluxes)[3] = (double (*)[3])calloc(cell_count + 1u, sizeof(*fluxes));
    if (next == NULL || fluxes == NULL) {
        free(next);
        free(fluxes);
        return 3;
    }

    double dx = length_m / (double)cell_count;
    double t = 0.0;
    uint32_t steps = 0u;
    double min_rho = 1e300;
    double min_p = 1e300;

    while (t < t_end - 1e-12 && steps < 4000u) {
        double max_speed = 1e-6;
        for (size_t i = 0; i < cell_count; ++i) {
            if (!(cells[i].rho > 0.0 && isfinite(cells[i].rho) && isfinite(cells[i].energy))) {
                free(next);
                free(fluxes);
                return 4;
            }
            double p = cell_pressure(cells[i], gamma);
            if (cells[i].rho < min_rho) {
                min_rho = cells[i].rho;
            }
            if (p < min_p) {
                min_p = p;
            }
            double spd = fabs(cell_velocity(cells[i])) + cell_sound_speed(cells[i], gamma);
            if (spd > max_speed) {
                max_speed = spd;
            }
        }
        double dt = cfl * dx / max_speed;
        if (t + dt > t_end) {
            dt = t_end - t;
        }

        for (size_t face = 0; face <= cell_count; ++face) {
            if (!periodic && (face == 0 || face == cell_count)) {
                size_t idx = (face == 0) ? 0 : (cell_count - 1u);
                fluxes[face][0] = 0.0;
                fluxes[face][1] = cell_pressure(cells[idx], gamma);
                fluxes[face][2] = 0.0;
            } else {
                size_t li = (face == 0) ? (cell_count - 1u) : (face - 1u);
                size_t ri = (face == cell_count) ? 0 : face;
                rusanov_interface(cells[li], cells[ri], gamma, fluxes[face]);
            }
        }

        for (size_t i = 0; i < cell_count; ++i) {
            fart_cons1d_t cand;
            cand.rho = cells[i].rho - (dt / dx) * (fluxes[i + 1u][0] - fluxes[i][0]);
            cand.mom = cells[i].mom - (dt / dx) * (fluxes[i + 1u][1] - fluxes[i][1]);
            cand.energy = cells[i].energy - (dt / dx) * (fluxes[i + 1u][2] - fluxes[i][2]);
            if (axisymmetric) {
                double r = ((double)i + 0.5) * dx + 0.1;
                double u = cell_velocity(cells[i]);
                double p = cell_pressure(cells[i], gamma);
                cand.rho -= (dt / r) * cells[i].mom;
                cand.mom -= (dt / r) * (cells[i].mom * u);
                cand.energy -= (dt / r) * (u * (cells[i].energy + p));
            }
            if (cand.rho > 1e-12 && cell_pressure(cand, gamma) > 1e-12) {
                next[i] = cand;
            } else {
                next[i] = cells[i];
            }
        }

        for (size_t i = 0; i < cell_count; ++i) {
            cells[i] = next[i];
        }
        t += dt;
        steps += 1u;
    }

    free(next);
    free(fluxes);

    out_receipt->abi_version = FART_FIELD_CABI_VERSION;
    out_receipt->steps_completed = steps;
    out_receipt->final_time_s = t;
    out_receipt->min_density = min_rho;
    out_receipt->min_pressure = min_p;
    out_receipt->status_code = 0;
    return 0;
}
