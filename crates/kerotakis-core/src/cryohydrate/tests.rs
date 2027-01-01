use super::*;
use crate::vessel::VesselId;

fn vessel(portions: &[(&str, f64, Phase)], t_k: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    for (key, moles, phase) in portions {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v.temperature = Kelvin(t_k);
    v
}

/// Enthalpy above the elements in solution at 25 C, J.
fn enthalpy(v: &Vessel, row: &Cryohydrate, ions: &[(SpeciesId, f64)]) -> f64 {
    let fusion = crate::water_fusion::enthalpy_down_to(row.kelvin, row.kelvin).unwrap();
    v.energy_between(row.kelvin, v.temperature.0) + v.solution_heat().at(row.kelvin)
        - water(v, Phase::Solid) * fusion
        - amount(v, row.salt, Phase::Solid) * heat_of_crystal(row, ions).unwrap()
}

#[test]
fn every_row_is_a_known_salt_with_a_sane_point() {
    for row in CRYOHYDRATES {
        assert!(
            crate::species::lookup_key(row.salt).is_some(),
            "{}",
            row.salt
        );
        assert!((205.0..273.1).contains(&row.kelvin), "{}", row.salt);
        // Crystals that bind all the water leave none to freeze.
        let bound =
            row.molality * WATER_MOLAR_MASS_KG_PER_MOL * crate::solubility::crystal_water(row.salt);
        assert!((0.0..0.9).contains(&bound), "{}: {bound}", row.salt);
    }
}

/// A crystal goes into the water as exactly what it is made of.
#[test]
fn every_crystal_comes_apart_into_what_it_holds() {
    let holds = |key: &str| {
        let hydroxide = key == crate::species::BASE_EQUIVALENTS;
        let formula = crate::species::lookup_key(if hydroxide { "OH-" } else { key })
            .unwrap()
            .formula;
        crate::stoich::parse_formula(formula).unwrap()
    };
    for row in CRYOHYDRATES {
        let ions = ions_of(row);
        let mut left = holds(row.salt).counts;
        let mut charge = 0.0;
        let water = SpeciesId::new("water");
        let parts = ions.iter().map(|(ion, count)| (ion, *count));
        for (part, count) in parts.chain([(&water, waters(row, &ions))]) {
            let part = holds(&part.0);
            charge += count * part.charge;
            for (element, atoms) in part.counts {
                *left.entry(element).or_default() -= count * atoms;
            }
        }
        assert!(charge.abs() < 1e-9, "{}: charge {charge}", row.salt);
        let whole = left.values().all(|atoms| atoms.abs() < 1e-9);
        assert!(whole, "{}: {left:?} in {ions:?}", row.salt);
    }
}

/// Where the solubility, run on below 0 C on a logarithmic scale, meets
/// the freezing point: K and mol/kg. Osmotic coefficient by Debye and
/// Hueckel at 0 C, without a term of its own for any salt.
fn where_they_meet(row: &Cryohydrate) -> Option<(f64, f64)> {
    const LN_10_A_AT_0_C: f64 = 1.129;
    const LOWERING_PER_MOLAL: f64 = 1.86;
    let known = table(row)?;
    let mut ions: Vec<(f64, f64)> = known
        .ions
        .iter()
        .filter(|(ion, _)| ion != crate::species::BASE_EQUIVALENTS)
        .map(|(ion, count)| {
            let formula = crate::species::lookup_key(ion)?.formula;
            Some((*count, crate::stoich::parse_formula(formula).ok()?.charge))
        })
        .collect::<Option<_>>()?;
    // An anion booked as its acid and base is one ion with that charge.
    let base = known
        .ions
        .iter()
        .find(|(ion, _)| ion == crate::species::BASE_EQUIVALENTS);
    if let Some((_, base)) = base {
        ions.retain(|(_, charge)| *charge != 0.0);
        ions.push((1.0, -base));
    }
    let number: f64 = ions.iter().map(|(count, _)| count).sum();
    let strength: f64 = 0.5 * ions.iter().map(|(n, z)| n * z * z).sum::<f64>();
    let most = |sign: f64| ions.iter().map(|(_, z)| sign * z).fold(0.0, f64::max);
    let (first, second) = (known.grams_per_kg[0], known.grams_per_kg[1]);
    let holds = |celsius: f64| {
        let steps = (celsius - first.0) / (second.0 - first.0);
        first.1 * (second.1 / first.1).powf(steps) / known.dry_g_per_mol()
    };
    let mut celsius = 0.0;
    for _ in 0..200 {
        let molality = holds(celsius);
        let root = (strength * molality).sqrt();
        let sigma = 3.0 / root.powi(3) * (1.0 + root - 1.0 / (1.0 + root) - 2.0 * root.ln_1p());
        let osmotic = 1.0 - LN_10_A_AT_0_C / 3.0 * most(1.0) * most(-1.0) * root * sigma;
        celsius = 0.5 * (celsius - LOWERING_PER_MOLAL * number * osmotic * molality);
    }
    Some((273.15 + celsius, holds(celsius)))
}

/// The points nobody measured are this sum, and where somebody did, the
/// same sum comes near: the solutions are thin enough for the law.
#[test]
fn the_points_worked_out_are_that_sum_and_it_gives_back_measured_ones() {
    let (mut out, mut measured) = (0, 0);
    for row in CRYOHYDRATES {
        let Some((kelvin, molality)) = where_they_meet(row) else {
            assert_ne!(row.source, WORKED_OUT, "{}", row.salt);
            continue;
        };
        let off = (kelvin - row.kelvin).abs();
        if row.source == WORKED_OUT {
            out += 1;
            assert!(off < 0.011, "{}: {kelvin}", row.salt);
            let off = (molality - row.molality).abs();
            assert!(off < 0.0011, "{}: {molality} mol/kg", row.salt);
        } else if row.kelvin > 273.15 - 1.0 && crate::solubility::crystal_water(row.salt) < 9.0 {
            measured += 1;
            assert!(off < 0.15, "{}: {kelvin}", row.salt);
        }
    }
    assert_eq!(out, 8);
    assert!(measured >= 3, "{measured}");
}

/// 5 g of ammonium nitrate in 5 mL of water: it stops at the measured
/// point, and warming it by the same heat gives the solution back.
#[test]
fn an_overcooled_solution_returns_to_its_point_and_back() {
    let salt = 5.0 / 80.043;
    let start = [
        ("water", 0.27754, Phase::Liquid),
        ("NH4+", salt, Phase::Aqueous),
        ("NO3-", salt, Phase::Aqueous),
    ];
    let row = &CRYOHYDRATES[1];
    assert_eq!(row.salt, "NH4NO3");
    let mut v = vessel(&start, 222.0);
    v.set_solution_heat(crate::hmix::settled_heat(&v).unwrap());
    let ions = of(&v).unwrap().1.ions;
    let before = enthalpy(&v, row, &ions);
    let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
    assert!(done.ice_mol > 0.0 && done.salt_mol > 0.0);
    assert_eq!(v.temperature.0, row.kelvin);
    assert!((enthalpy(&v, row, &ions) - before).abs() < 1e-6);
    assert!(settled(&v) && holds_solid(&v, "NH4NO3"));
    let left = amount(&v, "NH4+", Phase::Aqueous);
    let molality = left / (water(&v, Phase::Liquid) * WATER_MOLAR_MASS_KG_PER_MOL);
    assert!((molality - row.molality).abs() < 1e-9, "{molality}");

    let gained = v.temperature_after(1500.0);
    v.temperature = Kelvin(gained);
    let warm = enthalpy(&v, row, &ions);
    settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
    assert!((enthalpy(&v, row, &ions) - warm).abs() < 1e-6);
    assert!(v.temperature.0 >= row.kelvin);
}

/// Ice and dry salt, both at -2 C, make a freezing mixture.
#[test]
fn ice_and_dry_salt_cool_each_other() {
    let portions = [("water", 5.0, Phase::Solid), ("NH4Cl", 0.3, Phase::Solid)];
    let mut v = vessel(&portions, 271.0);
    let done = settle(&mut v, |_| f64::NEG_INFINITY).unwrap();
    assert!(done.ice_mol < 0.0 && done.salt_mol < 0.0);
    assert!((v.temperature.0 - CRYOHYDRATES[0].kelvin).abs() < 1e-9);
    // A second salt goes lower still: left to the general model.
    let mut other = vessel(&portions, 271.0);
    other.deposit(SpeciesId::new("NaCl"), Moles(0.3), Phase::Solid);
    assert!(settle(&mut other, |_| f64::NEG_INFINITY).is_none());
}

/// Well above the lowest point only ice forms, and that is not this
/// module's business.
#[test]
fn a_dilute_solution_is_left_to_ordinary_freezing() {
    let mut v = vessel(
        &[
            ("water", 5.0, Phase::Liquid),
            ("K+", 0.01, Phase::Aqueous),
            ("Cl-", 0.01, Phase::Aqueous),
        ],
        261.0,
    );
    assert!(settle(&mut v, |_| 272.0).is_none());
    assert_eq!(v.temperature.0, 261.0);
}
