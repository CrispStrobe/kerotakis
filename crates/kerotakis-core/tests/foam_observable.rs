use kerotakis_core::foam;
use kerotakis_core::material::MaterialBasis;
use kerotakis_core::ops::Event;
use kerotakis_core::script::parse_op;
use kerotakis_core::vessel::{UnresolvedMaterialPortion, Vessel, VesselId};
use kerotakis_core::Bench;

fn household_foam_after(catalyst: &str, seconds: f64) -> (f64, f64, f64) {
    let mut bench = Bench::new();
    for command in [
        "add v1 Wasserstoffperoxid_3% 100mL".to_string(),
        "add v1 Spülmittel 10mL".to_string(),
        format!("add v1 {catalyst}"),
    ] {
        bench
            .step(parse_op(&command).unwrap().unwrap())
            .unwrap_or_else(|error| panic!("{command}: {error}"));
    }
    let command = format!("stir v1 500rpm {seconds}s");
    let events = bench
        .step(parse_op(&command).unwrap().unwrap())
        .unwrap_or_else(|error| panic!("{command}: {error}"));
    let oxygen = events
        .iter()
        .filter_map(|event| match event {
            Event::GasProduced { species, moles, .. } if species.0 == "O2" => Some(moles.0),
            _ => None,
        })
        .sum();
    let (foam, overflow) = events
        .iter()
        .rev()
        .find_map(|event| match event {
            Event::FoamChanged {
                volume_liters,
                overflow_liters,
                ..
            } => Some((*volume_liters, *overflow_liters)),
            _ => None,
        })
        .unwrap_or_default();
    (oxygen, foam, overflow)
}

#[test]
fn no_soap_control_cannot_make_persistent_foam() {
    let mut vessel = Vessel::new(VesselId(0), "beaker");
    assert!(foam::advance(&mut vessel, 1.0, 0.01).is_none());
    assert_eq!(vessel.foam.volume_liters, 0.0);
}

fn dish_soap() -> UnresolvedMaterialPortion {
    UnresolvedMaterialPortion {
        material: "dish_soap".to_string(),
        recipe_id: "household/dish-soap-surrogate".to_string(),
        recipe_version: 1,
        basis: MaterialBasis::MassFraction,
        amount: 0.4,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
        enzyme_hydrolysis: None,
    }
}

#[test]
fn declared_dish_soap_role_maps_gas_to_bounded_foam_and_decay() {
    let mut vessel = Vessel::new(VesselId(0), "beaker");
    vessel.unresolved_materials.push(dish_soap());
    let first = foam::advance(&mut vessel, 0.0, 0.01).expect("foam target");
    assert!(first.volume_liters > 0.2);
    let decayed = foam::advance(&mut vessel, 180.0, 0.0).expect("decayed foam");
    assert!((decayed.volume_liters / first.volume_liters - 0.5).abs() < 1e-12);
}

#[test]
fn peroxide_yeast_and_soap_react_during_stirring_and_overflow() {
    let mut bench = Bench::new();
    for command in [
        "add v1 Wasserstoffperoxid_3% 100mL",
        "add v1 Spülmittel 10mL",
        "add v1 Hefe 1g",
    ] {
        let op = parse_op(command)
            .unwrap_or_else(|error| panic!("{command}: {error}"))
            .expect("operator");
        bench.step(op).expect("material addition");
    }
    let before = bench.vessels[0].temperature;
    let events = bench
        .step(parse_op("stir v1 500rpm 1s").unwrap().unwrap())
        .expect("timed stirring");
    assert!(events.iter().any(|event| matches!(
        event,
        Event::GasProduced { species, moles, .. }
            if species.0 == "O2" && moles.0 > 0.0
    )));
    assert!(events.iter().any(
        |event| matches!(event, Event::ReactionHeatReleased { energy_j, .. } if *energy_j > 0.0)
    ));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::FoamChanged {
            volume_liters,
            overflow_liters,
            subsiding: false,
            ..
        } if *volume_liters > 0.0 && *overflow_liters > 0.0
    )));
    assert!(bench.vessels[0].temperature.0 > before.0);
}

