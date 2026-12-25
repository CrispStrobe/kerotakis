//! Brines of several salts in the cold, and the crystals that only the cold
//! knows: `kerotakis_core::cold_brine` on the bench.

#![cfg(feature = "engine")]

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// A fresh bench after these lines, and what it said to the last of them.
fn after(lines: &[&str]) -> (Vessel, Vec<Event>) {
    let mut solvers = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut bench = Bench::new();
    let mut said = Vec::new();
    for line in lines {
        let op = parse_op(line).unwrap().expect(line);
        said = bench
            .step_with(op, &mut solvers, &PermissiveScreen)
            .unwrap_or_else(|e| panic!("{line}: {e:?}"));
        let failed = said.iter().any(|e| matches!(e, Event::SolverFailed { .. }));
        assert!(!failed, "{line}: {said:?}");
    }
    (bench.vessels[0].clone(), said)
}

fn moles(v: &Vessel, key: &str, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn grams(v: &Vessel) -> f64 {
    v.contents
        .iter()
        .map(|p| p.moles.0 * species::lookup(&p.species).expect("known").molar_mass)
        .sum()
}

fn celsius(v: &Vessel) -> f64 {
    v.temperature.0 - 273.15
}

/// -22.9 C: measured (Linke; the model says -23.1).
#[test]
fn two_salts_freeze_lower_than_either() {
    for (salt, sylvite, kj) in [("20g", "10g", 30), ("20g", "10g", 38), ("12g", "18g", 38)] {
        let (cold, _) = after(&[
            "add v1 water 100g",
            &format!("add v1 NaCl {salt}"),
            &format!("add v1 KCl {sylvite}"),
            &format!("cool v1 {kj}kJ"),
        ]);
        assert!((celsius(&cold) + 22.9).abs() < 0.4, "{}", celsius(&cold));
        for (key, phase) in [
            ("water", Phase::Solid),
            ("water", Phase::Liquid),
            ("NaCl·2H2O", Phase::Solid),
            ("KCl", Phase::Solid),
        ] {
            assert!(moles(&cold, key, phase) > 1e-3, "{salt} {kj}: {key}");
        }
        assert_eq!(moles(&cold, "NaCl", Phase::Solid), 0.0);
        assert!((grams(&cold) - 130.0).abs() < 0.02, "{}", grams(&cold));
    }
}

#[test]
fn a_mixture_frozen_solid_thaws_to_what_it_was() {
    let make = [
        "add v1 water 100g",
        "add v1 NaCl 20g",
        "add v1 KCl 10g",
        "add v1 bischofite 5g",
    ];
    let (start, _) = after(&make);
    let (cold, _) = after(&[&make[..], &["cool v1 80kJ"]].concat());
    assert_eq!(moles(&cold, "water", Phase::Liquid), 0.0);
    let (end, _) = after(&[&make[..], &["cool v1 80kJ", "heat v1 80kJ"]].concat());
    assert!((celsius(&end) - celsius(&start)).abs() < 0.25);
    assert!((grams(&end) - grams(&start)).abs() < 0.02);
    assert!(end.contents.iter().all(|p| p.phase != Phase::Solid));
}

/// The dihydrate forms and falls apart at 0.1 C.
#[test]
fn table_salt_binds_water_below_a_tenth_of_a_degree() {
    let brine = ["add v1 water 100g", "add v1 NaCl 45g"];
    let (warm, _) = after(&[&brine[..], &["cool v1 8kJ"]].concat());
    assert!(celsius(&warm) > 0.3, "{}", celsius(&warm));
    assert!(moles(&warm, "NaCl", Phase::Solid) > 0.1);
    assert_eq!(moles(&warm, "NaCl·2H2O", Phase::Solid), 0.0);

    let (cold, _) = after(&[&brine[..], &["cool v1 15kJ"]].concat());
    assert!(celsius(&cold) < 0.0, "{}", celsius(&cold));
    assert!(moles(&cold, "NaCl·2H2O", Phase::Solid) > 0.1);
    assert_eq!(moles(&cold, "NaCl", Phase::Solid), 0.0);

    let (again, _) = after(&[&brine[..], &["cool v1 15kJ", "heat v1 15kJ"]].concat());
    assert_eq!(moles(&again, "NaCl·2H2O", Phase::Solid), 0.0);
    assert!((grams(&again) - 145.0).abs() < 0.02);
}

/// The crystals taken out of the cold fall apart into dry salt and brine, and
/// that cools them to where they stop.
#[test]
fn the_dihydrate_falls_apart_on_the_bench() {
    let (v, _) = after(&["add v1 NaCl·2H2O 50g"]);
    assert!((celsius(&v) - 0.1).abs() < 0.2, "{}", celsius(&v));
    assert!(moles(&v, "NaCl", Phase::Solid) > 0.01);
    assert!(moles(&v, "NaCl·2H2O", Phase::Solid) > 0.01);
    assert!((grams(&v) - 50.0).abs() < 0.02);
}

#[test]
fn damp_table_salt_stays_dry_salt_at_room_temperature() {
    let (v, _) = after(&["add v1 NaCl 10g", "add v1 water 1mL"]);
    assert_eq!(moles(&v, "NaCl·2H2O", Phase::Solid), 0.0);
    assert!(moles(&v, "NaCl", Phase::Solid) > 0.15);
}

/// The core reads a copy, so that it can be built without the submodule.
#[test]
fn the_copied_model_is_the_distributed_one() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let read = |path: &str| std::fs::read(format!("{root}/{path}")).expect(path);
    assert!(
        read("data/thermo/coldchem.dat") == read("vendor/iphreeqc/database/ColdChem.dat"),
        "data/thermo/coldchem.dat is no longer the vendored file"
    );
}
