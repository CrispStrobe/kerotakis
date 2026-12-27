//! Iron(III) eats a metal as fast as it reaches it, and the heat is the
//! reaction's own.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

struct Run {
    bench: Bench,
    before: f64,
}

impl Run {
    fn new(script: &str) -> Self {
        let mut bench = Bench::new();
        // The stack the program builds: displacement wraps the aqueous engine.
        let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
        let tail: Vec<Box<dyn Equilibrator>> =
            vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
        let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
        let mut before = 298.15;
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
        Self { bench, before }
    }

    fn moles(&self, key: &str) -> f64 {
        self.bench
            .vessel(VesselId(0))
            .unwrap()
            .moles_of(&SpeciesId::new(key))
            .0
    }

    /// Of the last line.
    fn rise(&self) -> f64 {
        self.bench.vessel(VesselId(0)).unwrap().temperature.0 - self.before
    }
}

/// Dry iron(III) chloride warms its water by 14 degrees; the etch starts when
/// that is gone.
const ETCH: &str = "add v1 water 100mL\nadd v1 FeCl3 0.04mol\ncool v1 6kJ\nadd v1 Cu 5g";

#[test]
fn adding_the_metal_takes_no_time_and_changes_nothing() {
    let run = Run::new(ETCH);
    assert!(run.moles("Fe+2") < 1e-6, "{}", run.moles("Fe+2"));
}

#[test]
fn a_copper_sheet_takes_hours() {
    // The sphere of a 0.5 mm sheet: 6V/A = 3 x 0.5 mm.
    let soon = Run::new(&format!("{ETCH}\ngrind v1 Cu 1500um\nwait 10min"));
    assert!((1e-4..0.012).contains(&soon.moles("Fe+2")));
    let day = Run::new(&format!("{ETCH}\ngrind v1 Cu 1500um\nwait 24h"));
    assert!(day.moles("Fe+2") > 0.036, "{}", day.moles("Fe+2"));
    let copper = 5.0 / 63.546 - day.moles("Cu");
    assert!((day.moles("Fe+2") / copper - 2.0).abs() < 0.05);
}

/// The copper and the water left after these waits, in a bath from the metal on
/// or in none.
fn left_after(waits: &[u32], celsius: Option<f64>) -> (f64, f64) {
    let mut run = Run::new(&format!("{ETCH}\ngrind v1 Cu 1500um"));
    let engine = Box::new(PhreeqcEquilibrator::new().expect("engine"));
    let tail: Vec<Box<dyn Equilibrator>> =
        vec![Box::new(DisplacementEquilibrator::wrapping(engine))];
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(tail));
    if let Some(celsius) = celsius {
        let bath = kerotakis_core::units::Kelvin(273.15 + celsius);
        let vessel = &mut run.bench.vessels[0];
        vessel.temperature = bath;
        vessel.thermal_mode = kerotakis_core::vessel::ThermalMode::Thermostatted(bath);
    }
    for minutes in waits {
        let op = kerotakis_core::script::parse_op(&format!("wait {minutes}min"));
        run.bench
            .step_with(
                op.expect("parse").expect("a known verb"),
                &mut stack,
                &PermissiveScreen,
            )
            .expect("step");
    }
    (run.moles("Cu"), run.moles("water"))
}

/// Splitting the time does not change how far it gets, but for two things that
/// happen between the waits. What evaporates in the first leaves the second a
/// stronger solution: by half of all that goes, for the half of the copper that
/// is still to come. And without a bath a wait takes the attack at the
/// temperature it begins with, so what the reaction warms and the drying cools
/// in it counts for the next one only: a beaker of water rests a third of a
/// degree below the room. That is worth less than half a degree. (Until
/// 2026-12-25 this was one limit of 2e-5 mol without a bath; the heat of
/// iron(III) chloride in 100 to 200 waters, since read from Berthelot, warms
/// the vessel more and made it 2.02e-5.)
#[test]
fn one_wait_equals_two() {
    let (metal, wet) = left_after(&[], Some(25.0));
    let split = |bath| {
        let ((one, water), (two, _)) = (left_after(&[70], bath), left_after(&[35, 35], bath));
        let stronger = 0.5 * (wet - water) / wet;
        (one, (one - two - stronger * 0.5 * (metal - one)).abs())
    };
    let ((warm, in_warm), (cold, in_cold)) = (split(Some(25.0)), split(Some(24.0)));
    assert!(in_warm.max(in_cold) < 2e-6, "{in_warm} {in_cold}");
    let a_degree = cold - warm;
    let (_, free) = split(None);
    assert!(free < 0.5 * a_degree, "{free}, a degree {a_degree}");
}

/// 2 FeCl3 + Cu -> 2 FeCl2 + CuCl2 by the solutions in the NBS tables of 1982
/// (pp. 2-154, 2-177 and 2-178): FeCl3 in 600 waters -530.9; with as much
/// chloride as there is here, 100 waters, FeCl2 -417.90 and CuCl2 -264.55.
/// That makes -38.6 kJ per mole of copper. The bare ions make -16.4, which
/// used to stand here: what iron(III) and chloride do to each other is more
/// than half of the heat.
#[test]
fn etching_copper_warms_by_the_tabulated_heat() {
    let run = Run::new(&format!("{ETCH}\nstir v1 600rpm 60s"));
    let expected = 38.6 * run.moles("Fe+2") / 2.0 / 0.43;
    assert!(expected > 0.2, "{expected}");
    assert!(
        (0.75..1.35).contains(&(run.rise() / expected)),
        "{} against {expected}",
        run.rise()
    );
}

/// Zinc that displaces copper charges its own heat, once: 218 kJ/mol.
#[test]
fn a_displacement_is_not_charged_twice() {
    let run = Run::new("add v1 water 100mL\nadd v1 CuSO4 0.01mol\nadd v1 Zn 2g");
    assert!((4.6..5.7).contains(&run.rise()), "{}", run.rise());
}