#[test]
fn potassium_iodide_is_a_retained_catalyst_that_makes_visible_foam() {
    let mut bench = Bench::new();
    for command in [
        "add v1 Wasserstoffperoxid_3% 100mL",
        "add v1 Spülmittel 10mL",
        "add v1 KI 1g",
    ] {
        let events = bench
            .step(parse_op(command).unwrap().unwrap())
            .unwrap_or_else(|error| panic!("{command}: {error}"));
        assert!(!events.iter().any(|event| matches!(
            event,
            Event::NotYetModeled { what, .. } if what.contains("potassium iodide")
        )));
    }
    let iodide_before = bench.vessels[0]
        .moles_of(&kerotakis_core::SpeciesId::new("KI"))
        .0;
    assert!(bench.vessels[0].contents.iter().any(|portion| {
        portion.species.0 == "KI" && portion.phase == kerotakis_core::Phase::Aqueous
    }));
    assert!(!bench.vessels[0].contents.iter().any(|portion| {
        portion.species.0 == "KI" && portion.phase == kerotakis_core::Phase::Solid
    }));
    let events = bench
        // Liebhafsky & Mohammad's k0 (0.0115 L/mol/s) makes 3 % peroxide
        // with 1 g KI foam over minutes, not seconds.
        .step(parse_op("stir v1 500rpm 300s").unwrap().unwrap())
        .expect("iodide-catalysed stirring interval");

    assert!(events.iter().any(|event| matches!(
        event,
        Event::Reacted {
            reaction,
            catalyst: Some(catalyst),
            ..
        } if reaction == "peroxide-decomposition" && catalyst == "potassium iodide"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::FoamChanged {
            height_cm,
            overflow_liters,
            ..
        } if *height_cm > 0.0 && *overflow_liters > 0.0
    )));
    let iodide_after = bench.vessels[0]
        .moles_of(&kerotakis_core::SpeciesId::new("KI"))
        .0;
    assert!((iodide_after - iodide_before).abs() < 1e-12);
}

#[test]
fn potassium_iodide_dissolves_even_when_it_is_added_before_the_liquid() {
    let mut bench = Bench::new();
    bench
        .step(parse_op("add v1 KI 1g").unwrap().unwrap())
        .unwrap();
    let before = bench.vessels[0]
        .moles_of(&kerotakis_core::SpeciesId::new("KI"))
        .0;
    let events = bench
        .step(parse_op("add v1 water 100mL").unwrap().unwrap())
        .unwrap();
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Dissolved { species, moles, .. }
            if species.0 == "KI" && (moles.0 - before).abs() < 1e-12
    )));
    assert!(bench.vessels[0].contents.iter().any(
        |portion| portion.species.0 == "KI" && portion.phase == kerotakis_core::Phase::Aqueous
    ));
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::NotYetModeled { what, .. } if what.contains("potassium iodide")
    )));
    assert!(
        (bench.vessels[0]
            .moles_of(&kerotakis_core::SpeciesId::new("KI"))
            .0
            - before)
            .abs()
            < 1e-12
    );
}

#[test]
fn more_potassium_iodide_makes_more_oxygen_and_foam_on_the_same_clock() {
    // Minutes, not seconds, at the measured k0 (see the test above).
    let low = household_foam_after("KI 0.25g", 300.0);
    let high = household_foam_after("KI 1g", 300.0);
    assert!(
        high.0 > low.0 * 2.0,
        "oxygen must respond to KI dose: low={low:?}, high={high:?}"
    );
    assert!(
        high.1 > low.1 * 2.0,
        "foam must inherit the chemistry ordering: low={low:?}, high={high:?}"
    );
    assert!(
        high.2 > low.2,
        "overflow must be dose-responsive: low={low:?}, high={high:?}"
    );
}

