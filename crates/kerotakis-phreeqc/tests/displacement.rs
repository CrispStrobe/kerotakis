//! The metallic state: displacement by the activity series, computed over
//! the activities the aqueous engine reports, and checked against the
//! engine's own data where it has any.

#![cfg(feature = "engine")]

use kerotakis_core::displacement::{self, SERIES};
use kerotakis_core::*;
use kerotakis_phreeqc::derived;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    let aqueous = PhreeqcEquilibrator::new().expect("engine");
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(DisplacementEquilibrator::wrapping(Box::new(aqueous))),
        Box::new(StateEquilibrator),
        Box::new(HonestyEquilibrator),
    ])
}

fn add(bench: &mut Bench, stack: &mut SolverStack, key: &str, moles: f64) -> Vec<Event> {
    bench
        .step_with(
            Operator::Add {
                vessel: VesselId(0),
                species: SpeciesId::new(key),
                moles: Moles(moles),
                at: None,
            },
            stack,
            &PermissiveScreen,
        )
        .expect("step")
}

/// Run a sequence of (species, moles) additions into 100 mL of water and
/// hand back the bench and the last step's events.
fn run(additions: &[(&str, f64)]) -> (Bench, Vec<Event>) {
    let mut stack = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut stack, "water", 5.55);
    let mut last = Vec::new();
    for (key, moles) in additions {
        last = add(&mut bench, &mut stack, key, *moles);
    }
    (bench, last)
}

fn moles_of(bench: &Bench, key: &str, phase: Phase) -> f64 {
    bench
        .vessel(VesselId(0))
        .expect("vessel")
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

fn vessel(bench: &Bench) -> &Vessel {
    bench.vessel(VesselId(0)).expect("vessel")
}

/// Magnesium into copper sulfate: copper comes out as the metal, the
/// magnesium goes in as its ion, and the copper sulfate's blue is gone.
/// The amount is the copper that was there, not the magnesium that was
/// offered — the limiting reagent decides, by electron count.
#[test]
fn magnesium_displaces_copper_from_its_sulfate() {
    let (bench, events) = run(&[("CuSO4", 0.01), ("Mg", 0.02)]);
    // K40 put the copper hydroxy-sulfates in the registry, and a 0.1 mol/L
    // copper sulfate solution at pH 3.9 is supersaturated in antlerite by
    // about 0.8 log units, so the bench precipitates 1.11e-5 mol of it. That
    // is 3.33e-5 mol of copper (three per formula unit) parked in a solid
    // before the magnesium ever arrives, and it is exactly the shortfall
    // below. Mass is conserved; the copper is not missing, it is elsewhere.
    //
    // A real beaker of copper sulfate stays clear blue, because nucleating a
    // basic sulfate is slow, not because it is disfavoured — which is why lab
    // stock solutions are acidified to stop it. The bench computes equilibrium
    // and has no nucleation, so it takes the thermodynamic answer. The
    // tolerance therefore states the principle the test was written for — the
    // copper that is AVAILABLE plates out, the limiting reagent decides — and
    // leaves the trace visible rather than pretending to a precision the
    // chemistry no longer has.
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Plated { species, onto, moles, .. }
                if species.0 == "Cu" && onto.0 == "Mg" && (moles.0 - 0.01).abs() < 4e-5
        )),
        "the available copper should plate out onto the magnesium: {events:?}"
    );
    assert!(
        (moles_of(&bench, "Cu", Phase::Solid) - 0.01).abs() < 4e-5,
        "copper metal in the vessel, less the antlerite trace"
    );
    assert!(
        // Half the magnesium, less what the solution's own acidity took as
        // hydrogen — the antlerite that deposited released those protons.
        (moles_of(&bench, "Mg", Phase::Solid) - 0.01).abs() < 4e-5,
        "half the magnesium is left, as the metal"
    );
    assert!(
        // Not zero any more: what is left is in equilibrium with the
        // antlerite, which is a solid the solution can still talk to.
        moles_of(&bench, "Cu+2", Phase::Aqueous) < 4e-5,
        "no copper(II) of consequence remains in solution: {:?}",
        vessel(&bench).contents
    );
    assert!(
        (moles_of(&bench, "Mg+2", Phase::Aqueous) - 0.01).abs() < 4e-5,
        "the magnesium that dissolved is in solution as its ion"
    );
    // The announcement this replaces must be gone: a metal is modelled now.
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("Displacement will not happen")
        )),
        "the 17bea5b marker must not fire once displacement computes: {events:?}"
    );
    // And the equation is the one a learner writes.
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::ReactionOccurred { equation, .. } if equation == "Mg + Cu+2 → Mg+2 + Cu"
        )),
        "{events:?}"
    );
}

/// Familiar-object recipes are not decorative shelf aliases: expansion feeds
/// the same metallic inventory and therefore the same computed activity-series
/// route as a direct canonical-species addition.
#[test]
fn localized_zinc_strip_reaches_the_displacement_solver() {
    let mut solvers = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut solvers, "water", 5.55);
    add(&mut bench, &mut solvers, "CuSO4", 0.01);
    let strip = script::parse_op("add v1 Zinkstreifen 1.3076g")
        .expect("localized material command")
        .expect("operator");
    let events = bench
        .step_with(strip, &mut solvers, &PermissiveScreen)
        .expect("computed strip addition");
    // No air: over twelve hours its oxygen would take part of the zinc.
    bench
        .step_with(
            script::parse_op("sweep v1 1bar")
                .expect("sweep")
                .expect("operator"),
            &mut solvers,
            &PermissiveScreen,
        )
        .expect("swept");
    // The ions have to diffuse to a strip (`displacement_rate`): stir it.
    // Zinc is in excess, or the last of both would take days to meet.
    let stirred = bench
        .step_with(
            script::parse_op("stir v1 600rpm 12h")
                .expect("stir")
                .expect("operator"),
            &mut solvers,
            &PermissiveScreen,
        )
        .expect("stirred strip");

    assert!(events.iter().any(|event| matches!(
        event,
        Event::MaterialAdded { recipe_id, .. } if recipe_id == "school/zinc-strip"
    )));
    assert!(
        stirred.iter().any(|event| matches!(
            event,
            Event::Plated { species, onto, moles, .. }
                // Same antlerite trace as above: see the note on
                // `magnesium_displaces_copper_from_its_sulfate`.
                if species.0 == "Cu" && onto.0 == "Zn" && (moles.0 - 0.01).abs() < 4e-5
        )),
        "the recipe-expanded zinc should plate the copper: {stirred:?}"
    );
}

