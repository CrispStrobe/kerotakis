//! Focused public contracts for the corpus B T6 optics, indicators,
//! luminescence and sensory observables tranche.

use kerotakis_core::material::MaterialBasis;
use kerotakis_core::ops::Event;
use kerotakis_core::render::render_events_in;
use kerotakis_core::script::parse_op;
use kerotakis_core::vessel::{
    Headspace, SolutionInfo, UnresolvedMaterialPortion, Vessel, VesselId,
};
use kerotakis_core::{
    appearance, biuret, chemiluminescence, complex_optics, indicator, senses, sensory,
    solution_optics, spectrum, thermal_chemistry, Bench, CuratedEquilibrator, Locale, Moles,
    PermissiveScreen, Phase, SolverStack, SpeciesId,
};

fn run(bench: &mut Bench, script: &str) -> Vec<Event> {
    let op = parse_op(script)
        .unwrap_or_else(|e| panic!("parse {script}: {e}"))
        .expect("an operator");
    let mut stack = SolverStack::new(vec![
        Box::new(kerotakis_core::MixingEquilibrator),
        Box::new(CuratedEquilibrator),
    ]);
    bench
        .step_with(op, &mut stack, &PermissiveScreen)
        .expect("step succeeds")
}

fn put(v: &mut Vessel, key: &str, n: f64, phase: Phase) {
    v.deposit(SpeciesId::new(key), Moles(n), phase);
}

fn solved(v: &mut Vessel, ph: f64) {
    v.solution = Some(SolutionInfo {
        scope: Default::default(),
        solvent_kg: Some(0.01),
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph,
        ionic_strength: 0.01,
        species: Vec::new(),
        provenance: None,
        solvent_activity: None,
    });
}

