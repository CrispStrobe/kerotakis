use super::*;
use crate::local_equilibrium::{
    LocalEquilibriumComponent, LocalEquilibriumReaction, LocalEquilibriumSpecies,
    LocalEquilibriumTerm,
};

const EQUAL: &[ElectrodiffusionSpecies<'_>] = &[
    ElectrodiffusionSpecies {
        id: "C+",
        charge: 1,
        diffusivity_m2_per_s: 1.0e-9,
    },
    ElectrodiffusionSpecies {
        id: "A-",
        charge: -1,
        diffusivity_m2_per_s: 1.0e-9,
    },
];

#[test]
fn bernoulli_flux_has_the_constant_field_identity() {
    for value in [-20.0, -1.0, -1e-7, 0.0, 1e-7, 1.0, 20.0] {
        assert!((bernoulli(-value) - value.exp() * bernoulli(value)).abs() < 1e-10);
    }
}

#[test]
fn equal_mobilities_need_no_junction_potential() {
    let state = NernstPlanckDomain::default()
        .zero_current_junction(EQUAL, &[100.0, 100.0], &[10.0, 10.0])
        .unwrap();
    assert!(state.potential_difference_v.abs() < 1e-9);
    assert!(state.ionic_current_density_a_per_m2.abs() < 1e-8);
    assert!((state.fluxes_mol_per_m2_s[0] - state.fluxes_mol_per_m2_s[1]).abs() < 1e-12);
}

#[test]
fn unequal_mobilities_compute_a_zero_current_liquid_junction() {
    let unequal = [
        EQUAL[0],
        ElectrodiffusionSpecies {
            diffusivity_m2_per_s: 2.0e-9,
            ..EQUAL[1]
        },
    ];
    let state = NernstPlanckDomain::default()
        .zero_current_junction(&unequal, &[100.0, 100.0], &[10.0, 10.0])
        .unwrap();
    assert!(state.potential_difference_v.abs() > 1e-4);
    assert!(state.ionic_current_density_a_per_m2.abs() < 1e-8);
    let swapped = [
        ElectrodiffusionSpecies {
            diffusivity_m2_per_s: 2.0e-9,
            ..EQUAL[0]
        },
        EQUAL[1],
    ];
    let mirror = NernstPlanckDomain::default()
        .zero_current_junction(&swapped, &[100.0, 100.0], &[10.0, 10.0])
        .unwrap();
    assert!((state.potential_difference_v + mirror.potential_difference_v).abs() < 1e-9);
}

