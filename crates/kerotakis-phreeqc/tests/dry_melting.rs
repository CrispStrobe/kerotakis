//! Solids heated dry in a crucible: they melt where they should, take the heat
//! of melting while they do, and give it back when they freeze.

use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

struct Crucible {
    bench: Bench,
    stack: SolverStack,
}

impl Crucible {
    fn with(salt: &str) -> Self {
        let stack = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
            Box::new(PhreeqcEquilibrator::new().expect("engine")),
        ))]);
        let mut crucible = Self {
            bench: Bench::new(),
            stack,
        };
        crucible.step("new crucible");
        crucible.step(&format!("add v1 {salt} 0.02mol"));
        crucible
    }

    fn step(&mut self, line: &str) -> Vec<Event> {
        let op = parse_op(line).unwrap().expect("an operation");
        self.bench
            .step_with(op, &mut self.stack, &PermissiveScreen)
            .unwrap()
    }

    fn celsius(&self) -> f64 {
        self.bench.vessels[0].temperature.to_celsius()
    }

    fn holds(&self, key: &str, phase: Phase) -> f64 {
        self.bench.vessels[0]
            .contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase == phase)
            .map(|p| p.moles.0)
            .sum()
    }
}

/// Joules it takes to melt 0.02 mol, from the first drop to the last crystal,
/// in doses of 20 J, and the temperature it happens at.
fn melting(salt: &str) -> (f64, f64) {
    let mut crucible = Crucible::with(salt);
    let (mut joules, mut at) = (0.0, f64::NAN);
    for _ in 0..400 {
        crucible.step("heat v1 20J");
        let (solid, liquid) = (
            crucible.holds(salt, Phase::Solid),
            crucible.holds(salt, Phase::Liquid),
        );
        if solid > 1e-9 && liquid > 1e-9 {
            joules += 20.0;
            at = crucible.celsius();
        }
        if solid <= 1e-9 {
            return (at, joules);
        }
    }
    panic!("{salt} never melted: {} °C", crucible.celsius());
}

/// Melting points and heats of melting, kJ/mol, as printed: Bureau of Mines
/// Bulletin 674 (halides), Circular 500 (silver nitrate), International
/// Critical Tables V (the organic ones).
#[test]
fn each_melts_at_its_own_temperature_for_its_own_heat() {
    for (salt, celsius, kj) in [
        ("AgCl", 455.0, 12.32),
        ("ZnCl2", 290.0, 9.75),
        ("KI", 685.0, 24.02),
        ("PbI2", 412.0, 23.43),
        ("AgNO3", 210.0, 11.55),
        ("benzoic_acid", 122.4, 17.3),
        ("menthol", 42.9, 12.2),
        ("naphthol", 122.9, 18.8),
    ] {
        let (at, joules) = melting(salt);
        assert!((at - celsius).abs() < 1.0, "{salt}: {at:.1} °C");
        assert!(
            (joules - 20.0 * kj).abs() <= 25.0,
            "{salt}: {joules} J against {:.0}",
            20.0 * kj
        );
    }
}

/// The crystals still in the melt went into solution in it, as a catalyst of
/// peroxide would in water, and the solver then asked for a crystal at 1050 K.
#[test]
fn a_melt_does_not_dissolve_its_own_crystals() {
    let mut crucible = Crucible::with("KI");
    for line in ["heat v1 900J", "heat v1 100J", "heat v1 1kJ"] {
        for event in crucible.step(line) {
            assert!(
                !matches!(event, Event::Dissolved { .. } | Event::SolverFailed { .. }),
                "{line}: {event:?}"
            );
        }
        assert_eq!(crucible.holds("KI", Phase::Aqueous), 0.0, "{line}");
    }
    assert!((crucible.holds("KI", Phase::Liquid) - 0.02).abs() < 1e-9);
}

