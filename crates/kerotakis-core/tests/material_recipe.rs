use kerotakis_core::material::MaterialBasis;
use kerotakis_core::ops::{Event, Operator};
use kerotakis_core::script::{parse_op, parse_op_typed, ParseErrorKind};
use kerotakis_core::species::SpeciesId;
use kerotakis_core::Bench;

#[test]
fn canonical_material_commands_pin_revision_and_replay_the_same_expansion() {
    use kerotakis_core::script::parse_command;
    use kerotakis_core::Locale;

    for (line, locale, expected) in [
        (
            "add v1 watercolour_blue 100g",
            Locale::EN,
            "add v1 watercolour_blue@2 100g",
        ),
        (
            "add v1 watercolour_yellow 100mL @ 30C",
            Locale::EN,
            "add v1 watercolour_yellow@2 100mL @ 30C",
        ),
        (
            "zugeben v1 Milch 100mL",
            Locale::parse("de"),
            "add v1 whole_milk@1 100mL",
        ),
    ] {
        let command = parse_command(line, locale).expect("parse material");
        assert_eq!(command.canonical, expected);
        let replay = parse_command(&command.canonical, Locale::EN).expect("replay pin");
        assert_eq!(replay.canonical, command.canonical);
        assert_eq!(replay.operator, command.operator);
        let mut original_bench = Bench::new();
        let mut replay_bench = Bench::new();
        let original_events = original_bench
            .step(command.operator.unwrap())
            .expect("original addition");
        let replay_events = replay_bench
            .step(replay.operator.unwrap())
            .expect("replayed addition");
        assert_eq!(original_events, replay_events);
        assert_eq!(
            serde_json::to_value(&original_bench).unwrap(),
            serde_json::to_value(&replay_bench).unwrap()
        );
    }
}

#[test]
fn pinned_material_alias_uses_the_canonical_bottle_and_finite_stock() {
    use kerotakis_core::script::parse_command;
    use kerotakis_core::Locale;

    let mut bench = Bench::new();
    bench
        .step(parse_op("stock whole_milk 20g").unwrap().unwrap())
        .unwrap();
    let command = parse_command("add v1 Milch@1 5g", Locale::EN).unwrap();
    assert_eq!(command.canonical, "add v1 whole_milk@1 5g");
    bench.step(command.operator.unwrap()).unwrap();
    assert_eq!(bench.stock.remaining("whole_milk").unwrap().amount, 15.0);
    assert_eq!(bench.stock.remaining("Milch@1").unwrap().amount, 15.0);
}

#[test]
fn loaded_species_cannot_hijack_material_names_or_revision_tokens() {
    for key in [
        "whole_milk",
        "watercolour_blue",
        "blue_watercolor",
        "watercolour_yellow",
        "whole_milk@1",
        "watercolour_blue@1",
        "watercolour_blue@2",
        "watercolour_blue@invalid",
    ] {
        let mut candidate = kerotakis_core::species::lookup_key("NaCl").unwrap().clone();
        candidate.key = key;
        assert_eq!(
            kerotakis_core::species::register_loaded(vec![candidate]),
            (0, 1)
        );
        assert!(kerotakis_core::species::lookup_key(key).is_none());
    }
    assert!(matches!(
        parse_op("add v1 whole_milk@1 100mL @ 30C"),
        Ok(Some(Operator::AddMaterial { .. }))
    ));
    assert!(parse_op("add v1 watercolour_blue@invalid 1g").is_err());
    assert!(matches!(
        parse_op("add v1 watercolour_blue@2 1g"),
        Ok(Some(Operator::AddMaterial { .. }))
    ));
    assert!(matches!(
        parse_op("add v1 water 10mL @ 30C"),
        Ok(Some(Operator::Add { .. }))
    ));
}

#[test]
fn legacy_material_parser_uses_archived_aliases_and_pins_stock_and_additions() {
    use kerotakis_core::script::{parse_command, parse_legacy_command};
    use kerotakis_core::Locale;

    let old = "add v1 blue watercolour 100g";
    assert!(
        parse_command(old, Locale::EN).is_err(),
        "legacy resolver is independent of current single-token grammar"
    );
    assert_eq!(
        parse_legacy_command(old, Locale::EN).unwrap().canonical,
        "add v1 watercolour_blue@1 100g"
    );
    let mut bench = Bench::new();
    for (line, expected) in [
        (
            "stock watercolor_blue 100g",
            "stock watercolour_blue@1 100g",
        ),
        (
            "add v1 blue_watercolor 25g",
            "add v1 watercolour_blue@1 25g",
        ),
    ] {
        let command = parse_legacy_command(line, Locale::EN).unwrap();
        assert_eq!(command.canonical, expected);
        bench.step(command.operator.unwrap()).unwrap();
    }
    assert_eq!(
        bench.stock.remaining("watercolour_blue@1").unwrap().amount,
        75.0
    );
    let blue = kerotakis_core::material::lookup_legacy("watercolour_blue", None).unwrap();
    let expansion = blue.expand(100.0, 0).unwrap();
    assert_eq!(
        expansion.components[0].amount, 0.02,
        "old dye mass stays pinned"
    );
    assert_eq!(expansion.components[1].amount, 99.98);
    for line in [
        "add v1 water 10mL",
        "add v1 NaCl 1g",
        "add v1 watercolour_blue@1 1g",
    ] {
        assert_eq!(
            parse_legacy_command(line, Locale::EN).unwrap(),
            parse_command(line, Locale::EN).unwrap()
        );
    }
}

#[test]
fn recipe_history_is_hidden_from_default_catalogue_and_retains_original_composition() {
    use kerotakis_core::material;
    for key in ["watercolour_blue", "watercolour_yellow"] {
        let old = material::lookup_legacy(key, None).unwrap();
        assert_eq!(old.version, 1);
        assert_eq!(material::lookup_versioned(&old.id, 1).unwrap(), old);
        assert_eq!(
            material::all()
                .iter()
                .filter(|recipe| recipe.canonical_key == key)
                .count(),
            1
        );
        assert_eq!(old.components[0].fraction.lower, 0.0002);
        assert_eq!(old.components[1].fraction.lower, 0.9998);
    }
}

