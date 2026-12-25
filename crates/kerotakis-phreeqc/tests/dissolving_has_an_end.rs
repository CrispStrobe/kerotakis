//! A salt goes on dissolving until the water is full, and no further.
//! Without that end a salt that cools its water took the beaker with it:
//! 300 g of potassium bromide in 100 g of water stood at -94 °C.

#![cfg(feature = "engine")]

use kerotakis_core::crystallisation;
use kerotakis_core::script::parse_op;
use kerotakis_core::*;
use kerotakis_phreeqc::PhreeqcEquilibrator;

fn after(lines: &[&str]) -> Vessel {
    let mut solvers = kerotakis_stack::standard_stack(vec![Box::new(PhaseEquilibrator::wrapping(
        Box::new(PhreeqcEquilibrator::new().expect("engine")),
    ))]);
    let mut bench = Bench::new();
    for line in lines {
        let op = parse_op(line).unwrap().expect(line);
        bench
            .step_with(op, &mut solvers, &PermissiveScreen)
            .unwrap_or_else(|e| panic!("{line}: {e:?}"));
    }
    bench.vessels[0].clone()
}

fn solid(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

/// Dissolved amount over what the measured curve holds at the temperature
/// the beaker came to rest at.
fn fullness(v: &Vessel, salt: &str) -> f64 {
    let curve = crystallisation::curve_for(salt).unwrap();
    let (coldest, _) = curve.domain_k();
    let water_g = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum::<f64>()
        * constants::WATER_MOLAR_MASS_G_PER_MOL;
    // Below the curve the salt runs on to its lowest freezing point: silver
    // nitrate comes to rest at -1.7 C, where water holds less than at 0 C.
    let room = match solubility::row_for(salt) {
        Some(row) => row.grams_per_kg_at(v.temperature.0) * water_g / 1000.0 / row.dry_g_per_mol(),
        None => curve
            .capacity_mol(water_g, v.temperature.0.max(coldest))
            .unwrap(),
    };
    crystallisation::dissolved_moles(v, curve) / room
}

#[test]
fn every_curve_salt_stops_at_its_curve() {
    for salt in [
        "KNO3", "NaNO3", "KBr", "KI", "KMnO4", "Pb(NO3)2", "AgNO3", "NH4Cl",
    ] {
        let v = after(&["add v1 water 100g", &format!("add v1 {salt} 300g")]);
        let t = v.temperature.0 - 273.15;
        assert!((-12.0..25.0).contains(&t), "{salt}: {t} °C");
        assert!(solid(&v, salt) > 0.1, "{salt}: nothing left over");
        let full = fullness(&v, salt);
        assert!(
            (full - 1.0).abs() < 0.03,
            "{salt} at {t} °C: {full} of the curve"
        );
    }
}

/// 20 g of saltpetre in 100 g of water nearly all dissolves, and the beaker
/// feels cold. The chill used to be counted twice, which left 5.6 g lying.
#[test]
fn saltpetre_dissolves_as_far_as_the_cold_lets_it() {
    let v = after(&["add v1 water 100g", "add v1 KNO3 20g"]);
    let t = v.temperature.0 - 273.15;
    assert!((6.0..11.0).contains(&t), "{t}");
    assert!(solid(&v, "KNO3") * 101.1 < 1.0, "{}", solid(&v, "KNO3"));
}

/// A little of a salt is not held back, alone or beside another.
#[test]
fn a_small_amount_dissolves_completely() {
    let v = after(&[
        "add v1 water 100g",
        "add v1 KI 2g",
        "add v1 KBr 5g",
        "add v1 KMnO4 0.05g",
    ]);
    for salt in ["KI", "KBr", "KMnO4"] {
        assert_eq!(solid(&v, salt), 0.0, "{salt}");
    }
}

/// Beside another salt the measured figure still ends it.
#[test]
fn a_mixture_does_not_lift_the_limit() {
    let v = after(&["add v1 water 100g", "add v1 KI 20g", "add v1 KBr 100g"]);
    assert!(solid(&v, "KBr") > 0.1);
    assert!(v.temperature.0 > 265.0, "{}", v.temperature.0);
}

/// Permanganate crystals grow back when a warm, full solution cools.
#[test]
fn permanganate_crystallises_on_cooling() {
    let v = after(&["add v1 water 100g", "add v1 KMnO4 6g", "cool v1 7kJ"]);
    assert!(solid(&v, "KMnO4") * 158.03 > 0.5, "{}", solid(&v, "KMnO4"));
    assert!((fullness(&v, "KMnO4") - 1.0).abs() < 0.03);
}

/// Salts too soluble for the model's equations used to stay on the bottom
/// whole, and others went in without end. Each now stops at its curve, given
/// here in mol per kg of water at the temperature the beaker comes to.
///
/// Ammonium carbonate is not among them: its solution holds much of its carbon
/// dioxide as carbamate, which the databases lack, and what they do without it
/// turns the salt into crystals of the hydrogen carbonate.
#[test]
fn very_soluble_salts_dissolve_and_stop() {
    for salt in [
        "KNO2",
        "NaNO2",
        "Al2(SO4)3",
        "K2C2O4·H2O",
        "KNaC4H4O6·4H2O",
        "Al(NO3)3·9H2O",
        "Fe(NO3)3·9H2O",
        "KClO4",
    ] {
        let grams = if salt.contains("·9H2O") { 100.0 } else { 80.0 };
        let v = after(&["add v1 water 20mL", &format!("add v1 {salt} {grams}g")]);
        let row = solubility::row_for(salt).expect(salt);
        let water_kg = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
            .map(|p| p.moles.0 * constants::WATER_MOLAR_MASS_G_PER_MOL / 1000.0)
            .sum::<f64>();
        let added = grams / species::lookup_key(salt).unwrap().molar_mass;
        let left = solid(&v, salt);
        assert!(left > 0.01 * added, "{salt}: nothing left over");
        assert!(left < 0.999 * added, "{salt}: nothing dissolved");
        let dissolved = (added - left) * row.dry_g_per_mol();
        // Water taken up by the anion's base is the table's water still.
        let taken = (added - left) * row.takes_up_water * 0.018015;
        let full = dissolved / (water_kg + taken) / row.grams_per_kg_at(v.temperature.0);
        assert!((full - 1.0).abs() < 0.02, "{salt}: {full} of the curve");
    }
}

/// Crystals that melt near room temperature do dissolve below it: washing soda
/// and Glauber's salt used to lie in the water untouched, because the search
/// for the final temperature gave up beside any hydrate.
#[test]
fn glaubers_salt_and_washing_soda_dissolve_and_chill_the_water() {
    for (salt, grams) in [
        ("Na2SO4·10H2O", 6.0),
        ("Na2SO4·10H2O", 12.0),
        ("Na2CO3·10H2O", 12.0),
    ] {
        let v = after(&["add v1 water 20mL", &format!("add v1 {salt} {grams}g")]);
        let added = grams / species::lookup_key(salt).unwrap().molar_mass;
        assert!(
            solid(&v, salt) < 0.7 * added,
            "{grams} g {salt} hardly dissolves"
        );
        let t = v.temperature.0 - 273.15;
        assert!((5.0..20.0).contains(&t), "{grams} g {salt}: {t} C");
    }
}

/// It leaves potassium sulfate behind, and the two solids together kept the
/// search for the temperature going for ever.
#[test]
fn potassium_hydrogen_sulfate_comes_to_rest() {
    for grams in [10.0, 20.0, 100.0] {
        let v = after(&["add v1 water 20mL", &format!("add v1 KHSO4 {grams}g")]);
        assert!(solid(&v, "K2SO4") > 0.005, "{grams} g");
        let acid: f64 = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "H+")
            .map(|p| p.moles.0)
            .sum();
        assert!(acid > 0.06, "{grams} g: {acid} mol of acid");
        assert!(v.temperature.0 < 293.15, "{grams} g");
    }
}
