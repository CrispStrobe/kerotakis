use super::*;
use crate::units::{Kelvin, Liters};
use crate::vessel::VesselId;

fn beaker(water_ml: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(
        SpeciesId::new("water"),
        Moles(water_ml * 0.997 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL),
        Phase::Liquid,
    );
    v
}

fn gas(v: &Vessel, key: &str) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum()
}

#[test]
fn a_boiling_liquid_does_not_bubble_through_itself() {
    let id = VesselId(0);
    let gone = |key: &str| Event::GasEvolved {
        vessel: id,
        species: SpeciesId::new(key),
        moles: Moles(0.1),
    };
    for key in ["water", "toluene", "ethanol", "formic_acid"] {
        assert_eq!(bubbled_through(&[gone(key)], id, false, 0.0), 0.0, "{key}");
    }
    let with_gas = [gone("toluene"), gone("CO2")];
    assert_eq!(bubbled_through(&with_gas, id, false, 0.0), 0.1);
}

#[test]
fn the_gas_not_the_route_chooses_the_owner() {
    assert_eq!(open_owner("Cl2"), OpenOwner::ChlorinePool);
    assert_eq!(open_owner("SO2"), OpenOwner::HenryUptake);
    assert_eq!(open_owner("hydrogen_sulfide"), OpenOwner::HenryUptake);
    assert_eq!(open_owner("CO2"), OpenOwner::CarbonateTail);
    for g in ["O2", "H2", "N2", "NH2Cl"] {
        assert_eq!(open_owner(g), OpenOwner::Escapes, "{g}");
    }
}

#[test]
fn a_gas_shares_its_bubbles_with_the_vapour_of_the_water() {
    // Hydrogen sulfide in water at 760 mm in all, g per 100 g of water:
    // Winkler 1906, 1912, in Seidell 1919. With 760 mm of the gas alone it
    // would be 0.25 at 40 C, 0.18 at 60 C.
    for (celsius, grams) in [
        (20.0, 0.380),
        (25.0, 0.334),
        (30.0, 0.295),
        (40.0, 0.233),
        (50.0, 0.186),
        (60.0, 0.146),
    ] {
        let mut v = beaker(100.0);
        v.temperature = Kelvin(273.15 + celsius);
        let kg =
            v.moles_of(&SpeciesId::new("water")).0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let mut events = Vec::new();
        release(
            &mut v,
            SpeciesId::new("hydrogen_sulfide"),
            Moles(0.05),
            &mut events,
        );
        let held = v.moles_of(&SpeciesId::new("H2S(aq)")).0 * 34.08 / kg / 10.0;
        assert!(
            (held / grams - 1.0).abs() < 0.12,
            "{celsius} C: {held} for {grams}"
        );
    }
}

#[test]
fn the_vapour_of_boiling_water_leaves_next_to_nothing_for_a_gas() {
    let share = |celsius: f64| pressure_beside_vapour_atm(101_325.0, 273.15 + celsius, 1.0);
    assert!((share(25.0) - 0.9687).abs() < 0.001, "{}", share(25.0));
    assert!((share(81.7) - 0.5).abs() < 0.02, "{}", share(81.7));
    assert!((share(100.0) - 0.03).abs() < 1e-9 && share(99.0) > 0.03);
    // On a mountain, at half the pressure, it comes earlier.
    assert!(pressure_beside_vapour_atm(50_662.5, 273.15 + 81.7, 1.0) < 0.016);
    // Salt that lowers the vapour by 7 % leaves as much for the gas.
    let salted = pressure_beside_vapour_atm(101_325.0, 373.15, 0.93);
    assert!((salted - 0.07).abs() < 0.005, "{salted}");
}

#[test]
fn oxygen_made_in_an_open_beaker_leaves_it() {
    let mut v = beaker(50.0);
    let mut events = Vec::new();
    release(&mut v, SpeciesId::new("O2"), Moles(0.003), &mut events);
    assert_eq!(gas(&v, "O2"), 0.0, "an open beaker keeps no oxygen");
    assert!(matches!(
        events.as_slice(),
        [Event::GasEvolved { moles, .. }] if (moles.0 - 0.003).abs() < 1e-15
    ));
}