/// Slope of the ionic current in the potential. The bisection stops when
/// the current is inside its tolerance, so the potential that tolerance
/// buys is `current_tolerance_a_per_m2 / |dI/dphi|` -- which is what makes
/// the solver's working range a property of the case rather than a
/// constant.
fn current_slope(
    domain: NernstPlanckDomain,
    ions: &[ElectrodiffusionSpecies<'_>],
    left: &[f64],
    right: &[f64],
    potential: f64,
) -> f64 {
    let step = 1.0e-8;
    let above = ionic_current_density(
        ions,
        &fluxes_at_potential(domain, ions, left, right, potential + step),
    );
    let below = ionic_current_density(
        ions,
        &fluxes_at_potential(domain, ions, left, right, potential - step),
    );
    (above - below) / (2.0 * step)
}

#[test]
fn binary_junction_grid_matches_the_constant_field_closed_form() {
    // The grid deliberately runs past what a bench reaches, because a grid
    // that stops where the solver stops is not evidence of a working
    // range: two molar, the 9.31e-9 m^2/s of the hydrogen ion, and a ten
    // micrometre diffusion layer are all inside it.
    let mut worst_ratio: f64 = 0.0;
    for layer_thickness_m in [1.0e-4, 1.0e-5] {
        for left in [1.0, 10.0, 100.0, 1_000.0, 2_000.0] {
            for right in [0.5, 5.0, 50.0, 500.0] {
                for (cation_diffusivity, anion_diffusivity) in [
                    (0.5e-9, 2.0e-9),
                    (1.0e-9, 1.0e-9),
                    (3.0e-9, 0.7e-9),
                    (5.0e-9, 0.7e-9),
                    (9.31e-9, 2.03e-9),
                ] {
                    let ions = [
                        ElectrodiffusionSpecies {
                            diffusivity_m2_per_s: cation_diffusivity,
                            ..EQUAL[0]
                        },
                        ElectrodiffusionSpecies {
                            diffusivity_m2_per_s: anion_diffusivity,
                            ..EQUAL[1]
                        },
                    ];
                    let domain = NernstPlanckDomain {
                        layer_thickness_m,
                        ..Default::default()
                    };
                    let state = domain
                        .zero_current_junction(&ions, &[left, left], &[right, right])
                        .unwrap_or_else(|error| {
                            panic!(
                                "L={layer_thickness_m} {left}->{right} \
                                     D={cation_diffusivity}/{anion_diffusivity}: {error}"
                            )
                        });
                    let ratio = (cation_diffusivity * left + anion_diffusivity * right)
                        / (cation_diffusivity * right + anion_diffusivity * left);
                    let expected = GAS_CONSTANT * 298.15 / FARADAY * ratio.ln();
                    let slope = current_slope(
                        domain,
                        &ions,
                        &[left, left],
                        &[right, right],
                        state.potential_difference_v,
                    );
                    let allowed = 2.0 * domain.current_tolerance_a_per_m2 / slope.abs() + 1.0e-14;
                    let error = (state.potential_difference_v - expected).abs();
                    worst_ratio = worst_ratio.max(error / allowed);
                    assert!(
                        error <= allowed,
                        "L={layer_thickness_m} {left}->{right} \
                             D={cation_diffusivity}/{anion_diffusivity}: \
                             {} vs {expected}, error {error} > {allowed}",
                        state.potential_difference_v
                    );
                    assert!(
                        state.ionic_current_density_a_per_m2.abs()
                            <= domain.current_tolerance_a_per_m2
                    );
                }
            }
        }
    }
    // The bound is the real one, not a loose one: something on the grid
    // must come close to spending the whole budget.
    assert!(worst_ratio > 0.1, "accuracy bound is slack: {worst_ratio}");
}

#[test]
fn the_fastest_aqueous_ions_and_bench_strengths_are_inside_the_working_range() {
    // Each of these sat one step past the edge of the original grid and
    // refused with `DidNotConverge` under the old constant 1e-12 bracket
    // floor, because the floor sat above the
    // `current_tolerance / |dI/dphi|` those cases need.
    let cliff = [
        ("two molar", 2_000.0, 500.0, 3.0e-9, 0.7e-9, 1.0e-4),
        ("fast cation", 1_000.0, 500.0, 5.0e-9, 0.7e-9, 1.0e-4),
        (
            "ten micrometre layer",
            1_000.0,
            500.0,
            3.0e-9,
            0.7e-9,
            1.0e-5,
        ),
        (
            "hydrogen ion at one molar",
            1_000.0,
            500.0,
            9.31e-9,
            2.03e-9,
            1.0e-4,
        ),
    ];
    for (name, left, right, cation_diffusivity, anion_diffusivity, layer_thickness_m) in cliff {
        let ions = [
            ElectrodiffusionSpecies {
                diffusivity_m2_per_s: cation_diffusivity,
                ..EQUAL[0]
            },
            ElectrodiffusionSpecies {
                diffusivity_m2_per_s: anion_diffusivity,
                ..EQUAL[1]
            },
        ];
        let domain = NernstPlanckDomain {
            layer_thickness_m,
            ..Default::default()
        };
        let state = domain
            .zero_current_junction(&ions, &[left, left], &[right, right])
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let ratio = (cation_diffusivity * left + anion_diffusivity * right)
            / (cation_diffusivity * right + anion_diffusivity * left);
        let expected = GAS_CONSTANT * 298.15 / FARADAY * ratio.ln();
        assert!(
            (state.potential_difference_v - expected).abs() < 1e-11,
            "{name}: {} vs {expected}",
            state.potential_difference_v
        );
        // Pin the defect: the old constant floor refuses every one of them.
        assert_eq!(
            NernstPlanckDomain {
                potential_tolerance_v: Some(1.0e-12),
                ..domain
            }
            .zero_current_junction(&ions, &[left, left], &[right, right]),
            Err(ElectrodiffusionError::DidNotConverge),
            "{name} no longer needs a finer bracket than 1e-12 V"
        );
    }
}

#[test]
fn multi_ion_junction_matches_the_goldman_hodgkin_katz_voltage() {
    // With every ion monovalent the zero-current constant-field condition
    // has an exact closed form for any number of ions and any asymmetric
    // pair of electroneutral endpoints, so this oracle tests far more than
    // the binary symmetric case.
    let ions = [
        ElectrodiffusionSpecies {
            id: "H+",
            charge: 1,
            diffusivity_m2_per_s: 9.31e-9,
        },
        ElectrodiffusionSpecies {
            id: "Na+",
            charge: 1,
            diffusivity_m2_per_s: 1.33e-9,
        },
        ElectrodiffusionSpecies {
            id: "K+",
            charge: 1,
            diffusivity_m2_per_s: 1.96e-9,
        },
        ElectrodiffusionSpecies {
            id: "Cl-",
            charge: -1,
            diffusivity_m2_per_s: 2.03e-9,
        },
        ElectrodiffusionSpecies {
            id: "NO3-",
            charge: -1,
            diffusivity_m2_per_s: 1.90e-9,
        },
    ];
    let endpoints = [
        (
            [100.0, 400.0, 50.0, 300.0, 250.0],
            [10.0, 20.0, 500.0, 400.0, 130.0],
        ),
        (
            [1.0, 999.0, 0.0, 500.0, 500.0],
            [500.0, 0.0, 500.0, 10.0, 990.0],
        ),
        (
            [1_000.0, 500.0, 500.0, 1_800.0, 200.0],
            [20.0, 60.0, 20.0, 25.0, 75.0],
        ),
    ];
    for (left, right) in endpoints {
        let state = NernstPlanckDomain::default()
            .zero_current_junction(&ions, &left, &right)
            .unwrap();
        let mut numerator = 0.0;
        let mut denominator = 0.0;
        for (index, ion) in ions.iter().enumerate() {
            if ion.charge > 0 {
                numerator += ion.diffusivity_m2_per_s * left[index];
                denominator += ion.diffusivity_m2_per_s * right[index];
            } else {
                numerator += ion.diffusivity_m2_per_s * right[index];
                denominator += ion.diffusivity_m2_per_s * left[index];
            }
        }
        let expected = GAS_CONSTANT * 298.15 / FARADAY * (numerator / denominator).ln();
        assert!(
            (state.potential_difference_v - expected).abs() < 1e-11,
            "{left:?} -> {right:?}: {} vs {expected}",
            state.potential_difference_v
        );
        assert!(state.ionic_current_density_a_per_m2.abs() < 1e-8);
    }
}

#[test]
fn divalent_junction_matches_the_two_to_one_closed_form() {
    // A 2:1 electrolyte has no Goldman form, but the zero-current
    // condition is a quadratic in `exp(F phi / R T)`, which is an exact
    // oracle for an asymmetric, multivalent case.
    for (cation_diffusivity, anion_diffusivity, left_cation, right_cation) in [
        (0.79e-9, 2.03e-9, 100.0, 10.0),
        (1.30e-9, 2.03e-9, 500.0, 5.0),
        (0.79e-9, 9.31e-9, 50.0, 700.0),
    ] {
        let ions = [
            ElectrodiffusionSpecies {
                id: "M2+",
                charge: 2,
                diffusivity_m2_per_s: cation_diffusivity,
            },
            ElectrodiffusionSpecies {
                id: "X-",
                charge: -1,
                diffusivity_m2_per_s: anion_diffusivity,
            },
        ];
        let (left_anion, right_anion) = (2.0 * left_cation, 2.0 * right_cation);
        let state = NernstPlanckDomain::default()
            .zero_current_junction(
                &ions,
                &[left_cation, left_anion],
                &[right_cation, right_anion],
            )
            .unwrap();
        let quadratic = -(4.0 * cation_diffusivity * right_cation + anion_diffusivity * left_anion);
        let linear = -anion_diffusivity * (left_anion - right_anion);
        let constant = 4.0 * cation_diffusivity * left_cation + anion_diffusivity * right_anion;
        let discriminant = linear * linear - 4.0 * quadratic * constant;
        let first = (-linear + discriminant.sqrt()) / (2.0 * quadratic);
        let second = (-linear - discriminant.sqrt()) / (2.0 * quadratic);
        // Exactly one root is positive; only that one is a real potential.
        let exponential = first.max(second);
        assert!(exponential > 0.0 && first.min(second) < 0.0);
        let expected = GAS_CONSTANT * 298.15 / FARADAY * exponential.ln();
        assert!(
            (state.potential_difference_v - expected).abs() < 1e-11,
            "{} vs {expected}",
            state.potential_difference_v
        );
        assert!(state.ionic_current_density_a_per_m2.abs() < 1e-8);
    }
}

#[test]
fn bernoulli_branches_meet_at_the_taylor_seam() {
    const SEAM: f64 = 1.0e-5;
    for seam in [SEAM, -SEAM] {
        // `seam` itself takes the `exp_m1` branch; one ulp inside takes
        // the Taylor branch. The grid straddles this argument, so probe it.
        let taylor_side = seam * (1.0 - f64::EPSILON);
        assert!(taylor_side.abs() < SEAM && seam.abs() >= SEAM);
        assert!(
            (bernoulli(taylor_side) - bernoulli(seam)).abs() < 1e-15,
            "seam jump at {seam}"
        );
        assert!(
            (bernoulli(taylor_side) - taylor_side / taylor_side.exp_m1()).abs() < 1e-15,
            "Taylor branch disagrees with the exponential at {taylor_side}"
        );
    }
    // The identity that makes the flux exact must hold on both branches.
    for value in [-2.0e-5, -SEAM, -9.0e-6, 0.0, 9.0e-6, SEAM, 2.0e-5] {
        assert!((bernoulli(-value) - value.exp() * bernoulli(value)).abs() < 1e-14);
    }
}

#[test]
fn migration_supplies_countercharge_at_an_electrode_surface() {
    let flux = 5.0e-4;
    let state = NernstPlanckDomain::default()
        .electroneutral_surface(EQUAL, &[100.0, 100.0], &[flux, 0.0])
        .unwrap();
    assert!(state.potential_difference_v < 0.0);
    assert!(state.right_concentrations_mol_per_m3[0] < 100.0);
    assert!(
        (state.right_concentrations_mol_per_m3[0] - state.right_concentrations_mol_per_m3[1]).abs()
            < 1e-8
    );
    assert!((state.ionic_current_density_a_per_m2 - FARADAY * flux).abs() < 1e-8);
    let replay = fluxes_at_potential(
        NernstPlanckDomain::default(),
        EQUAL,
        &[100.0, 100.0],
        &state.right_concentrations_mol_per_m3,
        state.potential_difference_v,
    );
    assert!((replay[0] - flux).abs() < 1e-10);
    assert!(replay[1].abs() < 1e-10);
}

#[test]
fn impossible_flux_and_invalid_charge_domains_refuse() {
    assert_eq!(
        NernstPlanckDomain::default().electroneutral_surface(EQUAL, &[100.0, 100.0], &[1.0, 0.0],),
        Err(ElectrodiffusionError::NotBracketed)
    );
    assert!(matches!(
        NernstPlanckDomain::default().zero_current_junction(EQUAL, &[100.0, 90.0], &[10.0, 10.0],),
        Err(ElectrodiffusionError::NonElectroneutralBoundary("left"))
    ));
    assert!(matches!(
        NernstPlanckDomain::default().zero_current_junction(EQUAL, &[100.0, 100.0], &[10.0, 9.0],),
        Err(ElectrodiffusionError::NonElectroneutralBoundary("right"))
    ));
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(&EQUAL[..1], &[100.0], &[10.0],),
        Err(ElectrodiffusionError::MissingCountercharge)
    );
    // A root outside the authored potential window is not a root here.
    assert_eq!(
        NernstPlanckDomain {
            minimum_potential_difference_v: 0.5,
            maximum_potential_difference_v: 1.0,
            ..Default::default()
        }
        .zero_current_junction(EQUAL, &[100.0, 100.0], &[10.0, 10.0]),
        Err(ElectrodiffusionError::NotBracketed)
    );
}

