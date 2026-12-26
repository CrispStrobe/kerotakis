//! Hydrates that melt with other salts in them, on the production stack.

use kerotakis_core::mixed_melt::{heat_held, stiffness_by_both};
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

const MELTING_WITH: [&str; 10] = [
    "NaCl",
    "KCl",
    "NH4Cl",
    "bischofite",
    "(NH4)2SO4",
    "Na2SO4·10H2O",
    "NaNO3",
    "Ca(NO3)2·4H2O",
    "CaCl2·6H2O",
    "Al(NO3)3·9H2O",
];

fn stack() -> SolverStack {
    kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )))])
}

/// The thermometer after each line.
fn run(script: &str) -> Vec<f64> {
    let (mut bench, mut stack) = (Bench::new(), stack());
    let step = |line: &str| {
        let op = parse_op(line).unwrap().expect("an operation");
        let said = bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
        let failed = said
            .iter()
            .find(|e| matches!(e, Event::SolverFailed { .. }));
        assert!(failed.is_none(), "{line}: {failed:?}");
        bench.vessels[0].temperature.to_celsius()
    };
    script.lines().map(step).collect()
}

fn near(got: f64, want: f64, by: f64, what: &str) {
    assert!((got - want).abs() <= by, "{what}: {got}, not {want}");
}

/// Where this share of the water is liquid, °C, to a quarter of a degree.
fn liquid_at(mixture: &[(&str, f64)], share: f64) -> f64 {
    let kelvins: Vec<f64> = (0..480).map(|i| 263.0 + 0.25 * f64::from(i)).collect();
    let held = heat_held(mixture, &kelvins).expect("a melt");
    let first = held.iter().position(|(_, wet)| *wet >= share);
    kelvins[first.expect("it melts")] - 273.15
}

/// Alum with saltpetre fell apart where it lay and cooled itself to -25 °C.
#[test]
fn dry_alum_stays_alum_beside_another_salt() {
    for alum in ["KAl(SO4)2·12H2O", "NH4Al(SO4)2·12H2O"] {
        for other in ["NaNO3", "KNO3", "(NH4)2SO4"] {
            let read = run(&format!("add v1 {alum} 45g\nadd v1 {other} 2g\nwait 60s"));
            near(read[2], 25.0, 0.1, &format!("{alum} with {other}"));
        }
        // Below the melting point of the pure alum. A melt of several salts
        // warms a little as more of it melts; a kilojoule without melting
        // would be 11 °C.
        let read = run(&format!(
            "add v1 {alum} 45g\nadd v1 NaNO3 2g\nheat v1 14kJ\nheat v1 1kJ"
        ));
        assert!((75.0..92.0).contains(&read[2]), "{alum}: {read:?}");
        let by = read[3] - read[2];
        assert!((-0.01..3.0).contains(&by), "{alum} still melts: {read:?}");
    }
}

/// It went to 88, 151 and 214 °C without melting, and then fell to 85.
#[test]
fn acetate_melts_with_table_salt_in_it() {
    let read = run("add v1 NaCH3COO·3H2O 100g\nadd v1 NaCl 4g\nheat v1 10kJ\nheat v1 10kJ\nheat v1 10kJ\nheat v1 10kJ");
    // Below the 57.9 °C of the pure crystal, and at rest there while it melts.
    near(read[2], 57.1, 0.7, "first liquid");
    near(read[4], read[2], 0.1, "still melting");
    near(read[5], 85.5, 1.0, "melted");
}

#[test]
fn the_state_does_not_depend_on_the_way_there() {
    let at_once = run("add v1 NaCH3COO·3H2O 100g\nadd v1 NaCl 4g\nheat v1 40kJ");
    let in_parts = format!(
        "add v1 NaCH3COO·3H2O 100g\nadd v1 NaCl 4g{}",
        "\nheat v1 4kJ".repeat(10)
    );
    let salt_last = run("add v1 NaCH3COO·3H2O 100g\nheat v1 40kJ\nadd v1 NaCl 4g");
    let last = |read: &[f64]| read[read.len() - 1];
    near(last(&run(&in_parts)), last(&at_once), 0.1, "in ten parts");
    // The salt came in at 25 °C and not at the melt's temperature.
    near(last(&salt_last), last(&at_once), 0.3, "salt last");
}

#[test]
fn heat_that_went_in_comes_out_again() {
    for salts in [
        "add v1 NaCH3COO·3H2O 100g\nadd v1 NaCl 4g",
        "add v1 Na2S2O3·5H2O 100g\nadd v1 NaCl 5g",
        "add v1 Mg(NO3)2·6H2O 60g\nadd v1 bischofite 40g",
        "add v1 Mg(NO3)2·6H2O 50g\nadd v1 Zn(NO3)2·6H2O 50g",
    ] {
        let read = run(&format!("{salts}\nheat v1 15kJ\ncool v1 15kJ"));
        near(read[3], read[1], 0.2, salts);
        assert!(read[2] > 35.0 && read[2] < 90.0, "{salts}: {read:?}");
    }
}