fn water_carried(v: &mut Vessel, gas: f64, heat_kept: f64, began: f64) -> f64 {
    let left = carried(v, gas, heat_kept, began);
    assert!(left.len() == 1 && left[0].0 .0 == "water", "{left:?}");
    left[0].1
}

fn carried(v: &mut Vessel, gas: f64, heat_kept: f64, began: f64) -> Vec<(SpeciesId, f64)> {
    carry_vapour(v, gas, heat_kept, began, &[], &mut Vec::new())
}

fn mixed(liquids: &[(&str, f64)], celsius: f64) -> Vessel {
    let mut v = beaker(1000.0);
    v.contents.clear();
    for (key, moles) in liquids {
        v.deposit(SpeciesId::new(key), Moles(*moles), Phase::Liquid);
    }
    // Mixed long ago.
    crate::hmix::excess_taken_from(&mut v);
    v.temperature = Kelvin(273.15 + celsius);
    v
}

#[test]
fn bubbles_through_alcohol_take_alcohol() {
    // Pure ethanol holds 7.87 kPa at 25 C (Antoine constants of the NIST
    // WebBook, Ambrose and Sprake 1970): 0.0842 mol a mole of gas.
    let mut v = mixed(&[("ethanol", 100.0)], 25.0);
    let left = carried(&mut v, 0.1, 1.0, 298.15);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].0 .0, "ethanol");
    // The bench draws a line through two measured points, 6 % low here.
    assert!((left[0].1 / 0.00842 - 1.0).abs() < 0.07, "{left:?}");
    assert!(v.temperature.0 < 298.15);
}

#[test]
fn spirit_gives_the_vapour_measured_over_it() {
    // Mole fractions of ethanol in the liquid and in its vapour:
    // D. B. Smith, thesis, University of Aston 1975, tables A2.2, total
    // pressures in a static cell. The first row at 25 C (0.1591, 0.5928)
    // is left out: its activity coefficient is higher than that of the
    // weaker spirit in the next, which cannot be.
    let warm = [
        (0.0892, 0.4608),
        (0.0577, 0.3819),
        (0.0319, 0.2738),
        (0.0162, 0.1820),
    ];
    let cool = [
        (0.1256, 0.5078),
        (0.1052, 0.4684),
        (0.0813, 0.4057),
        (0.0505, 0.3144),
        (0.0307, 0.2398),
    ];
    // The group model alone has seven points too much alcohol in the cold.
    // `crate::thin_solution` brings it to Henry's constant; these rows set
    // how fast that fades. Two series of the thesis (0.24 and 0.35 at
    // 0.031) differ by more than what is left.
    let mut off = Vec::new();
    for (celsius, rows, within) in [(25.07, &cool[..], 0.03), (54.80, &warm[..], 0.03)] {
        for &(liquid, vapour) in rows {
            let mut v = mixed(
                &[
                    ("water", 100.0 * (1.0 - liquid)),
                    ("ethanol", 100.0 * liquid),
                ],
                celsius,
            );
            let began = v.temperature.0;
            let left = carried(&mut v, 0.01, 1.0, began);
            let sum: f64 = left.iter().map(|l| l.1).sum();
            let ethanol = left.iter().find(|(s, _)| s.0 == "ethanol").unwrap().1;
            off.push((celsius, liquid, vapour, ethanol / sum - vapour, within));
        }
    }
    assert!(off.iter().all(|row| row.3.abs() < row.4), "{off:?}");
}