#[test]
fn unphysical_domains_refuse() {
    let invalid = [
        NernstPlanckDomain {
            temperature_k: 0.0,
            ..Default::default()
        },
        NernstPlanckDomain {
            layer_thickness_m: -1.0e-4,
            ..Default::default()
        },
        NernstPlanckDomain {
            minimum_potential_difference_v: 1.0,
            maximum_potential_difference_v: 1.0,
            ..Default::default()
        },
        NernstPlanckDomain {
            maximum_potential_difference_v: f64::INFINITY,
            ..Default::default()
        },
        NernstPlanckDomain {
            potential_tolerance_v: Some(0.0),
            ..Default::default()
        },
        NernstPlanckDomain {
            potential_tolerance_v: Some(f64::NAN),
            ..Default::default()
        },
        NernstPlanckDomain {
            current_tolerance_a_per_m2: 0.0,
            ..Default::default()
        },
        NernstPlanckDomain {
            charge_tolerance_mol_per_m3: f64::NAN,
            ..Default::default()
        },
        NernstPlanckDomain {
            maximum_iterations: 0,
            ..Default::default()
        },
    ];
    for domain in invalid {
        assert_eq!(
            domain.zero_current_junction(EQUAL, &[100.0, 100.0], &[10.0, 10.0]),
            Err(ElectrodiffusionError::InvalidDomain),
            "{domain:?}"
        );
    }
    // An empty species list and mismatched concentration vectors are the
    // same class of authoring mistake.
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(&[], &[], &[]),
        Err(ElectrodiffusionError::InvalidDomain)
    );
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(EQUAL, &[100.0], &[10.0, 10.0]),
        Err(ElectrodiffusionError::InvalidDomain)
    );
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(EQUAL, &[100.0, 100.0], &[10.0]),
        Err(ElectrodiffusionError::InvalidDomain)
    );
}

