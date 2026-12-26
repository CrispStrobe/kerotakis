//! Native-stack controls for ownership of bicarbonate/acetic-acid overlap.
//!
//! These assertions exercise the production phase wrapper plus installed
//! PHREEQC route. They make no reaction-rate or reaction-heat claim.

#![cfg(feature = "engine")]

use kerotakis_core::ledger::ConservedLedger;
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;
use std::collections::BTreeSet;

const CALCITE_CURATED_ROW: &str = "CaCO₃ + 2 CH₃COOH → Ca²⁺ + 2 CH₃COO⁻ + H₂O + CO₂↑";
const MOLECULAR_CURATED_ROW: &str = "NaHCO₃ + CH₃COOH → CH₃COONa + H₂O + CO₂↑";
const IONIC_CURATED_ROW: &str = "HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑";

fn production_stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("native PHREEQC engine"),
    )))])
}

fn run(bench: &mut Bench, stack: &mut SolverStack, command: &str) -> Vec<Event> {
    let op = parse_op(command)
        .unwrap_or_else(|error| panic!("{command}: {error}"))
        .unwrap_or_else(|| panic!("{command}: expected one operator"));
    bench
        .step_with(op, stack, &PermissiveScreen)
        .unwrap_or_else(|error| panic!("{command}: {error:?}"))
}

fn assert_native_current(vessel: &Vessel, context: &str) {
    let solution = vessel
        .solution
        .as_ref()
        .expect("current aqueous characterization");
    assert!(
        solution.ph.is_finite() && solution.ionic_strength.is_finite(),
        "{context}: invalid current aqueous characterization"
    );
    if solution.scope == kerotakis_core::vessel::SolutionScope::SolventOnly {
        // The existing pure-water analytic route intentionally has no native
        // particle census. This is setup admission, not a full mixture answer.
        assert!(
            vessel.contents.iter().all(|p| p.species.0 == "water"),
            "{context}: solvent-only answer cannot stand in for mixture speciation"
        );
    } else {
        assert_eq!(
            solution.scope,
            kerotakis_core::vessel::SolutionScope::Complete,
            "{context}: mixture lacks complete characterization"
        );
        assert!(
            solution
                .particle_molality
                .is_some_and(|n| n.is_finite() && n >= 0.0),
            "{context}: native numerical particle census absent or invalid"
        );
    }
}

fn gas_event_moles(events: &[Event], contained: bool) -> f64 {
    events
        .iter()
        .filter_map(|event| match (contained, event) {
            (false, Event::GasEvolved { species, moles, .. }) if species.0 == "CO2" => {
                Some(moles.0)
            }
            (true, Event::GasContained { species, moles, .. }) if species.0 == "CO2" => {
                Some(moles.0)
            }
            _ => None,
        })
        .sum()
}

fn assert_no_ionic_curated_replay(events: &[Event], context: &str) {
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::ReactionOccurred { equation, .. } if equation == IONIC_CURATED_ROW || equation == MOLECULAR_CURATED_ROW
                    || equation == CALCITE_CURATED_ROW
        )),
        "{context}: a carbonate curated row fired despite the selected aqueous owner"
    );
}

/// Check contents through the public conserved ledger and close gas crossing
/// events at the boundary. Unknown contents/reservoirs are a scope failure.
fn strict_ledger(vessel: &Vessel) -> ConservedLedger {
    assert!(
        vessel.unresolved_materials.is_empty(),
        "scope gap: unresolved inventory"
    );
    assert!(
        vessel.free_proton.is_finite()
            && vessel.free_proton >= 0.0
            && vessel.free_hydroxide.is_finite()
            && vessel.free_hydroxide >= 0.0
            && vessel.solute_charge.is_finite(),
        "invalid measured/basis coordinates"
    );
    // Free H+/OH- are measured diagnostics, not extra material to add on top
    // of the contents ledger. The analytical solute-charge coordinate must
    // agree with the represented non-basis aqueous ions.
    let represented_solute_charge: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && !species::is_acid_base_basis(&p.species.0))
        .map(|p| {
            stoich::parse_formula(species::lookup(&p.species).expect("registered ion").formula)
                .expect("ion formula")
                .charge
                * p.moles.0
        })
        .sum();
    assert!(
        (vessel.solute_charge - represented_solute_charge).abs() <= 1e-10,
        "analytical solute charge disagrees with represented ions"
    );
    assert!(vessel.surfaces.is_empty(), "scope gap: surface inventory");
    assert!(
        vessel.electrodes.is_empty(),
        "scope gap: electrode inventory"
    );
    assert!(
        vessel.material_objects.is_empty(),
        "scope gap: prepared material inventory"
    );
    assert!(vessel.adsorbed.is_empty(), "scope gap: adsorbed inventory");
    assert!(
        vessel.exchanges.is_empty(),
        "scope gap: exchanger inventory"
    );
    assert!(
        vessel.solid_solutions.is_empty(),
        "scope gap: solid-solution inventory"
    );
    for portion in &vessel.contents {
        assert!(
            portion.moles.0.is_finite() && portion.moles.0 >= 0.0,
            "invalid {} amount {} mol",
            portion.species.0,
            portion.moles.0
        );
        let data = species::lookup(&portion.species)
            .unwrap_or_else(|| panic!("ConservedLedger scope gap: {}", portion.species.0));
        stoich::parse_formula(data.formula).unwrap_or_else(|error| {
            panic!(
                "ConservedLedger scope gap: {} formula: {error}",
                portion.species.0
            )
        });
    }
    ConservedLedger::from_vessel(vessel)
}

