//! Distillation: one computed equilibrium stage, and its honest limits.
//!
//! The vapour composition is not curated — it comes from the bubble point
//! with full UNIFAC γ(T), which is why distilling brine yields pure water
//! and distilling wine-strength ethanol enriches the receiver, while the
//! azeotrope refuses to enrich at all. Each of those is a computed
//! consequence, and each is checked here.

use kerotakis_core::*;

#[test]
fn additional_solvents_are_computed_not_silently_left_behind() {
    for solvent in ["methanol", "isopropanol"] {
        for scale in [0.01, 1.0, 100.0] {
            let (mut bench, _) = bench_with(&[
                Operator::NewVessel { kind: None },
                Operator::NewVessel { kind: None },
                Operator::Add {
                    vessel: VesselId(1),
                    species: SpeciesId::new("water"),
                    moles: Moles(4.0 * scale),
                    at: None,
                },
                Operator::Add {
                    vessel: VesselId(1),
                    species: SpeciesId::new(solvent),
                    moles: Moles(0.2 * scale),
                    at: None,
                },
            ]);
            let initial_water = moles_in(&bench, 1, "water");
            let initial_solvent = moles_in(&bench, 1, solvent);
            let events = bench
                .step(Operator::Distil {
                    from: VesselId(1),
                    to: VesselId(2),
                    fraction: Some(0.1),
                    energy: None,
                    stages: 1,
                })
                .unwrap();
            let over_water = moles_in(&bench, 2, "water");
            let over_solvent = moles_in(&bench, 2, solvent);
            assert!(over_solvent > 0.0, "{solvent} must join its own vapour");
            assert!(
                over_solvent / (over_water + over_solvent)
                    > initial_solvent / (initial_water + initial_solvent)
            );
            assert!(
                (over_water + over_solvent - 0.1 * (initial_water + initial_solvent)).abs()
                    < 1e-8 * scale
            );
            for (id, initial) in [("water", initial_water), (solvent, initial_solvent)] {
                assert!(
                    (moles_in(&bench, 1, id) + moles_in(&bench, 2, id) - initial).abs()
                        < 1e-8 * scale
                );
            }
            assert!(events.iter().any(
                |event| matches!(event, Event::Distilled { components, model, .. }
                if components.len() == 2 && model.contains("azeotropes") && model.contains("CHRIS"))
            ));
        }
    }
}

#[test]
fn unrepresented_competing_liquid_is_an_atomic_distillation_boundary() {
    // Operators consume canonical registry identifiers, not bottle aliases.
    for solvent in ["glycerol", "NH3"] {
        let (mut bench, _) = bench_with(&[
            Operator::NewVessel { kind: None },
            Operator::NewVessel { kind: None },
            Operator::Add {
                vessel: VesselId(1),
                species: SpeciesId::new("water"),
                moles: Moles(4.0),
                at: None,
            },
            Operator::Add {
                vessel: VesselId(1),
                species: SpeciesId::new(solvent),
                moles: Moles(0.2),
                at: None,
            },
        ]);
        let before = bench.vessels[1].contents.clone();
        let events = bench
            .step(Operator::Distil {
                from: VesselId(1),
                to: VesselId(2),
                fraction: Some(0.1),
                energy: None,
                stages: 1,
            })
            .unwrap();
        assert_eq!(before, bench.vessels[1].contents);
        assert!(bench.vessels[2].contents.is_empty());
        assert!(events.iter().any(
            |event| matches!(event, Event::NotYetModeled { what, .. } if what.contains(solvent))
        ));
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::Distilled { .. })));
    }
}

