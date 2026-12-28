//! EXP-44 on the bench: mixing heat as a state function, applied only
//! for pairs that were measured.

use kerotakis_core::*;

fn add(bench: &mut Bench, key: &str, moles: f64) -> Vec<Event> {
    bench
        .step(Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new(key),
            moles: Moles(moles),
            at: None,
        })
        .expect("add")
}

#[test]
fn acetone_into_water_warms_the_beaker() {
    let mut bench = Bench::new();
    add(&mut bench, "water", 3.0);
    let t0 = bench.vessel(VesselId(0)).unwrap().temperature.0;
    let events = add(&mut bench, "propanone", 1.0);
    let q = events
        .iter()
        .find_map(|e| match e {
            Event::HeatOfMixing { joules, .. } => Some(*joules),
            _ => None,
        })
        .expect("mixing heat is an event");
    assert!(q > 0.0, "exothermic for the verified pair: {q} J");
    let t1 = bench.vessel(VesselId(0)).unwrap().temperature.0;
    assert!(t1 > t0, "the glass grows warm: {t0} → {t1}");
    assert!(t1 - t0 < 15.0, "and only a little: ΔT = {}", t1 - t0);
}

#[test]
fn the_pour_path_cannot_change_the_answer() {
    // Hᴱ is a state function: one pour or five, same final state.
    let mut one = Bench::new();
    add(&mut one, "water", 3.0);
    add(&mut one, "propanone", 1.0);

    let mut five = Bench::new();
    add(&mut five, "water", 3.0);
    for _ in 0..5 {
        add(&mut five, "propanone", 0.2);
    }
    let t_one = one.vessel(VesselId(0)).unwrap().temperature.0;
    let t_five = five.vessel(VesselId(0)).unwrap().temperature.0;
    assert!(
        (t_one - t_five).abs() < 1e-6,
        "path independence: {t_one} vs {t_five}"
    );
    let h_one = one.vessel(VesselId(0)).unwrap().excess_enthalpy_j;
    let h_five = five.vessel(VesselId(0)).unwrap().excess_enthalpy_j;
    assert!((h_one - h_five).abs() < 1e-6, "stored Hᴱ agrees too");
}

/// Bose's measurements at 25 °C: a quarter ethanol by moles gives off
/// 735 J per mole of mixture, most near one part in six. The group model that
/// was tried first had the wrong sign at the dilute end.
#[test]
fn ethanol_warms_water_by_what_was_measured() {
    let mut bench = Bench::new();
    add(&mut bench, "water", 3.0);
    let events = add(&mut bench, "ethanol", 1.0);
    let q = events
        .iter()
        .find_map(|e| match e {
            Event::HeatOfMixing { joules, .. } => Some(*joules),
            _ => None,
        })
        .expect("a measured pair");
    assert!((2600.0..3000.0).contains(&q), "{q} J from four moles");
}

/// Two solvents that are not water can take heat up: ethyl acetate and
/// ethanol cool on mixing.
#[test]
fn some_pairs_cool() {
    let mut bench = Bench::new();
    add(&mut bench, "ethanol", 1.0);
    let t0 = bench.vessel(VesselId(0)).unwrap().temperature.0;
    add(&mut bench, "ethyl_acetate", 1.0);
    let t1 = bench.vessel(VesselId(0)).unwrap().temperature.0;
    assert!(t1 < t0 - 1.0, "{t0} to {t1}");
}

#[test]
fn layered_liquids_get_no_mixing_heat() {
    let mut bench = Bench::new();
    add(&mut bench, "water", 2.0);
    let events = add(&mut bench, "hexane", 1.0);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::HeatOfMixing { .. })),
        "two phases do not mix, so nothing is released: {events:?}"
    );
}

/// The heat of mixing is a property of a pair, and nothing privileges water:
/// what decides is whether somebody measured these two liquids.
#[test]
fn a_heat_is_known_for_pairs_not_for_water() {
    use kerotakis_core::hmix::verified_pair;
    // Unordered: which one was poured first is not a thermodynamic fact.
    for (a, b) in [
        ("propanone", "water"),
        ("ethanol", "water"),
        ("methanol", "propanone"),
    ] {
        assert!(verified_pair(a, b), "{a} with {b}");
        assert!(verified_pair(b, a), "{b} with {a}");
    }
    assert!(!verified_pair("propanone", "trichloromethane"));
    // Being water is not a qualification on its own.
    assert!(!verified_pair("water", "hexane"));
}

/// A pair is a pair whichever order it was poured in.
///
/// The old code accumulated water in one variable and "the organic" in
/// another, so the two orders travelled different paths to the same
/// answer. They now travel one.
#[test]
fn the_verified_pair_gives_the_same_heat_poured_either_way() {
    let mut water_first = Bench::new();
    add(&mut water_first, "water", 3.0);
    add(&mut water_first, "propanone", 1.0);

    let mut acetone_first = Bench::new();
    add(&mut acetone_first, "propanone", 1.0);
    add(&mut acetone_first, "water", 3.0);

    let a = water_first.vessel(VesselId(0)).unwrap().excess_enthalpy_j;
    let b = acetone_first.vessel(VesselId(0)).unwrap().excess_enthalpy_j;
    assert!(a.abs() > 0.0, "the verified pair computes: {a} J");
    assert!((a - b).abs() < 1e-6, "and by either route: {a} vs {b}");
}

