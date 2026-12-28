//! A metal nitrate in a flame ends as its oxide, from the crystal, from the
//! solution and from the dry salt alike.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(lines: &[String]) -> Bench {
    let mut stack = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut bench = Bench::new();
    for line in lines {
        let op = parse_op(line).unwrap().expect("an operation");
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench
}

fn solids(bench: &Bench) -> Vec<(&str, f64)> {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.moles.0 > 1e-9)
        .map(|p| (p.species.0.as_str(), p.moles.0))
        .collect()
}

/// Products after Stern 1972; the crucible holds nothing else, no metal and
/// no ion without water.
#[test]
fn a_nitrate_in_the_flame_ends_as_its_oxide() {
    for (salt, oxide, per_mole) in [
        ("Mg(NO3)2·6H2O", "MgO", 1.0),
        ("Ca(NO3)2·4H2O", "CaO", 1.0),
        ("Sr(NO3)2", "SrO", 1.0),
        ("Ba(NO3)2", "BaO", 1.0),
        ("Zn(NO3)2·6H2O", "ZnO", 1.0),
        ("Ni(NO3)2·6H2O", "NiO", 1.0),
        ("cobalt_nitrate_hexahydrate", "Co3O4", 1.0 / 3.0),
    ] {
        for water in [None, Some("add v1 water 3mL")] {
            let mut lines = vec!["new beaker".into(), format!("add v1 {salt} 0.02mol")];
            lines.extend(water.map(String::from));
            lines.push("heat v1 45kJ".into());
            let bench = run(&lines);
            let left = solids(&bench);
            assert_eq!(left.len(), 1, "{salt}: {left:?}");
            assert_eq!(left[0].0, oxide);
            assert!((left[0].1 - 0.02 * per_mole).abs() < 1e-6, "{left:?}");
        }
    }
}

/// Nickel nitrate that lost some acid to the steam dries to nitrate and
/// hydroxide. The rest used to stay as ions, with a trace of water, at 604 °C.
#[test]
fn a_nitrate_that_lost_acid_leaves_hydroxide() {
    let mut lines: Vec<String> = ["new beaker", "add v1 Ni(NO3)2 0.05mol", "add v1 water 3mL"]
        .map(String::from)
        .into();
    lines.extend(std::iter::repeat_n("heat v1 2kJ".to_string(), 6));
    let bench = run(&lines);
    assert!(
        bench.vessels[0]
            .contents
            .iter()
            .all(|p| p.phase == Phase::Solid),
        "{:?}",
        solids(&bench)
    );
    let celsius = bench.vessels[0].temperature.to_celsius();
    assert!(celsius < 261.0, "{celsius}");
}

/// Above 55 °C the crystals under a cobalt nitrate solution have three
/// molecules of water, not six and not none.
#[test]
fn a_hot_strong_solution_lets_out_the_trihydrate() {
    let bench = run(&[
        "new beaker".into(),
        "add v1 cobalt_nitrate_hexahydrate 0.05mol".into(),
        "heat v1 9kJ".into(),
        "cool v1 1.2kJ".into(),
    ]);
    let celsius = bench.vessels[0].temperature.to_celsius();
    assert!((56.0..90.0).contains(&celsius), "{celsius}");
    let crystals: Vec<_> = bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid)
        .map(|p| p.species.0.as_str())
        .collect();
    assert_eq!(crystals, ["Co(NO3)2·3H2O"]);
}