#[test]
fn more_yeast_makes_more_oxygen_and_foam_on_the_same_clock() {
    // The catalase path is deliberately spectacular at household doses. A
    // millisecond initial interval preserves the causal dose comparison before
    // both vessels run into the same finite-peroxide ceiling, while keeping
    // both GasProduced events above the observable-event floor.
    let low = household_foam_after("Hefe 0.25g", 0.001);
    let high = household_foam_after("Hefe 1g", 0.001);
    assert!(
        high.0 > low.0 * 2.0,
        "oxygen must respond to yeast loading: low={low:?}, high={high:?}"
    );
    assert!(
        high.1 > low.1 * 2.0,
        "foam must inherit the chemistry ordering: low={low:?}, high={high:?}"
    );
    // This initial interval intentionally ends before either vessel reaches
    // the rim. Overflow is therefore zero for both doses; the one-second
    // integration test above separately proves that the resulting foam really
    // does overflow the beaker.
    assert_eq!(low.2, 0.0, "low dose must still be below the rim: {low:?}");
    assert_eq!(
        high.2, 0.0,
        "high dose must still be below the rim: {high:?}"
    );
}

#[test]
fn fresh_yeast_is_immediately_available_while_dry_yeast_hydrates() {
    // 3.333 g fresh yeast carries the same modeled dry solids and catalase as
    // 1 g dry yeast. Only the fresh form arrives already hydrated.
    let dry = household_foam_after("Trockenhefe 1g", 0.0001);
    let fresh = household_foam_after("Frischhefe 3.333333g", 0.0001);
    assert!(
        fresh.0 > dry.0 * 10.0,
        "initial oxygen must distinguish hydrated fresh yeast: dry={dry:?}, fresh={fresh:?}"
    );
    assert!(fresh.1 > dry.1 * 10.0);
}

#[test]
fn one_stir_has_one_final_foam_reading_above_the_entire_liquid() {
    // At this fill the unresolved part of the dish soap occupies a
    // substantial share of the remaining room. The old event ignored it.
    let mut bench = Bench::new();
    for command in ["add v1 water 316mL", "add v1 dish_soap 10mL"] {
        bench.step(parse_op(command).unwrap().unwrap()).unwrap();
    }
    let events = bench
        .step(parse_op("stir v1 500rpm 10s").unwrap().unwrap())
        .unwrap();
    let mut readings = events.iter().filter_map(|event| match event {
        Event::FoamChanged {
            volume_liters,
            height_cm,
            overflow_liters,
            ..
        } => Some((*volume_liters, *height_cm, *overflow_liters)),
        _ => None,
    });
    let event = readings.next().expect("final foam event");
    assert!(readings.next().is_none(), "no intermediate head");
    let vessel = &bench.vessels[0];
    let scene = kerotakis_core::scene_vessel(vessel);
    let liquid_l = scene.liquid.unwrap().volume_l;
    let foam = scene.foam.unwrap();
    assert!(liquid_l > vessel.liquid_volume().0);
    assert_eq!(
        event,
        (foam.volume_liters, foam.height_cm, foam.overflow_liters)
    );
    let room = 0.330 - liquid_l;
    assert!(room > 0.0 && foam.volume_liters > room);
    assert!((foam.volume_liters - foam.overflow_liters - room).abs() < 1e-12);
    assert!((foam.height_cm - room * 1000.0 / 36.0).abs() < 1e-12);
}

