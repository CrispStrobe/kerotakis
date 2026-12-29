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

/// Balance the endpoints independently of the phase solver. Use liquid
/// water and dissolved solute at 25 °C as zero, carrying the heat of
/// fusion from 0 °C to that reference with each phase's own heat capacity.
fn freezing_energy(v: &Vessel, solid: &str) -> f64 {
    let water = species::lookup(&SpeciesId::new("water")).unwrap();
    let warm = |phase| states::enthalpy_between(water, phase, 273.15, 298.15);
    let fusion = states::WATER_H_FUS + warm(Phase::Liquid) - warm(Phase::Solid);
    let crystal = 1000.0 * crystallisation::dissolution_enthalpy_kj(solid).unwrap();
    v.enthalpy().0 + v.excess_enthalpy_j
        - moles(v, "water", Phase::Solid) * fusion
        - moles(v, solid, Phase::Solid) * crystal
}

/// The original e21 solution freezes through the eutectic. With a
/// separate wall estimate the same dose leaves some liquid behind.
#[test]
fn cooling_sugar_in_steps() {
    let mut solvers = stack();
    for wall in [false, true] {
        let mut bench = Bench::new();
        if wall {
            run(&mut solvers, &mut bench, "wall v1 83J/K");
        }
        run(&mut solvers, &mut bench, "add v1 water 50mL");
        run(&mut solvers, &mut bench, "add v1 sucrose 0.05mol");
        let start = bench.vessels[0].clone();
        let mut single = bench.clone();
        run(&mut solvers, &mut single, "cool v1 25kJ");
        let mut removed = 0.0;
        for dose in [6000, 1000, 13000, 1000, 3000, 250, 750] {
            let previous = bench.vessels[0].temperature.0;
            run(&mut solvers, &mut bench, &format!("cool v1 {dose}J"));
            removed += f64::from(dose);
            let v = &bench.vessels[0];
            assert!(v.temperature.0 <= previous + 1e-8);
            assert!((grams(v) - grams(&start)).abs() < 1e-8);
            let error =
                freezing_energy(v, "sucrose") - freezing_energy(&start, "sucrose") + removed;
            assert!(error.abs() < 0.001, "wall {wall}, {removed} J: {error} J");
        }
        let v = &bench.vessels[0];
        let once = &single.vessels[0];
        assert!((v.temperature.0 - once.temperature.0).abs() < 1e-6);
        assert_eq!(moles(v, "water", Phase::Liquid) > 0.0, wall);
        for key in ["water", "sucrose"] {
            let solid = moles(v, key, Phase::Solid);
            assert!(solid > 0.0 && (solid - moles(once, key, Phase::Solid)).abs() < 1e-8);
        }
    }
}

/// The 28th step used to melt and refreeze 0.049 mol of water on
/// alternate passes until the whole phase proposal was refused.
#[test]
fn calcium_chloride_reaches_the_same_state_in_small_steps() {
    for (grams, dose) in [(10, 1000), (10, 500), (5, 500)] {
        check_calcium_chloride(grams, dose);
    }
}

fn check_calcium_chloride(mass: i32, dose: i32) {
    let mut solvers = stack();
    let mut bench = Bench::new();
    run(&mut solvers, &mut bench, "add v1 water 50mL");
    run(&mut solvers, &mut bench, &format!("add v1 CaCl2 {mass}g"));
    let start = bench.vessels[0].clone();
    let mut single = bench.clone();
    run(&mut solvers, &mut single, "cool v1 30kJ");
    let salt = "CaCl2·6H2O";
    let once = &single.vessels[0];
    let direct = freezing_energy(&start, salt) - freezing_energy(once, salt);
    assert!((direct - 30000.0).abs() < 0.001, "{direct} J");
    for step in 1..=30000 / dose {
        let previous = bench.vessels[0].temperature.0;
        let events = run(&mut solvers, &mut bench, &format!("cool v1 {dose}J"));
        let v = &bench.vessels[0];
        assert!(v.temperature.0 <= previous + 1e-6, "step {step}");
        assert!((grams(v) - grams(&start)).abs() < 0.001);
        let error =
            freezing_energy(v, salt) - freezing_energy(&start, salt) + f64::from(dose * step);
        assert!(error.abs() < 0.01, "step {step}: {error} J");
        if (mass, dose * step) == (10, 28000) || (mass, dose * step) == (5, 27500) {
            // The final phase event records the liquidus before the
            // out-of-range activity reading is withdrawn. Recomputing
            // from the bare inventory would use ideal water activity.
            assert!(v.solution.is_none() && v.activity_range_refusal.is_some());
            let point = events
                .iter()
                .find_map(|e| match e {
                    Event::StateChanged {
                        species,
                        from: Phase::Liquid,
                        to: Phase::Solid,
                        at,
                        ..
                    } if species.0 == "water" => Some(at.0),
                    _ => None,
                })
                .expect("ice formed");
            assert!(
                (v.temperature.0 - point).abs() < 0.001,
                "{point} K vs {:?}: {events:?}",
                v.temperature
            );
        }
    }
    let v = &bench.vessels[0];
    // The 10 g dose rests on the plateau. The 5 g dose freezes solid
    // and its final temperature responds to the remaining heat.
    assert_eq!(moles(v, "water", Phase::Liquid) > 0.0, mass == 10);
    let tolerance = if mass == 10 { 1e-6 } else { 0.001 };
    assert!((v.temperature.0 - once.temperature.0).abs() < tolerance);
    for key in ["water", salt] {
        let solid = moles(v, key, Phase::Solid);
        assert!(solid > 0.0 && (solid - moles(once, key, Phase::Solid)).abs() < 1e-5);
    }
}