/// Equilibrium has no memory: metal first or salt first, same final state.
///
/// This is the metamorphic test the handover asked for before trusting
/// any displacement number, and it is the one that would have caught a
/// wrapper that disturbed the aqueous solver's temperature fixed point.
/// Tolerances, from measurement (2026-08-20, 100 mL, both orders of
/// Zn/CuSO₄ and Mg/CuSO₄): temperature agreed to 1.7e-7 K, pH to 7e-10,
/// solute amounts to 4e-10 mol. Asserted with headroom at 1e-8 mol and
/// 1e-5 pH as `metamorphic.rs` does, and at 0.05 K for temperature —
/// *not* tighter, because 0.05 K is the aqueous solver's own fixed-point
/// convergence criterion and a tighter bound would be a claim about luck.
/// Still five times under the 0.19 K Hess violation of c1d493c, so that
/// fault could not hide here.
#[test]
fn displacement_does_not_depend_on_addition_order() {
    for (salt, metal, amount_salt, amount_metal) in [
        ("CuSO4", "Mg", 0.01, 0.02),
        ("CuSO4", "Zn", 0.05, 0.05),
        ("AgNO3", "Cu", 0.02, 0.05),
        ("FeSO4", "Zn", 0.02, 0.01),
    ] {
        let (a, _) = run(&[(salt, amount_salt), (metal, amount_metal)]);
        let (b, _) = run(&[(metal, amount_metal), (salt, amount_salt)]);
        let (va, vb) = (vessel(&a), vessel(&b));
        for p in &va.contents {
            let other = moles_of(&b, &p.species.0, p.phase);
            // Water is rebuilt from the solver's equilibrated mass each
            // solve; compare it relatively, as 5.55 mol is not 0.01 mol.
            let tolerance = if p.species.0 == "water" {
                1e-7 * p.moles.0
            } else {
                1e-8
            };
            assert!(
                (p.moles.0 - other).abs() < tolerance,
                "{metal}/{salt}: {} ({:?}) is {} one way and {other} the other",
                p.species,
                p.phase,
                p.moles.0
            );
        }
        let (sa, sb) = (
            va.solution.as_ref().expect("solution"),
            vb.solution.as_ref().expect("solution"),
        );
        assert!(
            (sa.ph - sb.ph).abs() < 1e-5,
            "{metal}/{salt}: pH {} vs {}",
            sa.ph,
            sb.ph
        );
        assert!(
            (va.temperature.0 - vb.temperature.0).abs() < 0.05,
            "{metal}/{salt}: final temperature {} K vs {} K — enthalpy has stopped being a state function",
            va.temperature.0,
            vb.temperature.0
        );
    }
}

/// Zinc into copper sulfate is the calorimetry practical: the heat is the
/// difference of two formation enthalpies, −218.7 kJ/mol, and 0.05 mol in
/// 100 mL of water warms it by q / Cp(water) to within the heat capacity
/// the metals carry.
#[test]
fn the_heat_of_displacement_is_computed_from_formation_enthalpies() {
    let (bench, events) = run(&[("CuSO4", 0.05), ("Zn", 0.05)]);
    let (from, to) = events
        .iter()
        .filter_map(|e| match e {
            Event::TemperatureChanged { from, to, .. } => Some((from.0, to.0)),
            _ => None,
        })
        .next_back()
        .expect("the step announces its temperature change");
    let rise = to - from;
    assert!(
        (to - vessel(&bench).temperature.0).abs() < 1e-9,
        "the announced end temperature is the vessel's"
    );
    // q = 218.7 kJ/mol × 0.05 mol = 10.93 kJ; Cp ≈ 5.55 mol × 75.3 J/K
    // (plus ~25 J/K of metal) ≈ 443 J/K → 24.7 K. Asserted as a band
    // rather than a figure, because the exact Cp depends on which portions
    // the registry gives a heat capacity.
    assert!(
        (22.0..28.0).contains(&rise),
        "zinc into copper sulfate should warm 100 mL by ~25 K, got {rise:.2} K ({from:.2} → {to:.2})"
    );
    // One step tells one reaction-heat story, not one per solve. (The
    // mixing pass may announce its own small change first — cold zinc
    // into a warm beaker — and that is a different, real event.)
    let big = events
        .iter()
        .filter(|e| matches!(e, Event::TemperatureChanged { from, to, .. } if (to.0 - from.0).abs() > 1.0))
        .count();
    assert_eq!(big, 1, "{events:?}");
}

/// Magnesium in dilute acid: hydrogen, not copper, and it leaves.
#[test]
fn a_reactive_metal_dissolves_in_acid_with_hydrogen() {
    let (bench, events) = run(&[("HCl", 0.1), ("Mg", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::GasEvolved { species, moles, .. }
                if species.0 == "H2" && (moles.0 - 0.02).abs() < 1e-9
        )),
        "0.02 mol of hydrogen per 0.02 mol of magnesium: {events:?}"
    );
    assert!(
        moles_of(&bench, "Mg", Phase::Solid) < 1e-12,
        "all the magnesium dissolved"
    );
    let ph = vessel(&bench).solution.as_ref().expect("solution").ph;
    // 0.06 mol of acid left in 0.1 kg of water: 0.6 mol/kgw, pH ≈ 0.2.
    assert!(
        (0.0..0.5).contains(&ph),
        "the acid the magnesium consumed is gone and the rest is still there: pH {ph}"
    );
    // The acid the metal consumed must not be booked again as a
    // neutralisation: that would add 5.7 kJ that no reaction released.
    // ΔH = −466.85 kJ/mol × 0.02 = 9.34 kJ over ~418 J/K ≈ 22 K.
    let rise = vessel(&bench).temperature.0 - 298.15;
    assert!(
        (19.0..25.0).contains(&rise),
        "heat of Mg + 2H+ → Mg2+ + H2 alone, got {rise:.2} K"
    );
}

/// Copper in dilute acid does nothing — and the bench says that as a
/// result about copper, with the reason, not as a gap in the lab.
#[test]
fn a_noble_metal_in_acid_is_reported_inert_not_unmodelled() {
    let (bench, events) = run(&[("HCl", 0.1), ("Cu", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Inert { species, why, .. }
                if species.0 == "Cu" && why.contains("above hydrogen")
        )),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::NotYetModeled { .. })),
        "a computed negative is not a modelling gap: {events:?}"
    );
    assert!((moles_of(&bench, "Cu", Phase::Solid) - 0.02).abs() < 1e-12);
}

/// The series grid has negative cells too: silver does not displace
/// copper.
#[test]
fn the_less_reactive_metal_does_not_displace_the_more_reactive_ion() {
    let (bench, events) = run(&[("CuSO4", 0.01), ("Ag", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Inert { species, why, .. } if species.0 == "Ag" && why.contains("above copper")
        )),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, Event::Plated { .. })),
        "nothing plates: {events:?}"
    );
    // The copper stays in solution because silver cannot take it, less the
    // antlerite trace the solution deposits on its own — see the note on
    // `magnesium_displaces_copper_from_its_sulfate`.
    assert!((moles_of(&bench, "Cu+2", Phase::Aqueous) - 0.01).abs() < 4e-5);
}

/// Magnesium in brine has nothing to displace, and what it would do
/// instead — react slowly with the water — is a rate this lab does not
/// compute. That is a gap, and it is named as one.
#[test]
fn a_metal_with_nothing_to_displace_names_the_unmodelled_rate() {
    let (bench, events) = run(&[("NaCl", 0.1), ("Mg", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("reaction with water itself")
        )),
        "{events:?}"
    );
    let magnesium = moles_of(&bench, "Mg", Phase::Solid);
    assert!(
        (magnesium - 0.02).abs() < 1e-12,
        "unreacted magnesium must remain solid: actual={magnesium:.16e} mol; contents={:?}; events={events:?}",
        vessel(&bench).contents
    );
    assert!(
        moles_of(&bench, "Mg+2", Phase::Aqueous) < 1e-12,
        "the metal must not be booked as its cation any more: {:?}",
        vessel(&bench).contents
    );
}

/// The strongest reductant takes the most noble ion first: zinc into a
/// mixed silver/copper solution plates silver before copper.
#[test]
fn the_series_orders_competing_oxidants() {
    let (bench, events) = run(&[("AgNO3", 0.01), ("CuSO4", 0.01), ("Zn", 0.005)]);
    // 0.005 mol Zn gives 0.01 mol of electrons: exactly the silver.
    assert!(
        (moles_of(&bench, "Ag", Phase::Solid) - 0.01).abs() < 1e-6,
        "all the silver, {events:?}"
    );
    assert!(
        moles_of(&bench, "Cu", Phase::Solid) < 1e-6,
        "and none of the copper yet: {:?}",
        vessel(&bench).contents
    );
}

