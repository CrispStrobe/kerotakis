//! The vessel warms with its contents.
//!
//! A gram of solid in a porcelain crucible: the crucible (25 g, about
//! 21 J/K) holds far more heat than the charge. 3 kJ from a burner warms
//! crucible and charge together by roughly a hundred kelvin; charging the
//! contents alone drove them to the 1500 C flame ceiling (sweep D16).

use kerotakis_core::*;

fn crucible_with(species: &str, moles: f64) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(vec![]);
    bench
        .step_with(
            Operator::NewVessel {
                kind: Some("crucible".into()),
            },
            &mut stack,
            &PermissiveScreen,
        )
        .unwrap();
    bench
        .step_with(
            Operator::Add {
                vessel: VesselId(1),
                species: SpeciesId::new(species),
                moles: Moles(moles),
                at: None,
            },
            &mut stack,
            &PermissiveScreen,
        )
        .unwrap();
    bench
}

#[test]
fn a_small_charge_shares_the_dose_with_its_crucible() {
    let wall = apparatus::vessel_wall("crucible").expect("crucible has a wall");
    assert!((wall.heat_capacity() - 21.25).abs() < 1e-9);
    let mut bench = crucible_with("NaCl", 0.017);
    let before = bench.vessel(VesselId(1)).unwrap().clone();
    let mut stack = SolverStack::new(vec![]);
    let events = bench
        .step_with(
            Operator::Heat {
                vessel: VesselId(1),
                energy: Joules(3000.0),
                source: None,
            },
            &mut stack,
            &PermissiveScreen,
        )
        .unwrap();
    let after = bench.vessel(VesselId(1)).unwrap();
    let t = after.temperature.0;
    assert!(t > 350.0 && t < 500.0, "crucible and charge at {t} K");
    // Energy: contents' integrated Cp plus the wall's rectangle is the dose.
    let total = before.energy_between(before.temperature.0, t)
        + wall.heat_capacity() * (t - before.temperature.0);
    assert!((total - 3000.0).abs() < 1.0, "{total} J");
    assert!(events.iter().any(|e| matches!(e,
        Event::NotYetModeled { reason: Some(p), .. } if p.key == "not-modeled.vessel-wall-heat-capacity")));
}

#[test]
fn a_flame_heated_crucible_levels_off_below_the_flame() {
    let mut bench = crucible_with("NaCl", 0.017);
    let mut stack = SolverStack::new(vec![]);
    bench
        .step_with(
            Operator::Heat {
                vessel: VesselId(1),
                energy: Joules(200_000.0),
                source: None,
            },
            &mut stack,
            &PermissiveScreen,
        )
        .unwrap();
    let t = bench.vessel(VesselId(1)).unwrap().temperature.0;
    let limit = apparatus::vessel_wall("crucible")
        .unwrap()
        .max_heated_k
        .unwrap();
    assert!(t <= limit + 1e-6, "{t} K above the crucible's {limit} K");
    assert!(t < apparatus::BUNSEN_CEILING_K);
}

#[test]
fn split_with_wall_closes_energy_at_a_common_temperature() {
    let mut v = Vessel::new(VesselId(0), "tube");
    v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
    let from = v.temperature.0;
    let (total, wall_j, t) = apparatus::split_with_wall(&v, 8.3, from, 500.0, 2000.0);
    assert!((total - 500.0).abs() < 1e-9);
    assert!((wall_j - 8.3 * (t - from)).abs() < 1e-6);
    assert!((v.energy_between(from, t) + wall_j - 500.0).abs() < 1e-6);
}
