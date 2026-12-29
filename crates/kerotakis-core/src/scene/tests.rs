//! Unit tests for `crate::scene`.

use super::*;
use crate::material::MaterialBasis;
use crate::vessel::{Headspace, VesselId};
use crate::vessel::{MaterialLot, UnresolvedMaterialPortion};
use crate::{Moles, SpeciesId};

fn vessel_with(items: &[(&str, f64, Phase)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    for (key, moles, phase) in items {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v
}

#[test]
fn an_ordinary_solution_is_one_layer_matching_the_liquid() {
    let v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    let s = scene_vessel(&v);
    let l = s.liquid.as_ref().expect("liquid");
    assert_eq!(s.layers.len(), 1);
    assert_eq!(s.layers[0].species, "solution");
    assert!((s.layers[0].volume_l - l.volume_l).abs() < 1e-12);
    assert_eq!(s.layers[0].srgb, l.srgb);
}

#[test]
fn warm_water_flows_more_easily_and_soap_lowers_its_tension() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.temperature = crate::Kelvin(293.15);
    let cool = scene_vessel(&v).liquid.unwrap();
    assert!((cool.water_viscosity_cp.unwrap() - 1.002).abs() < 1e-9);
    let gamma = cool.surface_tension_n_m.unwrap();
    assert!((0.072..0.074).contains(&gamma));

    v.temperature = crate::Kelvin(333.15);
    let warm = scene_vessel(&v).liquid.unwrap();
    assert!(warm.water_viscosity_cp.unwrap() < 0.5);
    assert!(warm.surface_tension_n_m.unwrap() < gamma);

    let mut bench = Bench::new();
    for line in ["add v1 water 100mL", "add v1 dish_soap 10mL"] {
        let op = crate::script::parse_op(line).unwrap().unwrap();
        bench.step(op).unwrap();
    }
    let soapy = scene_vessel(&bench.vessels[0]).liquid.unwrap();
    assert!(soapy.water_viscosity_cp.is_some());
    assert!(soapy.surface_tension_n_m.unwrap() < 0.04);
}

#[test]
fn pour_properties_have_explicit_limits_and_old_scenes_still_read() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.temperature = crate::Kelvin(375.0);
    let json = serde_json::to_value(scene_vessel(&v).liquid.unwrap()).unwrap();
    assert!(json.get("water_viscosity_cp").is_none());
    assert!(json.get("surface_tension_n_m").is_none());
    let old: SceneLiquid = serde_json::from_value(json).unwrap();
    assert!(old.water_viscosity_cp.is_none());
    assert!(old.surface_tension_n_m.is_none());

    let alcohol = vessel_with(&[("ethanol", 1.0, Phase::Liquid)]);
    let liquid = scene_vessel(&alcohol).liquid.unwrap();
    assert!(liquid.water_viscosity_cp.is_none());
    assert!((0.020..0.025).contains(&liquid.surface_tension_n_m.unwrap()));
}

#[test]
fn hexane_on_water_renders_two_layers_water_at_the_bottom() {
    // 5.55 mol water (~100 mL) + 0.5 mol hexane (~65 mL): the LLE
    // splits them; the scene must say so, in the right order, with
    // volumes that add up to the whole liquid.
    let v = vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("hexane", 0.5, Phase::Liquid),
    ]);
    let s = scene_vessel(&v);
    assert_eq!(
        s.layers.len(),
        2,
        "LLE must split the render: {:?}",
        s.layers
    );
    assert_eq!(s.layers[0].species, "water", "bottom layer");
    assert_eq!(s.layers[1].species, "hexane", "top layer floats");
    let flow = s.liquid.as_ref().unwrap();
    assert!(flow.water_viscosity_cp.is_none());
    assert!(flow.surface_tension_n_m.is_none());
    let total: f64 = s.layers.iter().map(|l| l.volume_l).sum();
    let liquid = s.liquid.as_ref().expect("liquid").volume_l;
    assert!(
        (total - liquid).abs() < 1e-9,
        "layer volumes {total} must sum to the liquid {liquid}"
    );
    assert!(
        s.layers[1].volume_l > 0.05 && s.layers[1].volume_l < 0.08,
        "0.5 mol hexane is ~65 mL, got {}",
        s.layers[1].volume_l
    );
}

