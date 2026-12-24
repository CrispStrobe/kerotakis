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
