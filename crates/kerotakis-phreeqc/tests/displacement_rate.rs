//! One metal displaces another at once from powder, and from a strip or a
//! nail as fast as the ions diffuse to it.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

struct Run {
    bench: Bench,
    /// °C after each line.
    temperatures: Vec<f64>,
    events: Vec<Event>,
}

impl Run {
    fn new(script: &str) -> Self {
        let mut bench = Bench::new();
        let engine = PhreeqcEquilibrator::new().expect("engine");
        let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
            displacement::DisplacementEquilibrator::wrapping(Box::new(engine)),
        )]));
        let mut temperatures = Vec::new();
        let mut events = Vec::new();
        for line in script.lines() {
            let op = kerotakis_core::script::parse_op(line)
                .expect("parse")
                .expect("a known verb");
            events = bench
                .step_with(op, &mut stack, &PermissiveScreen)
                .expect("step");
            temperatures.push(bench.vessel(VesselId(0)).unwrap().temperature.0);
        }
        Self {
            bench,
            temperatures,
            events,
        }
    }

    fn moles(&self, key: &str) -> f64 {
        self.bench
            .vessel(VesselId(0))
            .unwrap()
            .moles_of(&SpeciesId::new(key))
            .0
    }

    fn says(&self, key: &str) -> bool {
        self.events.iter().any(
            |event| matches!(event, Event::NotYetModeled { reason: Some(r), .. } if r.key == key),
        )
    }
}

const STRIP: &str = "add v1 water 100mL\nadd v1 CuSO4 0.01mol\nadd v1 zinc_strip 5g";

#[test]
fn a_strip_needs_time_and_says_so() {
    let start = Run::new(STRIP);
    assert!(start.moles("Cu") < 1e-6, "{}", start.moles("Cu"));
    assert!(start.says("not-modeled.displacement-on-pieces"));
    assert!(!start.says("not-modeled.stays-as-the-metal"));
    let soon = Run::new(&format!("{STRIP}\nwait 5min"));
    assert!(
        (1e-5..3e-3).contains(&soon.moles("Cu")),
        "{}",
        soon.moles("Cu")
    );
    let late = Run::new(&format!("{STRIP}\nwait 24h"));
    assert!(late.moles("Cu") > 0.009, "{}", late.moles("Cu"));
}

#[test]
fn powder_reacts_on_contact() {
    let run = Run::new("add v1 water 100mL\nadd v1 CuSO4 0.01mol\nadd v1 Zn 5g");
    assert!(run.moles("Cu") > 0.0099, "{}", run.moles("Cu"));
}

#[test]
fn stirring_and_thinner_pieces_are_faster() {
    let still = Run::new(&format!("{STRIP}\nwait 5min")).moles("Cu");
    let stirred = Run::new(&format!("{STRIP}\nstir v1 600rpm 5min")).moles("Cu");
    let thin = Run::new(&format!("{STRIP}\ngrind v1 Zn 500um\nwait 5min")).moles("Cu");
    assert!(stirred > 1.5 * still, "{stirred} {still}");
    assert!(thin > 1.5 * still, "{thin} {still}");
}

#[test]
fn one_wait_equals_two() {
    let one = Run::new(&format!("{STRIP}\nwait 20min")).moles("Cu");
    let two = Run::new(&format!("{STRIP}\nwait 10min\nwait 10min")).moles("Cu");
    assert!((one / two - 1.0).abs() < 0.03, "{one} {two}");
}

/// Zn + Cu+2: 218 kJ per mole of copper, whether it takes a moment or minutes.
#[test]
fn the_heat_is_charged_once() {
    let run = Run::new(&format!("{STRIP}\nstir v1 600rpm 2min"));
    let n = run.temperatures.len();
    let rise = run.temperatures[n - 1] - run.temperatures[n - 2];
    let expected = 218.0 * run.moles("Cu") / 0.43;
    assert!(expected > 0.3, "{expected}");
    assert!(
        (0.8..1.15).contains(&(rise / expected)),
        "{rise} {expected}"
    );
}

/// Copper ions that a zinc strip has not had yet go to iron powder beside it.
#[test]
fn a_slow_piece_leaves_the_ions_to_powder_of_another_metal() {
    let run =
        Run::new("add v1 water 100mL\nadd v1 zinc_strip 5g\nadd v1 Fe 1g\nadd v1 CuSO4 0.005mol");
    assert!(run.moles("Cu") > 0.0049, "{}", run.moles("Cu"));
    assert!(run.moles("Fe") < 1.0 / 55.845 - 0.0049);
}

#[test]
fn fine_grains_drive_both_acid_dissolution_and_oxygen_transfer() {
    let run = |diameter| {
        Run::new(&format!(
        "add v1 water 50mL\nadd v1 H2SO4 0.01mol\nadd v1 Zn 0.005mol\ngrind v1 Zn {diameter}um\nwait 10s"
    ))
    };
    let extent = |trial: &Run, id: &str| -> f64 {
        trial
            .events
            .iter()
            .filter_map(|e| match e {
                Event::Reacted {
                    reaction, moles, ..
                } if reaction == id => Some(moles.0),
                _ => None,
            })
            .sum()
    };
    let reference = run(100);
    let fine = run(25);
    let acid = "zinc-acid-dissolution";
    let air = "zinc-corrosion";
    let ratio = extent(&fine, acid) / extent(&reference, acid);
    assert!((3.9..4.1).contains(&ratio), "{ratio}");
    assert!(extent(&fine, air) > extent(&reference, air));
    for trial in [&reference, &fine] {
        let loss = 0.005 - trial.moles("Zn");
        assert!((loss - extent(trial, acid) - 2.0 * extent(trial, air)).abs() < 1e-10);
    }
}

#[test]
fn sized_metal_keeps_its_finite_rate_in_strong_acid_after_grinding() {
    let script = "add v1 Zn 0.005mol\ngrind v1 Zn 50um\nadd v1 water 50mL\nadd v1 HCl 0.03mol";
    let start = Run::new(script).moles("Zn");
    let later = Run::new(&format!("{script}\nwait 10s")).moles("Zn");
    assert!((start - 0.005).abs() < 1e-10, "{start}");
    assert!(later > 0.0 && later < start, "{later}");
}
