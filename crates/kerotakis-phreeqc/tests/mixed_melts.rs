//! Hydrates that melt with other salts in them, on the production stack.

use kerotakis_core::mixed_melt::{heat_held, ln_activities, stiffness_by_both};
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

const MELTING_WITH: [&str; 12] = [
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
    "LiCl·H2O",
    "LiCl",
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
/// model stood, and nothing was changed for them. Four of the eight were near
/// then. What two metals do to each other was added later, by the solubilities
/// below, not by these: zinc with sodium nitrate came near by it, and calcium
/// with magnesium nitrate went from 11 K too warm to 4. Zinc with potassium
/// nitrate is 13 K too warm all the same, magnesium with aluminium nitrate 25
/// too cold, where no vapour of the aluminium salt was measured.
///
/// The hydrates: Applied Sciences 7 (2017) 1317, table 2, whose waters for the
/// calcium and magnesium nitrates are misprinted, and whose shares of them add
/// to 80 %, so that something may be missing; the nitrates of magnesium
/// and aluminium also NASA TM-77778 (61 °C from the literature, 66 °C there).
/// The two historical zinc recipes use illustrative proportions. The
/// published proportions in Ahmed et al., Table 2, are tested separately.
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
    together([("Zn(NO3)2·6H2O", 90.0), ("NaNO3", 10.0)], 32.7, true),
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
    for (
        i,
        Together {
            grams,
            melts,
            holds,
        },
    ) in MEASURED.iter().enumerate()
    {
        let mixture = grams.map(|(key, grams)| {
            let molar = species::lookup_key(key).expect("on the shelf").molar_mass;
            (key, grams / molar)
        });
        let found = liquid_at(&mixture, 0.02);
        let near = (found - melts).abs() <= NEAR_K;
        println!(
            "MELT {}",
            serde_json::json!({
                "mixture": grams, "measured": melts, "found": found,
                "development": i < 3, "near": near,
            })
        );
        // The known misses must not drift farther away while still
        // satisfying the same pass/fail classification.
        if (found - melts).abs() > [3.0, 3.0, 24.90, 3.0, 3.0, 3.0, 3.85, 13.25][i] + 1e-6 {
            wrong.push(format!("{grams:?}: larger error at {found} °C"));
        }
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

/// Source compositions are assessed separately so the original eight
/// comparisons above keep exactly the same recipes and decision rule.
#[test]
fn zinc_nitrate_at_the_published_eutectic_compositions() {
    #[derive(serde::Deserialize)]
    struct Study {
        hydrate: String,
        rows: Vec<Measurement>,
    }
    #[derive(serde::Deserialize)]
    struct Measurement {
        salt: String,
        salt_g: f64,
        hydrate_g: f64,
        onset_celsius: f64,
    }
    PhreeqcEquilibrator::new().expect("engine");
    let study: Study = serde_json::from_str(include_str!(
        "../../../tests/measurements/zinc-nitrate-eutectics.json"
    ))
    .unwrap();
    assert_eq!(study.rows.len(), 3);
    for row in study.rows {
        assert_eq!(row.salt_g + row.hydrate_g, 100.0);
        let grams = [
            (study.hydrate.as_str(), row.hydrate_g),
            (row.salt.as_str(), row.salt_g),
        ];
        let mixture = grams.map(|(key, mass)| {
            (
                key,
                mass / species::lookup_key(key).expect("on the shelf").molar_mass,
            )
        });
        let found = liquid_at(&mixture, 0.02);
        let error = found - row.onset_celsius;
        println!(
            "ZINC {}",
            serde_json::json!({
                "mixture": grams, "measured": row.onset_celsius, "found": found,
                "near": error.abs() <= NEAR_K,
            })
        );
        // The first comparison is within 3 K. The other two are known
        // gaps. Flag an improvement past the threshold for review too.
        let (expected, ceiling) = match row.salt.as_str() {
            "NaNO3" => (true, NEAR_K),
            "KNO3" => (false, 13.26),
            "NH4NO3" => (false, 16.37),
            other => panic!("unreviewed system: {other}"),
        };
        assert_eq!(error.abs() <= NEAR_K, expected, "{grams:?}: {error} K");
        assert!(error.abs() <= ceiling + 1e-6, "{grams:?}: {error} K");
    }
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

/// Two salts with one anion in water that is full of one of them.
struct Saturated {
    anion: (&'static str, f64),
    cations: [(&'static str, f64, f64); 2],
    celsius: f64,
    /// Which of the two lies in it, and with how much water.
    solid: usize,
    waters: f64,
    /// Per cent by weight of the two dry salts. The first has one alone.
    percent: &'static [(f64, f64)],
}

const CHLORIDE: (&str, f64) = ("Cl-", 35.45);
const NITRATE: (&str, f64) = ("NO3-", 62.00);
/// Ion, charge, g/mol.
const MG: (&str, f64, f64) = ("Mg+2", 2.0, 24.305);
const CA: (&str, f64, f64) = ("Ca+2", 2.0, 40.078);
const CU: (&str, f64, f64) = ("Cu+2", 2.0, 63.546);
const SR: (&str, f64, f64) = ("Sr+2", 2.0, 87.62);
const BA: (&str, f64, f64) = ("Ba+2", 2.0, 137.327);

const NA: (&str, f64, f64) = ("Na+", 1.0, 22.990);
const K: (&str, f64, f64) = ("K+", 1.0, 39.098);

/// International Critical Tables, volume IV (1928), pages 309, 310, 312 and
/// 361 to 364, read on the pages: two chlorides or two nitrates of the metals
/// named above, where the solid is one the table also has alone at that
/// temperature. Lead nitrate is there too, but the engine has no curve for it.
const SATURATED: &[Saturated] = &[
    Saturated {
        anion: CHLORIDE,
        cations: [MG, NA],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 26.27),
            (35.8, 0.21),
            (29.92, 1.12),
            (24.4, 4.11),
            (20.0, 6.01),
            (16.84, 8.79),
            (10.22, 15.01),
            (5.95, 19.5),
            (2.75, 23.24),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [MG, NA],
        celsius: 25.0,
        solid: 0,
        waters: 6.0,
        percent: &[(35.47, 0.0), (35.8, 0.21)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [MG, NA],
        celsius: 0.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 26.29),
            (33.9, 0.72),
            (27.95, 1.47),
            (19.34, 6.19),
            (15.16, 9.77),
            (7.48, 17.93),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [MG, NA],
        celsius: 0.0,
        solid: 0,
        waters: 6.0,
        percent: &[(34.55, 0.0), (33.9, 0.72)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [MG, NA],
        celsius: 105.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 28.29),
            (37.14, 0.84),
            (34.55, 1.16),
            (27.82, 3.74),
            (26.69, 4.17),
            (22.51, 6.67),
            (13.09, 14.44),
            (6.06, 21.83),
            (1.66, 26.35),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [MG, K],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 26.74), (26.66, 3.19), (12.11, 13.56)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, K],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 26.74), (44.66, 3.05), (16.55, 11.64)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, K],
        celsius: 25.0,
        solid: 0,
        waters: 6.0,
        percent: &[(45.06, 0.0), (44.66, 3.05)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, K],
        celsius: 30.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 27.2), (49.2, 4.4), (31.83, 3.9), (13.65, 14.7)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, NA],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 26.36),
            (43.52, 1.024),
            (36.52, 1.022),
            (34.43, 1.158),
            (25.45, 5.37),
            (21.37, 7.6),
            (14.11, 13.62),
            (2.87, 23.81),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, NA],
        celsius: 25.0,
        solid: 0,
        waters: 6.0,
        percent: &[(45.65, 0.0), (43.52, 1.024)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, NA],
        celsius: 50.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 26.8),
            (56.3, 0.9),
            (30.9, 3.6),
            (15.1, 13.2),
            (3.3, 24.4),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, NA],
        celsius: 94.5,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 28.4),
            (58.1, 0.8),
            (57.4, 1.1),
            (52.7, 1.2),
            (45.7, 1.3),
            (32.8, 4.3),
            (16.3, 14.0),
            (15.3, 15.0),
            (11.5, 18.1),
        ],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, MG],
        celsius: 25.0,
        solid: 0,
        waters: 6.0,
        percent: &[(45.06, 0.0), (38.7, 9.43)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, MG],
        celsius: 25.0,
        solid: 1,
        waters: 6.0,
        percent: &[(0.0, 35.54), (31.17, 14.54), (16.05, 23.33)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, MG],
        celsius: 16.7,
        solid: 0,
        waters: 6.0,
        percent: &[(41.7, 0.0), (23.89, 18.2)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [CA, MG],
        celsius: 16.7,
        solid: 1,
        waters: 6.0,
        percent: &[(0.0, 35.27), (23.89, 18.2)],
    },
    Saturated {
        anion: NITRATE,
        cations: [MG, NA],
        celsius: 25.0,
        solid: 0,
        waters: 6.0,
        percent: &[(43.25, 0.0), (40.84, 3.37), (40.0, 5.12), (38.25, 9.22)],
    },
    Saturated {
        anion: NITRATE,
        cations: [MG, NA],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 47.6),
            (38.25, 9.22),
            (34.24, 11.1),
            (25.25, 18.26),
            (9.82, 36.58),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 9.0,
        solid: 0,
        waters: 4.0,
        percent: &[(51.53, 0.0), (46.08, 12.56)],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 9.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 44.6), (46.08, 12.56)],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 25.0,
        solid: 0,
        waters: 4.0,
        percent: &[(58.64, 0.0), (52.73, 12.08)],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 25.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 47.9),
            (52.73, 12.08),
            (37.31, 19.48),
            (26.91, 24.98),
            (14.61, 36.12),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 50.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 52.8),
            (69.4, 11.1),
            (62.7, 11.5),
            (61.3, 12.2),
            (52.3, 14.9),
            (39.2, 21.0),
            (30.7, 27.4),
            (22.6, 34.5),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, NA],
        celsius: 94.5,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 62.6),
            (66.7, 18.0),
            (60.2, 17.8),
            (47.0, 24.7),
            (20.5, 43.9),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, K],
        celsius: 30.0,
        solid: 0,
        waters: 4.0,
        percent: &[(59.65, 0.0), (57.4, 13.8), (58.9, 17.2)],
    },
    Saturated {
        anion: NITRATE,
        cations: [CA, K],
        celsius: 30.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 31.4), (52.0, 30.4), (43.9, 23.25), (24.7, 22.5)],
    },
    Saturated {
        anion: NITRATE,
        cations: [CU, NA],
        celsius: 20.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 48.6),
            (53.3, 5.27),
            (46.32, 8.19),
            (29.25, 19.89),
            (3.38, 43.51),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [SR, K],
        celsius: 20.0,
        solid: 1,
        waters: 0.0,
        percent: &[
            (0.0, 24.27),
            (5.49, 22.9),
            (17.1, 21.01),
            (34.91, 19.49),
            (39.56, 19.69),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [SR, K],
        celsius: 20.0,
        solid: 0,
        waters: 4.0,
        percent: &[
            (41.43, 0.0),
            (40.7, 10.0),
            (41.12, 12.65),
            (40.37, 17.56),
            (39.56, 19.69),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [SR, K],
        celsius: 40.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 39.0), (23.7, 30.26), (38.52, 26.9)],
    },
    Saturated {
        anion: NITRATE,
        cations: [SR, K],
        celsius: 40.0,
        solid: 0,
        waters: 0.0,
        percent: &[(47.7, 0.0), (44.19, 11.19), (40.22, 22.5), (38.52, 26.9)],
    },
    Saturated {
        anion: NITRATE,
        cations: [BA, NA],
        celsius: 0.0,
        solid: 0,
        waters: 0.0,
        percent: &[
            (4.74, 0.0),
            (4.03, 0.61),
            (3.34, 1.68),
            (1.6, 8.02),
            (1.53, 20.24),
            (1.56, 27.74),
            (1.55, 30.81),
            (1.53, 33.79),
            (1.49, 35.83),
            (1.55, 41.37),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [BA, NA],
        celsius: 0.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 42.47), (0.51, 41.68), (1.55, 41.37)],
    },
    Saturated {
        anion: NITRATE,
        cations: [BA, NA],
        celsius: 30.0,
        solid: 0,
        waters: 0.0,
        percent: &[
            (10.33, 0.0),
            (8.58, 2.33),
            (5.28, 7.09),
            (3.89, 12.07),
            (3.54, 14.41),
            (3.2, 17.87),
            (3.07, 19.06),
            (2.81, 23.55),
            (2.27, 41.22),
            (2.11, 48.22),
        ],
    },
    Saturated {
        anion: NITRATE,
        cations: [BA, NA],
        celsius: 30.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 49.16), (1.0, 48.5), (2.11, 48.22)],
    },
    Saturated {
        anion: CHLORIDE,
        cations: [BA, NA],
        celsius: 30.0,
        solid: 1,
        waters: 0.0,
        percent: &[(0.0, 26.47), (2.28, 25.28), (3.8, 23.84)],
    },
];

