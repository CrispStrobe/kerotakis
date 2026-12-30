use super::*;

use crate::units::Kelvin;
use crate::VesselId;

const ROOM: f64 = 298.15;

fn dish(solutes: &[(&str, f64)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "dish");
    v.temperature = Kelvin(ROOM);
    for (key, n) in solutes {
        v.deposit(SpeciesId::new(key), Moles(*n), Phase::Aqueous);
    }
    v
}

fn held(v: &Vessel, key: &str, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn gone(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
            _ => 0.0,
        })
        .sum()
}

#[test]
fn vapour_pressures_pass_through_the_rows_and_boiling_points_they_rest_on() {
    // Formic acid, 100 °F row of the same manual, not one of the two used.
    let p = pure_vapour_pressure_kpa("formic_acid", 310.93).unwrap();
    assert!((p / (1.441 * 6.894_757) - 1.0).abs() < 0.05, "{p}");
    for key in ["water", "ethanol", "butan_1_ol"] {
        let boiling = species::lookup_key(key)
            .and_then(|d| d.transitions)
            .and_then(|t| t.boiling_k)
            .unwrap();
        let p = pure_vapour_pressure_kpa(key, boiling).unwrap();
        assert!((p - ATMOSPHERE_KPA).abs() < 1e-9, "{key}: {p}");
    }
}

/// Pure liquids at the ends of series over mixtures, by other hands than
/// the curves: International Critical Tables, vol. III, pp. 290-291, mm of
/// mercury, and ethanol as D. B. Smith found it (thesis, University of
/// Aston 1975).
#[test]
fn the_curves_meet_what_others_measured() {
    for (key, celsius, mm) in [
        ("methanol", 39.9, 260.7),
        ("methanol", 59.4, 609.3),
        ("ethanol", 25.07, 59.3),
        ("ethanol", 54.80, 278.0),
        ("ethanol", 75.0, 667.0),
        ("propan_1_ol", 30.3, 28.5),
        ("propan_1_ol", 49.9, 90.0),
        ("propan_1_ol", 65.9, 198.8),
        ("propan_1_ol", 79.8, 374.6),
        ("propanone", 25.0, 229.0),
        ("propanone", 45.0, 505.0),
        ("propanone", 60.0, 860.0),
    ] {
        let p = pure_vapour_pressure_kpa(key, celsius + 273.15).unwrap() / MM_HG_KPA;
        assert!(
            (p / mm - 1.0).abs() < 0.04,
            "{key} at {celsius} C: {p}, {mm}"
        );
    }
}

/// The curves from the tables of 1928 against data sheets of 1999 (USCG
/// CHRIS, section 9.25), °F and psi. None of these rows is in the model.
#[test]
fn the_curves_meet_the_data_sheets() {
    for (key, fahrenheit, psi) in [
        ("benzene", 80.0, 1.989),
        ("benzene", 160.0, 11.060),
        ("heptane", 80.0, 0.960),
        ("heptane", 160.0, 6.104),
        ("propyl_acetate", 80.0, 0.697),
        ("propyl_acetate", 160.0, 5.183),
        ("propanoic_acid", 80.0, 0.092),
        ("propanoic_acid", 160.0, 1.004),
        ("toluene", 80.0, 0.600),
        ("toluene", 160.0, 4.109),
        ("pentane", 80.0, 10.540),
        ("chloroform", 80.0, 4.124),
        ("cyclohexane", 80.0, 1.978),
        ("Br2", 80.0, 4.436),
        ("ethyl_formate", 80.0, 5.029),
        ("octane", 80.0, 0.305),
    ] {
        let kelvin = (fahrenheit - 32.0) / 1.8 + 273.15;
        let p = pure_vapour_pressure_kpa(key, kelvin).unwrap() / 6.894_757;
        assert!((p / psi - 1.0).abs() < 0.04, "{key}: {p}, {psi} psi");
    }
    // Water, whose heat of vaporisation falls like that of the others.
    let water = pure_vapour_pressure_kpa("water", 298.15).unwrap();
    assert!((water / 3.169 - 1.0).abs() < 0.01, "{water} kPa");
}

/// The rule for liquids without a measured pressure, tried on those that
/// have a curve and no hydroxyl group.
#[test]
fn the_rule_for_the_others_comes_near_the_curves() {
    let (mut off, mut tried) = (0.0, 0.0);
    for curve in curves() {
        let associates = ["methanol", "ethanol", "CH3COOH", "ethylene_glycol"]
            .contains(&curve.key.as_str())
            || curve.key.ends_with("_ol")
            || curve.key.ends_with("_acid");
        let (inverse, boiling) = (1.0 / 293.15, 1.0 / curve.boils_k);
        if associates || curve.points[0].0 < inverse || boiling > inverse {
            continue;
        }
        let rule = ln_atmospheres(entropy_at_the_boil(curve.boils_k), curve.boils_k, 293.15);
        let measured = measured_vapour_pressure_kpa(&curve.key, 293.15).unwrap();
        let error = (rule.exp() * ATMOSPHERE_KPA / measured - 1.0).abs();
        assert!(error < 0.18, "{}: {error}", curve.key);
        off += error;
        tried += 1.0;
    }
    assert!(tried > 15.0 && off / tried < 0.08, "{off} over {tried}");
}

