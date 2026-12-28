//! T4 end-to-end checks through the native aqueous stack: NH4Cl saturation
//! and cooling crystallisation, the laundry-detergent peroxide-bleach role,
//! and alkaline protein ammonia detected by damp red litmus.

#![cfg(feature = "engine")]

use kerotakis_core::gas_tests::GasTest;
use kerotakis_core::species::Phase;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    let aqueous: Box<dyn Equilibrator> =
        Box::new(PhreeqcEquilibrator::new().expect("native PHREEQC"));
    let tail: Vec<Box<dyn Equilibrator>> = vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        DisplacementEquilibrator::wrapping(aqueous),
    )))];
    SolverStack::new(kerotakis_stack::standard_solvers(tail))
}

fn run(script: &[&str]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut solver = stack();
    let mut last = Vec::new();
    for line in script {
        let op = script::parse_op(line)
            .unwrap_or_else(|e| panic!("parse {line}: {e}"))
            .unwrap_or_else(|| panic!("known verb: {line}"));
        last = bench
            .step_with(op, &mut solver, &PermissiveScreen)
            .unwrap_or_else(|e| panic!("step {line}: {e}"));
    }
    (bench, last)
}

fn total(bench: &Bench, key: &str, phase: Phase) -> f64 {
    bench
        .vessels
        .iter()
        .flat_map(|v| v.contents.iter())
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// 60 g per 100 g of water: measured solubility reaches that near 70 C.
#[test]
fn nh4cl_saturates_cold_heats_clear_and_crystallises_on_cooling() {
    let (cold, cold_events) = run(&["new tube", "add v2 water 5mL", "add v2 NH4Cl 3g"]);
    assert!(
        total(&cold, "NH4Cl", Phase::Solid) > 0.01,
        "cold saturated charge leaves undissolved sediment"
    );
    assert!(
        !cold_events
            .iter()
            .any(|e| matches!(e, Event::SolverFailed { .. })),
        "{cold_events:?}"
    );

    let (hot, _) = run(&[
        "new tube",
        "add v2 water 5mL",
        "add v2 NH4Cl 3g",
        "heat v2 2.2kJ",
    ]);
    assert!(
        total(&hot, "NH4Cl", Phase::Solid) <= 1e-9,
        "heating dissolves the sediment"
    );

    let (cooled, events) = run(&[
        "new tube",
        "add v2 water 5mL",
        "add v2 NH4Cl 3g",
        "heat v2 2.2kJ",
        "cool v2 1.5kJ",
    ]);
    assert!(
        total(&cooled, "NH4Cl", Phase::Solid) > 0.01,
        "cooling precipitates white ammonium chloride"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::Precipitated { species, .. } if species.0 == "NH4Cl")),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::SolverFailed { .. } | Event::NotYetModeled { .. })),
        "the saturated solution must not fall back to a refusal: {events:?}"
    );
    // Fresh crystals cloud the tube; a few minutes later they lie in it.
    let (settled, _) = run(&[
        "new tube",
        "add v2 water 5mL",
        "add v2 NH4Cl 3g",
        "heat v2 1.5kJ",
        "cool v2 0.8kJ",
        "wait 5min",
    ]);
    let look = kerotakis_core::appearance::observe(settled.vessel(VesselId(1)).unwrap());
    assert!(
        look.words.contains("white") && look.words.contains("ammonium chloride"),
        "{}",
        look.words
    );
}

#[test]
fn detergent_declared_peroxide_role_bleaches_permanganate() {
    let (bench, _events) = run(&[
        "new tube",
        "add v2 water 15mL",
        "add v2 KMnO4 0.01g",
        "add v2 NaHSO4 0.05g",
        "stir v2 500rpm 10s",
        "new tube",
        "new tube",
        "decant v2 v3 0.3333",
        "decant v2 v4 0.5",
        "add v4 laundry_detergent 0.3g",
        "seal v4 30mL",
        "stir v4 500rpm 10s",
    ]);
    let v4 = bench.vessel(VesselId(3)).expect("v4");
    assert!(
        v4.contents
            .iter()
            .filter(|p| p.species.0 == "MnO4-" && p.phase == Phase::Aqueous)
            .map(|p| p.moles.0)
            .sum::<f64>()
            <= 1e-9,
        "permanganate in the treated portion is discharged"
    );
    assert!(
        total(&bench, "MnO2", Phase::Solid) > 1e-5,
        "brown manganese dioxide remains"
    );
    let look = kerotakis_core::appearance::observe(v4);
    assert!(!look.words.contains("purple"), "{}", look.words);
}

#[test]
fn alkaline_protein_ammonia_turns_damp_red_litmus_blue() {
    let (bench, events) = run(&[
        "new tube",
        "add v2 egg_white 2mL",
        "heat v2 0.5kJ",
        "add v2 Ca(OH)2 0.5g",
        "add v2 Na2CO3 0.5g",
        "add v2 water 0.2mL",
        "heat v2 0.5kJ",
        "look v2",
        "test v2 litmus",
    ]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::GasTested {
                test: GasTest::DampLitmus,
                positive: true,
                ..
            }
        )),
        "expected positive damp red litmus: {events:?}"
    );
    let v2 = bench.vessel(VesselId(1)).expect("v2");
    let look = kerotakis_core::appearance::observe(v2);
    assert!(
        look.words.contains("coagulated") || look.words.contains("chalk"),
        "{}",
        look.words
    );
}

#[test]
fn thermal_oxygen_has_one_owner_and_only_a_transient_open_mouth_signal() {
    for label in ["new tube", "new beaker", "new crucible"] {
        let dose = if label == "new crucible" {
            "heat v2 6kJ"
        } else {
            "heat v2 0.05kJ"
        };
        let mut script = vec![label, "add v2 KMnO4 0.001mol", dose];
        let (bench, events) = run(&script);
        let escaped: f64 = events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == "O2" => Some(moles.0),
                _ => None,
            })
            .sum();
        assert!((escaped - 0.0005).abs() < 1e-12, "{label}");
        assert_eq!(total(&bench, "O2", Phase::Gas), 0.0);
        script.push("test v2 splint");
        assert!(run(&script).1.iter().any(|e| matches!(
            e,
            Event::GasTested {
                test: GasTest::GlowingSplint,
                positive: true,
                ..
            }
        )));
        script.push("wait 5s");
        let (quiet, _) = run(&script);
        assert!(quiet.vessels[1].gas_evolution.is_empty());
        assert_eq!(total(&quiet, "O2", Phase::Gas), 0.0);
    }
}

#[test]
fn sealed_thermal_oxygen_adds_to_the_existing_air_once() {
    let mut script = vec!["new crucible", "add v2 KMnO4 0.001mol", "seal v2 500mL"];
    let initial = total(&run(&script).0, "O2", Phase::Gas);
    script.push("heat v2 6kJ");
    let (bench, events) = run(&script);
    assert!((total(&bench, "O2", Phase::Gas) - initial - 0.0005).abs() < 1e-12);
    assert!(!events
        .iter()
        .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "O2")));
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::GasContained { species, .. } if species.0 == "O2")));
}
