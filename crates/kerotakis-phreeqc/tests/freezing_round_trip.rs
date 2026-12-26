//! Solutions that freeze solid, or as far as they were measured, and thaw
//! again: nothing is gained or lost, and each stops where it was measured to.

#![cfg(feature = "engine")]

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(solvers: &mut SolverStack, bench: &mut Bench, line: &str) -> Vec<Event> {
    let op = parse_op(line).unwrap().expect(line);
    let events = bench
        .step_with(op, solvers, &PermissiveScreen)
        .unwrap_or_else(|e| panic!("{line}: {e:?}"));
    let failed = events
        .iter()
        .any(|e| matches!(e, Event::SolverFailed { .. }));
    assert!(!failed, "{line}: {events:?}");
    events
}

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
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

/// 50 mL of water with this much of it, `kj` out and in again. Returns the
/// vessel at its coldest.
fn there_and_back(what: &str, amount: &str, kj: u32) -> Vessel {
    let (mut solvers, mut bench) = (stack(), Bench::new());
    let mut step = |line: &str| run(&mut solvers, &mut bench, line);
    step("add v1 water 50mL");
    step(&format!("add v1 {what} {amount}"));
    let start = bench.vessels[0].clone();
    run(&mut solvers, &mut bench, &format!("cool v1 {kj}kJ"));
    let coldest = bench.vessels[0].clone();
    run(&mut solvers, &mut bench, &format!("heat v1 {kj}kJ"));
    let end = &bench.vessels[0];
    let (t0, t1) = (start.temperature.0, end.temperature.0);
    assert!((t1 - t0).abs() < 0.25, "{what}: {t0} K, then {t1} K");
    for v in [&coldest, end] {
        let (before, after) = (grams(&start), grams(v));
        assert!(
            (after - before).abs() < 0.02,
            "{what}: {before} g, {after} g"
        );
    }
    assert_eq!(moles(end, "water", Phase::Solid), 0.0, "{what}");
    coldest
}

/// Salts and sugar, among them hydrates that take water along, one that gives
/// heat back when it dissolves, and carbonates, which water partly turns into
/// something else.
#[test]
fn a_solution_freezes_solid_and_thaws_to_what_it_was() {
    for (what, amount, crystals) in [
        // Below 0.1 C table salt crystallises with two waters.
        ("NaCl", "10g", "NaCl·2H2O"),
        ("KI", "10g", "KI"),
        ("Na2SO4", "5g", "Na2SO4·10H2O"),
        ("SrCl2", "15g", "SrCl2·6H2O"),
        ("Na2CO3", "4g", "Na2CO3·10H2O"),
        ("KHCO3", "10g", "KHCO3"),
        ("sucrose", "30g", "sucrose"),
        ("urea", "10g", "urea"),
    ] {
        let v = there_and_back(what, amount, 30);
        // Colder than the lowest freezing point of any of these, -23 C.
        assert!(v.temperature.0 < 240.0, "{what}: {}", v.temperature.0);
        assert_eq!(moles(&v, "water", Phase::Liquid), 0.0, "{what}");
        assert!(moles(&v, crystals, Phase::Solid) > 0.0, "{what}");
    }
}

/// Half frozen, ice, crystals and brine share the measured temperature.
#[test]
fn a_solution_rests_at_its_lowest_point_while_it_freezes() {
    for (what, amount, celsius) in [
        ("NaCl", "10g", -21.12),
        ("CaCl2", "10g", -50.99),
        ("KI", "20g", -23.03),
        ("NaNO3", "15g", -17.46),
        ("AgNO3", "20g", -7.30),
    ] {
        let v = there_and_back(what, amount, if what == "CaCl2" { 30 } else { 20 });
        let there = v.temperature.to_celsius();
        assert!((there - celsius).abs() < 0.01, "{what}: {there}");
        assert!(moles(&v, "water", Phase::Liquid) > 0.0, "{what}");
        assert!(moles(&v, "water", Phase::Solid) > 0.0, "{what}");
    }
}

/// Spirits, antifreeze, acids, lye and ammonia, where the databases have no
/// activity that would do: they begin to freeze where that was measured.
#[test]
fn spirits_acids_and_lyes_begin_to_freeze_where_they_were_measured() {
    for (what, amount, celsius) in [
        ("ethanol", "15g", -13.6),
        ("glycerol", "15g", -6.6),
        ("CH3COOH", "10g", -5.6),
        ("H2SO4", "10g", -10.4),
        ("HCl", "5g", -13.4),
        ("NaOH", "5g", -9.4),
        ("NH3", "5g", -11.9),
    ] {
        let (mut solvers, mut bench) = (stack(), Bench::new());
        run(&mut solvers, &mut bench, "add v1 water 50mL");
        run(&mut solvers, &mut bench, &format!("add v1 {what} {amount}"));
        let (ideal, _) = solve::vessel_transitions(&bench.vessels[0]);
        let freezes = ideal.freezing_k - 273.15;
        assert!((freezes - celsius).abs() < 0.2, "{what}: {freezes}");
    }
}

/// What has frozen has paid its heat: asked again, nothing moves. Potassium
/// iodide used to go on dissolving beside ice, and spirits to settle their
/// heat of mixing a step late.
#[test]
fn frozen_solutions_rest() {
    for (what, amount, cooling) in [
        ("KI", "20g", "20kJ"),
        ("NaCl", "1g", "50kJ"),
        ("ethanol", "15g", "20kJ"),
        ("ethanol", "15g", "30kJ"),
        ("propanone", "10g", "20kJ"),
        ("HCl", "5g", "20kJ"),
    ] {
        let (mut solvers, mut bench) = (stack(), Bench::new());
        run(&mut solvers, &mut bench, "add v1 water 50mL");
        run(&mut solvers, &mut bench, &format!("add v1 {what} {amount}"));
        run(&mut solvers, &mut bench, &format!("cool v1 {cooling}"));
        let vessel = &mut bench.vessels[0];
        let before = vessel.temperature.0;
        solvers.equilibrate(vessel).unwrap();
        let moved = vessel.temperature.0 - before;
        assert!(moved.abs() < 0.02, "{what} {cooling}: {moved} K");
    }
}
