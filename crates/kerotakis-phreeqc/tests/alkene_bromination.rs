//! Bromine adds across a C=C, in water or in hexane; an aromatic ring leaves it
//! alone.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(lines: &[&str]) -> Vessel {
    let mut bench = Bench::new();
    let mut stack = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    for line in lines {
        let op = parse_op(line).unwrap().unwrap();
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench.vessel(VesselId(0)).unwrap().clone()
}

fn moles(v: &Vessel, key: &str) -> f64 {
    v.moles_of(&SpeciesId::new(key)).0
}

#[test]
fn bromine_adds_to_a_double_bond() {
    for (solvent, alkene, dibromide) in [
        ("water", "cyclohexene", "dibromocyclohexane"),
        ("hexane", "cyclohexene", "dibromocyclohexane"),
        ("hexane", "styrene", "styrene_dibromide"),
    ] {
        let v = run(&[
            &format!("add v1 {solvent} 20mL"),
            "add v1 Br2 0.0005mol",
            &format!("add v1 {alkene} 0.001mol"),
        ]);
        assert!(moles(&v, "Br2") < 1e-9, "{solvent} {alkene}");
        assert!((moles(&v, dibromide) - 5e-4).abs() < 1e-9);
        assert!((moles(&v, alkene) - 5e-4).abs() < 1e-9);
    }
}

#[test]
fn a_ring_and_an_alkane_leave_bromine_alone() {
    let v = run(&[
        "add v1 hexane 20mL",
        "add v1 Br2 0.0005mol",
        "add v1 benzene 0.001mol",
    ]);
    assert!((moles(&v, "Br2") - 5e-4).abs() < 1e-9);
}