#[test]
fn a_new_bench_is_one_empty_beaker() {
    let s = scene(&Bench::new());
    assert_eq!(s.scene, SCENE_VERSION);
    assert_eq!(s.vessels.len(), 1);
    let v = &s.vessels[0];
    assert!(v.liquid.is_none());
    assert!(v.solids.is_empty());
    assert!(!v.bubbling);
    assert!(v.foam.is_none());
    assert!(v.words.contains("empty"), "{}", v.words);
}

#[test]
fn persistent_foam_is_part_of_the_scene_and_accessible_words() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.foam.trapped_gas_liters = 0.28;
    v.foam.volume_liters = 0.30;
    v.foam.peak_volume_liters = 0.30;
    let scene = scene_vessel(&v);
    let foam = scene.foam.expect("foam render target");
    assert!((foam.volume_liters - 0.30).abs() < 1e-12);
    assert!(foam.height_cm > 0.0);
    assert!(foam.overflow_liters > 0.0);
    assert!(scene.words.contains("spilling over"));
}

#[test]
fn foam_carries_the_computed_liquid_colour() {
    let mut v = vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("betanin", 0.000_001, Phase::Aqueous),
    ]);
    v.foam.trapped_gas_liters = 0.10;
    v.foam.volume_liters = 0.12;
    v.foam.peak_volume_liters = 0.12;

    let scene = scene_vessel(&v);
    let liquid = scene.liquid.expect("coloured liquid");
    let foam = scene.foam.expect("foam render target");
    assert_eq!(foam.srgb, liquid.srgb);
    assert_eq!(foam.colour_word, liquid.colour_word);
    assert_ne!(foam.colour_word, "colourless");
}

#[test]
fn copper_solution_paints_blue_with_the_word_attached() {
    let s = scene_vessel(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("Cu+2", 0.05, Phase::Aqueous),
    ]));
    let liquid = s.liquid.expect("a liquid");
    assert!(liquid.srgb[2] > liquid.srgb[0], "blue dominates");
    assert_eq!(liquid.colour_word, "blue");
    assert!(liquid.volume_l > 0.09, "≈100 mL of water");
    assert_eq!(liquid.path_length_cm, crate::spectrum::BEAKER_PATH_CM);
}

#[test]
fn a_precipitate_is_textured_a_plated_metal_is_metallic() {
    let s = scene_vessel(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("AgCl", 0.01, Phase::Solid),
        ("Cu", 0.002, Phase::Solid),
    ]));
    let agcl = s.solids.iter().find(|x| x.species == "AgCl").unwrap();
    let cu = s.solids.iter().find(|x| x.species == "Cu").unwrap();
    assert!(!agcl.metallic);
    assert!(cu.metallic);
    // Largest deposit paints first.
    assert_eq!(s.solids[0].species, "AgCl");
    // The precipitate clouds the liquid; the sponge does not add to it.
    assert!(s.liquid.unwrap().cloudiness > 0.1);
}

/// GUI-119. The engine has always known which species it could not
/// give a colour to, and has always said so in the prose. The scene
/// dropped it, so the picture painted a confident colour over a gap.
///
/// Both directions, because only one of them is the defect: a whole
/// colour must carry no gap, and the same vessel with an uncomputable
/// complex in it must carry the complex by name.
#[test]
fn an_incomplete_colour_reaches_the_scene_naming_what_is_missing() {
    use crate::vessel::{SolutionInfo, SpeciesDetail};
    let mut v = vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("Cu+2", 0.01, Phase::Aqueous),
    ]);
    let whole = scene_vessel(&v).liquid.expect("a liquid");
    assert!(
        whole.spectral_gaps.is_empty(),
        "a colour the model computed whole admits no gap: {:?}",
        whole.spectral_gaps
    );
    assert!(
        !serde_json::to_value(&whole).unwrap()["spectral_gaps"].is_array(),
        "an empty list stays off the wire, so an older host sees what it saw"
    );

    // The ammine complex carries almost all the copper and has no
    // registered spectrum, so the colour above is most of the copper
    // missing. `solution_optics::spectral_gaps` has reported this for
    // as long as it has existed.
    v.solution = Some(SolutionInfo {
        solvent_activity: None,
        scope: Default::default(),
        solvent_kg: Some(0.1),
        particle_molality: None,
        ph: 9.0,
        pe: None,
        redox: vec![],
        ionic_strength: 0.1,
        provenance: None,
        species: vec![
            SpeciesDetail {
                name: "Cu+2".into(),
                molality: 0.001,
                activity: 0.0005,
            },
            SpeciesDetail {
                name: "Cu(NO3)2".into(),
                molality: 0.099,
                activity: 0.05,
            },
        ],
    });
    let gapped = scene_vessel(&v).liquid.expect("a liquid");
    assert_eq!(
        gapped.spectral_gaps,
        vec!["Cu(NO3)2".to_string()],
        "the scene names what the prose names"
    );
    // And it is still only an admission. The engine did not invent the
    // missing absorbance: it painted the tenth of the copper it could
    // still see, so the colour got PALER rather than gaining a tint
    // nobody computed.
    assert!(
        gapped.srgb.iter().copied().map(u32::from).sum::<u32>()
            >= whole.srgb.iter().copied().map(u32::from).sum::<u32>(),
        "the uncomputable share was left out, not guessed at"
    );
}

