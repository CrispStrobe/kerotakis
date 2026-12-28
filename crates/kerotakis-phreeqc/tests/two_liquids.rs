//! A liquid that does not mix with water makes a layer of its own, on top or
//! below, whichever liquid it is; what is dissolved goes where measurements
//! say it goes; and a third liquid that mixes with both brings them together.

#![cfg(feature = "engine")]

use kerotakis_core::layers::layers;
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(lines: &[&str]) -> (Bench, Vec<Vec<Event>>) {
    let mut solvers = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut bench = Bench::new();
    let events = lines
        .iter()
        .map(|line| {
            let op = parse_op(line).unwrap().expect(line);
            bench
                .step_with(op, &mut solvers, &PermissiveScreen)
                .unwrap_or_else(|e| panic!("{line}: {e:?}"))
        })
        .collect();
    (bench, events)
}

fn moles(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn formed(events: &[Event]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::LayersFormed { .. }))
}

fn united(events: &[Event]) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::LayersUnited { .. }))
}

/// The stopcock lets out the denser liquid, and only that.
#[test]
fn a_separating_funnel_gives_the_lower_layer_first() {
    for (key, first_out) in [
        ("toluene", "water"),
        ("cyclohexane", "water"),
        ("chloroform", "chloroform"),
        ("dichloromethane", "dichloromethane"),
    ] {
        let add = format!("add v1 {key} 20mL");
        let (bench, _) = run(&["add v1 water 50mL", &add, "drain v1 v2"]);
        let (above, below) = (&bench.vessels[0], &bench.vessels[1]);
        let other = if first_out == "water" { key } else { "water" };
        assert!(moles(below, first_out) > 0.1, "{key}: nothing came out");
        assert!(moles(above, other) > 0.1, "{key}: nothing stayed");
        let astray = moles(below, other) / moles(above, other);
        assert!(astray < 1e-9, "{key}: {astray} of {other} came out as well");
        let left = moles(above, first_out) / moles(below, first_out);
        assert!(left < 0.05, "{key}: {left} of {first_out} stayed");
        assert!(layers(above).is_none() && layers(below).is_none());
    }
}

/// Water saturated with ether holds some 6 to 7 % of it, and takes that along.
#[test]
fn water_takes_its_share_of_ether_along() {
    let (bench, _) = run(&[
        "add v1 water 100mL",
        "add v1 diethyl_ether 50mL",
        "drain v1 v2",
    ]);
    let grams = moles(&bench.vessels[1], "diethyl_ether") * 74.12;
    assert!((5.5..8.0).contains(&grams), "{grams} g");
}

/// Marden's caffeine: 21 times as much in the same volume of chloroform.
/// Three small portions take out more than one of the same volume.
#[test]
fn chloroform_takes_caffeine_out_of_water() {
    let once = run(&[
        "add v1 water 60mL",
        "add v1 caffeine 0.3g",
        "add v1 chloroform 30mL",
        "drain v1 v2",
    ])
    .0;
    let thrice = run(&[
        "add v1 water 60mL",
        "add v1 caffeine 0.3g",
        "add v1 chloroform 10mL",
        "drain v1 v2",
        "add v1 chloroform 10mL",
        "drain v1 v3",
        "add v1 chloroform 10mL",
        "drain v1 v4",
    ])
    .0;
    let left = |bench: &Bench| moles(&bench.vessels[0], "caffeine") / (0.3 / 194.19);
    let (one, three) = (left(&once), left(&thrice));
    assert!((one - 1.0 / (1.0 + 21.1 / 2.0)).abs() < 0.01, "{one}");
    assert!(three < 0.25 * one, "{three} against {one}");
}

/// Iodine: brown in water, violet below in chloroform. Of toluene no
/// coefficient is on file, and that is said once.
#[test]
fn iodine_goes_into_chloroform_and_its_share_in_toluene_is_not_known() {
    let (bench, _) = run(&[
        "add v1 water 50mL",
        "add v1 I2 0.03g",
        "add v1 chloroform 20mL",
    ]);
    let look = appearance::observe(&bench.vessels[0]);
    assert!(
        look.words.contains("chloroform layer below is") && look.words.contains("purple"),
        "{}",
        look.words
    );
    let (_, events) = run(&[
        "add v1 water 50mL",
        "add v1 I2 0.01g",
        "add v1 toluene 20mL",
        "stir v1",
        "add v1 water 10mL",
    ]);
    let said = events
        .iter()
        .flatten()
        .filter(|e| format!("{e:?}").contains("unknown-share-between-layers"))
        .count();
    assert_eq!(said, 1);
}

