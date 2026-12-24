//! An oxidant that turns sulfite into sulfate sets protons free. They stay in the
//! ledger: hydrogen is conserved, and the ions in the beaker balance.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn hydrogen_and_charge(vessel: &Vessel) -> (f64, f64) {
    let (mut hydrogen, mut charge) = (0.0, 0.0);
    for portion in &vessel.contents {
        // Counts titratable base, in no formula: a hydroxide's worth each.
        let (h, z) = if portion.species.0 == species::BASE_EQUIVALENTS {
            (1.0, -1.0)
        } else {
            let data = species::lookup(&portion.species).expect("registered");
            let formula = stoich::parse_formula(data.formula).expect("formula");
            (
                formula.counts.get("H").copied().unwrap_or(0.0),
                formula.charge,
            )
        };
        hydrogen += h * portion.moles.0;
        charge += z * portion.moles.0;
    }
    (hydrogen, charge)
}

#[test]
fn the_acid_that_oxidised_sulfite_gives_is_booked() {
    let oxidants = ["I2", "Br2", "ClO-", "H2O2", "KIO3"];
    for oxidant in oxidants {
        for (sulfite, amount) in [
            ("NaHSO3", 0.001),
            ("NaHSO3", 0.003),
            ("Na2SO3", 0.001),
            ("Na2SO3", 0.003),
        ] {
            let mut bench = Bench::new();
            let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
            let tail: Vec<Box<dyn Equilibrator>> =
                vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
            let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
            let mut before = 0.0;
            for line in [
                "add v1 water 100mL".to_string(),
                "add v1 KI 0.001mol".to_string(),
                format!("add v1 {oxidant} 0.002mol"),
                format!("add v1 {sulfite} {amount}mol"),
            ] {
                before = bench
                    .vessel(VesselId(0))
                    .map_or(0.0, |vessel| hydrogen_and_charge(vessel).0);
                let op = kerotakis_core::script::parse_op(&line)
                    .expect("parse")
                    .expect("a known verb");
                bench
                    .step_with(op, &mut stack, &PermissiveScreen)
                    .expect("step");
            }
            let told = format!("{oxidant} with {amount} mol {sulfite}");
            let brought = if sulfite == "NaHSO3" { amount } else { 0.0 };
            let (hydrogen, charge) = hydrogen_and_charge(bench.vessel(VesselId(0)).unwrap());
            assert!(
                (hydrogen - before - brought).abs() < 2e-5,
                "{told}: hydrogen {} became {hydrogen}",
                before + brought
            );
            assert!(charge.abs() < 2e-5, "{told}: charge {charge}");
        }
    }
}
