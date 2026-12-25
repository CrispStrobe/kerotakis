//! Acid–base chemistry through charge balance, titration to equivalence,
//! reaction heat in the energy balance, and the L0 veto in the full loop.

#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;
use kerotakis_safety::ReactiveGroupScreen;
#[path = "support/native_material_checks.rs"]
mod native_material_checks;

fn activity_domain_is_held(vessel: &Vessel) -> bool {
    vessel
        .solution
        .as_ref()
        .and_then(|solution| solution.provenance.as_ref())
        .and_then(|provenance| provenance.routing_phrase.as_ref())
        .is_some_and(|phrase| phrase.key == "routing.crystallisation-outside-activity-domain")
}

fn assert_native_carbonate_gas(events: &[Event]) -> f64 {
    assert!(
        !events.iter().any(|event| matches!(event,
            Event::ReactionOccurred { equation, .. }
                if equation.contains("NaHCO") || equation.contains("CaCO")
        )),
        "the selected native owner must not replay the molecular curated row"
    );
    let gas = native_material_checks::positive_co2_gas_out(events);
    assert!(
        gas > 1e-4,
        "the native route must produce actual outward CO2: {events:?}"
    );
    assert!(
        events.iter().any(|event| matches!(event,
            Event::NotYetModeled { reason: Some(reason), .. }
                if reason.key == "not-modeled.carbonate-fast-endpoint"
        )),
        "the bounded endpoint must retain its typed gas-yield modelling limit"
    );
    gas
}

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(CuratedEquilibrator),
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
        Box::new(HonestyEquilibrator),
    ])
}

fn add(
    bench: &mut Bench,
    stack: &mut SolverStack,
    v: VesselId,
    key: &str,
    moles: f64,
) -> Vec<Event> {
    bench
        .step_with(
            Operator::Add {
                vessel: v,
                species: SpeciesId::new(key),
                moles: Moles(moles),
                at: None,
            },
            stack,
            &ReactiveGroupScreen,
        )
        .expect("step")
}

fn ph(bench: &Bench, v: VesselId) -> f64 {
    bench
        .vessel(v)
        .unwrap()
        .solution
        .clone()
        .expect("characterised")
        .ph
}

#[test]
fn hydrochloric_acid_is_acidic() {
    // 0.001 mol HCl in 1 kg water → pH ≈ 3.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 55.51);
    add(&mut bench, &mut stack, v, "HCl", 0.001);
    let ph = ph(&bench, v);
    assert!(
        (ph - 3.0).abs() < 0.1,
        "0.001 m HCl should be pH ~3, got {ph}"
    );
}

#[test]
fn sodium_hydroxide_is_basic() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 55.51);
    add(&mut bench, &mut stack, v, "NaOH", 0.001);
    let ph = ph(&bench, v);
    assert!(
        (ph - 11.0).abs() < 0.2,
        "0.001 m NaOH should be pH ~11, got {ph}"
    );
}

#[test]
fn titration_walks_the_curve_to_equivalence() {
    // Strong acid titrated with strong base: acidic → equivalence (≈7) →
    // basic, all from charge balance against the same database.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 55.51);
    add(&mut bench, &mut stack, v, "HCl", 0.01);
    let start = ph(&bench, v);
    assert!(start < 2.3, "0.01 m strong acid, got pH {start}");

    add(&mut bench, &mut stack, v, "NaOH", 0.005);
    let halfway = ph(&bench, v);
    assert!(
        halfway > start && halfway < 3.0,
        "half-neutralised strong acid stays acidic, got pH {halfway}"
    );

    add(&mut bench, &mut stack, v, "NaOH", 0.005);
    let equivalence = ph(&bench, v);
    assert!(
        (equivalence - 7.0).abs() < 0.3,
        "equivalence point of strong-strong titration is ~7, got {equivalence}"
    );

    add(&mut bench, &mut stack, v, "NaOH", 0.001);
    let excess = ph(&bench, v);
    assert!(excess > 10.5, "excess base swings basic, got pH {excess}");
}

