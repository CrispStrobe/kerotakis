//! Metals that could react are still solved together while carbonate fizzes
//! beside them, and where nothing is left to react the solver comes to rest.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

#[test]
fn iron_beside_another_metal_and_a_fizz_has_an_answer() {
    for metal in ["CuSO4", "MnSO4"] {
        for carbonate in ["NaHCO3 0.002mol", "KHCO3 0.003mol", "NH4HCO3 0.002mol"] {
            for iron in [0.0002, 0.001] {
                let mut bench = Bench::new();
                let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
                let tail: Vec<Box<dyn Equilibrator>> =
                    vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
                let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
                for line in [
                    "add v1 water 50mL".to_string(),
                    format!("add v1 {metal} 0.001mol"),
                    format!("add v1 {carbonate}"),
                    format!("add v1 FeCl3 {iron}mol"),
                    "wait 1h".to_string(),
                ] {
                    let op = kerotakis_core::script::parse_op(&line)
                        .expect("parse")
                        .expect("a known verb");
                    let events = bench
                        .step_with(op, &mut stack, &PermissiveScreen)
                        .expect("step");
                    let told = format!("{events:?}");
                    assert!(
                        !told.contains("SolverFailed") && !told.contains("NotConverged"),
                        "{metal}, {carbonate}, iron {iron}, {line}: {told}"
                    );
                }
                // Copper(II), manganese(II) and iron(III) have nothing to give
                // each other: the iron stays iron(III).
                let vessel = bench.vessel(VesselId(0)).unwrap();
                let ferric = ["Fe+3", "Fe(OH)3"]
                    .iter()
                    .map(|key| vessel.moles_of(&SpeciesId::new(key)).0)
                    .sum::<f64>();
                assert!((ferric - iron).abs() < 1e-6 * iron, "{metal}: {ferric}");
            }
        }
    }
}
