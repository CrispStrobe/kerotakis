use super::*;

fn acid(vessel: &Vessel) -> f64 {
    neat(vessel, ACID)
}
use crate::units::Kelvin;
use crate::VesselId;
use std::collections::BTreeMap;

fn beaker() -> Vessel {
    Vessel::new(VesselId(0), "beaker")
}

fn noted(events: &[Event], key: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(e, Event::NotYetModeled { reason: Some(r), .. } if r.key == key))
}

fn element_total(v: &Vessel, el: &str) -> f64 {
    v.contents
        .iter()
        .map(|p| {
            let formula = crate::species::lookup_key(&p.species.0)
                .map(|d| d.formula)
                .unwrap_or_else(|| panic!("{}", p.species.0));
            p.moles.0
                * crate::stoich::parse_formula(formula)
                    .unwrap()
                    .counts
                    .get(el)
                    .copied()
                    .unwrap_or(0.0)
        })
        .sum()
}

#[test]
fn concentrated_acid_chars_sugar_until_its_own_water_dilutes_it() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("sucrose"), Moles(0.005), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.0375), Phase::Liquid);
    let before = ["C", "H", "O", "S"].map(|e| element_total(&v, e));
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    // 0.0375 mol acid takes at most 0.0375 mol water before water is half
    // the liquid: 0.0375 / 11 of sucrose chars, the rest is left.
    let charred = 0.0375 / 11.0;
    assert!((phase_moles(&v, "C", &[Phase::Solid]) - 12.0 * charred).abs() < 1e-12);
    assert!((phase_moles(&v, "sucrose", &[Phase::Solid]) - (0.005 - charred)).abs() < 1e-12);
    assert!(noted(
        &events,
        "not-modeled.concentrated-sulfuric-qualitative"
    ));
    let after = ["C", "H", "O", "S"].map(|e| element_total(&v, e));
    for (b, a) in before.iter().zip(after) {
        assert!((b - a).abs() < 1e-12, "{before:?} {after:?}");
    }
    // Now diluted to the boundary: nothing more fires.
    assert!(!fires(&v));
}

#[test]
fn dilute_acid_neither_chars_nor_releases_hydrogen_chloride() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
    v.deposit(SpeciesId::new("sucrose"), Moles(0.005), Phase::Solid);
    v.deposit(SpeciesId::new("NaCl"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.02), Phase::Liquid);
    v.temperature = Kelvin(380.0);
    v.deposit(SpeciesId::new("Cu"), Moles(0.01), Phase::Solid);
    assert!(!fires(&v));
}

#[test]
fn salt_and_concentrated_acid_give_hydrogen_chloride() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("NaCl"), Moles(0.05), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.03), Phase::Liquid);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    let hcl: f64 = events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "HCl" => moles.0,
            _ => 0.0,
        })
        .sum();
    assert!((hcl - 0.03).abs() < 1e-12);
    assert!((phase_moles(&v, "NaHSO4", &[Phase::Solid]) - 0.03).abs() < 1e-12);
    assert!((phase_moles(&v, "NaCl", &[Phase::Solid]) - 0.02).abs() < 1e-12);
}

#[test]
fn copper_needs_hot_acid_and_gives_sulfur_dioxide() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("Cu"), Moles(0.005), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    assert!(!fires(&v), "cold concentrated acid leaves copper");
    v.temperature = Kelvin(420.0);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!(phase_moles(&v, "Cu", &[Phase::Solid]) < 1e-12);
    assert!((phase_moles(&v, "CuSO4", &[Phase::Solid]) - 0.005).abs() < 1e-12);
    let so2: f64 = events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "SO2" => moles.0,
            _ => 0.0,
        })
        .sum();
    assert!((so2 - 0.005).abs() < 1e-12);
    assert!((acid(&v) - 0.04).abs() < 1e-12);
}

#[test]
fn hot_acid_oxidises_carbon_and_sulfur_but_not_graphite() {
    for (key, so2) in [("C", 2.0), ("activated_charcoal", 2.0), ("S", 3.0)] {
        let mut v = beaker();
        v.deposit(SpeciesId::new(key), Moles(0.002), Phase::Solid);
        v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
        v.temperature = Kelvin(420.0);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events), "{key}");
        let made: f64 = events
            .iter()
            .map(|e| match e {
                Event::GasEvolved { species, moles, .. } if species.0 == "SO2" => moles.0,
                _ => 0.0,
            })
            .sum();
        assert!((made - so2 * 0.002).abs() < 1e-12, "{key}: {made}");
    }
    let mut v = beaker();
    v.deposit(SpeciesId::new("graphite"), Moles(0.002), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    v.temperature = Kelvin(420.0);
    assert!(!fires(&v));
}