#[test]
fn historical_bottles_keep_revision_identity_across_legacy_snapshot_and_typed_operator() {
    use kerotakis_core::stock::StockLedger;
    let raw = r#"{"watercolour_blue":{"amount":100.0,"unit":"gram"}}"#;
    let stock: StockLedger = serde_json::from_str(raw).unwrap();
    assert_eq!(stock.entries().next().unwrap().0, "watercolour_blue@1");
    let encoded = serde_json::to_string(&stock).unwrap();
    assert_eq!(
        serde_json::from_str::<StockLedger>(&encoded).unwrap(),
        stock
    );
    let mut bench = Bench::new();
    bench.stock = stock;
    bench
        .step(parse_op("add v1 watercolour_blue@1 25g").unwrap().unwrap())
        .unwrap();
    assert_eq!(
        bench.stock.remaining("watercolour_blue@1").unwrap().amount,
        75.0
    );
    bench
        .step(Operator::StockShelf {
            key: "watercolor_blue".to_string(),
            amount: 20.0,
        })
        .unwrap();
    assert_eq!(
        bench.stock.remaining("watercolour_blue@1").unwrap().amount,
        20.0
    );
    let before = serde_json::to_value(&bench.vessels).unwrap();
    let events = bench
        .step(parse_op("add v1 watercolour_blue@1 25g").unwrap().unwrap())
        .unwrap();
    assert!(events.iter().any(
        |event| matches!(event, Event::StockExhausted { key, .. } if key == "watercolour_blue@1")
    ));
    assert_eq!(serde_json::to_value(&bench.vessels).unwrap(), before);
    assert_eq!(
        bench.stock.remaining("watercolour_blue@1").unwrap().amount,
        20.0
    );
}

#[test]
fn stock_revision_keys_do_not_share_balances_and_legacy_alias_collisions_are_rejected() {
    use kerotakis_core::stock::{StockLedger, StockUnit};
    let mut stock = StockLedger::default();
    stock.stock("watercolour_blue@1", 20.0, StockUnit::Gram);
    // The ledger can retain an opaque key from a newer producer; admission of
    // that recipe remains a separate, currently refused parser operation.
    stock.stock("watercolour_blue@2", 50.0, StockUnit::Gram);
    stock.draw("watercolour_blue@1", 5.0).unwrap();
    assert_eq!(stock.remaining("watercolour_blue@1").unwrap().amount, 15.0);
    assert_eq!(stock.remaining("watercolour_blue@2").unwrap().amount, 50.0);
    let duplicate = r#"{"watercolour_blue":{"amount":20.0,"unit":"gram"},"blue_watercolor@1":{"amount":30.0,"unit":"gram"}}"#;
    assert!(serde_json::from_str::<StockLedger>(duplicate).is_err());
}

#[test]
fn unavailable_or_invalid_material_revision_never_selects_current_default() {
    for revision in ["", "0", "-1", "+1", "1.0", "999", "4294967296", "1@1"] {
        assert!(
            parse_op(&format!("add v1 watercolour_blue@{revision} 100g")).is_err(),
            "revision {revision:?} must not become the current recipe"
        );
    }
}

#[test]
fn direct_material_replay_refuses_mismatched_identity_or_revision_without_mutation() {
    let original = parse_op("add v1 watercolour_blue 100g").unwrap().unwrap();
    for wrong_identity in [false, true] {
        let mut forged = original.clone();
        if let Operator::AddMaterial {
            recipe_id,
            recipe_version,
            ..
        } = &mut forged
        {
            if wrong_identity {
                *recipe_id = kerotakis_core::material::lookup("watercolour_yellow", None)
                    .unwrap()
                    .id;
            } else {
                *recipe_version += 1;
            }
        }
        let mut bench = Bench::new();
        let before = serde_json::to_value(&bench).unwrap();
        assert!(bench.step(forged).is_err());
        assert_eq!(serde_json::to_value(&bench).unwrap(), before);
    }
}

#[test]
fn material_revision_pins_do_not_change_pure_species_or_session_commands() {
    use kerotakis_core::script::parse_command;
    use kerotakis_core::Locale;

    for line in ["add v1 water 100mL", "add v1 NaCl 1g", "inspect v1"] {
        assert_eq!(parse_command(line, Locale::EN).unwrap().canonical, line);
    }
    assert!(parse_op("add v1 NaCl@1 1g").is_err());
}

#[test]
fn household_peroxide_volume_expands_and_pins_recipe() {
    let op = parse_op("add v1 Wasserstoffperoxid_3% 100mL")
        .expect("valid material command")
        .expect("operator");
    let encoded = serde_json::to_string(&op).expect("serialize operator");
    let replayed: Operator = serde_json::from_str(&encoded).expect("replay operator");
    assert_eq!(replayed, op);

    let mut bench = Bench::new();
    let events = bench.step(op).expect("add material");
    let material = events
        .iter()
        .find_map(|event| match event {
            Event::MaterialAdded {
                recipe_id,
                recipe_version,
                total_amount,
                basis,
                sample_seed,
                components,
                unresolved_amount,
                ..
            } => Some((
                recipe_id,
                recipe_version,
                total_amount,
                basis,
                sample_seed,
                components,
                unresolved_amount,
            )),
            _ => None,
        })
        .expect("material event");
    assert_eq!(material.0, "household/hydrogen-peroxide-3-percent");
    assert_eq!(*material.1, 1);
    assert!((*material.2 - 101.0).abs() < 1e-12); // 100 mL × 1.01 g/mL
    assert_eq!(*material.3, MaterialBasis::MassFraction);
    assert_eq!(*material.4, 0);
    assert_eq!(material.5.len(), 2);
    assert!(material.6.abs() < 1e-12);

    let peroxide = material
        .5
        .iter()
        .find(|component| component.species == SpeciesId::new("H2O2"))
        .expect("peroxide component");
    let water = material
        .5
        .iter()
        .find(|component| component.species == SpeciesId::new("water"))
        .expect("water component");
    assert!((peroxide.basis_amount - 3.03).abs() < 1e-12);
    assert!((water.basis_amount - 97.97).abs() < 1e-12);
    assert!((peroxide.basis_amount + water.basis_amount - 101.0).abs() < 1e-12);
}

