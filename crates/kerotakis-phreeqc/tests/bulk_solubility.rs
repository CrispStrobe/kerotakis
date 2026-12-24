//! A bulk salt with a sourced solubility stops dissolving at saturation.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &str) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let op = kerotakis_core::script::parse_op(line).unwrap().unwrap();
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench
}

fn contents(bench: &Bench) -> &[vessel::Portion] {
    &bench.vessel(VesselId(0)).unwrap().contents
}

fn solid(bench: &Bench, key: &str) -> f64 {
    contents(bench)
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn element(bench: &Bench, symbol: &str) -> f64 {
    contents(bench)
        .iter()
        .filter_map(|p| {
            let data = species::lookup_key(&p.species.0)?;
            let formula = stoich::parse_formula(data.formula).ok()?;
            Some(formula.counts.get(symbol).copied().unwrap_or(0.0) * p.moles.0)
        })
        .sum()
}

#[test]
fn saturation_keeps_the_excess_and_every_atom() {
    let salt = "BaCl2·2H2O";
    let bench = run("add v1 water 50mL\nadd v1 BaCl2·2H2O 40g\nwait 1h");
    let added = 40.0 / species::lookup_key(salt).unwrap().molar_mass;
    let left = solid(&bench, salt);
    // 35.7 g BaCl2 per 100 g of water at 20 C and 38.2 g at 30 C, the
    // hydrate's own water included; the beaker stands at the room's 25 C.
    let dissolved = added - left;
    let water_g = contents(&bench)
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * 18.015)
        .sum::<f64>();
    let grams = dissolved * 208.23;
    assert!(
        (grams / water_g - 0.369).abs() < 0.003,
        "{grams} g in {water_g} g"
    );
    assert!((element(&bench, "Ba") - added).abs() < 1e-6 * added);
    assert!((element(&bench, "Cl") - 2.0 * added).abs() < 1e-5 * added);
}

#[test]
fn more_water_takes_up_the_rest() {
    let bench =
        run("add v1 water 50mL\nadd v1 BaCl2·2H2O 40g\nwait 1min\nadd v1 water 100mL\nwait 1min");
    assert!(solid(&bench, "BaCl2·2H2O") < 1e-9);
}

#[test]
fn hot_water_has_no_datum_and_no_bound() {
    let bench = run("add v1 water 50mL\nheat v1 11kJ\nadd v1 BaCl2·2H2O 20g\nwait 1min");
    assert!(solid(&bench, "BaCl2·2H2O") < 1e-9);
}