#[test]
fn unnamed_duplicated_or_immobile_species_refuse() {
    let blank = [
        ElectrodiffusionSpecies {
            id: "  ",
            ..EQUAL[0]
        },
        EQUAL[1],
    ];
    assert_eq!(
        NernstPlanckDomain::default()
            .zero_current_junction(&blank, &[100.0, 100.0], &[10.0, 10.0],),
        Err(ElectrodiffusionError::InvalidSpecies("  ".into()))
    );
    let duplicated = [EQUAL[0], EQUAL[0], EQUAL[1]];
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(
            &duplicated,
            &[100.0, 100.0, 200.0],
            &[10.0, 10.0, 20.0],
        ),
        Err(ElectrodiffusionError::InvalidSpecies("C+".into()))
    );
    for diffusivity in [0.0, -1.0e-9, f64::NAN] {
        let immobile = [
            ElectrodiffusionSpecies {
                diffusivity_m2_per_s: diffusivity,
                ..EQUAL[0]
            },
            EQUAL[1],
        ];
        assert_eq!(
            NernstPlanckDomain::default().zero_current_junction(
                &immobile,
                &[100.0, 100.0],
                &[10.0, 10.0],
            ),
            Err(ElectrodiffusionError::InvalidSpecies("C+".into()))
        );
    }
}

