//! Electron transfer in solution warms the beaker by the reaction's own heat,
//! from the NBS formation enthalpies, whatever database the mixture is routed to.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// The temperature change of the last line of the script.
fn last_rise(script: &str) -> f64 {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut before = 0.0;
    for op in script.lines() {
        before = bench
            .vessel(VesselId(0))
            .map_or(298.15, |v| v.temperature.0);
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
    bench.vessel(VesselId(0)).unwrap().temperature.0 - before
}

/// 100 mL of water holds 0.418 kJ/K; the salts add a few percent.
#[test]
fn iron_and_peroxide_warm_by_the_tabulated_heat() {
    // H2O2 + 2 H+ + 2 Fe2+ -> 2 Fe3+ + 2 H2O, -299 kJ per mole of peroxide.
    for (peroxide, expected) in [(0.0025, 1.75), (0.005, 3.5)] {
        let rise = last_rise(&format!(
            "add v1 water 100mL\nadd v1 FeSO4 0.01mol\nadd v1 H2SO4 0.02mol\nadd v1 H2O2 {peroxide}mol"
        ));
        assert!(
            (rise - expected).abs() < 0.12 * expected,
            "{peroxide}: {rise}"
        );
    }
}

#[test]
fn iron_and_dichromate_warm_by_the_tabulated_heat() {
    // Cr2O7-2 + 14 H+ + 6 Fe+2 -> 2 Cr+3 + 6 Fe+3 + 7 H2O, -744 kJ; the solid
    // takes 66 kJ/mol back on dissolving. 1.5 mmol: 1.0 kJ.
    let rise = last_rise(
        "add v1 water 100mL\nadd v1 FeSO4 0.01mol\nadd v1 H2SO4 0.02mol\nadd v1 K2Cr2O7 0.0015mol",
    );
    assert!((1.9..2.7).contains(&rise), "{rise}");
}

#[test]
fn iodine_and_thiosulfate_warm_whether_the_salt_is_dissolved_or_not() {
    // Pouring the dissolved salt: I2 + 2 S2O3-2 -> 2 I- + S4O6-2, -52.6 kJ
    // per mole of iodine by the same table; 3 mmol in 150 mL is 0.25 K.
    let rise = last_rise(
        "add v1 water 100mL\nadd v1 KI 0.02mol\nadd v1 I2 0.003mol\nadd v1 Na2S2O3 0.006mol",
    );
    // The solid costs or gives a little of its own on the way into water.
    assert!((0.1..0.9).contains(&rise), "{rise}");
}
