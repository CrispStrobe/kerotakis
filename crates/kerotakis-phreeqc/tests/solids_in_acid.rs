//! What an acid or lye does to a solid, where the answer needs the activity
//! equation, a second look at the solid, or a phase of another database.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// 100 g of water with these moles added in turn, on the stack every host runs.
fn beaker(added: &[(&str, f64)]) -> (Bench, Vec<Event>) {
    let mut solvers = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhaseEquilibrator::wrapping(Box::new(DisplacementEquilibrator::wrapping(Box::new(
            PhreeqcEquilibrator::new().expect("engine"),
        )))),
    )]));
    let mut bench = Bench::new();
    let mut last = Vec::new();
    for (key, moles) in std::iter::once(&("water", 100.0 / 18.015)).chain(added) {
        let step = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new(key),
            moles: Moles(*moles),
            at: None,
        };
        last = bench
            .step_with(step, &mut solvers, &PermissiveScreen)
            .expect("step");
    }
    (bench, last)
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

fn gas_out(events: &[Event], gas: &str) -> f64 {
    events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == gas => moles.0,
            _ => 0.0,
        })
        .sum()
}

/// Silver ion is silver ion: whatever salt brings it, hydrochloric acid takes
/// it out as chloride. The salts of weak acids are solved on `minteq.v4.dat`,
/// where a complex of charge -3 used to hold all of the silver.
#[test]
fn every_silver_salt_gives_the_chloride_with_hydrochloric_acid() {
    for (salt, formula_units, silver) in [
        ("AgNO3", 0.03, 1.0),
        ("Ag2SO4", 0.016, 2.0),
        ("Ag3PO4", 0.012, 3.0),
        ("Ag2C2O4", 0.016, 2.0),
        ("Ag2CrO4", 0.015, 2.0),
    ] {
        let (bench, _) = beaker(&[("HCl", 0.2), (salt, formula_units)]);
        let chloride = moles(&bench, "AgCl", Phase::Solid);
        let all = formula_units * silver;
        assert!(chloride > 0.98 * all, "{salt}: {chloride} of {all}");
        assert!(moles(&bench, salt, Phase::Solid) < 1e-6, "{salt}");
    }
}

/// Cassiterite is what is left of a tin alloy after nitric acid.
#[test]
fn tin_dioxide_does_not_dissolve_in_strong_acid() {
    let (bench, _) = beaker(&[("HCl", 0.2), ("SnO2", 0.03)]);
    assert!(moles(&bench, "SnO2", Phase::Solid) > 0.0299);
}

/// Tables give about 12.0 for 0.1 mol/L of trisodium phosphate, and in 2 mol/L
/// of lye the last proton of the acid is gone.
#[test]
fn lye_takes_the_last_proton_of_phosphoric_acid() {
    let (salt, _) = beaker(&[("Na3PO4", 0.01)]);
    assert!((11.9..12.3).contains(&ph(&salt)), "{}", ph(&salt));
    let (lye, _) = beaker(&[("NaOH", 0.2), ("Na2HPO4", 0.035)]);
    let phosphate = moles(&lye, "PO4-3", Phase::Aqueous);
    assert!(phosphate > 0.7 * 0.035, "{phosphate}");
}

/// Salt drives benzoic acid out of water: in 0.5 mol/L it dissolves about a
/// sixth less (Seidell, 2nd ed., p. 134). The general equation for a neutral
/// molecule gives two thirds of that.
#[test]
fn salt_lowers_the_solubility_of_benzoic_acid() {
    let dissolved = |salt: &[(&str, f64)]| {
        let mut added = salt.to_vec();
        added.push(("benzoic_acid", 0.02));
        0.02 - moles(&beaker(&added).0, "benzoic_acid", Phase::Solid)
    };
    let ratio = dissolved(&[("NaCl", 0.05)]) / dissolved(&[]);
    assert!((0.80..0.93).contains(&ratio), "{ratio}");
}

/// What the acid uses up makes room for more. Each of these is less soluble in
/// water than what is put in.
#[test]
fn acid_dissolves_a_sparingly_soluble_base_whole() {
    for (solid, amount) in [("Sr(OH)2·8H2O", 0.019), ("Na2C2O4", 0.037), ("NaF", 0.119)] {
        let (water, _) = beaker(&[(solid, amount)]);
        assert!(moles(&water, solid, Phase::Solid) > 0.1 * amount, "{solid}");
        let (acid, _) = beaker(&[("HCl", 0.2), (solid, amount)]);
        assert!(moles(&acid, solid, Phase::Solid) < 1e-6, "{solid}");
    }
}

/// A fluoride in strong acid is hydrogen fluoride, pKa 3.2, and in water it is
/// the ion at pH 8.2.
#[test]
fn a_fluoride_is_hydrogen_fluoride_in_acid() {
    let (water, _) = beaker(&[("NaF", 0.02)]);
    assert!((ph(&water) - 8.2).abs() < 0.15, "{}", ph(&water));
    assert!(moles(&water, "HF", Phase::Aqueous) < 1e-6);
    let (acid, _) = beaker(&[("NaF", 0.02), ("HCl", 0.05)]);
    assert!(moles(&acid, "HF", Phase::Aqueous) > 0.0195);
}

/// A strong solution of cobalt chloride is solved on `sit.dat`, whose phases
/// were not read.
#[test]
fn cobalt_in_strong_chloride_has_its_solids_and_gases() {
    let (_, fizz) = beaker(&[("HCl", 0.2), ("CoCO3", 0.04)]);
    assert!(gas_out(&fizz, "CO2") > 0.03);
    let (lye, _) = beaker(&[("NaOH", 0.2), ("CoCl2", 0.038)]);
    assert!(moles(&lye, "Co(OH)2", Phase::Solid) > 0.037);
    let (soda, _) = beaker(&[("CoCl2", 0.077), ("Na2CO3", 0.028)]);
    assert!(moles(&soda, "CoCO3", Phase::Solid) > 0.027);
    // The sulfide stays a sulfide: no oxidant is in the beaker.
    let (acid, _) = beaker(&[("HCl", 0.2), ("CoS", 0.055)]);
    let gone = 0.055 - moles(&acid, "CoS", Phase::Solid);
    let hydrogen_sulfide = moles(&acid, "H2S(aq)", Phase::Aqueous);
    assert!(
        (gone - hydrogen_sulfide).abs() < 0.02 * gone,
        "{gone} {hydrogen_sulfide}"
    );
}

#[test]
fn hartshorn_fizzes_in_strong_acid() {
    let (bench, fizz) = beaker(&[("HCl", 0.2), ("NH4HCO3", 0.063)]);
    assert!(moles(&bench, "NH4HCO3", Phase::Solid) < 1e-9);
    assert!(gas_out(&fizz, "CO2") > 0.055);
}