/// A metal in contact with its own ion is an electrode, and the potential
/// the bench reports is that electrode's, not the air's.
#[test]
fn a_metal_in_its_own_solution_pins_the_potential() {
    let (bench, _) = run(&[("CuSO4", 0.01), ("Cu", 0.01)]);
    let v = vessel(&bench);
    let info = v.solution.as_ref().expect("solution");
    let eh = info.eh_volts(v.temperature.0).expect("pe is reported");
    // E = 0.342 + 0.0296·log a(Cu²⁺); a ≈ 0.03 at 0.1 mol/kgw with γ ≈ 0.3.
    assert!(
        (0.28..0.33).contains(&eh),
        "the Cu/Cu²⁺ electrode should sit near +0.30 V, got {eh:.3} V"
    );
    let routing = &info.provenance.as_ref().expect("provenance").routing;
    assert!(
        routing.contains("Nernst"),
        "the provenance says where the potential came from: {routing}"
    );
}

/// The engine's own data agrees with the curated series.
///
/// wateq4f defines AgMetal and ZnMetal as phases, with log K for
/// `M = Mⁿ⁺ + n e⁻`. That is −nE°/(RT ln10/F) at 25 °C, so the database
/// is an independent check on the E° table this module carries: the two
/// routes to the same number must agree, and they do to within a
/// millivolt. (CuMetal is written on the Cu⁺ couple and cannot be compared
/// directly; minteq.v4 and pitzer define no metal phases at all, and no
/// shipped dataset has iron or magnesium — which is why the series is a
/// module of its own rather than an EQUILIBRIUM_PHASES line.)
#[test]
fn the_series_agrees_with_the_database_where_the_database_has_an_opinion() {
    let idx = derived::index_for("wateq4f");
    const SLOPE: f64 = 0.059_16;
    for (phase, metal) in [("AgMetal", "Ag"), ("ZnMetal", "Zn")] {
        let log_k = idx
            .phases
            .get(phase)
            .and_then(|p| p.log_k)
            .unwrap_or_else(|| panic!("wateq4f should define {phase}"));
        let couple = displacement::couple_of_metal(metal).expect("in the series");
        let e0_from_database = -log_k * SLOPE / couple.electrons;
        assert!(
            (e0_from_database - couple.e0_volts).abs() < 1e-3,
            "{metal}: wateq4f's {phase} gives E° {e0_from_database:+.4} V, the series carries {:+.4} V",
            couple.e0_volts
        );
    }
    // And those phases must never be offered to the solver: the electrons
    // are this module's to account for.
    for phase in ["AgMetal", "CuMetal", "ZnMetal"] {
        assert!(
            derived::phase_by_name(phase).is_none(),
            "{phase} must not be a candidate phase"
        );
    }
    for metal in SERIES.iter().filter(|c| c.reduced_phase == Phase::Solid) {
        assert!(
            derived::role(metal.reduced).is_none(),
            "{} must not book as its cation",
            metal.reduced
        );
    }
}

/// Build two half-cells on one bench: (metal, salt, moles of salt) each in
/// 100 mL, and return the bench.
fn half_cells(left: (&str, &str, f64), right: (&str, &str, f64)) -> (Bench, SolverStack) {
    let mut stack = stack();
    let mut bench = Bench::new();
    bench
        .step_with(
            Operator::NewVessel { kind: None },
            &mut stack,
            &PermissiveScreen,
        )
        .expect("v2");
    for (v, (metal, salt, moles)) in [(VesselId(0), left), (VesselId(1), right)] {
        for (key, n) in [("water", 5.55), (salt, moles), (metal, 0.05)] {
            bench
                .step_with(
                    Operator::Add {
                        vessel: v,
                        species: SpeciesId::new(key),
                        moles: Moles(n),
                        at: None,
                    },
                    &mut stack,
                    &PermissiveScreen,
                )
                .expect("step");
        }
    }
    (bench, stack)
}

fn wire(bench: &mut Bench, stack: &mut SolverStack) -> Vec<Event> {
    bench
        .step_with(
            Operator::Cell {
                a: VesselId(0),
                b: VesselId(1),
            },
            stack,
            &PermissiveScreen,
        )
        .expect("cell")
}

/// The Daniell cell. Zinc in zinc sulfate, copper in copper sulfate, a
/// voltmeter across them: +1.10 V, zinc the anode, whichever side it was
/// wired to — and nothing in either beaker changes, because no current
/// flows.
#[test]
fn the_daniell_cell_reads_about_one_point_one_volts() {
    let (mut bench, mut stack) = half_cells(("Zn", "ZnSO4", 0.1), ("Cu", "CuSO4", 0.1));
    let before = serde_json::to_string(&bench.vessels).unwrap();
    let events = wire(&mut bench, &mut stack);
    let (anode, volts, standard, notation) = events
        .iter()
        .find_map(|e| match e {
            Event::CellVoltage {
                anode,
                volts,
                standard_volts,
                notation,
                ..
            } => Some((*anode, *volts, *standard_volts, notation.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(anode, VesselId(0), "zinc is the anode");
    assert_eq!(notation, "Zn | Zn+2 ‖ Cu+2 | Cu");
    assert!(
        (standard - 1.1037).abs() < 1e-4,
        "E° from the series: {standard}"
    );
    // Equal molalities: the Nernst terms nearly cancel, leaving the γ
    // ratio of two 2+ sulfates at 1 mol/kgw — a few millivolts.
    assert!(
        (1.07..1.13).contains(&volts),
        "Daniell should read ~1.10 V, got {volts:.4}"
    );
    assert_eq!(
        before,
        serde_json::to_string(&bench.vessels).unwrap(),
        "reading a voltmeter must not change either beaker"
    );

    // Wired the other way round, the same cell with the same anode.
    let events = bench
        .step_with(
            Operator::Cell {
                a: VesselId(1),
                b: VesselId(0),
            },
            &mut stack,
            &PermissiveScreen,
        )
        .expect("cell");
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::CellVoltage { anode, volts: v, .. } if *anode == VesselId(0) && (v - volts).abs() < 1e-12
        )),
        "{events:?}"
    );
}

/// The activities reach the equation: make the copper side ten times
/// more dilute and the cell drops. Ideal solutions would drop by
/// (RT ln10 / 2F) · log 10 = 29.6 mV; the bench drops 17.6 mV, because
/// the speciation knows what a concentration does not — at 1 mol/kgw
/// most of the copper is paired with sulfate, and diluting it frees a
/// larger share, so the *activity* ratio is nearer 4 than 10. If the cell
/// read 1.10 V regardless, Nernst would be decoration; if it dropped
/// exactly 29.6 mV, it would be Nernst over concentrations.
#[test]
fn the_cell_voltage_moves_with_activity_not_concentration() {
    let (mut a, mut sa) = half_cells(("Zn", "ZnSO4", 0.1), ("Cu", "CuSO4", 0.1));
    let (mut b, mut sb) = half_cells(("Zn", "ZnSO4", 0.1), ("Cu", "CuSO4", 0.01));
    let volts = |events: &[Event]| {
        events
            .iter()
            .find_map(|e| match e {
                Event::CellVoltage { volts, .. } => Some(*volts),
                _ => None,
            })
            .expect("a cell")
    };
    let (ea, eb) = (volts(&wire(&mut a, &mut sa)), volts(&wire(&mut b, &mut sb)));
    let drop = ea - eb;
    assert!(
        drop > 0.005,
        "dilution must lower the cell: {ea:.4} → {eb:.4}"
    );
    assert!(
        drop < 0.0296 * 0.9,
        "a drop of the full ideal 29.6 mV would mean concentrations reached the equation, not activities: {:.1} mV",
        drop * 1000.0
    );
    // And the drop is exactly what the two reported activities dictate.
    let ca = displacement::electrode(a.vessel(VesselId(1)).unwrap()).unwrap();
    let cb = displacement::electrode(b.vessel(VesselId(1)).unwrap()).unwrap();
    assert!(
        (drop - (ca.volts - cb.volts)).abs() < 1e-9,
        "the cell moved by something other than its cathode: {drop} vs {}",
        ca.volts - cb.volts
    );
    assert!(
        ca.activity / cb.activity < 6.0,
        "tenfold in molality, less in activity — got a ratio of {:.2}",
        ca.activity / cb.activity
    );
}

/// Silver against copper: the other school cell, +0.46 V by the series.
#[test]
fn copper_against_silver_reads_the_series_difference() {
    let (mut bench, mut stack) = half_cells(("Cu", "CuSO4", 0.1), ("Ag", "AgNO3", 0.1));
    let events = wire(&mut bench, &mut stack);
    let (anode, volts, standard) = events
        .iter()
        .find_map(|e| match e {
            Event::CellVoltage {
                anode,
                volts,
                standard_volts,
                ..
            } => Some((*anode, *volts, *standard_volts)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(anode, VesselId(0), "copper is the anode against silver");
    assert!((standard - 0.4577).abs() < 1e-4, "{standard}");
    // Ag⁺ enters at n = 1 and Cu²⁺ at n = 2, so the Nernst terms do not
    // cancel at equal molality, and they do not cancel the way an ideal
    // calculation says either: free Cu²⁺ sits far below its molality in
    // 1 mol/kgw sulfate, which *raises* the cell above E°. The number is
    // whatever the two electrodes say — checked as the identity
    // E = E(cathode) − E(anode) over the reported activities, each vessel
    // at its own temperature — and bounded only loosely.
    let anode_e = displacement::electrode(bench.vessel(VesselId(0)).unwrap()).unwrap();
    let cathode_e = displacement::electrode(bench.vessel(VesselId(1)).unwrap()).unwrap();
    assert!(
        (volts - (cathode_e.volts - anode_e.volts)).abs() < 1e-9,
        "{volts} vs {} − {}",
        cathode_e.volts,
        anode_e.volts
    );
    assert!(
        (0.40..0.52).contains(&volts),
        "copper–silver should read within ~50 mV of its E° 0.458 V, got {volts:.4}"
    );
}

/// A beaker without a half-cell is said to be one, with the reason; and
/// that is a statement about the beaker, not a gap.
#[test]
fn a_vessel_without_an_electrode_is_not_a_half_cell() {
    // Copper in brine: a metal, no ion of its own.
    let (mut bench, mut stack) = half_cells(("Cu", "NaCl", 0.1), ("Zn", "ZnSO4", 0.1));
    let events = wire(&mut bench, &mut stack);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::NoCell { a, why, .. } if *a == VesselId(0) && why.contains("none of its ion")
        )),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::NotYetModeled { .. } | Event::CellVoltage { .. })),
        "{events:?}"
    );
}