#[test]
fn the_gas_boundary_keeps_its_tag() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.headspace = Headspace::Sealed {
        volume: crate::Liters(0.2),
    };
    let json = serde_json::to_value(scene_vessel(&v)).unwrap();
    assert_eq!(json["boundary"], "sealed");
    assert!(json["volume"].is_number());
}

/// Glassware geometry reaches the colour pipeline: the same solution
/// reports a shorter light path in a test tube than in a beaker.
#[test]
fn the_tube_has_a_shorter_light_path() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.label = "tube".to_string();
    let s = scene_vessel(&v);
    assert_eq!(s.liquid.unwrap().path_length_cm, 1.2);
    assert_eq!(s.label, "tube");
}

/// The serialized field names are protocol API (PROTOCOL.md). This is
/// the tripwire: renaming a field fails here before it breaks a client.
#[test]
fn the_scene_shape_is_pinned() {
    let s = scene_vessel(&vessel_with(&[
        ("water", 5.55, Phase::Liquid),
        ("AgCl", 0.01, Phase::Solid),
    ]));
    let json = serde_json::to_value(&s).unwrap();
    for key in [
        "id",
        "label",
        "liquid",
        "solids",
        "bulk_objects",
        "bubbling",
        "boundary",
        "temperature_k",
        "pressure_pa",
        "elapsed_s",
        "words",
        "badges",
    ] {
        assert!(json.get(key).is_some(), "missing scene key {key}");
    }
    let liquid = &json["liquid"];
    for key in [
        "volume_l",
        "srgb",
        "colour_word",
        "cloudiness",
        "path_length_cm",
    ] {
        assert!(liquid.get(key).is_some(), "missing liquid key {key}");
    }
    let solid = &json["solids"][0];
    for key in [
        "species",
        "name",
        "moles",
        "volume_l",
        "srgb",
        "colour_word",
        "metallic",
        "settled_fraction",
        "represented_by_bulk_object",
    ] {
        assert!(solid.get(key).is_some(), "missing solid key {key}");
    }
    let agcl = species::lookup(&crate::SpeciesId("AgCl".into())).unwrap();
    assert!(
        (solid["volume_l"].as_f64().unwrap() - agcl.liters_from_moles(crate::Moles(0.01)).0).abs()
            < 1e-12
    );
    // And it round-trips.
    let back: SceneVessel = serde_json::from_value(json).unwrap();
    assert_eq!(back, s);
}

#[test]
fn material_provenance_projects_protective_coatings() {
    let mut painted = vessel_with(&[]);
    painted.deposit_lot(
        crate::SpeciesId::new("Fe"),
        crate::Moles(0.1),
        Phase::Solid,
        Some("material recipe metal/painted-iron".into()),
        None,
    );
    let scene = scene_vessel(&painted);
    assert_eq!(scene.coatings.len(), 1);
    assert_eq!(scene.coatings[0].kind, "paint");
    assert_eq!(scene.coatings[0].recipe_id, "metal/painted-iron");
    assert!(scene.words.contains("complete protective paint film"));

    let mut stainless = vessel_with(&[]);
    stainless.deposit_lot(
        crate::SpeciesId::new("Fe"),
        crate::Moles(0.1),
        Phase::Solid,
        Some("material recipe metal/stainless-steel".into()),
        None,
    );
    assert_eq!(scene_vessel(&stainless).coatings[0].kind, "passive_film");
}

