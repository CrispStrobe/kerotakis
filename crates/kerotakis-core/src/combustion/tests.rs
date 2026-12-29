//! Unit tests for `crate::combustion`.

use super::*;

#[test]
fn only_the_noble_end_of_the_metals_will_not_keep_burning() {
    for metal in ["Cu", "Ag", "Fe", "Zn", "Al", "Mg", "Sn", "Pb", "Ni"] {
        eprintln!("{metal} {:?}", metal_flame_k(metal));
    }
    assert!(metal_flame_k("Cu").unwrap() < SELF_SUSTAINING_K);
    for metal in ["Fe", "Zn", "Al", "Sn"] {
        assert!(
            metal_flame_k(metal).is_none_or(|k| k > SELF_SUSTAINING_K),
            "{metal}"
        );
    }
}

#[test]
fn a_wall_takes_little_from_a_fast_flame_and_much_from_a_slow_one() {
    let lost = |species: &str, fuel: f64, litres: f64| {
        let row = GAS_FUELS.iter().find(|f| f.species == species).unwrap();
        let total = 0.0409 * litres;
        let fuels = [(row, fuel * total)];
        let oxygen = 0.2095 * total * (1.0 - fuel);
        let gas = Premixed {
            fuels: &fuels,
            oxygen,
            total,
        };
        let burned = (fuel * total).min(oxygen / row.oxygen);
        let heat = burned * row.heat_j_per_mol();
        // About 27 J/(mol K) at constant volume in a hot flame.
        let rise = heat / (27.0 * total);
        let share = gas.most_heat_lost(litres, rise, 298.0 + rise, heat) / heat;
        (gas.burning_velocity(), share)
    };
    // Without expansion the flame just walks the radius.
    assert!((crossing_share(1.0) - 1.0).abs() < 0.01);
    // Propane with air: 0.39 m/s near the stoichiometric 4.0 %.
    let propane = lost("propane", 0.042, 1.0);
    assert!((0.33..0.40).contains(&propane.0));
    let hydrogen = lost("H2", 0.296, 1.0);
    assert!((1.5..2.7).contains(&hydrogen.0));
    assert!(hydrogen.1 < propane.1 && propane.1 < 0.2);
    assert!(lost("propane", 0.022, 1.0).1 > propane.1);
    // Ten times the radius, a third of the share.
    let large = lost("propane", 0.042, 1000.0).1;
    assert!((propane.1 / large - 10f64.sqrt()).abs() < 0.05);
}

/// Every equation in the table conserves C, H and O. A heat of
/// combustion attached to an unbalanced equation would be a number
/// with nothing behind it.
#[test]
fn sugars_burn_with_their_food_energy() {
    // A nutrition label's 3.75 kcal/g (15.7 kJ/g) for glucose; the
    // combustion rows must land within 2 % of it, per gram.
    for key in ["glucose", "fructose"] {
        let fuel = fuel_of(key).expect("CHO fuel row");
        let m = crate::species::lookup(&SpeciesId::new(key))
            .expect("registry sugar")
            .molar_mass;
        let kj_per_g = fuel.heat_j_per_mol / m / 1000.0;
        assert!((kj_per_g - 15.6).abs() < 0.35, "{key}: {kj_per_g} kJ/g");
        // CxHyOz + (x + y/4 − z/2) O2: 6 + 3 − 3 = 6.
        assert_eq!(fuel.oxygen, 6.0);
    }
}

#[test]
fn every_curated_fuel_balances() {
    for fuel in FUELS {
        let s = crate::species::lookup(&SpeciesId::new(fuel.species))
            .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
        let formula = s.formula;
        // Read the counts straight off the formula string: the table
        // must agree with the species it names, not with itself.
        let count = |element: &str| -> f64 {
            let mut total = 0.0;
            let bytes: Vec<char> = formula.chars().collect();
            let mut i = 0;
            while i < bytes.len() {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_lowercase() {
                    i += 1;
                }
                let symbol: String = bytes[start..i].iter().collect();
                let digits_start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                let n: f64 = if i > digits_start {
                    bytes[digits_start..i]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .expect("digits")
                } else {
                    1.0
                };
                if symbol == element {
                    total += n;
                }
            }
            total
        };
        assert_eq!(
            count("C"),
            fuel.carbon_dioxide,
            "carbon in {}",
            fuel.species
        );
        assert_eq!(count("H"), fuel.water * 2.0, "hydrogen in {}", fuel.species);
        assert_eq!(
            count("O") + fuel.oxygen * 2.0,
            fuel.carbon_dioxide * 2.0 + fuel.water,
            "oxygen in {}",
            fuel.species
        );
    }
}

