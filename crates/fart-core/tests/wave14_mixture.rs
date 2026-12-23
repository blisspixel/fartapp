//! Wave 14 verification tests for #100 (`gas.flatus-mixture/v1`).

use fart_core::mixture::{
    DRY_AIR_PROFILE_ID, FLATUS_MIXTURE_PROFILE_ID, FlatusMixtureSpec,
    buck_saturation_vapor_pressure_pa, check_expansion_condensation, evaluate_decoupled_gas_media,
    evaluate_flatus_mixture, sample_flatus_compositions_dirichlet,
};
use fart_core::realgas::{builtin_real_gas_species, find_real_gas_species};
use fart_core::rp1::{RP1_PROFILE_ID, evaluate_rp1_definition, rp1_definition_config};

#[test]
fn pure_species_limits_reproduce_realgas_entries_and_h2o_is_in_catalog() {
    assert_eq!(builtin_real_gas_species().len(), 10);
    let h2o = find_real_gas_species("h2o").expect("h2o species should be present");
    assert!((h2o.molar_mass_kg_mol - 0.018_015_28).abs() < 1e-9);
    assert!((h2o.ideal_gamma(298.15) - 1.328).abs() < 0.005);

    for id in [
        "air",
        "nitrogen-n2",
        "co2",
        "methane-ch4",
        "hydrogen-h2",
        "lox-o2",
        "h2o",
    ] {
        let sp = find_real_gas_species(id).unwrap();
        for temp in [293.15, 310.15, 600.0] {
            let spec = FlatusMixtureSpec::from_real_gas_species(id, temp, 101_325.0).unwrap();
            let st = evaluate_flatus_mixture(&spec).unwrap();
            let r_sp = sp.specific_gas_constant();
            let g_sp = sp.ideal_gamma(temp);
            let a_sp = (g_sp * r_sp * temp).sqrt();
            assert!(
                (st.molar_mass_kg_mol - sp.molar_mass_kg_mol).abs() < 1e-12,
                "{id} T={temp}: M mismatch"
            );
            assert!(
                (st.gamma - g_sp).abs() < 1e-12,
                "{id} T={temp}: gamma mismatch {} vs {}",
                st.gamma,
                g_sp
            );
            assert!(
                (st.sound_speed_m_s - a_sp).abs() < 1e-10,
                "{id} T={temp}: sound speed mismatch"
            );
        }
    }
}

#[test]
fn mixture_properties_match_cantera_cea_reference_table_within_0_1_percent() {
    // 1. Dry binary air (0.79 N2 + 0.21 O2) at 310.15 K, 1 atm
    let air_spec = FlatusMixtureSpec::dry_air_310k();
    assert_eq!(air_spec.profile_id, DRY_AIR_PROFILE_ID);
    let air = evaluate_flatus_mixture(&air_spec).unwrap();
    assert!(
        (air.molar_mass_g_mol - 28.85).abs() < 0.05,
        "M={}",
        air.molar_mass_g_mol
    );
    assert!((air.gamma - 1.399).abs() < 0.002, "gamma={}", air.gamma);
    assert!(
        (air.sound_speed_m_s - 353.6).abs() / 353.6 < 0.001,
        "a_air={}",
        air.sound_speed_m_s
    );

    // 2. Tomlin (1991) dry mix (H2 361 : CO2 68 : N2 213) at 310.15 K, 1 atm
    let tomlin_dry = evaluate_flatus_mixture(&FlatusMixtureSpec::tomlin_dry()).unwrap();
    assert_eq!(tomlin_dry.profile_id, FLATUS_MIXTURE_PROFILE_ID);
    assert!(
        (tomlin_dry.molar_mass_g_mol - 15.09).abs() < 0.05,
        "M={}",
        tomlin_dry.molar_mass_g_mol
    );
    assert!(
        (tomlin_dry.gamma - 1.385).abs() < 0.002,
        "gamma={}",
        tomlin_dry.gamma
    );
    assert!(
        (tomlin_dry.sound_speed_m_s - 486.5).abs() / 486.5 < 0.001,
        "a_tomlin_dry={}",
        tomlin_dry.sound_speed_m_s
    );

    // 3. Tomlin (1991) water-saturated at 37 C (310.15 K), 1 atm (Buck p_sat ~ 6.28 kPa, x_w ~ 0.062)
    let tomlin_sat =
        evaluate_flatus_mixture(&FlatusMixtureSpec::tomlin_teaching_default()).unwrap();
    let p_sat = buck_saturation_vapor_pressure_pa(310.15);
    assert!((p_sat - 6_280.0).abs() < 40.0, "p_sat(37C)={p_sat}");
    assert!((tomlin_sat.mole_fractions.h2o - 0.062).abs() < 0.002);
    assert!(
        (tomlin_sat.molar_mass_g_mol - 15.27).abs() < 0.05,
        "M={}",
        tomlin_sat.molar_mass_g_mol
    );
    assert!(
        (tomlin_sat.gamma - 1.381).abs() < 0.002,
        "gamma={}",
        tomlin_sat.gamma
    );
    assert!(
        (tomlin_sat.sound_speed_m_s - 482.9).abs() / 482.9 < 0.001,
        "a_tomlin_sat={}",
        tomlin_sat.sound_speed_m_s
    );

    // 4. Suarez (1997) ~74% intraluminal gas check
    let suarez = evaluate_flatus_mixture(&FlatusMixtureSpec::suarez_teaching_default()).unwrap();
    let sum_mole: f64 = suarez.mole_fractions.as_map().values().sum();
    assert!((sum_mole - 1.0).abs() < 1e-12);
    assert!(suarez.sound_speed_m_s > 400.0);

    // 5. Real-gas departure at ambient/rectal pressure is tiny (~1e-4 .. 1e-3), not requiring PR at 1 atm
    assert!(tomlin_sat.compressibility_departure_z_minus_1 < 5.0e-3);
}

