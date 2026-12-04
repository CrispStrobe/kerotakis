//! The boiling-curve lesson on the production stack: at 101.325 kPa an open
//! vessel never holds liquid water above its boiling point, and the heat
//! past the plateau goes to vaporisation (reported: liquid water at 167 C
//! and 470 C in v2-v4).

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn production_stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

fn water(v: &Vessel, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn the_heating_curve_holds_at_the_plateau_while_liquid_water_remains() {
    let script = include_str!("../../../lessons/boiling-curve.lab");
    let mut bench = Bench::new();
    let mut stack = production_stack();
    let mut boiled = [0.0_f64; 4];
    for line in script.lines() {
        let Ok(Some(op)) = parse_op(line) else {
            continue;
        };
        let heating = matches!(op, Operator::Heat { .. });
        let events = bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
        for e in &events {
            if let Event::GasEvolved {
                vessel,
                species,
                moles,
            } = e
            {
                if species.0 == "water" && vessel.0 < 4 {
                    boiled[vessel.0] += moles.0;
                }
            }
        }
        if !heating {
            continue;
        }
        for v in &bench.vessels {
            assert!((v.pressure.0 - 101_325.0).abs() < 1.0, "open vessel");
            if water(v, Phase::Liquid) > 1e-9 {
                // The boiling point the step itself boiled at (the salted
                // v4 carries its activity there); the vessel's own reading
                // where nothing boiled this step.
                let boiling = events
                    .iter()
                    .filter_map(|e| match e {
                        Event::StateChanged {
                            vessel,
                            species,
                            from: Phase::Liquid,
                            to: Phase::Gas,
                            at,
                            ..
                        } if *vessel == v.id && species.0 == "water" => Some(at.0),
                        _ => None,
                    })
                    .fold(solve::vessel_transitions(v).0.boiling_k, f64::max);
                assert!(
                    v.temperature.0 <= boiling + 0.1,
                    "{line}: v{} liquid water at {} K above its boiling point {boiling} K",
                    v.id.0 + 1,
                    v.temperature.0
                );
                assert!(
                    v.temperature.0 < 373.15 + 5.0,
                    "{line}: v{} liquid water at {} K",
                    v.id.0 + 1,
                    v.temperature.0
                );
            }
        }
    }
    // v1 stays below the plateau; v2-v4 are taken past it, and the excess
    // leaves as steam (v3 most of all).
    assert_eq!(boiled[0], 0.0);
    assert!(boiled[1] > 0.1 && boiled[3] > 0.1, "{boiled:?}");
    assert!(boiled[2] > boiled[1], "{boiled:?}");
}