/// th-048's answer, pinned across the two tables that hold it.
///
/// "Diesel self-ignites at a lower temperature than petrol" is a
/// comparison between a `FUELS` row and a `GAS_AUTOIGNITION` row,
/// because the two fuels route to different solvers — and a claim
/// that lives in two tables is exactly the kind that drifts apart
/// silently. Both diesel surrogates must stay below the petrol
/// surrogate, or the corpus row is answering with the wrong sign.
#[test]
fn the_diesel_surrogate_self_ignites_below_the_petrol_surrogate() {
    let petrol = gas_autoignition("hexane")
        .expect("hexane is the registry's petrol surrogate and carries an autoignition row");
    for key in ["dodecane", "hexadecane"] {
        let diesel = fuel_of(key).unwrap_or_else(|| panic!("{key} is a curated fuel"));
        assert!(
            diesel.autoignition_k < petrol.autoignition_k,
            "{key} autoignites at {} K, which is not below the petrol surrogate's {} K",
            diesel.autoignition_k,
            petrol.autoignition_k
        );
    }
}

/// A curated fuel must be a species the shelf actually has, in the
/// phase the burn withdraws from. The three kitchen fuels are solids
/// and the two diesel surrogates are liquids; nothing here may be a
/// gas, because a gas fuel with a NASA record would never reach this
/// solver and one without a record has no thermochemistry at all.
#[test]
fn every_curated_fuel_is_a_condensed_registry_species() {
    for fuel in FUELS {
        let s = crate::species::lookup(&SpeciesId::new(fuel.species))
            .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
        assert!(
            matches!(s.standard_phase, Phase::Solid | Phase::Liquid),
            "{} is {:?}, not a condensed fuel",
            fuel.species,
            s.standard_phase
        );
    }
}

#[test]
fn condensed_flames_use_the_fuel_limit_and_conserve_the_vapour() {
    for &(key, limit) in MEASURED_LIMITING_OXYGEN {
        let fuel = fuel_of(key).unwrap();
        let mut v = Vessel::new(crate::VesselId(0), "beaker");
        v.headspace = Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        v.temperature = Kelvin(fuel.autoignition_k + 1.0);
        let id = SpeciesId::new(key);
        v.deposit(id.clone(), Moles(0.0001), Phase::Gas);
        v.deposit(SpeciesId::new("O2"), Moles(0.006), Phase::Gas);
        v.deposit(SpeciesId::new("N2"), Moles(0.034), Phase::Gas);
        assert!(burnable(&v).is_empty());
        v.deposit(id.clone(), Moles(0.01), Phase::Liquid);
        let fuels = burnable(&v);
        assert_eq!(fuels[0].1, 0.01);
        let initial = air(&v);
        let (events, heat) = burn_condensed(&mut v, &fuels, initial);
        assert!(
            heat > 0.0
                && events
                    .iter()
                    .any(|e| matches!(e, Event::FlameStarved { .. }))
        );
        assert!((oxygen_fraction(&v) - limit).abs() < 1e-12, "{key}");
        assert_eq!(gas_moles_of(&v, key), 0.0001);
        let burned = 0.01 - condensed_moles(&v, key);
        assert!((0.006 - gas_moles_of(&v, "O2") - burned * fuel.oxygen).abs() < 1e-12);
        assert!((gas_moles_of(&v, "CO2") - burned * fuel.carbon_dioxide).abs() < 1e-12);
        assert!((gas_moles_of(&v, "water") - burned * fuel.water).abs() < 1e-12);
    }
}

/// The extinguisher, as arithmetic: a jar whose oxygen fraction is
/// already under the limit burns nothing at all, however much oxygen
/// it holds in absolute terms.
#[test]
fn a_diluted_jar_burns_nothing_even_with_oxygen_in_it() {
    let fuel = fuel_of("paraffin").expect("paraffin is a curated fuel");
    // 1 mol of oxygen is a great deal of oxygen — inside 10 mol of
    // carbon dioxide it is 9%, and no candle burns in that.
    assert_eq!(oxygen_limited_extent(fuel, 1.0, 11.0, 0.0), 0.0);
    // The same oxygen in ordinary air does burn.
    assert!(oxygen_limited_extent(fuel, 1.0, 5.0, 0.0) > 0.0);
}

