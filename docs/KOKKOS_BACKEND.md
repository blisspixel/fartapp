# Verified field solver and C++20 Kokkos backend contract

The canonical reference finite-volume solver lives in pure Rust
(`crates/fart-core/src/field.rs`, `unsafe_code = "forbid"`), implementing
1D and cylindrical axisymmetric compressible Euler flow with MUSCL/minmod TVD
reconstruction, Rusanov and HLLC Riemann fluxes, and strict positivity control.

## Versioned C ABI boundary

Optional C++20 Kokkos accelerator builds (Serial, Threads/OpenMP, CUDA, HIP,
SYCL) bind behind the narrow versioned header
[fart_field_cabi.h](../include/fart_field_cabi.h) (`FART_FIELD_CABI_VERSION = 1`).

1. **CPU reference authority:** The pure Rust scalar reference passes every
   benchmark gate (`sod-shock-tube`, `uniform-advection`, `acoustic-wave`,
   `manufactured-solution`, and `axisymmetric-puff`) without requiring a C++
   compiler or GPU runtime.
2. **Deterministic reductions:** Accelerator backends must use fixed-order
   reductions for global CFL time steps and conservation sums so cross-backend
   parity stays within declared binary64 tolerances.
3. **Zero hidden fallback:** An unavailable or mismatched backend refuses
   explicitly rather than silently altering numerical precision or boundary
   conditions.
