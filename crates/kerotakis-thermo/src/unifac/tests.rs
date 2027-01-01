use super::*;

#[test]
fn ethanol_water_activity_coefficients() {
    let table = approved_table();

    // Ethanol: 1×CH3 + 1×CH2 + 1×OH
    let mut ethanol = GroupDecomposition::new();
    ethanol.insert(1, 1); // CH3
    ethanol.insert(2, 1); // CH2
    ethanol.insert(14, 1); // OH

    // Water: 1×H2O
    let mut water = GroupDecomposition::new();
    water.insert(16, 1); // H2O

    let compositions = vec![(ethanol, 0.5), (water, 0.5)];

    let gammas = activity_coefficients(&table, &compositions, 298.15);
    assert_eq!(gammas.len(), 2);

    // Full UNIFAC: ethanol-water at x=0.5 should show positive deviation
    assert!(
        gammas[0] > 1.0,
        "γ_ethanol should be > 1, got {}",
        gammas[0]
    );
    assert!(gammas[1] > 1.0, "γ_water should be > 1, got {}", gammas[1]);
}

#[test]
fn pure_component_gamma_is_unity() {
    let table = approved_table();
    let mut ethanol = GroupDecomposition::new();
    ethanol.insert(1, 1);
    ethanol.insert(2, 1);
    ethanol.insert(14, 1);
    let gammas = activity_coefficients(&table, &[(ethanol, 1.0)], 298.15);
    assert!((gammas[0] - 1.0).abs() < 1e-6, "pure γ = {}", gammas[0]);
}

#[test]
fn dilute_ethanol_higher_gamma() {
    let table = approved_table();
    let mut ethanol = GroupDecomposition::new();
    ethanol.insert(1, 1);
    ethanol.insert(2, 1);
    ethanol.insert(14, 1);
    let mut water = GroupDecomposition::new();
    water.insert(16, 1);
    let dilute = activity_coefficients(
        &table,
        &[(ethanol.clone(), 0.05), (water.clone(), 0.95)],
        298.15,
    );
    let conc = activity_coefficients(&table, &[(ethanol, 0.5), (water, 0.5)], 298.15);
    assert!(
        dilute[0] > conc[0],
        "dilute γ ({:.3}) > concentrated ({:.3})",
        dilute[0],
        conc[0]
    );
}

#[test]
fn infinite_dilution_is_continuous_through_trace_and_absent_components() {
    let table = approved_table();
    let ethanol = GroupDecomposition::from([(1, 1), (2, 1), (14, 1)]);
    let water = GroupDecomposition::from([(16, 1)]);
    // Both orientations matter: neither dissolved ethanol nor trace water
    // may lose its combinatorial contribution. These are continuity
    // controls within the existing model, not fitted physical constants.
    for (solute, solvent) in [(&ethanol, &water), (&water, &ethanol)] {
        for temperature in [298.15, 373.15] {
            let reference = activity_coefficients(
                &table,
                &[(solute.clone(), 1e-12), (solvent.clone(), 1.0 - 1e-12)],
                temperature,
            );
            for fraction in [1e-29, 1e-31, 1e-100, 1e-300, 0.0] {
                let actual = activity_coefficients(
                    &table,
                    &[
                        (solute.clone(), fraction),
                        (solvent.clone(), 1.0 - fraction),
                    ],
                    temperature,
                );
                for (gamma, expected) in actual.iter().zip(&reference) {
                    assert!(gamma.is_finite() && *gamma > 0.0);
                    assert!(
                            (gamma / expected - 1.0).abs() < 1e-9,
                            "discontinuous gamma at x={fraction}, T={temperature}: {actual:?} versus {reference:?}"
                        );
                }
                assert!((actual[1] - 1.0).abs() < 1e-12);
            }
        }
    }
}

#[test]
fn approved_table_has_provenance() {
    let table = approved_table();
    for g in &table.groups {
        assert!(!g.source.is_empty(), "group {} has no source", g.name);
    }
    for p in &table.interactions {
        assert!(
            !p.source.is_empty(),
            "interaction {}-{} has no source",
            p.m,
            p.n
        );
    }
}

fn gamma_inf(solute: &GroupDecomposition, solvent: &GroupDecomposition) -> f64 {
    let table = approved_table();
    let g = activity_coefficients(
        &table,
        &[(solute.clone(), 1e-9), (solvent.clone(), 1.0 - 1e-9)],
        298.15,
    );
    g[0]
}

fn methanol() -> GroupDecomposition {
    let mut g = GroupDecomposition::new();
    g.insert(15, 1); // CH3OH
    g
}

fn water() -> GroupDecomposition {
    let mut g = GroupDecomposition::new();
    g.insert(16, 1); // H2O
    g
}