impl Saturated {
    /// How far the logarithm of the solid's product lies from where it is for
    /// that salt alone, for each mixture: none if the model were right.
    fn misses(&self) -> (Vec<f64>, Vec<f64>) {
        let product = |&(first, second): &(f64, f64)| {
            let molar = |i: usize| self.cations[i].2 + self.cations[i].1 * self.anion.1;
            let moles = [first / molar(0), second / molar(1)];
            let charge = |i: usize| self.cations[i].1;
            let anion = moles[0] * charge(0) + moles[1] * charge(1);
            let water = (100.0 - first - second) / 18.015;
            let mut ions = vec![(self.anion.0, anion)];
            for (cation, moles) in self.cations.iter().zip(moles) {
                if moles > 0.0 {
                    ions.push((cation.0, moles));
                }
            }
            let (active, of_water) = ln_activities(&ions, water).expect("salts it knows");
            let its = self.cations[self.solid].0;
            let place = ions.iter().position(|(ion, _)| *ion == its).expect("there");
            let z = charge(self.solid);
            let base = active[place] + z * active[0] + self.waters * of_water;
            // Sensitivity study only. Add the long-range term at fixed
            // short-range coefficients. See docs/scientific-dashboard.md.
            let particles = water + anion + moles.iter().sum::<f64>();
            let ionic = (anion + moles[0] * charge(0).powi(2) + moles[1] * charge(1).powi(2))
                / (2.0 * particles);
            let root = ionic.sqrt();
            let rho = 14.9;
            let ax = 0.3915 / 0.018015_f64.sqrt();
            let common = 2.0 * ax * ionic * root / (1.0 + rho * root);
            let charged = ax * (root / (1.0 + rho * root) + 2.0 / rho * (rho * root).ln_1p());
            let correction = (1.0 + z + self.waters) * common - (z * z + z) * charged;
            (base, base + correction)
        };
        let alone = product(&self.percent[0]);
        self.percent[1..]
            .iter()
            .map(|both| {
                let (base, trial) = product(both);
                (base - alone.0, trial - alone.1)
            })
            .unzip()
    }
}