/// Past its measured range a curve goes on without a step.
#[test]
fn a_curve_has_no_step_at_its_ends() {
    for curve in curves() {
        for (inverse, _) in &curve.points {
            let p = |k: f64| pure_vapour_pressure_kpa(&curve.key, k).unwrap();
            let (below, above) = (p(1.0 / inverse - 0.01), p(1.0 / inverse + 0.01));
            assert!(above > below && above / below < 1.003, "{}", curve.key);
        }
    }
}

#[test]
fn volatility_decides_who_leaves_a_drying_dish() {
    for key in [
        "formic_acid",
        "CH3COOH",
        "HCl",
        "HNO3",
        "NH3",
        "ethanol",
        "HBr",
    ] {
        assert_eq!(leaves_with_the_water(key, ROOM), Some(true), "{key}");
    }
    for key in [
        "glycerol",
        "ethylene_glycol",
        "lactic_acid",
        "H3PO4",
        "H2SO4",
        "citric_acid",
    ] {
        assert_eq!(leaves_with_the_water(key, ROOM), Some(false), "{key}");
    }
    assert_eq!(leaves_with_the_water("litmus", ROOM), None);
}

#[test]
fn an_acid_re_formed_from_its_ions_leaves_or_stays_by_the_same_rule() {
    let mut v = dish(&[("CH3COO-", 2e-3), ("H+", 2e-3)]);
    let out = crystallise_to_dryness(&mut v);
    assert!((gone(&out.events, "CH3COOH") - 2e-3).abs() < 1e-12);
    assert!(v.contents.iter().all(|p| p.moles.0 < 1e-12));

    let mut v = dish(&[("lactate", 2e-3), ("H+", 2e-3)]);
    let out = crystallise_to_dryness(&mut v);
    assert_eq!(gone(&out.events, "lactic_acid"), 0.0);
    assert!((held(&v, "lactic_acid", Phase::Liquid) - 2e-3).abs() < 1e-12);
}

#[test]
fn what_leaves_and_what_stays_add_up_to_what_was_dissolved() {
    let mut v = dish(&[("formic_acid", 3e-3), ("glycerol", 1e-3), ("sucrose", 2e-3)]);
    let out = crystallise_to_dryness(&mut v);
    assert!((gone(&out.events, "formic_acid") - 3e-3).abs() < 1e-15);
    assert!((held(&v, "glycerol", Phase::Liquid) - 1e-3).abs() < 1e-15);
    assert!((held(&v, "sucrose", Phase::Solid) - 2e-3).abs() < 1e-15);
    assert!(out.stranded.is_empty(), "{:?}", out.stranded);
}

#[test]
fn a_base_dries_to_its_hydroxide_or_to_the_salt_it_can_still_make() {
    let base = species::BASE_EQUIVALENTS;
    // Lye with table salt in it.
    let mut v = dish(&[("Na+", 5e-3), (base, 3e-3), ("Cl-", 2e-3)]);
    let out = crystallise_to_dryness(&mut v);
    assert!((held(&v, "NaOH", Phase::Solid) - 3e-3).abs() < 1e-12);
    assert!((held(&v, "NaCl", Phase::Solid) - 2e-3).abs() < 1e-12);
    assert!(out.stranded.is_empty(), "{:?}", out.stranded);

    // Washing soda: bicarbonate and base are the carbonate.
    let mut v = dish(&[
        ("Na+", 2e-3),
        ("CO3-2", 9e-4),
        ("HCO3-", 1e-4),
        (base, 1e-4),
    ]);
    let out = crystallise_to_dryness(&mut v);
    assert!((held(&v, "Na2CO3", Phase::Solid) - 1e-3).abs() < 1e-12);
    assert!((gone(&out.events, SOLVENT) - 1e-4).abs() < 1e-12);
    assert!(out.stranded.is_empty(), "{:?}", out.stranded);

    // Beside an aluminate the base is not free hydroxide.
    let mut v = dish(&[("Na+", 2e-3), ("Al+3", 1e-3), (base, 5e-3)]);
    crystallise_to_dryness(&mut v);
    assert_eq!(held(&v, "NaOH", Phase::Solid), 0.0);
}

#[test]
fn borax_dries_to_one_salt_again() {
    let mut v = dish(&[("Na+", 2e-3), ("H3BO3", 2e-3), ("H2BO3-", 2e-3)]);
    let out = crystallise_to_dryness(&mut v);
    assert!((held(&v, "Na2B4O7", Phase::Solid) - 1e-3).abs() < 1e-12);
    assert!((gone(&out.events, SOLVENT) - 5e-3).abs() < 1e-12);
    assert!(v.contents.iter().all(|p| p.phase != Phase::Aqueous));
}
