//! Dissolved iron(II) and air through the full solver stack: the sourced
//! homogeneous rate decides how much iron(III) there is, the aqueous solver
//! decides what it becomes, and the solver itself oxidises nothing.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &[&str]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut events = Vec::new();
    for op in script {
        events.extend(
            bench
                .step_with(
                    kerotakis_core::script::parse_op(op)
                        .expect("parse")
                        .expect("a known verb"),
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("step"),
        );
    }
    for event in &events {
        assert!(!matches!(event, Event::SolverFailed { .. }), "{event:?}");
    }
    (bench, events)
}

fn moles(bench: &Bench, key: &str) -> f64 {
    bench
        .vessel(VesselId(0))
        .unwrap()
        .moles_of(&SpeciesId::new(key))
        .0
}

fn iron(bench: &Bench) -> f64 {
    moles(bench, "Fe+2") + moles(bench, "Fe+3") + moles(bench, "Fe(OH)3")
}

fn drawn(events: &[Event]) -> f64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::GasAbsorbed { species, moles, .. } if species.0 == "O2" => Some(moles.0),
            _ => None,
        })
        .sum()
}

#[test]
fn bicarbonate_solution_turns_to_iron_three_hydroxide_within_the_hour() {
    let (bench, events) = run(&[
        "add v1 water 100mL",
        "add v1 NaHCO3 0.5g",
        "add v1 FeSO4 0.0003mol",
        "wait 600s",
        "wait 3000s",
    ]);
    assert!(moles(&bench, "Fe+2") < 3e-6, "{}", moles(&bench, "Fe+2"));
    assert!(moles(&bench, "Fe(OH)3") > 2.9e-4);
    assert!((iron(&bench) - 3e-4).abs() < 1e-9);
    // Four irons per oxygen molecule, all of it from the room.
    let ferric = 3e-4 - moles(&bench, "Fe+2");
    assert!((4.0 * drawn(&events) / ferric - 1.0).abs() < 1e-3);
}

#[test]
fn near_neutral_is_slower_and_acid_shows_nothing() {
    let (neutral, _) = run(&[
        "add v1 water 100mL",
        "add v1 NaH2PO4 0.005mol",
        "add v1 Na2HPO4 0.005mol",
        "add v1 FeSO4 0.0003mol",
        "wait 1h",
    ]);
    let left = moles(&neutral, "Fe+2") / 3e-4;
    assert!((0.4..0.9).contains(&left), "{left}");

    let (acid, events) = run(&[
        "add v1 water 100mL",
        "add v1 HCl 0.0001mol",
        "add v1 FeSO4 0.0003mol",
        "wait 1h",
    ]);
    assert!((moles(&acid, "Fe+2") - 3e-4).abs() < 1e-9);
    assert!(moles(&acid, "Fe(OH)3") < 1e-9);
    assert_eq!(drawn(&events), 0.0);
}

#[test]
fn a_trace_of_iron_three_does_not_make_the_solver_oxidise_iron_two() {
    // The phase step used to feed the hydroxide from iron(II) with oxygen
    // the ledger never held. No clock runs here, so nothing may oxidise.
    for (buffer, ferric) in [
        (None, 5e-7),
        (None, 1e-4),
        (Some("add v1 NaHCO3 0.5g"), 1e-4),
    ] {
        let dose = format!("add v1 FeCl3 {ferric}mol");
        let mut script = vec!["add v1 water 100mL"];
        script.extend(buffer);
        script.extend(["add v1 FeSO4 0.0003mol", dose.as_str()]);
        let (bench, _) = run(&script);
        assert!(
            (moles(&bench, "Fe+2") - 3e-4).abs() < 3e-7,
            "{buffer:?} {ferric}: {}",
            moles(&bench, "Fe+2")
        );
        assert!((iron(&bench) - 3e-4 - ferric).abs() < 1e-9);
    }
}

#[test]
fn iron_two_and_hexacyanoferrate_three_trade_exactly_the_electrons_they_hold() {
    // No air reaches this before a clock runs: every iron(III) made must be
    // matched by one hexacyanoferrate(III) reduced, wherever each ends up.
    let (bench, _) = run(&[
        "add v1 water 10mL",
        "add v1 FeSO4 0.0004mol",
        "add v1 K3Fe(CN)6 0.0003mol",
    ]);
    let blue = moles(&bench, "Prussian_blue");
    let oxidised = moles(&bench, "Fe+3") + moles(&bench, "Fe(OH)3") + 4.0 * blue;
    let reduced = moles(&bench, "Fe(CN)6-4") + 3.0 * blue;
    assert!(blue > 1e-5, "{blue}");
    assert!((oxidised - reduced).abs() < 1e-8, "{oxidised} {reduced}");
}

#[test]
fn manganese_two_beside_permanganate_is_not_treated_as_a_closed_couple() {
    // The database also knows Mn(III) and Mn(VI), so holding oxygen out
    // would not hold this split. Its electron budget does, and a mixture held
    // out of equilibrium has no single pe: none need be reported, but a low
    // one would mean the permanganate had been overlooked.
    let (bench, _) = run(&[
        "add v1 water 100mL",
        "add v1 H2SO4 0.002mol",
        "add v1 MnSO4 0.00008mol",
        "add v1 KMnO4 0.000001mol",
    ]);
    assert!((moles(&bench, "MnO4-") - 1e-6).abs() < 1e-10);
    assert!((moles(&bench, "Mn+2") - 8e-5).abs() < 1e-9);
    let solution = bench.vessel(VesselId(0)).unwrap().solution.clone();
    assert!(solution.unwrap().pe.is_none_or(|pe| pe > 15.0));
}