#[test]
fn entraining_air_does_not_destroy_reaction_foam_and_replaces_a_skimmed_head() {
    let mut bench = Bench::new();
    for command in ["add v1 water 100mL", "add v1 dish_soap 10mL"] {
        bench.step(parse_op(command).unwrap().unwrap()).unwrap();
    }
    let vessel = &mut bench.vessels[0];
    let head = foam::advance(vessel, 0.0, 0.02).unwrap();
    assert!(head.overflow_liters > 0.0);
    let stirred = foam::agitate_air(vessel, 10.0).unwrap();
    assert_eq!(stirred, head);
    bench.step(parse_op("skim v1").unwrap().unwrap()).unwrap();
    let vessel = &mut bench.vessels[0];
    assert!(vessel.foam.removed_with_spoon);
    let fresh = foam::agitate_air(vessel, 10.0).unwrap();
    assert!(fresh.volume_liters > 0.0);
    assert!(!vessel.foam.removed_with_spoon);
}

#[test]
fn bulk_withdrawals_take_their_share_of_the_head_only_after_acceptance() {
    use kerotakis_core::authority::SpillDestination;
    use kerotakis_core::{scene_vessel, Operator};

    let mut batch = Bench::new();
    for line in ["add v1 water 100mL", "add v1 dish_soap 10mL", "new beaker"] {
        batch.step(parse_op(line).unwrap().unwrap()).unwrap();
    }
    let head = foam::advance(&mut batch.vessels[0], 0.0, 0.02).unwrap();
    assert!(head.overflow_liters > 0.0);
    let from = VesselId(0);
    let to = VesselId(1);
    let destination = SpillDestination::Bench {
        zone: "left".into(),
    };
    let spill = |fraction| Operator::Spill {
        from,
        destination: destination.clone(),
        fraction,
        replay_seed: 7,
    };

    let gas_ratio = head.trapped_gas_liters / head.volume_liters;
    let support = scene_vessel(&batch.vessels[0]).liquid.unwrap().volume_l;
    let film = head.volume_liters - head.trapped_gas_liters;
    let inside = head.volume_liters - head.overflow_liters;
    let standing = inside.min(support * head.volume_liters / film);
    assert!(standing > 0.0);
    for fraction in [0.0, 0.25, 1.0] {
        for op in [spill(fraction), Operator::Decant { from, to, fraction }] {
            let mut bench = batch.clone();
            let pour = matches!(&op, Operator::Decant { .. });
            let events = bench.step(op).unwrap();
            let source = &bench.vessels[0];
            // Only an intact wet head can cling to a wall or ride a stream.
            // A spill destroys all withdrawn films as before.
            let wet = if pour { standing * fraction } else { 0.0 };
            let pinned = 0.20 * wet * (1.0 - fraction);
            let left = head.volume_liters * (1.0 - fraction) + pinned;
            assert!((source.foam.volume_liters - left).abs() < 1e-12);
            let trapped = head.trapped_gas_liters * left / head.volume_liters;
            assert!((source.foam.trapped_gas_liters - trapped).abs() < 1e-12);
            assert_eq!(scene_vessel(source).foam.is_some(), left > 0.0);
            let receiver = &bench.vessels[1];
            let arrived = 0.75 * (wet - pinned);
            assert_eq!(scene_vessel(receiver).foam.is_some(), arrived > 0.0);
            assert!((receiver.foam.volume_liters - arrived).abs() < 1e-12);
            assert!((receiver.foam.trapped_gas_liters - arrived * gas_ratio).abs() < 1e-12);
            let readings = events.iter().filter(
                |event| matches!(event, Event::FoamChanged { vessel, .. } if *vessel == to),
            );
            assert_eq!(readings.count(), usize::from(arrived > 0.0));
        }
    }

    let mut refused = batch.clone();
    let before = refused.vessels[0].foam.clone();
    assert!(refused.step(spill(1.1)).is_err());
    assert_eq!(refused.vessels[0].foam, before);

    for op in [
        Operator::Discard { vessel: from },
        Operator::Filter { from, to },
        Operator::Impact {
            vessel: from,
            impulse_ns: 2.0,
            destination_if_broken: destination,
            replay_seed: 42,
        },
    ] {
        let mut bench = batch.clone();
        bench.step(op).unwrap();
        assert_eq!(bench.vessels[0].foam, Default::default());
        assert!(scene_vessel(&bench.vessels[0]).foam.is_none());
    }
}