/// The accessor the electrolysis layer builds on: what electrode is in
/// this vessel, at what potential.
#[test]
fn a_vessel_exposes_its_electrode() {
    let (bench, _) = run(&[("CuSO4", 0.1), ("Cu", 0.05)]);
    let e = displacement::electrode(vessel(&bench)).expect("a copper electrode");
    assert_eq!(e.couple.reduced, "Cu");
    assert_eq!(e.label(), "Cu | Cu+2");
    assert!(
        e.activity > 0.0 && e.activity < 1.0,
        "γ < 1 at 1 mol/kgw: {}",
        e.activity
    );
    assert!((0.28..0.34).contains(&e.volts), "{}", e.volts);
    let (bench, _) = run(&[("NaCl", 0.1), ("Cu", 0.05)]);
    assert!(displacement::electrode(vessel(&bench)).is_none());
}

/// A silver wire beside silver chloride is the reference electrode: the salt
/// holds the free silver at Ksp / a(Cl-), whatever little of it there is.
/// E° is 0.2223 V, and the mean activity coefficient of potassium chloride is
/// 0.770 at 0.1 mol/kg and 0.604 at 1 (Robinson and Stokes), which makes
/// 0.288 V and 0.235 V. Lead on lead sulfate, E° = -0.359 V, is the same
/// thing in a car battery. A skin of hydroxide does not make one.
#[test]
fn a_metal_beside_its_own_salt_is_a_reference_electrode() {
    for (chloride, expected) in [(0.01, 0.288), (0.1, 0.235)] {
        let (bench, _) = run(&[("KCl", chloride), ("AgCl", 0.005), ("Ag", 0.01)]);
        let e = displacement::open_circuit_electrode(vessel(&bench)).expect("a silver electrode");
        assert!(
            (e.volts - expected).abs() < 0.006,
            "{chloride} mol KCl: {} V, measured {expected}",
            e.volts
        );
    }
    let (bench, _) = run(&[("KCl", 0.01), ("AgCl", 0.005), ("Ag", 0.01)]);
    let e = displacement::open_circuit_electrode(vessel(&bench)).expect("a silver electrode");
    assert_eq!(e.label(), "Ag | AgCl | Ag+");
    assert!(
        displacement::electrode(vessel(&bench)).is_none(),
        "read on a trace, never plated from one"
    );

    let (bench, _) = run(&[("Na2SO4", 0.01), ("PbSO4", 0.005), ("Pb", 0.01)]);
    let e = displacement::open_circuit_electrode(vessel(&bench)).expect("a lead electrode");
    assert!((-0.34..-0.29).contains(&e.volts), "{}", e.volts);

    let (bench, _) = run(&[("NaCl", 0.01), ("Mg(OH)2", 0.005), ("Mg", 0.01)]);
    let e = displacement::open_circuit_electrode(vessel(&bench));
    assert!(e.is_none_or(|e| e.salt.is_none()));
}

/// Two copper electrodes, two strengths of copper sulfate: E° cancels
/// exactly and what is left is the Nernst term alone — a few tens of
/// millivolts, with the dilute side as the anode, because copper there
/// would rather dissolve to raise its ion than the strong side would. The
/// purest demonstration that the voltage is made of activities.
#[test]
fn a_concentration_cell_is_the_nernst_term_alone() {
    let (mut bench, mut stack) = half_cells(("Cu", "CuSO4", 0.01), ("Cu", "CuSO4", 0.1));
    let events = wire(&mut bench, &mut stack);
    let (anode, volts, standard) = events
        .iter()
        .find_map(|e| match e {
            Event::CellVoltage {
                anode,
                volts,
                standard_volts,
                ..
            } => Some((*anode, *volts, *standard_volts)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{events:?}"));
    assert_eq!(standard, 0.0, "same couple both sides: E° cancels");
    assert_eq!(anode, VesselId(0), "the dilute side is the anode");
    assert!(
        (0.005..0.040).contains(&volts),
        "a tenfold concentration cell is tens of millivolts, got {:.1} mV",
        volts * 1000.0
    );
}

/// Hydrogen has to form on the metal, and that costs an overpotential.
///
/// Zinc in strong acid clears its 0.72 V barrier by a few hundredths of a
/// volt and reacts, with the bench saying the rate is marginal. Zinc in
/// vinegar does not: pH 3 moves the hydrogen line to −0.18 V and the
/// 0.58 V left cannot pay for hydrogen on zinc — blocked on the timescale
/// of a lesson, said as *kinetics*, in different words from copper's
/// thermodynamic refusal. Magnesium in the same vinegar fizzes, because
/// 2.2 V pays for anything.
#[test]
fn the_hydrogen_overpotential_gates_acid_on_the_metal_it_forms_on() {
    // Strong acid: reacts, marginally.
    let (bench, events) = run(&[("HCl", 0.1), ("Zn", 0.02)]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "H2")),
        "zinc in hydrochloric acid fizzes: {events:?}"
    );
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("how fast zinc fizzes")
        )),
        "and the margin is named as a rate the lab does not compute: {events:?}"
    );
    assert!(moles_of(&bench, "Zn", Phase::Solid) < 1e-12);

    // Vinegar: blocked, and blocked is said as kinetics.
    let (bench, events) = run(&[("CH3COOH", 0.1), ("Zn", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Inert { species, why, .. }
                if species.0 == "Zn" && why.contains("Kinetically blocked") && why.contains("overpotential")
        )),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(e, Event::GasEvolved { .. })),
        "no hydrogen: {events:?}"
    );
    assert!((moles_of(&bench, "Zn", Phase::Solid) - 0.02).abs() < 1e-12);

    // The same vinegar dissolves magnesium without a second thought.
    let (bench, events) = run(&[("CH3COOH", 0.1), ("Mg", 0.02)]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "H2")),
        "{events:?}"
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("how fast")
        )),
        "magnesium's margin is not marginal: {events:?}"
    );
    assert!(moles_of(&bench, "Mg", Phase::Solid) < 1e-12);
}

