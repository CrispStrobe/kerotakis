//! A bulk salt with a sourced solubility stops dissolving at saturation.
#![cfg(feature = "engine")]

use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn run(script: &str) -> Bench {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    for line in script.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let op = kerotakis_core::script::parse_op(line).unwrap().unwrap();
        bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    bench
}

fn contents(bench: &Bench) -> &[vessel::Portion] {
    &bench.vessel(VesselId(0)).unwrap().contents
}

fn solid(bench: &Bench, key: &str) -> f64 {
    contents(bench)
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

fn element(bench: &Bench, symbol: &str) -> f64 {
    contents(bench)
        .iter()
        .filter_map(|p| {
            let data = species::lookup_key(&p.species.0)?;
            let formula = stoich::parse_formula(data.formula).ok()?;
            Some(formula.counts.get(symbol).copied().unwrap_or(0.0) * p.moles.0)
        })
        .sum()
}

#[test]
fn saturation_keeps_the_excess_and_every_atom() {
    let salt = "BaCl2·2H2O";
    let bench = run("add v1 water 50mL\nadd v1 BaCl2·2H2O 40g\nwait 1h");
    let added = 40.0 / species::lookup_key(salt).unwrap().molar_mass;
    let left = solid(&bench, salt);
    // 35.7 g BaCl2 per 100 g of water at 20 C and 38.2 g at 30 C, the
    // hydrate's own water included; the beaker stands at the room's 25 C.
    let dissolved = added - left;
    let water_g = contents(&bench)
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * 18.015)
        .sum::<f64>();
    let grams = dissolved * 208.23;
    assert!(
        (grams / water_g - 0.369).abs() < 0.003,
        "{grams} g in {water_g} g"
    );
    assert!((element(&bench, "Ba") - added).abs() < 1e-6 * added);
    assert!((element(&bench, "Cl") - 2.0 * added).abs() < 1e-5 * added);
}

#[test]
fn more_water_takes_up_the_rest() {
    let bench =
        run("add v1 water 50mL\nadd v1 BaCl2·2H2O 40g\nwait 1min\nadd v1 water 100mL\nwait 1min");
    assert!(solid(&bench, "BaCl2·2H2O") < 1e-9);
}

/// Grams of dry salt that `water` holds beside crystals of `salt`.
fn held_per_100_g(bench: &Bench, salt: &str, added: f64, dry_g_per_mol: f64) -> f64 {
    let left = solid(bench, salt);
    assert!(left > 0.05 * added, "{salt}: nothing left over");
    let water_g = contents(bench)
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * 18.015)
        .sum::<f64>();
    100.0 * (added - left) * dry_g_per_mol / water_g
}

/// A salt that cools its water dissolves better in the heat. The bulk row has
/// one figure, at 20 C; its heat of dissolving carries it to others. Measured,
/// barium chloride goes from 35.7 g at 20 C to 52.4 g at 80 C and 58.8 g at
/// 100 C (Seidell 1919). The engine is given only the first.
#[test]
fn hot_water_takes_more_of_a_salt_that_cools_it() {
    let bench = run("add v1 water 50mL\nheat v1 11kJ\nadd v1 BaCl2·2H2O 20g\nwait 1min");
    assert!(solid(&bench, "BaCl2·2H2O") < 1e-9);

    let bench = run("add v1 water 50mL\nadd v1 BaCl2·2H2O 60g\nheat v1 16kJ");
    let added = 60.0 / species::lookup_key("BaCl2·2H2O").unwrap().molar_mass;
    let held = held_per_100_g(&bench, "BaCl2·2H2O", added, 208.23);
    let celsius = bench.vessels[0].temperature.0 - 273.15;
    assert!((80.0..100.0).contains(&celsius), "{celsius} C");
    let measured = 52.4 + (celsius - 80.0) * (58.8 - 52.4) / 20.0;
    assert!(
        (held / measured - 1.0).abs() < 0.05,
        "{held} g at {celsius} C, measured {measured}"
    );
}

/// A salt that warms its water is saturated beside its hydrate, and the heat
/// of the dry salt does not tell how that one's solubility goes. Aluminium
/// chloride holds nearly the same at every temperature.
#[test]
fn a_salt_that_warms_its_water_keeps_its_figure() {
    let bench = run("add v1 water 50mL\nadd v1 AlCl3·6H2O 100g\nwait 1h");
    let added = 100.0 / species::lookup_key("AlCl3·6H2O").unwrap().molar_mass;
    let held = held_per_100_g(&bench, "AlCl3·6H2O", added, 133.34);
    assert!((held / 45.8 - 1.0).abs() < 0.02, "{held} g");
}

/// Potassium chloride in hydrochloric acid of growing strength, at 25 °C: mol
/// of KCl per kg of water, interpolated from Table B-4 of Bureau of Mines
/// RI 8991 (public domain) by `tools/kcl-hcl-benchmark.py`. The model carries
/// only the salt's solubility in plain water and the activities of the mixed
/// solution; none of these numbers was used to build it.
#[test]
fn a_common_ion_drives_potassium_chloride_out_as_measured() {
    for (acid, measured) in [(1.0, 3.856), (3.0, 2.246), (5.5, 1.007)] {
        let bench = run(&format!(
            "add v1 water 100g\nadd v1 HCl {}mol\nadd v1 KCl 0.6mol\nwait 4h",
            acid / 10.0
        ));
        let dissolved = 10.0 * (0.6 - solid(&bench, "KCl"));
        assert!(
            (dissolved / measured - 1.0).abs() < 0.03,
            "{acid} mol/kg HCl: {dissolved}, measured {measured}"
        );
    }
}

/// Dissolving potassium chloride cools the water, and cold water holds less of
/// it. The step says what dissolved in the end, not that some came back out.
#[test]
fn a_salt_that_chills_its_water_is_not_said_to_precipitate() {
    let mut bench = Bench::new();
    let mut stack = SolverStack::new(kerotakis_stack::standard_solvers(vec![Box::new(
        PhreeqcEquilibrator::new().expect("engine"),
    )]));
    let mut last = Vec::new();
    for line in ["add v1 water 100g", "add v1 KCl 0.6mol"] {
        let op = kerotakis_core::script::parse_op(line).unwrap().unwrap();
        last = bench.step_with(op, &mut stack, &PermissiveScreen).unwrap();
    }
    assert!(!last.iter().any(|e| matches!(e, Event::Precipitated { .. })));
    let dissolved: f64 = last
        .iter()
        .filter_map(|e| match e {
            Event::Dissolved { moles, .. } => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!((dissolved - (0.6 - solid(&bench, "KCl"))).abs() < 1e-6);
}
