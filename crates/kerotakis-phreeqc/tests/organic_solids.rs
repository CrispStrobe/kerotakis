//! Organic solids in water: molecules dissolve as far as measured, aromatic
//! acids as far as their own ionisation and the rest of the glass let them.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// 100 g of water kept at a temperature, with these moles added in turn.
fn kept_at(celsius: f64, added: &[(&str, f64)]) -> Bench {
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut bench = Bench::new();
    let kelvin = Kelvin(celsius + 273.15);
    for (key, moles) in std::iter::once(&("water", 100.0 / 18.015)).chain(added) {
        let step = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new(key),
            moles: Moles(*moles),
            at: None,
        };
        bench
            .step_with(step, &mut solvers, &PermissiveScreen)
            .expect("step");
        bench.vessels[0].temperature = kelvin;
        bench.vessels[0].thermal_mode = ThermalMode::Thermostatted(kelvin);
    }
    bench
}

fn moles(bench: &Bench, key: &str, phase: Phase) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn ph(bench: &Bench) -> f64 {
    bench.vessels[0].solution.as_ref().expect("solution").ph
}

fn molar_mass(key: &str) -> f64 {
    species::lookup_key(key).unwrap().molar_mass
}

#[test]
fn aromatic_acids_stop_at_their_measured_solubility() {
    for (acid, up_to) in [
        ("benzoic_acid", 90.0),
        ("salicylic_acid", 80.0),
        ("phthalic_acid", 85.0),
    ] {
        for celsius in [25.0, 50.0, 80.0] {
            assert!(celsius <= up_to);
            let holds = solubility::molecule_g_per_100_g(acid, celsius + 273.15).unwrap();
            let bench = kept_at(celsius, &[(acid, 3.0 * holds / molar_mass(acid))]);
            let grams = moles(&bench, acid, Phase::Aqueous) * molar_mass(acid);
            // The three-term curve lies this close to the readings.
            assert!(
                (grams / holds - 1.0).abs() < 0.09,
                "{acid} {celsius}: {grams} against {holds}"
            );
            assert!(moles(&bench, acid, Phase::Solid) > 0.0);
        }
    }
}

/// Nothing here was fitted to these: benzoic acid in sodium acetate at 25 C,
/// Noyes and Chapin (1898) and Philip (1905) in Seidell (1919), p. 134.
#[test]
fn a_weaker_acids_salt_dissolves_more_benzoic_acid() {
    for (acetate, measured) in [(1.0, 4.65), (2.0, 5.70), (3.0, 6.70), (4.0, 7.60)] {
        let salt = acetate / 10.0 / molar_mass("NaOAc");
        let bench = kept_at(25.0, &[("NaOAc", salt), ("benzoic_acid", 0.02)]);
        let litres = 10.0;
        let grams = moles(&bench, "benzoic_acid", Phase::Aqueous) * 122.12 * litres;
        assert!(
            (grams / measured - 1.0).abs() < 0.03,
            "{acetate} g/L: {grams} against {measured}"
        );
    }
}

#[test]
fn a_strong_acid_drives_the_acid_out_of_its_salt() {
    let salt = kept_at(25.0, &[("sodium_benzoate", 0.03)]);
    assert_eq!(moles(&salt, "sodium_benzoate", Phase::Solid), 0.0);
    // 0.3 M of the salt of an acid of pKa 4.2.
    assert!((ph(&salt) - 8.6).abs() < 0.2, "{}", ph(&salt));

    let acidified = kept_at(25.0, &[("sodium_benzoate", 0.03), ("HCl", 0.035)]);
    let crystals = moles(&acidified, "benzoic_acid", Phase::Solid);
    assert!((0.0265..0.028).contains(&crystals), "{crystals}");

    let back = kept_at(
        25.0,
        &[("sodium_benzoate", 0.03), ("HCl", 0.035), ("NaOH", 0.036)],
    );
    assert_eq!(moles(&back, "benzoic_acid", Phase::Solid), 0.0);
}

/// The primary standard: 0.05 mol/kg reads 4.005 at 25 C (NBS), and one more
/// proton is there to be titrated.
#[test]
fn hydrogen_phthalate_is_the_ph_4_buffer() {
    let buffer = kept_at(25.0, &[("KHP", 0.005)]);
    assert!((ph(&buffer) - 4.005).abs() < 0.03, "{}", ph(&buffer));
    let end = kept_at(25.0, &[("KHP", 0.005), ("NaOH", 0.005)]);
    assert!((8.2..10.0).contains(&ph(&end)), "{}", ph(&end));
    let acid = kept_at(25.0, &[("KHP", 0.02), ("HCl", 0.025)]);
    assert!(moles(&acid, "phthalic_acid", Phase::Solid) > 0.015);
}