/// Copper's refusal and zinc's are different refusals, and the words
/// must not blur them: one is the series, the other is a rate.
#[test]
fn thermodynamic_and_kinetic_refusals_are_told_apart() {
    let why = |metal: &str| {
        let (_, events) = run(&[("CH3COOH", 0.1), (metal, 0.02)]);
        events
            .iter()
            .find_map(|e| match e {
                Event::Inert { why, .. } => Some(why.clone()),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{metal}: {events:?}"))
    };
    let copper = why("Cu");
    let zinc = why("Zn");
    assert!(copper.contains("above hydrogen") && !copper.contains("Kinetically"));
    assert!(zinc.contains("Kinetically blocked") && !zinc.contains("above hydrogen"));
}

/// Lead is where the overpotential stops being a footnote. The series
/// says lead dissolves in dilute acid — E° −0.126 V is below hydrogen —
/// and a lead-acid accumulator sits in sulfuric acid for years because
/// hydrogen on lead costs 0.88 V that 0.13 V cannot pay. Blocked by a
/// factor of seven, said as kinetics; and the same lead is displaced by
/// zinc without any such trouble, because no gas has to form for that.
#[test]
fn lead_in_acid_is_the_accumulator_not_fizzing() {
    let (bench, events) = run(&[("HCl", 0.1), ("Pb", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Inert { species, why, .. }
                if species.0 == "Pb" && why.contains("Kinetically blocked") && why.contains("0.88")
        )),
        "{events:?}"
    );
    assert!(!events.iter().any(|e| matches!(e, Event::GasEvolved { .. })));
    assert!((moles_of(&bench, "Pb", Phase::Solid) - 0.02).abs() < 1e-12);

    let (bench, events) = run(&[("Pb(NO3)2", 0.01), ("Zn", 0.02)]);
    assert!(
        events.iter().any(|e| matches!(
            e,
            Event::Plated { species, onto, moles, .. }
                if species.0 == "Pb" && onto.0 == "Zn" && (moles.0 - 0.01).abs() < 1e-9
        )),
        "zinc plates lead: {events:?}"
    );
    assert!((moles_of(&bench, "Zn", Phase::Solid) - 0.01).abs() < 1e-9);
}

/// A weak acid's titratable protons are not its charge.
///
/// `oxidant_available` reads unspent acidity off `−solute_charge`. That was
/// the whole of the vessel's acidity for exactly as long as the aqueous
/// readback stripped every weak acid of its proton before the ledger saw
/// it: 0.1 mol of acetic acid arrived as 0.1 mol of acetate ion, net charge
/// −0.1, and the proxy read the right number by coincidence.
///
/// Once the ledger carries CH3COOH as CH3COOH, the same beaker reads a net
/// charge of about −1e-3, because that is all that is dissociated at any
/// instant. It still dissolves magnesium down to 0.1 mol of protons,
/// because the acid keeps dissociating as the metal consumes what is free.
///
/// The amount is the assertion. A test that only checked "some magnesium
/// dissolves" would pass on the free 1e-3 and miss the whole defect.
#[test]
fn vinegar_spends_its_bound_protons_and_then_runs_out() {
    // 0.1 mol of acid is 0.1 mol of protons: enough for 0.05 mol of a
    // divalent metal, and no more.
    let (bench, _) = run(&[("CH3COOH", 0.1), ("Mg", 0.04)]);
    assert!(
        moles_of(&bench, "Mg", Phase::Solid) < 1e-9,
        "0.1 mol of acid has protons enough for 0.04 mol of magnesium"
    );

    // Ten times less acid, and the metal is what is left over rather than
    // what is consumed — the acid is the limiting reagent and the ledger
    // has to know it has been spent. Without the conversion of CH3COOH to
    // CH3COO- as its proton leaves, the acid would be an inexhaustible
    // source and this beaker would dissolve all 0.04 mol.
    let (bench, _) = run(&[("CH3COOH", 0.01), ("Mg", 0.04)]);
    let left = moles_of(&bench, "Mg", Phase::Solid);
    assert!(
        left > 0.03,
        "0.01 mol of acid can only reach 0.005 mol of magnesium, so most of \
         the 0.04 mol must remain — {left:.5} mol left"
    );
}

fn ordered_read(
    bench: &mut Bench,
    stack: &mut SolverStack,
    positive: usize,
    negative: usize,
) -> Vec<Event> {
    let command = format!(
        "voltmeter positive v{} negative v{}",
        positive + 1,
        negative + 1
    );
    bench
        .step_with(
            kerotakis_core::script::parse_op(&command).unwrap().unwrap(),
            stack,
            &PermissiveScreen,
        )
        .expect("ordered voltmeter")
}

fn signed_volts(events: &[Event]) -> f64 {
    events
        .iter()
        .find_map(|event| match event {
            Event::VoltmeterRead { volts, .. } => Some(*volts),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no signed readout: {events:?}"))
}

#[test]
fn signed_leads_reverse_without_changing_the_admitted_cell_or_its_activities() {
    for (left, right) in [
        (("Zn", "ZnSO4", 0.0001), ("Zn", "ZnSO4", 0.01)),
        (("Cu", "CuSO4", 0.01), ("Cu", "CuSO4", 0.1)),
        (("Zn", "ZnSO4", 0.1), ("Cu", "CuSO4", 0.1)),
        (("Cu", "CuSO4", 0.1), ("Ag", "AgNO3", 0.1)),
    ] {
        let (mut bench, mut stack) = half_cells(left, right);
        let before = serde_json::to_string(&bench.vessels).unwrap();
        let ea = displacement::electrode(bench.vessel(VesselId(0)).unwrap()).unwrap();
        let eb = displacement::electrode(bench.vessel(VesselId(1)).unwrap()).unwrap();
        let forward_events = ordered_read(&mut bench, &mut stack, 0, 1);
        let forward = signed_volts(&forward_events);
        let reverse = signed_volts(&ordered_read(&mut bench, &mut stack, 1, 0));
        assert!(
            forward < 0.0 && reverse > 0.0,
            "{left:?} / {right:?}: {forward}, {reverse}"
        );
        assert_eq!(forward, -reverse, "same model, reversed leads");
        assert!((forward - (ea.volts - eb.volts)).abs() < 1e-12);
        assert_eq!(before, serde_json::to_string(&bench.vessels).unwrap());
        for events in [forward_events, wire(&mut bench, &mut stack)] {
            assert!(events.iter().any(
                |event| matches!(event, Event::CellVoltage { volts, .. } if *volts == forward.abs())
            ));
        }
        let legacy_reverse = bench
            .step_with(
                Operator::Cell {
                    a: VesselId(1),
                    b: VesselId(0),
                },
                &mut stack,
                &PermissiveScreen,
            )
            .unwrap();
        assert!(legacy_reverse.iter().any(
            |event| matches!(event, Event::CellVoltage { volts, .. } if *volts == forward.abs())
        ));
        assert!(!legacy_reverse
            .iter()
            .any(|event| matches!(event, Event::VoltmeterRead { .. })));
    }
}

#[test]
fn signed_leads_preserve_missing_electrode_and_invalid_pair_guards() {
    for (left, right) in [
        (("Cu", "NaCl", 0.1), ("Zn", "ZnSO4", 0.1)),
        (("Zn", "NaCl", 0.1), ("Cu", "CuSO4", 0.1)),
    ] {
        let (mut bench, mut stack) = half_cells(left, right);
        for (positive, negative) in [(0, 1), (1, 0)] {
            let events = ordered_read(&mut bench, &mut stack, positive, negative);
            assert!(events
                .iter()
                .any(|event| matches!(event, Event::NoCell { .. })));
            assert!(!events
                .iter()
                .any(|event| matches!(event, Event::VoltmeterRead { .. })));
        }
    }
    let (mut bench, mut stack) = half_cells(("Zn", "ZnSO4", 0.01), ("Cu", "CuSO4", 0.01));
    assert!(matches!(
        bench.step_with(
            Operator::Voltmeter {
                positive: VesselId(0),
                negative: VesselId(0)
            },
            &mut stack,
            &PermissiveScreen
        ),
        Err(BenchError::SelfTransfer)
    ));
    assert!(bench
        .step_with(
            Operator::Voltmeter {
                positive: VesselId(0),
                negative: VesselId(99)
            },
            &mut stack,
            &PermissiveScreen
        )
        .is_err());
}

#[test]
fn signed_equal_half_cells_read_zero_while_legacy_cell_keeps_its_refusal() {
    let (mut bench, mut stack) = half_cells(("Cu", "CuSO4", 0.01), ("Cu", "CuSO4", 0.01));
    for (positive, negative) in [(0, 1), (1, 0)] {
        let events = ordered_read(&mut bench, &mut stack, positive, negative);
        assert_eq!(signed_volts(&events), 0.0);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::NoCell { .. })));
    }
    assert!(wire(&mut bench, &mut stack)
        .iter()
        .any(|event| matches!(event, Event::NoCell { .. })));
}

// ── Heat-note ownership (2026-11-19) ────────────────────────────────────
//
// The displacement solver charges the formation-enthalpy heat of a metal
// + acid swap itself. The aqueous tail's whole-step balance used to see the
// same metal leave, fail to price the elemental solid (elemental metals are
// owned by displacement, never by `enthalpy::solid_route`), and announce
// "the reaction heat of this step is not modelled ... the temperature stays
// where the step began" while the thermometer had visibly risen by the
// displacement's heat. The swap is now booked as paid on the step snapshot.

fn heat_unpriced_notes(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|e| match e {
            Event::NotYetModeled { reason, what, .. } => {
                reason
                    .as_ref()
                    .is_some_and(|r| r.key == "not-modeled.aqueous-heat-unpriced")
                    || what.contains("reaction heat of this step is not modelled")
            }
            _ => false,
        })
        .count()
}