fn assert_gas_adjusted_ledger(
    before: &Vessel,
    after: &Vessel,
    events: &[Event],
    input: Option<(&SpeciesId, Moles)>,
    context: &str,
) {
    let mut expected = strict_ledger(before);
    // The external reagent dose is an inlet to this ledger, before any
    // solver. Parse supplied Add quantities once; never infer feed from output.
    if let Some((species_id, amount)) = input {
        let data = species::lookup(species_id).expect("registered input reagent");
        let formula = stoich::parse_formula(data.formula).expect("input formula");
        for (element, count) in formula.counts {
            *expected.elements.entry(element).or_default() += count * amount.0;
        }
        expected.charge += formula.charge * amount.0;
    }
    for event in events {
        let (species_id, moles, sign) = match event {
            Event::GasEvolved {
                vessel,
                species,
                moles,
            } => {
                assert_eq!(*vessel, before.id, "{context}: gas-out vessel mismatch");
                (species, moles.0, -1.0)
            }
            Event::GasAbsorbed {
                vessel,
                species,
                moles,
            } => {
                assert_eq!(*vessel, before.id, "{context}: gas-in vessel mismatch");
                (species, moles.0, 1.0)
            }
            Event::VapourCarried {
                vessel,
                species,
                moles,
                ..
            } => {
                assert_eq!(*vessel, before.id, "{context}: vapour vessel mismatch");
                (species, moles.0, -1.0)
            }
            _ => continue,
        };
        assert!(
            moles.is_finite() && moles >= 0.0,
            "{context}: invalid gas event"
        );
        let data = species::lookup(species_id)
            .unwrap_or_else(|| panic!("ConservedLedger scope gap: gas {}", species_id.0));
        let formula = stoich::parse_formula(data.formula)
            .unwrap_or_else(|error| panic!("gas {} formula: {error}", species_id.0));
        for (element, count) in formula.counts {
            *expected.elements.entry(element).or_default() += sign * count * moles;
        }
        expected.charge += sign * formula.charge * moles;
    }
    let actual = strict_ledger(after);
    let elements: BTreeSet<_> = expected
        .elements
        .keys()
        .chain(actual.elements.keys())
        .cloned()
        .collect();
    for element in elements {
        let left = expected.elements.get(&element).copied().unwrap_or(0.0);
        let right = actual.elements.get(&element).copied().unwrap_or(0.0);
        assert!(
            left.is_finite() && right.is_finite() && (left - right).abs() <= 1e-10,
            "{context}: {element} ledger changed {left:.15e} -> {right:.15e} mol"
        );
    }
    assert!(
        expected.charge.is_finite()
            && actual.charge.is_finite()
            && (expected.charge - actual.charge).abs() <= 1e-10,
        "{context}: charge changed {:.15e} -> {:.15e} eq",
        expected.charge,
        actual.charge
    );
}

