//! Two metals lying in salt water. Copper makes no hydroxide there, not even a
//! trace, and no trace decides which model answers for the brine.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

#[test]
fn copper_beside_another_metal_leaves_the_brine_its_answer() {
    for metal in ["Fe", "Zn", "Ag"] {
        for salt in ["NaCl 0.01mol", "NaCl 0.06mol", "KCl 0.02mol"] {
            let mut bench = Bench::new();
            let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
            let tail: Vec<Box<dyn Equilibrator>> =
                vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
            let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
            for line in [
                "add v1 water 100mL".to_string(),
                format!("add v1 {salt}"),
                format!("add v1 {metal} 1g"),
                "add v1 Cu 1g".to_string(),
                "wait 1h".to_string(),
            ] {
                let op = kerotakis_core::script::parse_op(&line)
                    .expect("parse")
                    .expect("a known verb");
                let events = bench
                    .step_with(op, &mut stack, &PermissiveScreen)
                    .expect("step");
                let told = format!("{events:?}");
                assert!(!told.contains("SolverFailed"), "{metal}, {salt}: {told}");
            }
            let vessel = bench.vessel(VesselId(0)).unwrap();
            let hydroxide = vessel.moles_of(&SpeciesId::new("Cu(OH)2")).0;
            assert_eq!(hydroxide, 0.0, "{metal}, {salt}");
        }
    }
}
