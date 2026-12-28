//! AQ-010: pure ice and a re-equilibrated residual brine must coexist.

#![cfg(feature = "engine")]

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(PhaseEquilibrator::wrapping(Box::new(
            PhreeqcEquilibrator::new().expect("engine"),
        ))),
        Box::new(HonestyEquilibrator),
    ])
}

fn production_stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

fn step(bench: &mut Bench, stack: &mut SolverStack, operator: Operator) -> Vec<Event> {
    bench
        .step_with(operator, stack, &PermissiveScreen)
        .expect("AQ-010 bench step")
}

fn water_moles(vessel: &Vessel, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == "water" && portion.phase == phase)
        .map(|portion| portion.moles.0)
        .sum()
}

fn particle_molality(vessel: &Vessel) -> f64 {
    vessel
        .solution
        .as_ref()
        .expect("residual brine was re-equilibrated")
        .species
        .iter()
        .filter(|species| species.name != "H2O")
        .map(|species| species.molality)
        .sum()
}

#[test]
fn cooling_salt_water_removes_pure_ice_and_resolves_the_residual_brine() {
    let mut bench = Bench::new();
    let mut solvers = stack();
    let vessel_id = VesselId(0);
    step(
        &mut bench,
        &mut solvers,
        Operator::Add {
            vessel: vessel_id,
            species: SpeciesId::new("water"),
            moles: Moles(5.5509),
            at: None,
        },
    );
    step(
        &mut bench,
        &mut solvers,
        Operator::Add {
            vessel: vessel_id,
            species: SpeciesId::new("NaCl"),
            moles: Moles(0.05),
            at: None,
        },
    );

    let before = bench.vessel(vessel_id).unwrap();
    let initial_particles = particle_molality(before);
    let initial_water = before.moles_of(&SpeciesId::new("water")).0;
    let initial_sodium =
        before.moles_of(&SpeciesId::new("Na+")).0 + before.moles_of(&SpeciesId::new("NaCl")).0;
    let events = step(
        &mut bench,
        &mut solvers,
        Operator::Cool {
            vessel: vessel_id,
            energy: Joules(20_000.0),
        },
    );
    let frozen = bench.vessel(vessel_id).unwrap();

    assert!(
        water_moles(frozen, Phase::Solid) > 0.0,
        "no ice: {frozen:?}"
    );
    assert!(
        water_moles(frozen, Phase::Liquid) > 0.0,
        "no residual brine: {frozen:?}"
    );
    assert!(
        frozen
            .contents
            .iter()
            .filter(|portion| portion.phase == Phase::Solid)
            .all(|portion| portion.species.0 == "water"),
        "the ice compartment must contain pure water: {:?}",
        frozen.contents
    );
    assert!(particle_molality(frozen) > initial_particles);
    // The vessel's own liquidus — activity route and all — rather than the
    // molality put back through the ideal relation, which is a different
    // model and would read 0.17 K of model difference as non-convergence.
    let liquidus = kerotakis_core::solve::vessel_transitions(frozen)
        .0
        .freezing_k;
    assert!(
        (frozen.temperature.0 - liquidus).abs() <= PHASE_COUPLED_TEMPERATURE_TOLERANCE_K,
        "temperature {} K and re-solved liquidus {liquidus} K disagree",
        frozen.temperature.0
    );
    assert!(
        (frozen.moles_of(&SpeciesId::new("water")).0 - initial_water).abs() < 2e-6,
        "water ledger changed: {} -> {}",
        initial_water,
        frozen.moles_of(&SpeciesId::new("water")).0
    );
    let final_sodium =
        frozen.moles_of(&SpeciesId::new("Na+")).0 + frozen.moles_of(&SpeciesId::new("NaCl")).0;
    assert!(
        (final_sodium - initial_sodium).abs() < 1e-8,
        "sodium ledger changed: {initial_sodium} -> {final_sodium}"
    );
    assert!(events.iter().any(|event| matches!(
        event,
        Event::StateChanged {
            from: Phase::Liquid,
            to: Phase::Solid,
            ..
        }
    )));
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::NotYetModeled { what, .. } if what.contains("what the dissolved substances do")
    )));

    let liquid_before = water_moles(frozen, Phase::Liquid);
    let temperature_before = frozen.temperature.0;
    let vessel = bench
        .vessels
        .iter_mut()
        .find(|vessel| vessel.id == vessel_id)
        .expect("AQ-010 vessel");
    let repeat = solvers.equilibrate(vessel).expect("repeat equilibrium");
    let settled = bench.vessel(vessel_id).unwrap();
    assert!(!repeat
        .iter()
        .any(|event| matches!(event, Event::StateChanged { .. })));
    assert!((water_moles(settled, Phase::Liquid) - liquid_before).abs() < 2e-8);
    assert!((settled.temperature.0 - temperature_before).abs() < 1e-8);
}