fn wet_batch() -> Bench {
    let mut bench = Bench::new();
    for command in [
        "add v1 water 100mL",
        "add v1 dish_soap 10mL",
        "stir v1 500rpm 10s",
        "new beaker",
        "new beaker",
    ] {
        bench.step(parse_op(command).unwrap().unwrap()).unwrap();
    }
    assert!(bench.vessels[0].foam.trapped_gas_liters > 0.0);
    bench
}

#[test]
fn repeated_pours_and_mix_conserve_liquid_and_drain_the_surviving_films() {
    use kerotakis_core::Operator;

    let mut bench = wet_batch();
    let water = bench.vessels[0].reference_liquid_volume().0;
    let gas = bench.vessels[0].foam.trapped_gas_liters;
    let a = VesselId(0);
    let b = VesselId(1);
    let into = VesselId(2);
    let pour = Operator::Decant {
        from: a,
        to: b,
        fraction: 0.5,
    };
    let combine = Operator::Mix {
        a,
        b,
        into,
        fraction_a: 1.0,
        fraction_b: 1.0,
    };
    let run = |bench: &mut Bench| {
        bench.step(pour.clone()).unwrap();
        bench.step(pour.clone()).unwrap();
        let held = gas * 0.55 * 0.55;
        let caught = 0.75 * (gas - held);
        assert!((bench.vessels[0].foam.trapped_gas_liters - held).abs() < 1e-12);
        assert!((bench.vessels[1].foam.trapped_gas_liters - caught).abs() < 1e-12);
        bench.step(combine.clone()).unwrap();
        for src in &bench.vessels[..2] {
            assert_eq!(src.foam, Default::default());
            assert_eq!(src.reference_liquid_volume().0, 0.0);
        }
        let dst = &bench.vessels[2];
        assert!((dst.reference_liquid_volume().0 - water).abs() < 1e-12);
        let survived = 0.75 * (held + caught);
        assert!((dst.foam.trapped_gas_liters - survived).abs() < 1e-12);
        bench.step(Operator::Wait { seconds: 180.0 }).unwrap();
        let drained = &bench.vessels[2].foam;
        assert!((drained.trapped_gas_liters - survived * 0.5).abs() < 1e-12);
        assert!(drained.peak_volume_liters > drained.volume_liters);
    };
    run(&mut bench);
    let mut replay = wet_batch();
    run(&mut replay);
    assert_eq!(bench.vessels[2].foam, replay.vessels[2].foam);
}

#[test]
fn a_full_receiver_sheds_the_surviving_head_and_a_veto_moves_nothing() {
    use kerotakis_core::{scene_vessel, MixingEquilibrator, Operator, SafetyScreen, SafetyVerdict};

    struct Refuse;
    impl SafetyScreen for Refuse {
        fn assess(&self, _: &Vessel) -> SafetyVerdict {
            SafetyVerdict::Veto {
                reason: "transfer test".into(),
            }
        }
    }

    let mut bench = wet_batch();
    bench
        .step(parse_op("add v2 water 300mL").unwrap().unwrap())
        .unwrap();
    let before = bench.vessels[0].foam.clone();
    let pour = Operator::Decant {
        from: VesselId(0),
        to: VesselId(1),
        fraction: 1.0,
    };
    let events = bench
        .step_with(pour.clone(), &mut MixingEquilibrator, &Refuse)
        .unwrap();
    assert!(events.iter().any(|e| matches!(e, Event::SafetyVeto { .. })));
    assert_eq!(bench.vessels[0].foam, before);
    assert_eq!(bench.vessels[1].foam, Default::default());
    bench.step(pour.clone()).unwrap();
    let arrived = scene_vessel(&bench.vessels[1]).foam.unwrap();
    assert!((arrived.trapped_gas_liters - 0.75 * before.trapped_gas_liters).abs() < 1e-12);
    assert_eq!(arrived.height_cm, 0.0);
    assert_eq!(arrived.overflow_liters, arrived.volume_liters);

    // Repeating the operation on the now-empty source cannot duplicate a head.
    let first = bench.vessels[1].foam.clone();
    let events = bench.step(pour).unwrap();
    assert_eq!(bench.vessels[1].foam, first);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::FoamChanged { .. })));
}

