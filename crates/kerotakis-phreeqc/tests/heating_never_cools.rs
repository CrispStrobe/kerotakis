//! A burner under a flask does not make it colder.
//!
//! Boiling, crystallising, drying and the gases that leave all take heat, and
//! each may hold the thermometer still. None may take more of it than the step
//! brought. One salt here for every way in which that went wrong.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// What a step may end below its beginning, K. A saturated solution boils a
/// few degrees above the temperature at which its dry crystals give off steam,
/// and a solution that loses a gas can end a little cooler than it stood.
const BACK_K: f64 = 10.0;

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

/// The thermometer before and after each dose of heat, °C.
fn heated(salt: &str, doses: usize) -> Vec<f64> {
    let (mut bench, mut stack) = (Bench::new(), stack());
    let mut read = Vec::new();
    let mut step = |line: &str| {
        let op = parse_op(line).unwrap().expect("an operation");
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
        bench.vessels[0].temperature.to_celsius()
    };
    step("new beaker");
    step(&format!("add v1 {salt} 0.05mol"));
    read.push(step("add v1 water 3mL"));
    for _ in 0..doses {
        read.push(step("heat v1 2kJ"));
    }
    read
}

fn never_colder(cases: &[(&str, usize)]) {
    for (salt, doses) in cases {
        let read = heated(salt, *doses);
        assert!(
            read.windows(2).all(|pair| pair[1] > pair[0] - BACK_K),
            "{salt}: {read:.1?}"
        );
        assert!(read[*doses] > read[0] + 40.0, "{salt}: {read:.1?}");
    }
}

/// What the last water leaves behind dries in the same step. It used to stand
/// at 335 °C as a hydrate and drop to 121 °C in the next.
#[test]
fn a_residue_dries_while_the_heat_is_there() {
    never_colder(&[("BaCl2", 7), ("NiCl2", 9), ("SrCl2·6H2O", 9)]);
}

/// Salt that takes up heat as it comes out, or a hydroxide that waits under
/// the water for it to boil: 218 °C, then -7 °C.
#[test]
fn boiling_leaves_the_crystals_their_heat() {
    never_colder(&[("KOH", 8), ("Ba(OH)2", 8), ("Na2S2O3", 8)]);
}

/// Two states of one heat content: the vessel stays by the one it is in.
/// These went from 136 °C to 24 °C and from 103 °C to 1 °C.
#[test]
fn a_boiling_melt_does_not_fall_into_its_cold_twin() {
    never_colder(&[
        ("Co(NO3)2", 8),
        ("cobalt_nitrate_hexahydrate", 11),
        ("FeCl3", 7),
    ]);
}

/// Ammonia that carbon dioxide takes along cools what it leaves, and a cooler
/// solution gives off less of it: 25 °C, then -104 °C.
#[test]
fn bubbles_take_no_more_heat_than_there_is() {
    never_colder(&[("(NH4)2CO3", 6)]);
}

/// Magnesium sulfate falls apart at one temperature, below its melting point
/// (1400 K, Stern & Weise 1966). It stood at 948 °C after one step and at
/// 889 °C after the next, as each began under fresh air.
#[test]
fn magnesium_sulfate_falls_apart_at_one_temperature() {
    for (salt, doses) in [("MgSO4", 12), ("epsomite", 23)] {
        let read = heated(salt, doses);
        let hot: Vec<f64> = read.into_iter().filter(|at| *at > 900.0).collect();
        assert!(hot.len() > 4, "{salt}: {hot:.1?}");
        let (first, last) = (hot[1], hot[hot.len() - 1]);
        assert!((1070.0..1127.0).contains(&last), "{salt}: {hot:.1?}");
        assert!((last - first).abs() < 0.5, "{salt}: {hot:.1?}");
    }
}

/// The last kilojoules take a strong solution far above its boiling point, and
/// the engine was asked about liquid water at 287 °C. The boil comes first,
/// the salt it leaves over comes out, and then the engine has an answer.
#[test]
fn soda_and_glauber_salt_boil_dry_without_a_failure() {
    for salt in ["Na2SO4·10H2O", "Na2CO3·10H2O"] {
        let (mut bench, mut stack) = (Bench::new(), stack());
        for line in ["new beaker", &format!("add v1 {salt} 0.02mol")] {
            let op = parse_op(line).unwrap().expect("an operation");
            bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
        }
        for dose in 0..14 {
            let op = parse_op("heat v1 1kJ").unwrap().expect("an operation");
            let events = bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
            assert!(
                !events
                    .iter()
                    .any(|event| matches!(event, Event::SolverFailed { .. })),
                "{salt}, dose {dose}: {events:#?}"
            );
        }
        assert!(bench.vessels[0].temperature.to_celsius() > 300.0, "{salt}");
    }
}
