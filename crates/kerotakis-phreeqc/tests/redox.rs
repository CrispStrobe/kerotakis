//! Coupled redox: an oxidant and a reductant that actually react, and the
//! refusal when the electron ledger cannot be made to balance.

#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn add(bench: &mut Bench, eq: &mut PhreeqcEquilibrator, v: VesselId, key: &str, moles: f64) {
    bench
        .step_with(
            Operator::Add {
                vessel: v,
                species: SpeciesId::new(key),
                moles: Moles(moles),
                at: None,
            },
            eq,
            &PermissiveScreen,
        )
        .expect("step");
}

/// `KMnO4` into `FeSO4`: permanganate to Mn(II), iron(II) to iron(III), in
/// the 1:5 ratio the half-equations demand — found by asking the
/// thermodynamics for the pe that balances the electrons, not by applying a
/// reaction rule.
fn titrate(kmno4: f64) -> Vec<RedoxState> {
    let mut eq = PhreeqcEquilibrator::new().expect("engine");
    let mut bench = Bench::new();
    let v = VesselId(0);
    add(&mut bench, &mut eq, v, "water", 5.55);
    add(&mut bench, &mut eq, v, "HCl", 0.01);
    add(&mut bench, &mut eq, v, "FeSO4", 0.005);
    add(&mut bench, &mut eq, v, "KMnO4", kmno4);
    bench
        .vessel(v)
        .expect("vessel")
        .solution
        .as_ref()
        .map(|s| s.redox.clone())
        .unwrap_or_default()
}

fn fraction(states: &[RedoxState], element: &str, oxidation: i32) -> f64 {
    let total: f64 = states
        .iter()
        .filter(|s| s.element == element)
        .map(|s| s.molality)
        .sum();
    let want: f64 = states
        .iter()
        .filter(|s| s.element == element && s.oxidation == oxidation)
        .map(|s| s.molality)
        .sum();
    if total > 0.0 {
        want / total
    } else {
        0.0
    }
}

/// One permanganate oxidises five iron(II), so a fifth of an equivalent
/// oxidises a fifth of the iron. The ratio is the answer, not an input.
#[test]
fn permanganate_oxidises_iron_in_the_ratio_the_half_equations_give() {
    for (kmno4, oxidised) in [(0.0002, 0.20), (0.0005, 0.50)] {
        let states = titrate(kmno4);
        assert!(
            (fraction(&states, "Fe", 3) - oxidised).abs() < 0.02,
            "{kmno4} mol MnO4- should oxidise {:.0}% of the iron, got {:.1}%: {states:?}",
            oxidised * 100.0,
            fraction(&states, "Fe", 3) * 100.0,
        );
        assert!(
            fraction(&states, "Mn", 2) > 0.98,
            "all the manganese should end at Mn(II) below equivalence, got {states:?}"
        );
    }
}

/// Electrons booked in the dissolved oxidation states, mol. 5.55 mol of
/// water is 0.1 kg; the reaction's own water shifts that by under 0.1%.
fn electron_sum(states: &[RedoxState], kgw: f64) -> f64 {
    states
        .iter()
        .filter(|s| s.element == "Fe" || s.element == "Mn")
        .map(|s| s.oxidation as f64 * s.molality * kgw)
        .sum()
}

/// Past equivalence the excess permanganate stays permanganate.
///
/// 0.0015 mol of permanganate needs 0.0075 mol of electrons; 0.005 mol of
/// iron(II) can supply 0.005. Thermodynamics says the rest comes from
/// oxidising water, and PHREEQC will do that if asked: before 2026-11-28
/// this beaker was first refused (its pe lies above the stability field of
/// water) and had been, earlier still, returned with every manganese as
/// Mn(II) and 12% of the electrons from nowhere. Water is not oxidised by
/// permanganate on a bench, which is why the excess stays purple, and the
/// engine now holds it so (`WATER_INERT_OXIDANTS`): all the iron is
/// iron(III), 1 mmol of manganese is Mn(II), the remaining 0.5 mmol is
/// still Mn(VII), and the electron books close.
#[test]
fn excess_permanganate_stays_permanganate_and_the_books_balance() {
    let states = titrate(0.0015);
    assert!(
        fraction(&states, "Fe", 3) > 0.999,
        "every iron(II) is oxidised past equivalence: {states:?}"
    );
    assert!(
        (fraction(&states, "Mn", 7) - 1.0 / 3.0).abs() < 0.005,
        "a third of the manganese is the excess and stays Mn(VII): {states:?}"
    );
    assert!(
        (fraction(&states, "Mn", 2) - 2.0 / 3.0).abs() < 0.005,
        "two thirds took the iron's electrons: {states:?}"
    );
    // 0.005 Fe(II) + 0.0015 Mn(VII) went in: 0.0205 mol of oxidation.
    let kgw = 0.1;
    let booked = electron_sum(&states, kgw);
    assert!(
        (booked - 0.0205).abs() < 0.0205 * 3e-3,
        "the electron ledger must close: booked {booked:.6e} of 2.05e-2"
    );
}