#[test]
fn dissolving_sodium_hydroxide_warms_the_water() {
    // 0.1 mol NaOH (ΔH_dis = −44.5 kJ/mol) into 100 mL water:
    // Q = 4.45 kJ into Cp ≈ 418 J/K → ΔT ≈ +10.6 K.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.55);
    let events = add(&mut bench, &mut stack, v, "NaOH", 0.1);

    assert!(
        events.iter().any(
            |e| matches!(e, Event::TemperatureChanged { to, from, .. } if to.0 > from.0 + 5.0)
        ),
        "dissolving NaOH must warm the vessel, got {events:?}"
    );
    let t = bench.vessel(v).unwrap().temperature.to_celsius();
    assert!(
        (t - 35.6).abs() < 2.0,
        "expected ~35.6 °C after the exotherm, got {t:.1} °C"
    );
}

#[test]
fn endothermic_salt_cools_slightly() {
    // NaCl ΔH_dis = +3.88 kJ/mol: 1 mol into 1 L water → ΔT ≈ −0.9 K.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 55.51);
    add(&mut bench, &mut stack, v, "NaCl", 1.0);
    let t = bench.vessel(v).unwrap().temperature.to_celsius();
    assert!(
        t < 25.0 && t > 23.5,
        "dissolving NaCl cools slightly, got {t:.2} °C"
    );
}

#[test]
fn bleach_and_ammonia_warns_then_shows_the_chloramine() {
    // Pedagogy over prohibition: the warning always comes first, and then
    // the virtual lab shows precisely what would happen.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.55);
    add(&mut bench, &mut stack, v, "NaOCl", 0.1);
    let events = add(&mut bench, &mut stack, v, "NH3", 0.1);

    let warn_pos = events
        .iter()
        .position(
            |e| matches!(e, Event::HazardWarning { hazard, .. } if hazard.contains("chloramine")),
        )
        .expect("hazard warning must be present");
    // 0.0999 mol rather than 0.1000, and the missing tenth of a percent is
    // chemistry rather than slop. The reaction is written on `ClO⁻`, and a
    // solved bleach at pH 10.6 is not entirely hypochlorite: pKa 7.57 puts
    // about one part in a thousand in the undissociated `HClO`, which this
    // row cannot consume. It is a one-step lag, not a loss — the next solve
    // re-equilibrates the couple and the remainder is there to react. The
    // tolerance was 1e-9 while `NaOCl` was one indivisible portion and
    // could not survive the couple being real.
    let gas_pos = events
        .iter()
        .position(
            |e| matches!(e, Event::GasEvolved { species, moles, .. } if species.0 == "NH2Cl" && (moles.0 - 0.1).abs() < 1e-3),
        )
        .expect("chloramine gas must actually evolve");
    assert!(warn_pos < gas_pos, "the warning precedes the chemistry");
    assert!(
        events.iter().any(
            |e| matches!(e, Event::ReactionOccurred { equation, .. } if equation.contains("NH2Cl"))
        ),
        "the equation is shown"
    );

    // The reactants are consumed; the alkali byproduct makes it basic.
    //
    // "Consumed" now means to a part in a thousand rather than to 1e-9,
    // and the leftover is the other side of the same tenth of a percent:
    // the ammonia can only react with the hypochlorite the ledger holds as
    // `ClO-`, and at pH 10.6 a thousandth of the couple is sitting as
    // `HClO`. `curated` runs once per step and the tail re-equilibrates
    // afterwards, so the remainder reacts on the NEXT step rather than
    // this one — a one-step lag, and the honest consequence of the couple
    // being real instead of one indivisible `NaOCl` portion.
    let vessel = bench.vessel(v).unwrap();
    assert!((vessel.moles_of(&SpeciesId::new("NaOCl")).0).abs() < 1e-9);
    assert!(vessel.moles_of(&SpeciesId::new("NH3")).0 < 1e-3);
    assert!(
        vessel.moles_of(&SpeciesId::new("ClO-")).0 < 1e-3,
        "and so is the hypochlorite it was speciated into"
    );
    let ph = vessel.solution.clone().expect("characterised").ph;
    assert!(
        ph > 12.0,
        "0.1 mol of alkali in 100 mL is strongly basic, got pH {ph}"
    );
}