fn apply_with_ledger(
    bench: &mut Bench,
    stack: &mut SolverStack,
    command: &str,
    context: &str,
) -> Vec<Event> {
    let before = bench
        .vessel(VesselId(0))
        .expect("vessel before step")
        .clone();
    let op = parse_op(command)
        .expect("input command")
        .expect("one input");
    let (input_species, input_moles) = match &op {
        Operator::Add { species, moles, .. } => (species.clone(), *moles),
        _ => panic!("dose control requires an Add operator: {command}"),
    };
    let events = bench
        .step_with(op, stack, &PermissiveScreen)
        .expect("native input step");
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::SolverFailed { .. })),
        "{context} {command}: {events:?}"
    );
    let after = bench.vessel(VesselId(0)).expect("vessel after step");
    assert_gas_adjusted_ledger(
        &before,
        after,
        &events,
        Some((&input_species, input_moles)),
        context,
    );
    assert_native_current(after, context);
    assert_no_ionic_curated_replay(&events, context);
    events
}

#[test]
fn fresh_bicarbonate_and_acetic_acid_fizz_in_both_addition_orders_then_accept_more_acid() {
    for (label, first, second) in [
        ("base first", "NaHCO3 0.02mol", "CH3COOH 0.005mol"),
        ("acid first", "CH3COOH 0.005mol", "NaHCO3 0.02mol"),
    ] {
        let mut bench = Bench::new();
        let mut stack = production_stack();
        apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", label);
        apply_with_ledger(&mut bench, &mut stack, &format!("add v1 {first}"), label);
        let fizz = apply_with_ledger(&mut bench, &mut stack, &format!("add v1 {second}"), label);
        assert!(
            gas_event_moles(&fizz, false) > 1e-4,
            "{label}: expected actual outward CO2 gas above 1e-4 mol, got {}",
            gas_event_moles(&fizz, false)
        );

        let before_later_dose = bench.vessel(VesselId(0)).expect("vessel").clone();
        assert!(
            before_later_dose.moles_of(&SpeciesId::new("HCO3-")).0 > 1e-3,
            "{label}: no represented bicarbonate remains for the fresh acid dose"
        );
        let later_fizz =
            apply_with_ledger(&mut bench, &mut stack, "add v1 CH3COOH 0.005mol", label);
        assert!(
            gas_event_moles(&later_fizz, false) > 1e-4,
            "{label}: later fresh acid did not evolve actual CO2"
        );
    }
}

#[test]
fn calcite_acid_doses_use_the_native_bounded_endpoint_in_both_orders() {
    for acid in ["HCl", "CH3COOH"] {
        for acid_first in [false, true] {
            let label = format!("calcite + {acid}, acid first: {acid_first}");
            let mut bench = Bench::new();
            let mut stack = production_stack();
            apply_with_ledger(&mut bench, &mut stack, "add v1 water 1L", &label);
            let acid_command = format!("add v1 {acid} 0.03mol");
            let (first, second) = if acid_first {
                (acid_command.as_str(), "add v1 CaCO3 0.01mol")
            } else {
                ("add v1 CaCO3 0.01mol", acid_command.as_str())
            };
            apply_with_ledger(&mut bench, &mut stack, first, &label);
            let events = apply_with_ledger(&mut bench, &mut stack, second, &label);
            let gas = gas_event_moles(&events, false);
            assert!(gas > 0.008, "{label}: only {gas} mol CO2 escaped");
            assert!(
                gas <= 0.01,
                "{label}: escaped more than the supplied carbonate: {gas}"
            );
            let state = bench.vessel(VesselId(0)).unwrap();
            assert!(
                state
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "CaCO3" && p.phase == Phase::Solid)
                    .map(|p| p.moles.0)
                    .sum::<f64>()
                    < 1e-6,
                "{label}: residual chalk"
            );
            let repeated = bench
                .step_with(
                    Operator::Wait { seconds: 0.0 },
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("zero-time repeat");
            assert_eq!(
                gas_event_moles(&repeated, false),
                0.0,
                "{label}: replayed gas"
            );
        }
    }
}

#[test]
fn open_and_sealed_boundaries_book_native_route_co2_to_their_actual_owner() {
    for sealed in [false, true] {
        let label = if sealed { "sealed" } else { "open" };
        let mut bench = Bench::new();
        let mut stack = production_stack();
        apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", label);
        if sealed {
            let events = run(&mut bench, &mut stack, "seal v1 500mL");
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. })),
                "{label}: sealing failed: {events:?}"
            );
        }
        apply_with_ledger(&mut bench, &mut stack, "add v1 NaHCO3 0.02mol", label);
        let fizz = apply_with_ledger(&mut bench, &mut stack, "add v1 CH3COOH 0.005mol", label);
        let owned = if sealed {
            let contained = gas_event_moles(&fizz, true);
            assert!(
                contained > 1e-4,
                "sealed route contained only {contained} mol CO2"
            );
            let vessel = bench.vessel(VesselId(0)).expect("sealed vessel");
            assert!(
                vessel.contents.iter().any(|portion| {
                    portion.species.0 == "CO2"
                        && portion.phase == Phase::Gas
                        && portion.moles.0 > 1e-4
                }),
                "sealed CO2 event is not represented in the owned gas headspace"
            );
            assert_eq!(
                gas_event_moles(&fizz, false),
                0.0,
                "sealed route vented CO2"
            );
            contained
        } else {
            let vented = gas_event_moles(&fizz, false);
            assert!(vented > 1e-4, "open route vented only {vented} mol CO2");
            assert_eq!(gas_event_moles(&fizz, true), 0.0, "open route retained CO2");
            vented
        };
        assert!(owned.is_finite());
    }
}