#[test]
fn material_identity_is_not_reported_as_unknown_species() {
    assert!(matches!(
        parse_op_typed("add v1 Essig 10mL"),
        Ok(Some(Operator::AddMaterial { .. }))
    ));
    assert_eq!(
        parse_op_typed("add v1 imaginary_cleaner 10mL")
            .expect_err("unknown identity")
            .kind,
        ParseErrorKind::UnknownSpecies
    );
}

#[test]
fn dry_yeast_lot_records_when_water_first_hydrates_it() {
    let mut bench = Bench::new();
    let yeast = parse_op("add v1 Hefe 1g")
        .expect("valid yeast material")
        .expect("yeast operator");
    bench.step(yeast).expect("add dry yeast");
    let catalase = bench.vessels[0]
        .lots
        .iter()
        .find(|lot| lot.species == SpeciesId::new("catalase"))
        .expect("recipe component has lot provenance");
    assert_eq!(
        catalase.source.as_deref(),
        Some("material recipe household/dry-yeast-catalase-surrogate")
    );
    assert_eq!(
        catalase.hydrated_at, None,
        "an empty vessel is not hydration"
    );

    let water = parse_op("add v1 water 10mL")
        .expect("valid water addition")
        .expect("water operator");
    bench.step(water).expect("hydrate yeast");
    let catalase = bench.vessels[0]
        .lots
        .iter()
        .find(|lot| lot.species == SpeciesId::new("catalase"))
        .expect("catalase lot survives hydration");
    assert_eq!(catalase.hydrated_at, Some(0.0));
}

#[test]
fn fresh_yeast_resolves_water_and_scales_activity_by_dry_solids() {
    let recipe = kerotakis_core::material::lookup("Frischhefe", Some("de"))
        .expect("localized fresh yeast recipe");
    let expansion = recipe.expand(10.0, 0).expect("positive dose");
    let water = expansion
        .components
        .iter()
        .find(|component| component.species_id == "water")
        .expect("resolved moisture");
    let catalase = expansion
        .components
        .iter()
        .find(|component| component.species_id == "catalase")
        .expect("activity proxy");
    assert!((water.amount - 7.0).abs() < 1e-12);
    assert!((catalase.amount - 0.000_003).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 2.999_997).abs() < 1e-12);
    assert!(recipe.matches("compressed yeast", Some("en")));
}

#[test]
fn familiar_powders_expand_to_the_existing_solver_species() {
    for (name, language, expected) in [
        ("Natron", Some("de"), "NaHCO3"),
        ("Waschsoda", Some("de"), "Na2CO3"),
        ("Speisestärke", Some("de"), "starch"),
        ("bicarbonate of soda", Some("en"), "NaHCO3"),
    ] {
        let recipe = kerotakis_core::material::lookup(name, language).expect(name);
        let expansion = recipe.expand(10.0, 0).expect("fixed expansion");
        assert_eq!(expansion.components.len(), 1);
        assert_eq!(expansion.components[0].species_id, expected);
        assert!((expansion.components[0].amount - 10.0).abs() < 1e-12);
        assert!(expansion.unresolved_amount.abs() < 1e-12);
    }
}

#[test]
fn familiar_solid_objects_expand_exactly_to_solver_species() {
    for (name, language, expected) in [
        ("Tafelsalz", Some("de"), "NaCl"),
        ("Kreidestück", Some("de"), "CaCO3"),
        ("Magnesiumband", Some("de"), "Mg"),
        ("Zinkstreifen", Some("de"), "Zn"),
        ("Eisennagel", Some("de"), "Fe"),
        ("Kupferdraht", Some("de"), "Cu"),
        ("aluminum foil", Some("en"), "Al"),
    ] {
        let recipe = kerotakis_core::material::lookup(name, language).expect(name);
        let expansion = recipe.expand(5.0, 0).expect("fixed expansion");
        assert_eq!(expansion.components.len(), 1, "{name}");
        assert_eq!(expansion.components[0].species_id, expected, "{name}");
        assert!((expansion.components[0].amount - 5.0).abs() < 1e-12);
        assert!(expansion.unresolved_amount.abs() < 1e-12);
    }
}

#[test]
fn familiar_object_addition_preserves_recipe_and_solid_inventory() {
    let op = parse_op("add v1 Zinkstreifen 6.538g")
        .expect("valid localized object command")
        .expect("operator");
    let mut bench = Bench::new();
    let events = bench.step(op).expect("add zinc strip");

    assert!(events.iter().any(|event| matches!(
        event,
        Event::MaterialAdded { recipe_id, components, .. }
            if recipe_id == "school/zinc-strip"
                && components.len() == 1
                && components[0].species == SpeciesId::new("Zn")
    )));
    let zinc = bench.vessels[0].moles_of(&SpeciesId::new("Zn")).0;
    assert!(
        (zinc - 0.1).abs() < 2e-6,
        "6.538 g Zn should be about 0.1 mol, got {zinc}"
    );
}

#[test]
fn steel_wool_keeps_its_alloy_remainder_explicit() {
    let recipe = kerotakis_core::material::lookup("Stahlwolle", Some("de"))
        .expect("localized steel-wool surrogate");
    let expansion = recipe.expand(10.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "Fe");
    assert!((expansion.components[0].amount - 9.8).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 0.2).abs() < 1e-12);
}

#[test]
fn epsom_salt_is_one_dry_hydrate_species_not_premixed_liquid_water() {
    let recipe = kerotakis_core::material::lookup("Bittersalz", Some("de"))
        .expect("localized Epsom-salt recipe");
    let expansion = recipe.expand(24.6471, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "epsomite");
    assert!((expansion.components[0].amount - 24.6471).abs() < 1e-12);
    assert!(expansion.unresolved_amount.abs() < 1e-12);
    assert!(
        expansion
            .components
            .iter()
            .all(|component| component.species_id != "water"),
        "crystal water must remain in the hydrate formula until dissolution"
    );
}