/// Two crystals that melt together, by grams of each, and where, °C.
struct Together {
    grams: [(&'static str, f64); 2],
    melts: f64,
    holds: bool,
}

/// As near as the model has to come for a mixture to count as right, K.
const NEAR_K: f64 = 3.0;

const fn together(grams: [(&'static str, f64); 2], melts: f64, holds: bool) -> Together {
    Together {
        grams,
        melts,
        holds,
    }
}

/// Measured mixtures, each by the temperature at which the first of it is
/// liquid. The first three were looked at while the model was made, and its
/// range for the heat of melting (`BY_THE_HEAT_K`) was set with them in view:
/// they check that nothing slips, no more. With the range first taken, 15 K,
/// they came out at 43, 25 and 33 °C. The other five were compared once the
/// model stood, and nothing was changed after. Half of the eight are missed,
/// by up to 24 K: melts of two nitrates above all.
///
/// The hydrates: Applied Sciences 7 (2017) 1317, table 2, whose waters for the
/// calcium and magnesium nitrates are misprinted, and whose shares of them add
/// to 80 %, so that something may be missing; the nitrates of magnesium
/// and aluminium also NASA TM-77778 (61 °C from the literature, 66 °C there).
/// The two with zinc nitrate are those of a paper of 2024 (PMC10964232) as a
/// search result quotes them; the paper itself could not be read. Where a
/// eutectic lies does not depend on how much there is of each.
const MEASURED: [Together; 8] = [
    together([("Mg(NO3)2·6H2O", 58.7), ("bischofite", 41.3)], 59.0, true),
    together([("CaCl2·6H2O", 66.6), ("bischofite", 33.3)], 25.0, true),
    together(
        [("Mg(NO3)2·6H2O", 53.0), ("Al(NO3)3·9H2O", 47.0)],
        63.5,
        false,
    ),
    together(
        [("Na2SO4·10H2O", 25.0), ("Na2HPO4·12H2O", 75.0)],
        31.2,
        true,
    ),
    together(
        [("Na2CO3·10H2O", 40.0), ("Na2HPO4·12H2O", 60.0)],
        27.3,
        true,
    ),
    together([("Zn(NO3)2·6H2O", 90.0), ("NaNO3", 10.0)], 32.7, false),
    together(
        [("Ca(NO3)2·4H2O", 47.0), ("Mg(NO3)2·6H2O", 33.0)],
        30.0,
        false,
    ),
    together([("Zn(NO3)2·6H2O", 85.0), ("KNO3", 15.0)], 22.1, false),
];

#[test]
fn mixtures_begin_to_melt_where_they_were_measured_to_or_are_known_gaps() {
    PhreeqcEquilibrator::new().expect("engine");
    let mut wrong = Vec::new();
    for Together {
        grams,
        melts,
        holds,
    } in &MEASURED
    {
        let mixture = grams.map(|(key, grams)| {
            let molar = species::lookup_key(key).expect("on the shelf").molar_mass;
            (key, grams / molar)
        });
        let found = liquid_at(&mixture, 0.02);
        let near = (found - melts).abs() <= NEAR_K;
        println!("{grams:?}: {found:.1}, measured {melts}");
        if near != *holds {
            let what = if near {
                "a known gap that holds now"
            } else {
                "missed"
            };
            wrong.push(format!("{grams:?}: {found:.1}, not {melts}: {what}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// A second salt lowers the melting point of any hydrate, and the melt holds
/// more heat the warmer it is, or one content of heat would have two
/// temperatures.
#[test]
fn second_salts_lower_the_melting_point() {
    PhreeqcEquilibrator::new().expect("engine");
    let mut tried = 0;
    let mut wrong = Vec::new();
    for row in solubility::rows() {
        let key = row.crystal.as_str();
        if !own_water::melts(key) {
            continue;
        }
        let melts = row.crystal_melts_at();
        for other in MELTING_WITH {
            let kelvins: Vec<f64> = (-12..=8).map(|by| melts + 2.0 * f64::from(by)).collect();
            let Some(held) = heat_held(&[(key, 1.0), (other, 0.2)], &kelvins) else {
                continue;
            };
            tried += 1;
            // The melting point is the thirteenth. A solid that melts higher
            // may still lie there.
            if held[12].1 < 0.5 {
                wrong.push(format!("{key} with {other}: {held:?}"));
            }
            let warming = held.windows(2).map(|pair| pair[1].0 - pair[0].0);
            if warming.fold(f64::INFINITY, f64::min) < -1.0 {
                wrong.push(format!("{key} with {other} has two temperatures"));
            }
        }
    }
    assert!(tried > 70, "{tried}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Two ways to the same number: how the curve falls below the melting point
/// against the heat of melting, and the vapour of strong solutions near their
/// boiling points.
#[test]
fn heat_and_vapour_say_that_strong_solutions_resist() {
    PhreeqcEquilibrator::new().expect("engine");
    for key in ["CaCl2·6H2O", "Mg(NO3)2·6H2O", "bischofite", "NaCH3COO·3H2O"] {
        let (by_heat, by_vapour) = stiffness_by_both(key).expect("both");
        println!("{key}: {by_heat:.2} by heat, {by_vapour:.2} by vapour");
        assert!(
            by_heat < -1.0 && by_vapour < -1.0,
            "{key}: {by_heat} {by_vapour}"
        );
        assert!(
            (0.3..3.5).contains(&(by_heat / by_vapour)),
            "{key}: {by_heat} {by_vapour}"
        );
    }
}
