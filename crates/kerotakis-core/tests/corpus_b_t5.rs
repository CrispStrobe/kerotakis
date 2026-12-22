//! Focused public contracts for the corpus B T5 shelf/food/biopolymer tranche.

use kerotakis_core::ops::Event;
use kerotakis_core::script::parse_op;
use kerotakis_core::{
    appearance, chemiluminescence, Bench, PermissiveScreen, Phase, SolverStack, VesselId,
};

fn run(bench: &mut Bench, script: &str) -> Vec<Event> {
    let op = parse_op(script)
        .unwrap_or_else(|e| panic!("parse {script}: {e}"))
        .expect("an operator");
    let mut stack = SolverStack::new(vec![Box::new(kerotakis_core::CuratedEquilibrator)]);
    bench
        .step_with(op, &mut stack, &PermissiveScreen)
        .expect("step succeeds")
}

#[test]
fn dry_ammonium_chloride_and_lime_release_ammonia_into_the_sealed_tube() {
    let mut bench = Bench::new();
    let mut events = Vec::new();
    for line in [
        "add v1 NH4Cl 1g",
        "add v1 Ca(OH)2 1g",
        "seal v1 50mL",
        "stir v1 500rpm 5s",
    ] {
        events.extend(run(&mut bench, line));
    }
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasContained { species, moles, .. }
                if species.0 == "NH3" && moles.0 > 1e-4)),
        "dry mixing produces ammonia in the sealed headspace: {events:?}"
    );
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::SolverFailed { .. })));
    let litmus = run(&mut bench, "test v1 litmus");
    assert!(
        litmus
            .iter()
            .any(|e| matches!(e, Event::GasTested { positive: true, .. })),
        "damp red litmus turns blue over the ammonia: {litmus:?}"
    );
    let smell = run(&mut bench, "smell v1");
    assert!(
        smell.iter().any(|e| matches!(
            e,
            Event::Smelled { notes, .. } if notes.iter().any(|(sp, _)| sp.0 == "NH3")
        )),
        "the waft detects ammonia: {smell:?}"
    );
    let vessel = bench.vessel(VesselId(0)).expect("tube");
    assert!(
        !vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid),
        "the dry reaction does not create a bulk liquid compartment"
    );
}

#[test]
fn a_hard_water_builder_sequesters_chalk_and_keeps_the_lather_visible() {
    let mut bench = Bench::new();
    for line in [
        "add v1 water 20mL",
        "add v1 CaCO3 0.005g",
        "add v1 laundry_detergent 1g",
        "stir v1 500rpm 10s",
    ] {
        run(&mut bench, line);
    }
    let vessel = bench.vessel(VesselId(0)).expect("beaker");
    let chalk_left: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "CaCO3" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    assert!(
        chalk_left <= 1e-12,
        "the builder keeps visible chalk out of the bulk contents"
    );
    let sequestered: f64 = vessel
        .local_regions
        .iter()
        .filter(|r| r.label == "sequestered-hardness")
        .flat_map(|r| &r.products)
        .filter(|p| p.species.0 == "CaCO3")
        .map(|p| p.moles.0)
        .sum();
    assert!(
        sequestered > 1e-6,
        "the calcium carbonate is still owned in the ledger: {sequestered}"
    );
    let words = appearance::observe(vessel).words;
    assert!(
        words.contains("lathers strongly") && words.contains("layer of white foam"),
        "hard-water lather is reported without scum: {words}"
    );
    assert!(
        !words.contains("there is white chalk") && !words.contains("at the bottom"),
        "no chalk deposit is narrated: {words}"
    );
}

#[test]
fn raw_luminol_needs_an_active_catalyst_and_ferricyanide_revives_it() {
    let mut bench = Bench::new();
    for line in [
        "add v1 water 10mL",
        "add v1 Na2CO3 0.2g",
        "add v1 luminol_powder 0.02g",
        "add v1 hydrogen_peroxide_3_percent 1mL",
    ] {
        run(&mut bench, line);
    }
    let before = bench.vessel(VesselId(0)).expect("tube");
    let initial = chemiluminescence::observe(before).expect("alkaline luminol-peroxide");
    assert!(initial.relative_intensity < 0.1, "uncatalysed glow is weak");
    assert!(chemiluminescence::clauses(before)
        .iter()
        .any(|p| p.key == "look.luminol-weak-dark-glow"));
    run(&mut bench, "add v1 K3Fe(CN)6 0.02g");
    let after = bench.vessel(VesselId(0)).expect("tube");
    let catalysed = chemiluminescence::observe(after).expect("catalysed glow");
    assert!(
        catalysed.relative_intensity > initial.relative_intensity,
        "ferricyanide raises the glow: {} -> {}",
        initial.relative_intensity,
        catalysed.relative_intensity
    );
    assert!(chemiluminescence::clauses(after)
        .iter()
        .any(|p| p.key == "look.luminol-ferricyanide-glow"));

    let mut blocked = Bench::new();
    for line in [
        "add v1 water 10mL",
        "add v1 Na2CO3 0.2g",
        "add v1 luminol_powder 0.02g",
        "add v1 hydrogen_peroxide_3_percent 1mL",
        "add v1 K4Fe(CN)6 0.02g",
    ] {
        run(&mut blocked, line);
    }
    let vessel = blocked.vessel(VesselId(0)).expect("tube");
    assert!(chemiluminescence::observe(vessel).is_none());
    assert!(chemiluminescence::clauses(vessel)
        .iter()
        .any(|p| p.key == "look.luminol-ferrocyanide-inactive"));
}

#[test]
fn acid_curdled_milk_retains_casein_and_whey_carries_lactose() {
    let mut bench = Bench::new();
    for line in [
        "add v1 whole_milk 20mL",
        "add v1 white_vinegar_5_percent 3mL",
        "stir v1 500rpm 30s",
        "wait 30s",
        "filter v1 v2",
    ] {
        run(&mut bench, line);
    }
    let curd = bench.vessel(VesselId(0)).expect("tube");
    assert!(
        curd.contents
            .iter()
            .any(|p| p.species.0 == "casein" && p.phase == Phase::Solid && p.moles.0 > 1e-6),
        "casein is retained as a named yellowish curd solid"
    );
    let whey = bench.vessel(VesselId(1)).expect("filtrate");
    assert!(
        whey.contents
            .iter()
            .any(|p| p.species.0 == "lactose" && p.moles.0 > 1e-5),
        "whey carries dissolved lactose"
    );
    let words = appearance::observe(whey).words;
    assert!(
        words.contains("whey"),
        "the filtrate is named whey: {words}"
    );
}

#[test]
fn white_wine_and_tartaric_acid_turn_litmus_red() {
    let mut bench = Bench::new();
    for line in ["add v1 white_wine 3mL", "add v1 litmus 0.0005g"] {
        run(&mut bench, line);
    }
    let words = appearance::observe(bench.vessel(VesselId(0)).expect("tube")).words;
    assert!(
        words.contains("red"),
        "white wine is acidic to litmus: {words}"
    );
}