#[test]
fn unrelated_salt_and_typed_zero_time_repeats_do_not_replay_the_ionic_row() {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", "setup");
    apply_with_ledger(&mut bench, &mut stack, "add v1 NaHCO3 0.02mol", "setup");
    let fizz = apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 CH3COOH 0.005mol",
        "initial fizz",
    );
    assert!(gas_event_moles(&fizz, false) > 1e-4);
    apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 NaCl 0.001mol",
        "unrelated addition",
    );

    for repeat in 0..3 {
        let before = bench.vessel(VesselId(0)).expect("before repeat").clone();
        let events = bench
            .step_with(
                Operator::Wait { seconds: 0.0 },
                &mut stack,
                &PermissiveScreen,
            )
            .expect("typed zero-time repeat");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "zero-time repeat {repeat}: {events:?}"
        );
        let after = bench.vessel(VesselId(0)).expect("after repeat");
        assert_gas_adjusted_ledger(
            &before,
            after,
            &events,
            None,
            &format!("zero-time {repeat}"),
        );
        assert_native_current(after, &format!("zero-time {repeat}"));
        let scalar_delta = (before.free_proton - after.free_proton).abs()
            + (before.free_hydroxide - after.free_hydroxide).abs()
            + (before.solute_charge - after.solute_charge).abs();
        assert!(
            scalar_delta <= 1e-10,
            "zero-time {repeat}: measured/basis coordinate drift {scalar_delta} mol/eq"
        );
        assert_no_ionic_curated_replay(&events, &format!("zero-time {repeat}"));
    }
}

fn native_stocks_by_species_and_phase(
    vessel: &Vessel,
) -> std::collections::BTreeMap<(String, Phase), f64> {
    let mut stocks = std::collections::BTreeMap::new();
    for portion in &vessel.contents {
        *stocks
            .entry((portion.species.0.clone(), portion.phase))
            .or_insert(0.0) += portion.moles.0;
    }
    stocks
}

fn assert_native_physical_state_stable(before: &Vessel, after: &Vessel, context: &str) {
    let before_stocks = native_stocks_by_species_and_phase(before);
    let after_stocks = native_stocks_by_species_and_phase(after);
    let keys: BTreeSet<_> = before_stocks
        .keys()
        .chain(after_stocks.keys())
        .cloned()
        .collect();
    for (species, phase) in keys {
        let before_moles = before_stocks
            .get(&(species.clone(), phase))
            .copied()
            .unwrap_or(0.0);
        let after_moles = after_stocks
            .get(&(species.clone(), phase))
            .copied()
            .unwrap_or(0.0);
        assert!(
            before_moles.is_finite()
                && after_moles.is_finite()
                && (before_moles - after_moles).abs() <= 1e-10,
            "{context}: {species} {phase:?} changed {before_moles:.15e} -> {after_moles:.15e} mol"
        );
    }
    assert!(
        (before.free_proton - after.free_proton).abs() <= 1e-10
            && (before.free_hydroxide - after.free_hydroxide).abs() <= 1e-10
            && (before.solute_charge - after.solute_charge).abs() <= 1e-10,
        "{context}: proton/hydroxide/solute-charge coordinates changed"
    );
    assert!(
        before.temperature.0.is_finite()
            && after.temperature.0.is_finite()
            && (before.temperature.0 - after.temperature.0).abs() <= 1e-6,
        "{context}: temperature changed beyond the 1e-6 K physical budget"
    );
    let before_solution = before.solution.as_ref().expect("before native solution");
    let after_solution = after.solution.as_ref().expect("after native solution");
    assert_eq!(
        before_solution.scope, after_solution.scope,
        "{context}: solution scope changed"
    );
    assert!(
        (before_solution.ph - after_solution.ph).abs() <= 1e-6,
        "{context}: pH changed"
    );
    assert!(
        (before_solution.ionic_strength - after_solution.ionic_strength).abs() <= 1e-10,
        "{context}: ionic strength changed"
    );
    let before_particles = before_solution
        .particle_molality
        .expect("before particle census");
    let after_particles = after_solution
        .particle_molality
        .expect("after particle census");
    assert!(
        (before_particles - after_particles).abs() <= 1e-10,
        "{context}: numerical particle molality changed"
    );
}