#[test]
fn ambiguous_bare_salt_is_not_claimed_by_the_table_salt_recipe() {
    let table_salt =
        kerotakis_core::material::lookup("Tafelsalz", Some("de")).expect("localized table salt");
    assert!(!table_salt.matches("Salz", Some("de")));
    assert!(!table_salt.matches("salt", Some("en")));
}

#[test]
fn hand_soap_and_dish_soap_are_distinct_localized_materials() {
    let hand = kerotakis_core::material::lookup("Flüssigseife", Some("de"))
        .expect("liquid hand-soap alias");
    let dish = kerotakis_core::material::lookup("Spülmittel", Some("de")).expect("dish-soap alias");
    assert_eq!(hand.canonical_key, "liquid_hand_soap");
    assert_eq!(dish.canonical_key, "dish_soap");
    assert_ne!(hand.id, dish.id);

    let expansion = hand.expand(20.0, 0).expect("fixed expansion");
    assert!((expansion.components[0].amount - 15.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 5.0).abs() < 1e-12);
    assert!(
        hand.roles.iter().any(|r| matches!(
            r,
            kerotakis_core::material::MaterialRole::FoamStabilizer { .. }
        )),
        "hand soap retains gas as foam"
    );
    assert!(
        hand.roles.iter().any(|r| matches!(
            r,
            kerotakis_core::material::MaterialRole::SurfaceTensionReducer { .. }
        )),
        "hand soap lowers water surface tension"
    );
}

#[test]
fn rubbing_alcohol_keeps_its_labelled_volume_basis() {
    let recipe = kerotakis_core::material::lookup("Isopropanol 70%", Some("de"))
        .expect("localized rubbing-alcohol recipe");
    assert_eq!(recipe.basis, MaterialBasis::VolumeFraction);
    let expansion = recipe.expand(100.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 2);
    assert!((expansion.components[0].amount - 70.0).abs() < 1e-12);
    assert!((expansion.components[1].amount - 30.0).abs() < 1e-12);

    let op = parse_op("add v1 Isopropanol_70% 100mL")
        .expect("valid material command")
        .expect("operator");
    let mut bench = Bench::new();
    let events = bench.step(op).expect("add rubbing alcohol");
    assert!(events.iter().any(|event| matches!(event,
        Event::MaterialAdded { basis: MaterialBasis::VolumeFraction, total_amount, components, .. }
            if (*total_amount - 100.0).abs() < 1e-12 && components.len() == 2
    )));
    let vessel = &bench.vessels[0];
    assert!(vessel.moles_of(&SpeciesId::new("isopropanol")).0 > 0.9);
    assert!(vessel.moles_of(&SpeciesId::new("water")).0 > 1.6);
}

#[test]
fn cola_keeps_unknown_ingredients_explicit() {
    let cola =
        kerotakis_core::material::lookup("Cola", Some("de")).expect("localized cola surrogate");
    let expansion = cola.expand(104.0, 0).expect("fixed expansion");
    let resolved: f64 = expansion.components.iter().map(|part| part.amount).sum();
    assert!((resolved + expansion.unresolved_amount - 104.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 11.284).abs() < 1e-12);
    assert!(expansion
        .components
        .iter()
        .any(|part| part.species_id == "CO2"));
    assert!(expansion
        .components
        .iter()
        .any(|part| part.species_id == "H3PO4"));
}

// --- BRD-014 checkpoints 34-37: wax, paper, flour, dough, juice, glass.

/// Candle wax was conserved whole because "no component of it is an
/// installed species" — and KID-12 installed one. The recipe now resolves
/// 92% of the dose as paraffin, one representative chain length standing
/// for a C20-C40 blend, and conserves the stearic acid, dye and scent
/// that still have no molecule here.
///
/// The rewrite is KID-20's rule applied to the lot assumptions: a reason
/// that has expired must not be left on the shelf reading as current.
#[test]
fn candle_wax_resolves_its_paraffin_and_conserves_the_blend() {
    let recipe =
        kerotakis_core::material::lookup("Kerzenwachs", Some("de")).expect("localized candle wax");
    assert_eq!(recipe.canonical_key, "candle_wax");
    let expansion = recipe.expand(25.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "paraffin");
    assert!((expansion.components[0].amount - 23.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 2.0).abs() < 1e-12);
    assert!(
        recipe.lot_assumptions.iter().any(|assumption| {
            assumption.contains("C20") && assumption.contains("teaching stand-in")
        }),
        "one chain length standing for a blend must be stated, not implied"
    );
}

/// The bare words a candle is usually called by are deliberately not claimed
/// as MATERIAL names: beeswax and paraffin wax are different materials, and
/// a candle is a wick-and-flame object the bench does not have. `paraffin`
/// is now a species, which is a different namespace and a different claim —
/// asking for it gets the pure alkane, not this blend.
#[test]
fn bare_wax_paraffin_and_candle_remain_unclaimed() {
    let wax = kerotakis_core::material::lookup("Kerzenwachs", Some("de")).expect("candle wax");
    for (name, language) in [
        ("Wachs", Some("de")),
        ("wax", Some("en")),
        ("Paraffin", Some("de")),
        ("paraffin", Some("en")),
        ("Kerze", Some("de")),
        ("candle", Some("en")),
    ] {
        assert!(!wax.matches(name, language), "{name} must stay unclaimed");
    }
}

/// The contract that matters is not the ROLE, it is the rule the role
/// exists to enforce: matter the engine holds must never be reported as
/// absent. KID-12 resolved the last two recipes that carried
/// `ConservedUnresolvedSolid` — wax became paraffin, paper became
/// cellulose — so the check moves to where the matter went. It is still
/// in the vessel, still named, and now named better.
///
/// The role itself remains supported and validated (a recipe declaring it
/// must be fully unresolved, which is why these two had to give it up);
/// the next material with nothing installed will use it again.
#[test]
fn resolved_matter_is_still_visible_and_no_recipe_claims_the_role_twice() {
    let mut bench = Bench::new();
    let op = parse_op("add v1 Kerzenwachs 20g")
        .expect("valid material command")
        .expect("operator");
    bench.step(op).expect("add wax");
    let vessel = &bench.vessels[0];

    // The 8% with no molecule is still conserved and still pinned to its
    // recipe: resolving most of a material must not quietly drop the rest.
    assert_eq!(vessel.unresolved_materials.len(), 1);
    assert!((vessel.unresolved_materials[0].amount - 1.6).abs() < 1e-12);
    // And the 92% is in the ledger as a species, which is the whole point.
    assert!((vessel.moles_of(&SpeciesId::new("paraffin")).0 - 18.4 / 352.691).abs() < 1e-9);

    let observed = kerotakis_core::appearance::observe(vessel);
    assert!(
        observed.words.contains("paraffin"),
        "the wax must still be visible: {}",
        observed.words
    );
}