fn portion(recipe_id: &str, material: &str, amount: f64) -> UnresolvedMaterialPortion {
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

#[test]
fn sensory_verbs_parse_are_catalogued_and_localized() {
    assert!(kerotakis_core::script::VERBS
        .iter()
        .any(|(verb, example)| *verb == "taste" && *example == "taste v1"));
    assert!(kerotakis_core::script::VERBS
        .iter()
        .any(|(verb, example)| *verb == "feel" && *example == "feel v1"));
    assert!(kerotakis_core::catalog::NOT_CABINET.contains(&"taste"));
    assert!(kerotakis_core::catalog::NOT_CABINET.contains(&"feel"));
    assert!(parse_op("taste v1 extra").is_err());
    assert!(parse_op("feel v1 extra").is_err());

    let mut bench = Bench::new();
    run(&mut bench, "add v1 water 5mL");
    run(&mut bench, "add v1 Na2CO3 0.5g");
    let felt = run(&mut bench, "feel v1");
    assert!(felt.iter().any(|e| matches!(
        e,
        Event::Felt { notes, .. }
            if notes.iter().any(|n| n == "slippery-soapy")
                && notes.iter().any(|n| n == "skin-smoother-after-rinse")
    )));
    let de = render_events_in(
        &felt,
        kerotakis_core::render::Register::LV2,
        Locale::parse("de"),
    );
    assert!(de.join("\n").contains("schlüpfrig"), "{de:?}");

    let mut weak = Bench::new();
    run(&mut weak, "add v1 water 5mL");
    run(&mut weak, "add v1 baking_soda 0.5g");
    let felt = run(&mut weak, "feel v1");
    assert!(felt.iter().any(|e| matches!(
        e,
        Event::Felt { notes, .. } if notes.iter().any(|n| n == "not-slippery")
    )));

    let mut drink = Bench::new();
    for line in [
        "add v1 baking_soda 2.5g",
        "add v1 citric_acid 2g",
        "add v1 table_sugar 4g",
        "add v1 water 50mL",
        "add v1 CO2 0.01mol",
    ] {
        run(&mut drink, line);
    }
    let tasted = run(&mut drink, "taste v1");
    assert!(tasted.iter().any(|e| matches!(
        e,
        Event::Tasted { notes, .. }
            if notes.iter().any(|n| n == "sweet")
                && notes.iter().any(|n| n == "fizzy")
                && notes.iter().any(|n| n == "drinkable-soda-pop")
    )));
    let fr = render_events_in(
        &tasted,
        kerotakis_core::render::Register::LV1,
        Locale::parse("fr"),
    );
    assert!(fr.join("\n").contains("goûtes"), "{fr:?}");

    let mut lab = Bench::new();
    run(&mut lab, "add v1 water 5mL");
    run(&mut lab, "add v1 NaCl 0.5g");
    let refused = run(&mut lab, "taste v1");
    assert!(refused.iter().any(|e| matches!(
        e,
        Event::Tasted { notes, .. } if notes.iter().any(|n| n == "refused-unsafe-mixture")
    )));
    let de = render_events_in(
        &refused,
        kerotakis_core::render::Register::LV2,
        Locale::parse("de"),
    );
    assert!(de.join("\n").contains("verweigert"), "{de:?}");
    assert!(sensory::PROVENANCE.contains("editorial"));
}

#[test]
fn indicator_hues_grade_anthocyanin_and_litmus_honestly() {
    let cabbage = indicator::lookup_ladder("anthocyanin").expect("anthocyanin ladder");
    assert_eq!(cabbage.colour_word(2.42), "red");
    assert_eq!(cabbage.colour_word(4.81), "pale violet");
    assert_eq!(cabbage.colour_word(7.0), "blue-violet");
    assert_eq!(cabbage.colour_word(7.83), "green");
    assert_eq!(cabbage.colour_word(12.44), "yellow-green");
    assert_eq!(cabbage.colour_word(13.0), "yellow");

    let litmus = indicator::lookup("litmus").expect("litmus");
    assert_eq!(litmus.form_word(3.17), Some("red"));
    assert_eq!(litmus.form_word(4.615), Some("red-violet"));
    assert_eq!(litmus.form_word(5.96), Some("red"));
    assert_eq!(litmus.form_word(6.24), Some("red-violet"));
    assert_eq!(litmus.form_word(6.56), Some("violet"));
    assert_eq!(litmus.form_word(6.75), Some("reddish-violet"));
    assert_eq!(litmus.form_word(6.97), Some("reddish-violet"));
    assert_eq!(litmus.form_word(7.0), Some("blue"));
    assert_eq!(litmus.form_word(7.21), Some("blue"));
    assert_eq!(litmus.form_word(8.25), Some("blue"));
    // Honestly strong acid stays red: the engine does not bend litmus to
    // claim a weak-acid hue at pH 1.52.
    assert_eq!(litmus.form_word(1.52), Some("red"));
}

#[test]
fn dilute_iodine_bands_and_manganese_optics_read_by_state() {
    let mut yellow = Vessel::new(VesselId(0), "tube");
    put(&mut yellow, "water", 0.555, Phase::Liquid);
    put(&mut yellow, "I2", 2e-6, Phase::Aqueous);
    put(&mut yellow, "I-", 6e-6, Phase::Aqueous);
    assert_eq!(solution_optics::iodine_colour_word(&yellow), Some("yellow"));

    let mut brown = Vessel::new(VesselId(0), "tube");
    put(&mut brown, "water", 0.277, Phase::Liquid);
    put(&mut brown, "I2", 4e-6, Phase::Aqueous);
    put(&mut brown, "I-", 12e-6, Phase::Aqueous);
    assert_eq!(
        solution_optics::iodine_colour_word(&brown),
        Some("yellowish-brown")
    );

    let mut mn = Vessel::new(VesselId(0), "tube");
    put(&mut mn, "water", 0.277, Phase::Liquid);
    put(&mut mn, "Mn+2", 3e-5, Phase::Aqueous);
    mn.solution = Some(SolutionInfo {
        scope: Default::default(),
        solvent_kg: Some(0.005),
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph: 0.81,
        ionic_strength: 0.9,
        species: vec![
            kerotakis_core::vessel::SpeciesDetail {
                name: "Mn+2".into(),
                molality: 2e-3,
                activity: 1e-3,
            },
            kerotakis_core::vessel::SpeciesDetail {
                name: "MnSO4".into(),
                molality: 4e-3,
                activity: 4e-3,
            },
            kerotakis_core::vessel::SpeciesDetail {
                name: "MnOH+".into(),
                molality: 1e-5,
                activity: 1e-5,
            },
        ],
        provenance: None,
        solvent_activity: None,
    });
    let look = appearance::observe(&mn);
    assert!(
        !look.words.contains("Colour is incomplete"),
        "{}",
        look.words
    );
    assert!(look.words.contains("colourless"), "{}", look.words);
    for key in ["Mn+2", "MnSO4", "MnOH+", "MnCl+", "MnCl2", "MnCl3-"] {
        assert!(complex_optics::row_for(key).is_some(), "{key}");
    }
}

#[test]
fn optical_depth_rust_trace_water_and_organic_ammine_states_are_state_driven() {
    let mut litmus = Vessel::new(VesselId(0), "tube");
    put(&mut litmus, "water", 0.333, Phase::Liquid);
    put(&mut litmus, "litmus", 5.3e-8, Phase::Aqueous);
    solved(&mut litmus, 2.7);
    assert!(!solution_optics::indicator_colour_is_deep(&litmus));
    put(&mut litmus, "litmus", 5.3e-6, Phase::Aqueous);
    assert!(solution_optics::indicator_colour_is_deep(&litmus));
    let look = appearance::observe(&litmus);
    assert!(look.clauses.iter().any(|c| c.key == "look.dye-colour-deep"));
    assert_eq!(solution_optics::indicator_colour_word(&litmus), Some("red"));

    let mut rust = Vessel::new(VesselId(1), "inverted_tube");
    put(&mut rust, "water", 0.277, Phase::Liquid);
    put(&mut rust, "Fe", 0.17, Phase::Solid);
    put(&mut rust, "Fe2O3", 3.4e-4, Phase::Solid);
    let look = appearance::observe(&rust);
    assert!(look.words.contains("reddish-brown"), "{}", look.words);
    assert!(look.words.contains("brown and so cloudy"), "{}", look.words);

    let mut trace = Vessel::new(VesselId(2), "tube");
    put(&mut trace, "ethanol", 0.0343, Phase::Liquid);
    put(&mut trace, "CuSO4", 1.25e-3, Phase::Solid);
    solved(&mut trace, f64::NAN);
    assert!(solution_optics::copper_sulfate_trace_blue(&trace).is_none());
    put(&mut trace, "water", 4.43e-3, Phase::Liquid);
    assert!(solution_optics::copper_sulfate_trace_blue(&trace).is_some());
    let look = appearance::observe(&trace);
    assert!(look.words.contains("weak blue"), "{}", look.words);

    let mut ammine = Vessel::new(VesselId(3), "tube");
    put(&mut ammine, "water", 0.5, Phase::Liquid);
    put(&mut ammine, "Cu+2", 3e-5, Phase::Aqueous);
    ammine.solution = Some(SolutionInfo {
        scope: Default::default(),
        solvent_kg: Some(0.01),
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph: 8.74,
        ionic_strength: 0.1,
        species: vec![kerotakis_core::vessel::SpeciesDetail {
            name: "Cu(NH3)4+2".into(),
            molality: 3e-3,
            activity: 1e-3,
        }],
        provenance: None,
        solvent_activity: None,
    });
    assert!(solution_optics::copper_ammine_present(&ammine));
    let look = appearance::observe(&ammine);
    assert!(look.words.contains("deep blue"), "{}", look.words);
    let colour = look.liquid.expect("liquid");
    assert!(colour.b > colour.r, "copper ammine blue: {colour:?}");
    assert!(look
        .clauses
        .iter()
        .any(|c| c.key == "look.copper-ammine-blue"));
    assert!(spectrum::transmitted_colour(&solution_optics::absorbance(&ammine, 1.0)).b > 0);

    // Solver-native organic ligand rows are keyed by their exact pseudo
    // label, not a parsable element formula.
    assert!(complex_optics::row_for("Fe(Citrate)").is_some());
    let mut citrate = Vessel::new(VesselId(4), "tube");
    put(&mut citrate, "water", 0.277, Phase::Liquid);
    put(&mut citrate, "C6H5O7-3", 1.0e-3, Phase::Aqueous);
    put(&mut citrate, "Fe+3", 1.0e-4, Phase::Aqueous);
    citrate.solution = Some(SolutionInfo {
        scope: Default::default(),
        solvent_kg: Some(0.005),
        particle_molality: None,
        pe: None,
        redox: Vec::new(),
        ph: 1.59,
        ionic_strength: 0.2,
        species: vec![kerotakis_core::vessel::SpeciesDetail {
            name: "Fe(Citrate)".into(),
            molality: 1.5e-3,
            activity: 1.0e-3,
        }],
        provenance: None,
        solvent_activity: None,
    });
    let look = appearance::observe(&citrate);
    assert!(
        look.words.starts_with("The liquid is yellow"),
        "{}",
        look.words
    );
    assert!(look
        .clauses
        .iter()
        .any(|c| c.key == "look.iron-citrate-complex"));
}

#[test]
fn fehling_biuret_and_dark_oil_emulsion_observations_follow_state() {
    let mut fehling = Vessel::new(VesselId(0), "tube");
    put(&mut fehling, "water", 0.2, Phase::Liquid);
    put(&mut fehling, "Cu2O", 1e-4, Phase::Solid);
    put(&mut fehling, "gluconic_acid", 1e-4, Phase::Aqueous);
    let look = appearance::observe(&fehling);
    assert!(look
        .clauses
        .iter()
        .any(|c| c.key == "look.fehling-colour-sequence"));

    let mut biuret_vessel = Vessel::new(VesselId(1), "tube");
    put(&mut biuret_vessel, "water", 0.35, Phase::Liquid);
    put(&mut biuret_vessel, "Na+", 0.004, Phase::Aqueous);
    put(
        &mut biuret_vessel,
        "base_equivalents",
        0.004,
        Phase::Aqueous,
    );
    put(&mut biuret_vessel, "Cu(OH)2", 5e-5, Phase::Solid);
    biuret_vessel.dissolved_protein_g = 0.01;
    biuret_vessel.food_state.biuret_started_at = Some(0.0);
    biuret_vessel.elapsed_seconds = 5.0;
    let low = biuret::complex_moles(&biuret_vessel);
    biuret_vessel.elapsed_seconds = 65.0;
    let high = biuret::complex_moles(&biuret_vessel);
    assert!(high > low * 1.2, "{low} -> {high}");
    let look = appearance::observe(&biuret_vessel);
    assert!(look.words.contains("purple"), "{}", look.words);
    assert!(look
        .clauses
        .iter()
        .any(|c| c.key == "look.biuret-deepening"));

    let mut oil = Vessel::new(VesselId(2), "tube");
    put(&mut oil, "water", 0.83, Phase::Liquid);
    oil.unresolved_materials.push(portion(
        "household/vegetable-oil-surrogate",
        "vegetable oil",
        2.0,
    ));
    oil.contents.push(kerotakis_core::vessel::Portion {
        species: SpeciesId::new("activated_charcoal"),
        moles: Moles(0.004),
        phase: Phase::Solid,
    });
    let look = appearance::observe(&oil);
    assert!(look.words.contains("gray to black"), "{}", look.words);
    oil.emulsion = Some(kerotakis_core::vessel::EmulsionState {
        oil_recipe_id: "household/vegetable-oil-surrogate".into(),
        dispersed_volume_l: 0.002,
        half_life_seconds: 300.0,
    });
    let look = appearance::observe(&oil);
    assert!(look.words.contains("dirty gray"), "{}", look.words);
    assert!(
        !look.words.contains("water below stays clear"),
        "{}",
        look.words
    );
}

#[test]
fn copper_peroxide_blue_state_is_bounded_and_catalytic() {
    let mut v = Vessel::new(VesselId(0), "tube");
    put(&mut v, "water", 0.277, Phase::Liquid);
    put(&mut v, "H2O2", 4.4e-3, Phase::Liquid);
    put(&mut v, "Na2CO3", 9.4e-4, Phase::Solid);
    put(&mut v, "CuSO4", 1.25e-4, Phase::Solid);
    solved(&mut v, 10.2);
    assert!(solution_optics::copper_peroxide_blue(&v));
    let look = appearance::observe(&v);
    assert!(look.words.contains("dark blue"), "{}", look.words);
    let colour = look.liquid.expect("colour");
    assert!(colour.b > colour.r, "dark blue: {colour:?}");
    // Lowering the peroxide excess leaves the black-oxide regime.
    let mut black = v.clone();
    black.contents.iter_mut().for_each(|p| {
        if p.species.0 == "H2O2" {
            p.moles = Moles(1e-4);
        }
    });
    assert!(!solution_optics::copper_peroxide_blue(&black));
}

#[test]
fn thermal_carbonic_acid_degas_and_boiling_indicator_fallback() {
    let mut v = Vessel::new(VesselId(0), "tube");
    put(&mut v, "water", 0.55, Phase::Liquid);
    put(&mut v, "CO2(aq)", 2e-5, Phase::Aqueous);
    put(&mut v, "litmus", 2.6e-6, Phase::Aqueous);
    solved(&mut v, 5.96);
    v.temperature = kerotakis_core::Kelvin(344.75);
    let mut events = Vec::new();
    assert!(thermal_chemistry::apply(&mut v, &mut events));
    assert!(events.iter().any(|e| matches!(
        e,
        Event::GasEvolved { species, .. } if species.0 == "CO2"
    )));

    let mut boiling = Vessel::new(VesselId(1), "beaker");
    put(&mut boiling, "water", 0.55, Phase::Liquid);
    put(&mut boiling, "litmus", 2.6e-6, Phase::Aqueous);
    boiling.last_settled_ph = Some(8.25);
    boiling.headspace = Headspace::Open;
    let (transitions, _) = kerotakis_core::solve::vessel_transitions(&boiling);
    boiling.temperature = kerotakis_core::Kelvin(transitions.boiling_k);
    assert_eq!(solution_optics::effective_ph(&boiling), Some(8.25));
    assert_eq!(
        indicator::lookup("litmus")
            .unwrap()
            .form_word(solution_optics::effective_ph(&boiling).unwrap()),
        Some("blue")
    );
}

#[test]
fn sealed_trapped_air_is_not_effervescence_but_produced_gas_is() {
    let mut milk = Vessel::new(VesselId(0), "beaker");
    put(&mut milk, "water", 0.55, Phase::Liquid);
    put(&mut milk, "Ca(OH)2", 0.027, Phase::Solid);
    put(&mut milk, "N2", 6.46e-3, Phase::Gas);
    put(&mut milk, "O2", 1.71e-3, Phase::Gas);
    milk.headspace = Headspace::Sealed {
        volume: kerotakis_core::Liters(0.2),
    };
    let look = appearance::observe(&milk);
    assert!(
        !look.clauses.iter().any(|c| c.key == "look.bubbling"),
        "{}",
        look.words
    );

    let mut bubbly = milk.clone();
    put(&mut bubbly, "O2", 1.0e-3, Phase::Gas);
    let look = appearance::observe(&bubbly);
    assert!(
        look.clauses.iter().any(|c| c.key == "look.bubbling"),
        "{}",
        look.words
    );
}

#[test]
fn amber_ethanol_flame_and_so2_odour_weakening_are_state_observable() {
    let mut spirit = Vessel::new(VesselId(0), "beaker");
    spirit.geometry.last_ignition = Some(kerotakis_core::apparatus_geometry::IgnitionRecord {
        fuel: "ethanol".to_string(),
        flame: kerotakis_core::apparatus_geometry::FlameKind::EthanolBlue,
    });
    let look = appearance::observe(&spirit);
    assert!(
        look.words.contains("alcohol-air mixture ignites"),
        "{}",
        look.words
    );
    assert!(look.words.contains("pale blue flame"), "{}", look.words);

    let mut so2 = Vessel::new(VesselId(1), "beaker");
    put(&mut so2, "water", 0.55, Phase::Liquid);
    put(&mut so2, "SO2", 1.5e-3, Phase::Aqueous);
    assert!(senses::waft(&so2)
        .iter()
        .any(|o| o.description.contains("sharp, like a struck match")));
    // After shaking/opening much of the sulfur(IV) is dissolved/bisulfite:
    so2.contents.clear();
    put(&mut so2, "water", 0.55, Phase::Liquid);
    put(&mut so2, "SO2", 6.28e-4, Phase::Aqueous);
    put(&mut so2, "HSO3-", 3.53e-4, Phase::Aqueous);
    so2.gas_evolution
        .push(kerotakis_core::gas_boundary::EvolvedGas {
            species: SpeciesId::new("SO2"),
            moles: 5.19e-4,
            seconds: 0.0,
        });
    assert!(senses::waft(&so2)
        .iter()
        .any(|o| o.description.contains("noticeably weaker")));
}

#[test]
fn luminol_glow_is_ph_gated_attenuated_by_dark_clouds_and_revived_by_catalyst() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    put(&mut v, "water", 0.55, Phase::Liquid);
    v.unresolved_materials.push(portion(
        chemiluminescence::RECIPE_ID,
        "luminol glow solution",
        10.0,
    ));
    put(&mut v, "H2O2", 2e-3, Phase::Liquid);
    solved(&mut v, 11.0);
    let bright = chemiluminescence::observe(&v).expect("glowing");
    assert!(bright.relative_intensity > 0.1);
    assert!(chemiluminescence::clauses(&v)
        .iter()
        .any(|p| p.key == "look.luminol-blue-green-glow"));

    let mut acid = v.clone();
    acid.thermal_state.luminol_acid_quenched = true;
    solved(&mut acid, 9.36);
    let quenched = chemiluminescence::observe(&acid).expect("state still bookkept");
    assert_eq!(quenched.relative_intensity, 0.0);
    assert!(chemiluminescence::clauses(&acid)
        .iter()
        .any(|p| p.key == "look.luminol-acid-quenched"));

    let mut fresh_buffer = v.clone();
    solved(&mut fresh_buffer, 9.17);
    let weak =
        chemiluminescence::observe(&fresh_buffer).expect("fresh alkaline buffer glows weakly");
    assert!(weak.relative_intensity > 0.0 && weak.relative_intensity < bright.relative_intensity);
    assert!(chemiluminescence::clauses(&fresh_buffer)
        .iter()
        .any(|p| p.key == "look.luminol-blue-green-glow"));

    let mut dark = v.clone();
    put(&mut dark, "CuO", 3e-3, Phase::Solid);
    let hidden = chemiluminescence::observe(&dark).expect("still glowing state");
    assert!(hidden.relative_intensity < bright.relative_intensity * 0.2);
    assert!(chemiluminescence::clauses(&dark)
        .iter()
        .any(|p| p.key == "look.luminol-copper-dark-clouds"));
    dark.thermal_state.luminol_copper_stirred = true;
    let revived = chemiluminescence::observe(&dark).expect("stirred glow state");
    assert!(
        revived.relative_intensity > hidden.relative_intensity,
        "{} vs {}",
        revived.relative_intensity,
        hidden.relative_intensity
    );
    assert!(chemiluminescence::clauses(&dark)
        .iter()
        .any(|p| p.key == "look.luminol-copper-stirred-glow"));

    let mut catalyst = v.clone();
    put(&mut catalyst, "Fe(CN)6-3", 6e-4, Phase::Aqueous);
    let boosted = chemiluminescence::observe(&catalyst).expect("catalysed");
    assert!(boosted.relative_intensity > bright.relative_intensity);
    catalyst.local_regions.push(
        kerotakis_core::locality::LocalRegion::new(
            kerotakis_core::locality::RegionKind::ReactionFront,
            "luminol-crystal-trail",
        )
        .transient(30.0),
    );
    assert!(chemiluminescence::clauses(&catalyst)
        .iter()
        .any(|p| p.key == "look.luminol-crystal-trails"));
}
