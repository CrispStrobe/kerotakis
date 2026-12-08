//! Sweep 2026-12-02: a hydrate heated past where it loses its water, when
//! the bench cannot take it apart, says so instead of staying unchanged.

use kerotakis_core::melting_range;
use kerotakis_core::species::Phase;
use kerotakis_core::*;

fn vessel_with(key: &str, t_k: f64) -> vessel::Vessel {
    let mut v = vessel::Vessel::new(VesselId(0), "test");
    v.deposit(SpeciesId::new(key), Moles(0.01), Phase::Solid);
    v.temperature = Kelvin(t_k);
    v
}

fn keys(events: &[ops::Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            ops::Event::NotYetModeled {
                reason: Some(reason),
                ..
            } => Some(reason.key.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_hydrate_without_its_anhydrous_salt_is_refused_above_its_dehydration_point() {
    // Gypsum has a reviewed 180 °C, but anhydrous CaSO4 is not a registry
    // species, so the phase route cannot dehydrate it.
    assert!(phase_route::hydrate_pairs()
        .iter()
        .all(|pair| pair.hydrate != "gypsum"));
    assert!(melting_range::unmodelled_dehydrations(&vessel_with("gypsum", 400.0)).is_empty());
    assert_eq!(
        keys(&melting_range::unmodelled_dehydrations(&vessel_with(
            "gypsum", 500.0
        ))),
        vec!["not-modeled.dehydration-anhydrous-missing"]
    );
}

#[test]
fn a_hydrate_without_a_dehydration_temperature_is_refused_above_boiling_water() {
    let key = "cobalt_nitrate_hexahydrate";
    assert!(melting_range::unmodelled_dehydrations(&vessel_with(key, 350.0)).is_empty());
    assert_eq!(
        keys(&melting_range::unmodelled_dehydrations(&vessel_with(
            key, 600.0
        ))),
        vec!["not-modeled.dehydration-temperature-unsourced"]
    );
}

#[test]
fn a_hydrate_the_phase_route_dehydrates_is_not_refused() {
    assert!(melting_range::unmodelled_dehydrations(&vessel_with("chalcanthite", 600.0)).is_empty());
}
