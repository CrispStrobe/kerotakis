use super::*;

/// At rest within the band, all of it well past it, and no jump between.
#[test]
fn what_moves_past_the_resting_band_begins_at_nothing() {
    let band = 2e-3;
    assert_eq!(past_rest(band, band), 0.0);
    assert!(past_rest(1.001 * band, band) < 0.002 * band);
    assert_eq!(past_rest(2.0 * band, band), 2.0 * band);
    assert_eq!(past_rest(1.0, band), 1.0);
    // The first crystal in pure water: nothing is dissolved yet.
    assert_eq!(past_rest(1.0, 0.0), 1.0);
    // What is left over rests.
    for tenth in 11..20 {
        let excess = 0.1 * f64::from(tenth) * band;
        let left = excess - past_rest(excess, band);
        assert!((0.0..=band).contains(&left), "{left}");
    }
}

/// Only where the registry has the half; sulfate has none.
#[test]
fn water_splits_dichromate_and_nothing_else_of_the_table() {
    let split: Vec<_> = rows()
        .iter()
        .flat_map(|row| &row.ions)
        .filter_map(|(ion, _)| half_with_water(ion).map(|half| (ion.as_str(), half)))
        .collect();
    assert_eq!(split, [("Cr2O7-2", "HCrO4-")]);
}

/// Handbook figures the curves were not made from.
#[test]
fn molecules_follow_their_curves_between_and_beyond_the_readings() {
    // Borax: 3.17 g in 100 g at 25 C is the CRC Handbook's.
    let borax = row_for("Na2B4O7").unwrap().grams_per_kg_at(298.15);
    assert!((borax - 31.7).abs() < 0.3, "{borax}");
    for (key, celsius, handbook, off) in [
        ("urea", 0.0, 67.0, 0.03),
        ("urea", 20.0, 107.9, 0.02),
        ("urea", 100.0, 733.0, 0.20),
        ("glucose", 25.0, 103.0, 0.03),
        ("H2C2O4", 25.0, 11.8, 0.05),
        ("I2", 0.0, 0.0162, 0.05),
        ("fructose", 25.0, 404.0, 0.02),
    ] {
        let got = molecule_g_per_100_g(key, celsius + ZERO_CELSIUS_K).unwrap();
        assert!(
            (got / handbook - 1.0).abs() < off,
            "{key} at {celsius}: {got}"
        );
    }
    assert!(molecule_g_per_100_g("NaCl", 298.15).is_none());
    let citric = row_for("citric_acid").unwrap();
    for (celsius, handbook, off) in [(20.0, 1450.0, 0.03), (100.0, 5250.0, 0.15)] {
        let got = citric.grams_per_kg_at(celsius + ZERO_CELSIUS_K);
        assert!((got / handbook - 1.0).abs() < off, "{celsius}: {got}");
    }
}

#[test]
fn hotter_water_holds_more_of_every_molecule() {
    for row in molecules() {
        let at = |c: f64| molecule_g_per_100_g(&row.dissolves, c + ZERO_CELSIUS_K).unwrap();
        for c in -10..140 {
            let (cooler, warmer) = (at(f64::from(c)), at(f64::from(c) + 1.0));
            assert!(warmer >= cooler, "{} at {c}", row.dissolves);
            assert!(warmer < cooler * 1.25 || c > 90, "{} at {c}", row.dissolves);
        }
        for (c, grams) in &row.grams_per_kg {
            assert!(
                (at(*c) * 10.0 / grams - 1.0).abs() < 1e-6,
                "{} at {c}",
                row.dissolves
            );
        }
    }
}

use crate::units::Kelvin;
use crate::vessel::VesselId;

