
use super::*;

#[test]
fn invalid_explanation_target_does_not_initialize_optional_paths() {
    let bench = Bench::new();
    let mut paths = std::cell::OnceCell::new();
    let expected = bench.vessel(VesselId(999)).unwrap_err().to_string();
    let result = explanation_paths(&bench, VesselId(999), &mut paths, || {
        panic!("invalid target must not initialize optional paths")
    });
    assert_eq!(result.err().unwrap(), expected);
    assert!(paths.get().is_none());
}

#[test]
fn unavailable_explanation_is_cached_and_primary_chemistry_remains_active() {
    let mut bench = Bench::new();
    let mut stack = build_stack();
    let mut paths = std::cell::OnceCell::new();
    let attempts = std::cell::Cell::new(0);
    let before = serde_json::to_value(&bench).unwrap();
    for _ in 0..2 {
        let state = explanation_paths(&bench, VesselId(0), &mut paths, || {
            attempts.set(attempts.get() + 1);
            None
        })
        .unwrap();
        let explanation = explain_text(&bench, state, VesselId(0), Locale::EN).unwrap();
        assert!(explanation.contains("no engine available to compare paths"));
    }
    assert_eq!(attempts.get(), 1);
    assert_eq!(serde_json::to_value(&bench).unwrap(), before);
    for (species, amount) in [("water", 3.0), ("NaCl", 0.001)] {
        let events = bench
            .step_with(
                Operator::Add {
                    vessel: VesselId(0),
                    species: SpeciesId::new(species),
                    moles: Moles(amount),
                    at: None,
                },
                &mut stack,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            .unwrap();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{events:?}"
        );
    }
    let solution = bench
        .vessel(VesselId(0))
        .unwrap()
        .solution
        .as_ref()
        .unwrap();
    assert!(solution.ph.is_finite() && solution.ionic_strength > 0.0);
    assert!(solution
        .provenance
        .as_ref()
        .expect("computed primary engine provenance")
        .engine
        .contains("PHREEQC"));
}

#[test]
fn semantic_event_adapter_exposes_only_documented_scalar_fields() {
    let events = vec![
        Event::CellVoltage {
            anode: VesselId(0),
            cathode: VesselId(1),
            volts: 1.08,
            standard_volts: 1.10,
            notation: "cell".into(),
            equation: "reaction".into(),
        },
        Event::AcidMetalCellVoltage {
            anode: VesselId(0),
            cathode: VesselId(1),
            volts: 0.72,
            ph: 1.5,
        },
        Event::Measured {
            vessel: VesselId(0),
            instrument: Instrument::PressureGauge,
            value: 101.325,
            unit: "kPa".into(),
            note: Some("not a scalar contract field".into()),
            note_reason: None,
        },
        Event::SolutionCharacterized {
            vessel: VesselId(0),
            ph: 7.0,
            ionic_strength: 0.1,
        },
    ];

    let scalars = semantic_scalar_events(&events);
    assert_eq!(scalars.len(), 3);
    assert_eq!(scalars[0].kind, "cell_voltage");
    assert_eq!(scalars[0].fields.len(), 2);
    assert_eq!(scalars[0].fields["volts"], 1.08);
    assert_eq!(scalars[0].fields["standard_volts"], 1.10);
    assert_eq!(scalars[1].kind, "acid_metal_cell_voltage");
    assert_eq!(scalars[1].fields["volts"], 0.72);
    assert_eq!(scalars[1].fields["ph"], 1.5);
    assert_eq!(scalars[2].kind, "measured");
    assert_eq!(scalars[2].fields.len(), 1);
    assert_eq!(scalars[2].fields["value"], 101.325);
}

#[test]
fn primary_engine_initialization_failure_never_constructs_a_reduced_stack() {
    let result = stack_from_aqueous(Err("injected database initialization failure".into()));
    let error = match result {
        Err(error) => error,
        Ok(_) => panic!("a missing required engine must not produce a bench stack"),
    };
    assert!(error.contains("required PHREEQC aqueous engine"));
    assert!(error.contains("injected database initialization failure"));
    assert!(error.contains("No bench session was started"));
    assert!(error.contains("Reinstall") && error.contains("rebuild"));
}

#[test]
fn successful_native_startup_retains_aqueous_computation_and_provenance() {
    let engine = kerotakis_phreeqc::PhreeqcEquilibrator::new().expect("native PHREEQC");
    let mut stack =
        stack_from_aqueous(Ok(Box::new(engine))).unwrap_or_else(|error| panic!("{error}"));
    let names: Vec<_> = stack.solvers.iter().map(|solver| solver.name()).collect();
    let phase = names
        .iter()
        .position(|name| *name == "phase-coupled")
        .unwrap();
    let thermal = names
        .iter()
        .position(|name| *name == "cea-thermal")
        .unwrap();
    assert!(thermal < phase);
    assert!(phase < names.iter().position(|name| *name == "honesty").unwrap());
    let mut bench = Bench::new();
    // Solvent alone is not a speciation problem and this adapter declines
    // it, so the characterisation is asserted once there is something
    // dissolved to characterise — which is what "the native stack really
    // computes aqueous chemistry" means.
    for (species, amount, characterised) in [("water", 3.0, false), ("NaCl", 0.001, true)] {
        let events = bench
            .step_with(
                Operator::Add {
                    vessel: VesselId(0),
                    species: SpeciesId::new(species),
                    moles: Moles(amount),
                    at: None,
                },
                &mut stack,
                &PermissiveScreen,
            )
            .expect("normal native operation");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::SolverFailed { .. })),
            "{events:?}"
        );
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, Event::SolutionCharacterized { .. })),
            characterised,
            "{events:?}"
        );
    }
    let solution = bench
        .vessel(VesselId(0))
        .unwrap()
        .solution
        .as_ref()
        .unwrap();
    assert!(solution.ph.is_finite() && solution.ionic_strength > 0.0);
    let provenance = solution
        .provenance
        .as_ref()
        .expect("computed engine provenance");
    assert!(provenance.engine.contains("PHREEQC"));
}
