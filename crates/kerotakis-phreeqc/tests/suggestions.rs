//! "What next?" offers only what the bench has just seen happen.
#![cfg(feature = "engine")]

use kerotakis_core::script::parse_op;
use kerotakis_core::solve::SolverStack;
use kerotakis_core::suggest::{try_candidate, Effect, Suggestion, CANDIDATES};
use kerotakis_core::vessel::VesselId;
use kerotakis_core::{Bench, DisplacementEquilibrator, PhaseEquilibrator};
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// The command line's arrangement: metals displace, phases follow.
fn stack() -> SolverStack {
    let aqueous = Box::new(PhreeqcEquilibrator::new().unwrap());
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        DisplacementEquilibrator::wrapping(aqueous),
    )))])
}

/// Every offer for the vessel `script` prepares.
fn offers(script: &str) -> Vec<Suggestion> {
    let mut stack = stack();
    let mut bench = Bench::new();
    for line in script.split(" | ") {
        let op = parse_op(line).unwrap().unwrap();
        bench
            .step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen)
            .unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    let before = serde_json::to_string(&bench).unwrap();
    let mut out = Vec::new();
    for index in 0.. {
        let tried = try_candidate(&bench, VesselId(0), index, &mut |bench, op| {
            bench
                .step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen)
                .ok()
        });
        match tried {
            None => break,
            Some(offer) => out.extend(offer),
        }
    }
    assert_eq!(
        before,
        serde_json::to_string(&bench).unwrap(),
        "a trial moved the bench"
    );
    eprintln!("{script}\n{out:#?}");
    out
}

fn effects(offers: &[Suggestion], key: &str) -> Vec<Effect> {
    offers
        .iter()
        .find(|s| s.key == key)
        .map(|s| s.effects.clone())
        .unwrap_or_default()
}

#[test]
fn every_candidate_is_on_the_shelf() {
    for (key, amount, unit) in CANDIDATES {
        let line = format!("add v1 {key} {amount}{unit}");
        assert!(matches!(parse_op(&line), Ok(Some(_))), "{line}");
    }
}

#[test]
fn vinegar_is_offered_what_it_fizzes_with() {
    let offers = offers("add v1 white_vinegar_5_percent 100mL");
    assert!(effects(&offers, "baking_soda").contains(&Effect::Fizz));
    assert!(effects(&offers, "magnesium_ribbon").contains(&Effect::Fizz));
    // Salt only dissolves, and milk clouds water just as well.
    assert!(effects(&offers, "table_salt").is_empty());
}

#[test]
fn copper_sulfate_is_offered_its_blues_and_its_metals() {
    let offers = offers("add v1 water 100mL | add v1 CuSO4·5H2O 1g");
    assert!(effects(&offers, "NaOH").contains(&Effect::Solid));
    assert!(effects(&offers, "iron_filings").contains(&Effect::Solid));
    assert!(!effects(&offers, "NH3").is_empty());
    // Paler for the extra liquid is not a change of colour.
    assert!(effects(&offers, "white_vinegar_5_percent").is_empty());
}

#[test]
fn bleach_is_offered_no_acid_and_no_ammonia() {
    let offers = offers("add v1 chlorine_bleach_5_percent 100mL");
    for bottle in [
        "white_vinegar_5_percent",
        "lemon_juice",
        "citric_acid",
        "NH3",
    ] {
        assert!(offers.iter().all(|s| s.key != bottle), "{bottle}");
    }
}

#[test]
fn an_empty_vessel_is_offered_nothing() {
    let bench = Bench::new();
    assert!(try_candidate(&bench, VesselId(0), 0, &mut |_, _| panic!("ran")).is_none());
}

/// The one-tap starters of the empty bench (`starters.json`): the last
/// addition of each really does what its card promises.
#[test]
fn every_starter_does_what_its_card_promises() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../web/app/src/lib/starters.json"
    );
    let starters: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for starter in starters {
        let mut stack = stack();
        let mut bench = Bench::new();
        let lines = starter["lines"].as_array().unwrap();
        let mut colours = Vec::new();
        let mut gas = 0.0;
        for line in lines {
            let op = parse_op(line.as_str().unwrap()).unwrap().unwrap();
            let mut events = bench
                .step_with(op, &mut stack, &kerotakis_safety::ReactiveGroupScreen)
                .unwrap();
            // The bench lets a few seconds pass after an addition.
            events.extend(
                bench
                    .step_with(
                        parse_op("wait 5s").unwrap().unwrap(),
                        &mut stack,
                        &kerotakis_safety::ReactiveGroupScreen,
                    )
                    .unwrap(),
            );
            for event in &events {
                match event {
                    kerotakis_core::Event::HazardWarning { rule, .. } => {
                        panic!("{}: {line} raises {rule}", starter["id"])
                    }
                    kerotakis_core::Event::GasEvolved { moles, .. } => gas += moles.0,
                    _ => {}
                }
            }
            let look = kerotakis_core::appearance::observe(&bench.vessels[0]);
            eprintln!("{} {line}: {} gas {gas:.5}", starter["id"], look.words);
            colours.push(look.liquid.map(|c| [c.r, c.g, c.b]).unwrap_or([255; 3]));
        }
        for promise in starter["expect"].as_array().unwrap() {
            match promise.as_str().unwrap() {
                "fizz" => assert!(gas > 5e-4, "{}: {gas} mol", starter["id"]),
                "colour" => {
                    let [.., a, b] = colours[..] else { panic!() };
                    let step = a.iter().zip(b).map(|(a, b)| a.abs_diff(b)).max().unwrap();
                    assert!(step > 45, "{}: {a:?} to {b:?}", starter["id"]);
                }
                other => panic!("{other}"),
            }
        }
    }
}