/// Distil `fraction` of a pot; what came over and between which temperatures,
/// in degrees Celsius.
fn cut(pot: &[(&str, f64)], fraction: f64, stages: u32) -> (Bench, f64, f64) {
    let mut ops = vec![
        Operator::NewVessel { kind: None },
        Operator::NewVessel { kind: None },
    ];
    ops.extend(pot.iter().map(|(key, moles)| Operator::Add {
        vessel: VesselId(1),
        species: SpeciesId::new(key),
        moles: Moles(*moles),
        at: None,
    }));
    ops.push(Operator::Distil {
        from: VesselId(1),
        to: VesselId(2),
        fraction: Some(fraction),
        energy: None,
        stages,
    });
    let (bench, events) = bench_with(&ops);
    let (at, ended) = events
        .iter()
        .find_map(|event| match event {
            Event::Distilled { at, ended, .. } => Some((at.to_celsius(), ended.to_celsius())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{pot:?}: {events:?}"));
    (bench, at, ended)
}

/// Steam carries over what boils far above it: two layers keep one boiling
/// point and one vapour for as long as both are there, whatever their
/// amounts. Lecat found 84.1 °C and 44.4 mole per cent of toluene.
#[test]
fn steam_carries_over_what_does_not_mix_with_water() {
    let share = |bench: &Bench, key: &str| {
        let over = moles_in(bench, 2, key);
        over / (over + moles_in(bench, 2, "water"))
    };
    for (water, toluene) in [(5.0, 1.0), (1.0, 1.0), (1.0, 3.0)] {
        let (bench, at, ended) = cut(&[("water", water), ("toluene", toluene)], 0.1, 1);
        assert!((at - 84.1).abs() < 1.5, "{at}");
        assert!((at - ended).abs() < 0.01, "{at} to {ended}");
        let toluene = share(&bench, "toluene");
        assert!((toluene - 0.444).abs() < 0.03, "{toluene}");
    }
    let (_, at, ended) = cut(&[("water", 5.0), ("toluene", 0.2)], 0.5, 1);
    assert!((at - 84.1).abs() < 1.5 && (ended - 100.0).abs() < 0.1);
}

/// A column takes acetone nearly free of water out of a tenth of it, and
/// 2-propanol no further than its lowest-boiling mixture with water, 68.5
/// mole per cent of it (Lecat).
#[test]
fn a_column_stops_where_vapour_and_liquid_are_alike() {
    let top = |key: &str| {
        let (bench, ..) = cut(&[("water", 9.0), (key, 1.0)], 0.02, 20);
        let over = moles_in(&bench, 2, key);
        over / (over + moles_in(&bench, 2, "water"))
    };
    let (acetone, propanol) = (top("propanone"), top("isopropanol"));
    assert!(acetone > 0.95, "{acetone}");
    assert!((propanol - 0.685).abs() < 0.03, "{propanol}");
}

fn bench_with(ops: &[Operator]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut events = Vec::new();
    for op in ops {
        events.extend(bench.step(op.clone()).expect("operator applies"));
    }
    (bench, events)
}

fn moles_in(bench: &Bench, vessel: usize, key: &str) -> f64 {
    bench.vessels[vessel]
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn distilling_brine_makes_distilled_water() {
    let (bench, events) = bench_with(&[
        Operator::NewVessel { kind: None },
        Operator::NewVessel { kind: None },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("water"),
            moles: Moles(5.0),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("NaCl"),
            moles: Moles(0.5),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Distil {
            from: VesselId(1),
            to: VesselId(2),
            fraction: Some(0.5),
            energy: None,
            stages: 1,
        },
    ]);

    let over = events
        .iter()
        .find_map(|e| match e {
            Event::Distilled { water, ethanol, .. } => Some((water.0, ethanol.0)),
            _ => None,
        })
        .expect("brine distils");
    assert!(over.0 > 0.0, "water came over");
    assert!(over.1 == 0.0, "no ethanol existed to come over");

    // The receiver holds only water; every trace of salt stayed behind.
    let salty_in_receiver: f64 = bench.vessels[2]
        .contents
        .iter()
        .filter(|p| p.species.0 != "water")
        .map(|p| p.moles.0)
        .sum();
    assert!(
        salty_in_receiver == 0.0,
        "distilled water must carry no solutes, found {salty_in_receiver} mol"
    );
}

#[test]
fn dilute_ethanol_uses_the_cleared_high_temperature_range() {
    // Wine-strength: x_ethanol ≈ 0.06 boils above 80 °C. The explicitly
    // licensed high-temperature segment must carry this core operation rather
    // than leaving the charge untouched behind the old fitted-domain refusal.
    let (bench, events) = bench_with(&[
        Operator::NewVessel { kind: None },
        Operator::NewVessel { kind: None },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("water"),
            moles: Moles(9.4),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("ethanol"),
            moles: Moles(0.6),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Distil {
            from: VesselId(1),
            to: VesselId(2),
            fraction: Some(0.01),
            energy: None,
            stages: 1,
        },
    ]);

    let (water_over, ethanol_over, start_c) = events
        .iter()
        .find_map(|event| match event {
            Event::Distilled {
                water, ethanol, at, ..
            } => Some((water.0, ethanol.0, at.to_celsius())),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!(
                "wine-strength charge did not distil: {events:?}; contents: {:?}",
                bench.vessels[1].contents
            )
        });
    assert!(start_c > 80.0 && start_c < 100.0);
    assert!(water_over > 0.0 && ethanol_over > 0.0);
    assert!(ethanol_over / (water_over + ethanol_over) > 0.06);
    assert!((moles_in(&bench, 1, "water") + moles_in(&bench, 2, "water") - 9.4).abs() < 1e-12);
    assert!((moles_in(&bench, 1, "ethanol") + moles_in(&bench, 2, "ethanol") - 0.6).abs() < 1e-12);
}

#[test]
fn the_azeotrope_refuses_to_enrich() {
    // At the azeotrope the vapour is the liquid; the receiver's composition
    // matches the pot and the event says so.
    let (bench, events) = bench_with(&[
        Operator::NewVessel { kind: None },
        Operator::NewVessel { kind: None },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("ethanol"),
            moles: Moles(8.94),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("water"),
            moles: Moles(1.06),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Distil {
            from: VesselId(1),
            to: VesselId(2),
            fraction: Some(0.3),
            energy: None,
            stages: 1,
        },
    ]);

    let azeotropic = events
        .iter()
        .find_map(|e| match e {
            Event::Distilled { azeotropic, .. } => Some(*azeotropic),
            _ => None,
        })
        .expect("the azeotrope still boils");
    assert!(
        azeotropic,
        "x = 0.894 is the azeotrope and must report as one"
    );

    let (w2, e2) = (moles_in(&bench, 2, "water"), moles_in(&bench, 2, "ethanol"));
    let x_receiver = e2 / (w2 + e2);
    assert!(
        (x_receiver - 0.894).abs() < 0.01,
        "azeotropic vapour matches the liquid, got x = {x_receiver:.3}"
    );
}

#[test]
fn distillation_conserves_matter() {
    let (bench, _) = bench_with(&[
        Operator::NewVessel { kind: None },
        Operator::NewVessel { kind: None },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("water"),
            moles: Moles(4.0),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Add {
            vessel: VesselId(1),
            species: SpeciesId::new("ethanol"),
            moles: Moles(1.0),
            at: Some(Kelvin::from_celsius(20.0)),
        },
        Operator::Distil {
            from: VesselId(1),
            to: VesselId(2),
            fraction: Some(0.4),
            energy: None,
            stages: 1,
        },
    ]);
    let w = moles_in(&bench, 1, "water") + moles_in(&bench, 2, "water");
    let e = moles_in(&bench, 1, "ethanol") + moles_in(&bench, 2, "ethanol");
    assert!((w - 4.0).abs() < 1e-9, "water conserved, got {w}");
    assert!((e - 1.0).abs() < 1e-9, "ethanol conserved, got {e}");
}