/// Three liquids are put together from their pairs (Kohler's rule). A third
/// liquid must not wipe out the heat of the first two, a trace of it must
/// change next to nothing, and the order of pouring must not matter.
#[test]
fn a_third_liquid_joins_the_pairs() {
    let pour = |order: &[(&str, f64)]| {
        let mut bench = Bench::new();
        for (key, moles) in order {
            add(&mut bench, key, *moles);
        }
        bench.vessel(VesselId(0)).unwrap().excess_enthalpy_j
    };
    let pair = pour(&[("water", 3.0), ("propanone", 1.0)]);
    let trace = pour(&[("water", 3.0), ("propanone", 1.0), ("ethanol", 1e-4)]);
    assert!((pair - trace).abs() < 2.0, "{pair} J against {trace} J");
    let three = pour(&[("water", 3.0), ("propanone", 1.0), ("ethanol", 1.0)]);
    let turned = pour(&[("ethanol", 1.0), ("propanone", 1.0), ("water", 3.0)]);
    assert!(
        (three - turned).abs() < 1e-6,
        "{three} J against {turned} J"
    );
    assert!(
        three < -1000.0,
        "water with two solvents still warms: {three} J"
    );
}

/// The pair of the textbook: neither boils over nor barely warms. Equal moles
/// give off 1.9 kJ a mole of mixture at 25 °C (Hirobe 1926), which is 14 to
/// 18 K for the liquids alone.
#[test]
fn chloroform_and_acetone_grow_hot() {
    let mut bench = Bench::new();
    add(&mut bench, "chloroform", 0.5);
    let t0 = bench.vessel(VesselId(0)).unwrap().temperature.0;
    add(&mut bench, "propanone", 0.5);
    let warmed = bench.vessel(VesselId(0)).unwrap().temperature.0 - t0;
    assert!((14.0..18.0).contains(&warmed), "{warmed} K");
}

/// Ethanol under an oil of cyclohexane and water: the heat of a layer is that
/// of the liquids in it, so a layer on top changes nothing below.
#[test]
fn a_layer_on_top_leaves_the_heat_below_alone() {
    let held = |order: &[(&str, f64)]| {
        let mut bench = Bench::new();
        for (key, moles) in order {
            add(&mut bench, key, *moles);
        }
        bench.vessel(VesselId(0)).unwrap().excess_enthalpy_j
    };
    let below = held(&[("water", 4.0), ("ethanol", 0.3)]);
    let both = held(&[("water", 4.0), ("ethanol", 0.3), ("benzene", 0.5)]);
    assert!((below - both).abs() < 0.02 * below.abs(), "{below} {both}");
}

fn told_of_mixing(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::NotYetModeled {
                reason: Some(reason),
                ..
            } => Some(reason.key.clone()),
            _ => None,
        })
        .filter(|key| key.starts_with("not-modeled.mixing-"))
        .collect()
}

/// A pair without a measurement is said once, and only where there is enough
/// of both to notice.
#[test]
fn a_pair_without_a_measurement_says_so_once() {
    let mut bench = Bench::new();
    let said = [
        told_of_mixing(&add(&mut bench, "hexane", 0.5)),
        told_of_mixing(&add(&mut bench, "ethanol", 0.005)),
    ];
    assert!(said.iter().all(Vec::is_empty), "a trace: {said:?}");
    let events = add(&mut bench, "ethanol", 0.3);
    assert_eq!(told_of_mixing(&events), ["not-modeled.mixing-heat"]);
    let events = add(&mut bench, "ethanol", 0.1);
    assert!(told_of_mixing(&events).is_empty(), "said already");

    let mut bench = Bench::new();
    add(&mut bench, "water", 2.0);
    let events = add(&mut bench, "dmso", 0.5);
    assert_eq!(
        told_of_mixing(&events),
        ["not-modeled.mixing-heat-and-volume"]
    );
}

#[test]
fn a_measured_pair_and_two_layers_have_nothing_to_say() {
    for (one, other) in [("water", "ethanol"), ("water", "hexane")] {
        let mut bench = Bench::new();
        add(&mut bench, one, 2.0);
        let events = add(&mut bench, other, 0.5);
        assert!(told_of_mixing(&events).is_empty(), "{one} {other}");
    }
}

/// The room of acetonitrile in water was measured up to 16 per cent by weight.
#[test]
fn a_mixture_richer_than_any_measured_says_so() {
    for (moles, said) in [
        (0.12, "not-modeled.mixing-heat"),
        (0.5, "not-modeled.mixing-heat-and-rich-volume"),
    ] {
        let mut bench = Bench::new();
        add(&mut bench, "water", 2.0);
        let events = add(&mut bench, "acetonitrile", moles);
        assert_eq!(told_of_mixing(&events), [said], "{moles}");
    }
}
