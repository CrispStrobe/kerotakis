//! What steam takes with it when a solution boils in the open.
//!
//! The expected numbers were worked out by hand from Rayleigh's law before
//! the code was compared with them:
//!
//! - Ammonia at 100 °C: 57 mol/(L·atm) at 25 °C carried up by 4200 K is 3.4.
//!   A mole of the water fills 0.0188 L, so ammonia is 1 / (3.4 × 0.0188) =
//!   16 times as volatile as water, and boiling away a fifth of the water
//!   leaves 0.8^16 = 3 % of it.
//! - Hydrogen carbonate: two of them give carbon dioxide and a carbonate. With
//!   `u` the share of the sodium's charge standing as carbonate, `A` the
//!   alkalinity and Q = [CO2][CO3]/[HCO3]², `u du / (1 − 2u)² = α Q dN/N`.
//!   With α = 7900, the solver's Q of 5.5e-4 and an eighth of the water gone
//!   the integral is 0.54, and u = 0.39.
//! - Acids: the measured vapours (`data/solutions/acid-vapour-v1.toml`) put
//!   through the same law outside the engine, in small steps of water.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &[&str]) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut stack = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut last = Vec::new();
    for op in script {
        let op = kerotakis_core::script::parse_op(op)
            .expect("parse")
            .expect("a known verb");
        last = bench
            .step_with(op, &mut stack, &PermissiveScreen)
            .expect("step");
    }
    (bench, last)
}

fn moles(bench: &Bench, key: &str) -> f64 {
    let vessel = bench.vessel(VesselId(0)).unwrap();
    vessel.moles_of(&SpeciesId::new(key)).0
}