#[test]
fn every_liquid_goes_by_its_own_share() {
    let shares = |liquids: &[(&str, f64)]| {
        let mut v = mixed(liquids, 25.0);
        let before = bubble_pressure_atm(&v);
        let left = carried(&mut v, 0.01, 1.0, 298.15);
        let of = |key: &str| left.iter().find(|(s, _)| s.0 == key).map_or(0.0, |l| l.1);
        // What it takes and what the gas had to push against are one rule.
        let sum: f64 = left.iter().map(|l| l.1).sum();
        assert!((0.01 / (0.01 + sum) / before - 1.0).abs() < 1e-3);
        (of("water"), of("ethanol"), of("toluene"))
    };
    // Spirit gives more alcohol than water, though it holds four times less.
    let (water, ethanol, _) = shares(&[("water", 80.0), ("ethanol", 20.0)]);
    assert!(ethanol > water, "{ethanol} {water}");
    // Two layers do not dilute one another: as much water as without oil.
    let (beside, _, toluene) = shares(&[("water", 80.0), ("toluene", 20.0)]);
    let (alone, ..) = shares(&[("water", 80.0)]);
    assert!((beside / alone - 1.0).abs() < 0.05, "{beside} {alone}");
    assert!(toluene > beside);
}

#[test]
fn strong_acid_fumes_and_weak_acid_does_not() {
    let fumes = |moles: f64| {
        let mut v = mixed(&[("water", 55.508)], 30.0);
        for ion in ["H+", "Cl-"] {
            v.deposit(SpeciesId::new(ion), Moles(moles), Phase::Aqueous);
        }
        let (held, mut events) = (v.moles_of(&SpeciesId::new("Cl-")).0, Vec::new());
        let began = v.temperature.0;
        carry_vapour(&mut v, 0.1, 0.0, began, &[], &mut events);
        let left: f64 = events
            .iter()
            .filter_map(Event::left_as_gas)
            .inspect(|(_, species, _)| assert_eq!(species.0, "HCl"))
            .map(|(.., moles)| moles.0)
            .sum();
        // What left as gas is what the acid lost, ion by ion.
        for ion in ["H+", "Cl-"] {
            let lost = held - v.moles_of(&SpeciesId::new(ion)).0;
            assert!((lost - left).abs() < 1e-9, "{ion}: {lost} {left}");
        }
        left
    };
    assert!(fumes(7.74) > 1e-4);
    assert_eq!(fumes(0.1), 0.0);
}

#[test]
fn bubbles_take_vapour_and_its_heat_along() {
    // Water at 45 °C: 9.59 kPa of vapour beside 91.7 of gas, 0.105 mol a mole.
    let mut v = beaker(1000.0);
    v.temperature = Kelvin(318.15);
    let taken = water_carried(&mut v, 0.1, 1.0, 318.15);
    assert!((taken - 0.0105).abs() < 0.0002, "{taken}");
    let cooled = 318.15 - v.temperature.0;
    let by_hand = taken * 43_100.0 / v.heat_capacity();
    assert!((cooled / by_hand - 1.0).abs() < 0.02, "{cooled} {by_hand}");
    // The room makes the heat good on a long wait, never the water.
    let mut v = beaker(1000.0);
    v.temperature = Kelvin(318.15);
    let slow = water_carried(&mut v, 0.1, 0.0, 318.15);
    assert!((slow - taken).abs() < 0.0002);
    assert_eq!(v.temperature.0, 318.15);
}

#[test]
fn much_gas_cools_near_the_boil_and_then_takes_less() {
    let mut v = beaker(100.0);
    v.temperature = Kelvin(368.15);
    let taken = water_carried(&mut v, 1.0, 1.0, 368.15);
    // At 95 °C each mole would take five; cooling holds it near one.
    assert!(taken > 0.3 && taken < 1.5, "{taken}");
    assert!(v.temperature.0 < 350.0 && v.temperature.0 > 298.15);
}