fn propanone() -> GroupDecomposition {
    let mut g = GroupDecomposition::new();
    g.insert(1, 1); // CH3
    g.insert(18, 1); // CH3CO
    g
}

fn acetic_acid() -> GroupDecomposition {
    let mut g = GroupDecomposition::new();
    g.insert(1, 1); // CH3
    g.insert(42, 1); // COOH
    g
}

#[test]
fn methanol_water_gamma_inf() {
    let gi = gamma_inf(&methanol(), &water());
    assert!(
        (gi - 2.2457).abs() < 0.01,
        "γ∞(methanol in water) = {gi:.4}, expected ~2.2457"
    );
}

#[test]
fn propanone_water_gamma_inf() {
    let gi = gamma_inf(&propanone(), &water());
    assert!(
        (gi - 11.472).abs() < 0.05,
        "γ∞(propanone in water) = {gi:.4}, expected ~11.472"
    );
}

#[test]
fn acetic_acid_water_gamma_inf() {
    let gi = gamma_inf(&acetic_acid(), &water());
    assert!(
        (gi - 3.506).abs() < 0.02,
        "γ∞(acetic acid in water) = {gi:.4}, expected ~3.506"
    );
}

#[test]
fn methanol_propanone_gamma_inf() {
    let gi = gamma_inf(&methanol(), &propanone());
    assert!(
        (gi - 1.961).abs() < 0.01,
        "γ∞(methanol in propanone) = {gi:.4}, expected ~1.961"
    );
}

#[test]
fn acetic_acid_ethanol_gamma_inf() {
    let mut ethanol = GroupDecomposition::new();
    ethanol.insert(1, 1);
    ethanol.insert(2, 1);
    ethanol.insert(14, 1);
    let gi = gamma_inf(&acetic_acid(), &ethanol);
    assert!(
        (gi - 0.963).abs() < 0.01,
        "γ∞(acetic acid in ethanol) = {gi:.4}, expected ~0.963"
    );
}

#[test]
fn table_covers_eight_main_groups() {
    let table = approved_table();
    let mut mains: Vec<u32> = table.groups.iter().map(|g| g.main_group).collect();
    mains.sort();
    mains.dedup();
    assert_eq!(mains, vec![1, 3, 5, 6, 7, 9, 11, 20]);
}

fn ethanol_water_composition() -> Vec<(GroupDecomposition, f64)> {
    let mut ethanol = GroupDecomposition::new();
    ethanol.insert(1, 1);
    ethanol.insert(2, 1);
    ethanol.insert(14, 1);
    let mut water = GroupDecomposition::new();
    water.insert(16, 1);
    vec![(ethanol, 0.5), (water, 0.5)]
}

#[test]
fn missing_forward_interaction_is_a_named_refusal() {
    let mut table = approved_table();
    table.interactions.retain(|p| !(p.m == 1 && p.n == 7));

    let error = try_activity_coefficients(&table, &ethanol_water_composition(), 298.15)
        .expect_err("a missing a_1_7 must never become an ideal interaction");

    assert_eq!(
        error,
        UnifacError::MissingInteraction(MissingInteraction {
            from_main_group: 1,
            to_main_group: 7,
        })
    );
    assert!(error.to_string().contains("a_1_7"));
}

#[test]
fn reverse_interaction_does_not_stand_in_for_missing_direction() {
    let mut table = approved_table();
    table.interactions.retain(|p| !(p.m == 7 && p.n == 1));
    assert!(table.interaction(1, 7).is_some());

    let error = try_activity_coefficients(&table, &ethanol_water_composition(), 298.15)
        .expect_err("a_1_7 cannot substitute for missing a_7_1");

    assert_eq!(
        error,
        UnifacError::MissingInteraction(MissingInteraction {
            from_main_group: 7,
            to_main_group: 1,
        })
    );
}

#[test]
fn self_interaction_is_defined_without_a_table_row() {
    let mut table = approved_table();
    table.groups.retain(|g| g.main_group == 7);
    table.interactions.clear();
    let mut water = GroupDecomposition::new();
    water.insert(16, 1);

    let gamma = try_activity_coefficients(&table, &[(water, 1.0)], 298.15)
        .expect("UNIFAC defines a_mm=0 and psi_mm=1");

    assert!((gamma[0] - 1.0).abs() < 1e-12);
}

#[test]
#[should_panic(expected = "UNIFAC calculation refused: UNIFAC parameter table is missing")]
fn compatibility_entry_point_also_fails_closed() {
    let mut table = approved_table();
    table.interactions.retain(|p| !(p.m == 1 && p.n == 7));

    let _ = activity_coefficients(&table, &ethanol_water_composition(), 298.15);
}
