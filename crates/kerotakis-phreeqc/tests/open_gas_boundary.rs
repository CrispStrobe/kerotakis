//! One gas–liquid boundary for every route (`kerotakis_core::gas_boundary`),
//! checked against the sweep experiments that exposed the per-route rules.
//!
//! * Bleach + hydrochloric acid (sweep D22) used to send every mole of
//!   chlorine out of the beaker and leave pH-7 brine. Chlorine dissolves
//!   (Henry 0.092 mol L⁻¹ atm⁻¹, Sander 2015) and hydrolyses
//!   (K = 4.58·10⁻⁴, NBS), so the beaker is acidic chlorine water.
//! * KI-catalysed peroxide (sweep D23) left its oxygen listed inside an open
//!   beaker, where a splint test refused. Oxygen is sparingly soluble
//!   (1.3·10⁻³ mol L⁻¹ atm⁻¹), so it bubbles out and the splint at the mouth
//!   meets it.

#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn stack() -> SolverStack {
    SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]))
}

fn run(script: &[&str]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut stack = stack();
    let mut all = Vec::new();
    for op in script {
        let events = bench
            .step_with(
                kerotakis_core::script::parse_op(op)
                    .expect("parse")
                    .expect("a known verb"),
                &mut stack,
                &PermissiveScreen,
            )
            .expect("step");
        all.extend(events);
    }
    (bench, all)
}

fn moles(bench: &Bench, key: &str) -> f64 {
    bench
        .vessel(VesselId(0))
        .unwrap()
        .moles_of(&SpeciesId::new(key))
        .0
}

fn evolved(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

fn ph(bench: &Bench) -> f64 {
    bench
        .vessel(VesselId(0))
        .unwrap()
        .solution
        .clone()
        .expect("characterised")
        .ph
}

/// Chlorine atoms the vessel still holds, in every form the routes write.
fn chlorine_atoms(bench: &Bench) -> f64 {
    2.0 * moles(bench, "Cl2")
        + moles(bench, "HClO")
        + moles(bench, "ClO-")
        + moles(bench, "Cl-")
        + moles(bench, "HCl")
        + moles(bench, "NaCl")
        + moles(bench, "NaOCl")
}

/// Sweep D22: 0.005 mol NaOCl + 0.01 mol HCl in 50 mL. The hand solve:
/// 0.005 mol Cl₂ against a 1-atm threshold of 0.092 × 0.05 = 4.6 mmol, so
/// ~0.4 mmol bubbles off; the dissolved rest hydrolyses with
/// Y²(0.1 + Y) = 4.58e-4 (0.092 − Y), Y ≈ 0.017 mol/kg of HClO and H⁺,
/// i.e. pH ≈ 1.8 (molality as activity).
#[test]
fn bleach_and_hydrochloric_acid_leave_acidic_chlorine_water() {
    let (bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 NaOCl 0.005mol",
        "add v1 HCl 0.01mol",
    ]);
    let gone = evolved(&events, "Cl2");
    assert!(
        gone > 1e-4 && gone < 2e-3,
        "only the excess bubbles: {gone}"
    );
    let pool = moles(&bench, "Cl2");
    assert!(pool > 3e-3, "most chlorine stays dissolved: {pool}");
    assert!(moles(&bench, "HClO") > 2e-4, "and part of it hydrolyses");
    let p = ph(&bench);
    assert!((1.4..=2.4).contains(&p), "chlorine water is acidic: pH {p}");
    // Every chlorine atom is in the beaker or in the counted escape.
    let total = chlorine_atoms(&bench) + 2.0 * gone;
    assert!((total - 0.015).abs() < 1e-9, "Cl conserved: {total}");
}

/// The codex `bleach-and-acid` amounts (0.1 mol NaOCl, 0.2 mol HCl in
/// 200 mL): far above the threshold, so most chlorine does escape, and the
/// beaker is left near pH 2.
#[test]
fn concentrated_bleach_and_acid_bubbles_most_chlorine_away() {
    let (bench, events) = run(&[
        "add v1 water 200mL",
        "add v1 NaOCl 0.1mol",
        "add v1 HCl 0.2mol",
    ]);
    let gone = evolved(&events, "Cl2");
    assert!(gone > 0.06 && gone < 0.09, "escaped {gone}");
    let p = ph(&bench);
    assert!((1.5..=2.6).contains(&p), "pH {p}");
}

/// Left standing open, dissolved chlorine keeps leaving for chlorine-free
/// room air through the still-surface film, conserving every atom.
#[test]
fn dissolved_chlorine_keeps_leaving_an_open_beaker() {
    let (bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 NaOCl 0.005mol",
        "add v1 HCl 0.01mol",
        "wait 30min",
    ]);
    let (fresh, _) = run(&[
        "add v1 water 50mL",
        "add v1 NaOCl 0.005mol",
        "add v1 HCl 0.01mol",
    ]);
    assert!(
        moles(&bench, "Cl2") < moles(&fresh, "Cl2"),
        "the pool shrinks with time"
    );
    let total = chlorine_atoms(&bench) + 2.0 * evolved(&events, "Cl2");
    assert!((total - 0.015).abs() < 1e-9, "Cl conserved: {total}");
}

/// Sweep D23: KI-catalysed peroxide in an open beaker. The oxygen leaves,
/// the eye sees bubbles, and a glowing splint at the mouth relights.
#[test]
fn catalysed_peroxide_bubbles_oxygen_a_splint_can_find() {
    let (bench, events) = run(&[
        "add v1 water 50mL",
        "add v1 H2O2 0.05mol",
        "add v1 KI 0.001mol",
        "wait 5min",
    ]);
    let v = bench.vessel(VesselId(0)).unwrap();
    let kept: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "O2" && p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum();
    assert_eq!(kept, 0.0, "an open beaker keeps no oxygen");
    let out = evolved(&events, "O2");
    let made = (0.05 - moles(&bench, "H2O2")) / 2.0;
    assert!(out > 1e-3, "visible oxygen leaves: {out}");
    assert!(
        (out - made).abs() < 1e-12,
        "O2 = ΔH2O2/2, all of it counted"
    );
    assert!(kerotakis_core::appearance::observe(v).bubbling);

    let mut bench = bench;
    let mut stack = stack();
    let tested = bench
        .step_with(
            kerotakis_core::script::parse_op("test v1 splint")
                .unwrap()
                .unwrap(),
            &mut stack,
            &PermissiveScreen,
        )
        .unwrap();
    assert!(
        tested
            .iter()
            .any(|e| matches!(e, Event::GasTested { positive: true, .. })),
        "the splint relights in the oxygen streaming out: {tested:?}"
    );
}

/// Damp red litmus held over ammonia solution turns blue: the vapour over
/// the surface (Henry's law), not a collected headspace.
#[test]
fn damp_litmus_over_ammonia_solution_turns_blue() {
    let (_, events) = run(&["add v1 water 50mL", "add v1 NH3 0.01mol", "test v1 litmus"]);
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::GasTested { positive: true, .. })),
        "{events:?}"
    );
}
