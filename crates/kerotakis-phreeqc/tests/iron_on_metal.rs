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

/// Splitting the time does not change how far it gets.
#[test]
fn one_wait_equals_two() {
    let one = Run::new(&format!("{ETCH}\ngrind v1 Cu 1500um\nwait 70min"));
    let two = Run::new(&format!(
        "{ETCH}\ngrind v1 Cu 1500um\nwait 35min\nwait 35min"
    ));
    let (one, two) = (one.moles("Cu"), two.moles("Cu"));
    assert!((one - two).abs() < 2e-5, "{one} {two}");
}

/// 2 Fe+3 + Cu -> 2 Fe+2 + Cu+2 by the NBS tables: 2(-89.1) + 64.77 - 2(-48.5)
/// = -16.4 kJ per mole of copper. The chloride complexes shift it a little.
#[test]
fn etching_copper_warms_by_the_tabulated_heat() {
    let run = Run::new(&format!("{ETCH}\nstir v1 600rpm 60s"));
    let expected = 16.4 * run.moles("Fe+2") / 2.0 / 0.43;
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