/// Production report: 1 g Mg (0.0099 mol consumed) in 0.1 mol HCl,
/// 25.00 -> 36.05 C. The note must go, the temperature must not move.
#[test]
fn magnesium_in_acid_states_no_false_unmodelled_heat() {
    let (bench, events) = run(&[("HCl", 0.1), ("Mg", 0.0099)]);
    assert_eq!(heat_unpriced_notes(&events), 0, "{events:?}");
    let t = vessel(&bench).temperature.0 - 273.15;
    // 0.0099 mol x 467 kJ/mol into 99.7 g of water, less the 10 J/K that the
    // acid takes from the water's heat capacity (-136 J/(K mol) at infinite
    // dilution): 25 + 4620 / 407 = 36.35 C. It was 36.05 C with the water's own.
    assert!(
        (t - 36.35).abs() < 0.15,
        "Mg + 2H+ heat alone, unchanged: expected ~36.35 C, got {t:.3} C"
    );
}

/// G-D3 (sweep D08): iron in copper sulfate. The displacement solver
/// prices the swap by its Hess sum and the beaker warms; any heat refusal
/// the aqueous tail still gives must neither blame the copper that swap
/// already paid for nor claim the temperature stayed where the step began.
#[test]
fn displacement_heat_refusal_names_only_unpaid_movers() {
    let (bench, events) = run(&[("CuSO4", 0.002), ("Fe", 0.005)]);
    assert!(moles_of(&bench, "Cu", Phase::Solid) > 0.0019, "{events:?}");
    assert!(
        vessel(&bench).temperature.0 > 298.3,
        "displacement heat must stand"
    );
    for e in &events {
        if let Event::NotYetModeled {
            reason: Some(r),
            what,
            ..
        } = e
        {
            if r.key.starts_with("not-modeled.aqueous-heat-unpriced") {
                assert_ne!(
                    r.key, "not-modeled.aqueous-heat-unpriced",
                    "paid step must use the remainder wording: {what}"
                );
                assert!(!what.contains(" Cu changed"), "{what}");
                assert!(!what.contains("temperature stays"), "{what}");
            }
        }
    }
}

/// Production report: 1 g Zn (0.0153 mol) in 0.1 mol HCl, 25.00 -> 30.64 C.
#[test]
fn zinc_in_acid_states_no_false_unmodelled_heat() {
    let (bench, events) = run(&[("HCl", 0.1), ("Zn", 1.0 / 65.38)]);
    assert_eq!(heat_unpriced_notes(&events), 0, "{events:?}");
    let t = vessel(&bench).temperature.0 - 273.15;
    assert!(
        (t - 30.64).abs() < 0.15,
        "Zn + 2H+ heat alone, unchanged: expected ~30.64 C, got {t:.3} C"
    );
}

/// A genuinely unpriced step keeps its refusal: bare sodium ion is charge-
/// balanced by engine hydroxide that no reagent supplied (`heat_quote`
/// declines on OH-), no other owner charged anything, and the temperature
/// stays where the step began.
#[test]
fn a_genuinely_unpriced_step_still_states_the_refusal() {
    let (bench, events) = run(&[("Na+", 0.1)]);
    assert!(heat_unpriced_notes(&events) >= 1, "{events:?}");
    assert!((vessel(&bench).temperature.0 - 298.15).abs() < 1e-6);
}

/// Every elemental metal the series does not list — aluminium in sulfuric acid
/// (in alkali and hydrochloric acid it dissolves), and whichever others the registry holds — says by
/// name that its dissolution is not computed, once, instead of sitting in
/// the beaker as a silent "nothing happens".
#[test]
fn metals_outside_the_series_say_so_once() {
    let unlisted: Vec<&str> = kerotakis_core::species::registry()
        .iter()
        .map(|d| d.key)
        .filter(|k| {
            displacement::is_elemental_metal(k) && displacement::couple_of_metal(k).is_none()
        })
        // Alkali and alkaline-earth metals react with the water itself on
        // their own routes; the class here is the quiet metals.
        .filter(|k| !["Li", "Na", "K", "Rb", "Cs", "Ca", "Sr", "Ba"].contains(k))
        .collect();
    assert!(
        unlisted.contains(&"Al"),
        "aluminium is the class's anchor case"
    );
    let said = |events: &[Event], key: &str| {
        events
            .iter()
            .filter(|e| matches!(e, Event::NotYetModeled { reason: Some(r), .. } if r.key == key))
            .count()
    };
    for medium in ["NaOH", "HCl", "H2SO4"] {
        // Aluminium in sodium hydroxide is no longer outside the model:
        // `amphoteric` dissolves it (pinned in `metal_reactivity.rs`).
        let quiet = unlisted
            .iter()
            .filter(|m| !(medium == "NaOH" && kerotakis_core::amphoteric::of_metal(m).is_some()));
        for metal in quiet.take(4) {
            let mut stack = stack();
            let mut bench = Bench::new();
            add(&mut bench, &mut stack, "water", 5.55);
            add(&mut bench, &mut stack, medium, 0.05);
            let first = add(&mut bench, &mut stack, metal, 0.005);
            // Aluminium has a measured rate in hydrochloric acid, so there the
            // bench says that it takes time.
            let key = if medium == "HCl" && *metal == "Al" {
                "not-modeled.acid-on-pieces"
            } else {
                "not-modeled.metal-outside-series"
            };
            assert_eq!(said(&first, key), 1, "{metal} in {medium}: {first:?}");
            // An echo is not news.
            let again = add(&mut bench, &mut stack, "water", 0.5);
            assert_eq!(
                said(&again, key),
                0,
                "{metal} in {medium} repeated: {again:?}"
            );
            // And no reaction is invented for it.
            assert!((moles_of(&bench, metal, Phase::Solid) - 0.005).abs() < 1e-12);
        }
    }
}