/// Ethanol makes one liquid of ethyl acetate and water, and more water parts
/// them again.
#[test]
fn ethanol_brings_two_layers_together_and_water_parts_them() {
    let (_, events) = run(&[
        "add v1 water 50mL",
        "add v1 ethyl_acetate 40mL",
        "add v1 ethanol 5mL",
        "add v1 ethanol 40mL",
        "add v1 water 100mL",
    ]);
    assert!(formed(&events[1]));
    assert!(!formed(&events[2]) && !united(&events[2]));
    assert!(united(&events[3]), "{:?}", events[3]);
    assert!(formed(&events[4]), "{:?}", events[4]);
}

/// Pouring one layer away is not mixing.
#[test]
fn a_layer_that_is_gone_has_not_mixed() {
    let (_, events) = run(&["add v1 water 50mL", "add v1 toluene 20mL", "drain v1 v2"]);
    assert!(!events.iter().any(|step| united(step)));
}

/// The picture has both layers, the lower first, and together they are the
/// liquid.
#[test]
fn the_picture_stacks_them_by_density() {
    for (key, bottom) in [("toluene", "water"), ("chloroform", "chloroform")] {
        let add = format!("add v1 {key} 20mL");
        let (bench, _) = run(&["add v1 water 50mL", &add]);
        let scene = scene::scene(&bench);
        let vessel = &scene.vessels[0];
        assert_eq!(vessel.layers.len(), 2, "{key}");
        assert_eq!(vessel.layers[0].species, bottom, "{key}");
        let sum: f64 = vessel.layers.iter().map(|l| l.volume_l).sum();
        assert!((sum - 0.070).abs() < 0.001, "{key}: {sum} L");
    }
}

fn gone(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

/// Toluene boils at 110.6 °C and water at 100; side by side they boil below
/// either (84.1 °C and 55.6 % water measured), and both go over as long as both are there.
#[test]
fn toluene_and_water_boil_below_either() {
    let (bench, said) = run(&[
        "add v1 water 50mL",
        "add v1 toluene 50mL",
        "heat v1 25kJ",
        "heat v1 10kJ",
    ]);
    let celsius = bench.vessels[0].temperature.to_celsius();
    assert!((celsius - 84.1).abs() < 0.4, "{celsius}");
    let (water, toluene) = (gone(&said[3], "water"), gone(&said[3], "toluene"));
    assert!(water > 0.05 && toluene > 0.05, "{water} {toluene}");
    let share = water / (water + toluene);
    assert!((share - 0.556).abs() < 0.02, "{share} of water");
}

/// Spirit boils between its two liquids and ever hotter as the alcohol
/// leaves it. The heat is spent on vapour, so nothing is left unexplained.
#[test]
fn spirit_boils_hotter_as_it_weakens() {
    let (bench, said) = run(&[
        "add v1 water 80g",
        "add v1 ethanol 40g",
        "heat v1 40kJ",
        "heat v1 20kJ",
        "heat v1 20kJ",
        "heat v1 20kJ",
    ]);
    let ratios: Vec<f64> = said[2..]
        .iter()
        .map(|events| gone(events, "ethanol") / gone(events, "water"))
        .collect();
    assert!(
        ratios.windows(2).all(|pair| pair[1] < pair[0]),
        "{ratios:?}"
    );
    let celsius = bench.vessels[0].temperature.to_celsius();
    assert!(celsius > 85.0 && celsius < 100.0, "{celsius}");
    let excused = said[2..].iter().flatten().any(|event| {
        matches!(event, Event::NotYetModeled { what, .. } if what.contains("reaction heat"))
    });
    assert!(!excused);
}

/// Half a mole of acid with half a mole of water: what the table of 1929 gives
/// off or takes up, whichever is poured first, and in one go or in two.
#[test]
fn acids_warm_or_cool_water_as_measured() {
    for (key, evolved_j) in [
        ("formic_acid", 725.0),
        ("CH3COOH", -305.0),
        ("propanoic_acid", -1225.0),
        ("butanoic_acid", -920.0),
    ] {
        let acid = format!("add v1 {key} 0.5mol");
        let first = run(&[&acid, "add v1 water 0.5mol"]).0;
        let v = first.vessel(VesselId(0)).unwrap();
        let warmed = v.temperature.0 - Kelvin::STANDARD.0;
        let expected = evolved_j / v.heat_capacity();
        assert!(
            (warmed / expected - 1.0).abs() < 0.05,
            "{key}: {warmed} K against {expected} K"
        );
        for other in [
            run(&["add v1 water 0.5mol", &acid]).0,
            run(&[
                "add v1 water 0.3mol",
                &format!("add v1 {key} 0.2mol"),
                &format!("add v1 {key} 0.3mol"),
                "add v1 water 0.2mol",
            ])
            .0,
        ] {
            let t = other.vessel(VesselId(0)).unwrap().temperature.0;
            assert!((t - v.temperature.0).abs() < 0.02, "{key}: {t}");
        }
    }
}
