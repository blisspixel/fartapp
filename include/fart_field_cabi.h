/*
 * Versioned C ABI boundary for optional C++20 Kokkos field-solver accelerators
 * (fart-field-cabi/v1). Pure CPU scalar Rust remains the canonical reference;
 * Kokkos Serial, OpenMP/Threads, CUDA, HIP, and SYCL backends implement this
 * exact narrow ABI with fixed-order deterministic reductions.
 */
#ifndef FART_FIELD_CABI_H
#define FART_FIELD_CABI_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define FART_FIELD_CABI_VERSION 1u

typedef enum fart_flux_scheme_t {
    FART_FLUX_RUSANOV = 0,
    FART_FLUX_HLLC = 1
} fart_flux_scheme_t;

typedef struct fart_cons1d_t {
    double rho;
    double mom;
    double energy;
} fart_cons1d_t;

typedef struct fart_field_step_receipt_t {
    uint32_t abi_version;
    uint32_t steps_completed;
    double final_time_s;
    double min_density;
    double min_pressure;
    int32_t status_code; /* 0 = ok, non-zero = explicit refusal */
} fart_field_step_receipt_t;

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
);

#ifdef __cplusplus
}
#endif

#endif /* FART_FIELD_CABI_H */