// ── A3: metals that react with cold water itself ──────────────────────

fn hydrogen_out(events: &[Event]) -> (f64, f64) {
    let mut evolved = 0.0;
    let mut contained = 0.0;
    for e in events {
        match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "H2" => evolved += moles.0,
            Event::GasContained { species, moles, .. } if species.0 == "H2" => contained += moles.0,
            _ => {}
        }
    }
    (evolved, contained)
}

/// Sodium, potassium and calcium dropped into plain water: the metal is
/// gone, its cation is in the glass (or, for calcium, partly as slaked
/// lime), half a mole of hydrogen per electron leaves as a gas event, the
/// water turns strongly alkaline, and the beaker warms by the Hess-sum
/// heat the module prices — with nothing left unpriced.
#[test]
fn water_reactive_metals_dissolve_in_plain_water() {
    for c in displacement::WATER_REACTIVE {
        let n0 = 0.01;
        let (bench, events) = run(&[(c.reduced, n0)]);
        let v = vessel(&bench);
        assert!(
            moles_of(&bench, c.reduced, Phase::Solid) < 1e-12,
            "{}: metal left {events:?}",
            c.reduced
        );
        let cation_total = moles_of(&bench, c.oxidised, Phase::Aqueous)
            + if c.reduced == "Ca" {
                moles_of(&bench, "Ca(OH)2", Phase::Solid)
            } else {
                0.0
            };
        assert!(
            (cation_total - n0).abs() < 1e-6,
            "{}: cation {cation_total}",
            c.reduced
        );
        let (evolved, contained) = hydrogen_out(&events);
        assert!(contained.abs() < 1e-15);
        assert!(
            (evolved - n0 * c.electrons / 2.0).abs() < 1e-9,
            "{}: hydrogen {evolved}",
            c.reduced
        );
        assert!(events.iter().any(|e| matches!(e,
            Event::ReactionOccurred { equation, .. } if equation.contains("H2O") && equation.contains("OH-"))));
        let ph = events
            .iter()
            .rev()
            .find_map(|e| match e {
                Event::SolutionCharacterized { ph, .. } => Some(*ph),
                _ => None,
            })
            .expect("solution characterised");
        assert!(ph > 11.5, "{}: pH {ph}", c.reduced);
        // The heat: q = -ΔH·n into ~100 g of water. Ca(OH)2 precipitating
        // afterwards moves it a little, so the bound is loose but signed.
        let q = -displacement::WaterReaction::enthalpy_kj_per_mol(c) * 1000.0 * n0;
        assert!(q > 0.0, "{} must be exothermic", c.reduced);
        let expected = q / (5.55 * 75.3);
        let rise = v.temperature.0 - 298.15;
        assert!(
            (rise - expected).abs() < 0.15 * expected,
            "{}: rose {rise} K, expected about {expected} K",
            c.reduced
        );
        assert_eq!(heat_unpriced_notes(&events), 0, "{events:?}");
    }
}

/// The Hess sums are the textbook ones: sodium in water is −184 kJ per
/// mole of sodium (Wagman 1982 formation enthalpies).
#[test]
fn sodium_in_water_releases_the_tabulated_enthalpy() {
    let na = displacement::water_couple_of_metal("Na").unwrap();
    let dh = displacement::WaterReaction::enthalpy_kj_per_mol(na);
    assert!((dh - -184.284).abs() < 0.01, "{dh}");
}

/// Every water-reactive couple sits below the water line, and nothing in
/// the acid series is listed twice.
#[test]
fn water_reactive_couples_sit_below_the_water_line() {
    for c in displacement::WATER_REACTIVE {
        assert!(c.e0_volts < displacement::WATER_REDUCTION_E0_VOLTS);
        assert!(displacement::couple_of_metal(c.reduced).is_none());
        assert!(kerotakis_core::species::lookup_key(c.reduced).is_some());
        assert!(kerotakis_core::species::lookup_key(c.oxidised).is_some());
    }
}

/// With acid already present the hydroxide is neutralised as it forms,
/// and the step's heat is the metal-in-acid sum: hotter than in water.
#[test]
fn sodium_in_acid_neutralises_and_warms_more_than_in_water() {
    let (water, _) = run(&[("Na", 0.01)]);
    let (acid, events) = run(&[("HCl", 0.05), ("Na", 0.01)]);
    assert!(moles_of(&acid, "Na", Phase::Solid) < 1e-12);
    assert!((hydrogen_out(&events).0 - 0.005).abs() < 1e-9);
    assert!(vessel(&acid).temperature.0 > vessel(&water).temperature.0 + 0.5);
    assert_eq!(heat_unpriced_notes(&events), 0, "{events:?}");
}

/// No water, no reaction: a lump of sodium on its own stays sodium.
#[test]
fn sodium_without_water_stays_sodium() {
    let mut stack = stack();
    let mut bench = Bench::new();
    let events = add(&mut bench, &mut stack, "Na", 0.01);
    assert!((moles_of(&bench, "Na", Phase::Solid) - 0.01).abs() < 1e-12);
    assert_eq!(hydrogen_out(&events), (0.0, 0.0));
}

/// A sealed vessel keeps the hydrogen in its headspace.
#[test]
fn potassium_in_a_sealed_vessel_keeps_its_hydrogen() {
    let mut stack = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut stack, "water", 5.55);
    bench
        .step_with(
            Operator::Seal {
                vessel: VesselId(0),
                headspace_volume: Liters(1.0),
            },
            &mut stack,
            &PermissiveScreen,
        )
        .expect("seal");
    let events = add(&mut bench, &mut stack, "K", 0.01);
    let (evolved, contained) = hydrogen_out(&events);
    assert_eq!(evolved, 0.0, "{events:?}");
    assert!((contained - 0.005).abs() < 1e-9, "{events:?}");
}

/// Magnesium is NOT in the class: its hydroxide coats the ribbon, so cold
/// water leaves it standing and says that rate is not modelled.
#[test]
fn magnesium_in_cold_water_still_stands() {
    let (bench, _) = run(&[("Mg", 0.01)]);
    assert!((moles_of(&bench, "Mg", Phase::Solid) - 0.01).abs() < 1e-12);
}

fn wait(bench: &mut Bench, stack: &mut SolverStack, seconds: f64) -> Vec<Event> {
    bench
        .step_with(Operator::Wait { seconds }, stack, &PermissiveScreen)
        .expect("wait")
}

fn inert_keys(events: &[Event]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::Inert {
                species,
                reason: Some(p),
                ..
            } => Some((species.0.clone(), p.key.clone())),
            _ => None,
        })
        .collect()
}

/// Iron (and any other metal) holding a measured acid-dissolution row in
/// 0.2 M HCl, then half an hour on the clock.
fn metal_in_dilute_hcl(metal: &str, moles: f64, seconds: f64) -> (Bench, Vec<Event>, Vec<Event>) {
    let mut stack = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut stack, "water", 5.55);
    add(&mut bench, &mut stack, "HCl", 0.02);
    let added = add(&mut bench, &mut stack, metal, moles);
    let waited = wait(&mut bench, &mut stack, seconds);
    (bench, added, waited)
}