#[test]
fn gas_made_while_the_liquid_warms_takes_less_than_at_the_end() {
    // From 25 to 85 C with the gas. Steam tables, p/(P-p) at the middle of
    // four equal stretches (32.5, 47.5, 62.5, 77.5 C: 4.9, 10.9, 22.3,
    // 42.7 kPa): 0.051, 0.120, 0.282, 0.728, mean 0.295 a mole. At 85 C
    // (57.8 kPa) it would be 1.33.
    let mut v = beaker(10_000.0);
    v.temperature = Kelvin(358.15);
    let taken = water_carried(&mut v, 0.1, 1.0, 298.15);
    assert!((taken - 0.0295).abs() < 0.003, "{taken}");
    let mut v = beaker(10_000.0);
    v.temperature = Kelvin(358.15);
    let at_the_end = water_carried(&mut v, 0.1, 1.0, 358.15);
    assert!((at_the_end - 0.133).abs() < 0.005, "{at_the_end}");
}

#[test]
fn a_sealed_flask_keeps_what_it_makes() {
    let mut v = beaker(50.0);
    v.headspace = Headspace::Sealed {
        volume: Liters(0.2),
    };
    let mut events = Vec::new();
    release(&mut v, SpeciesId::new("O2"), Moles(0.003), &mut events);
    assert!((gas(&v, "O2") - 0.003).abs() < 1e-15);
    assert!(matches!(events.as_slice(), [Event::GasContained { .. }]));
}

#[test]
fn chlorine_dissolves_to_its_bubble_threshold_and_only_the_excess_bubbles() {
    // 0.092 mol/(L·atm) × 0.05 L = 4.6 mmol held at 1 atm (Sander 2015).
    let mut v = beaker(50.0);
    let mut events = Vec::new();
    release(&mut v, SpeciesId::new("Cl2"), Moles(0.01), &mut events);
    let kept = crate::chlorine::chlorine_pool(&v);
    let escaped: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { moles, .. } => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!(kept > 4.0e-3 && kept < 5.0e-3, "kept {kept}");
    assert!((kept + escaped - 0.01).abs() < 1e-12, "conserved");
}

#[test]
fn the_record_keeps_the_last_burst_and_clears_on_a_quiet_wait() {
    let mut vs = vec![beaker(50.0)];
    let events = vec![Event::GasEvolved {
        vessel: VesselId(0),
        species: SpeciesId::new("O2"),
        moles: Moles(0.002),
    }];
    record(&mut vs, &events, 60.0);
    assert_eq!(vs[0].gas_evolution.len(), 1);
    assert!(evolved_volume_ml(&vs[0]) > 40.0);
    assert_eq!(mouth_fraction(&vs[0], "O2"), Some(1.0));
    record(&mut vs, &[], 0.0);
    assert_eq!(vs[0].gas_evolution.len(), 1, "a look does not stop bubbles");
    record(&mut vs, &[], 10.0);
    assert!(vs[0].gas_evolution.is_empty(), "a quiet wait does");
    assert_eq!(mouth_fraction(&vs[0], "O2"), None);
}

#[test]
fn ammonia_solution_has_a_vapour_litmus_can_meet() {
    // 0.01 mol in 50 mL is 0.2 mol/L; over Sander's 59 mol/(L·atm) that
    // is ~3.4e-3 atm of ammonia at the surface.
    let mut v = beaker(50.0);
    v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Aqueous);
    let p = vapour_over_solution_atm(&v, "NH3").unwrap();
    assert!(p > 1e-3 && p < 1e-2, "{p}");
}

#[test]
fn dissolved_chlorine_relaxes_toward_room_air() {
    let mut v = beaker(50.0);
    v.temperature = Kelvin(298.15);
    let mut events = Vec::new();
    release(&mut v, SpeciesId::new("Cl2"), Moles(0.004), &mut events);
    let before = crate::chlorine::chlorine_pool(&v);
    let mut out = Vec::new();
    let left = chlorine_film_outflux(&mut v, 600.0, &mut out);
    let after = crate::chlorine::chlorine_pool(&v);
    assert!(
        left > 0.0 && left < before,
        "some, not all, leaves in 10 min"
    );
    assert!((before - after - left).abs() < 1e-15, "conserved");
    assert!(matches!(out.as_slice(), [Event::GasEvolved { .. }]));
}