/// How much of a salt water holds beside another says whether the model has
/// the two right together. Nothing in it was fitted to these. With each salt's
/// stiffness alone the misses are 1.69 together in place of 1.16. Of those left
/// the largest are of barium nitrate, thin solutions whose ions feel each
/// other's charge, which this model of strong melts leaves out.
#[test]
fn salts_hold_each_other_in_solution_as_measured() {
    PhreeqcEquilibrator::new().expect("engine");
    let far = |misses: &[f64]| {
        let squares: f64 = misses.iter().map(|miss| miss * miss).sum();
        (squares / misses.len() as f64).sqrt()
    };
    #[derive(serde::Deserialize)]
    struct Ceiling {
        n: usize,
        rms: f64,
        worst: f64,
    }
    let mut ceilings: std::collections::BTreeMap<String, Ceiling> =
        serde_json::from_str(include_str!("../../../tests/coverage/melt-ceilings.json")).unwrap();
    let mut all = Vec::new();
    let mut regressions = Vec::new();
    for system in SATURATED {
        let (misses, trial) = system.misses();
        let [one, other] = system.cations.map(|cation| cation.0);
        let lies = system.cations[system.solid].0;
        let (anion, celsius) = (system.anion.0, system.celsius);
        let id = format!("{one} {other} {anion} {celsius} {lies}");
        println!(
            "SALT {}",
            serde_json::json!({
                "id": id, "errors": misses, "trial": trial,
            })
        );
        let limit = ceilings
            .remove(&id)
            .unwrap_or_else(|| panic!("missing baseline for {id}"));
        let worst = misses.iter().map(|x| x.abs()).fold(0.0, f64::max);
        let rms = far(&misses);
        if misses.len() != limit.n || !rms.is_finite() || rms > limit.rms || worst > limit.worst {
            regressions.push(format!(
                "{id}: n={}, rms={rms}, worst={worst}",
                misses.len()
            ));
        }
        all.extend(misses);
    }
    println!("all {}: {:.2}", all.len(), far(&all));
    assert!(
        ceilings.is_empty(),
        "missing systems: {:?}",
        ceilings.keys()
    );
    assert!(regressions.is_empty(), "{regressions:#?}");
    assert_eq!(all.len(), 127);
    assert!(far(&all) < 1.2, "{}", far(&all));
}