fn assert_net_co2_event_once(before: &Vessel, after: &Vessel, events: &[Event], context: &str) {
    let crossings: Vec<_> = events
        .iter()
        .filter(|event| {
            matches!(event,
                Event::GasEvolved { species, .. } | Event::GasAbsorbed { species, .. }
                    if species.0 == "CO2")
        })
        .collect();
    assert!(
        crossings.len() <= 1,
        "{context}: provisional reentry published multiple net CO2 crossings: {crossings:?}"
    );
    let outward = events
        .iter()
        .filter_map(|event| match event {
            Event::GasEvolved { species, moles, .. } if species.0 == "CO2" => Some(moles.0),
            _ => None,
        })
        .sum::<f64>();
    let inward = events
        .iter()
        .filter_map(|event| match event {
            Event::GasAbsorbed { species, moles, .. } if species.0 == "CO2" => Some(moles.0),
            _ => None,
        })
        .sum::<f64>();
    let before_carbon = strict_ledger(before)
        .elements
        .get("C")
        .copied()
        .unwrap_or(0.0);
    let after_carbon = strict_ledger(after)
        .elements
        .get("C")
        .copied()
        .unwrap_or(0.0);
    assert!(
        (outward - inward - (before_carbon - after_carbon)).abs() <= 1e-10,
        "{context}: net CO2 event does not match actual carbon-stock change"
    );
}

#[test]
fn native_reentry_preserves_each_zero_time_stock_and_publishes_net_gas_once() {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", "setup");
    apply_with_ledger(&mut bench, &mut stack, "add v1 NaHCO3 0.02mol", "setup");
    let fizz = apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 CH3COOH 0.005mol",
        "initial fizz",
    );
    assert_eq!(
        fizz.iter()
            .filter(|event| matches!(event,
                Event::GasEvolved { species, .. } | Event::GasAbsorbed { species, .. }
                    if species.0 == "CO2"))
            .count(),
        1,
        "initial native fizz must publish its net external CO2 crossing once"
    );
    assert!(gas_event_moles(&fizz, false) > 1e-4);
    apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 NaCl 0.001mol",
        "unrelated addition",
    );

    for repeat in 0..3 {
        let before = bench.vessel(VesselId(0)).expect("before repeat").clone();
        let events = bench
            .step_with(
                Operator::Wait { seconds: 0.0 },
                &mut stack,
                &PermissiveScreen,
            )
            .expect("typed zero-time repeat");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "zero-time repeat {repeat}: {events:?}"
        );
        let after = bench.vessel(VesselId(0)).expect("after repeat");
        assert_gas_adjusted_ledger(&before, after, &events, None, "native zero-time repeat");
        assert_native_current(after, "native zero-time repeat");
        assert_native_physical_state_stable(&before, after, "native zero-time repeat");
        assert_net_co2_event_once(&before, after, &events, "native zero-time repeat");
        assert_no_ionic_curated_replay(&events, "native zero-time repeat");
    }
}

