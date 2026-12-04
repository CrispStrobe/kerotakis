//! Thermal decomposition in a crucible on the production stack (corpus
//! n31-n34): the charge decomposes to its cited products.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn production_stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

fn run(lines: &[&str]) -> Vessel {
    let mut bench = Bench::new();
    let mut stack = production_stack();
    for line in lines {
        let op = parse_op(line).unwrap().unwrap();
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench.vessel(VesselId(1)).unwrap().clone()
}

fn solid(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn malachite_gives_black_copper_oxide_in_a_crucible() {
    let v = run(&[
        "new crucible",
        "add v2 Cu2(OH)2CO3 0.005mol",
        // The corpus dose (n31). The porcelain crucible (about 21 J/K) takes
        // most of it, so the charge decomposes at a few hundred degrees and
        // CuO stays CuO; billing the 0.42 J/K charge alone ran it on to the
        // flame and to molten Cu2O. (Was 1 kJ, which hid exactly that.)
        "heat v2 10kJ",
    ]);
    assert!(solid(&v, "Cu2(OH)2CO3") < 1e-9, "{:?}", v.contents);
    assert!((solid(&v, "CuO") - 0.01).abs() < 1e-6, "{:?}", v.contents);
}

#[test]
fn small_charges_decompose_to_their_cited_products() {
    for (species, amount, product) in [
        ("NaHCO3", "0.02mol", "Na2CO3"),
        ("Pb(NO3)2", "0.005mol", "PbO"),
    ] {
        let v = run(&[
            "new crucible",
            &format!("add v2 {species} {amount}"),
            "heat v2 10kJ",
        ]);
        assert!(solid(&v, species) < 1e-9, "{species}: {:?}", v.contents);
        assert!(solid(&v, product) > 0.0, "{species}: {:?}", v.contents);
    }
}
