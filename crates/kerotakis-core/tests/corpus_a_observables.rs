//! Focused controls for the bounded observables added by the corpus A audit.

use kerotakis_core::material::MaterialBasis;
use kerotakis_core::vessel::{UnresolvedMaterialPortion, Vessel, VesselId};
use kerotakis_core::{
    appearance, biuret, buoyancy, foam, protein, reducing_sugar, soap, tannin, Moles, Phase,
    SpeciesId,
};

fn portion(recipe_id: &str, amount: f64) -> UnresolvedMaterialPortion {
    let material = match recipe_id {
        "household/dish-soap-surrogate" => "dish_soap",
        "household/sweetened-tea" => "sweetened_tea",
        "household/bar-hand-soap" => "hand_soap",
        "food/egg-white" => "egg_white",
        other => other,
    };
    UnresolvedMaterialPortion {
        material: material.to_string(),
        recipe_id: recipe_id.to_string(),
        recipe_version: 1,
        basis: MaterialBasis::MassFraction,
        amount,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
        enzyme_hydrolysis: None,
    }
}

fn vessel_with_water(ml: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(ml / 18.015), Phase::Liquid);
    v
}

#[test]
fn dilute_litmus_is_not_black_and_tannin_iron_is_black_then_lightened() {
    let mut v = vessel_with_water(20.0);
    v.unresolved_materials
        .push(portion("household/sweetened-tea", 0.15));
    v.deposit(SpeciesId::new("Fe+3"), Moles(0.001), Phase::Aqueous);
    assert_eq!(tannin::colour(&v), tannin::TanninColour::BlackInk);
    let black = appearance::observe(&v);
    assert!(black.words.contains("black"), "{}", black.words);
    v.deposit(SpeciesId::new("citric_acid"), Moles(0.001), Phase::Aqueous);
    assert_eq!(tannin::colour(&v), tannin::TanninColour::Lightened);
    let light = appearance::observe(&v);
    assert!(light.words.contains("lightened"), "{}", light.words);
}

#[test]
fn iron_three_and_tea_tannin_coagulate_egg_white() {
    let mut egg = vessel_with_water(10.0);
    egg.unresolved_materials
        .push(portion("food/egg-white", 0.348));
    egg.deposit(SpeciesId::new("Fe+3"), Moles(0.001), Phase::Aqueous);
    protein::record_heat_history(&mut egg);
    assert!(protein::observe(&egg)[0].coagulated);

    let mut tea = vessel_with_water(10.0);
    tea.unresolved_materials
        .push(portion("food/egg-white", 0.348));
    tea.unresolved_materials
        .push(portion("household/sweetened-tea", 0.15));
    protein::record_heat_history(&mut tea);
    assert!(protein::observe(&tea)[0].coagulated);
}

#[test]
fn acid_soap_precipitates_stearic_acid_and_collapses_foam() {
    let mut v = vessel_with_water(30.0);
    v.unresolved_materials
        .push(portion("household/bar-hand-soap", 0.98));
    v.deposit(SpeciesId::new("CH3COOH"), Moles(0.01), Phase::Aqueous);
    v.foam.trapped_gas_liters = 0.01;
    v.foam.volume_liters = 0.011;
    assert!(soap::acidify_soap(&mut v).is_some());
    assert!(v
        .contents
        .iter()
        .any(|p| p.species.0 == "stearic_acid" && p.phase == Phase::Solid && p.moles.0 > 0.0));
    assert_eq!(v.foam.volume_liters, 0.0);
    assert!(appearance::observe(&v)
        .words
        .contains("fatty-acid precipitate"));
}

#[test]
fn stirring_surfactant_entrains_air_but_hard_water_scum_suppresses_it() {
    let mut soft = vessel_with_water(30.0);
    soft.unresolved_materials
        .push(portion("household/dish-soap-surrogate", 0.2));
    let foam = foam::agitate_air(&mut soft, 10.0).expect("air foam");
    assert!(foam.volume_liters > 0.001);
    assert!(appearance::observe(&soft).words.contains("white foam"));

    let mut hard = vessel_with_water(30.0);
    hard.unresolved_materials
        .push(portion("household/dish-soap-surrogate", 0.2));
    hard.soap_scum = Some(Default::default());
    assert!(foam::agitate_air(&mut hard, 10.0).is_none());
}

#[test]
fn reducing_sugar_hides_copper_hydroxide_and_colours_the_solution() {
    let mut v = vessel_with_water(30.0);
    v.deposit(SpeciesId::new("glucose"), Moles(0.003), Phase::Aqueous);
    v.deposit(SpeciesId::new("Na+"), Moles(0.01), Phase::Aqueous);
    v.deposit(
        SpeciesId::new("base_equivalents"),
        Moles(0.01),
        Phase::Aqueous,
    );
    v.deposit(SpeciesId::new("Cu(OH)2"), Moles(0.001), Phase::Solid);
    let _ = biuret::complex_moles(&v);
    assert!(reducing_sugar::complex_moles(&v) > 0.0);
    assert!(reducing_sugar::covers_solid(&v, &SpeciesId::new("Cu(OH)2")));
    let look = appearance::observe(&v);
    assert!(look.words.contains("green"), "{}", look.words);
    assert!(
        !look.words.contains("copper(II) hydroxide"),
        "{}",
        look.words
    );
}

#[test]
fn crystal_habits_and_table_salt_brine_density_are_reported() {
    let mut v = vessel_with_water(20.0);
    v.deposit(SpeciesId::new("chalcanthite"), Moles(0.001), Phase::Solid);
    assert!(appearance::observe(&v).words.contains("parallelograms"));

    let mut brine = vessel_with_water(200.0);
    brine.deposit(SpeciesId::new("Na+"), Moles(1.0266), Phase::Aqueous);
    brine.deposit(SpeciesId::new("Cl-"), Moles(1.0266), Phase::Aqueous);
    let density = buoyancy::liquid_density_g_per_ml(&brine).unwrap();
    assert!((density - 1.20).abs() < 0.06, "{density}");
    assert!(!buoyancy::ionic_volume_unaccounted(&brine));
}
