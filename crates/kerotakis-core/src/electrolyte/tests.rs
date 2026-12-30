use super::*;

use crate::{Moles, SpeciesId, VesselId};

fn vessel(ions: &[(&str, f64)], water: f64) -> Vessel {
    let mut vessel = Vessel::new(VesselId(1), "beaker");
    vessel.deposit(SpeciesId::new("water"), Moles(water), Phase::Liquid);
    for (key, moles) in ions {
        vessel.deposit(SpeciesId::new(key), Moles(*moles), Phase::Aqueous);
    }
    vessel
}

fn solution(ions: &[(&str, f64)], water: f64) -> Solutes {
    Solutes::of(&vessel(ions, water)).expect("a solution")
}

fn boil_c(solutes: &Solutes) -> f64 {
    let reading = solutes.boiling_activity(solutes.water()).expect("covered");
    crate::states::boiling_point_from_activity(reading.ln_water_activity.exp()) - 273.15
}

#[test]
fn every_row_is_ordered_named_and_physical() {
    let mut known: Vec<&str> = sources().iter().map(|s| s.id.as_str()).collect();
    // Over a volatile acid the water's activity is read off its vapour.
    known.extend(
        crate::acid_vapour::acids()
            .iter()
            .map(|a| a.source.as_str()),
    );
    let t = tables();
    let cool = t.cool.iter().map(|(_, pair)| pair);
    let rows = t
        .lowering
        .iter()
        .chain(cool)
        .chain(&t.heat)
        .chain(&t.capacity);
    for pair in rows.chain(&t.volume) {
        assert!(known.contains(&pair.source.as_str()), "{}", pair.formula);
        assert!(charge_of(&pair.cation) > 0.0 && charge_of(&pair.anion) < 0.0);
        assert!(
            pair.points.windows(2).all(|w| w[0].0 < w[1].0),
            "{} is not ascending",
            pair.formula
        );
    }
    for row in &t.acids {
        assert!(t.sources.iter().any(|s| s.id == row.source));
        assert!(row.a.len() == row.mass_percent.len() && row.b.len() == row.a.len());
        assert!(row.mass_percent.windows(2).all(|w| w[0] < w[1]));
        // Stronger acid holds its water faster, cold and hot.
        for t_k in [283.15, 298.15, 373.15] {
            let p: Vec<f64> = (0..row.a.len())
                .map(|i| row.a[i] - row.b[i] / t_k)
                .collect();
            assert!(p.windows(2).all(|w| w[1] < w[0]), "{t_k}: {p:?}");
        }
    }
    for row in &t.molecules {
        assert!(known.contains(&row.source.as_str()), "{}", row.key);
        assert!(
            row.points.windows(2).all(|w| w[0].0 < w[1].0),
            "{}",
            row.key
        );
    }
    for pair in &t.capacity {
        // The acetates, with a methyl group each, hold the most: to 190.
        let sane = |cp: f64| cp.is_finite() && cp.abs() < 200.0;
        assert!(pair.points.iter().all(|p| sane(p.1)), "{}", pair.formula);
    }
    for pair in &t.volume {
        // Less than nothing only where a small ion pulls the water in.
        let sane = |ml: f64| ml.is_finite() && (-5.0..55.0).contains(&ml);
        assert!(pair.points.iter().all(|p| sane(p.1)), "{}", pair.formula);
    }
    for pair in &t.lowering {
        assert!(pair.points.iter().all(|p| p.1 > 0.0), "{}", pair.formula);
        // More salt never lets the water boil sooner.
        let whole: Vec<f64> = pair.points.iter().map(|p| p.0 * p.1).collect();
        assert!(whole.windows(2).all(|w| w[0] < w[1]), "{}", pair.formula);
    }
    for (list, what) in [
        (&t.lowering, "boiling"),
        (&t.heat, "heat"),
        (&t.capacity, "heat capacity"),
        (&t.volume, "density"),
    ] {
        let mut seen = std::collections::BTreeSet::new();
        for pair in list {
            assert!(
                seen.insert((&pair.cation, &pair.anion)),
                "{what} {} twice",
                pair.formula
            );
        }
    }
}

