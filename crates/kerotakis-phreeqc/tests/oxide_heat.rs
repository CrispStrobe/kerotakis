//! An oxide in water gives the heat of taking up water and then that of
//! dissolving what it became, each once.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// Temperature rise of 100 mL of water after the solid went in.
fn rise(solid: &str, moles: f64) -> f64 {
    let mut bench = Bench::new();
    let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
    let tail: Vec<Box<dyn Equilibrator>> =
        vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
    for line in [
        "add v1 water 100mL".to_string(),
        format!("add v1 {solid} {moles}mol"),
    ] {
        let op = kerotakis_core::script::parse_op(&line)
            .expect("parse")
            .expect("a known verb");
        bench
            .step_with(op, &mut stack, &PermissiveScreen)
            .expect("step");
    }
    bench.vessel(VesselId(0)).unwrap().temperature.0 - 298.15
}

#[test]
fn an_oxide_gives_the_heat_of_both_steps_once() {
    for h in kerotakis_core::oxide_hydration::hydrations() {
        let moles = 0.01;
        let oxide = rise(h.oxide, moles);
        let product = rise(h.product, moles * h.products);
        // 100 mL of water take 417 J for each degree.
        let hydration = -h.enthalpy_j * moles / 417.0;
        let off = oxide - product - hydration;
        assert!(
            off.abs() < 0.08 * hydration,
            "{}: {oxide:.2} K, its product {product:.2} K, taking up water {hydration:.2} K",
            h.oxide
        );
    }
}
