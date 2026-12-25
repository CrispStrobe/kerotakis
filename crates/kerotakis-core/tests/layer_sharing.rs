//! A neutral solute stands between two liquid layers by one computed share,
//! and the sentence, the drain, the scene, the colours and the dissolving of a
//! solid all read that share.

use kerotakis_core::{layers, script::parse_op, Bench, Event, Phase, SpeciesId, VesselId};

fn run(lines: &[&str]) -> (Bench, Vec<Vec<Event>>) {
    let mut bench = Bench::new();
    let events = lines
        .iter()
        .map(|line| {
            bench
                .step(parse_op(line).unwrap().expect("operator"))
                .unwrap()
        })
        .collect();
    (bench, events)
}

fn shares(events: &[Event]) -> Vec<f64> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Partitioned { fraction_lower, .. } => Some(*fraction_lower),
            _ => None,
        })
        .collect()
}

#[test]
fn iodide_holds_the_iodine_in_the_water() {
    let (plain, _) = run(&[
        "add v1 water 50mL",
        "add v1 I2 0.0002mol",
        "add v1 hexane 20mL",
    ]);
    let (iodide, _) = run(&[
        "add v1 water 50mL",
        "add v1 KI 0.005mol",
        "add v1 I2 0.0002mol",
        "add v1 hexane 20mL",
    ]);
    let up = |bench: &Bench| layers::organic_moles(&bench.vessels[0], "I2");
    // K_D 26 over 20 mL against 50 mL of water: 91 % goes up. The 0.1 mol/L of
    // iodide holds about 70 times what stays free, and most of it stays.
    assert!((up(&plain) / 2e-4 - 0.912).abs() < 0.01, "{}", up(&plain));
    assert!(up(&iodide) < 0.2 * 2e-4, "{}", up(&iodide));
}

#[test]
fn the_drain_the_scene_and_the_sentence_give_one_share() {
    let (mut bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 KI 0.005mol",
        "add v1 I2 0.0002mol",
        "add v1 hexane 20mL",
        "stir v1",
    ]);
    let said = shares(&events[3]);
    assert_eq!(said.len(), 1);
    assert!(
        shares(&events[4]).is_empty(),
        "a share that stands is said once"
    );
    let scene = kerotakis_core::scene::scene(&bench);
    let drawn = scene.vessels[0]
        .partition
        .iter()
        .find(|row| row.species == "I2")
        .unwrap()
        .fraction_lower;
    let drained = shares(
        &bench
            .step(parse_op("drain v1 v2").unwrap().unwrap())
            .unwrap(),
    );
    assert!((said[0] - drawn).abs() < 0.01);
    assert!((drained[0] - drawn).abs() < 1e-9);
    let below = bench
        .vessel(VesselId(1))
        .unwrap()
        .moles_of(&SpeciesId::new("I2"))
        .0;
    assert!((below / 2e-4 - drawn).abs() < 1e-6);
}

#[test]
fn a_layer_dissolves_the_solid_the_water_could_not() {
    let (bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 I2 0.0002mol",
        "add v1 hexane 20mL",
    ]);
    let solid = |events: &[Event]| {
        events
            .iter()
            .filter_map(|event| match event {
                Event::Dissolved { species, moles, .. } if species.0 == "I2" => Some(moles.0),
                _ => None,
            })
            .sum::<f64>()
    };
    assert!(solid(&events[1]) < 1e-4);
    assert!((solid(&events[1]) + solid(&events[2]) - 2e-4).abs() < 1e-12);
    assert!(!bench.vessels[0]
        .contents
        .iter()
        .any(|p| p.species.0 == "I2" && p.phase == Phase::Solid && p.moles.0 > 1e-12));
}

#[test]
fn iodine_is_violet_in_the_hydrocarbon_and_brown_in_the_water() {
    let (bench, _) = run(&[
        "add v1 water 50mL",
        "add v1 I2 0.0002mol",
        "add v1 hexane 20mL",
    ]);
    let scene = kerotakis_core::scene::scene(&bench);
    let words: Vec<_> = scene.vessels[0]
        .layers
        .iter()
        .map(|layer| layer.colour_word.as_str())
        .collect();
    assert!(words[1].contains("purple"), "{words:?}");
    assert!(words[0].contains("yellow"), "{words:?}");
    // Hexane alone takes iodine up to its measured solubility, 0.88 g/100 mL.
    let (alone, _) = run(&["add v1 hexane 100mL", "add v1 I2 0.01mol"]);
    let dissolved: f64 = alone.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == "I2" && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum();
    assert!(
        (dissolved / (0.880 / 253.81) - 1.0).abs() < 0.01,
        "{dissolved}"
    );
}