fn evolved(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|event| match event {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

#[test]
fn boiling_drives_the_ammonia_out_of_its_water() {
    let (bench, events) = run(&["add v1 water 100mL", "add v1 NH3 1g", "heat v1 80kJ"]);
    let left = moles(&bench, "NH3") + moles(&bench, "NH4+");
    let gone = evolved(&events, "NH3");
    assert!((left + gone - 0.05872).abs() < 1e-4, "{left} + {gone}");
    let water = moles(&bench, "water") / 5.5343;
    let expected = water.powf(16.0);
    let share = left / 0.05872;
    assert!(
        share < 0.06 && share > 0.5 * expected,
        "{share} left, {expected} by hand, {water} of the water"
    );
}

#[test]
fn boiling_makes_washing_soda_of_baking_soda() {
    let (bench, events) = run(&["add v1 water 100mL", "add v1 NaHCO3 8g", "heat v1 60kJ"]);
    let sodium = moles(&bench, "Na+");
    let carbonate = moles(&bench, "CO3-2") / sodium;
    assert!((0.34..0.44).contains(&carbonate), "{carbonate}");
    // One carbon dioxide for each carbonate.
    let gas = evolved(&events, "CO2");
    assert!((gas / sodium - carbonate).abs() < 0.02, "{gas}");
    let kelvin = bench.vessel(VesselId(0)).unwrap().temperature.0;
    assert!((373.0..375.0).contains(&kelvin), "{kelvin}");
}

#[test]
fn the_same_heat_in_two_goes_drives_out_the_same_gas() {
    let start = ["add v1 water 100mL", "add v1 NaHCO3 8g"];
    let (once, _) = run(&[&start[..], &["heat v1 60kJ"]].concat());
    let (twice, _) = run(&[&start[..], &["heat v1 45kJ", "heat v1 15kJ"]].concat());
    let (once, twice) = (moles(&once, "CO3-2"), moles(&twice, "CO3-2"));
    assert!((once / twice - 1.0).abs() < 0.08, "{once} {twice}");
}

#[test]
fn washing_soda_and_a_hydrosulfide_keep_what_they_hold() {
    let (bench, events) = run(&["add v1 water 100mL", "add v1 Na2CO3 5g", "heat v1 80kJ"]);
    let gas = evolved(&events, "CO2");
    assert!(gas < 0.03 * moles(&bench, "Na+"), "{gas}");
    let (bench, events) = run(&["add v1 water 100mL", "add v1 Na2S 3g", "heat v1 80kJ"]);
    let gas = evolved(&events, "hydrogen_sulfide");
    assert!(gas < 0.02 * moles(&bench, "Na+"), "{gas}");
}

#[test]
fn an_acid_sulfite_boils_down_to_hydrogen_sulfite() {
    // 0.0397 mol of sulfite with 0.0602 mol of acid: half is sulfur dioxide,
    // which goes, and the hydrogen sulfite stays.
    let (bench, events) = run(&[
        "add v1 water 100mL",
        "add v1 Na2SO3 5g",
        "add v1 HCl 10mL 20%",
        "heat v1 80kJ",
    ]);
    let gas = evolved(&events, "SO2");
    assert!((0.018..0.024).contains(&gas), "{gas}");
    assert!(moles(&bench, "SO2") < 1e-4);
    assert!(moles(&bench, "HSO3-") > 0.015);
}

#[test]
fn a_hotplate_drives_gases_out_as_a_burner_does() {
    let (bench, events) = run(&["add v1 water 100mL", "add v1 NH3 1g", "evaporate v1 0.2"]);
    let left = moles(&bench, "NH3") + moles(&bench, "NH4+");
    assert!(left < 0.06 * 0.05872, "{left}");
    assert!((left + evolved(&events, "NH3") - 0.05872).abs() < 1e-4);
}

#[test]
fn a_soda_solution_boils_near_a_hundred_degrees_to_the_last() {
    // A trace of carbon dioxide beside the last of the water once gave the
    // relation a negative absolute temperature, all the water left for
    // nothing and 5 g of soda ended at 14 000 °C.
    for grams in [3, 4, 5, 8] {
        let soda = format!("add v1 Na2CO3 {grams}g");
        let (bench, _) = run(&["add v1 water 100mL", &soda, "heat v1 80kJ"]);
        let celsius = bench.vessel(VesselId(0)).unwrap().temperature.0 - 273.15;
        assert!((100.0..102.0).contains(&celsius), "{grams} g: {celsius} °C");
        assert!(moles(&bench, "water") > 4.0);
    }
}

fn celsius(bench: &Bench) -> f64 {
    bench.vessel(VesselId(0)).unwrap().temperature.0 - 273.15
}

#[test]
fn strong_acids_boil_down_towards_the_mixture_that_boils_unchanged() {
    // A tenth of hydrochloric acid keeps its acid until the water is two
    // fifths of what it was: 0.2225 mol of 0.274 by hand at 2.107 mol of water.
    let (bench, events) = run(&["add v1 water 90mL", "add v1 HCl 10g", "heat v1 150kJ"]);
    let (acid, water) = (moles(&bench, "Cl-"), moles(&bench, "water"));
    let gone = evolved(&events, "HCl");
    assert!((acid + gone - 0.2743).abs() < 1e-3, "{acid} + {gone}");
    assert!((acid - 0.2225).abs() < 0.006, "{acid} at {water}");
    let boils = celsius(&bench);
    assert!((106.0..108.6).contains(&boils), "{boils}");

    // Two fifths of nitric acid: 0.4062 mol by hand at 1.017 mol of water,
    // on its way to 68 % and 121 °C.
    let (bench, _) = run(&[
        "add v1 water 60mL",
        "add v1 HNO3 40g",
        "heat v1 60kJ",
        "heat v1 60kJ",
    ]);
    let (acid, water) = (moles(&bench, "NO3-"), moles(&bench, "water"));
    assert!((acid - 0.4062).abs() < 0.015, "{acid} at {water}");
    let boils = celsius(&bench);
    assert!((118.0..121.5).contains(&boils), "{boils}");
}

#[test]
fn concentrated_acid_fumes_before_its_water_goes() {
    let (bench, events) = run(&["add v1 water 64mL", "add v1 HCl 36g", "heat v1 60kJ"]);
    let gone = evolved(&events, "HCl");
    assert!(gone > 0.4, "{gone}");
    let water = moles(&bench, "water");
    let share = moles(&bench, "Cl-") * 36.46 / (moles(&bench, "Cl-") * 36.46 + water * 18.015);
    assert!((0.19..0.26).contains(&share), "{share}");
}

#[test]
fn vinegar_loses_its_acid_a_little_slower_than_its_water() {
    let (bench, events) = run(&["add v1 water 100mL", "add v1 CH3COOH 5g", "heat v1 180kJ"]);
    let gone = evolved(&events, "CH3COOH");
    let water = 1.0 - moles(&bench, "water") / 5.5343;
    assert!((gone - 0.039).abs() < 0.003, "{gone}");
    assert!(gone / 0.0833 < water, "{gone} with {water} of the water");
}

#[test]
fn ammonia_water_boils_below_a_hundred_degrees_until_the_ammonia_is_out() {
    let (bench, events) = run(&["add v1 water 90mL", "add v1 NH3 10g", "heat v1 30kJ"]);
    assert!(evolved(&events, "NH3") > 0.05);
    let first = celsius(&bench);
    assert!((68.0..90.0).contains(&first), "{first}");
}

#[test]
fn brine_boils_at_the_temperature_of_the_saturated_solution() {
    // Saturated brine boils at 108.7 °C; it holds 39.8 g of salt in 100 g of
    // water there, and the rest falls out as the water goes.
    let (bench, events) = run(&["add v1 water 100mL", "add v1 NaCl 30g", "heat v1 150kJ"]);
    let boils = celsius(&bench);
    assert!((boils - 108.7).abs() < 0.4, "{boils}");
    let water = moles(&bench, "water") * 18.015;
    let salt = moles(&bench, "Na+") * 58.44;
    assert!((salt / water - 0.398).abs() < 0.01, "{salt} in {water}");
    assert!((moles(&bench, "NaCl") + moles(&bench, "Na+") - 0.5133).abs() < 1e-3);
    assert!(evolved(&events, "HCl") < 1e-9);
    // One change of temperature is told, from the start to the boil.
    let told: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::TemperatureChanged { from, to, .. } => Some((from.0, to.0)),
            _ => None,
        })
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!((told[0].1 - 273.15 - boils).abs() < 0.01, "{told:?}");
}