/// pKa 2.35 and 9.78, and pH 6 between them.
#[test]
fn glycine_buffers_on_both_sides() {
    assert!((ph(&kept_at(25.0, &[("glycine", 0.01)])) - 6.07).abs() < 0.1);
    let acid = kept_at(25.0, &[("glycine", 0.02), ("HCl", 0.01)]);
    assert!((2.3..2.7).contains(&ph(&acid)), "{}", ph(&acid));
    let base = kept_at(25.0, &[("glycine", 0.02), ("NaOH", 0.01)]);
    assert!((ph(&base) - 9.7).abs() < 0.15, "{}", ph(&base));
}

/// Vitamin C and the wine acid stop at the curve, whatever they ionise.
#[test]
fn acids_that_dissolve_whole_leave_the_rest_on_the_bottom() {
    for (acid, grams, holds) in [
        ("ascorbic_acid", 60.0, 33.5),
        ("tartaric_acid", 250.0, 147.4),
    ] {
        let bench = kept_at(25.0, &[(acid, grams / molar_mass(acid))]);
        let solution = moles(&bench, acid, Phase::Aqueous) * molar_mass(acid);
        assert!((solution / holds - 1.0).abs() < 0.02, "{acid}: {solution}");
        let left = moles(&bench, acid, Phase::Solid) * molar_mass(acid);
        assert!(
            (solution + left - grams).abs() < 1e-6,
            "{acid}: {left} left"
        );
    }
}

/// Tenth-molar vitamin C reads pH 2.6 by its first constant, and pH 4.1 half
/// neutralised.
#[test]
fn vitamin_c_is_an_acid() {
    let acid = kept_at(25.0, &[("ascorbic_acid", 0.01)]);
    assert!((ph(&acid) - 2.6).abs() < 0.05, "{}", ph(&acid));
    let half = kept_at(25.0, &[("ascorbic_acid", 0.01), ("NaOH", 0.005)]);
    assert!((ph(&half) - 4.1).abs() < 0.1, "{}", ph(&half));
}

/// A tablet leaves most of itself on the bottom; baking soda takes it up.
#[test]
fn aspirin_dissolves_in_baking_soda() {
    let tablet = kept_at(25.0, &[("aspirin", 0.005)]);
    let dissolved = moles(&tablet, "aspirin", Phase::Aqueous);
    assert!((dissolved - 0.00221).abs() < 0.00005, "{dissolved}");
    let soda = kept_at(25.0, &[("aspirin", 0.005), ("NaHCO3", 0.01)]);
    assert!(moles(&soda, "aspirin", Phase::Solid) < 1e-9);
    assert!((6.0..7.0).contains(&ph(&soda)), "{}", ph(&soda));
}

/// Every molecule on the shelf whose solubility is known goes into solution
/// that far and no further.
#[test]
fn molecules_of_the_bulk_shelf_dissolve_as_far_as_measured() {
    let mut seen = 0;
    for data in precision::bulk_registry() {
        if data.standard_phase != Phase::Solid || !solubility::is_molecule(data.key) {
            continue;
        }
        seen += 1;
        let holds = data.aqueous_solubility_at(298.15).unwrap();
        let bench = kept_at(25.0, &[(data.key, 1.5 * holds / data.molar_mass)]);
        let grams = moles(&bench, data.key, Phase::Aqueous) * data.molar_mass;
        assert!(
            (grams / holds - 1.0).abs() < 0.01,
            "{}: {grams} against {holds}",
            data.key
        );
        assert!(moles(&bench, data.key, Phase::Solid) > 0.0, "{}", data.key);
    }
    // Phenol, naphthol, vanillin and paracetamol: `phenols_and_aniline.rs`.
    assert!(seen >= 5, "{seen}");
}

/// The water warms or cools by what dissolving takes, and no salt takes or
/// gives more than these: a formation heat of the wrong hydrate once made a
/// spoonful of potassium ferrocyanide heat its water by 23 degrees.
#[test]
fn no_salt_has_an_impossible_heat_of_solution() {
    use kerotakis_phreeqc::{derived, enthalpy};
    let mut seen = 0;
    for data in species::REGISTRY.iter().chain(precision::bulk_registry()) {
        if data.standard_phase != Phase::Solid
            || !matches!(
                derived::role(data.key),
                Some(derived::DerivedRole::Dissolves(_))
            )
        {
            continue;
        }
        let Some(heat) = enthalpy::dissolution_enthalpy_kj(data.key) else {
            continue;
        };
        seen += 1;
        assert!(
            (-360.0..125.0).contains(&heat),
            "{}: {heat} kJ/mol",
            data.key
        );
    }
    assert!(seen > 100, "{seen}");
}