#[test]
fn negative_or_unfinite_concentrations_and_fluxes_refuse() {
    assert_eq!(
        NernstPlanckDomain::default()
            .zero_current_junction(EQUAL, &[-100.0, 100.0], &[10.0, 10.0],),
        Err(ElectrodiffusionError::InvalidInput("C+".into()))
    );
    assert_eq!(
        NernstPlanckDomain::default().zero_current_junction(
            EQUAL,
            &[100.0, 100.0],
            &[10.0, f64::NAN],
        ),
        Err(ElectrodiffusionError::InvalidInput("A-".into()))
    );
    assert_eq!(
        NernstPlanckDomain::default().electroneutral_surface(EQUAL, &[100.0, 100.0], &[5.0e-4],),
        Err(ElectrodiffusionError::InvalidInput(
            "wrong number of fluxes".into()
        ))
    );
    assert_eq!(
        NernstPlanckDomain::default().electroneutral_surface(
            EQUAL,
            &[100.0, 100.0],
            &[f64::INFINITY, 0.0],
        ),
        Err(ElectrodiffusionError::InvalidInput("C+".into()))
    );
}

#[test]
fn a_bracket_the_solver_cannot_close_refuses_with_did_not_converge() {
    let ions = [
        ElectrodiffusionSpecies {
            diffusivity_m2_per_s: 3.0e-9,
            ..EQUAL[0]
        },
        ElectrodiffusionSpecies {
            diffusivity_m2_per_s: 0.7e-9,
            ..EQUAL[1]
        },
    ];
    // An authored floor coarser than the case needs: the caller has said
    // it would rather be refused than iterate, and it is.
    assert_eq!(
        NernstPlanckDomain {
            potential_tolerance_v: Some(1.0e-3),
            ..Default::default()
        }
        .zero_current_junction(&ions, &[1_000.0, 1_000.0], &[500.0, 500.0]),
        Err(ElectrodiffusionError::DidNotConverge)
    );
    // An iteration budget too small to halve the scan interval down to the
    // root refuses rather than returning the last midpoint.
    assert_eq!(
        NernstPlanckDomain {
            maximum_iterations: 4,
            ..Default::default()
        }
        .zero_current_junction(&ions, &[1_000.0, 1_000.0], &[500.0, 500.0]),
        Err(ElectrodiffusionError::DidNotConverge)
    );
    // The same refusal reaches the electroneutral-surface solver, whose
    // residual is a charge concentration rather than a current.
    assert_eq!(
        NernstPlanckDomain {
            maximum_iterations: 2,
            ..Default::default()
        }
        .electroneutral_surface(EQUAL, &[100.0, 100.0], &[5.0e-4, 0.0]),
        Err(ElectrodiffusionError::DidNotConverge)
    );
    // The default domain has no constant floor, so the same cases close.
    assert!(NernstPlanckDomain::default()
        .zero_current_junction(&ions, &[1_000.0, 1_000.0], &[500.0, 500.0])
        .is_ok());
}

