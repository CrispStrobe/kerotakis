//! Copper(II) and carbonate meeting in water: the basic carbonate comes down,
//! whichever goes in first, and not where something else holds the copper.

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

fn solid(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

const COPPER: &str = "add v1 CuSO4 0.002mol";

#[test]
fn soda_and_copper_sulfate_give_the_basic_carbonate_in_either_order() {
    for lines in [
        [COPPER, "add v1 Na2CO3 0.002mol"],
        ["add v1 Na2CO3 0.002mol", COPPER],
        [COPPER, "add v1 NaHCO3 0.004mol"],
    ] {
        let v = run(&["add v1 water 50mL", lines[0], lines[1]]);
        let green = solid(&v, "Cu2(OH)2CO3");
        assert!((9.0e-4..=1.0e-3).contains(&green), "{lines:?}: {green}");
        assert!(solid(&v, "Cu(OH)2") < 1e-9, "{lines:?}");
        // Half the soda's carbonate is in the solid; the acid freed by it
        // turns the rest to carbonic acid.
        let ph = v.solution.as_ref().unwrap().ph;
        assert!((4.8..6.5).contains(&ph), "{lines:?}: pH {ph}");
    }
}

#[test]
fn lye_gives_the_hydroxide_and_acid_keeps_copper_dissolved() {
    let lye = run(&["add v1 water 50mL", COPPER, "add v1 NaOH 0.004mol"]);
    assert!(solid(&lye, "Cu(OH)2") > 1.9e-3);
    assert!(solid(&lye, "Cu2(OH)2CO3") < 1e-9);

    let acid = run(&[
        "add v1 water 50mL",
        COPPER,
        "add v1 HCl 0.01mol",
        "add v1 Na2CO3 0.002mol",
    ]);
    assert!(solid(&acid, "Cu2(OH)2CO3") < 1e-9);
}

#[test]
fn citrate_holds_the_copper() {
    let v = run(&[
        "add v1 water 50mL",
        "add v1 citric_acid 0.004mol",
        "add v1 Na2CO3 0.012mol",
        COPPER,
    ]);
    assert!(solid(&v, "Cu2(OH)2CO3") < 1e-9, "{:?}", v.contents);
}
