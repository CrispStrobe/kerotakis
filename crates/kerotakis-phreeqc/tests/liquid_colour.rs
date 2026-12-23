//! A step says when the liquid takes another colour, in the word `look` uses.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

/// The colour changes each line announces.
fn changes(script: &str) -> Vec<Vec<(String, String)>> {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    script
        .lines()
        .map(|line| {
            let op = kerotakis_core::script::parse_op(line)
                .expect("parse")
                .expect("a known verb");
            bench
                .step_with(op, &mut stack, &PermissiveScreen)
                .expect("step")
                .into_iter()
                .filter_map(|event| match event {
                    Event::LiquidColourChanged { from, to, .. } => Some((from, to)),
                    _ => None,
                })
                .collect()
        })
        .collect()
}

fn turn(from: &str, to: &str) -> Vec<(String, String)> {
    vec![(from.to_string(), to.to_string())]
}

#[test]
fn iodine_from_iodate_is_announced_and_starch_changes_it_again() {
    let said = changes(
        "add v1 water 100mL\nadd v1 KI 0.02mol\nadd v1 H2SO4 0.01mol\nadd v1 KIO3 0.001mol\nadd v1 starch 0.2g",
    );
    assert_eq!(said[3], turn("colourless", "brown"));
    assert_eq!(said[4], turn("brown", "blue-black"));
    assert!(said[..3].iter().all(Vec::is_empty), "{said:?}");
}

#[test]
fn an_unchanged_colour_and_a_first_filling_say_nothing() {
    let said = changes("add v1 water 100mL\nadd v1 KMnO4 0.0002mol\nadd v1 water 50mL\nlook v1");
    assert_eq!(said[1], turn("colourless", "purple"));
    for quiet in [0, 2, 3] {
        assert!(said[quiet].is_empty(), "{said:?}");
    }
}

/// Undissolved powder clouds the water; that is not a colour.
#[test]
fn stirred_up_powder_is_no_colour_change() {
    let said = changes("add v1 water 100mL\nadd v1 CaCO3 5g\nstir v1 600rpm 30s\nwait 1h");
    assert!(said.iter().all(Vec::is_empty), "{said:?}");
}
