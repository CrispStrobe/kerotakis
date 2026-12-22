//! Focused controls for generic apparatus geometry, locality and
//! phase-surface observations (corpus B T2).

use kerotakis_core::apparatus_geometry::{self, ApparatusKind, BoilingRegime, FlameKind};
use kerotakis_core::locality::{self, RegionKind};
use kerotakis_core::{appearance, Event, Moles, Operator, Phase, SpeciesId, Vessel, VesselId};

fn water(ml: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(ml / 18.015), Phase::Liquid);
    v
}

#[test]
fn drop_plume_and_density_streak_are_transient_local_observations() {
    let mut v = water(20.0);
    v.deposit(SpeciesId::new("litmus"), Moles(1e-6), Phase::Aqueous);
    locality::add_drop_plume(&mut v, true);
    let look = appearance::observe(&v);
    assert!(look.words.contains("red cloud"), "{}", look.words);
    locality::advance(&mut v, 30.0);
    assert!(!appearance::observe(&v).words.contains("red cloud"));

    locality::add_density_layer(&mut v, 0.08);
    assert!(appearance::observe(&v)
        .words
        .contains("transparent streaks"));
    locality::clear_transient(&mut v);
    assert!(!appearance::observe(&v)
        .words
        .contains("transparent streaks"));
}

#[test]
fn cool_wall_capture_moves_evolved_water_into_a_conserved_local_region() {
    let mut v = Vessel::new(VesselId(0), "tube");
    v.deposit(SpeciesId::new("chalcanthite"), Moles(0.002), Phase::Solid);
    apparatus_geometry::set_thermal_gradient(&mut v, 650.0, 298.15);
    let mut events = vec![Event::GasEvolved {
        vessel: v.id,
        species: SpeciesId::new("water"),
        moles: Moles(0.01),
    }];
    let id = v.id;
    apparatus_geometry::after_step(
        std::slice::from_mut(&mut v),
        &Operator::Dilute {
            vessel: id,
            volume: kerotakis_core::Liters(0.001),
        },
        &[],
        &mut events,
    );
    let captured: f64 = v
        .local_regions
        .iter()
        .map(|r| r.product_moles("water"))
        .sum();
    let escaped: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { moles, .. } => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!(captured > 0.0, "captured {captured}");
    assert!((captured + escaped - 0.01).abs() < 1e-12);
    assert!(appearance::observe(&v).words.contains("condensed water"));
    let with_region_mass = v.mass().0;
    v.local_regions.clear();
    assert!(with_region_mass > v.mass().0);
}

#[test]
fn inverted_jar_air_retention_water_rise_and_cover_failure_are_geometry_driven() {
    let mut jar = Vessel::new(VesselId(1), "gas_jar");
    assert_eq!(
        jar.geometry.orientation,
        apparatus_geometry::Orientation::Inverted
    );
    jar.headspace = kerotakis_core::Headspace::Sealed {
        volume: kerotakis_core::Liters(0.25),
    };
    for _ in 0..10 {
        jar.deposit(SpeciesId::new("N2"), Moles(8e-4), Phase::Gas);
        jar.deposit(SpeciesId::new("O2"), Moles(2e-4), Phase::Gas);
    }
    let words = appearance::observe(&jar).words;
    assert!(words.contains("open-end-down jar"), "{words}");
    assert!(words.contains("trapped air"), "{words}");

    let mut tube = Vessel::new(VesselId(2), "inverted_tube");
    tube.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
    apparatus_geometry::set_porous_cover(&mut tube, "cardboard", 5.0);
    assert_eq!(tube.geometry.cover.as_ref().unwrap().soak_fraction, 0.0);
    let mut events = Vec::new();
    apparatus_geometry::after_step(
        std::slice::from_mut(&mut tube),
        &Operator::Wait { seconds: 10.0 },
        &[],
        &mut events,
    );
    assert!(appearance::observe(&tube)
        .words
        .contains("soaks through and lets air in"));

    let mut risen = Vessel::new(VesselId(3), "inverted_tube");
    risen.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
    risen.headspace = kerotakis_core::Headspace::Sealed {
        volume: kerotakis_core::Liters(0.06),
    };
    risen.deposit(SpeciesId::new("N2"), Moles(1.9e-3), Phase::Gas);
    risen.pressure = kerotakis_core::Pascal(80_000.0);
    let words = appearance::observe(&risen).words;
    assert!(words.contains("marked at the new level"), "{words}");
}

#[test]
fn state_transitions_cover_boiling_flames_coating_and_surface_state() {
    let mut geometry = apparatus_geometry::VesselGeometry::for_kind("beaker");
    assert_eq!(geometry.boiling_regime, BoilingRegime::None);
    geometry.last_ignition = Some(apparatus_geometry::IgnitionRecord {
        fuel: "sulfur".into(),
        flame: FlameKind::SulfurOxygen,
    });
    geometry.column_bubbles = true;
    geometry.kind = ApparatusKind::Thermometer;
    let mut v = Vessel::new(VesselId(4), "beaker");
    v.geometry = geometry;
    let words = appearance::observe(&v).words;
    assert!(words.contains("brightly"), "{words}");
    assert!(words.contains("bubbles of air"), "{words}");

    let mut zone = water(10.0);
    let before = zone.mass().0;
    locality::add_cool_wall_product(
        &mut zone,
        SpeciesId::new("water"),
        Moles(0.001),
        Phase::Liquid,
    );
    assert!(zone.mass().0 > before);
    assert!(zone
        .local_regions
        .iter()
        .any(|r| r.kind == RegionKind::CoolWall));
}
