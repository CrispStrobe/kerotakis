//! Thermal decomposition in a crucible on the production stack (corpus
//! n31-n34): the charge decomposes to its cited products.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn production_stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

fn run(lines: &[&str]) -> Vessel {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    for line in lines {
        let op = parse_op(line).unwrap().unwrap();
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench.vessel(VesselId(1)).unwrap().clone()
}

fn solid(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn malachite_gives_black_copper_oxide_in_a_crucible() {
    let v = run(&[
        "new crucible",
        "add v2 Cu2(OH)2CO3 0.005mol",
        // The corpus dose (n31). The porcelain crucible (about 21 J/K) takes
        // most of it, so the charge decomposes at a few hundred degrees and
        // CuO stays CuO; billing the 0.42 J/K charge alone ran it on to the
        // flame and to molten Cu2O. (Was 1 kJ, which hid exactly that.)
        "heat v2 10kJ",
    ]);
    assert!(solid(&v, "Cu2(OH)2CO3") < 1e-9, "{:?}", v.contents);
    assert!((solid(&v, "CuO") - 0.01).abs() < 1e-6, "{:?}", v.contents);
}

#[test]
fn small_charges_decompose_to_their_cited_products() {
    for (species, amount, product) in [
        ("NaHCO3", "0.02mol", "Na2CO3"),
        ("Pb(NO3)2", "0.005mol", "PbO"),
        ("CrO3", "0.02mol", "Cr2O3"),
    ] {
        let v = run(&[
            "new crucible",
            &format!("add v2 {species} {amount}"),
            "heat v2 10kJ",
        ]);
        assert!(solid(&v, species) < 1e-9, "{species}: {:?}", v.contents);
        assert!(solid(&v, product) > 0.0, "{species}: {:?}", v.contents);
    }
}

/// The crucible is as hot as its charge, and its porcelain pays for the
/// decomposition with it. Thermal equilibrium used to charge the reaction to
/// the gram of powder alone: 10 kJ then took magnesium hydroxide to 475 °C and
/// left two thirds of it, at 183 °C.
#[test]
fn the_porcelain_pays_for_the_decomposition_too() {
    for (species, joules, product, kj_per_mol) in [
        ("Mg(OH)2", 10.0, "MgO", 81.0),
        ("CaCO3", 20.0, "CaO", 178.0),
    ] {
        let v = run(&[
            "new crucible",
            &format!("add v2 {species} 0.01mol"),
            &format!("heat v2 {joules}kJ"),
        ]);
        assert!((solid(&v, product) - 0.01).abs() < 1e-6, "{:?}", v.contents);
        // What was delivered is in the hot porcelain and powder, in the
        // reaction, and in the little the gas took with it.
        let held = v.enthalpy().0 / 1000.0 + 0.01 * kj_per_mol;
        assert!(
            held < joules && held > 0.95 * joules,
            "{species}: {held} kJ of {joules}"
        );
    }
}

/// A match lights a spot: what magnesium reaches then is the flame's
/// temperature, not that of the crucible under it.
#[test]
fn a_match_gives_the_temperature_of_the_flame() {
    let v = run(&["new crucible", "add v2 Mg 0.01mol", "ignite v2"]);
    assert!(v.temperature.0 > 2800.0, "{}", v.temperature.0);
}

/// Thermite, and its relatives: the more active metal ends up with the oxygen
/// and the other one is left as metal. What a lit charge gives off by itself is
/// the difference of the two formation enthalpies, and the crucible keeps it.
#[test]
fn a_more_active_metal_takes_the_oxygen() {
    let v = run(&[
        "new crucible",
        "add v2 Al 0.02mol",
        "add v2 Fe2O3 0.01mol",
        "ignite v2",
    ]);
    assert!((solid(&v, "Fe") - 0.02).abs() < 1e-9, "{:?}", v.contents);
    assert!((solid(&v, "Al2O3") - 0.01).abs() < 1e-9, "{:?}", v.contents);
    // 1675.7 - 824.25 kJ per mole of iron(III) oxide.
    let held = v.enthalpy().0 / 1000.0;
    assert!((held - 8.51).abs() < 0.02, "{held} kJ");

    // A little magnesium takes its share first; aluminium takes the rest.
    let v = run(&[
        "new crucible",
        "add v2 Al 0.02mol",
        "add v2 Fe2O3 0.01mol",
        "add v2 Mg 0.003mol",
        "ignite v2",
    ]);
    assert!((solid(&v, "MgO") - 0.003).abs() < 1e-9, "{:?}", v.contents);
    assert!(
        (solid(&v, "Al2O3") - 0.009).abs() < 1e-9,
        "{:?}",
        v.contents
    );
    assert!((solid(&v, "Al") - 0.002).abs() < 1e-9, "{:?}", v.contents);

    // Copper takes nothing from iron, and nothing starts in the cold.
    for lines in [
        ["add v2 Cu 0.03mol", "add v2 Fe2O3 0.01mol", "ignite v2"],
        ["add v2 Al 0.02mol", "add v2 Fe2O3 0.01mol", "heat v2 5kJ"],
    ] {
        let v = run(&[&["new crucible"][..], &lines[..]].concat());
        assert!((solid(&v, "Fe2O3") - 0.01).abs() < 1e-9, "{:?}", v.contents);
    }
}

/// The metal a reduction leaves is not handed straight back to the air.
#[test]
fn copper_won_with_charcoal_stays_copper() {
    let v = run(&[
        "new crucible",
        "add v2 C 0.005mol",
        "add v2 CuO 0.01mol",
        "heat v2 20kJ",
    ]);
    let copper = v.moles_of(&SpeciesId::new("Cu")).0;
    assert!((copper - 0.01).abs() < 1e-9, "{:?}", v.contents);
}