#[test]
fn peroxide_oxidises_dissolved_hydrogen_sulfide_to_sulfur() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("water"), Moles(0.55), Phase::Liquid);
    v.deposit(SpeciesId::new("H2S(aq)"), Moles(0.001), Phase::Aqueous);
    v.deposit(SpeciesId::new("H2O2"), Moles(0.005), Phase::Liquid);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!((phase_moles(&v, "S", &[Phase::Solid]) - 0.001).abs() < 1e-12);
    assert!((phase_moles(&v, "H2O2", &[Phase::Liquid]) - 0.004).abs() < 1e-12);
    assert!(noted(&events, "not-modeled.sulfide-peroxide-qualitative"));
    // No peroxide, no sulfur.
    let mut v = beaker();
    v.deposit(SpeciesId::new("water"), Moles(0.55), Phase::Liquid);
    v.deposit(SpeciesId::new("H2S(aq)"), Moles(0.001), Phase::Aqueous);
    assert!(!fires(&v));
}

// ── generic rows ─────────────────────────────────────────────────

fn gas(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
            _ => 0.0,
        })
        .sum()
}

fn equations(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::ReactionOccurred { equation, .. } => Some(equation.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn carbohydrates_are_a_formula_class_not_a_name_list() {
    let class = |f: &str| carbohydrate_class(&crate::stoich::parse_formula(f).unwrap());
    assert_eq!(class("C12H22O11"), Some((12.0, 11.0)));
    assert_eq!(class("C6H12O6"), Some((6.0, 6.0)));
    assert_eq!(class("C6H10O5"), Some((6.0, 5.0)));
    assert_eq!(class("C5H10O5"), Some((5.0, 5.0)));
    // Acetic and lactic acid and formaldehyde are Cn(H2O)n but not sugars.
    assert_eq!(class("C2H4O2"), None);
    assert_eq!(class("C3H6O3"), None);
    assert_eq!(class("CH2O"), None);
    // Not Cn(H2O)m at all.
    assert_eq!(class("C6H8O7"), None);
    assert_eq!(class("C6H8O6"), None);
}

#[test]
fn every_registry_carbohydrate_chars_and_acids_do_not() {
    for key in ["fructose", "starch", "cellulose", "maltose"] {
        let mut v = beaker();
        v.deposit(SpeciesId::new(key), Moles(0.001), Phase::Solid);
        v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events), "{key}");
        assert!(phase_moles(&v, "C", &[Phase::Solid]) > 0.0, "{key}");
    }
    for key in ["lactic_acid", "CH3COOH", "citric_acid"] {
        let mut v = beaker();
        v.deposit(SpeciesId::new(key), Moles(0.001), Phase::Solid);
        v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
        assert!(!fires(&v), "{key} is not a carbohydrate");
    }
}

#[test]
fn concentrated_acid_sets_acetic_acid_free_from_sodium_acetate() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("NaOAc"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    let before = ["C", "H", "O", "S", "Na"].map(|e| element_total(&v, e));
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    // Below its boiling point the acid stays in the liquid.
    assert!((phase_moles(&v, "CH3COOH", &[Phase::Liquid]) - 0.01).abs() < 1e-12);
    assert!((phase_moles(&v, "NaHSO4", &[Phase::Solid]) - 0.01).abs() < 1e-12);
    assert!((acid(&v) - 0.04).abs() < 1e-12);
    assert!(equations(&events).contains(&"CH₃COONa + H₂SO₄ → NaHSO₄ + CH₃COOH".to_string()));
    let after = ["C", "H", "O", "S", "Na"].map(|e| element_total(&v, e));
    for (b, a) in before.iter().zip(after) {
        assert!((b - a).abs() < 1e-12, "{before:?} {after:?}");
    }
}

#[test]
fn a_divalent_chloride_gives_two_hydrogen_chloride_per_formula_unit() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("MgCl2"), Moles(0.004), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!((gas(&events, "HCl") - 0.008).abs() < 1e-12);
    assert!((phase_moles(&v, "MgSO4", &[Phase::Solid]) - 0.004).abs() < 1e-12);
    assert!(equations(&events).contains(&"MgCl₂ + H₂SO₄ → MgSO₄ + 2 HCl↑".to_string()));
}

