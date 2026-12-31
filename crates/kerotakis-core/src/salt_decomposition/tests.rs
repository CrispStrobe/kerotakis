use super::*;
use crate::units::Kelvin;
use crate::VesselId;

#[test]
fn every_thermal_decomposition_row_balances() {
    for row in ROWS {
        assert!(row_balances(row), "{} does not balance", row.salt);
    }
    // The nitrate table is held to the same rule through the same
    // function, so both tables answer to one assertion.
    for row in crate::nitrate_decomposition::ONSETS {
        let d = crate::nitrate_decomposition::decomposition(row.nitrate)
            .unwrap_or_else(|| panic!("{} has no decomposition", row.nitrate));
        let salt = formula_of(row.nitrate).unwrap();
        assert!(
            crate::nitrate_decomposition::balances(&d, salt),
            "{} does not balance",
            row.nitrate
        );
    }
}

#[test]
fn balance_catches_a_lost_oxygen() {
    // The 2026-12-01 bug, as an equation: CuSO4 -> CuO + SO2.
    assert!(!balanced(&[("CuSO4", 1.0)], &[("CuO", 1.0), ("SO2", 1.0)]));
    assert!(balanced(
        &[("CuSO4", 1.0)],
        &[("CuO", 1.0), ("SO2", 1.0), ("O2", 0.5)]
    ));
    assert!(balanced(&[("KClO3", 2.0)], &[("KCl", 2.0), ("O2", 3.0)]));
    assert!(!balanced(&[("KClO3", 1.0)], &[("KCl", 1.0), ("O2", 1.0)]));
}

/// The heat written in a row is the one the formation enthalpies give,
/// wherever the registry knows them all.
#[test]
fn each_heat_agrees_with_the_formation_enthalpies() {
    let of = |key: &str, phase| match (key, phase) {
        ("water", Phase::Gas) => Some(crate::formation::STEAM_ENTHALPY_KJ),
        ("O2", Phase::Gas) => Some(0.0),
        _ => crate::formation::enthalpy_kj(key, phase),
    };
    let mut checked = Vec::new();
    for row in ROWS {
        let sum = |side: &[(&str, f64)], phase| {
            side.iter()
                .map(|(key, n)| Some(n * of(key, phase)?))
                .sum::<Option<f64>>()
        };
        let (Some(salt), Some(left), Some(gas)) = (
            of(row.salt, Phase::Solid),
            sum(row.residues, Phase::Solid),
            sum(row.gases, Phase::Gas),
        ) else {
            continue;
        };
        let heat = (left + gas - salt) * 1000.0;
        assert!(
            (heat - row.heat_j_per_mol).abs() < 1500.0,
            "{}: {heat} against {}",
            row.salt,
            row.heat_j_per_mol
        );
        checked.push(row.salt);
    }
    for salt in ["KHSO4", "NaHSO4", "K2S2O8", "SrCO3"] {
        assert!(checked.contains(&salt), "{salt} not checked: {checked:?}");
    }
}

#[test]
fn persulfate_leaves_pyrosulfate_and_then_sulfate() {
    let mut v = hot("K2S2O8", 0.01, 400.0);
    assert!(apply(&mut v, &mut Vec::new()));
    assert!((v.moles_of(&SpeciesId::new("K2S2O7")).0 - 0.01).abs() < 1e-12);
    assert!(!fires(&v), "the pyrosulfate stays at {}", v.temperature.0);
    v.temperature = Kelvin(1000.0);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!(v.moles_of(&SpeciesId::new("K2SO4")).0 > 0.0);
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "SO3")));
}

#[test]
fn equations_read_as_written() {
    assert_eq!(equation(&ROWS[0]), "2 CuSO₄ →Δ 2 CuO + 2 SO₂↑ + O₂↑");
    assert_eq!(equation(&ROWS[1]), "2 KClO₃ →Δ 2 KCl + 3 O₂↑");
    assert_eq!(
        equation(row_for("(NH4)2CO3").unwrap()),
        "(NH₄)₂CO₃ →Δ 2 NH₃↑ + H₂O↑ + CO₂↑"
    );
}

fn hot(key: &str, moles: f64, t: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "crucible");
    v.deposit(SpeciesId::new(key), Moles(moles), Phase::Solid);
    v.temperature = Kelvin(t);
    v
}

fn element_total(v: &Vessel, events: &[Event], el: &str) -> f64 {
    let mut total = 0.0;
    for p in &v.contents {
        if let Some(c) = counts(&p.species.0) {
            total += c.get(el).copied().unwrap_or(0.0) * p.moles.0;
        }
    }
    for e in events {
        if let Event::GasEvolved { species, moles, .. } = e {
            total += counts(&species.0).unwrap().get(el).copied().unwrap_or(0.0) * moles.0;
        }
    }
    total
}

#[test]
fn dry_copper_hydroxide_pays_for_one_steam_per_oxide() {
    let below = hot("Cu(OH)2", 0.01, 429.0);
    assert!(!fires(&below));
    let mut wet = hot("Cu(OH)2", 0.01, 500.0);
    wet.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
    assert!(!fires(&wet));
    for start in [433.0, 550.0] {
        let mut v = hot("Cu(OH)2", 0.01, start);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events));
        let oxide = v.moles_of(&SpeciesId::new("CuO")).0;
        assert!(oxide > 0.0 && v.temperature.0 < start);
        if start == 433.0 {
            assert!(oxide < 0.01);
        } else {
            assert!((oxide - 0.01).abs() < 1e-12);
        }
        let steam: f64 = events
            .iter()
            .filter_map(Event::left_as_gas)
            .filter(|(_, key, _)| key.0 == "water")
            .map(|(_, _, amount)| amount.0)
            .sum();
        assert!((steam - oxide).abs() < 1e-12);
        for (el, initial) in [("Cu", 0.01), ("H", 0.02), ("O", 0.02)] {
            assert!((element_total(&v, &events, el) - initial).abs() < 1e-12);
        }
    }
}