#[test]
fn household_cleaner_recipes_reach_the_same_warning_and_reaction() {
    let mut bench = Bench::new();
    let mut stack = stack();
    for command in [
        "add v1 Chlorreiniger_5% 10mL",
        "add v1 Ammoniakreiniger_5% 10mL",
    ] {
        let op = kerotakis_core::script::parse_op(command)
            .expect("valid localized cleaner command")
            .expect("operator");
        let events = bench
            .step_with(op, &mut stack, &ReactiveGroupScreen)
            .expect("add household cleaner");
        if command.contains("Ammoniak") {
            let warn = events
                .iter()
                .position(|event| {
                    matches!(event,
                        Event::HazardWarning { hazard, .. } if hazard.contains("chloramine")
                    )
                })
                .expect("bleach plus ammonia warning");
            let gas = events
                .iter()
                .position(|event| {
                    matches!(event,
                        Event::GasEvolved { species, moles, .. }
                            if species.0 == "NH2Cl" && moles.0 > 0.006
                    )
                })
                .expect("the resolved recipe components make chloramine");
            assert!(warn < gas, "warning precedes computed chemistry");
        }
    }
}

#[test]
fn decanting_bleach_into_ammonia_warns_first() {
    let mut bench = Bench::new();
    let mut stack = stack();
    bench.step(Operator::NewVessel { kind: None }).unwrap();
    let (a, b) = (VesselId(0), VesselId(1));
    add(&mut bench, &mut stack, a, "NaOCl", 0.1);
    add(&mut bench, &mut stack, b, "NH3", 0.1);
    let events = bench
        .step_with(
            Operator::Decant {
                from: a,
                to: b,
                fraction: 0.5,
            },
            &mut stack,
            &ReactiveGroupScreen,
        )
        .expect("step");
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::HazardWarning { .. })),
        "pouring bleach into ammonia must warn, got {events:?}"
    );
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "NH2Cl")),
        "and the gas forms in the target vessel, got {events:?}"
    );
}

#[test]
fn the_titrate_verb_finds_the_equivalence_point() {
    // The burette holds a standard solution: 0.01 mol HCl titrated with
    // 1 mol/L NaOH at 1 mL per step must cross pH 7 at 10 mL — moles of
    // base equal moles of acid at equivalence (the codex's own claim) —
    // within the one-step resolution the step size allows.
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 27.75);
    add(&mut bench, &mut stack, v, "HCl", 0.01);
    let events = bench
        .step_with(
            kerotakis_core::script::parse_op("titrate v1 NaOH 1M 1mL until ph 7 max 50")
                .expect("grammar")
                .expect("an operator"),
            &mut stack,
            &ReactiveGroupScreen,
        )
        .expect("titration runs");
    let (concentration, total_volume, final_ph, curve) = events
        .iter()
        .find_map(|e| match e {
            Event::Titrated {
                concentration,
                total_volume,
                final_ph,
                curve,
                ..
            } => Some((*concentration, *total_volume, *final_ph, curve.clone())),
            _ => None,
        })
        .expect("a Titrated event");
    assert!((concentration - 1.0).abs() < 1e-12);
    let delivered_moles = concentration * total_volume.0;
    assert!(
        (delivered_moles - 0.01).abs() <= 0.001 + 1e-12,
        "equivalence at 0.01 mol NaOH within one 0.001-mol step, got {delivered_moles}"
    );
    assert!(
        final_ph >= 7.0,
        "the crossing step ends basic, got {final_ph}"
    );
    // The curve is a real curve: it starts acidic, crawls, then leaps.
    let start = curve.first().expect("initial pH").1;
    assert!(
        start < 2.5,
        "0.01 mol HCl in 0.5 L starts acidic, got {start}"
    );
    assert!(
        curve.len() >= 9,
        "several readings before the leap, got {} points",
        curve.len()
    );
}