/// Paper is cellulose, and cellulose IS in the registry — the recipe's
/// old lot assumption said otherwise long after that stopped being true.
/// KID-12 resolves 85% of the sheet as cellulose so that a sheet of paper
/// can burn, and conserves the filler, sizing and coating that vary by
/// grade and have no molecule here.
#[test]
fn paper_resolves_its_cellulose_and_conserves_the_filler() {
    let recipe = kerotakis_core::material::lookup("Papier", Some("de")).expect("localized paper");
    assert_eq!(recipe.canonical_key, "paper_sheet");
    assert_eq!(recipe.name, "paper");
    assert!(recipe.matches("sheet of paper", Some("en")));
    let expansion = recipe.expand(4.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "cellulose");
    assert!((expansion.components[0].amount - 3.4).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 0.6).abs() < 1e-12);
    assert!(
        recipe
            .lot_assumptions
            .iter()
            .any(|assumption| assumption.contains("cellulose")),
        "the substance must be named, not merely omitted"
    );

    let op = parse_op("add v1 Papier 4g")
        .expect("valid material command")
        .expect("operator");
    let mut bench = Bench::new();
    let events = bench.step(op).expect("add paper");
    assert!(events.iter().any(|event| matches!(
        event,
        Event::MaterialAdded { recipe_id, components, unresolved_amount, .. }
            if recipe_id == "household/paper-sheet"
                && components.len() == 1
                && (*unresolved_amount - 0.6).abs() < 1e-12
    )));
    let observed = kerotakis_core::appearance::observe(&bench.vessels[0]);
    assert!(observed.words.contains("cellulose"), "{}", observed.words);
}

/// White wheat flour resolves the starch a school iodine test actually finds,
/// and conserves the protein, moisture, fibre, lipid and ash that no
/// installed species describes.
#[test]
fn wheat_flour_resolves_its_starch_and_conserves_the_remainder() {
    let recipe = kerotakis_core::material::lookup("Mehl", Some("de")).expect("localized flour");
    assert_eq!(recipe.canonical_key, "wheat_flour");
    assert!(recipe.matches("flour", Some("en")));
    let expansion = recipe.expand(50.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "starch");
    assert!((expansion.components[0].amount - 35.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 15.0).abs() < 1e-12);
    assert!(
        expansion
            .components
            .iter()
            .all(|component| component.species_id != "water"),
        "sorbed flour moisture must not become free liquid water"
    );
}

/// A dough is wet, but its water is held in the flour. Resolving it would
/// put a pool of free liquid in the beaker that a real dough never releases,
/// so the water stays inside the conserved remainder and the boundary is
/// stated rather than approximated.
#[test]
fn dough_keeps_its_water_out_of_the_vessel_s_free_liquid() {
    let recipe = kerotakis_core::material::lookup("Teig", Some("de")).expect("localized dough");
    assert_eq!(recipe.canonical_key, "flour_water_dough");
    let expansion = recipe.expand(100.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "starch");
    assert!((expansion.components[0].amount - 42.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 58.0).abs() < 1e-12);

    let op = parse_op("add v1 Teig 100g")
        .expect("valid material command")
        .expect("operator");
    let mut bench = Bench::new();
    bench.step(op).expect("add dough");
    let vessel = &bench.vessels[0];
    assert!(
        vessel.liquid_volume().0 < 1e-12,
        "a dough in a dry beaker is not a beaker of water"
    );
    assert!(vessel.moles_of(&SpeciesId::new("starch")).0 > 0.0);
}

/// Apple juice's sugar is mostly fructose and glucose, and neither is an
/// installed species. The surrogate resolves only the sucrose that really is
/// sucrose and leaves the rest — including the malic acid that makes juice
/// tart — conserved and explicitly unmodelled.
#[test]
fn apple_juice_resolves_only_the_sugar_it_can_honestly_name() {
    // KID-20: this test used to hold that apple juice resolved *one* sugar
    // and no acid, because fructose, glucose and malic acid were not in the
    // registry when it was written. All three are now, so what it holds has
    // moved: the juice resolves each sugar as itself in the cited
    // proportions and carries the acid its tartness is actually made of.
    // What has not moved is the rule underneath — the juice must never
    // borrow an acid the engine merely happens to have.
    let recipe =
        kerotakis_core::material::lookup("Apfelsaft", Some("de")).expect("localized apple juice");
    let expansion = recipe.expand(100.0, 0).expect("fixed expansion");
    let resolved: f64 = expansion.components.iter().map(|part| part.amount).sum();
    assert!((resolved + expansion.unresolved_amount - 100.0).abs() < 1e-12);
    let amount = |species: &str| -> f64 {
        expansion
            .components
            .iter()
            .find(|part| part.species_id == species)
            .map_or(0.0, |part| part.amount)
    };
    // Fructose first, then glucose, then sucrose: the order the cited
    // composition puts them in, which is the point of resolving them apart.
    assert!(amount("fructose") > amount("glucose"));
    assert!(amount("glucose") > amount("sucrose"));
    assert!(
        amount("malic_acid") > 0.0,
        "the tartness is a real component"
    );

    let op = parse_op("add v1 Apfelsaft 100mL")
        .expect("valid material command")
        .expect("operator");
    let mut bench = Bench::new();
    bench.step(op).expect("add apple juice");
    let vessel = &bench.vessels[0];
    assert!(vessel.moles_of(&SpeciesId::new("water")).0 > 5.0);
    assert!(vessel.moles_of(&SpeciesId::new("malic_acid")).0 > 0.0);
    // Still no borrowed acid: computing a pH from the wrong molecule would
    // be worse than the honest refusal the aqueous engine gives for malate.
    for acid in ["CH3COOH", "H3PO4", "HCl", "H2SO4"] {
        assert!(
            vessel.moles_of(&SpeciesId::new(acid)).0 < 1e-12,
            "apple juice must not borrow {acid} for its tartness"
        );
    }
}