/// An acid-starved flask is balanced with the electrons its solid holds.
///
/// With only 0.005 mol HCl the 8 protons each permanganate consumes run
/// out, the pH climbs, and the iron(III) that forms precipitates as its
/// hydroxide. Until 2026-11-30 the coupled balance counted dissolved
/// oxidation states only, so the root it found left 0.635 mmol MnO4-
/// standing where stoichiometry leaves 0.5 (the 2026-11-28 sweep's S1c),
/// and the above-ceiling search refused the answer outright. The balance
/// now counts what moves into each posed phase (`solid_oxidation_delta`):
/// 0.005 mol Fe(II) supplies 0.005 mol of electrons, 1 mmol of the 1.5 mmol
/// permanganate takes them, and 0.5 mmol stays Mn(VII) whether or not the
/// iron(III) ends up dissolved. In sulfuric acid at the same amount the
/// protons suffice, no solid forms, and the answer is the same.
#[test]
fn an_acid_starved_flask_balances_the_iron_held_in_its_solid() {
    for acid in ["HCl", "H2SO4"] {
        let mut eq = PhreeqcEquilibrator::new().expect("engine");
        let mut bench = Bench::new();
        let v = VesselId(0);
        add(&mut bench, &mut eq, v, "water", 5.55);
        add(&mut bench, &mut eq, v, acid, 0.005);
        add(&mut bench, &mut eq, v, "FeSO4", 0.005);
        add(&mut bench, &mut eq, v, "KMnO4", 0.0015);
        let vessel = bench.vessel(v).expect("vessel");
        let states = vessel
            .solution
            .as_ref()
            .map(|s| s.redox.clone())
            .unwrap_or_default();
        let solution = vessel.solution.as_ref().expect("solved");
        // `solvent_kg` is the water before the solve; the reaction makes and
        // the precipitate takes water, so the solved molalities are on a
        // slightly different basis. No manganese phase is posed here, so
        // all 1.5 mmol of manganese is dissolved, and that fixes the basis;
        // it must agree with the reported water to the reaction's share.
        assert!(
            !vessel.contents.iter().any(|p| p.phase == Phase::Solid
                && species::lookup(&p.species).is_some_and(|d| d.formula.contains("Mn"))),
            "{acid}: no manganese solid"
        );
        let mn_molality: f64 = states
            .iter()
            .filter(|s| s.element == "Mn")
            .map(|s| s.molality)
            .sum();
        let kg = 0.0015 / mn_molality;
        let reported = solution.solvent_kg.expect("the solve reports its water");
        assert!(
            (kg / reported - 1.0).abs() < 1e-3,
            "{acid}: water basis {kg} kg against {reported} kg"
        );
        let dissolved = |element: &str, state: i32| -> f64 {
            states
                .iter()
                .filter(|s| s.element == element && s.oxidation == state)
                .map(|s| s.molality * kg)
                .sum()
        };
        let mn7 = dissolved("Mn", 7);
        assert!(
            (mn7 - 0.0005).abs() < 0.0005 * 0.01,
            "{acid}: 0.5 mmol MnO4- is the excess, got {:.4} mmol: {states:?}",
            mn7 * 1e3
        );
        // Iron(III) may sit in solution or in the solid; iron(II) is gone.
        let fe2 = dissolved("Fe", 2);
        assert!(
            fe2 < 1e-6,
            "{acid}: every iron(II) is oxidised, {fe2:e} mol left"
        );
        if acid == "HCl" {
            assert!(
                vessel.moles_of(&SpeciesId::new("Fe(OH)3")).0 > 0.0,
                "HCl: the acid-starved flask is the case with iron(III) in a solid"
            );
        }
        // 0.005 Fe(II) + 0.0015 Mn(VII) went in: 0.0205 mol of oxidation.
        // Every state the solve read back counts (a trace of Mn(III) is
        // among them); the iron not in solution is iron(III) in the solid.
        let total = |element: &str| -> f64 {
            states
                .iter()
                .filter(|s| s.element == element)
                .map(|s| s.molality * kg)
                .sum()
        };
        let in_solution: f64 = states
            .iter()
            .filter(|s| s.element == "Fe" || s.element == "Mn")
            .map(|s| s.oxidation as f64 * s.molality * kg)
            .sum();
        let booked = in_solution + 3.0 * (0.005 - total("Fe"));
        assert!(
            (booked - 0.0205).abs() < 1e-7,
            "{acid}: the electron books must close, booked {booked:.9e} of 2.05e-2: {states:?}"
        );
    }
}