/// A bottle of household ammonia computes its own pH.
///
/// It could not, until the derivation learned that ammonia is the same
/// valence-carrying unit as ammonium one proton lighter. Before that the
/// nitrogen fell through to the residue rules — where bare N is not
/// allowed — and the beaker refused: "no aqueous solution has been
/// characterised in this vessel". Both shipped databases that carry
/// nitrogen have known how to do this all along (`NH4+ = NH3 + H+`, with
/// N(-3) mastered by NH4+); nothing was ever asking them.
#[test]
fn household_ammonia_computes_its_own_ph() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "NH3", 0.01);

    let ph = bench
        .vessel(v)
        .unwrap()
        .solution
        .clone()
        .expect("an ammonia solution is a solution")
        .ph;
    // 0.1 mol/L of a base with Kb 1.8e-5: [OH-] = sqrt(Kb·c) = 1.34e-3,
    // pOH 2.87, pH 11.13. The textbook answer, not a curated one.
    assert!(
        (ph - 11.13).abs() < 0.1,
        "0.1 M ammonia is pH 11.1, got {ph:.2}"
    );
}

/// And it is still ammonia afterwards.
///
/// This is the half that had to come with it. The readback books an
/// element total as one ion, and reduced nitrogen's booking ion is NH4+ —
/// so giving ammonia a role without the protonation split would have made
/// the beaker's own contents disagree with its pH: a solution reading 11.1
/// whose ledger said ammonium. `senses::waft` walks that ledger, so the
/// bench would have stopped smelling of ammonia at the exact moment you
/// measured it.
#[test]
fn an_ammonia_solution_is_still_made_of_ammonia() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "NH3", 0.01);

    let vessel = bench.vessel(v).unwrap();
    let ammonia = vessel.moles_of(&SpeciesId::new("NH3")).0;
    let ammonium = vessel.moles_of(&SpeciesId::new("NH4+")).0;

    // At pH 11.1, five orders above pKa 9.25 by two, the free base is
    // almost all of it — but not all, and the rest is not thrown away.
    assert!(
        ammonia > 0.9 * 0.01,
        "above pKa the free base dominates, got {ammonia:.6} mol NH3"
    );
    assert!(
        ammonium > 0.0,
        "the conjugate acid is present, not rounded out of existence"
    );
    // The element total stays authoritative: the split decides how to
    // name the nitrogen, never how much of it there is.
    assert!(
        (ammonia + ammonium - 0.01).abs() < 1e-6,
        "nitrogen is conserved across the split: {ammonia:.9} + {ammonium:.9}"
    );
    assert!(
        !kerotakis_core::senses::waft(vessel).is_empty(),
        "and the beaker still smells of what is in it"
    );
}

/// The other side of the same table row: ammonium chloride is unmoved.
///
/// Group extraction is greedy and ordered, and NH4 must be tried before
/// NH3 or this salt decomposes as ammonia plus a stray proton — booking a
/// school reagent as a solution of a weak base and hydrochloric acid. The
/// pH is the assertion that catches it: 5.2 is a weak acid, 11.1 would be
/// the base, and a mis-ordered table gives neither.
#[test]
fn ammonium_chloride_is_still_an_ammonium_salt() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "NH4Cl", 0.01);

    let vessel = bench.vessel(v).unwrap();
    let ph = vessel.solution.clone().expect("characterised").ph;
    assert!(
        (4.8..5.6).contains(&ph),
        "0.1 M ammonium chloride is a weak acid near pH 5.2, got {ph:.2}"
    );
    let ammonium = vessel.moles_of(&SpeciesId::new("NH4+")).0;
    let ammonia = vessel.moles_of(&SpeciesId::new("NH3")).0;
    assert!(
        ammonium > 0.99 * (ammonium + ammonia),
        "four pH units below pKa the salt is ammonium, got {ammonium:.6} \
         mol NH4+ against {ammonia:.9} mol NH3"
    );
}