#[test]
fn foam_cannot_exit_a_closed_mouth_or_claim_the_overfilled_liquid() {
    use kerotakis_core::vessel::MouthClosure;
    use kerotakis_core::{scene_vessel, Headspace, Liters, Moles, Pascal, Phase, SpeciesId};

    let mut v = Vessel::new(VesselId(0), "tube");
    v.deposit(SpeciesId::new("water"), Moles(2.0), Phase::Liquid);
    v.foam.trapped_gas_liters = 0.009;
    v.foam.volume_liters = 0.010;
    let open = scene_vessel(&v).foam.unwrap();
    assert_eq!(open.height_cm, 0.0);
    assert_eq!(open.overflow_liters, open.volume_liters);
    for boundary in [
        Headspace::Sealed {
            volume: Liters(0.01),
        },
        Headspace::PressureControlled {
            pressure: Pascal(101_325.0),
            volume: Liters(0.01),
        },
        Headspace::Swept {
            pressure: Pascal(101_325.0),
        },
    ] {
        v.headspace = boundary;
        let scene = scene_vessel(&v);
        assert_eq!(scene.foam.unwrap().overflow_liters, 0.0);
        assert!(!scene.words.contains("spilling over"));
    }
    v.headspace = Headspace::Open;
    for closure in [MouthClosure::Stopper, MouthClosure::CottonPlug] {
        v.closure = closure;
        assert_eq!(scene_vessel(&v).foam.unwrap().overflow_liters, 0.0);
    }
}

#[test]
fn the_same_peroxide_reaction_in_two_flasks_changes_shape_not_yield() {
    let run = |kind: &str| {
        let mut bench = Bench::new();
        let create = format!("new {kind}");
        for command in [
            create.as_str(),
            "add v2 Wasserstoffperoxid_3% 100mL",
            "add v2 Spülmittel 10mL",
            "add v2 Hefe 1g",
        ] {
            bench.step(parse_op(command).unwrap().unwrap()).unwrap();
        }
        let events = bench
            .step(parse_op("stir v2 500rpm 1s").unwrap().unwrap())
            .unwrap();
        let scene = kerotakis_core::scene_vessel(&bench.vessels[1]);
        let head = scene.foam.unwrap();
        assert!(head.overflow_liters > 0.0);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::FoamChanged { height_cm, overflow_liters, .. }
                if *height_cm == head.height_cm && *overflow_liters == head.overflow_liters
        )));
        head
    };
    let narrow = run("flask");
    let wide = run("wide_flask");
    assert!((narrow.trapped_gas_liters - wide.trapped_gas_liters).abs() < 1e-10);
    assert!((narrow.volume_liters - wide.volume_liters).abs() < 1e-10);
    assert!((narrow.overflow_liters - wide.overflow_liters).abs() < 1e-10);
    assert!(narrow.height_cm > wide.height_cm);
}

#[test]
fn liquid_layers_under_foam_sum_to_the_volume_that_sets_the_head() {
    use kerotakis_core::{scene_vessel, Moles, Phase, SpeciesId};

    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
    v.deposit(SpeciesId::new("hexane"), Moles(0.5), Phase::Liquid);
    v.unresolved_materials.push(dish_soap());
    let event = foam::advance(&mut v, 0.0, 0.01).unwrap();
    let scene = scene_vessel(&v);
    assert_eq!(scene.layers.len(), 2);
    let total_l: f64 = scene.layers.iter().map(|layer| layer.volume_l).sum();
    assert!((total_l - scene.liquid.unwrap().volume_l).abs() < 1e-12);
    assert!(event.overflow_liters > 0.0);
    assert!((event.volume_liters - event.overflow_liters + total_l - 0.330).abs() < 1e-12);
    assert_eq!(event.height_cm, scene.foam.unwrap().height_cm);
}