/// Solve a titration and hand back both what happened and what the beaker
/// ended up being, since the honesty of a redox answer lives in both.
fn titrate_in(acid: &str, kmno4: f64) -> (Vec<Event>, Option<SolutionInfo>) {
    let mut eq = PhreeqcEquilibrator::new().expect("engine");
    let mut bench = Bench::new();
    let v = VesselId(0);
    add(&mut bench, &mut eq, v, "water", 5.55);
    add(&mut bench, &mut eq, v, acid, 0.005);
    add(&mut bench, &mut eq, v, "FeSO4", 0.005);
    let events = bench
        .step_with(
            Operator::Add {
                vessel: v,
                species: SpeciesId::new("KMnO4"),
                moles: Moles(kmno4),
                at: None,
            },
            &mut eq,
            &PermissiveScreen,
        )
        .expect("step");
    (events, bench.vessel(v).expect("vessel").solution.clone())
}

/// The potential jumps at the equivalence point, which is what makes the
/// endpoint detectable.
///
/// Before 2026-11-28 the search stopped at pe 17, below where the last
/// trace of permanganate can exist, so at equivalence the electron sum
/// only approached its target and no potential was reported. With the
/// water-inert oxidant held above the water ceiling the trace iron(II) and
/// trace permanganate both have a place, the sum crosses its target, and
/// the equivalence point has its own, textbook-defined potential: between
/// the iron couple's (before) and the permanganate couple's (after), and
/// far from both.
#[test]
fn the_potential_jumps_at_the_equivalence_point() {
    let pe = |kmno4: f64| {
        let (_, solution) = titrate_in("H2SO4", kmno4);
        let solution = solution.expect("solution");
        assert!(
            !solution.redox.is_empty(),
            "the oxidation-state split is an answer and must survive"
        );
        solution
            .pe
            .unwrap_or_else(|| panic!("{kmno4} mol MnO4-: the balance pins pe"))
    };
    let (half, before, at, after) = (pe(0.0005), pe(0.0009), pe(0.0010), pe(0.0011));
    assert!(
        half < before && before < at && at < after,
        "{half} {before} {at} {after}"
    );
    assert!(
        at - before > 3.0,
        "the jump into equivalence is steep: {before} -> {at}"
    );
    // Past equivalence the permanganate couple sets pe, which lies above
    // the old ceiling and below its own standard pe (1.507 V, pe 25.5).
    assert!(after > 17.0 && after < 25.5, "{after}");
}