#[test]
fn a_measured_row_reads_back_its_own_temperature() {
    // 40.7 g of salt in 100 g of water boils 8.8 K high (Gerlach).
    let n = 40.7 / 58.44;
    let brine = solution(&[("Na+", n), ("Cl-", n)], 100.0 / WATER_G);
    assert!((boil_c(&brine) - 108.8).abs() < 0.05, "{}", boil_c(&brine));
    // Half sulfuric acid by weight boils at 123 C.
    let n = 50.0 / 98.08;
    let acid = solution(&[("H+", 2.0 * n), ("SO4-2", n)], 50.0 / WATER_G);
    assert!((boil_c(&acid) - 123.0).abs() < 0.1, "{}", boil_c(&acid));
}

#[test]
fn a_syrup_boils_where_it_was_measured() {
    // 400 g of sugar in 100 g of water: 9.44 K up.
    let mut syrup = Vessel::new(VesselId(1), "beaker");
    syrup.deposit(
        SpeciesId::new("water"),
        Moles(100.0 / WATER_G),
        Phase::Liquid,
    );
    syrup.deposit(
        SpeciesId::new("sucrose"),
        Moles(400.0 / 342.297),
        Phase::Aqueous,
    );
    let syrup = Solutes::of(&syrup).expect("measured");
    assert!(!syrup.has_ions());
    assert_eq!(syrup.heat_capacity_j_per_k(syrup.water()), 0.0);
    assert!((boil_c(&syrup) - 109.44).abs() < 0.02, "{}", boil_c(&syrup));
}

/// Half its weight of caustic soda: the solution takes 3.27 J to warm a
/// gram by a kelvin, water alone would leave it at 2.09.
#[test]
fn warming_a_lye_costs_what_was_measured() {
    let n = 1.0;
    let lye = solution(&[("Na+", n), ("OH-", n)], 2.5);
    let grams = 40.0 + 2.5 * WATER_G;
    let whole = 2.5 * WATER_G * 4.182 + lye.heat_capacity_j_per_k(lye.water());
    assert!((whole / grams - 3.275).abs() < 0.003, "{}", whole / grams);
    // From a printed equation: 45 % ammonium nitrate, 2.451 J/(g K).
    let n = 45.0 / 80.043;
    let water = 55.0 / WATER_G;
    let pack = solution(&[("NH4+", n), ("NO3-", n)], water);
    let whole = 55.0 * 4.179 + pack.heat_capacity_j_per_k(water);
    assert!((whole / 100.0 - 2.451).abs() < 0.01, "{}", whole / 100.0);
    // A little salt makes water cheaper to warm.
    let brine = solution(&[("Na+", 0.5), ("Cl-", 0.5)], 55.508);
    assert!(brine.heat_capacity_j_per_k(brine.water()) < 0.0);
}

/// Whatever is said of the single ions, a strong solution weighs what was
/// weighed: 40 % potash 1.417 g/mL at 15 C.
#[test]
fn a_strong_solution_takes_the_room_that_was_measured() {
    let n = 40.0 / 138.205;
    let water = 60.0 / WATER_G;
    let salt = [("K+", 2.0 * n), ("CO3-2", n)];
    let ions = |ion: &str| if ion == "K+" { 9.0 } else { -4.0 };
    let taken = 14.0 * n + volume_beyond_ions_ml(&vessel(&salt, water), ions);
    let density = 100.0 / (60.0 / 0.99910 + taken);
    assert!((density - 1.417).abs() < 1e-3, "{density}");
    // A thin one is left to its ions.
    let beyond = volume_beyond_ions_ml(&vessel(&salt, 1e5 * water), ions);
    assert!(beyond.abs() < 1e-3, "{beyond}");
    assert!(
        solution(&salt, water).weighed("K+")
            && !solution(&[("K+", 1.0), ("F-", 1.0)], 50.0).weighed("F-")
    );
}

#[test]
fn stronger_lye_is_always_more_alkaline() {
    for cation in ["Na+", "K+"] {
        let mut last = 0.0;
        for e in [7.0, 8.0, 10.0, 12.0, 14.0, 16.0] {
            let rise = alkali_ph_rise(cation, 6.0, e, 298.15).expect("measured");
            assert!(rise > last, "{cation} {e}: {rise} after {last}");
            last = rise;
        }
        assert!((1.5..2.5).contains(&last), "{cation}: {last}");
    }
    // Lithium hydroxide was not measured this strong, nor caustic soda.
    assert_eq!(alkali_ph_rise("Li+", 4.0, 5.0, 298.15), None);
    assert_eq!(alkali_ph_rise("Na+", 6.0, 20.0, 298.15), None);
    assert_eq!(alkali_ph_rise("Na+", 6.0, 8.0, 380.0), None);
}