#[test]
fn cooling_reactive_lime_solutions_reports_the_settled_temperature() {
    // Regression for the two TemperatureIsReal sweep failures.  The
    // phase/aqueous fixed point can emit a trailing provisional temperature
    // event that becomes a no-op after the vessel settles.  Removing that
    // no-op must expose a reconciled earlier event, not its stale endpoint.
    for reagent in ["HCl 0.02mol", "AgNO3 0.005mol"] {
        let mut bench = Bench::new();
        let mut solvers = production_stack();
        for command in [
            "add v1 water 100mL",
            "add v1 CaO 1g",
            &format!("add v1 {reagent}"),
        ] {
            let operator = parse_op(command).unwrap().unwrap();
            bench
                .step_with(
                    operator,
                    &mut solvers,
                    &kerotakis_safety::ReactiveGroupScreen,
                )
                .unwrap();
        }
        let events = bench
            .step_with(
                parse_op("cool v1 20kJ").unwrap().unwrap(),
                &mut solvers,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            .unwrap();
        let actual = bench.vessel(VesselId(0)).unwrap().temperature.0;
        let announced = events.iter().rev().find_map(|event| match event {
            Event::TemperatureChanged { to, .. } => Some(to.0),
            _ => None,
        });
        assert_eq!(
            announced,
            Some(actual),
            "{reagent}: final announcement must match the settled vessel; {events:?}"
        );
    }
}

#[test]
fn quantized_thermal_cycle_still_reaches_the_phase_coupled_state() {
    // PHREEQC's decimal selected output makes this cold alkaline solution
    // alternate between two thermal-map values 1.72e-5 K apart.  That
    // numerical two-cycle must not turn a solvable mixture into liquid water
    // below its own freezing point.
    let mut bench = Bench::new();
    let mut solvers = production_stack();
    for command in [
        "add v1 water 100mL",
        "add v1 CaO 1g",
        "add v1 MnO2 0.1g",
        "cool v1 20kJ",
    ] {
        let events = bench
            .step_with(
                parse_op(command).unwrap().unwrap(),
                &mut solvers,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            .unwrap();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{command}: {events:?}"
        );
    }

    let settled = bench.vessel(VesselId(0)).unwrap();
    assert!(water_moles(settled, Phase::Solid) > 0.0);
    assert!(water_moles(settled, Phase::Liquid) > 0.0);
    let liquidus = kerotakis_core::solve::vessel_transitions(settled)
        .0
        .freezing_k;
    assert!(
        (settled.temperature.0 - liquidus).abs() <= PHASE_COUPLED_TEMPERATURE_TOLERANCE_K,
        "temperature {} K and re-solved liquidus {liquidus} K disagree",
        settled.temperature.0
    );
}

#[test]
fn hot_saturated_kcl_reaches_the_strict_thermal_fixed_point() {
    let mut bench = Bench::new();
    let mut solvers = production_stack();
    for command in ["add v1 water 100mL @ 60C", "add v1 KCl 50g"] {
        let events = bench
            .step_with(
                parse_op(command).unwrap().unwrap(),
                &mut solvers,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            .unwrap();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{command}: {events:?}"
        );
    }
    assert!(bench
        .vessel(VesselId(0))
        .unwrap()
        .solution
        .as_ref()
        .is_some_and(|solution| solution.ph.is_finite()));
}

#[test]
fn concentrated_cooling_protocols_settle_without_report_activity_quantization_cycles() {
    // Preserve the actual curiosity protocols. aq-099 has an interior root;
    // th-004 asks for more cooling than freezing absorbs altogether: at the
    // measured -21.1 C the salt comes out with the last of the ice, and the
    // remainder cools the solid below it, booked.
    let inventory = |v: &Vessel| {
        let mut contents = v.contents.clone();
        contents.sort_by(|a, b| (&a.species, a.phase).cmp(&(&b.species, b.phase)));
        contents
    };
    for (salt, cooling, requested_j, frozen_solid) in [
        ("0.05mol", "40kJ", 40_000.0, false),
        ("1g", "50kJ", 50_000.0, true),
    ] {
        let mut bench = Bench::new();
        let mut solvers = production_stack();
        for command in [
            "add v1 water 100mL".to_string(),
            format!("add v1 NaCl {salt}"),
        ] {
            let events = step(
                &mut bench,
                &mut solvers,
                parse_op(&command).unwrap().unwrap(),
            );
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. })),
                "{command}: {events:?}"
            );
        }
        let events = step(
            &mut bench,
            &mut solvers,
            parse_op(&format!("cool v1 {cooling}")).unwrap().unwrap(),
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{salt}, {cooling}: {events:?}"
        );
        let settled = bench.vessel(VesselId(0)).unwrap();
        assert_eq!(water_moles(settled, Phase::Liquid) > 0.0, !frozen_solid);
        // A solid carries no claimed speciation; the coupled loop re-solves
        // the brine beside ice.
        assert_eq!(settled.solution.is_some(), !frozen_solid);
        let cap_refusal = |events: &[Event]| {
            events.iter().any(|event| {
                matches!(event,
                    Event::NotYetModeled {
                        cause: kerotakis_core::ops::NotModelledCause::ModelBoundary,
                        reason: Some(reason), ..
                    } if reason.key == "not-modeled.partial-freezing-cap"
                        || (reason.key == "not-modeled.brine-retained-at-boundary"
                            && reason.slots.iter().any(|(_, slot)| matches!(
                                slot,
                                kerotakis_core::phrase::Slot::Phrase { phrase }
                                    if phrase.key == "not-modeled.partial-freezing-cap"
                            )))
                )
            })
        };
        if frozen_solid {
            // Rewritten 2026-12-25 (was: a brine kept liquid below a general
            // boundary at 252 K, which was named). The lowest freezing point
            // of salt water is measured, so nothing is left to refuse.
            assert!(!cap_refusal(&events), "{salt}: {events:?}");
            // With two waters: below 0.1 C that is what crystallises.
            let crystals: f64 = settled
                .contents
                .iter()
                .filter(|p| p.species.0 == "NaCl·2H2O" && p.phase == Phase::Solid)
                .map(|p| p.moles.0)
                .sum();
            assert!((crystals - 1.0 / 58.44).abs() < 1e-4, "{crystals}");
            assert!(events.iter().any(|e| matches!(
                e,
                Event::StateChanged {
                    from: Phase::Liquid,
                    to: Phase::Solid,
                    ..
                }
            )));
            assert!(water_moles(settled, Phase::Solid) > 0.0);
            assert!(
                settled.temperature.0 <= kerotakis_core::states::BRINE_MODEL_MIN_K + 1e-6,
                "{salt}: remainder must cool below the lowest point, got {} K",
                settled.temperature.0
            );
            let delivered: Vec<_> = events
                .iter()
                .filter_map(|event| match event {
                    Event::EnergyTransferred {
                        delivered_j,
                        heating: false,
                        ..
                    } => Some(*delivered_j),
                    _ => None,
                })
                .collect();
            assert_eq!(delivered.len(), 1);
            assert!((delivered[0] - requested_j).abs() < 0.001);
        } else {
            assert!(!cap_refusal(&events), "{salt}: {events:?}");
            assert!(water_moles(settled, Phase::Solid) > 0.0);
            let liquidus = kerotakis_core::solve::vessel_transitions(settled)
                .0
                .freezing_k;
            assert!(
                (settled.temperature.0 - liquidus).abs() < 1e-6,
                "{salt}: final temperature {} K vs native liquidus {liquidus} K",
                settled.temperature.0
            );
        }
        let before = settled.clone();
        if frozen_solid {
            let serialized = serde_json::to_string(&before).unwrap();
            *bench
                .vessels
                .iter_mut()
                .find(|v| v.id == VesselId(0))
                .unwrap() = serde_json::from_str(&serialized).unwrap();
        }
        let repeat = solvers
            .equilibrate(
                bench
                    .vessels
                    .iter_mut()
                    .find(|v| v.id == VesselId(0))
                    .unwrap(),
            )
            .unwrap();
        assert!(
            !repeat.iter().any(|event| matches!(
                event,
                Event::StateChanged { .. } | Event::SolverFailed { .. }
            )),
            "{salt}: repeat must not cycle: {repeat:?}"
        );
        let after = bench.vessel(VesselId(0)).unwrap();
        if frozen_solid {
            // The solid survives a snapshot round trip without moving inventory.
            let (a, b) = (inventory(after), inventory(&before));
            assert_eq!(a.len(), b.len());
            for (x, y) in a.iter().zip(&b) {
                assert_eq!((&x.species, x.phase), (&y.species, y.phase));
                assert!((x.moles.0 - y.moles.0).abs() < 1e-12, "{x:?} / {y:?}");
            }
        }
        assert!(
            (after.temperature.0 - before.temperature.0).abs() < 1e-8,
            "{salt}: {} K, then {} K, {repeat:?}",
            before.temperature.0,
            after.temperature.0
        );
        assert!(
            (water_moles(after, Phase::Liquid) - water_moles(&before, Phase::Liquid)).abs() < 1e-10
        );
        assert!(
            (water_moles(after, Phase::Solid) - water_moles(&before, Phase::Solid)).abs() < 1e-10
        );
        assert_eq!(after.excess_enthalpy_j, before.excess_enthalpy_j);
        if frozen_solid {
            let mut warmed = after.clone();
            warmed.temperature = Kelvin(275.0);
            let thaw = solvers.equilibrate(&mut warmed).unwrap();
            assert!(
                thaw.iter().any(|event| matches!(
                    event,
                    Event::StateChanged {
                        from: Phase::Solid,
                        to: Phase::Liquid,
                        ..
                    }
                )),
                "{salt}: warming above the lowest point must reopen melting: {thaw:?}"
            );
        }
    }
}