#[test]
fn repeated_native_acid_doses_publish_each_open_crossing_without_venting_closed_stock() {
    for sealed in [false, true] {
        let mut bench = Bench::new();
        let mut stack = production_stack();
        apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", "setup");
        if sealed {
            let events = run(&mut bench, &mut stack, "seal v1 500mL");
            assert!(!events
                .iter()
                .any(|e| matches!(e, Event::SolverFailed { .. })));
        }
        apply_with_ledger(&mut bench, &mut stack, "add v1 NaHCO3 0.02mol", "setup");
        for repeat in 0..2 {
            let before = bench.vessel(VesselId(0)).unwrap().clone();
            let events = apply_with_ledger(
                &mut bench,
                &mut stack,
                "add v1 CH3COOH 0.005mol",
                "repeated acid dose",
            );
            let after = bench.vessel(VesselId(0)).unwrap();
            // Acetic acid adds carbon too; subtract its independently known
            // 2 C per molecule before comparing the signed CO2 crossing.
            let mut supplied = before.clone();
            supplied.deposit(SpeciesId::new("CH3COOH"), Moles(0.005), Phase::Liquid);
            assert_net_co2_event_once(&supplied, after, &events, "repeated acid dose");
            if sealed {
                assert_eq!(gas_event_moles(&events, false), 0.0, "sealed dose {repeat}");
                assert!(
                    gas_event_moles(&events, true) > 1e-4,
                    "sealed dose {repeat}: {events:?}"
                );
            } else {
                assert!(
                    gas_event_moles(&events, false) > 1e-4,
                    "open dose {repeat}: {events:?}"
                );
                assert_eq!(gas_event_moles(&events, true), 0.0);
            }
            // The bubbles took vapour along after the solve. What is dissolved
            // settles once in the water that is left, by no more than the lost
            // water's share of the dissolved carbon, whose forms trade places;
            // from then on a repeat changes nothing.
            let vapour: f64 = events
                .iter()
                .filter_map(|event| match event {
                    Event::VapourCarried { moles, .. } => Some(moles.0),
                    _ => None,
                })
                .sum();
            let fizzed = after.clone();
            bench
                .step_with(
                    Operator::Wait { seconds: 0.0 },
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("settling after the fizz");
            let stable = bench.vessel(VesselId(0)).unwrap().clone();
            let (was, is) = (
                native_stocks_by_species_and_phase(&fizzed),
                native_stocks_by_species_and_phase(&stable),
            );
            let held =
                |key: &str, phase| was.get(&(key.to_string(), phase)).copied().unwrap_or(0.0);
            let carbon = held("CO2(aq)", Phase::Aqueous) + held("HCO3-", Phase::Aqueous);
            let limit = vapour / held("water", Phase::Liquid) * carbon;
            for (key, moles) in &is {
                let moved = (moles - was.get(key).copied().unwrap_or(0.0)).abs();
                assert!(
                    moved <= limit + 1e-10,
                    "{key:?} moved {moved} while settling, limit {limit}"
                );
            }
            let events = bench
                .step_with(
                    Operator::Wait { seconds: 0.0 },
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("zero-time repeat after dose");
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. })),
                "zero-time repeat after dose: {events:?}"
            );
            let after = bench.vessel(VesselId(0)).unwrap();
            assert_gas_adjusted_ledger(&stable, after, &events, None, "after repeated acid dose");
            assert_native_physical_state_stable(&stable, after, "after repeated acid dose");
            assert_net_co2_event_once(&stable, after, &events, "after repeated acid dose");
        }
    }
}

fn native_overlap_seed() -> Vessel {
    let mut vessel = Vessel::new(VesselId(0), "native cache parity");
    vessel.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
    // Explicit dissolved components are the native adapter's actual aqueous
    // inventory; this avoids posing solid or undissociated salt as if it were
    // already a solution component.
    vessel.deposit(SpeciesId::new("Na+"), Moles(0.021), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("HCO3-"), Moles(0.02), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("Cl-"), Moles(0.001), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("CH3COOH"), Moles(0.005), Phase::Liquid);
    vessel.step_start = Some(kerotakis_core::vessel::StepStart::capture(&vessel));
    vessel
}

#[test]
fn native_result_cache_reentry_matches_a_fresh_equilibrator() {
    let initial = native_overlap_seed();
    let mut cached = initial.clone();
    let mut cache_solver = PhreeqcEquilibrator::new().expect("native PHREEQC engine");
    let first_events = cache_solver
        .equilibrate(&mut cached)
        .expect("first native characterization");
    assert_native_current(&cached, "first native characterization");
    assert_gas_adjusted_ledger(
        &initial,
        &cached,
        &first_events,
        None,
        "first native characterization",
    );
    let engine_calls_after_first = cache_solver.engine_calls();
    assert!(
        engine_calls_after_first > 0,
        "first answer must come from PHREEQC"
    );
    let cache_hits_before_repeat = cache_solver.cache_hits();

    let mut cached_repeat = initial.clone();
    let repeated_events = cache_solver
        .equilibrate(&mut cached_repeat)
        .expect("cached native characterization");
    assert_native_current(&cached_repeat, "cached native characterization");
    assert_gas_adjusted_ledger(
        &initial,
        &cached_repeat,
        &repeated_events,
        None,
        "cached native characterization",
    );
    assert_eq!(
        cache_solver.engine_calls(),
        engine_calls_after_first,
        "identical canonical input must not call the native engine again"
    );
    assert!(
        cache_solver.cache_hits() > cache_hits_before_repeat,
        "identical canonical input must prove a result-cache hit"
    );

    let mut fresh = initial.clone();
    let mut fresh_solver = PhreeqcEquilibrator::new().expect("fresh native PHREEQC engine");
    let fresh_events = fresh_solver
        .equilibrate(&mut fresh)
        .expect("fresh native characterization");
    assert!(
        fresh_solver.engine_calls() > 0,
        "fresh answer must call PHREEQC"
    );
    assert_native_current(&fresh, "fresh native characterization");
    assert_gas_adjusted_ledger(
        &initial,
        &fresh,
        &fresh_events,
        None,
        "fresh native characterization",
    );
    assert_eq!(
        format!("{cached_repeat:?}"),
        format!("{fresh:?}"),
        "cached and fresh answers must agree across full vessel state"
    );
    assert_eq!(repeated_events, fresh_events, "cached/fresh events differ");
    assert_eq!(first_events, repeated_events, "first/cached events differ");
}