#[test]
fn weak_acid_surface_couples_mass_action_migration_and_component_fluxes() {
    const ACID_AND_PROTON: &[LocalEquilibriumComponent<'_>] = &[
        LocalEquilibriumComponent {
            id: "acid",
            amount: 1.0,
        },
        LocalEquilibriumComponent {
            id: "proton",
            amount: 1.0,
        },
    ];
    const PROTON: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "proton",
        amount: 1.0,
    }];
    const ACID: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "acid",
        amount: 1.0,
    }];
    const LOCAL_SPECIES: &[LocalEquilibriumSpecies<'_>] = &[
        LocalEquilibriumSpecies {
            id: "HA",
            charge: 0,
            activity_coefficient: 1.0,
            components: ACID_AND_PROTON,
        },
        LocalEquilibriumSpecies {
            id: "H+",
            charge: 1,
            activity_coefficient: 1.0,
            components: PROTON,
        },
        LocalEquilibriumSpecies {
            id: "A-",
            charge: -1,
            activity_coefficient: 1.0,
            components: ACID,
        },
    ];
    const TERMS: &[LocalEquilibriumTerm<'_>] = &[
        LocalEquilibriumTerm {
            species: "HA",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "H+",
            coefficient: 1.0,
        },
        LocalEquilibriumTerm {
            species: "A-",
            coefficient: 1.0,
        },
    ];
    const REACTIONS: &[LocalEquilibriumReaction<'_>] = &[LocalEquilibriumReaction {
        id: "acid",
        terms: TERMS,
        log10_equilibrium_constant: -4.76,
    }];
    let network = LocalEquilibriumNetwork {
        species: LOCAL_SPECIES,
        reactions: REACTIONS,
    };
    let bulk = network
        .equilibrate(&[100.0, 1.0e-6, 1.0e-6])
        .unwrap()
        .concentrations_mol_per_m3;
    let transport_species = [
        ElectrodiffusionSpecies {
            id: "HA",
            charge: 0,
            diffusivity_m2_per_s: 0.8e-9,
        },
        ElectrodiffusionSpecies {
            id: "H+",
            charge: 1,
            diffusivity_m2_per_s: 9.3e-9,
        },
        ElectrodiffusionSpecies {
            id: "A-",
            charge: -1,
            diffusivity_m2_per_s: 1.1e-9,
        },
    ];
    let state = NernstPlanckDomain::default()
        .reactive_electroneutral_surface(
            &transport_species,
            &network,
            &bulk,
            &[0.0, 1.0e-4, 0.0],
            ReactiveNernstPlanckOptions::default(),
        )
        .unwrap();
    let surface = &state.transport.right_concentrations_mol_per_m3;
    let quotient = (surface[1] / 1_000.0) * (surface[2] / 1_000.0) / (surface[0] / 1_000.0);
    assert!((quotient.log10() + 4.76).abs() < 1e-8);
    assert!(state.homogeneous_reaction_flux_extents_mol_per_m2_s[0] > 0.0);
    let flux = &state.transport.fluxes_mol_per_m2_s;
    assert!((flux[0] + flux[2]).abs() < 1e-10);
    assert!((flux[0] + flux[1] - 1.0e-4).abs() < 1e-10);
    assert!(state.transport.charge_residual_mol_per_m3.abs() < 1e-8);
}