/// D4 (2026-12-01 sweep): iron filings in 0.2 M HCl fizz on a lesson
/// timescale. The overpotential veto no longer speaks for iron — its
/// measured dissolution row does — and within thirty minutes iron(II) and
/// hydrogen appear, with no iron(III).
#[test]
fn iron_dissolves_in_dilute_hydrochloric_acid_at_its_measured_rate() {
    assert!(kerotakis_core::kinetics::acid_dissolution_row("Fe").is_some());
    let (bench, added, waited) = metal_in_dilute_hcl("Fe", 0.05, 1800.0);
    assert!(
        !inert_keys(&added)
            .iter()
            .any(|(s, k)| s == "Fe" && k == "inert.hydrogen-overpotential"),
        "iron is no longer vetoed: {added:?}"
    );
    let left = moles_of(&bench, "Fe", Phase::Solid);
    let gone = 0.05 - left;
    assert!(
        gone > 1e-5 && gone < 0.01,
        "a measurable, partial dissolution in 30 min, got {gone:e} mol"
    );
    assert!(
        waited.iter().any(|e| matches!(
            e,
            Event::GasProduced { species, reaction, .. }
                if species.0 == "H2" && reaction == "iron-acid-dissolution"
        )),
        "hydrogen from iron: {waited:?}"
    );
    assert!(
        moles_of(&bench, "Fe+3", Phase::Aqueous) < 1e-12,
        "H+ does not make iron(III)"
    );
}

/// G3 (2026-12-01 sweep): zinc in 0.2 M HCl dissolves slowly, with
/// hydrogen, at its measured rate (Pesha et al. 2023) instead of being
/// vetoed; zinc and protons are conserved into zinc(II) and H2.
#[test]
fn zinc_dissolves_slowly_in_dilute_hydrochloric_acid() {
    assert!(kerotakis_core::kinetics::acid_dissolution_row("Zn").is_some());
    let (bench, added, waited) = metal_in_dilute_hcl("Zn", 0.05, 1800.0);
    assert!(
        !inert_keys(&added)
            .iter()
            .any(|(s, k)| s == "Zn" && k == "inert.hydrogen-overpotential"),
        "zinc is no longer vetoed: {added:?}"
    );
    let gone = 0.05 - moles_of(&bench, "Zn", Phase::Solid);
    assert!(
        gone > 1e-5 && gone < 0.01,
        "a measurable, partial dissolution in 30 min, got {gone:e} mol"
    );
    let h2: f64 = waited
        .iter()
        .filter_map(|e| match e {
            Event::GasProduced {
                species,
                reaction,
                moles,
                ..
            } if species.0 == "H2" && reaction == "zinc-acid-dissolution" => Some(moles.0),
            _ => None,
        })
        .sum();
    // Air takes a little of the zinc, two for each oxygen molecule.
    let by_air: f64 = waited
        .iter()
        .filter_map(|e| match e {
            Event::Reacted {
                reaction, moles, ..
            } if reaction == "zinc-corrosion" => Some(2.0 * moles.0),
            _ => None,
        })
        .sum();
    assert!(by_air < 0.05 * gone, "{by_air:e} of {gone:e}");
    assert!(
        (h2 + by_air - gone).abs() < 1e-3 * gone,
        "one H2 per Zn: {h2:e} and {by_air:e} vs {gone:e}"
    );
}

/// The same row grows with time: an hour dissolves more than a minute.
#[test]
fn iron_in_dilute_acid_is_a_rate_not_an_equilibrium() {
    let (short, _, _) = metal_in_dilute_hcl("Fe", 0.05, 60.0);
    let (long, _, _) = metal_in_dilute_hcl("Fe", 0.05, 3600.0);
    let gone_short = 0.05 - moles_of(&short, "Fe", Phase::Solid);
    let gone_long = 0.05 - moles_of(&long, "Fe", Phase::Solid);
    assert!(gone_short >= 0.0 && gone_long > 5.0 * gone_short.max(1e-9));
}

/// A metal with no acid-dissolution row keeps the overpotential veto, word
/// for word, and waiting changes nothing.
#[test]
fn a_metal_without_a_rate_row_keeps_the_overpotential_veto() {
    assert!(kerotakis_core::kinetics::acid_dissolution_row("Pb").is_none());
    let (bench, added, waited) = metal_in_dilute_hcl("Pb", 0.02, 1800.0);
    assert!(
        inert_keys(&added)
            .iter()
            .any(|(s, k)| s == "Pb" && k == "inert.hydrogen-overpotential"),
        "{added:?}"
    );
    assert!(!waited.iter().any(|e| matches!(
        e,
        Event::GasProduced { species, .. } if species.0 == "H2"
    )));
    assert!((moles_of(&bench, "Pb", Phase::Solid) - 0.02).abs() < 1e-12);
}

/// Iron in plain water: no acid beyond the room's, so the row never runs.
#[test]
fn iron_in_neutral_water_does_not_dissolve_by_the_acid_row() {
    let mut stack = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut stack, "water", 5.55);
    add(&mut bench, &mut stack, "Fe", 0.05);
    let waited = wait(&mut bench, &mut stack, 1800.0);
    assert!(!waited.iter().any(|e| matches!(
        e,
        Event::GasProduced { species, .. } if species.0 == "H2"
    )));
    assert!(moles_of(&bench, "Fe+2", Phase::Aqueous) < 1e-9);
}

/// The hydrogen a metal drives off has left the beaker when the solution is
/// settled again. In 1 mol/kg acid, on a database that has no heat for it, the
/// balance missed it and said that part of the heat was not modelled.
#[test]
fn hydrogen_that_has_left_is_not_missing_from_the_heat() {
    let (_, events) = run(&[("HCl", 0.1), ("Mg", 0.01)]);
    assert!(
        !events.iter().any(|event| matches!(
            event,
            Event::NotYetModeled { reason: Some(r), .. }
                if r.key.starts_with("not-modeled.aqueous-heat-unpriced")
        )),
        "{events:?}"
    );
}

#[test]
fn zinc_in_sulfate_discloses_the_rate_extrapolation_only_on_reaction() {
    let notice = |events: &[Event]| {
        events.iter().any(|e| {
            matches!(e,
        Event::NotYetModeled { reason: Some(r), cause: ops::NotModelledCause::ModelBoundary, .. }
        if r.key == "not-modeled.zinc-sulfate-rate")
        })
    };
    let mut stack = stack();
    let mut bench = Bench::new();
    add(&mut bench, &mut stack, "water", 5.55);
    add(&mut bench, &mut stack, "H2SO4", 0.01);
    assert!(!notice(&wait(&mut bench, &mut stack, 60.0)));
    assert!(!notice(&add(&mut bench, &mut stack, "Zn", 0.05)));
    let waited = wait(&mut bench, &mut stack, 600.0);
    assert!(notice(&waited), "{waited:?}");
    assert!(waited.iter().any(|event| matches!(event,
        Event::GasProduced { species, reaction, moles, .. }
        if species.0 == "H2" && reaction == "zinc-acid-dissolution" && moles.0 > 0.0)));
    let (_, _, chloride) = metal_in_dilute_hcl("Zn", 0.05, 600.0);
    assert!(!notice(&chloride));
}

#[test]
fn aluminium_rate_has_limits_but_is_not_missing() {
    let (_, added, waited) = metal_in_dilute_hcl("Al", 0.005, 600.0);
    assert!(added.iter().any(|e| matches!(e, Event::NotYetModeled {
        cause: ops::NotModelledCause::ModelBoundary, reason: Some(r), ..
    } if r.key == "not-modeled.acid-on-pieces")));
    assert!(waited
        .iter()
        .any(|e| matches!(e, Event::Reacted { reaction, .. }
        if reaction == "aluminium-acid-dissolution")));
    assert!(waited.iter().any(|e| matches!(e, Event::NotYetModeled {
        cause: ops::NotModelledCause::ModelBoundary, reason: Some(r), ..
    } if r.key == "not-modeled.aluminium-acid-rate")));
}