#[test]
fn bicarbonate_at_pitzer_potential_load_replays_to_wateq_and_repeats_without_drift() {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    apply_with_ledger(&mut bench, &mut stack, "add v1 water 100mL", "setup");
    let dose = apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 NaHCO3 0.05mol",
        "high-bicarbonate route replay",
    );
    assert!(
        dose.iter()
            .filter(|event| matches!(event,
                Event::GasEvolved { species, .. } | Event::GasAbsorbed { species, .. }
                    if species.0 == "CO2"))
            .count()
            <= 1,
        "route replay published multiple provisional CO2 crossings: {dose:?}"
    );
    assert_no_ionic_curated_replay(&dose, "high-bicarbonate route replay");
    // An `add` takes no time, so the bicarbonate keeps its carbon (and its
    // concentrated potential load) until the room takes CO2 over an hour.
    bench
        .step_with(
            Operator::Wait { seconds: 3600.0 },
            &mut stack,
            &PermissiveScreen,
        )
        .expect("open-beaker degassing");

    let settled = bench
        .vessel(VesselId(0))
        .expect("settled high-bicarbonate vessel")
        .clone();
    assert_native_current(&settled, "high-bicarbonate route replay");
    let solution = settled.solution.as_ref().expect("current native solution");
    let provenance = solution
        .provenance
        .as_ref()
        .expect("actual native route provenance");
    assert!(
        provenance.engine.contains("IPhreeqc"),
        "high-bicarbonate answer is not from the native engine: {provenance:?}"
    );
    assert_eq!(provenance.dataset_file(), "wateq4f.dat");
    assert!(
        provenance.model.starts_with("WATEQ Debye-Hückel extension"),
        "route replay did not settle on the ordinary WATEQ model: {provenance:?}"
    );
    assert!(
        solution.ionic_strength.is_finite() && solution.ionic_strength <= 1.0,
        "WATEQ final ionic strength is outside its unchanged route boundary: {}",
        solution.ionic_strength
    );

    // Re-run the same already-accepted material state at zero elapsed time.
    // Each repeat must close from its own actual contents and publish at most
    // one net CO2 boundary event; no gas amount or equilibrium outcome is
    // hard-coded from the captured predecessor.
    for repeat in 0..3 {
        let before = bench.vessel(VesselId(0)).expect("before repeat").clone();
        let events = bench
            .step_with(
                Operator::Wait { seconds: 0.0 },
                &mut stack,
                &PermissiveScreen,
            )
            .expect("typed zero-time bicarbonate repeat");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "zero-time high-bicarbonate repeat {repeat}: {events:?}"
        );
        let after = bench.vessel(VesselId(0)).expect("after repeat");
        assert_gas_adjusted_ledger(
            &before,
            after,
            &events,
            None,
            &format!("zero-time high-bicarbonate repeat {repeat}"),
        );
        assert_native_current(after, "zero-time high-bicarbonate repeat");
        let solution = after
            .solution
            .as_ref()
            .expect("current zero-time native solution");
        let provenance = solution
            .provenance
            .as_ref()
            .expect("current zero-time native route provenance");
        assert!(
            provenance.engine.contains("IPhreeqc"),
            "zero-time repeat left the native engine: {provenance:?}"
        );
        assert_eq!(provenance.dataset_file(), "wateq4f.dat");
        assert!(
            provenance.model.starts_with("WATEQ Debye-Hückel extension"),
            "zero-time repeat changed WATEQ authority: {provenance:?}"
        );
        assert!(
            solution.ionic_strength.is_finite() && (0.0..=1.0).contains(&solution.ionic_strength),
            "zero-time repeat left the WATEQ activity domain: {}",
            solution.ionic_strength
        );
        assert_native_physical_state_stable(
            &before,
            after,
            &format!("zero-time high-bicarbonate repeat {repeat}"),
        );
        assert_net_co2_event_once(
            &before,
            after,
            &events,
            &format!("zero-time high-bicarbonate repeat {repeat}"),
        );
        assert_no_ionic_curated_replay(&events, "zero-time high-bicarbonate repeat");
    }
}