#[test]
fn hard_water_leaves_its_lime_in_the_kettle() {
    let (bench, events) = run(&[
        "add v1 water 1000mL",
        "add v1 CaCl2 0.004mol",
        "add v1 NaHCO3 0.008mol",
        "heat v1 500kJ",
    ]);
    let lime: f64 = ["CaCO3", "aragonite"]
        .iter()
        .map(|key| moles(&bench, key))
        .sum();
    assert!((0.0033..0.004).contains(&lime), "{lime}");
    assert!(evolved(&events, "CO2") > 0.9 * lime);
}

/// A trace of one acid leaving beside a tellable amount of another was taken
/// out of the solution and booked nowhere.
#[test]
fn a_trace_that_leaves_with_the_steam_is_booked_like_the_rest() {
    for (strong, element) in [("AgNO3", "N"), ("KBr", "Br"), ("NaCl", "Cl")] {
        let salt = format!("add v1 {strong} 0.01mol");
        let script = [
            "add v1 water 100mL",
            &salt,
            "add v1 CH3COOH 0.05mol",
            "evaporate v1 0.3",
        ];
        let (bench, events) = run(&script);
        let atoms = |key: &str, moles: f64| {
            let data = species::lookup_key(key).expect("a species");
            let formula = stoich::parse_formula(data.formula).expect("a formula");
            formula.counts.get(element).copied().unwrap_or(0.0) * moles
        };
        let held: f64 = bench
            .vessel(VesselId(0))
            .unwrap()
            .contents
            .iter()
            .map(|p| atoms(&p.species.0, p.moles.0))
            .sum();
        let left: f64 = events
            .iter()
            .filter_map(|event| match event {
                Event::GasEvolved { species, moles, .. } => Some(atoms(&species.0, moles.0)),
                _ => None,
            })
            .sum();
        assert!(evolved(&events, "CH3COOH") > 1e-3, "{strong}: no vinegar");
        assert!(
            (held + left - 0.01).abs() < 1e-12,
            "{strong}: {held} mol of {element} held, {left} gone"
        );
    }
}