/// A sealed jar leaves most of its oxygen behind — the point of the
/// demonstration, and the opposite of what the phrase "it used up
/// the oxygen" says.
#[test]
fn a_sealed_jar_stops_with_oxygen_to_spare() {
    let fuel = fuel_of("paraffin").expect("paraffin is a curated fuel");
    // A 1 L jar of room air holds about 0.041 mol of gas, of which
    // 0.0086 mol is oxygen.
    let oxygen = 0.0086;
    let total = 0.041;
    let extent = oxygen_limited_extent(fuel, oxygen, total, 0.0);
    let left = oxygen - extent * fuel.oxygen;
    assert!(left > 0.0, "the flame must not consume the last oxygen");
    assert!(
        left / oxygen > 0.7,
        "most of the oxygen is still there: {left} of {oxygen}"
    );
}

/// Every gas fuel row conserves C, H and O, and its heat matches the
/// lower heating values derived from Wagman (1982).
#[test]
fn every_gas_fuel_balances_and_carries_its_sourced_heat() {
    for fuel in GAS_FUELS {
        let s = crate::species::lookup(&SpeciesId::new(fuel.species))
            .unwrap_or_else(|| panic!("{} must be an installed species", fuel.species));
        let f = crate::stoich::parse_formula(s.formula).expect("formula");
        let count = |e: &str| f.counts.get(e).copied().unwrap_or(0.0);
        assert_eq!(count("C"), fuel.carbon_dioxide, "C in {}", fuel.species);
        assert_eq!(count("H"), 2.0 * fuel.water, "H in {}", fuel.species);
        assert_eq!(
            count("O") + 2.0 * fuel.oxygen,
            2.0 * fuel.carbon_dioxide + fuel.water,
            "O in {}",
            fuel.species
        );
    }
    let heat = |k: &str| gas_fuel(k).unwrap().heat_j_per_mol();
    assert!((heat("H2") - 241_818.0).abs() < 1.0);
    assert!((heat("methane") - 802_335.0).abs() < 1.0);
    assert!((heat("CO") - 282_984.0).abs() < 1.0);
}

/// Zabetakis (1965): hydrogen in air burns from 4% to 75%.
#[test]
fn hydrogen_in_air_is_judged_against_its_flammability_limits() {
    let h2 = gas_fuel("H2").unwrap();
    let air = |x: f64| flammability(&[(h2, x)], 0.2095 * (1.0 - x), 1.0);
    assert!(matches!(air(0.03), Flammability::Lean { .. }));
    assert_eq!(air(0.05), Flammability::Flammable);
    assert_eq!(air(0.30), Flammability::Flammable);
    assert_eq!(air(0.74), Flammability::Flammable);
    assert!(matches!(air(0.77), Flammability::Rich { .. }));
    // Electrolysis gas, 2:1, is flammable; nitrogen dilution to 3%
    // hydrogen is not.
    assert_eq!(
        flammability(&[(h2, 2.0)], 1.0, 3.0),
        Flammability::Flammable
    );
    assert!(matches!(
        flammability(&[(h2, 0.03)], 0.015, 1.0),
        Flammability::Lean { .. }
    ));
    // No oxygen at all: too rich, whatever the fraction.
    assert!(matches!(
        flammability(&[(h2, 0.1)], 0.0, 1.0),
        Flammability::Rich { .. }
    ));
}

#[test]
fn a_metal_that_cannot_keep_burning_is_named_only_when_it_is_alone() {
    for metal in ["Cu", "Ag"] {
        let mut v = Vessel::new(crate::VesselId(0), "beaker");
        v.deposit(SpeciesId::new(metal), Moles(0.02), Phase::Solid);
        assert!(metal_will_not_burn(&v).is_some(), "{metal}");
        // With sulfur beside it copper does react when lit.
        v.deposit(SpeciesId::new("S"), Moles(0.02), Phase::Solid);
        assert!(metal_will_not_burn(&v).is_none(), "{metal}");
    }
    let mut v = Vessel::new(crate::VesselId(0), "beaker");
    v.deposit(SpeciesId::new("Mg"), Moles(0.02), Phase::Solid);
    assert!(metal_will_not_burn(&v).is_none());
}

/// Le Chatelier: a methane/hydrogen fuel blend's lower limit lies
/// between the two pure limits.
#[test]
fn a_fuel_blend_uses_le_chateliers_rule() {
    let h2 = gas_fuel("H2").unwrap();
    let ch4 = gas_fuel("methane").unwrap();
    // 50/50 blend: L = 1/(0.5/0.04 + 0.5/0.05) = 4.44%.
    match flammability(&[(h2, 0.021), (ch4, 0.021)], 0.2, 1.0) {
        Flammability::Lean { limit, .. } => assert!((limit - 0.04444).abs() < 1e-4),
        other => panic!("4.2% of a 50/50 blend is lean, got {other:?}"),
    }
    assert_eq!(
        flammability(&[(h2, 0.025), (ch4, 0.025)], 0.2, 1.0),
        Flammability::Flammable
    );
}
