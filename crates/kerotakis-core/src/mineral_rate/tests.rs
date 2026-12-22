use super::*;

fn water(ph: f64) -> Activities {
    Activities {
        proton: 10f64.powf(-ph),
        others: Vec::new(),
    }
}

/// Palandri & Kharaka's calcite: 10^-0.30 a(H+) + 10^-5.81 at 25 °C.
#[test]
fn calcite_flux_is_the_published_law() {
    let calcite = lookup("CaCO3").unwrap();
    let acid = calcite.flux(&water(1.0), T0);
    let expected = 10f64.powf(-0.30) * 0.1 + 10f64.powf(-5.81);
    assert!((acid / expected - 1.0).abs() < 1e-9, "{acid}");
    let neutral = calcite.flux(&water(7.0), T0);
    assert!(
        (neutral / (10f64.powf(-5.81) + 10f64.powf(-7.30)) - 1.0).abs() < 1e-9,
        "{neutral}"
    );
    // 14.4 kJ/mol between 25 and 35 °C.
    let warm = calcite.flux(&water(1.0), T0 + 10.0) / acid;
    assert!((1.19..1.22).contains(&warm), "{warm}");
}

#[test]
fn a_saturated_solution_dissolves_nothing() {
    let gypsum = lookup("gypsum").unwrap();
    let k = 10f64.powf(gypsum.log_k.at(T0));
    let mut solution = water(7.0);
    solution.others = vec![("Ca+2".into(), k.sqrt()), ("SO4-2".into(), k.sqrt())];
    assert!((gypsum.saturation(&solution, T0) - 1.0).abs() < 1e-9);
    assert!(gypsum.flux(&solution, T0) < 1e-12);
    solution.others[0].1 *= 0.5;
    assert!(gypsum.flux(&solution, T0) > 0.0);
}

#[test]
fn solubility_products_are_the_vendored_ones_at_25_degrees() {
    for (key, log_k) in [("CaCO3", -8.48), ("gypsum", -4.6), ("MgCO3", -8.029)] {
        let at = lookup(key).unwrap().log_k.at(T0);
        assert!((at - log_k).abs() < 0.06, "{key}: {at}");
    }
    assert!((CO2_GAS_LOG_K.at(T0) + 1.468).abs() < 0.01);
}

#[test]
fn every_row_is_a_registry_species_and_balances() {
    for row in MINERAL_RATES {
        let data = species::lookup_key(row.species).unwrap_or_else(|| panic!("{}", row.species));
        let charge: f64 = row
            .products
            .iter()
            .map(|(key, n)| n * crate::stoich::parse_formula(key).map_or(0.0, |f| f.charge))
            .sum();
        assert!(charge.abs() < 1e-12, "{}", row.species);
        assert!(data.density > 0.0);
        assert!(row.acid.is_some() || row.neutral.is_some());
    }
}

/// Only a declared size makes a lump; powder and other solids stay with the
/// equilibrium engine.
#[test]
fn only_declared_coarse_grains_are_held() {
    let mut vessel = Vessel::new(crate::vessel::VesselId(0), "beaker");
    let mut add = |key: &str, size| {
        vessel.deposit_lot(
            SpeciesId::new(key),
            crate::units::Moles(0.01),
            Phase::Solid,
            None,
            size,
        )
    };
    add("CaCO3", None);
    add("CaCO3", Some(50.0));
    add("CaCO3", Some(3000.0));
    add("Zn", Some(3000.0));
    assert!((held_moles(&vessel, "CaCO3") - 0.01).abs() < 1e-15);
    assert_eq!(held_moles(&vessel, "Zn"), 0.0);
}

#[test]
fn a_smaller_or_stirred_grain_has_the_better_transfer() {
    let (d, nu) = (3.3e-9, 0.9e-6);
    let big = mass_transfer(5e-3, d, nu, 0.01, 0.0);
    let small = mass_transfer(5e-4, d, nu, 0.01, 0.0);
    let stirred = mass_transfer(5e-3, d, nu, 0.01, 0.5);
    assert!(small > big && stirred > big);
    // Still water around a grain in acid: tens of micrometres of film.
    assert!((2e-5..2e-4).contains(&(d / big)), "{}", d / big);
}