#[test]
fn a_mixture_lies_between_its_salts_and_ignores_the_order() {
    let water = 55.508;
    let one = boil_c(&solution(&[("Na+", 4.0), ("Cl-", 4.0)], water));
    let other = boil_c(&solution(&[("K+", 4.0), ("Cl-", 4.0)], water));
    let ab = [("Na+", 2.0), ("K+", 2.0), ("Cl-", 4.0)];
    let ba = [("Cl-", 4.0), ("K+", 2.0), ("Na+", 2.0)];
    let mixed = boil_c(&solution(&ab, water));
    assert!((mixed - boil_c(&solution(&ba, water))).abs() < 1e-9);
    assert!(mixed > one.min(other) && mixed < one.max(other));
}

#[test]
fn dilution_heat_is_the_table_and_vanishes_with_dilution() {
    // Sulfuric acid in 5 moles of water: -207.78 against -216.90 kcal.
    let acid = solution(&[("H+", 2.0), ("SO4-2", 1.0)], 5.0);
    let held = acid.relative_enthalpy_j(5.0);
    assert!((held - 9.12 * J_PER_KCAL).abs() < 60.0, "{held}");
    assert!((stock_enthalpy_j("H2SO4", 1.0, 5.0) - held).abs() < 1e-6);
    assert!(acid.relative_enthalpy_j(1e9) < 0.02 * held);
    // Twice as much of the same solution holds twice the heat.
    let twice = solution(&[("H+", 4.0), ("SO4-2", 2.0)], 10.0);
    assert!((twice.relative_enthalpy_j(10.0) - 2.0 * held).abs() < 1e-6);
}

#[test]
fn weak_acids_and_ammonia_are_not_read_as_ions() {
    let vinegar = solution(&[("H+", 1.0), ("CH3COO-", 1.0)], 55.508);
    assert_eq!(vinegar.relative_enthalpy_j(55.508), 0.0);
    assert!(vinegar.boiling_activity(55.508).is_none());
    let ammonia = solution(&[("NH4+", 1.0), ("OH-", 1.0)], 55.508);
    assert_eq!(ammonia.relative_enthalpy_j(55.508), 0.0);
}

#[test]
fn an_unmeasured_salt_is_not_answered() {
    let chromium = solution(&[("Cr+3", 1.0), ("Cl-", 3.0)], 55.508);
    assert!(chromium.boiling_activity(55.508).is_none());
    assert_eq!(chromium.relative_enthalpy_j(55.508), 0.0);
    // Copper sulfate has a heat of dilution, but no boiling point.
    let copper = solution(&[("Cu+2", 1.0), ("SO4-2", 1.0)], 55.508);
    assert!(copper.boiling_activity(55.508).is_none());
    let held = 4184.0 * (201.51 - 200.0);
    assert!((copper.relative_enthalpy_j(55.508) - held).abs() < 0.02 * held);
}

/// Potash was measured, potassium bicarbonate was not.
#[test]
fn measured_pairs_speak_for_the_rest_as_their_share_grows() {
    let lean = |carbonate: f64| {
        let ions = [
            ("K+", 1.0),
            ("CO3-2", carbonate / 2.0),
            ("HCO3-", 1.0 - carbonate),
        ];
        let mixed = solution(&ions, 5.0);
        assert_eq!(mixed.boiling_activity(5.0).is_some(), carbonate >= 0.9);
        mixed.boiling_lean(5.0)
    };
    assert!(lean(0.3).is_none());
    let (half, share) = lean(0.5).unwrap();
    assert!(!half.measured && (share - 0.5).abs() < 1e-9, "{share}");
    assert_eq!(lean(0.7).unwrap().1, 1.0);
    let (whole, share) = lean(1.0).unwrap();
    assert!(whole.measured && share == 1.0);
    assert!((half.ln_water_activity - whole.ln_water_activity).abs() < 1e-9);
}

#[test]
fn far_past_the_last_measurement_the_reading_is_held_and_says_so() {
    let brine = solution(&[("K+", 1.0), ("Cl-", 1.0)], 1.0);
    let near = brine.boiling_activity(1.0).unwrap();
    let far = brine.boiling_activity(1e-6).unwrap();
    assert!(!near.measured && !far.measured);
    assert!(far.ln_water_activity.is_finite());
    assert!((near.ln_water_activity - far.ln_water_activity).abs() < 1e-9);
}
