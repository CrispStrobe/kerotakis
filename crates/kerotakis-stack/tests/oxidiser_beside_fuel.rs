//! Potassium chlorate heated WITH a fuel (follow-up to the 2026-12-01
//! sweep, D8).
//!
//! Before: NASA CEA has no KClO3 record, so the Gibbs route declined any
//! charge holding it, and `salt_decomposition` stands down beside a fuel
//! (that is a combustion, not a decomposition). Charcoal or sulfur with
//! chlorate, ignited, therefore did nothing at all and the bench showed
//! only the potassium flame colour; sugar burned in the room's air while
//! the chlorate sat untouched.
//!
//! Now: beside a fuel the Gibbs route takes the chlorate as the products of
//! its cited decomposition row, priced by the row's cited enthalpy, and the
//! curated combustion route releases the chlorate's oxygen before it burns
//! a fuel CEA cannot name. Below the cited onset the Gibbs route says which
//! datum it lacks instead of doing nothing.

use kerotakis_core::vessel::Headspace;
use kerotakis_core::*;

fn mixture(fuel: &str, fuel_moles: f64) -> Bench {
    let mut bench = Bench::new();
    let vessel = &mut bench.vessels[0];
    vessel.headspace = Headspace::Open;
    vessel.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
    vessel.deposit(SpeciesId::new(fuel), Moles(fuel_moles), Phase::Solid);
    bench
}

fn ignite(bench: &mut Bench) -> Vec<Event> {
    let mut stack = kerotakis_stack::standard_stack(vec![]);
    bench
        .step_with(
            Operator::Ignite {
                vessel: VesselId(0),
            },
            &mut stack,
            &PermissiveScreen,
        )
        .expect("ignite")
}

fn consumed(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Consumed { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

fn assert_chlorate_spent(bench: &Bench, events: &[Event], fuel: &str) {
    let v = &bench.vessels[0];
    assert!(
        v.moles_of(&SpeciesId::new("KClO3")).0 < 1e-9,
        "{fuel}: chlorate left: {events:?}"
    );
    assert!(
        (consumed(events, "KClO3") - 0.01).abs() < 1e-9,
        "{fuel}: {events:?}"
    );
    // Potassium and chlorine stay as potassium chloride.
    let kcl = v.moles_of(&SpeciesId::new("KCl")).0;
    assert!((kcl - 0.01).abs() < 1e-6, "{fuel}: KCl {kcl}: {events:?}");
    assert!(
        consumed(events, fuel) > 0.0,
        "{fuel} did not burn: {events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::NotYetModeled { .. })
                && format!("{e:?}").contains("combustion-no-solver")),
        "{fuel}: {events:?}"
    );
}

#[test]
fn chlorate_and_charcoal_burn_through_the_gibbs_route() {
    let mut bench = mixture("C", 0.015);
    let events = ignite(&mut bench);
    assert_chlorate_spent(&bench, &events, "C");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "CO2")),
        "{events:?}"
    );
}

#[test]
fn chlorate_and_sulfur_burn_through_the_gibbs_route() {
    let mut bench = mixture("S", 0.01);
    let events = ignite(&mut bench);
    assert_chlorate_spent(&bench, &events, "S");
}

#[test]
fn chlorate_and_sugar_release_the_chlorate_oxygen_and_burn_the_sugar() {
    let mut bench = mixture("sucrose", 0.001);
    let events = ignite(&mut bench);
    assert_chlorate_spent(&bench, &events, "sucrose");
}

#[test]
fn nitrate_and_sugar_release_nitrate_oxygen_before_the_sugar_burns() {
    let mut bench = Bench::new();
    {
        let vessel = &mut bench.vessels[0];
        vessel.headspace = Headspace::Open;
        vessel.deposit(SpeciesId::new("KNO3"), Moles(0.01), Phase::Solid);
        vessel.deposit(SpeciesId::new("sucrose"), Moles(0.001), Phase::Solid);
    }
    let events = ignite(&mut bench);
    assert!(consumed(&events, "KNO3") > 0.0, "{events:?}");
    assert!(consumed(&events, "sucrose") > 0.0, "{events:?}");
}

#[test]
fn a_spark_in_a_sealed_jar_names_the_missing_local_flame_temperature() {
    let mut bench = Bench::new();
    {
        let vessel = &mut bench.vessels[0];
        vessel.headspace = Headspace::Sealed {
            volume: Liters(0.5),
        };
        vessel.deposit(SpeciesId::new("KClO3"), Moles(0.01), Phase::Solid);
        vessel.deposit(SpeciesId::new("sucrose"), Moles(0.001), Phase::Solid);
        vessel.deposit(SpeciesId::new("O2"), Moles(0.004), Phase::Gas);
        vessel.deposit(SpeciesId::new("N2"), Moles(0.016), Phase::Gas);
        vessel.refresh_pressure();
    }
    let events = ignite(&mut bench);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { reason: Some(r), .. }
                if r.key == "not-modeled.oxidiser-spark-local-temperature"
        )),
        "{events:?}"
    );
    assert!((bench.vessels[0].moles_of(&SpeciesId::new("KClO3")).0 - 0.01).abs() < 1e-12);
}