#[test]
fn every_row_is_sound() {
    for row in rows() {
        let name = &row.dissolves;
        assert!(row.grams_per_kg.len() > 1, "{name}");
        for pair in row.grams_per_kg.windows(2) {
            assert!(pair[1].0 > pair[0].0, "{name}: temperatures");
            assert!(pair[0].1 > 0.0 && pair[1].1 > 0.0, "{name}: grams");
        }
        assert!(species::lookup_key(name).is_some(), "{name} unknown");
        assert!(
            crystal_water(name) == 0.0 || *name == row.crystal,
            "{name} is neither dry nor the crystal"
        );
        let dry = row.dry_g_per_mol();
        for form in &row.forms {
            let solid = &form.solid;
            let crystal = species::lookup_key(solid).unwrap_or_else(|| panic!("{solid} unknown"));
            let water = crystal_water(solid) * WATER_MOLAR_MASS_G_PER_MOL;
            assert!(
                (crystal.molar_mass - water - dry).abs() < 0.05,
                "{name} is not {solid} without its water",
            );
        }
        for pair in row.forms.windows(2) {
            let [wetter, drier] = [&pair[0], &pair[1]].map(|form| crystal_water(&form.solid));
            assert!(drier < wetter, "{name}: {drier} waters after {wetter}");
            assert!(pair[1].until_k >= pair[0].until_k, "{name}: transitions");
        }
        for (celsius, solid) in &row.then {
            let read = row.grams_per_kg.iter().any(|(at, _)| at == celsius);
            assert!(read, "{solid}: no solubility where it takes over");
        }
        let ions: f64 = row
            .ions
            .iter()
            .map(|(ion, count)| {
                let data = species::lookup_key(ion).unwrap_or_else(|| panic!("{ion} unknown"));
                data.molar_mass * count
            })
            .sum();
        let taken_up = row.takes_up_water * WATER_MOLAR_MASS_G_PER_MOL;
        assert!((ions - taken_up - dry).abs() < 0.05, "{name}: {ions}");
    }
}

fn solution(ions: &[(&str, f64)], celsius: f64) -> Vessel {
    let mut vessel = Vessel::new(VesselId(0), "beaker");
    vessel.temperature = Kelvin(ZERO_CELSIUS_K + celsius);
    vessel.deposit(
        SpeciesId::new("water"),
        Moles(100.0 / WATER_MOLAR_MASS_G_PER_MOL),
        Phase::Liquid,
    );
    for (ion, moles) in ions {
        vessel.deposit(SpeciesId::new(ion), Moles(*moles), Phase::Aqueous);
    }
    vessel
}

#[test]
fn what_stays_dissolved_is_what_the_table_says() {
    let mut vessel = solution(&[("K+", 0.2), ("Cr2O7-2", 0.1)], 20.0);
    let row = row_for("K2Cr2O7").unwrap();
    let crystals = crystallise(&mut vessel);
    assert_eq!(crystals.len(), 1);
    let left = row.dissolved_moles(&vessel) * row.dry_g_per_mol();
    assert!((left - 13.1).abs() < 1e-3, "{left} g in 100 g water");
    assert!(crystallise(&mut vessel).is_empty(), "nothing more to come");
}

/// 12 mol of water go with every mole of the crystals; there are 11.
/// More of the salt than any equations reach still dissolves as measured,
/// and only where nothing else is there to react.
#[test]
fn one_salt_dissolves_by_the_table_alone() {
    let mut vessel = solution(&[], 80.0);
    let dry = species::lookup_key("FeCl3").unwrap().molar_mass;
    vessel.deposit(SpeciesId::new("FeCl3"), Moles(439.0 / dry), Phase::Solid);
    let mut other = vessel.clone();
    let (salt, moles, particles) = dissolve_by_table(&mut vessel).unwrap();
    assert_eq!(salt.0, "FeCl3");
    assert!((moles.0 - 439.0 / dry).abs() < 1e-9);
    let water = water_g(&vessel) / 1000.0;
    assert!((particles - 4.0 * moles.0 / water).abs() < 1e-6);
    assert!((in_solution(&vessel, "Cl-") - 3.0 * moles.0).abs() < 1e-9);
    other.deposit(SpeciesId::new("NaOH"), Moles(1.0), Phase::Solid);
    assert!(dissolve_by_table(&mut other).is_none());
}

#[test]
fn crystals_that_need_more_water_than_there_is_leave_dry_salt() {
    let mut vessel = solution(&[("Na+", 1.0), ("HPO4-2", 0.5)], 20.0);
    let crystals = crystallise(&mut vessel);
    let of = |solid: &str| {
        crystals
            .iter()
            .find(|c| c.solid.0 == solid)
            .map_or(0.0, |c| c.moles.0)
    };
    let (wet, dry) = (of("Na2HPO4·12H2O"), of("Na2HPO4"));
    assert!((wet - 0.4621).abs() < 1e-3, "{wet}");
    assert!((dry - 0.0379).abs() < 1e-3, "{dry}");
    let row = row_for("Na2HPO4").unwrap();
    let strength = row.dissolved_moles(&vessel) * row.dry_g_per_mol() / water_g(&vessel);
    assert!((strength - 0.093).abs() < 1e-4, "{strength} g/g");
    assert!(crystallise(&mut vessel).is_empty(), "nothing more to come");
}

