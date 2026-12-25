//! Crystals that melt in their own water, on the production stack: a heat
//! pack from beginning to end, and the heat measured for others.

use kerotakis_core::own_water::heat_of_melting;
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

/// The thermometer after each line, and what was said.
fn run(script: &str) -> (Bench, Vec<f64>, Vec<Event>) {
    let (mut bench, mut stack) = (Bench::new(), stack());
    let (mut read, mut said) = (Vec::new(), Vec::new());
    for line in script.lines().filter(|line| !line.trim().is_empty()) {
        let op = parse_op(line).unwrap().expect("an operation");
        said.extend(bench.step_with(op, &mut stack, &PermissiveScreen).unwrap());
        read.push(bench.vessels[0].temperature.to_celsius());
    }
    let failed = |e: &&Event| matches!(e, Event::SolverFailed { .. });
    assert!(!said.iter().any(|e| failed(&e)), "{script}: {said:?}");
    (bench, read, said)
}

fn solid(bench: &Bench, key: &str) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn near(got: f64, want: f64, by: f64, what: &str) {
    assert!((got - want).abs() <= by, "{what}: {got}, not {want}");
}

/// International Critical Tables V, p. 131, kJ/mol. The first was not used for
/// the tables of the bench: there the heat follows from the heats of solution
/// and dilution alone.
#[test]
fn melting_takes_up_the_heat_that_was_measured() {
    PhreeqcEquilibrator::new().expect("engine");
    for (key, measured, within) in [
        ("Zn(NO3)2·6H2O", 38.6, 0.12),
        ("Na2S2O3·5H2O", 49.65, 0.01),
        ("Na2HPO4·12H2O", 100.1, 0.01),
        ("CaCl2·6H2O", 37.3, 0.01),
        ("Ca(NO3)2·4H2O", 33.6, 0.01),
        ("Mg(NO3)2·6H2O", 41.0, 0.01),
        ("Ni(NO3)2·6H2O", 44.3, 0.01),
        ("cobalt_nitrate_hexahydrate", 36.8, 0.01),
    ] {
        let (_, heat) = heat_of_melting(key).unwrap_or_else(|| panic!("{key} melts"));
        near(heat / 1000.0, measured, within * measured, key);
    }
}