/// Preserve acid identity, native gas ownership and strict material closure.
/// This concentrated protocol retains its activity-domain and endpoint-yield
/// holds; its historical gas-only stoichiometric oracle is frozen in the audit.
#[test]
fn vinegar_and_baking_soda_fizz_in_water() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CH3COOH",
        0.05,
        "acid inventory before bicarbonate",
    );

    // The acid is in the ledger as an acid. That is the precondition, and
    // it is the whole of what was missing.
    let free_acid = bench
        .vessel(v)
        .unwrap()
        .moles_of(&SpeciesId::new("CH3COOH"))
        .0;
    assert!(
        free_acid > 0.04,
        "a pH 2.5 solution is mostly undissociated acid, got {free_acid:.5} mol"
    );

    let events = native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "NaHCO3",
        0.05,
        "native bicarbonate/acetic outcome",
    );
    let co2 = assert_native_carbonate_gas(&events);
    let state = bench.vessel(v).unwrap();
    let retained_inorganic_carbon: f64 = state
        .contents
        .iter()
        .filter(|portion| {
            matches!(
                portion.species.0.as_str(),
                "NaHCO3" | "CO2(aq)" | "HCO3-" | "CO3-2"
            )
        })
        .map(|portion| portion.moles.0)
        .sum();
    // Stoichiometry constrains escaped PLUS retained carbon. The old
    // |gas - 0.05| < 0.001 prediction silently required atmospheric relaxation.
    // Its original contract and first failure remain in the correction audit.
    // This complete material check does not validate a warned endpoint yield.
    assert!(
        (co2 + retained_inorganic_carbon - 0.05).abs() <= 1e-10,
        "bicarbonate carbon must close: gas {co2}, retained {retained_inorganic_carbon}"
    );
    // Sodium acetate and bicarbonate of this strength lie inside the range of
    // the ion-interaction model, which answers since 2026-12-25; the hold was
    // for the dilute-water model it had before.
    assert!(!activity_domain_is_held(state));
    assert!(
        state.activity_range_refusal.is_none(),
        "{:?}",
        state.activity_range_refusal
    );
}

/// The original concentrated eggshell protocol is a typed domain hold.
/// Conserved material and actual native gas remain required; mineral yield
/// is checked separately below inside the supported activity domain.
#[test]
fn vinegar_dissolves_the_calcium_carbonate_in_an_eggshell() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CH3COOH",
        0.1,
        "acid inventory before calcite",
    );
    let events = native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CaCO3",
        0.05,
        "concentrated calcite domain hold",
    );
    assert_native_carbonate_gas(&events);
    let state = bench.vessel(v).unwrap();
    // This protocol exceeds the supported activity domain. Its original
    // shell < 0.001 mol prediction remains frozen; this is a coverage hold,
    // not a scientific residue pass or a widened residue tolerance.
    assert!(
        activity_domain_is_held(state),
        "concentrated calcite requires the actual typed crystallisation-domain limit"
    );
}

#[test]
fn dilute_calcite_acetic_acid_retains_the_supported_residue_bound() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 55.51);
    native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CH3COOH",
        0.03,
        "dilute calcite acid setup",
    );
    let events = native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CaCO3",
        0.01,
        "dilute calcite residue",
    );
    assert_native_carbonate_gas(&events);
    let state = bench.vessel(v).unwrap();
    assert!(
        !activity_domain_is_held(state),
        "the supported-domain positive cannot pass through a domain hold"
    );
    let shell = state.moles_of(&SpeciesId::new("CaCO3")).0;
    // The original absolute bound is retained, with the existing independent
    // native calcite control's stricter residual bound beside it.
    assert!(shell < 0.001, "supported calcite residue: {shell} mol");
    assert!(
        shell < 1e-6,
        "dilute excess-acid calcite residue: {shell} mol"
    );
}