#[test]
fn two_reaction_polyprotic_network_solves_without_a_special_case() {
    const ACID_TWO_H: &[LocalEquilibriumComponent<'_>] = &[
        LocalEquilibriumComponent {
            id: "acid",
            amount: 1.0,
        },
        LocalEquilibriumComponent {
            id: "proton",
            amount: 2.0,
        },
    ];
    const ACID_ONE_H: &[LocalEquilibriumComponent<'_>] = &[
        LocalEquilibriumComponent {
            id: "acid",
            amount: 1.0,
        },
        LocalEquilibriumComponent {
            id: "proton",
            amount: 1.0,
        },
    ];
    const PROTON: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "proton",
        amount: 1.0,
    }];
    const ACID: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "acid",
        amount: 1.0,
    }];
    let local_species = [
        LocalEquilibriumSpecies {
            id: "H2A",
            charge: 0,
            activity_coefficient: 1.0,
            components: ACID_TWO_H,
        },
        LocalEquilibriumSpecies {
            id: "H+",
            charge: 1,
            activity_coefficient: 1.0,
            components: PROTON,
        },
        LocalEquilibriumSpecies {
            id: "HA-",
            charge: -1,
            activity_coefficient: 1.0,
            components: ACID_ONE_H,
        },
        LocalEquilibriumSpecies {
            id: "A2-",
            charge: -2,
            activity_coefficient: 1.0,
            components: ACID,
        },
    ];
    let first_terms = [
        LocalEquilibriumTerm {
            species: "H2A",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "H+",
            coefficient: 1.0,
        },
        LocalEquilibriumTerm {
            species: "HA-",
            coefficient: 1.0,
        },
    ];
    let second_terms = [
        LocalEquilibriumTerm {
            species: "HA-",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "H+",
            coefficient: 1.0,
        },
        LocalEquilibriumTerm {
            species: "A2-",
            coefficient: 1.0,
        },
    ];
    let reactions = [
        LocalEquilibriumReaction {
            id: "first",
            terms: &first_terms,
            log10_equilibrium_constant: -3.0,
        },
        LocalEquilibriumReaction {
            id: "second",
            terms: &second_terms,
            log10_equilibrium_constant: -6.0,
        },
    ];
    let network = LocalEquilibriumNetwork {
        species: &local_species,
        reactions: &reactions,
    };
    let bulk = network
        .equilibrate(&[50.0, 1.0e-6, 1.0e-6, 0.0])
        .unwrap()
        .concentrations_mol_per_m3;
    let transport_species = [
        ElectrodiffusionSpecies {
            id: "H2A",
            charge: 0,
            diffusivity_m2_per_s: 0.7e-9,
        },
        ElectrodiffusionSpecies {
            id: "H+",
            charge: 1,
            diffusivity_m2_per_s: 9.3e-9,
        },
        ElectrodiffusionSpecies {
            id: "HA-",
            charge: -1,
            diffusivity_m2_per_s: 1.2e-9,
        },
        ElectrodiffusionSpecies {
            id: "A2-",
            charge: -2,
            diffusivity_m2_per_s: 0.9e-9,
        },
    ];
    let state = NernstPlanckDomain::default()
        .reactive_electroneutral_surface(
            &transport_species,
            &network,
            &bulk,
            &[0.0, 5.0e-5, 0.0, 0.0],
            ReactiveNernstPlanckOptions::default(),
        )
        .unwrap();
    assert_eq!(
        state.homogeneous_reaction_flux_extents_mol_per_m2_s.len(),
        2
    );
    assert!(state.maximum_mass_action_residual < 1e-8);
    assert!(state.transport.charge_residual_mol_per_m3.abs() < 1e-8);
    let flux = &state.transport.fluxes_mol_per_m2_s;
    assert!((flux[0] + flux[2] + flux[3]).abs() < 1e-10);
    assert!((2.0 * flux[0] + flux[1] + flux[2] - 5.0e-5).abs() < 1e-10);
}

/// The acid network used by the electrode-surface envelope below and by
/// `weak_acid_surface_couples_mass_action_migration_and_component_fluxes`.
fn monoprotic_network() -> (
    &'static [LocalEquilibriumSpecies<'static>],
    &'static [LocalEquilibriumReaction<'static>],
) {
    const ACID_AND_PROTON: &[LocalEquilibriumComponent<'_>] = &[
        LocalEquilibriumComponent {
            id: "acid",
            amount: 1.0,
        },
        LocalEquilibriumComponent {
            id: "proton",
            amount: 1.0,
        },
    ];
    const PROTON: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "proton",
        amount: 1.0,
    }];
    const ACID: &[LocalEquilibriumComponent<'_>] = &[LocalEquilibriumComponent {
        id: "acid",
        amount: 1.0,
    }];
    const SPECIES: &[LocalEquilibriumSpecies<'_>] = &[
        LocalEquilibriumSpecies {
            id: "HA",
            charge: 0,
            activity_coefficient: 1.0,
            components: ACID_AND_PROTON,
        },
        LocalEquilibriumSpecies {
            id: "H+",
            charge: 1,
            activity_coefficient: 1.0,
            components: PROTON,
        },
        LocalEquilibriumSpecies {
            id: "A-",
            charge: -1,
            activity_coefficient: 1.0,
            components: ACID,
        },
    ];
    const TERMS: &[LocalEquilibriumTerm<'_>] = &[
        LocalEquilibriumTerm {
            species: "HA",
            coefficient: -1.0,
        },
        LocalEquilibriumTerm {
            species: "H+",
            coefficient: 1.0,
        },
        LocalEquilibriumTerm {
            species: "A-",
            coefficient: 1.0,
        },
    ];
    const REACTIONS: &[LocalEquilibriumReaction<'_>] = &[LocalEquilibriumReaction {
        id: "acid",
        terms: TERMS,
        log10_equilibrium_constant: -4.76,
    }];
    (SPECIES, REACTIONS)
}