/// A beaker whose coupling stood down says so in the stream; otherwise its
/// electrons are where they belong.
///
/// A stood-down beaker shows its elements in the states they went in as, which
/// looks like an ordinary answer. Excess permanganate under a sealed headspace
/// stood down until 2026-12-24. No mixture of ten redox salts in pairs does now,
/// so this holds the sealed flask to the rule from both sides.
#[test]
fn a_sealed_flask_couples_or_says_that_it_did_not() {
    let mut eq = PhreeqcEquilibrator::new().expect("engine");
    let mut bench = Bench::new();
    let v = VesselId(0);
    bench
        .step_with(
            Operator::Seal {
                vessel: v,
                headspace_volume: Liters(0.5),
            },
            &mut eq,
            &PermissiveScreen,
        )
        .expect("seal");
    add(&mut bench, &mut eq, v, "water", 5.55);
    add(&mut bench, &mut eq, v, "H2SO4", 0.005);
    add(&mut bench, &mut eq, v, "FeSO4", 0.005);
    let events = bench
        .step_with(
            Operator::Add {
                vessel: v,
                species: SpeciesId::new("KMnO4"),
                moles: Moles(0.0015),
                at: None,
            },
            &mut eq,
            &PermissiveScreen,
        )
        .expect("step");
    let stood_down = events.iter().any(|e| {
        matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("have not reacted with each other")
        )
    });
    // 5 Fe(II) for each Mn(VII): 1 mmol of 1.5 is used.
    let vessel = bench.vessel(v).expect("vessel");
    let left = |key: &str| vessel.moles_of(&SpeciesId::new(key)).0;
    let coupled = left("Fe+2") < 1e-5
        && (left("MnO4-") - 0.0005).abs() < 5e-6
        && (left("Mn+2") - 0.001).abs() < 5e-6;
    assert!(
        coupled != stood_down,
        "coupled {coupled}, announced {stood_down}: {events:?}"
    );
}

/// **A pe nothing constrains is withheld, and one a couple fixes is not.**
///
/// `th-100` — water, `NaHCO3`, `HCl`, sealed — used to publish a pe, and
/// which pe depended on the order the two reagents went in:
///
/// | | pH | ionic strength | gauge | **pe** |
/// |---|---|---|---|---|
/// | bicarbonate first | 5.555778 | 0.497017 | agrees to 1e-6 | **12.780243** |
/// | acid first | 5.555338 | 0.497017 | agrees to 1e-6 | **-0.055944** |
///
/// Every other surface agreed and pe moved 12.84, about 760 mV. The beaker
/// holds no couple — `solution.redox` is empty both ways — so the number
/// was whatever the solver's path left behind, published under the
/// vessel's own name with nothing to say it meant nothing. The generated
/// `Order` rule in `corpus_perturbation.rs` found it.
///
/// The guard that was supposed to prevent this asked whether any element
/// COULD carry more than one oxidation state in the dataset. Carbon can,
/// so a fizzing bicarbonate solution satisfied it. It now additionally
/// requires that some element actually IS split — which is the difference
/// between "this dataset knows carbon can be reduced" and "this beaker has
/// an oxidising power".
///
/// The second half of this test is the one that matters: the fix must not
/// withhold a pe that a real couple fixes.
#[test]
fn a_pe_no_couple_constrains_is_not_published() {
    let mut eq = PhreeqcEquilibrator::new().expect("engine");
    let mut bench = Bench::new();
    let v = VesselId(0);
    add(&mut bench, &mut eq, v, "water", 5.551);
    add(&mut bench, &mut eq, v, "NaHCO3", 0.05);
    add(&mut bench, &mut eq, v, "HCl", 0.05);
    let solution = bench.vessel(v).expect("vessel").solution.clone();
    let fizzy = solution.expect("the carbonate solution is characterised");
    assert!(
        fizzy.redox.is_empty(),
        "no element in a bicarbonate/HCl beaker presents a split: {:?}",
        fizzy.redox
    );
    assert_eq!(
        fizzy.pe, None,
        "pe was published for a beaker with no couple to fix it — it is a \
         path residue, not an oxidising power"
    );

    // The control. Iron(III) in water reports its split, so its pe is a
    // fact about the beaker and must survive.
    let mut bench = Bench::new();
    add(&mut bench, &mut eq, v, "water", 5.551);
    add(&mut bench, &mut eq, v, "FeCl3", 0.01);
    let ferric = bench
        .vessel(v)
        .expect("vessel")
        .solution
        .clone()
        .expect("the iron solution is characterised");
    assert!(
        !ferric.redox.is_empty(),
        "iron(III) has to report its oxidation state"
    );
    assert!(
        ferric.pe.is_some_and(|pe| pe > 10.0),
        "a ferric solution is strongly oxidising and its pe must still be \
         published: {:?}",
        ferric.pe
    );
}