/// With too little water for the crystal it would let out, a solution
/// leaves two neighbours, and no dry salt as long as the drier one can hold
/// all the water there is.
#[test]
fn scarce_water_is_shared_by_neighbouring_crystals() {
    for (dry_salt, expected) in [
        (
            0.0,
            [
                ("cobalt_nitrate_hexahydrate", 1.0 / 3.0),
                ("Co(NO3)2·3H2O", 2.0 / 3.0),
            ],
        ),
        (0.5, [("Co(NO3)2·3H2O", 4.0 / 3.0), ("Co(NO3)2", 1.0 / 6.0)]),
    ] {
        let mut vessel = solution(&[("Co+2", 1.0), ("NO3-", 2.0)], 20.0);
        let water = SpeciesId::new("water");
        let there = water_g(&vessel) / WATER_MOLAR_MASS_G_PER_MOL;
        vessel.withdraw_phase(&water, Moles(there - 4.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new("Co(NO3)2"), Moles(dry_salt), Phase::Solid);
        crystallise(&mut vessel);
        for (solid, moles) in expected {
            let got = solid_moles(&vessel, solid);
            assert!((got - moles).abs() < 0.01, "{dry_salt} {solid}: {got}");
        }
    }
}

#[test]
fn a_hydrate_takes_its_water_along() {
    let mut vessel = solution(&[("Cu+2", 0.24), ("SO4-2", 0.24)], 30.0);
    let crystals = crystallise(&mut vessel);
    assert_eq!(crystals[0].solid.0, "chalcanthite");
    let grams = row_for("CuSO4").unwrap().dissolved_moles(&vessel) * 159.6;
    let water = water_g(&vessel);
    assert!(water < 99.0, "{water}");
    assert!(
        (grams / water - 0.2442).abs() < 1e-3,
        "{grams} g in {water} g"
    );
}

#[test]
fn iron_vitriol_and_soda_are_least_soluble_at_the_ends() {
    let grams = |celsius: f64| {
        row_for("FeSO4")
            .unwrap()
            .grams_per_kg_at(ZERO_CELSIUS_K + celsius)
    };
    assert!(grams(65.0) > grams(20.0) && grams(65.0) > grams(90.0));
}

/// The readings of copper(II) nitrate end at 80 C. International Critical
/// Tables vol. IV has 13.28 mol/kg at 100 C, which is not in the table.
#[test]
fn a_curve_runs_on_past_its_last_reading() {
    let row = row_for("Cu(NO3)2").unwrap();
    let moles = |celsius: f64| row.grams_per_kg_at(ZERO_CELSIUS_K + celsius) / row.dry_g_per_mol();
    assert!((moles(100.0) / 13.28 - 1.0).abs() < 0.1, "{}", moles(100.0));
    assert_eq!(moles(HOTTEST_C), moles(HOTTEST_C + 50.0));
}

/// Most of the phosphate of a trisodium phosphate solution can be hydrogen
/// phosphate and hydroxide, and the crystals take both back.
#[test]
fn a_salt_of_a_weak_acid_is_counted_with_what_water_made_of_it() {
    let mut vessel = solution(
        &[
            ("Na+", 0.6),
            ("PO4-3", 0.05),
            ("HPO4-2", 0.15),
            (species::BASE_EQUIVALENTS, 0.15),
        ],
        20.0,
    );
    let row = row_for("Na3PO4").unwrap();
    assert!((row.dissolved_moles(&vessel) - 0.2).abs() < 1e-9);
    // Hydrogen phosphate can find sodium for crystals of its own.
    let out: f64 = crystallise(&mut vessel).iter().map(|c| c.moles.0).sum();
    let of = |ion: &str| in_solution(&vessel, ion);
    assert!((of("PO4-3") + of("HPO4-2") + out - 0.2).abs() < 1e-9);
    let charge = of("Na+") - 3.0 * of("PO4-3") - 2.0 * of("HPO4-2");
    assert!((charge - of(species::BASE_EQUIVALENTS)).abs() < 1e-9);
    assert!(of("HPO4-2") < 0.15 && out > 0.05, "{out}");
}

/// Green vitriol loses its water in steps: seven, four, one, and takes it
/// up again. The other forms are gone, or as much of them is left as the
/// solution has room for.
#[test]
fn a_salt_goes_through_all_its_crystals() {
    let mut vessel = solution(&[("Fe+2", 0.1), ("SO4-2", 0.1)], 25.0);
    vessel.deposit(SpeciesId::new("FeSO4·7H2O"), Moles(1.0), Phase::Solid);
    for (celsius, lies_there) in [
        (50.0, "FeSO4·7H2O"),
        (60.0, "FeSO4·4H2O"),
        (80.0, "FeSO4·H2O"),
        (60.0, "FeSO4·4H2O"),
        (80.0, "FeSO4·H2O"),
        (25.0, "FeSO4·7H2O"),
    ] {
        vessel.temperature = Kelvin(ZERO_CELSIUS_K + celsius);
        crystallise(&mut vessel);
        for form in &row_for("FeSO4").unwrap().forms {
            let stays = undissolvable_moles(&vessel, &form.solid).unwrap() > 1e-2;
            let should = form.solid == lies_there;
            assert_eq!(stays, should, "{celsius}: {:?}", vessel.contents);
        }
    }
    let salt = dissolved_and_solid(&vessel, "FeSO4");
    assert!((salt - 1.1).abs() < 1e-9, "{salt}");
}

fn dissolved_and_solid(vessel: &Vessel, salt: &str) -> f64 {
    let row = row_for(salt).unwrap();
    let solids = row
        .forms
        .iter()
        .map(|form| solid_moles(vessel, &form.solid));
    row.dissolved_moles(vessel) + solids.sum::<f64>()
}

/// At 20 °C the table gives 2.88 mol MgSO4 per kg of water. Count
/// the water each crystal releases independently of the allocation.
#[test]
fn several_hydrates_share_one_saturation_limit() {
    for (initial, dry, mono, hexa, saturated) in [
        (0.0, 0.07, 0.08, 0.5, true),
        (0.1, 0.10, 0.12, 0.5, true),
        (0.1, 0.03, 0.04, 0.05, false),
    ] {
        let mut vessel = solution(&[("Mg+2", initial), ("SO4-2", initial)], 20.0);
        let solids = [("MgSO4·6H2O", hexa), ("MgSO4·H2O", mono), ("MgSO4", dry)];
        for (key, moles) in solids {
            vessel.deposit(SpeciesId::new(key), Moles(moles), Phase::Solid);
        }
        let [six, one, bare] = solids.map(|(key, moles)| {
            let stays = undissolvable_moles(&vessel, key).unwrap();
            assert!((0.0..=moles).contains(&stays));
            moles - stays
        });
        assert_eq!(bare, dry);
        let water_kg = 0.1 + (one + 6.0 * six) * WATER_MOLAR_MASS_G_PER_MOL / 1000.0;
        let molality = (initial + bare + one + six) / water_kg;
        if saturated {
            assert!((molality - 2.88).abs() < 1e-9, "{molality} mol/kg");
            if one < mono {
                assert_eq!(six, 0.0);
            }
        } else {
            assert_eq!((one, six), (mono, hexa));
            assert!(molality < 2.88);
        }
    }
}

/// At the transition the dry salt and the crystal lie in one solution.
/// Together they fill what room it has, once.
#[test]
fn both_forms_of_a_salt_share_one_room() {
    let with = |dry: f64| {
        let mut vessel = solution(&[("Li+", 2.9), ("Cl-", 2.9)], 98.2);
        vessel.deposit(SpeciesId::new("LiCl"), Moles(dry), Phase::Solid);
        vessel.deposit(SpeciesId::new("LiCl·H2O"), Moles(1.0), Phase::Solid);
        let goes =
            |key: &str| solid_moles(&vessel, key) - undissolvable_moles(&vessel, key).unwrap();
        (goes("LiCl"), goes("LiCl·H2O"))
    };
    let (none, all) = with(0.0);
    assert!(none == 0.0 && all > 0.1, "{all}");
    let (dry, rest) = with(0.05);
    assert!((dry - 0.05).abs() < 1e-9 && rest > 0.0 && rest < all);
    let (dry, rest) = with(1.0);
    assert!(dry > 0.05 && dry < all && rest == 0.0, "{dry} {rest}");
}

/// A hydrate in a solution warmer than its melting point becomes the dry
/// salt and sets its water free, once and with nothing lost; right above
/// the melting point only a share of it does.
#[test]
fn a_wet_hydrate_gives_up_its_water_where_it_would_melt() {
    let at = |celsius: f64| {
        let mut vessel = solution(&[("Li+", 0.1), ("Cl-", 0.1)], celsius);
        vessel.deposit(SpeciesId::new("LiCl·H2O"), Moles(1.0), Phase::Solid);
        crystallise(&mut vessel);
        let [wet, dry] = ["LiCl·H2O", "LiCl"].map(|key| solid_moles(&vessel, key));
        (vessel, wet, dry)
    };
    let (mut hot, wet, dry) = at(110.0);
    assert!(wet < 1e-9 && (dry - 1.0).abs() < 1e-9, "{wet} {dry}");
    assert!((water_g(&hot) - 100.0 - WATER_MOLAR_MASS_G_PER_MOL).abs() < 1e-6);
    assert!(crystallise(&mut hot).is_empty());

    let (_, wet, dry) = at(98.25);
    assert!((dry - 0.5).abs() < 0.02, "{wet} {dry}");

    let (_, wet, dry) = at(97.9);
    assert!(wet == 1.0 && dry == 0.0, "{wet} {dry}");
}

/// Cobalt vitriol goes over at 40.7 C. Hotter, the crystal with six waters
/// comes out; colder, that one turns into the vitriol; and right at the
/// transition part of it is out.
#[test]
fn a_hydrate_comes_out_only_below_its_melting_point() {
    let ions = [("Co+2", 0.6), ("SO4-2", 0.6)];
    let mut hot = solution(&ions, 70.0);
    let crystals = crystallise(&mut hot);
    assert_eq!(crystals.len(), 1);
    assert_eq!(crystals[0].solid.0, "CoSO4·6H2O");

    hot.temperature = Kelvin(ZERO_CELSIUS_K + 20.0);
    let turned = crystallise(&mut hot);
    let drier = solid_moles(&hot, "CoSO4·6H2O");
    assert!(drier < 1e-9, "{:?}", hot.contents);
    assert!(turned[0].moles.0 < 0.0, "{turned:?}");
    let vitriol = turned.iter().find(|c| c.solid.0 == "CoSO4·7H2O").unwrap();
    let left = row_for("CoSO4").unwrap().dissolved_moles(&hot);
    assert!((vitriol.moles.0 + left - 0.6).abs() < 1e-9);

    let out = |below: f64| {
        let mut vessel = solution(&ions, 0.0);
        vessel.temperature = Kelvin(ZERO_CELSIUS_K + 40.7 - below);
        crystallise(&mut vessel)
            .iter()
            .map(|c| c.moles.0)
            .sum::<f64>()
    };
    assert!(out(0.1) > 0.0 && out(0.1) < 0.3 * out(1.0));
}

#[test]
fn a_dilute_solution_and_dry_salts_are_left_alone() {
    let mut dilute = solution(&[("K+", 0.01), ("ClO3-", 0.01)], 25.0);
    assert!(crystallise(&mut dilute).is_empty());
    let mut dry = Vessel::new(VesselId(0), "beaker");
    dry.deposit(SpeciesId::new("KClO3"), Moles(0.1), Phase::Solid);
    assert!(crystallise(&mut dry).is_empty());
}

/// What the last heat of a boil leaves: 47 mol/kg of charge, which no
/// water holds.
#[test]
fn the_curves_take_the_salt_out_of_a_solution_that_cannot_be() {
    for (salt, ion, crystal) in [("Na2SO4", "SO4-2", "Na2SO4"), ("Na2CO3", "CO3-2", "Na2CO3")] {
        let mut vessel = Vessel::new(crate::VesselId(0), "last drop");
        vessel.temperature = Kelvin(379.0);
        vessel.deposit(SpeciesId::new("water"), Moles(0.0035), Phase::Liquid);
        vessel.deposit(SpeciesId::new("Na+"), Moles(0.003), Phase::Aqueous);
        vessel.deposit(SpeciesId::new(ion), Moles(0.0015), Phase::Aqueous);
        let out = crystallise_by_the_curves(&mut vessel);
        assert_eq!(out.len(), 1, "{salt}: {out:?}");
        assert_eq!(out[0].solid.0, crystal);
        assert!(out[0].moles.0 > 0.0012, "{salt}: {out:?}");
    }
}

#[test]
fn a_fully_dissolved_seed_cannot_set_the_saturation_limit() {
    let hot = solution(&[("Na+", 1.1), ("CH3COO-", 1.1)], 77.0);
    let mut changed = Vec::new();
    book(&mut changed, SpeciesId::new("NaCH3COO·3H2O"), -0.0007);
    book(&mut changed, SpeciesId::new("NaOAc"), 0.0007);
    let mut limits = Limits::default();
    assert!(!limits.correct(&hot, &changed));
    assert_eq!(limits, Limits::default());
}

#[test]
fn thiosulfate_waits_for_a_seed() {
    let ions = [("Na+", 1.4), ("S2O3-2", 0.7)];
    let mut clear = solution(&ions, 20.0);
    assert!(crystallise(&mut clear).is_empty());
    clear.deposit(SpeciesId::new("Na2S2O3·5H2O"), Moles(1e-4), Phase::Solid);
    assert!(crystallise(&mut clear)[0].moles.0 > 0.1);
}