/// Every authored homogeneous reaction is charge-balanced, so the reaction
/// extents the coupled solve finds move no net charge. The ionic current
/// the layer carries must therefore equal the Faradaic current handed in,
/// exactly and for every case -- not to a tolerance chosen here.
#[test]
fn the_coupled_surface_carries_the_faradaic_charge_it_was_handed() {
    let (species, reactions) = monoprotic_network();
    let network = LocalEquilibriumNetwork { species, reactions };
    let bulk = network
        .equilibrate(&[100.0, 1.0e-6, 1.0e-6])
        .unwrap()
        .concentrations_mol_per_m3;
    let transport_species = [
        ElectrodiffusionSpecies {
            id: "HA",
            charge: 0,
            diffusivity_m2_per_s: 0.8e-9,
        },
        ElectrodiffusionSpecies {
            id: "H+",
            charge: 1,
            diffusivity_m2_per_s: 9.3e-9,
        },
        ElectrodiffusionSpecies {
            id: "A-",
            charge: -1,
            diffusivity_m2_per_s: 1.1e-9,
        },
    ];
    for faradaic in [
        [0.0, 1.0e-4, 0.0],
        [0.0, -1.0e-4, 0.0],
        [0.0, 1.0e-5, -1.0e-5],
        [1.0e-5, 1.0e-5, 0.0],
    ] {
        let state = NernstPlanckDomain::default()
            .reactive_electroneutral_surface(
                &transport_species,
                &network,
                &bulk,
                &faradaic,
                ReactiveNernstPlanckOptions::default(),
            )
            .unwrap_or_else(|error| panic!("{faradaic:?}: {error}"));
        let handed = ionic_current_density(&transport_species, &faradaic);
        assert!(
            (state.transport.ionic_current_density_a_per_m2 - handed).abs()
                <= 1e-12 * handed.abs().max(1.0),
            "{faradaic:?}: {} vs {handed} A/m2",
            state.transport.ionic_current_density_a_per_m2
        );
        assert!(
            state.transport.charge_residual_mol_per_m3.abs()
                <= NernstPlanckDomain::default().charge_tolerance_mol_per_m3
        );
    }
}

/// The published working envelope was measured on `zero_current_junction`,
/// whose residual is a current and whose slope grows with `(D / L) * c`.
/// The electrode surface an electrochemical caller actually uses has a
/// different residual -- a charge concentration -- so its range is its own
/// question. It is pinned here over the bench cases a diffusion-layer
/// caller hands it: 10 mM to 12 M, and layers from 10 nm to 100 um.
#[test]
fn the_electrode_surface_range_covers_bench_electrolytes_and_thin_layers() {
    let species = [
        ElectrodiffusionSpecies {
            id: "H+",
            charge: 1,
            diffusivity_m2_per_s: 9.31e-9,
        },
        ElectrodiffusionSpecies {
            id: "Cl-",
            charge: -1,
            diffusivity_m2_per_s: 2.03e-9,
        },
    ];
    for concentration in [10.0, 100.0, 1_000.0, 2_000.0, 12_000.0] {
        for layer_thickness_m in [1.0e-8, 1.0e-7, 1.0e-6, 1.0e-5, 1.0e-4] {
            let domain = NernstPlanckDomain {
                layer_thickness_m,
                ..Default::default()
            };
            // A tenth of the proton's own diffusion-limited flux, so the
            // surface is depleted but never driven negative.
            let flux = 0.1 * species[0].diffusivity_m2_per_s / layer_thickness_m * concentration;
            let state = domain
                .electroneutral_surface(&species, &[concentration, concentration], &[flux, 0.0])
                .unwrap_or_else(|error| {
                    panic!("{concentration} mol/m3 across {layer_thickness_m} m: {error}")
                });
            assert!(
                state.charge_residual_mol_per_m3.abs() <= domain.charge_tolerance_mol_per_m3,
                "{concentration} mol/m3 across {layer_thickness_m} m"
            );
            // Migration, not diffusion alone, supplies the countercharge:
            // the immobile-by-comparison anion is dragged toward the
            // surface even though nothing consumes it.
            assert!(
                state.right_concentrations_mol_per_m3[1] < concentration,
                "{concentration} mol/m3 across {layer_thickness_m} m"
            );
        }
    }
}
