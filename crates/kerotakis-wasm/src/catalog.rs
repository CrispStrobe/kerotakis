//! Browser shelf catalog JSON serialization (species, material recipes, and stocks).

pub(crate) fn species_catalog_json() -> String {
    let mut list: Vec<serde_json::Value> = kerotakis_core::species::all_species()
            .into_iter()
            .map(|s| {
                let (hazards, assessed) = kerotakis_safety::hazard_assessment(s.key);
                let (srgb, solution_srgb) = kerotakis_core::species::shelf_swatch(s);
                let composition = kerotakis_core::stoich::parse_formula(s.formula).ok();
                serde_json::json!({
                    "key": s.key,
                    "name": s.name,
                    "formula": s.formula,
                    "phase": s.standard_phase,
                    "appearance": s.appearance,
                    "srgb": srgb,
                    "solution_srgb": solution_srgb,
                    "flame": s.flame_colour,
                        "density": s.density,
                    // GUI-099: the room one mole of the substance takes up,
                    // derived here from the same registry mass and density
                    // the bench uses rather than recomputed in TypeScript,
                    // so a deposit can be sized by molar volume even after
                    // the solid has left the vessel and its scene row with
                    // it. Additive: an older bridge omits it and the client
                    // keeps its typical-ionic-solid fallback.
                    "molar_volume_l_per_mol": s.molar_volume_l_per_mol(),
                    "provenance": s.provenance,
                    "hazards": hazards,
                    "hazard_assessed": assessed,
                    "reactive_groups": kerotakis_safety::groups(s.key),
                    "elements": composition.as_ref().map(|f| &f.counts),
                    "charge": composition.as_ref().map(|f| f.charge),
                    // KID-8: a pH-dependent pigment is an indicator to the
                    // shelf's role derivation, however many forms it has.
                    "indicator": kerotakis_core::indicator::is_ph_dependent(s.key),
                    // Water is the solvent the aqueous engine is written
                    // around, which is why it is not in the organic list.
                    "solvent": kerotakis_core::nonaqueous::KNOWN_SOLVENTS.contains(&s.key)
                        || s.key == "water",
                    "enzyme_family": kerotakis_core::enzyme::profile(s.key).map(|profile| match profile.family {
                        kerotakis_core::enzyme::EnzymeFamily::Lactase => "lactase",
                        kerotakis_core::enzyme::EnzymeFamily::Protease => "protease",
                        kerotakis_core::enzyme::EnzymeFamily::Lipase => "lipase",
                        kerotakis_core::enzyme::EnzymeFamily::Catalase => "catalase",
                        kerotakis_core::enzyme::EnzymeFamily::Pepsin => "pepsin",
                        kerotakis_core::enzyme::EnzymeFamily::Bromelain => "bromelain",
                    }),
                    // Catalase owns a stoichiometric kinetic reaction. The
                    // other families expose bounded activity inside conserved
                    // food material without inventing product inventories.
                    "capability": kerotakis_core::enzyme::profile(s.key).map(|_| {
                        if s.key == "catalase" { "modeled_reaction" } else { "modeled_activity" }
                    }),
                })
            })
            .collect();
    list.extend(kerotakis_core::material::all().into_iter().map(|recipe| {
        let pigment_swatch =
            kerotakis_core::material::pigment_swatch(&recipe).map(|rgb| [rgb.r, rgb.g, rgb.b]);
        let phase = match recipe.physical_form {
            kerotakis_data::MaterialPhysicalForm::HomogeneousLiquid
            | kerotakis_data::MaterialPhysicalForm::Suspension => "liquid",
            kerotakis_data::MaterialPhysicalForm::GasMixture => "gas",
            _ => "solid",
        };
        let component_species = recipe
            .components
            .iter()
            .filter_map(|component| {
                kerotakis_core::species::lookup(&kerotakis_core::SpeciesId::new(
                    &component.species_id,
                ))
            })
            .collect::<Vec<_>>();
        let formula = component_species
            .iter()
            .map(|species| species.formula)
            .collect::<Vec<_>>()
            .join(" + ");
        let swatch = component_species.iter().find_map(|species| {
            let (reflective, solution) = kerotakis_core::species::shelf_swatch(species);
            solution.or(reflective)
        });
        let mut hazards = std::collections::BTreeSet::new();
        let mut assessed = recipe.unresolved_fraction.is_none();
        for species in &component_species {
            let (component_hazards, component_assessed) =
                kerotakis_safety::hazard_assessment(species.key);
            hazards.extend(component_hazards.into_iter().map(str::to_string));
            assessed &= component_assessed;
        }
        serde_json::json!({
            "key": recipe.canonical_key,
            "name": recipe.name,
            "formula": formula,
            "phase": phase,
            "appearance": recipe.preparation,
            "srgb": pigment_swatch,
            "solution_srgb": if pigment_swatch.is_none() { swatch } else { None },
            "flame": serde_json::Value::Null,
            "density": recipe.bulk_density.map(|record| record.value),
            "provenance": recipe.evidence.source_id,
            "hazards": hazards,
            "hazard_assessed": assessed,
            "material": true,
            // BRD-002: keep the browser's explanation on the same
            // registry authority as expansion. These are structured
            // values rather than pre-rendered CLI prose so the client
            // can localise labels without translating evidence.
            "material_details": {
                "basis": recipe.basis,
                "confidence": recipe.confidence,
                "components": recipe.components.iter().map(|component| {
                    serde_json::json!({
                        "key": component.species_id,
                        "lower": component.fraction.lower,
                        "upper": component.fraction.upper,
                    })
                }).collect::<Vec<_>>(),
                "unresolved": recipe.unresolved_fraction.map(|fraction| {
                    serde_json::json!({
                        "lower": fraction.lower,
                        "upper": fraction.upper,
                    })
                }),
                "preparation": recipe.preparation,
                "lot_assumptions": recipe.lot_assumptions,
                "source_id": recipe.evidence.source_id,
            },
            // A mixture has no formula of its own to parse, so it
            // carries the keys of what is in it and the shelf takes
            // the roles of those. Component keys, not a second
            // classification: iron filings are iron.
            "components": component_species
                .iter()
                .map(|species| species.key)
                .collect::<Vec<_>>(),
            "protein": kerotakis_core::protein::is_protein_recipe(&recipe.id),
            "capability": if kerotakis_core::protein::is_protein_recipe(&recipe.id) {
                Some("modeled_observation")
            } else {
                None
            },
        })
    }));
    // E1: each common stock is a bottle of its own on the lv1/lv2
    // shelf ("hydrochloric acid 37 %"). It is the solute's chemistry
    // and hazards, a liquid, and its density is the reviewed solution
    // density the dose is resolved through; `add v1 <key> 10mL` is the
    // grammar the engine already parses for it.
    list.extend(
        kerotakis_core::solution_stock::shelf_stocks().filter_map(|stock| {
            let solute = kerotakis_core::species::lookup_key(&stock.species)?;
            let (hazards, assessed) = kerotakis_safety::hazard_assessment(solute.key);
            let (_, solution_srgb) = kerotakis_core::species::shelf_swatch(solute);
            Some(serde_json::json!({
                "key": stock.key,
                "name": stock.name,
                "formula": solute.formula,
                "phase": "liquid",
                "appearance": serde_json::Value::Null,
                "srgb": serde_json::Value::Null,
                "solution_srgb": solution_srgb,
                "flame": serde_json::Value::Null,
                "density": kerotakis_core::solution_stock::stock_density(stock),
                "provenance": kerotakis_core::solution_stock::stock_provenance(stock),
                "hazards": hazards,
                "hazard_assessed": assessed,
                "reactive_groups": kerotakis_safety::groups(solute.key),
                "components": [solute.key],
                "stock": {
                    "species": solute.key,
                    "label": stock.concentration().label(),
                },
            }))
        }),
    );
    serde_json::Value::Array(list).to_string()
}
