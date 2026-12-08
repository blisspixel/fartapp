//! Wave 13 tests for pure-Rust 3D adaptive Euler finite-volume solver and
//! multi-rank headless MPI domain decomposition + checkpoint restart parity.

use fart_core::field3d::{Cons3D, run_field_3d, verify_mpi_decomposition_and_checkpoint};

#[test]
fn field_3d_enclosure_conserves_mass_and_energy_and_flags_gradients() {
    let rep = run_field_3d(6, 6, 6, 4).expect("3d solver");
    assert_eq!(rep.dims, [6, 6, 6]);
    assert_eq!(rep.steps, 4);
    assert!(rep.passed, "3d enclosure check failed: {rep:?}");
    assert!(rep.mass_conservation_rel_err < 1e-12);
    assert!(rep.energy_conservation_rel_err < 1e-12);
    assert!(rep.min_density > 0.0);
    assert!(rep.min_pressure > 0.0);
    assert!(rep.adaptive_flagged_cells > 0);

    // Invalid grid dimensions or zero steps are refused explicitly.
    assert!(run_field_3d(2, 6, 6, 2).is_err());
    assert!(run_field_3d(6, 2, 6, 2).is_err());
    assert!(run_field_3d(6, 6, 2, 2).is_err());
    assert!(run_field_3d(6, 6, 6, 0).is_err());
}

#[test]
fn cons3d_primitives_and_fluxes_are_consistent() {
    let c = Cons3D::from_primitive(1.2, 5.0, -3.0, 2.0, 101_325.0, 1.4);
    assert!((c.pressure(1.4) - 101_325.0).abs() < 1e-9);
    assert!(c.sound_speed(1.4) > 300.0);
    for axis in 0..3 {
        let f = c.flux_axis(axis, 1.4);
        assert!(f.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn mpi_domain_decomposition_halo_exchange_and_checkpoint_match_serial() {
    for (nx, ranks, steps) in [(16, 4, 6), (12, 3, 6), (8, 2, 4)] {
        let rep =
            verify_mpi_decomposition_and_checkpoint(nx, 4, 4, ranks, steps).expect("mpi parity");
        assert!(
            rep.verified,
            "mpi parity failed for ({nx},{ranks},{steps}): {rep:?}"
        );
        assert!(rep.serial_vs_decomposed_max_diff < 1e-13);
        assert!(rep.checkpoint_restart_max_diff < 1e-13);
        assert_eq!(rep.ranks, ranks);
        assert_eq!(rep.split_steps[0] + rep.split_steps[1], steps);
    }

    // Invalid rank/cell decompositions are refused cleanly.
    assert!(verify_mpi_decomposition_and_checkpoint(16, 4, 4, 1, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(15, 4, 4, 4, 4).is_err());
    assert!(verify_mpi_decomposition_and_checkpoint(16, 4, 4, 4, 1).is_err());
}