/// Acid-first volcano retains its cooling-sign regression and strict native
/// material closure. No curated event or empirical concentrated-yield claim
/// is substituted for the selected aqueous owner's actual answer.
#[test]
fn the_volcano_cools_when_the_acid_goes_in_first() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 2.7);
    native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "CH3COOH",
        0.042,
        "acid-first volcano setup",
    );
    let events = native_material_checks::add_with_native_material_closure(
        &mut bench,
        &mut stack,
        v,
        "NaHCO3",
        0.05,
        "acid-first volcano",
    );
    assert_native_carbonate_gas(&events);
    let t = bench.vessel(v).unwrap().temperature.to_celsius();
    assert!(
        t < 25.0,
        "the volcano is endothermic and the beaker gets colder, got {t:.1} °C"
    );
}

/// Whichever order you build it in, the beaker gets colder.
///
/// It did not. Put the soda in first with water present and it dissolves,
/// and the acid then meets a bicarbonate rather than the solid — so the
/// curated route was unreachable and the aqueous tail answered. The aqueous
/// tail computes how much acid was cancelled from the solutes' net charge,
/// which cannot tell `HCO₃⁻ + H⁺ → H₂O + CO₂↑` from `H⁺ + OH⁻ → H₂O`
/// because in both a negative solute and an acid disappear together. It
/// charged the first at the second's enthalpy and warmed the beaker to
/// 25.8 °C.
///
/// So the volcano was endothermic one way round and exothermic the other,
/// and the difference was which reagent you happened to dissolve first.
/// Now both cool. They do not agree on how much — 21.0 °C against 24.4 °C —
/// and that difference is honest: the acid taken by the carbonate has a
/// heat this lab does not hold, and the run says so in a `NotYetModeled`
/// rather than borrowing the nearest number in the file.
#[test]
fn the_volcano_cools_whichever_order_you_build_it_in() {
    let brew = |soda_first: bool| {
        let mut bench = Bench::new();
        let mut stack = stack();
        let v = VesselId(0);
        add(&mut bench, &mut stack, v, "water", 2.7);
        let events = if soda_first {
            native_material_checks::add_with_native_material_closure(
                &mut bench,
                &mut stack,
                v,
                "NaHCO3",
                0.05,
                "volcano soda first",
            );
            native_material_checks::add_with_native_material_closure(
                &mut bench,
                &mut stack,
                v,
                "CH3COOH",
                0.042,
                "volcano final acid dose",
            )
        } else {
            native_material_checks::add_with_native_material_closure(
                &mut bench,
                &mut stack,
                v,
                "CH3COOH",
                0.042,
                "volcano acid first",
            );
            native_material_checks::add_with_native_material_closure(
                &mut bench,
                &mut stack,
                v,
                "NaHCO3",
                0.05,
                "volcano final soda dose",
            )
        };
        (bench.vessel(v).unwrap().temperature.to_celsius(), events)
    };
    for soda_first in [true, false] {
        let (t, events) = brew(soda_first);
        assert!(
            t < 25.0,
            "the volcano is endothermic and the beaker gets colder \
             (soda_first={soda_first}), got {t:.1} °C"
        );
        // The selected native route owns this overlap. Require actual CO2 on
        // the final dose; a curated event from an earlier step cannot stand
        // in for the reaction at this addition. The helper also binds fresh
        // complete native diagnostics and closes every represented element,
        // including H/O and formal charge, against the actual inlet and gas.
        assert!(
            native_material_checks::positive_co2_gas_out(&events) > 1e-4,
            "native final dose did not emit material CO2 \
             (soda_first={soda_first}): {events:?}"
        );
    }
}

