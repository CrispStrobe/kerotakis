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
        // The crucible is at 885 °C before the chalk gives way (18.5 kJ).
        ("CaCO3", 22.0, "CaO", 178.0),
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

/// Over a flame a solid gives off its gas once the gas reaches the pressure of
/// the room, and then at one temperature until it is through: chalk near
/// 900 °C, slaked lime near 510 °C. The air of the room used to thin the gas,
/// so chalk went at 660 °C and magnesium carbonate at 217 °C.
#[test]
fn a_solid_gives_off_its_gas_at_the_pressure_of_the_room() {
    for (species, low, high, kj_per_mol) in [
        ("CaCO3", 880.0, 900.0, 166.0),
        ("Ca(OH)2", 505.0, 520.0, 98.0),
        ("Mg(OH)2", 260.0, 280.0, 77.0),
    ] {
        let mut lines = vec![
            "new crucible".to_string(),
            format!("add v2 {species} 0.1mol"),
        ];
        let mut resting = Vec::new();
        let at = |lines: &[String]| run(&lines.iter().map(String::as_str).collect::<Vec<_>>());
        for _ in 0..16 {
            lines.push("heat v2 3kJ".to_string());
            let v = at(&lines);
            let t = v.temperature.0 - 273.15;
            let left = solid(&v, species);
            assert!(
                t < high || left < 1e-6,
                "{species}: {t} °C with {left} mol left"
            );
            if t > low && left > 1e-3 {
                resting.push((t, left));
            }
        }
        assert!(resting.len() > 1, "{species} never rested: {resting:?}");
        for pair in resting.windows(2) {
            assert!(
                (pair[0].0 - pair[1].0).abs() < 0.1,
                "{species}: {resting:?}"
            );
            // Each dose drives off what it pays for.
            let paid = 3.0 / (pair[0].1 - pair[1].1);
            assert!((paid / kj_per_mol - 1.0).abs() < 0.03, "{species}: {paid}");
        }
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

/// Where the vessel and conversion compete for the same heat, check the
/// remaining feed as well as the product. A partial yield must conserve metal.
#[test]
fn partial_conversion_stays_on_the_decomposition_plateau() {
    for (feed, product, heat, plateau) in
        [("Cu(OH)2", "CuO", 3, 157.0), ("CaCO3", "CaO", 20, 885.3)]
    {
        let v = run(&[
            "new crucible",
            &format!("add v2 {feed} 0.01mol"),
            &format!("heat v2 {heat}kJ"),
        ]);
        let converted = solid(&v, product);
        assert!(converted > 0.0 && converted < 0.01, "{feed}: {converted}");
        assert!((solid(&v, feed) + converted - 0.01).abs() < 1e-7);
        assert!(
            (v.temperature.0 - 273.15 - plateau).abs() < 2.0,
            "{feed}: {:?}",
            v.temperature
        );
    }
}

#[test]
fn catalysed_chlorate_crosses_its_onset_without_consuming_the_catalyst() {
    for heat in [5, 6, 9] {
        let v = run(&[
            "new crucible",
            "add v2 KClO3 0.01mol",
            "add v2 MnO2 0.001mol",
            &format!("heat v2 {heat}kJ"),
        ]);
        let chloride = solid(&v, "KCl");
        println!("{heat} kJ: {} K, {chloride} mol KCl", v.temperature.0);
        assert_eq!(v.temperature.0 >= 623.15, heat == 9);
        let expected = if heat == 9 { 0.01 } else { 0.0 };
        assert!((chloride - expected).abs() < 1e-7);
        assert!((solid(&v, "KClO3") + chloride - 0.01).abs() < 1e-7);
        assert!((solid(&v, "MnO2") - 0.001).abs() < 1e-7);
    }
}