#[test]
fn paired_starter_keeps_the_same_dose_and_clock_after_removing_the_beaker() {
    let mut bench = Bench::new();
    let mut play = |command: &str| {
        bench
            .step(parse_op(command).unwrap().unwrap())
            .unwrap_or_else(|error| panic!("{command}: {error}"))
    };
    for command in ["new flask", "new wide_flask", "remove v1"] {
        play(command);
    }
    let starters: serde_json::Value =
        serde_json::from_str(include_str!("../../../web/app/src/lib/starters.json")).unwrap();
    let lines = starters
        .as_array()
        .unwrap()
        .iter()
        .find(|starter| starter["id"] == "toothpaste")
        .unwrap()["lines"]
        .as_array()
        .unwrap();
    for line in lines {
        for target in ["v2", "v3"] {
            play(&line.as_str().unwrap().replacen("v1", target, 1));
        }
        play("wait 1s");
    }
    let draining = play("wait 1s");
    for id in [VesselId(1), VesselId(2)] {
        assert!(draining.iter().any(|event| matches!(
            event,
            Event::FoamChanged { vessel, overflow_liters, subsiding: true, .. }
                if *vessel == id && *overflow_liters > 0.0
        )));
    }
    for _ in 2..10 {
        play("wait 1s");
    }
    let head = |id| {
        kerotakis_core::scene_vessel(bench.vessel(VesselId(id)).unwrap())
            .foam
            .expect("yeast and peroxide in soapy water")
    };
    let (narrow, wide) = (head(1), head(2));
    assert!(narrow.overflow_liters > 0.0);
    assert!((narrow.volume_liters - wide.volume_liters).abs() < 1e-10);
    assert!((narrow.overflow_liters - wide.overflow_liters).abs() < 1e-10);
    assert!(narrow.height_cm > wide.height_cm);
}

#[test]
fn sized_flasks_replay_the_same_starter_with_different_room_for_foam() {
    let mut bench = Bench::new();
    for line in [
        "new flask_18_30_45",
        "new flask_18_30_45_500_200",
        "remove v1",
        "add v2 hydrogen_peroxide_3_percent 100mL",
        "add v3 hydrogen_peroxide_3_percent 100mL",
        "add v2 dish_soap 10mL",
        "add v3 dish_soap 10mL",
        "add v2 dry_yeast 2g",
        "add v3 dry_yeast 2g",
        "wait 1s",
    ] {
        bench.step(parse_op(line).unwrap().unwrap()).unwrap();
    }
    let restored: Bench = serde_json::from_slice(&serde_json::to_vec(&bench).unwrap()).unwrap();
    let scene = |id| kerotakis_core::scene_vessel(restored.vessel(VesselId(id)).unwrap());
    let small = scene(1);
    let large = scene(2);
    assert_eq!(large.label, "flask_18_30_45_500_200");
    let a = small.foam.unwrap();
    let b = large.foam.unwrap();
    assert!(a.overflow_liters > b.overflow_liters);
    for (head, liquid, capacity) in [
        (a, small.liquid.unwrap(), 0.25),
        (b, large.liquid.unwrap(), 0.50),
    ] {
        let expected = (liquid.volume_l + head.volume_liters - capacity).max(0.0);
        assert!((head.overflow_liters - expected).abs() < 1e-9);
    }
}