#[test]
fn bromide_gives_hydrogen_bromide_with_a_typed_oxidation_note() {
    let mut v = beaker();
    v.deposit(SpeciesId::new("NaBr"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!((gas(&events, "HBr") - 0.01).abs() < 1e-12);
    assert!(noted(&events, "not-modeled.volatile-acid-partly-oxidised"));
}

#[test]
fn potassium_and_nitrate_salts_make_the_hydrogen_salt() {
    // KHSO4 and HNO3 joined the registry (2026-11-25): these rows were
    // dormant and now run to the salt.
    for (key, salt) in [
        ("KCl", "KHSO4"),
        ("KBr", "KHSO4"),
        ("KNO3", "KHSO4"),
        ("NaNO3", "NaHSO4"),
    ] {
        let mut v = beaker();
        v.deposit(SpeciesId::new(key), Moles(0.01), Phase::Solid);
        v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
        assert!(fires(&v), "{key}");
        assert!(
            !noted(
                &dormant_notes(&v),
                "not-modeled.acid-route-product-unregistered"
            ),
            "{key}"
        );
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events), "{key}");
        assert!(
            (phase_moles(&v, salt, &[Phase::Solid]) - 0.01).abs() < 1e-12,
            "{key}"
        );
        assert!(phase_moles(&v, key, &[Phase::Solid]) < 1e-12, "{key}");
    }
    // Nitric acid stays in the liquid below its boiling point.
    let mut v = beaker();
    v.deposit(SpeciesId::new("KNO3"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    let mut events = Vec::new();
    assert!(apply(&mut v, &mut events));
    assert!(
        (phase_moles(&v, "HNO3", &[Phase::Liquid, Phase::Aqueous, Phase::Gas]) - 0.01).abs()
            < 1e-12,
        "{events:?}"
    );
    // A salt whose sulfate the registry still lacks (anhydrous CaSO4;
    // gypsum is a different formula) stays and says so.
    let mut v = beaker();
    v.deposit(SpeciesId::new("CaCl2"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    assert!(!fires(&v));
    assert!(noted(
        &dormant_notes(&v),
        "not-modeled.acid-route-product-unregistered"
    ));
    // Iodide is oxidised, not displaced.
    let mut v = beaker();
    v.deposit(SpeciesId::new("KI"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.05), Phase::Liquid);
    assert!(!fires(&v));
    assert!(noted(
        &dormant_notes(&v),
        "not-modeled.volatile-acid-oxidised-instead"
    ));
    // Dilute acid: neither fires nor notes.
    let mut v = beaker();
    v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
    v.deposit(SpeciesId::new("NaOAc"), Moles(0.01), Phase::Solid);
    v.deposit(SpeciesId::new(ACID), Moles(0.02), Phase::Liquid);
    assert!(!fires(&v));
    assert!(dormant_notes(&v).is_empty());
}

#[test]
fn every_acid_oxidation_closes_atoms_and_charge() {
    let rows = acid_oxidations();
    assert!(rows.len() >= 6);
    for row in &rows {
        let mut el: BTreeMap<String, f64> = BTreeMap::new();
        let mut add = |key: &str, n: f64| {
            for (e, c) in formula_of(key).unwrap().counts {
                *el.entry(e).or_default() += n * c;
            }
        };
        add(row.reductant.key, -1.0);
        add(row.acid.acid, -row.acid_per);
        add("water", -row.water_in);
        // A dormant metal row has no salt to count; its anion and
        // cation are still balanced by construction.
        if row.missing.is_some() && matches!(row.reductant.oxidised, Oxidised::Cation { .. }) {
            continue;
        }
        for (k, n, _) in &row.products {
            add(k, *n);
        }
        assert!(
            el.values().all(|v| v.abs() < 1e-9),
            "{}: {el:?}",
            oxidation_equation(row)
        );
    }
}

#[test]
fn acid_oxidation_equations_are_built_from_the_halves() {
    let rows = acid_oxidations();
    let eq = |acid: &str, red: &str, product: &str| {
        rows.iter()
            .find(|r| r.acid.acid == acid && r.reductant.key == red && r.acid.reduced == product)
            .map(oxidation_equation)
            .unwrap()
    };
    assert_eq!(
        eq("H2SO4", "Cu", "SO2"),
        "Cu + 2 H₂SO₄ →Δ CuSO₄ + SO₂↑ + 2 H₂O"
    );
    assert_eq!(
        eq("H2SO4", "C", "SO2"),
        "C + 2 H₂SO₄ →Δ CO₂↑ + 2 SO₂↑ + 2 H₂O"
    );
    assert_eq!(eq("H2SO4", "S", "SO2"), "S + 2 H₂SO₄ →Δ 3 SO₂↑ + 2 H₂O");
    assert_eq!(
        eq("H2SO4", "activated_charcoal", "SO2"),
        "C + 2 H₂SO₄ →Δ CO₂↑ + 2 SO₂↑ + 2 H₂O"
    );
    // Nitric acid rows are live since HNO3, NO, NO2 and copper(II)
    // nitrate joined the registry (2026-11-25).
    let dilute = rows
        .iter()
        .find(|r| r.acid.acid == "HNO3" && r.acid.reduced == "NO")
        .unwrap();
    assert!((dilute.acid_per - 8.0 / 3.0).abs() < 1e-12);
    assert!(dilute.missing.is_none());
    assert_eq!(
        eq("HNO3", "Cu", "NO"),
        "3 Cu + 8 HNO₃ → 3 Cu(NO₃)₂ + 2 NO↑ + 4 H₂O"
    );
    assert_eq!(
        eq("HNO3", "Cu", "NO2"),
        "Cu + 4 HNO₃ → Cu(NO₃)₂ + 2 NO₂↑ + 2 H₂O"
    );
    // Copper's potential comes from the activity series, below both
    // nitrate couples and above sulfate/sulfite at unit activity.
    let cu = ACID_REDUCTANTS.iter().find(|r| r.key == "Cu").unwrap();
    let e_cu = reductant_e0(cu).unwrap();
    assert!((e_cu - 0.3419).abs() < 1e-9);
    assert!(OXIDISING_ACIDS[1].e0_v > e_cu && OXIDISING_ACIDS[2].e0_v > e_cu);
    assert!(
        OXIDISING_ACIDS[0].e0_v < e_cu,
        "dilute sulfuric acid leaves copper"
    );
}