/// Bleach and acid release chlorine whichever way round you pour them, and
/// warn before they do.
///
/// This is the demonstration of why the two are never mixed, and it was
/// silent in one of the two orders. `NaOCl + 2 HCl` names the acid as a
/// reactant, and the aqueous readback books hydrochloric acid as `Cl⁻` plus
/// a charge imbalance the moment the vessel is solved — so pouring bleach
/// into acid found no `HCl` to match on and did nothing at all. No gas, and
/// no warning either, because the safety screen recognises an acid by the
/// same key.
///
/// A hazard that depends on which bottle you pick up first is not a hazard
/// anybody can learn.
#[test]
fn bleach_and_acid_release_chlorine_in_either_order() {
    for acid_first in [true, false] {
        let mut bench = Bench::new();
        let mut stack = stack();
        let v = VesselId(0);
        add(&mut bench, &mut stack, v, "water", 5.5343);
        let events = if acid_first {
            add(&mut bench, &mut stack, v, "HCl", 0.02);
            add(&mut bench, &mut stack, v, "NaOCl", 0.01)
        } else {
            add(&mut bench, &mut stack, v, "NaOCl", 0.01);
            add(&mut bench, &mut stack, v, "HCl", 0.02)
        };

        let warn = events
            .iter()
            .position(
                |e| matches!(e, Event::HazardWarning { hazard, .. } if hazard.contains("chlorine")),
            )
            .unwrap_or_else(|| {
                panic!("acid_first={acid_first}: no chlorine warning in {events:?}")
            });
        let gas = events
            .iter()
            .position(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "Cl2"))
            .unwrap_or_else(|| panic!("acid_first={acid_first}: no chlorine in {events:?}"));
        assert!(
            warn < gas,
            "acid_first={acid_first}: the warning comes before the chemistry"
        );
    }
}

/// And bleach with table salt does nothing at all, which is the whole
/// reason the acidity is named rather than the chloride.
///
/// Once the acid has been solved away, what is left of it in the ledger is
/// `Cl⁻` — and chloride is also what table salt leaves. A sibling reaction
/// matching on `NaOCl` and `Cl⁻` alone would evolve chlorine gas from a
/// beaker of salt water, which is a worse failure than the silence it was
/// meant to fix: a student who sees chlorine come off brine learns
/// something untrue about when to be afraid.
///
/// It is the proton that makes this reaction go, so the proton is what the
/// row asks for.
#[test]
fn bleach_and_table_salt_do_nothing() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "NaCl", 0.02);
    let events = add(&mut bench, &mut stack, v, "NaOCl", 0.01);

    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "Cl2")),
        "brine and bleach are not a hazard: {events:?}"
    );
    assert!(
        !events.iter().any(
            |e| matches!(e, Event::HazardWarning { hazard, .. } if hazard.contains("chlorine"))
        ),
        "and nothing should warn about one: {events:?}"
    );
}

/// The acidity limits the reaction as well as permitting it.
///
/// Gating without limiting would let a trace of acid turn every last
/// hypochlorite in the beaker into chlorine — the reaction would be correct
/// about whether and wrong about how much, which in a hazard demonstration
/// is the wrong half to be right about.
#[test]
fn a_trace_of_acid_makes_only_a_trace_of_chlorine() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "HCl", 0.002);
    let events = add(&mut bench, &mut stack, v, "NaOCl", 0.05);

    let cl2: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "Cl2" => Some(moles.0),
            _ => None,
        })
        .sum();
    // Two protons per molecule of chlorine: 0.002 mol of acid can reach
    // 0.001 mol of chlorine and no more, though there is 0.05 mol of bleach.
    // That much chlorine is far below what 100 mL dissolves at one
    // atmosphere (0.092 mol/(L atm) x 0.1 L = 9.2 mmol, Sander 2015), and
    // the excess alkaline bleach takes it back up (Cl2 + 2 OH- -> ClO- +
    // Cl- + H2O), so none bubbles off and at most 0.001 mol of the
    // hypochlorite is spent.
    assert!(
        cl2 < 1e-9,
        "a trace of chlorine stays in the beaker, got {cl2:.5}"
    );
    let vessel = bench.vessel(v).unwrap();
    let oxidant = vessel.moles_of(&SpeciesId::new("ClO-")).0
        + vessel.moles_of(&SpeciesId::new("HClO")).0
        + vessel.moles_of(&SpeciesId::new("NaOCl")).0
        + 2.0 * vessel.moles_of(&SpeciesId::new("Cl2")).0;
    assert!(
        oxidant > 0.05 - 0.001 - 1e-6,
        "0.002 mol of acid is worth at most 0.001 mol of chlorine, oxidant left {oxidant:.5}"
    );
}

