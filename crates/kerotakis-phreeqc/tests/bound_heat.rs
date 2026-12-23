//! The heat of binding a ligand or losing a proton, for species the ledger
//! books under another name (`enthalpy::bound_heat_j`).

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// Temperature of a vessel after the script, °C.
fn end_c(commands: &[&str], vessel: usize) -> f64 {
    let mut bench = Bench::new();
    let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
    let tail: Vec<Box<dyn Equilibrator>> =
        vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
    let mut solver = SolverStack::new(kerotakis_stack::standard_solvers(tail));
    for command in commands {
        let op = kerotakis_core::script::parse_op(command).unwrap().unwrap();
        bench
            .step_with(op, &mut solver, &PermissiveScreen)
            .unwrap_or_else(|e| panic!("{command}: {e:?}"));
    }
    bench.vessels[vessel].temperature.0 - 273.15
}

#[test]
fn a_complex_warms_the_same_whichever_way_it_is_poured() {
    let together = end_c(
        &[
            "add v1 water 100mL",
            "add v1 NH3 0.1mol",
            "add v1 CuSO4 0.01mol",
        ],
        0,
    );
    let parts = [
        "add v1 water 50mL",
        "add v1 NH3 0.1mol",
        "new beaker",
        "add v2 water 50mL",
        "add v2 CuSO4 0.01mol",
    ];
    let into_ammonia = end_c(&[&parts[..], &["pour v2 v1"]].concat(), 0);
    let into_copper = end_c(&[&parts[..], &["pour v1 v2"]].concat(), 1);
    let salt_alone = end_c(&["add v1 water 100mL", "add v1 CuSO4 0.01mol"], 0);
    assert!(
        (together - into_ammonia).abs() < 0.05,
        "{together} {into_ammonia}"
    );
    assert!(
        (into_copper - into_ammonia).abs() < 0.05,
        "{into_copper} {into_ammonia}"
    );
    assert!(
        (1.0..2.3).contains(&(together - salt_alone)),
        "{together} {salt_alone}"
    );
}

#[test]
fn silver_diammine_gives_the_heat_of_the_nbs_tables() {
    // 0.01 mol at -56.3 kJ/mol in 0.1 L: 1.3 K.
    let before = end_c(&["add v1 water 100mL", "add v1 AgNO3 0.01mol"], 0);
    let after = end_c(
        &[
            "add v1 water 100mL",
            "add v1 AgNO3 0.01mol",
            "add v1 NH3 0.03mol",
        ],
        0,
    );
    assert!((1.0..1.6).contains(&(after - before)), "{before} {after}");
}

#[test]
fn oxalic_acid_and_lye_end_alike_in_either_order() {
    let acid_first = end_c(
        &[
            "add v1 water 100mL",
            "add v1 H2C2O4 0.02mol",
            "add v1 NaOH 0.04mol",
        ],
        0,
    );
    let lye_first = end_c(
        &[
            "add v1 water 100mL",
            "add v1 NaOH 0.04mol",
            "add v1 H2C2O4 0.02mol",
        ],
        0,
    );
    assert!(
        (acid_first - lye_first).abs() < 0.1,
        "{acid_first} {lye_first}"
    );
    assert!((33.0..36.0).contains(&acid_first), "{acid_first}");
}
