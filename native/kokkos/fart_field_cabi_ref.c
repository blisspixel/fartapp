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

static void hllc_interface(
    fart_cons1d_t ul,
    fart_cons1d_t ur,
    double gamma,
    double out_flux[3]
) {
    double u_l = cell_velocity(ul);
    double u_r = cell_velocity(ur);
    double p_l = cell_pressure(ul, gamma);
    double p_r = cell_pressure(ur, gamma);
    double a_l = cell_sound_speed(ul, gamma);
    double a_r = cell_sound_speed(ur, gamma);
    double s_l = (u_l - a_l) < (u_r - a_r) ? (u_l - a_l) : (u_r - a_r);
    double s_r = (u_l + a_l) > (u_r + a_r) ? (u_l + a_l) : (u_r + a_r);
    double fl[3] = { ul.mom, ul.mom * u_l + p_l, u_l * (ul.energy + p_l) };
    double fr[3] = { ur.mom, ur.mom * u_r + p_r, u_r * (ur.energy + p_r) };

    if (s_l >= 0.0) {
        out_flux[0] = fl[0];
        out_flux[1] = fl[1];
        out_flux[2] = fl[2];
        return;
    }
    if (s_r <= 0.0) {
        out_flux[0] = fr[0];
        out_flux[1] = fr[1];
        out_flux[2] = fr[2];
        return;
    }
    double denom = ul.rho * (s_l - u_l) - ur.rho * (s_r - u_r);
    if (fabs(denom) < 1e-14) {
        rusanov_interface(ul, ur, gamma, out_flux);
        return;
    }
    double s_star = (p_r - p_l + ul.mom * (s_l - u_l) - ur.mom * (s_r - u_r)) / denom;
    if (s_star >= 0.0) {
        if (fabs(s_l - s_star) < 1e-14 || fabs(s_l - u_l) < 1e-14) {
            rusanov_interface(ul, ur, gamma, out_flux);
            return;
        }
        double c_l = ul.rho * (s_l - u_l) / (s_l - s_star);
        double u_star[3] = {
            c_l,
            c_l * s_star,
            c_l * (ul.energy / ul.rho + (s_star - u_l) * (s_star + p_l / (ul.rho * (s_l - u_l))))
        };
        out_flux[0] = fl[0] + s_l * (u_star[0] - ul.rho);
        out_flux[1] = fl[1] + s_l * (u_star[1] - ul.mom);
        out_flux[2] = fl[2] + s_l * (u_star[2] - ul.energy);
    } else {
        if (fabs(s_r - s_star) < 1e-14 || fabs(s_r - u_r) < 1e-14) {
            rusanov_interface(ul, ur, gamma, out_flux);
            return;
        }
        double c_r = ur.rho * (s_r - u_r) / (s_r - s_star);
        double u_star[3] = {
            c_r,
            c_r * s_star,
            c_r * (ur.energy / ur.rho + (s_star - u_r) * (s_star + p_r / (ur.rho * (s_r - u_r))))
        };
        out_flux[0] = fr[0] + s_r * (u_star[0] - ur.rho);
        out_flux[1] = fr[1] + s_r * (u_star[1] - ur.mom);
        out_flux[2] = fr[2] + s_r * (u_star[2] - ur.energy);
    }
}

