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

#[test]
fn crystalline_sugar_reports_the_match_barrier_without_a_temperature_gap() {
    let (bench, events) = run(&["new crucible", "add v2 sucrose 0.002mol", "ignite v2"]);
    let sugar = bench.vessel(VesselId(1)).unwrap();
    assert!(sugar.thermal_state.sugar_ignition_barrier);
    assert!((sugar.temperature.0 - 298.15).abs() < 1e-8);
    assert!((sugar.moles_of(&SpeciesId::new("sucrose")).0 - 0.002).abs() < 1e-12);
    let absence = events
        .iter()
        .find(|e| {
            matches!(e, Event::DidNotIgnite {
        reason: kerotakis_core::ops::DidNotIgniteReason::SugarBarrier,
        fuel: Some(fuel), gap_k: None, ..
    } if fuel.0 == "sucrose")
        })
        .expect("sugar barrier");
    for (language, word) in [("en", "sugar"), ("de", "Zucker"), ("fr", "sucre")] {
        for level in [Register::LV1, Register::LV2, Register::LV3] {
            let text = render_events_in(
                std::slice::from_ref(absence),
                level,
                Locale::parse(language),
            )
            .join(" ");
            assert!(text.contains(word) && !text.contains("385"), "{text}");
        }
    }
}

fn carbonate_in_bath(bath: Kelvin, additions: &[(&str, f64)]) -> (f64, f64) {
    let mut bench = Bench::new();
    let mut solver = stack();
    bench.vessels[0].thermal_mode = ThermalMode::Thermostatted(bath);
    for &(name, moles) in additions {
        let add = Operator::Add {
            vessel: VesselId(0),
            species: SpeciesId::new(name),
            moles: Moles(moles),
            at: Some(bath),
        };
        let events = bench
            .step_with(add, &mut solver, &PermissiveScreen)
            .unwrap();
        assert!(!events
            .iter()
            .any(|e| matches!(e, Event::SolverFailed { .. })));
    }
    let vessel = &bench.vessels[0];
    assert!((vessel.temperature.0 - bath.0).abs() < 1e-8);
    let solution = vessel.solution.as_ref().expect("carbonate solution");
    assert_eq!(solution.scope, SolutionScope::Complete);
    (solution.ph, solution.ionic_strength)
}

/// Kirk-Othmer via PubChem CID 10340. The first point is close to the
/// classroom dose. Keep the two concentrated challenges separate in
/// the report. Half a tenth is the predeclared
/// comparison tolerance, independent of measurement uncertainty.
#[test]
fn thermostatted_carbonate_matches_the_reported_mass_fractions() {
    let mut previous_strength = 0.0;
    for (percent, reference) in [(1.0, 11.37), (5.0, 11.58), (10.0, 11.70)] {
        let amounts = [("water", 100.0 - percent), ("Na2CO3", percent)]
            .map(|(name, grams)| (name, grams / species::lookup_key(name).unwrap().molar_mass));
        let (ph, strength) = carbonate_in_bath(Kelvin(298.15), &amounts);
        assert!(ph.is_finite() && strength.is_finite() && strength > previous_strength);
        previous_strength = strength;
        let error = ph - reference;
        let matched = error.abs() <= 0.05;
        println!("Na2CO3 {percent} wt% at 298.15 K: I={strength} mol/kg, pH={ph}, reference={reference}, error={error}, matched={matched}");
        assert!(
            matched,
            "{percent} wt%: pH {ph}, expected {reference} ± 0.05"
        );
    }
}

/// Sample on both sides of the delay, without resetting the vessel.
#[test]
fn magnesium_reaction_heat_precedes_the_delayed_reading() {
    let (mut bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 HCl 0.05mol",
        "add v1 Mg 0.005mol",
    ]);
    let hydrogen = |events: &[Event]| -> f64 {
        events
            .iter()
            .filter_map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == "H2" => Some(moles.0),
                _ => None,
            })
            .sum()
    };
    assert!((hydrogen(&events) - 0.005).abs() < 1e-6);
    let initial = bench.vessels[0].temperature.0;
    let wait = script::parse_op("wait 5min").unwrap().unwrap();
    let later = bench
        .step_with(wait, &mut stack(), &PermissiveScreen)
        .unwrap();
    let delayed = bench.vessels[0].temperature.0;
    println!("Mg: {initial} K immediately, {delayed} K after five minutes");
    assert!((initial - 309.15).abs() <= 2.0);
    assert!(delayed < initial && delayed > 298.15);
    assert!(hydrogen(&later) < 1e-9);
}

/// Staples and Bates (1969), Table 4, experimental paH column.
/// https://nvlpubs.nist.gov/nistpubs/jres/73A/jresv73An1p37_A1b.pdf
/// Use the 0.03 teaching tolerance of the existing 25 C check. The NBS
/// standard has a much smaller uncertainty. This is a mixed buffer, not
/// the pure carbonate solution of the original classroom experiment.
#[test]
fn carbonate_buffer_follows_the_measured_temperature_series() {
    let water = 100. / species::lookup_key("water").unwrap().molar_mass;
    let amounts = [("water", water), ("NaHCO3", 0.0025), ("Na2CO3", 0.0025)];
    let mut previous = f64::INFINITY;
    for (celsius, reference) in [
        (10., 10.178),
        (15., 10.116),
        (20., 10.060),
        (25., 10.012),
        (30., 9.968),
        (35., 9.928),
        (40., 9.892),
    ] {
        let (ph, strength) = carbonate_in_bath(Kelvin(273.15 + celsius), &amounts);
        let error = ph - reference;
        println!(
            "NBS buffer {celsius} C: pH={ph}, reference={reference}, error={error}, I={strength}"
        );
        assert!(strength.is_finite() && strength > 0.);
        assert!(
            ph < previous && error.abs() < 0.03,
            "{celsius} C: {ph}, expected {reference}"
        );
        previous = ph;
    }
}
