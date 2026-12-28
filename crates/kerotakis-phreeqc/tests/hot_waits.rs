//! A slow reaction in a hot vessel does not change how the room takes it.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// Water (mol) left and °C after an hour, from about 60 °C.
fn after_an_hour(metal: &str, waits: &str) -> (f64, f64) {
    let mut bench = Bench::new();
    let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
    let tail: Vec<Box<dyn Equilibrator>> = vec![Box::new(
        displacement::DisplacementEquilibrator::wrapping(engine),
    )];
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
    let script = format!("add v1 water 100mL\n{metal}heat v1 15kJ\n{waits}");
    for line in script.lines() {
        let op = kerotakis_core::script::parse_op(line)
            .expect("parse")
            .expect("a known verb");
        bench
            .step_with(op, &mut stack, &PermissiveScreen)
            .expect("step");
    }
    let vessel = bench.vessel(VesselId(0)).unwrap();
    (
        vessel.moles_of(&SpeciesId::new("water")).0,
        vessel.temperature.0,
    )
}

/// Iron powder rusts in it by less than a millimole. The wait used to dry the
/// water at the temperature it ended at, to 0.4 of what goes without iron.
#[test]
fn water_with_rusting_iron_dries_like_water() {
    let start = 100.0 * 0.997 / constants::WATER_MOLAR_MASS_G_PER_MOL;
    let (plain, plain_k) = after_an_hour("", "wait 60min");
    let gone = start - plain;
    assert!(gone > 0.04, "{gone}");
    for waits in ["wait 60min", "wait 30min\nwait 30min"] {
        let (water, k) = after_an_hour("add v1 Fe 5g\n", waits);
        assert!((water - plain).abs() < 0.05 * gone, "{water} {plain}");
        assert!((k - plain_k).abs() < 0.2, "{k} {plain_k}");
    }
}