/// Bleach and vinegar warns, in either order, and vinegar is not a strong
/// acid.
///
/// This is the commonest household chemical accident there is, and the
/// bench was silent on it. The screen recognises `AcidStrong`, correctly
/// keyed to acids that come essentially all the way apart — and vinegar is
/// about 6% dissociated, so putting it in that group to get this warning
/// would have attached "strong acid" to every school experiment that uses
/// it. Bleach does not care how strong the acid is, so the hypochlorite
/// rule takes a wider group and nothing else does.
///
/// Both orders, because the first attempt fixed only one. The acidity was
/// read from portions marked aqueous, and an acid that has just been poured
/// in is still in its own standard phase — so a beaker was not acidic until
/// it had been solved once, and the warning appeared if the vinegar was
/// already there and not if the vinegar was what you were pouring.
#[test]
fn bleach_and_vinegar_warn_in_either_order() {
    for bleach_first in [true, false] {
        let mut bench = Bench::new();
        let mut stack = stack();
        let v = VesselId(0);
        add(&mut bench, &mut stack, v, "water", 5.5343);
        let events = if bleach_first {
            add(&mut bench, &mut stack, v, "NaOCl", 0.01);
            add(&mut bench, &mut stack, v, "CH3COOH", 0.05)
        } else {
            add(&mut bench, &mut stack, v, "CH3COOH", 0.05);
            add(&mut bench, &mut stack, v, "NaOCl", 0.01)
        };
        assert!(
            events.iter().any(
                |e| matches!(e, Event::HazardWarning { hazard, .. } if hazard.contains("chlorine"))
            ),
            "bleach_first={bleach_first}: no chlorine warning in {events:?}"
        );
    }
}

/// And the everyday things that are merely acidic do not acquire a bleach
/// warning, or a strong-acid one.
///
/// The point of splitting the group rather than widening `AcidStrong` was
/// to avoid exactly this: a Danger banner on the school experiments that
/// use vinegar. A warning that fires on the safe cases is not a safety
/// feature, it is something a learner stops reading.
#[test]
fn vinegar_alone_raises_no_alarm() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 5.5343);
    add(&mut bench, &mut stack, v, "CH3COOH", 0.05);
    let events = add(&mut bench, &mut stack, v, "NaHCO3", 0.05);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::HazardWarning { .. })),
        "vinegar and baking soda is a kitchen experiment, not a hazard: {events:?}"
    );
}

/// The sentence bleach used to say about itself, and must never say again.
///
/// For three days a beaker of bleach and water answered like this, and
/// every word after "not yet modelled" was false:
///
/// ```text
/// v1: not yet modelled — bleach (sodium hypochlorite) is dissolved and
///     unspeciated: no thermodynamic database defines a hypochlorite
///     species … and the ClO- matches are all perchlorate
/// ```
///
/// `vendor/iphreeqc/database/llnl.dat`, in this repository, defines the
/// species at line 107 and its protonation at line 4493. The row before
/// this one had been the good citizen of the file — it replaced a silent
/// refusal with a stated reason, which was the right instinct — and the
/// reason it stated was made up. A refusal is a claim, it is quoted to a
/// learner as fact, and unlike a computed number nobody ever re-derives
/// it. `tests/hypochlorite_speciation.rs` holds what the beaker says now;
/// this test only holds the door shut.
#[test]
fn bleach_never_claims_again_that_no_database_defines_it() {
    let mut bench = Bench::new();
    let mut stack = stack();
    let v = VesselId(0);
    add(&mut bench, &mut stack, v, "water", 27.67);
    let events = add(&mut bench, &mut stack, v, "NaOCl", 0.005);

    for event in &events {
        let Event::NotYetModeled { what, .. } = event else {
            continue;
        };
        assert!(
            !what.contains("hypochlorite") && !what.contains("perchlorate"),
            "bleach speciates now — no refusal may name it: {what}"
        );
    }
    assert!(
        bench.vessel(v).unwrap().solution.is_some(),
        "and the vessel is characterised rather than standing aside: {events:?}"
    );
}
