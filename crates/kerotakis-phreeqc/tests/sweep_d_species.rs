//! Sweep D (2026-12-02): two substances that became registry rows.
//!
//! Silver nitrate with sodium hydroxide was reported supersaturated against
//! the wateq4f phase Ag2O with no registry solid to book it as, so the
//! beaker stayed clear; ammonium sulfate was an unknown name. Both are now
//! data rows (registry identity, NBS/Wagman 1982 Cp, a cited density); the
//! crosswalk finds wateq4f's Ag2O phase by composition, with no code path
//! of its own.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &[&str]) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for op in script {
        bench
            .step_with(
                kerotakis_core::script::parse_op(op)
                    .expect("parse")
                    .expect("a known verb"),
                &mut stack,
                &PermissiveScreen,
            )
            .expect("step");
    }
    bench
}

fn solid(bench: &Bench, key: &str) -> f64 {
    bench.vessels[0]
        .contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn silver_nitrate_and_hydroxide_precipitate_silver_oxide() {
    let bench = run(&[
        "add v1 water 50mL",
        "add v1 AgNO3 0.001mol",
        "add v1 NaOH 0.001mol",
    ]);
    // 1 mmol Ag+ and 1 mmol OH-: at most 0.5 mmol Ag2O; wateq4f's
    // Ag2O log K 12.58 leaves only a small fraction in solution.
    let ag2o = solid(&bench, "Ag2O");
    assert!(
        ag2o > 3.0e-4 && ag2o <= 5.0e-4 + 1e-12,
        "Ag2O {ag2o}: {:?}",
        bench.vessels[0].contents
    );
}

#[test]
fn ammonium_sulfate_dissolves_to_a_mildly_acidic_solution() {
    let bench = run(&["add v1 water 50mL", "add v1 (NH4)2SO4 0.005mol"]);
    let ph = bench.vessels[0]
        .solution
        .as_ref()
        .expect("characterised")
        .ph;
    // 0.2 mol/kg ammonium, pKa 9.25: pH near 5, acidic.
    assert!(
        ph > 4.0 && ph < 6.5,
        "pH {ph}: {:?}",
        bench.vessels[0].contents
    );
    assert!(solid(&bench, "(NH4)2SO4") < 1e-9);
}