#[test]
fn coating_projection_fails_closed_for_bare_or_mixed_iron() {
    let bare = vessel_with(&[("Fe", 0.1, Phase::Solid)]);
    assert!(scene_vessel(&bare).coatings.is_empty());

    let mut mixed = vessel_with(&[]);
    mixed.deposit_lot(
        crate::SpeciesId::new("Fe"),
        crate::Moles(0.1),
        Phase::Solid,
        None,
        None,
    );
    mixed.deposit_lot(
        crate::SpeciesId::new("Fe"),
        crate::Moles(0.1),
        Phase::Solid,
        Some("material recipe metal/painted-iron".into()),
        None,
    );
    assert!(scene_vessel(&mixed).coatings.is_empty());
}

#[test]
fn older_scene_json_without_coatings_still_deserializes() {
    let mut json = serde_json::to_value(scene_vessel(&vessel_with(&[]))).unwrap();
    json.as_object_mut().unwrap().remove("coatings");
    let old: SceneVessel = serde_json::from_value(json).unwrap();
    assert!(old.coatings.is_empty());
}

#[test]
fn older_scene_json_without_adsorption_still_deserializes() {
    let mut json = serde_json::to_value(scene_vessel(&vessel_with(&[]))).unwrap();
    json.as_object_mut().unwrap().remove("adsorption");
    let old: SceneVessel = serde_json::from_value(json).unwrap();
    assert!(old.adsorption.is_empty());
}

#[test]
fn older_scene_json_without_partition_still_deserializes() {
    let mut json = serde_json::to_value(scene_vessel(&vessel_with(&[]))).unwrap();
    json.as_object_mut().unwrap().remove("partition");
    let old: SceneVessel = serde_json::from_value(json).unwrap();
    assert!(old.partition.is_empty());
}

#[test]
fn swelling_is_persistent_scene_state_with_accessible_words() {
    let mut v = vessel_with(&[(
        "water",
        50.0 / crate::constants::WATER_MOLAR_MASS_G_PER_MOL,
        Phase::Liquid,
    )]);
    v.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "instant snow".into(),
        recipe_id: crate::swelling::RECIPE_ID.into(),
        recipe_version: 1,
        basis: MaterialBasis::MassFraction,
        amount: 0.5,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
        enzyme_hydrolysis: None,
    });
    let scene = scene_vessel(&v);
    let swelling = scene.swelling.expect("swelling render target");
    assert!((swelling.retained_water_g - 50.0).abs() < 0.01);
    assert!((swelling.swelling_ratio_g_per_g - 100.0).abs() < 0.1);
    assert!(scene.words.contains("superabsorbent network retains"));
}

#[test]
fn chemiluminescence_scene_tracks_temperature_and_elapsed_time() {
    let mut v = vessel_with(&[("H2O2", 0.002, Phase::Liquid)]);
    v.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "luminol glow solution".into(),
        recipe_id: crate::chemiluminescence::RECIPE_ID.into(),
        recipe_version: 1,
        basis: MaterialBasis::MassFraction,
        amount: 20.0,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
        enzyme_hydrolysis: None,
    });
    v.lots.push(MaterialLot {
        species: SpeciesId::new("H2O2"),
        moles: Moles(0.002),
        phase: Phase::Liquid,
        added_at: 0.0,
        hydrated_at: None,
        source: None,
        particle_size_um: None,
        piece: Default::default(),
        suspended_fraction: None,
        heat_denatured: false,
    });
    v.temperature = crate::Kelvin(293.15);
    v.elapsed_seconds = 60.0;
    let scene = scene_vessel(&v);
    let glow = scene
        .chemiluminescence
        .expect("chemiluminescence render target");
    assert!((glow.relative_intensity - 0.5).abs() < 1e-9);
    assert_eq!(glow.elapsed_s, 60.0);
    assert!(scene.words.contains("glowing blue"));
}