#[test]
fn copper_sulfate_above_its_onset_keeps_every_oxygen() {
    let mut v = hot("CuSO4", 0.01, 1300.0);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    let cuo = v.moles_of(&SpeciesId::new("CuO")).0;
    assert!(cuo > 0.0 && cuo <= 0.01, "{cuo}");
    for el in ["Cu", "S"] {
        let after = element_total(&v, &events, el);
        assert!((after - 0.01).abs() < 1e-12, "{el}: {after}");
    }
    let o = element_total(&v, &events, "O");
    assert!((o - 0.04).abs() < 1e-12, "O: {o}");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::GasEvolved { species, .. } if species.0 == "O2")));
    // Endothermic: the reaction heat comes out of the vessel. The
    // extent is priced with the heat capacity before the reaction, so
    // the end point can sit a little either side of the onset once
    // CuO has replaced CuSO4; the claim tested is only that it cooled.
    let t = v.temperature.0;
    assert!(t < 1300.0 && t > 298.15, "{t}");
    assert!(events
        .iter()
        .any(|e| matches!(e, Event::TemperatureChanged { .. })));
}

#[test]
fn copper_sulfate_below_its_onset_is_left_alone() {
    let mut v = hot("CuSO4", 0.01, 800.0);
    let mut events = Vec::new();
    assert!(!fires(&v));
    assert!(!apply(&mut v, &mut events));
    assert!(events.is_empty());
    assert_eq!(v.moles_of(&SpeciesId::new("CuSO4")).0, 0.01);
}

#[test]
fn wet_copper_sulfate_belongs_to_the_aqueous_engine() {
    let mut v = hot("CuSO4", 0.01, 1300.0);
    v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
    assert!(!fires(&v));
}

#[test]
fn manganese_dioxide_lowers_the_chlorate_onset() {
    // 400 °C: above the catalysed 350 °C, below the uncatalysed 480 °C.
    let t = 673.15;
    let bare = hot("KClO3", 0.01, t);
    assert!(!fires(&bare), "KClO3 alone at 400 °C");
    let mut with = hot("KClO3", 0.01, t);
    with.deposit(SpeciesId::new("MnO2"), Moles(0.001), Phase::Solid);
    assert!(fires(&with));
    let mut events = Vec::new();
    assert!(apply(&mut with, &mut events));
    // Exothermic: all of it goes, and the catalyst is untouched.
    assert!(with.moles_of(&SpeciesId::new("KClO3")).0 < 1e-15);
    assert!((with.moles_of(&SpeciesId::new("KCl")).0 - 0.01).abs() < 1e-12);
    assert!((with.moles_of(&SpeciesId::new("MnO2")).0 - 0.001).abs() < 1e-15);
    let o2: f64 = events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "O2" => Some(moles.0),
            Event::GasContained { species, moles, .. } if species.0 == "O2" => Some(moles.0),
            _ => None,
        })
        .sum();
    assert!((o2 - 0.015).abs() < 1e-12, "{o2}");
    assert!(with.temperature.0 > t, "the decomposition releases heat");
}

#[test]
fn chlorate_alone_decomposes_above_480_c() {
    let mut v = hot("KClO3", 0.01, 773.15);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!((v.moles_of(&SpeciesId::new("KCl")).0 - 0.01).abs() < 1e-12);
}

#[test]
fn silver_oxide_above_350_c_leaves_silver_and_oxygen() {
    // Sweep-D: the cited onset is 350 °C; 900 K is above it.
    let mut v = hot("Ag2O", 0.01, 900.0);
    let mut events = Vec::new();
    assert!(fires(&v));
    assert!(apply(&mut v, &mut events));
    let ag = v.moles_of(&SpeciesId::new("Ag")).0;
    let left = v.moles_of(&SpeciesId::new("Ag2O")).0;
    assert!(ag > 0.0, "silver formed");
    assert!((ag + 2.0 * left - 0.02).abs() < 1e-12, "Ag conserved");
    let o = element_total(&v, &events, "O");
    assert!((o - 0.01).abs() < 1e-12, "O: {o}");
    // Endothermic: the heat comes out of the vessel.
    assert!(v.temperature.0 < 900.0);
}

#[test]
fn silver_oxide_below_its_onset_is_left_alone() {
    let v = hot("Ag2O", 0.01, 573.15);
    assert!(!fires(&v));
}

#[test]
fn residual_permanganate_without_the_thermal_pass_gets_the_fallback() {
    // Deliberately skip the separate thermal pass to exercise the fallback.
    let v = hot("KMnO4", 0.01, 900.0);
    let events = unsourced_decompositions(&v);
    assert_eq!(events.len(), 1, "{events:?}");
    let cold = hot("KMnO4", 0.01, 400.0);
    assert!(unsourced_decompositions(&cold).is_empty());
}

#[test]
fn a_salt_with_a_route_is_never_said_to_be_unmodelled() {
    // CuSO4 has a row; NaHCO3 has a curated thermal row.
    assert!(unsourced_decompositions(&hot("CuSO4", 0.01, 1200.0)).is_empty());
    assert!(unsourced_decompositions(&hot("NaHCO3", 0.01, 360.0)).is_empty());
}