/// Bubbles of another gas are filled with the vapour below the boil too. Over
/// 22 % acid stand 1.02 mmHg of hydrogen chloride at 30 °C (International
/// Critical Tables, Zeisberg); the table here was read near 100 °C, so a third
/// is allowed either way. It grows by 57 kJ/mol, as the boiling pair has it.
#[test]
fn a_fizz_in_strong_hydrochloric_acid_fumes() {
    let acid = |dose: &str| {
        let (bench, _) = run(&["add v1 water 1000g", dose]);
        let before = bench.vessel(VesselId(0)).unwrap().temperature.0;
        let (_, events) = run(&["add v1 water 1000g", dose, "add v1 dry_ice 4.4g"]);
        (before, evolved(&events, "CO2"), evolved(&events, "HCl"))
    };
    let (kelvin, gas, fumes) = acid("add v1 HCl 7.74mol");
    let atm = 1.02 / 760.0 * (57_000.0 / 8.314 * (1.0 / 303.15 - 1.0 / kelvin)).exp();
    let expected = gas * atm / (1.0 - atm);
    assert!(gas > 0.08, "{gas}");
    assert!(
        (0.67..1.5).contains(&(fumes / expected)),
        "{fumes} for {expected} at {kelvin}"
    );
    let (_, gas, fumes) = acid("add v1 HCl 0.1mol");
    assert!(gas > 0.08 && fumes == 0.0, "{gas} {fumes}");
}

/// Ammonia over its water by Henry's law: 57 mol/(L atm) at 25 °C, 4200 K.
/// Nitrogen boils through without a reaction.
#[test]
fn bubbles_take_ammonia_out_of_its_water() {
    let base = ["add v1 water 1000g", "add v1 NH3 1mol"];
    let (bench, _) = run(&base);
    let kelvin = bench.vessel(VesselId(0)).unwrap().temperature.0;
    let (after, events) = run(&[base[0], base[1], "add v1 liquid_nitrogen 2.8g"]);
    let gas = evolved(&events, "N2");
    assert!((gas - 0.1).abs() < 0.001, "{gas}: {events:?}");
    let litres = bench.vessel(VesselId(0)).unwrap().liquid_volume().0;
    let henry = 57.0 * (4200.0 * (1.0 / kelvin - 1.0 / 298.15)).exp();
    let atm = moles(&bench, "NH3") / litres / henry;
    let expected = gas * atm / (1.0 - atm - 0.031);
    let gone = evolved(&events, "NH3");
    assert!((gone / expected - 1.0).abs() < 0.1, "{gone} for {expected}");
    let left = moles(&after, "NH3") + moles(&after, "NH4+");
    let before = moles(&bench, "NH3") + moles(&bench, "NH4+");
    assert!(
        (before - left - gone).abs() < 1e-8,
        "{before} {left} {gone}"
    );
}

/// Potassium bicarbonate boiled down: most of the charge is carbonate's soon,
/// and potash with 15 to 18 equivalents in the kilogram of water boils 15 to
/// 20 K above it (Smithsonian Tables 1920, table 226). The ion model put it at
/// 34 K, or at Raoult's 11 K once that was past believing, and no answer held.
#[test]
fn strong_bicarbonate_boils_like_the_potash_in_it() {
    let mut script = vec!["new beaker", "add v1 KHCO3 0.05mol", "add v1 water 3mL"];
    let mut warmest = 0.0_f64;
    for dose in 1..=5 {
        script.push("heat v1 2kJ");
        let (bench, last) = run(&script);
        let failed = |event: &&Event| matches!(event, Event::SolverFailed { .. });
        assert_eq!(last.iter().find(failed), None, "dose {dose}");
        let vessel = &bench.vessels[0];
        let at = vessel.temperature.to_celsius();
        // The dry salt and a little water at the end go back a few kelvin.
        assert!(at > warmest - 10.0, "dose {dose}: {warmest} to {at}");
        warmest = warmest.max(at);
        if dose == 2 {
            let kg = moles(&bench, "water") * 0.018015;
            let charge = moles(&bench, "K+") / kg;
            assert!((13.0..19.0).contains(&charge), "{charge}");
            assert!((113.0..122.0).contains(&at), "{at}");
        }
    }
}
