//! CAP-23 rung 2: permanganate–ethanol curated redox.

use kerotakis_core::*;

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(CuratedEquilibrator),
        Box::new(kerotakis_core::nonaqueous::NonAqueousEquilibrator),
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

fn total_moles(bench: &Bench, key: &str) -> f64 {
    bench
        .vessel(VesselId(0))
        .unwrap()
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn total_element(bench: &Bench, element: &str) -> f64 {
    let vessel = bench.vessel(VesselId(0)).unwrap();
    let mut total = 0.0;
    for p in &vessel.contents {
        if let Some(data) = species::lookup(&p.species) {
            if let Ok(f) = stoich::parse_formula(data.formula) {
                total += p.moles.0 * f.counts.get(element).copied().unwrap_or(0.0);
            }
        }
    }
    total
}

// ── Stoichiometric balance ───────────────────────────────────────────

#[test]
fn organic_equation_balances() {
    let eq = stoich::parse_equation("4 KMnO4 + 3 C2H5OH → 4 MnO2 + 3 CH3COOH + 4 KOH + H2O")
        .expect("parse");
    assert!(eq.is_balanced(), "imbalance: {:?}", eq.element_imbalance());
}

#[test]
fn aqueous_equation_balances() {
    let eq = stoich::parse_equation("4 MnO4- + 3 C2H5OH → 4 MnO2 + 3 CH3COOH + 4 OH- + H2O")
        .expect("parse");
    assert!(eq.is_balanced(), "imbalance: {:?}", eq.element_imbalance());
}

// ── Organic solvent case: KMnO4 solid + ethanol ─────────────────────

#[test]
fn permanganate_in_ethanol_fires_curated_reaction() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "ethanol", 1.0);
    let events = add(&mut bench, &mut s, "KMnO4", 0.04);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::ReactionOccurred { equation, .. }
                if equation.contains("KMnO4"))),
        "curated reaction must fire: {events:?}"
    );
}

#[test]
fn permanganate_in_ethanol_produces_mno2_solid() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "ethanol", 1.0);
    add(&mut bench, &mut s, "KMnO4", 0.04);
    let vessel = bench.vessel(VesselId(0)).unwrap();
    let mno2 = vessel
        .contents
        .iter()
        .find(|p| p.species.0 == "MnO2" && p.phase == Phase::Solid);
    assert!(mno2.is_some(), "MnO2 solid expected: {:?}", vessel.contents);
    assert!(mno2.unwrap().moles.0 > 0.0);
}

#[test]
fn permanganate_in_ethanol_conserves_mass() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "ethanol", 1.0);
    let mn_before = total_element(&bench, "Mn");
    let k_before = total_element(&bench, "K");
    let c_before = total_element(&bench, "C");
    let o_before = total_element(&bench, "O");
    let h_before = total_element(&bench, "H");
    add(&mut bench, &mut s, "KMnO4", 0.04);
    let mn_after = total_element(&bench, "Mn");
    let k_after = total_element(&bench, "K");
    let c_after = total_element(&bench, "C");
    let o_after = total_element(&bench, "O");
    let h_after = total_element(&bench, "H");
    // Adding 0.04 mol KMnO4 adds 0.04 Mn, 0.04 K, 0.16 O.
    assert!(
        (mn_after - (mn_before + 0.04)).abs() < 1e-9,
        "Mn: {mn_before} + 0.04 ≠ {mn_after}"
    );
    assert!(
        (k_after - (k_before + 0.04)).abs() < 1e-9,
        "K: {k_before} + 0.04 ≠ {k_after}"
    );
    assert!(
        (c_after - c_before).abs() < 1e-9,
        "C changed: {c_before} → {c_after}"
    );
    assert!(
        (o_after - (o_before + 0.16)).abs() < 1e-9,
        "O: {o_before} + 0.16 ≠ {o_after}"
    );
    assert!(
        (h_after - h_before).abs() < 1e-9,
        "H changed: {h_before} → {h_after}"
    );
}

#[test]
fn permanganate_in_ethanol_no_apology() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "ethanol", 1.0);
    let events = add(&mut bench, &mut s, "KMnO4", 0.04);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::NotYetModeled { .. })),
        "permanganate in ethanol is modelled now: {events:?}"
    );
}

// ── Aqueous case: MnO4⁻ ion + ethanol, at its measured rate ────────

fn aqueous_mixture() -> Bench {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "water", 55.0);
    add(&mut bench, &mut s, "MnO4-", 0.04);
    add(&mut bench, &mut s, "ethanol", 1.0);
    bench
}

/// The element in what an open vessel lost by drying, mol.
fn evaporated_element(events: &[Event], element: &str) -> f64 {
    events
        .iter()
        .filter_map(Event::left_as_gas)
        .filter_map(|(_, species, moles)| {
            let formula = stoich::parse_formula(species::lookup(&species)?.formula).ok()?;
            Some(moles.0 * formula.counts.get(element)?)
        })
        .sum()
}

fn wait(bench: &mut Bench, seconds: f64) -> Vec<Event> {
    bench
        .step_with(Operator::Wait { seconds }, &mut stack(), &PermissiveScreen)
        .expect("wait")
}

#[test]
fn permanganate_in_watery_ethanol_takes_its_time() {
    let mut bench = aqueous_mixture();
    assert!((total_moles(&bench, "MnO4-") - 0.04).abs() < 1e-12);
    // k = 2.6e-3 per M and s at 25 C and close to 1 mol/L ethanol.
    wait(&mut bench, 270.0);
    let half = total_moles(&bench, "MnO4-") / 0.04;
    assert!((0.4..0.6).contains(&half), "{half}");
}

#[test]
fn permanganate_ion_conserves_elements() {
    let mut bench = aqueous_mixture();
    let before: Vec<f64> = ["Mn", "O", "H", "C"]
        .map(|e| total_element(&bench, e))
        .to_vec();
    let events = wait(&mut bench, 600.0);
    assert!(total_moles(&bench, "MnO2") > 0.02);
    for (element, was) in ["Mn", "O", "H", "C"].iter().zip(before) {
        let now = total_element(&bench, element) + evaporated_element(&events, element);
        assert!((now - was).abs() < 1e-9, "{element}: {was} -> {now}");
    }
}

// ── Rendering ────────────────────────────────────────────────────────

#[test]
fn three_registers_render() {
    let reaction = Event::ReactionOccurred {
        vessel: VesselId(0),
        equation: "4 KMnO4 + 3 C₂H₅OH → 4 MnO₂↓ + 3 CH₃COOH + 4 KOH + H₂O".into(),
    };
    for level in [1, 2, 3] {
        let text = render::render_event(&reaction, render::Register(level));
        assert!(!text.is_empty(), "level {level} must produce output");
    }
}

// ── Limiting reagent: excess ethanol ─────────────────────────────────

#[test]
fn excess_ethanol_leaves_ethanol_behind() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "ethanol", 1.0);
    add(&mut bench, &mut s, "KMnO4", 0.04);
    // 0.04 KMnO4 needs 0.03 ethanol (4:3 ratio). 1.0 - 0.03 = 0.97 left.
    let ethanol = total_moles(&bench, "ethanol");
    assert!(
        (ethanol - 0.97).abs() < 1e-9,
        "ethanol left: {ethanol}, expected 0.97"
    );
}