#[test]
fn low_strong_acid_doses_release_only_the_new_carbon_parcel_and_do_not_replay() {
    let mut yields = Vec::new();
    for acid in [0.0005, 0.001, 0.002, 0.003] {
        let mut bench = Bench::new();
        let mut stack = production_stack();
        apply_with_ledger(
            &mut bench,
            &mut stack,
            "add v1 water 250mL",
            "low-dose setup",
        );
        apply_with_ledger(
            &mut bench,
            &mut stack,
            "add v1 NaHCO3 0.004mol",
            "low-dose setup",
        );
        let events = apply_with_ledger(
            &mut bench,
            &mut stack,
            &format!("add v1 HCl {acid}mol"),
            "low-dose carbonate endpoint",
        );
        let gas = gas_event_moles(&events, false);
        assert!(gas > 1e-6 && gas <= acid + 1e-10,
            "new acid cannot export an unbounded preexisting CO2 pool: acid={acid}, gas={gas}, {events:?}");
        yields.push(gas);
        let before_repeat = bench.vessels[0].clone();
        let repeat = bench
            .step_with(
                Operator::Wait { seconds: 0.0 },
                &mut stack,
                &PermissiveScreen,
            )
            .unwrap();
        assert!(
            !repeat
                .iter()
                .any(|e| matches!(e, Event::SolverFailed { .. })),
            "{repeat:?}"
        );
        assert_eq!(
            gas_event_moles(&repeat, false),
            0.0,
            "zero-time replay: {repeat:?}"
        );
        assert_gas_adjusted_ledger(
            &before_repeat,
            &bench.vessels[0],
            &repeat,
            None,
            "zero-time endpoint repeat",
        );
        let salt = apply_with_ledger(
            &mut bench,
            &mut stack,
            "add v1 NaCl 0.0001mol",
            "nonacid spectator dose",
        );
        assert_eq!(
            gas_event_moles(&salt, false),
            0.0,
            "spectator replay: {salt:?}"
        );
    }
    assert!(
        yields.windows(2).all(|pair| pair[1] - pair[0] > 1e-5),
        "{yields:?}"
    );
}

#[test]
fn competing_base_consumes_acid_before_a_fast_carbonate_gas_parcel() {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    for text in [
        "add v1 water 250mL",
        "add v1 NaHCO3 0.004mol",
        "add v1 NaOH 0.01mol",
    ] {
        apply_with_ledger(&mut bench, &mut stack, text, "competing base setup");
    }
    let events = apply_with_ledger(
        &mut bench,
        &mut stack,
        "add v1 HCl 0.0005mol",
        "competing base acid",
    );
    assert_eq!(gas_event_moles(&events, false), 0.0, "{events:?}");
    assert!(bench.vessels[0].solution.as_ref().unwrap().ph > 10.0);
}

#[test]
fn low_strong_acid_endpoint_is_bounded_in_both_reagent_orders() {
    // This compares qualitative admission and conservative reagent budgets.
    // The curated partition does not claim order-independent empirical yield.
    for (first, second) in [
        ("add v1 NaHCO3 0.004mol", "add v1 HCl 0.0005mol"),
        ("add v1 HCl 0.0005mol", "add v1 NaHCO3 0.004mol"),
    ] {
        let mut bench = Bench::new();
        let mut stack = production_stack();
        apply_with_ledger(&mut bench, &mut stack, "add v1 water 250mL", "order setup");
        apply_with_ledger(&mut bench, &mut stack, first, "first reagent");
        let events = apply_with_ledger(&mut bench, &mut stack, second, "second reagent");
        let gas = gas_event_moles(&events, false);
        assert!(
            gas > 1e-6 && gas <= 0.0005 + 1e-10,
            "first={first}, second={second}, gas={gas}, events={events:?}"
        );
    }
}