static int32_t fail_receipt(fart_field_step_receipt_t* out_receipt, int32_t code) {
    if (out_receipt != NULL) {
        out_receipt->abi_version = FART_FIELD_CABI_VERSION;
        out_receipt->steps_completed = 0u;
        out_receipt->final_time_s = 0.0;
        out_receipt->min_density = 0.0;
        out_receipt->min_pressure = 0.0;
        out_receipt->status_code = code;
    }
    return code;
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
    if (cells == NULL || out_receipt == NULL || cell_count < 2u || cell_count > 65536u) {
        return fail_receipt(out_receipt, 1);
    }
    if (!(isfinite(length_m) && length_m > 0.0 && isfinite(gamma) && gamma > 1.0 &&
          isfinite(t_end) && t_end >= 0.0 && isfinite(cfl) && cfl > 0.0 && cfl <= 0.5)) {
        return fail_receipt(out_receipt, 2);
    }
    if (flux != FART_FLUX_RUSANOV && flux != FART_FLUX_HLLC) {
        return fail_receipt(out_receipt, 5);
    }

    double min_rho = INFINITY;
    double min_p = INFINITY;
    for (size_t i = 0; i < cell_count; ++i) {
        if (!(isfinite(cells[i].rho) && cells[i].rho > 0.0 &&
              isfinite(cells[i].mom) && isfinite(cells[i].energy))) {
            return fail_receipt(out_receipt, 4);
        }
        double p = cell_pressure(cells[i], gamma);
        if (!(isfinite(p) && p > 0.0)) {
            return fail_receipt(out_receipt, 4);
        }
        if (cells[i].rho < min_rho) {
            min_rho = cells[i].rho;
        }
        if (p < min_p) {
            min_p = p;
        }
    }

    fart_cons1d_t* next = (fart_cons1d_t*)calloc(cell_count, sizeof(fart_cons1d_t));
    double (*fluxes)[3] = (double (*)[3])calloc(cell_count + 1u, sizeof(*fluxes));
    if (next == NULL || fluxes == NULL) {
        free(next);
        free(fluxes);
        return fail_receipt(out_receipt, 3);
    }

    double dx = length_m / (double)cell_count;
    double t = 0.0;
    uint32_t steps = 0u;

    while (t < t_end * (1.0 - 1e-12) && steps < 4000u) {
        double max_speed = 1e-6;
        for (size_t i = 0; i < cell_count; ++i) {
            double spd = fabs(cell_velocity(cells[i])) + cell_sound_speed(cells[i], gamma);
            if (!isfinite(spd)) {
                free(next);
                free(fluxes);
                return fail_receipt(out_receipt, 4);
            }
            if (spd > max_speed) {
                max_speed = spd;
            }
        }
        double dt = cfl * dx / max_speed;
        if (t + dt > t_end) {
            dt = t_end - t;
        }

        int accepted = 0;
        for (int attempt = 0; attempt < 8; ++attempt) {
            fart_flux_scheme_t step_flux = (attempt == 0) ? flux : FART_FLUX_RUSANOV;
            for (size_t face = 0; face <= cell_count; ++face) {
                if (!periodic && (face == 0u || face == cell_count)) {
                    size_t idx = (face == 0u) ? 0u : (cell_count - 1u);
                    fluxes[face][0] = 0.0;
                    fluxes[face][1] = cell_pressure(cells[idx], gamma);
                    fluxes[face][2] = 0.0;
                } else {
                    size_t li = (face == 0u) ? (cell_count - 1u) : (face - 1u);
                    size_t ri = (face == cell_count) ? 0u : face;
                    if (step_flux == FART_FLUX_HLLC) {
                        hllc_interface(cells[li], cells[ri], gamma, fluxes[face]);
                    } else {
                        rusanov_interface(cells[li], cells[ri], gamma, fluxes[face]);
                    }
                }
            }

            int all_positive = 1;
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
                double cand_p = cell_pressure(cand, gamma);
                if (isfinite(cand.rho) && isfinite(cand.mom) && isfinite(cand.energy) &&
                    isfinite(cand_p) && cand.rho > 1e-12 && cand_p > 1e-12) {
                    next[i] = cand;
                } else {
                    all_positive = 0;
                    break;
                }
            }
            if (all_positive) {
                accepted = 1;
                break;
            }
            dt *= 0.5;
        }

        if (!accepted) {
            free(next);
            free(fluxes);
            return fail_receipt(out_receipt, 6);
        }

        for (size_t i = 0; i < cell_count; ++i) {
            cells[i] = next[i];
            double p = cell_pressure(cells[i], gamma);
            if (cells[i].rho < min_rho) {
                min_rho = cells[i].rho;
            }
            if (p < min_p) {
                min_p = p;
            }
        }
        if (t + dt <= t) {
            free(next);
            free(fluxes);
            return fail_receipt(out_receipt, 7);
        }
        t += dt;
        steps += 1u;
    }

    free(next);
    free(fluxes);

    if (t < t_end * (1.0 - 1e-12)) {
        out_receipt->abi_version = FART_FIELD_CABI_VERSION;
        out_receipt->steps_completed = steps;
        out_receipt->final_time_s = t;
        out_receipt->min_density = min_rho;
        out_receipt->min_pressure = min_p;
        out_receipt->status_code = 8;
        return 8;
    }

    out_receipt->abi_version = FART_FIELD_CABI_VERSION;
    out_receipt->steps_completed = steps;
    out_receipt->final_time_s = t;
    out_receipt->min_density = min_rho;
    out_receipt->min_pressure = min_p;
    out_receipt->status_code = 0;
    return 0;
}