#[test]
fn continuous_foam_matches_the_inspector_across_step_sizes_and_pulses() {
    let rows: Vec<[f64; 4]> =
        serde_json::from_str(include_str!("../../../web/app/src/lib/foamSurvival.json")).unwrap();
    let run = |initial: f64, added: f64, seconds: f64, steps: usize, kelvin: f64| {
        let mut v = Vessel::new(VesselId(0), "beaker");
        v.temperature.0 = kelvin;
        v.unresolved_materials.push(dish_soap());
        v.foam.trapped_gas_liters = initial / 1000.0;
        for _ in 0..steps {
            foam::advance(
                &mut v,
                seconds / steps as f64,
                added / (1000.0 * 24.465 * 0.85 * steps as f64),
            )
            .unwrap();
        }
        v.foam.trapped_gas_liters * 1000.0
    };
    for [initial, added, seconds, expected] in rows {
        for steps in [1, 60] {
            let measured = run(initial, added, seconds, steps, 298.15);
            assert!(
                (measured - expected).abs() < 1e-10,
                "{measured} vs {expected}"
            );
        }
    }
    let warm = run(0.0, 10.0, 60.0, 1, 318.15);
    let room = run(0.0, 10.0, 60.0, 1, 298.15);
    assert!((warm / room - 318.15 / 298.15).abs() < 1e-12);
}

#[test]
fn steady_stir_is_independent_of_command_length() {
    let mut bench = Bench::new();
    for line in ["add v1 water 100mL", "add v1 dish_soap 10mL"] {
        bench.step(parse_op(line).unwrap().unwrap()).unwrap();
    }
    let stir = |bench: &Bench, n: u32| {
        let mut b = bench.clone();
        let line = format!("stir v1 500rpm {}s", 60 / n);
        for _ in 0..n {
            b.step(parse_op(&line).unwrap().unwrap()).unwrap();
        }
        b.vessels[0].foam.clone()
    };
    let whole = stir(&bench, 1);
    let parts = stir(&bench, 60);
    assert!(whole.trapped_gas_liters > 0.0);
    assert!(
        (whole.trapped_gas_liters - parts.trapped_gas_liters).abs() < 1e-12,
        "{whole:?} vs {parts:?}"
    );
    assert!((whole.peak_volume_liters - parts.peak_volume_liters).abs() < 1e-12);

    // Begin with 13 mL of trapped gas. It drains to the 12 mL
    // mechanical ceiling about 21 seconds into the stir.
    bench.vessels[0].foam.trapped_gas_liters = 0.013;
    let initial = foam::advance(&mut bench.vessels[0], 0.0, 0.0).unwrap();
    let whole = stir(&bench, 1);
    let parts = stir(&bench, 6);
    let drained = 0.013 * (-60.0 / initial.half_life_seconds).exp2();
    assert!(drained < whole.trapped_gas_liters && whole.trapped_gas_liters < 0.012);
    assert!((whole.trapped_gas_liters - parts.trapped_gas_liters).abs() < 1e-12);
    assert_eq!(whole.peak_volume_liters, initial.volume_liters);
    bench.step(parse_op("wait 60s").unwrap().unwrap()).unwrap();
    assert!((bench.vessels[0].foam.trapped_gas_liters - drained).abs() < 1e-12);
}

#[test]
fn matched_custom_flasks_spill_equally_at_the_same_release_temperature() {
    let run = |kind: &str| {
        let mut bench = Bench::new();
        let create = format!("new {kind}");
        for line in [
            create.as_str(),
            "add v2 water 100mL",
            "add v2 dish_soap 10mL",
        ] {
            bench.step(parse_op(line).unwrap().unwrap()).unwrap();
        }
        let vessel = &mut bench.vessels[1];
        vessel.temperature.0 = 317.0;
        foam::advance(vessel, 1.0, 0.0445).unwrap();
        foam::advance(vessel, 1.0, 0.0).unwrap()
    };
    let narrow = run("flask_16_35_50");
    let wide = run("flask_32_35_50");
    assert!(narrow.height_cm > wide.height_cm);
    assert!(wide.overflow_liters > 0.0);
    assert!((narrow.overflow_liters - wide.overflow_liters).abs() < 1e-10);
}
