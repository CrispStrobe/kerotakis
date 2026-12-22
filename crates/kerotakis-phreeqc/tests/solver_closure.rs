//! Mixtures the aqueous solve used to refuse although they have an answer:
//! a few millilitres of alkali under a closed gas space, where the change per
//! pass is smaller than the ledger can book, and copper held by citrate, which
//! PHREEQC reaches only in small Newton steps.

#![cfg(feature = "engine")]
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &str) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for op in script.lines() {
        let events = bench
            .step_with(
                kerotakis_core::script::parse_op(op)
                    .expect("parse")
                    .expect("a known verb"),
                &mut stack,
                &PermissiveScreen,
            )
            .expect("step");
        for event in &events {
            assert!(
                !matches!(event, Event::SolverFailed { .. }),
                "{script}\n{event:?}"
            );
        }
    }
    bench
}

fn ph(bench: &Bench) -> f64 {
    let vessel = bench.vessel(VesselId(0)).unwrap();
    vessel.solution.as_ref().expect("a solution").ph
}

#[test]
fn alkali_swallows_carbon_dioxide_in_any_small_volume() {
    for (water, base) in [(2, "NaOH"), (5, "NaOH"), (5, "KOH"), (20, "NaOH")] {
        let bench = run(&format!(
            "add v1 water {water}mL\nadd v1 {base} 0.01mol\nseal v1 50mL\nadd v1 CO2 0.002mol"
        ));
        // Five hydroxides per carbon dioxide: carbonate forms and base is left.
        assert!(ph(&bench) > 12.0, "{water} mL {base}: pH {}", ph(&bench));
        let gas = bench
            .vessel(VesselId(0))
            .unwrap()
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Gas && p.species.0 == "CO2")
            .map(|p| p.moles.0)
            .sum::<f64>();
        assert!(gas < 1e-5, "{water} mL {base}: {gas} mol CO2 left as gas");
    }
}

#[test]
fn copper_citrate_solves_with_either_base_cold_or_hot() {
    for (last, low, high) in [
        // Six sodium for six citrate protons: a weakly acid carbonate brew.
        ("add v1 Na2CO3 0.003mol", 3.0, 8.0),
        ("add v1 Na2CO3 0.002mol", 2.0, 7.0),
        ("add v1 NaOH 0.01mol", 10.0, 13.5),
        ("add v1 NaOH 0.01mol\nheat v1 0.2kJ", 9.5, 13.5),
    ] {
        for water in [5, 10] {
            let bench = run(&format!(
                "add v1 water {water}mL\nadd v1 CuSO4 0.001mol\nadd v1 citric_acid 0.002mol\n{last}"
            ));
            let ph = ph(&bench);
            assert!((low..=high).contains(&ph), "{water} mL, {last}: pH {ph}");
        }
    }
}