/// Water at 25 °C with something in it, cooled by equal doses.
fn cooled(added: Option<(&str, f64)>, doses: usize, joules: f64) -> Vessel {
    let mut bench = Bench::new();
    let mut solvers = production_stack();
    let vessel = VesselId(0);
    for (key, moles) in std::iter::once(("water", 1.11)).chain(added) {
        let add = Operator::Add {
            vessel,
            species: SpeciesId::new(key),
            moles: Moles(moles),
            at: None,
        };
        step(&mut bench, &mut solvers, add);
    }
    for _ in 0..doses {
        let energy = Joules(joules / doses as f64);
        step(&mut bench, &mut solvers, Operator::Cool { vessel, energy });
    }
    bench.vessel(vessel).unwrap().clone()
}

/// Frozen through, a solution is ice beside crystals, and it does not matter
/// that the salt went into the water before. So it has given off what the
/// water and the salt give off without each other. Hydroxide is booked as
/// base, sulfide as its acid and base, oxalate and citrate as their acids, and
/// dichromate stands there as hydrogen chromate in part.
#[test]
fn a_solution_frozen_through_gave_off_the_heat_of_its_parts() {
    const HEAT_J: f64 = 15_000.0;
    const ROOM_K: f64 = 298.15;
    let ice = cooled(None, 1, HEAT_J);
    let freezing = HEAT_J - ice.energy_between(ice.temperature.0, ROOM_K);
    let per_mole = freezing / water_moles(&ice, Phase::Solid);
    let salts = [
        ("NH4Cl", 0.07),
        ("KIO3", 0.003),
        ("LiOH", 0.08),
        ("Na2S·9H2O", 0.02),
        ("K2C2O4·H2O", 0.02),
        ("citric_acid", 0.05),
        ("NaHCO3", 0.011),
        ("K2Cr2O7", 0.002),
    ];
    for (key, moles) in salts {
        let all = cooled(Some((key, moles)), 1, HEAT_J);
        // A trace of dichromate stays behind as chromate and acid.
        let solid = all.moles_of(&SpeciesId::new(key)).0;
        assert!((solid / moles - 1.0).abs() < 2e-3, "{key}: {solid} mol");
        let water = water_moles(&all, Phase::Solid);
        assert!((water - 1.11).abs() < 1e-5, "{key}: {water} mol of ice");
        let parts = all.energy_between(all.temperature.0, ROOM_K) + water * per_mole;
        // The databases differ by a hundredth in the heat of one salt.
        let off = parts / HEAT_J - 1.0;
        assert!(off.abs() < 5e-3, "{key}: {parts:.0} J of {HEAT_J}");
        let dealt = cooled(Some((key, moles)), 5, HEAT_J);
        let apart = dealt.temperature.0 - all.temperature.0;
        assert!(
            apart.abs() < 0.5,
            "{key}: {apart} K between one dose and five"
        );
    }
}