/// Glass is silica-dominant and unreactive in the terms the aqueous engine
/// models. Its network modifiers stay conserved rather than becoming free
/// oxides that would invent an alkaline dissolution.
#[test]
fn soda_lime_glass_resolves_silica_and_conserves_its_modifiers() {
    let recipe = kerotakis_core::material::lookup("Glas", Some("de")).expect("localized glass");
    assert_eq!(recipe.canonical_key, "glass");
    assert!(recipe.matches("window glass", Some("en")));
    let expansion = recipe.expand(100.0, 0).expect("fixed expansion");
    assert_eq!(expansion.components.len(), 1);
    assert_eq!(expansion.components[0].species_id, "SiO2");
    assert!((expansion.components[0].amount - 73.0).abs() < 1e-12);
    assert!((expansion.unresolved_amount - 27.0).abs() < 1e-12);
    for modifier in ["CaO", "MgO"] {
        assert!(
            expansion
                .components
                .iter()
                .all(|component| component.species_id != modifier),
            "{modifier} in a glass network is not {modifier} in a beaker"
        );
    }
    assert!(matches!(
        recipe.physical_form,
        kerotakis_core::material::MaterialPhysicalForm::CompositeObject { geometry: Some(_) }
    ));
}

/// Named chalk in named vinegar fizzes (checkpoint 27). Named glass in the
/// same vinegar does nothing, and the acid is still all there afterwards —
/// the contrast is computed, not narrated.
#[test]
fn glass_in_vinegar_is_unreactive_where_chalk_fizzes() {
    let mut bench = Bench::new();
    for command in ["add v1 Essig 50mL", "add v1 Glas 10g"] {
        let op = parse_op(command)
            .unwrap_or_else(|error| panic!("parse {command}: {error}"))
            .expect("operator");
        let events = bench
            .step(op)
            .unwrap_or_else(|error| panic!("{command}: {error}"));
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, Event::ReactionOccurred { .. })),
            "{command} must not react"
        );
    }
    let vessel = &bench.vessels[0];
    let acid = vessel.moles_of(&SpeciesId::new("CH3COOH")).0
        + vessel.moles_of(&SpeciesId::new("CH3COO-")).0;
    assert!(
        acid > 0.03,
        "the vinegar's acetic acid is untouched: {acid}"
    );
    assert!(vessel.moles_of(&SpeciesId::new("CO2")).0 < 1e-12);
    assert!((vessel.moles_of(&SpeciesId::new("SiO2")).0 - 7.3 / 60.084).abs() < 1e-6);
}

/// Unknown material names still report themselves as unknown materials
/// rather than as unknown species.
#[test]
fn a_material_this_tranche_did_not_claim_still_refuses_clearly() {
    let error = parse_op_typed("add v1 Wachs 10g").expect_err("bare wax is unclaimed");
    assert_eq!(error.kind, ParseErrorKind::UnknownSpecies);
}

/// KID-1: a bottle nobody can type is a bottle that is not on the shelf.
///
/// The `.lab` grammar splits on whitespace, so `household vinegar` — which
/// was the *only* English alias the vinegar recipe carried — could never be
/// written down. Thirty of the fifty shipped recipes had that shape, and
/// twelve of the thirty children's activities in `KIDS.md` died on it. Every
/// recipe must now be reachable by at least one whitespace-free spelling of
/// every name it advertises.
#[test]
fn every_recipe_name_has_a_writable_spelling_that_resolves() {
    for recipe in kerotakis_core::material::all() {
        let mut names = vec![recipe.canonical_key.clone(), recipe.name.clone()];
        names.extend(recipe.aliases.values().flatten().cloned());
        for name in names {
            let writable = name.replace(char::is_whitespace, "_");
            let resolved = kerotakis_core::material::lookup(&writable, None)
                .unwrap_or_else(|| panic!("'{writable}' (from '{name}') resolves to no recipe"));
            assert_eq!(
                resolved.canonical_key, recipe.canonical_key,
                "'{writable}' resolved to the wrong recipe"
            );
            // The amount must be written in the recipe's own basis, or the
            // grammar refuses on the unit rather than on the name — which
            // is a different (and correct) refusal.
            let unit = match recipe.basis {
                MaterialBasis::MassFraction => "g",
                MaterialBasis::MoleFraction => "mol",
                MaterialBasis::VolumeFraction => "mL",
            };
            assert!(
                parse_op(&format!("add v1 {writable} 1{unit}")).is_ok(),
                "'{writable}' is not accepted by the add grammar"
            );
        }
    }
}

/// The same normalization must not make two different bottles answer to one
/// name, and must not shadow a species key.
#[test]
fn no_recipe_name_collides_after_normalization() {
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    for recipe in kerotakis_core::material::all() {
        let mut names = vec![recipe.canonical_key.clone(), recipe.name.clone()];
        names.extend(recipe.aliases.values().flatten().cloned());
        for name in names {
            let writable = name.replace(char::is_whitespace, "_");
            assert!(
                kerotakis_core::species::lookup_key(&writable).is_none(),
                "material name '{writable}' shadows a species key"
            );
            if let Some(other) = seen.insert(writable.to_lowercase(), recipe.canonical_key.clone())
            {
                assert_eq!(
                    other, recipe.canonical_key,
                    "two recipes answer to the same writable name"
                );
            }
        }
    }
}