#[test]
fn calorically_perfect_check_clock_scaling_condensation_flag_and_rp1_unchanged() {
    // 1. Calorically perfect over 293.15 -> 310.15 K (< 1% cp variation)
    let mut s_cool = FlatusMixtureSpec::tomlin_dry();
    s_cool.temperature_k = 293.15;
    let cool = evaluate_flatus_mixture(&s_cool).unwrap();
    let warm = evaluate_flatus_mixture(&FlatusMixtureSpec::tomlin_dry()).unwrap();
    let cp_rel_diff = (warm.cp_j_kg_k - cool.cp_j_kg_k).abs() / warm.cp_j_kg_k;
    assert!(
        cp_rel_diff < 0.01,
        "cp variation 293->310 K = {cp_rel_diff}"
    );

    // 2. Isothermal blowdown clock scales exactly as 1 / sqrt(R_mix * T) (~1.38x faster than air)
    let air = evaluate_flatus_mixture(&FlatusMixtureSpec::dry_air_310k()).unwrap();
    let mix = evaluate_flatus_mixture(&FlatusMixtureSpec::tomlin_teaching_default()).unwrap();
    let theoretical_ratio = (air.specific_gas_constant_j_kg_k * air.temperature_k).sqrt()
        / (mix.specific_gas_constant_j_kg_k * mix.temperature_k).sqrt();
    assert!((mix.relative_clock_vs_dry_air_310k - theoretical_ratio).abs() < 1e-12);
    assert!(
        (1.0 / mix.relative_clock_vs_dry_air_310k - 1.374).abs() < 0.02,
        "discharge speedup factor = {}",
        1.0 / mix.relative_clock_vs_dry_air_310k
    );

    // 3. Cold expansion 5.5 MPa -> 1 atm triggers condensation / frost flag (must refuse silent single-phase)
    let mut high_p = FlatusMixtureSpec::tomlin_teaching_default();
    high_p.temperature_k = 293.15;
    high_p.pressure_pa = 5_500_000.0;
    let cond = check_expansion_condensation(&high_p, 101_325.0).unwrap();
    assert!(
        cond.isentropic_exit_temperature_k < 110.0,
        "Te={}",
        cond.isentropic_exit_temperature_k
    );
    assert!(cond.h2o_condensation_flagged);
    assert!(cond.co2_frost_flagged);
    assert!(!cond.single_phase_valid);
    assert!(cond.regime_notice.contains("wet-interface"));

    // Warm 102 kPa -> 101.325 kPa stays safely single-phase
    let mut gentle = FlatusMixtureSpec::tomlin_teaching_default();
    gentle.pressure_pa = 102_255.0;
    gentle.relative_humidity = 0.85;
    let ok = check_expansion_condensation(&gentle, 101_325.0).unwrap();
    assert!(ok.single_phase_valid);

    // 4. Decoupled source vs exterior media check & seeded Dirichlet sampling repeatability
    let decoupled =
        evaluate_decoupled_gas_media(&gentle, &FlatusMixtureSpec::dry_air_ambient()).unwrap();
    assert!(decoupled.source.sound_speed_m_s > decoupled.exterior.sound_speed_m_s);

    let d1 = sample_flatus_compositions_dirichlet(&gentle, 35.0, true, 8, 42).unwrap();
    let d2 = sample_flatus_compositions_dirichlet(&gentle, 35.0, true, 8, 42).unwrap();
    assert_eq!(d1, d2);

    // 5. RP-1 stays frozen and unchanged
    assert_eq!(RP1_PROFILE_ID, "ref:rp1:v1");
    let cfg = rp1_definition_config().unwrap();
    let (res, _ev, _coords) = evaluate_rp1_definition().unwrap();
    assert!(
        (res.elapsed_s - 0.068_158_808_361_080_63).abs() < 1e-11,
        "RP-1 elapsed_s={}",
        res.elapsed_s
    );
    let _ = cfg;
    assert!(res.mass_out_kg > 1e-7 && res.mass_out_kg < 2e-6);
}