#[test]
fn a_heat_pack_stays_liquid_until_it_is_seeded() {
    let (bench, read, said) = run("add v1 NaCH3COO·3H2O 100g
        heat v1 15kJ
        heat v1 20kJ
        cool v1 23kJ
        add v1 NaCH3COO·3H2O 0.1g
        cool v1 12kJ");
    let [_, melting, melted, cold, seeded, set] = read[..] else {
        panic!("{read:?}")
    };
    near(melting, 57.7, 0.4, "half melted it is as warm as it melts");
    assert!(melted > 60.0, "{melted}");
    assert!(cold < 0.0, "the melt cools without setting: {cold}");
    near(seeded, 57.7, 0.4, "a seed crystal warms it back");
    // What went in came out again.
    near(set, 25.0, 0.5, "set and cold");
    near(solid(&bench, "NaCH3COO·3H2O"), 0.7356, 1e-4, "crystals");
    assert!(said.iter().any(
        |e| matches!(e, Event::MeltedInOwnWater { hydrate, .. } if hydrate.0 == "NaCH3COO·3H2O")
    ));
    assert!(said
        .iter()
        .any(|e| matches!(e, Event::Supersaturated { .. })));
}

/// Standing in the room it keeps its warmth while it sets, and is cold once
/// it has.
#[test]
fn a_setting_melt_keeps_its_warmth_in_the_room() {
    let (_, read, said) = run("add v1 NaCH3COO·3H2O 50g
        heat v1 18kJ
        wait 2h
        add v1 NaCH3COO·3H2O 0.1g
        wait 20min
        wait 3h");
    let [_, _, cold, seeded, standing, end] = read[..] else {
        panic!("{read:?}")
    };
    near(cold, 25.0, 0.5, "melted and cold");
    near(seeded, 57.7, 0.4, "seeded");
    near(standing, 57.5, 0.6, "20 minutes on");
    near(end, 25.0, 0.5, "hours on");
    let crystals = said
        .iter()
        .filter(
            |e| matches!(e, Event::Precipitated { species, .. } if species.0 == "NaCH3COO·3H2O"),
        )
        .count();
    assert!(crystals <= 5, "told once in a wait, not {crystals} times");
}

/// Melting and setting are one path walked both ways, whatever the size of
/// the steps, and also where the crystal melts at one temperature sharply.
#[test]
fn melting_and_setting_close() {
    for key in [
        "CaCl2·6H2O",
        "Mg(NO3)2·6H2O",
        "Ca(NO3)2·4H2O",
        "Na2HPO4·12H2O",
        "Zn(NO3)2·6H2O",
    ] {
        let (bench, read, _) = run(&format!(
            "add v1 {key} 50g
            heat v1 6kJ
            heat v1 6kJ
            cool v1 4kJ
            cool v1 4kJ
            cool v1 3.9kJ"
        ));
        let end = read[read.len() - 1];
        assert!((25.0..28.0).contains(&end), "{key}: {read:?}");
        let grams = species::lookup_key(key).unwrap().molar_mass;
        near(solid(&bench, key) * grams, 50.0, 0.01, key);
    }
}

/// The colder a strong solution, the less it holds: with a little water over
/// its crystals the same state is reached from either side.
#[test]
fn a_little_water_dissolves_crystals_and_cools() {
    let (bench, read, said) = run("add v1 Na2S2O3·5H2O 50g
        add v1 water 2g");
    assert!((10.0..22.0).contains(&read[1]), "{read:?}");
    assert!(solid(&bench, "Na2S2O3·5H2O") > 0.1);
    let dissolved =
        |e: &Event| matches!(e, Event::Dissolved { species, .. } if species.0 == "Na2S2O3·5H2O");
    assert!(said.iter().any(dissolved), "{said:?}");
    // No pH is claimed for it, and that is said.
    assert!(bench.vessels[0].solution.is_none());
    assert!(bench.vessels[0].activity_range_refusal.is_some());
}

/// The heat that melts a solid never warmed it: the step tells where the
/// thermometer began and ended, and one melting.
#[test]
fn a_heated_hydrate_is_told_without_the_heat_it_never_had() {
    for key in ["Na2SO4·10H2O", "NaCH3COO·3H2O"] {
        let (_, read, said) = run(&format!("add v1 {key} 50g\nheat v1 10kJ"));
        let told: Vec<_> = said
            .iter()
            .filter_map(|e| match e {
                Event::TemperatureChanged { to, .. } => Some(to.to_celsius()),
                _ => None,
            })
            .collect();
        assert_eq!(told.len(), 1, "{key}: {told:?}");
        near(told[0], read[1], 0.01, key);
        let melted = |e: &&Event| matches!(e, Event::MeltedInOwnWater { .. });
        assert_eq!(said.iter().filter(melted).count(), 1, "{key}");
    }
}

/// It sets over hours and takes its water back all along: one line, not one
/// for every few minutes of the wait.
#[test]
fn glaubers_salt_that_sets_as_it_stands_says_so_once() {
    let (_, temperatures, said) = run("add v1 Na2SO4·10H2O 60g
        heat v1 30kJ
        wait 3h");
    let taken_back =
        |e: &&Event| matches!(e, Event::Hydrated { hydrate, .. } if hydrate.0 == "Na2SO4·10H2O");
    assert_eq!(said.iter().filter(taken_back).count(), 1, "{said:?}");
    // Still setting: it holds its melting point for as long as that takes.
    near(*temperatures.last().unwrap(), 32.0, 0.5, "setting");
}