/// Bromides did not come through the thermal solver at all: their two elements
/// are only ever found together.
#[test]
fn hot_bromides_stay_what_they_are() {
    for salt in ["KBr", "NaBr"] {
        let mut crucible = Crucible::with(salt);
        let events = crucible.step("heat v1 2kJ");
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::SolverFailed { .. })),
            "{salt}: {events:?}"
        );
        assert!((crucible.holds(salt, Phase::Liquid) - 0.02).abs() < 1e-9);
    }
}

/// Yellow lead iodide melts, and only then does air drive iodine out of it.
#[test]
fn lead_iodide_melts_before_it_gives_off_iodine() {
    let mut crucible = Crucible::with("PbI2");
    let mut melted = false;
    for _ in 0..30 {
        let events = crucible.step("heat v1 100J");
        let violet = events
            .iter()
            .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "I2"));
        assert!(!violet || melted, "{:.0} °C", crucible.celsius());
        if violet {
            assert!(crucible.holds("PbO", Phase::Solid) > 0.0);
            return;
        }
        melted |= crucible.holds("PbI2", Phase::Liquid) > 0.0;
    }
    panic!("no iodine up to {:.0} °C", crucible.celsius());
}

/// Its own vapour was taken for a gas that bubbles through it and carries more
/// of it away: 171 °C, then 114 °C with the burner on.
#[test]
fn boiling_phenol_stays_at_its_boiling_point() {
    let mut crucible = Crucible::with("phenol");
    crucible.step("heat v1 600J");
    let mut plateau = 0;
    for _ in 0..8 {
        crucible.step("heat v1 100J");
        if crucible.holds("phenol", Phase::Liquid) < 1e-6 {
            break;
        }
        plateau += usize::from((crucible.celsius() - 181.85).abs() < 0.5);
    }
    assert!(plateau >= 4, "{plateau} at {:.1} °C", crucible.celsius());
}

/// Dry baking soda stands at 80 °C while it falls apart, and its water leaves
/// with the carbon dioxide. It went back from 80 to 51 °C with the burner on,
/// and the film of water on the powder defeated two solvers.
#[test]
fn dry_baking_soda_gives_steam_and_gas_alike() {
    let mut crucible = Crucible::with("NaHCO3");
    crucible.step("heat v1 100J");
    for joules in [100, 200, 200] {
        let events = crucible.step(&format!("heat v1 {joules}J"));
        let gas = |key: &str| -> f64 {
            events
                .iter()
                .filter_map(|event| match event {
                    Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
                    _ => None,
                })
                .sum()
        };
        // 91.60 kJ for the reaction and 44.01 for the steam, at 25 °C.
        let expected = f64::from(joules) / 135_600.0;
        assert!((gas("CO2") / expected - 1.0).abs() < 0.03, "{events:#?}");
        assert!((gas("water") / gas("CO2") - 1.0).abs() < 1e-6);
        assert!((crucible.celsius() - 79.85).abs() < 0.1);
        assert!(!events
            .iter()
            .any(|event| matches!(event, Event::SolverFailed { .. })));
    }
}

/// Steam under a lid is water again when it is cold, in one dose or in many:
/// a dose that landed below 0 °C used to leave it steam at -99 °C.
#[test]
fn steam_gives_its_heat_back_however_the_cooling_is_dealt_out() {
    let end = |doses: &[&str]| {
        let mut flask = Crucible::with("water");
        for line in ["add v1 water 0.03mol", "seal v1 10L", "heat v1 6kJ"] {
            flask.step(line);
        }
        for dose in doses {
            flask.step(&format!("cool v1 {dose}"));
        }
        (flask.celsius(), flask.holds("water", Phase::Gas))
    };
    let (t, steam) = end(&["5kJ"]);
    assert!((20.0..45.0).contains(&t), "{t}");
    assert!(steam < 0.025, "{steam}");
    for doses in [&["2kJ", "3kJ"][..], &["1kJ"; 5][..]] {
        let (again, left) = end(doses);
        assert!((again - t).abs() < 0.5, "{doses:?}: {again} against {t}");
        assert!((left - steam).abs() < 1e-3, "{doses:?}: {left} and {steam}");
    }
}