/// KID-20: a drink that reports no acidity is a drink the bench lies about.
///
/// `apple_juice` resolved to water and sucrose and nothing else, so a pH map
/// of the kitchen reported *nothing at all* for it (KIDS.md, K50). The
/// recipe explained the omission — "malic acid ... is not in the registry"
/// — and that sentence had since stopped being true, which is the worse
/// failure of the two: a reason that has expired reads as current.
///
/// The list is explicit because a recipe is a curation act: adding a drink
/// means deciding what its acidity is made of, and this is where that
/// decision is recorded.
#[test]
fn every_drink_recipe_carries_the_acid_its_taste_is_made_of() {
    // Species the registry ships that are acids in the sense a tongue means.
    const ACIDS: &[&str] = &[
        "CO2",
        "H3PO4",
        "CH3COOH",
        "citric_acid",
        "malic_acid",
        "ascorbic_acid",
        "H2C2O4",
        "HCl",
        "H2SO4",
    ];
    for key in [
        "apple_juice",
        "cola_drink",
        "sparkling_water",
        "white_vinegar_5_percent",
    ] {
        let recipe = kerotakis_core::material::lookup(key, None)
            .unwrap_or_else(|| panic!("{key} is on the shelf"));
        assert!(
            recipe
                .components
                .iter()
                .any(|component| ACIDS.contains(&component.species_id.as_str())),
            "{key} has no acid component, so it can report no acidity: {:?}",
            recipe
                .components
                .iter()
                .map(|c| c.species_id.as_str())
                .collect::<Vec<_>>()
        );
    }
}

/// KID-20: blue vitriol is blue.
///
/// Copper(II) sulfate pentahydrate carried the appearance string "deep blue
/// crystals" and no sRGB, so the appearance layer fell back to its default
/// pale grey and described the product of "grow blue crystals" as white.
#[test]
fn the_blue_salt_is_drawn_blue() {
    let data = kerotakis_core::species::lookup_key("chalcanthite").expect("chalcanthite ships");
    let colour = data.colour.expect("chalcanthite has a reviewed swatch");
    assert!(
        colour.b > colour.r && colour.b > colour.g,
        "blue vitriol must be bluest in blue: {colour:?}"
    );
}

/// KID-10: vinegar smells of vinegar.
///
/// The odour table has held `CH3COOH` since it was written, and `smell` on a
/// beaker of vinegar answered "no odour a careful waft detects" — because
/// the aqueous solver had already turned the acetic acid into `CH3COO-`, and
/// the table is keyed on the acid. This is the third model caught looking a
/// species up by a key the solver replaces (curdling was the first), so the
/// family test now lives in `species::same_bronsted_family`.
#[test]
fn a_beaker_of_vinegar_smells_of_vinegar() {
    let op = parse_op("add v1 white_vinegar_5_percent 30mL")
        .expect("valid material command")
        .expect("operator");
    let mut bench = Bench::new();
    bench.step(op).expect("add vinegar");
    let vessel = &bench.vessels[0];
    let wafted = kerotakis_core::senses::waft(vessel);
    assert!(
        wafted.iter().any(|odour| odour.species == "CH3COOH"),
        "a waft over vinegar must find acetic acid: {:?}",
        wafted.iter().map(|o| o.species).collect::<Vec<_>>()
    );
}

/// The family rule must not over-reach: two species that merely share some
/// elements are not one acid and its conjugate base.
#[test]
fn the_bronsted_family_is_a_family_and_not_a_neighbourhood() {
    use kerotakis_core::species::same_bronsted_family;
    assert!(same_bronsted_family("CH3COOH", "CH3COO-"));
    assert!(same_bronsted_family("H3PO4", "H2PO4-"));
    assert!(same_bronsted_family("NH3", "NH4+"));
    // Same elements, different skeletons.
    assert!(!same_bronsted_family("CH3COOH", "H2C2O4"));
    assert!(!same_bronsted_family("water", "H2O2"));
    assert!(!same_bronsted_family("CO2", "HCO3-"));
}

/// The aqueous tail books a protonation split BY SPECIES KEY, so a
/// conjugate pair has to exist as two registry keys before any database
/// can divide a total between them. `(CH3COOH, CH3COO-)` is the pair that
/// shape was written for; `(lactic_acid, lactate)` is now the second, and
/// this test is what keeps the two rows agreeing with each other.
#[test]
fn lactate_and_lactic_acid_are_one_conjugate_pair() {
    use kerotakis_core::species::{lookup_key, same_bronsted_family, Phase};

    let acid = lookup_key("lactic_acid").expect("lactic acid is in the registry");
    let base = lookup_key("lactate").expect("the lactate ion is in the registry");
    assert!(same_bronsted_family("lactic_acid", "lactate"));
    assert_eq!(base.formula, "C3H5O3-");
    assert_eq!(base.standard_phase, Phase::Aqueous);
    assert!(
        (base.molar_mass - (acid.molar_mass - 1.008)).abs() < 5e-3,
        "the anion is the acid less one proton: {} against {}",
        base.molar_mass,
        acid.molar_mass
    );

    // Verified against PubChem CID 91435 (the anion) and CID 612 (the
    // acid): one skeleton block, one stereo block, and a protonation
    // character that is the only difference between them — which is
    // exactly the shape acetate takes against acetic acid.
    let mut blocks = base.inchikey.split('-');
    let skeleton = blocks.next().expect("a skeleton block");
    let stereo = blocks.next().expect("a stereo block");
    let protonation = blocks.next().expect("a protonation character");
    assert_eq!(blocks.next(), None, "an InChIKey has three blocks");
    assert_eq!(skeleton, "JVTAAEKCZFNVCJ");
    assert_eq!(
        protonation, "M",
        "M is the -1 anion; N would be the neutral acid"
    );
    let acetate = lookup_key("CH3COO-").expect("acetate is in the registry");
    assert_eq!(
        stereo,
        acetate
            .inchikey
            .split('-')
            .nth(1)
            .expect("acetate's stereo block"),
        "the anion's stereo block must assert no stereochemistry, as acetate's does"
    );
    assert_eq!(stereo, "UHFFFAOYSA");

    // And the pair may not disagree with itself. The acid deliberately
    // asserts no InChIKey at all, because fermentation lactic acid is a
    // mixture of the L-(+) and D-(-) forms; an anion claiming one form
    // would be a stereochemical claim its own parent declines to make.
    assert!(
        acid.inchikey.is_empty(),
        "lactic acid asserts no stereochemistry, so neither may the anion"
    );
}

