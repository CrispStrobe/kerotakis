//! Pieces of metal in acid: how fast depends on their surface and, without a
//! measured surface rate, on how fast the acid gets there.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &str) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let engine = PhreeqcEquilibrator::new().expect("engine");
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        displacement::DisplacementEquilibrator::wrapping(Box::new(engine)),
    )]));
    let mut events = Vec::new();
    for line in script.lines() {
        let op = kerotakis_core::script::parse_op(line)
            .expect("parse")
            .expect("a known verb");
        events = bench
            .step_with(op, &mut stack, &PermissiveScreen)
            .expect("step");
    }
    (bench, events)
}

fn moles(script: &str, key: &str) -> f64 {
    run(script)
        .0
        .vessel(VesselId(0))
        .unwrap()
        .moles_of(&SpeciesId::new(key))
        .0
}

const RIBBON_MOL: f64 = 0.1 / 24.305;

fn ribbon(acid: &str, wait: &str) -> f64 {
    let script = format!("add v1 water 100mL\nadd v1 {acid}\nadd v1 magnesium_ribbon 0.1g{wait}");
    1.0 - moles(&script, "Mg") / RIBBON_MOL
}

#[test]
fn ribbon_waits_for_the_acid_and_says_so() {
    let (bench, events) =
        run("add v1 water 100mL\nadd v1 HCl 0.1mol\nadd v1 magnesium_ribbon 0.1g");
    let left = bench
        .vessel(VesselId(0))
        .unwrap()
        .moles_of(&SpeciesId::new("Mg"))
        .0;
    assert!((left / RIBBON_MOL - 1.0).abs() < 1e-6, "{left}");
    assert!(events.iter().any(|event| matches!(event,
        Event::NotYetModeled { reason: Some(r), .. } if r.key == "not-modeled.acid-on-pieces")));
}

#[test]
fn strong_acid_takes_ribbon_in_minutes_and_weak_acid_more_slowly() {
    let strong = ribbon("HCl 0.1mol", "\nwait 20s");
    let weak = ribbon("CH3COOH 0.1mol", "\nwait 20s");
    let dilute = ribbon("HCl 0.02mol", "\nwait 20s");
    assert!(weak < 0.5 * strong && weak > 0.005, "{weak} {strong}");
    assert!(dilute < 0.3 * strong, "{dilute} {strong}");
    assert!(ribbon("HCl 0.1mol", "\nwait 10min") > 0.99);
}

#[test]
fn stirring_helps_in_dilute_acid() {
    let still = ribbon("HCl 0.01mol", "\nwait 30s");
    let stirred = ribbon("HCl 0.01mol", "\nstir v1 600rpm 30s");
    assert!(stirred > 1.5 * still, "{stirred} {still}");
}

#[test]
fn one_wait_equals_two() {
    let one = ribbon("CH3COOH 0.1mol", "\nwait 2min");
    let two = ribbon("CH3COOH 0.1mol", "\nwait 1min\nwait 1min");
    assert!((one / two - 1.0).abs() < 0.05, "{one} {two}");
}

/// 451 uA/cm2 in 1 mol/L (the row's source) is 2.3e-9 mol per cm2 and second:
/// a nail of 0.09 mol has some 11 cm2 and loses about 1e-4 mol in an hour.
#[test]
fn a_nail_loses_little_in_an_hour() {
    let start = 5.0 / 55.845;
    let lost = start
        - moles(
            "add v1 water 100mL\nadd v1 HCl 0.1mol\nadd v1 iron_nail 5g\nwait 1h",
            "Fe",
        );
    assert!((3e-5..5e-4).contains(&lost), "{lost}");
}

#[test]
fn a_zinc_strip_dissolves_more_slowly_than_powder() {
    let zinc = |form: &str| {
        5.0 / 65.38
            - moles(
                &format!("add v1 water 100mL\nadd v1 HCl 0.01mol\nadd v1 {form} 5g\nwait 1h"),
                "Zn",
            )
    };
    let (strip, powder) = (zinc("zinc_strip"), zinc("Zn"));
    assert!(strip > 1e-5 && strip < 0.3 * powder, "{strip} {powder}");
}