#[test]
fn enzyme_conversion_is_persistent_readout_not_a_fake_texture() {
    let mut v = vessel_with(&[("water", 5.55, Phase::Liquid)]);
    v.unresolved_materials.push(UnresolvedMaterialPortion {
        material: "whole milk".into(),
        recipe_id: "household/whole-milk-surrogate".into(),
        recipe_version: 1,
        basis: MaterialBasis::MassFraction,
        amount: 13.0,
        protein_denatured_fraction: 0.0,
        protein_extracted_fraction: 0.0,
        enzyme_hydrolysis: Some(crate::vessel::EnzymeHydrolysisState {
            family: crate::enzyme::EnzymeFamily::Lactase,
            converted_fraction: 0.625,
            carried_enzyme_denatured: false,
        }),
    });
    let scene = scene_vessel(&v);
    assert_eq!(scene.enzyme_hydrolysis.len(), 1);
    let reading = &scene.enzyme_hydrolysis[0];
    assert_eq!(reading.substrate, "lactose in milk");
    assert!((reading.converted_fraction - 0.625).abs() < 1e-12);
    assert!(scene.words.contains("% conversion of lactose in milk"));
}

#[test]
fn additive_observation_fields_default_when_old_scene_is_read() {
    let mut json = serde_json::to_value(scene_vessel(&vessel_with(&[]))).unwrap();
    json.as_object_mut().unwrap().remove("swelling");
    json.as_object_mut().unwrap().remove("chemiluminescence");
    json.as_object_mut().unwrap().remove("gel");
    json.as_object_mut().unwrap().remove("enzyme_hydrolysis");
    json.as_object_mut().unwrap().remove("electrodes");
    let old: SceneVessel = serde_json::from_value(json).unwrap();
    assert!(old.swelling.is_none());
    assert!(old.chemiluminescence.is_none());
    assert!(old.gel.is_none());
    assert!(old.enzyme_hydrolysis.is_empty());
    assert!(old.electrodes.is_empty());
}

#[test]
fn electrode_authority_projects_only_persistent_engine_state() {
    let mut vessel = vessel_with(&[]);
    vessel.electrodes.push(crate::compartment::ElectrodeState {
        label: "working".into(),
        material: "Pt".into(),
        surface_preparation: Some("polished".into()),
        area_m2: 2.5e-4,
        roughness: 1.2,
        double_layer_capacitance_f_per_m2: Some(0.2),
        interfacial_potential_v: Some(0.315),
        interfacial_species: vec![crate::compartment::ElectrodeInterfacialSpecies {
            reaction_id: "hydrogen".into(),
            species: "H+".into(),
            surface_concentration_mol_per_m3: 12.5,
        }],
        ..Default::default()
    });
    let scene = scene_vessel(&vessel);
    let electrode = scene.electrodes.first().expect("electrode projection");
    assert_eq!(electrode.label, "working");
    assert_eq!(electrode.interfacial_potential_v, Some(0.315));
    assert_eq!(electrode.surface_species[0].species, "H+");
    assert_eq!(electrode.surface_species[0].concentration_mol_per_m3, 12.5);
}

#[test]
fn gel_scene_is_derived_from_current_inventory_with_accessible_words() {
    let v = vessel_with(&[
        ("PVA", 0.25, Phase::Solid),
        ("Na2B4O7", 0.001, Phase::Liquid),
    ]);
    let observed = crate::gel::observe(&v).expect("gel observation");
    let scene = scene_vessel(&v);
    let gel = scene.gel.expect("persistent gel render target");
    assert_eq!(gel.polymer, observed.polymer);
    assert_eq!(gel.crosslinker, observed.crosslinker);
    assert!((gel.gelled_fraction - observed.gelled_fraction).abs() < 1e-12);
    assert!((gel.polymer_grams - observed.polymer_grams).abs() < 1e-12);
    assert!((gel.crosslinker_moles - observed.crosslinker_moles).abs() < 1e-12);
    assert!(scene.words.contains("translucent cohesive gel"));
    assert!(scene.words.contains("PVA polymer"));
}

#[test]
fn polymer_without_crosslinker_has_no_gel_scene() {
    let scene = scene_vessel(&vessel_with(&[("PVA", 0.25, Phase::Solid)]));
    assert!(scene.gel.is_none());
}