/// Every gram of milk is still accounted for after the serum minerals came
/// out of the unresolved balance. This is the invariant the schema
/// validator enforces on the source document, pinned here on the runtime
/// recipe and on a real dispensed mass, because the two halves of the
/// number are edited in different files.
#[test]
fn the_milk_recipe_accounts_for_every_gram() {
    use kerotakis_core::species::{lookup_key, Phase};

    let recipe = kerotakis_core::material::lookup("whole_milk", None).expect("the milk recipe");
    let resolved: f64 = recipe.components.iter().map(|c| c.fraction.lower).sum();
    let unresolved = recipe
        .unresolved_fraction
        .expect("a declared conserved balance");
    assert!(
        (resolved + unresolved.lower - 1.0).abs() < 1e-6,
        "components {resolved} plus unresolved {} is not one",
        unresolved.lower
    );
    assert!(
        (resolved + unresolved.upper - 1.0).abs() < 1e-6,
        "components {resolved} plus unresolved {} is not one",
        unresolved.upper
    );

    let expansion = recipe.expand(103.0, 0).expect("100 mL of milk by mass");
    let total: f64 =
        expansion.components.iter().map(|c| c.amount).sum::<f64>() + expansion.unresolved_amount;
    assert!(
        (total - 103.0).abs() < 1e-6,
        "103 g of milk expanded to {total} g"
    );

    // The serum buffer itself: six ions, each present and each aqueous.
    // Bare ions rather than weighed salts, because milk serum is an ion
    // mixture and because these are the keys the aqueous tail books its
    // own solved element totals back into.
    for key in ["K+", "Na+", "Ca+2", "Cl-", "H2PO4-", "C6H5O7-3"] {
        let component = recipe
            .components
            .iter()
            .find(|c| c.species_id == key)
            .unwrap_or_else(|| panic!("milk must carry {key}"));
        assert!(component.fraction.lower > 0.0, "{key} is a real amount");
        assert_eq!(
            lookup_key(key).expect("a registry species").standard_phase,
            Phase::Aqueous,
            "{key} is a dissolved ion"
        );
    }
    // Water stays first: two tests in this workspace read the expansion by
    // index, and the expansion order is the recipe order.
    assert_eq!(recipe.components[0].species_id, "water");
}

/// KID-10: the calcium a child actually owns colours a flame.
///
/// `Ca+2` and `Ca(OH)2` carried a flame colour and `CaCl2` did not, so the
/// de-icing salt in the cupboard — the one a flame-test activity reaches for
/// — answered "nothing happens". Calcium is the one metal in that experiment
/// a household has.
#[test]
fn every_calcium_salt_on_the_shelf_colours_the_flame() {
    for key in ["CaCl2", "CaCO3", "CaO", "gypsum"] {
        let data = kerotakis_core::species::lookup_key(key).unwrap_or_else(|| panic!("{key}"));
        assert!(
            data.flame_colour.is_some(),
            "{key} carries calcium and must colour a flame"
        );
    }
}

/// K13/K50: lemon juice, and the acid that can be measured.
///
/// The shelf had no lemon juice at all, so the invisible-ink row could not
/// be run. It now resolves the citric acid its sourness is made of — and
/// unlike this shelf's apple juice, that acid computes its own pH, because
/// minteq.v4 defines a citrate species and nothing defines a malate. Same
/// shelf, same kind of juice, same kind of acid, and one of them can be
/// measured.
#[test]
fn lemon_juice_resolves_the_acid_that_can_be_speciated() {
    let recipe = kerotakis_core::material::lookup("Zitronensaft", Some("de"))
        .expect("localized lemon juice");
    assert_eq!(recipe.canonical_key, "lemon_juice");
    let expansion = recipe.expand(100.0, 0).expect("fixed expansion");
    let citric = expansion
        .components
        .iter()
        .find(|part| part.species_id == "citric_acid")
        .expect("the sourness is citric acid");
    assert!((citric.amount - 4.7).abs() < 1e-9, "{}", citric.amount);

    // Vitamin C is deliberately NOT resolved, and the reason is written
    // down: no database defines an ascorbate, so resolving it would put an
    // undissolved grain in the glass and call it vitamin C.
    assert!(
        !expansion
            .components
            .iter()
            .any(|part| part.species_id == "ascorbic_acid"),
        "vitamin C stays in the remainder until it can dissolve"
    );
    assert!(
        recipe.lot_assumptions.iter().any(|assumption| {
            assumption.contains("vitamin C") && assumption.contains("wrong mechanism")
        }),
        "and the choice against the obvious one has to say why"
    );
}

/// A recipe may not claim a word its own lot assumptions decline.
///
/// `table_salt` says in writing that *"the bare words salt and Salz remain
/// unclaimed because they name a chemical class"*, and `candle_wax` says
/// the same of *wax*. Those are deliberate refusals with reasons.
///
/// A systematic pass adding bare everyday aliases — the one that gave
/// English the words German already had — nearly added `salt` anyway. It
/// missed because `table_salt` is built by a different helper and the
/// pattern did not match, which is luck rather than judgement: nothing
/// checked the refusals, and the author (me) was relying on remembering
/// them. This is that check.
#[test]
fn no_recipe_claims_a_word_it_has_declined_in_writing() {
    let mut violations = Vec::new();
    for recipe in kerotakis_core::material::all() {
        // The sentences that decline a word all say so with "unclaimed".
        let refusals: Vec<&String> = recipe
            .lot_assumptions
            .iter()
            .filter(|assumption| assumption.contains("unclaimed"))
            .collect();
        if refusals.is_empty() {
            continue;
        }
        for aliases in recipe.aliases.values() {
            for alias in aliases {
                let word = alias.to_lowercase();
                // Only single bare words are ever declined this way; a
                // compound alias like "table salt" is not the claim being
                // refused.
                if word.contains(' ') || word.contains('_') {
                    continue;
                }
                for refusal in &refusals {
                    let text = refusal.to_lowercase();
                    if text.contains(&format!("words {word} "))
                        || text.contains(&format!("word {word} "))
                        || text.contains(&format!("and {word} remain"))
                        || text.contains(&format!("bare {word} remains"))
                    {
                        violations.push(format!(
                            "{} claims '{alias}' and its own lot assumption declines it: {refusal}",
                            recipe.canonical_key
                        ));
                    }
                }
            }
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}
