//! GUI-003: the scene — a versioned render model of the bench.
//!
//! A bench canvas needs to *paint* a vessel: how much liquid, what colour,
//! what sits at the bottom with which texture, whether gas is rising,
//! whether the top is open or sealed, and which numbers deserve a badge.
//! All of that is already computed — by `appearance::observe` (colour from
//! spectra, cloudiness from suspended solid), by the vessel state itself,
//! and by the aqueous solvers — but a client would have to re-derive it
//! from raw `Vessel` JSON, and two clients would re-derive it differently.
//!
//! The scene is that derivation done once, engine-side, so the web canvas
//! and a native canvas paint the same picture and a golden test can pin the
//! frame. It is a *render model*, not more state: everything here is a
//! projection of the vessel, recomputed on demand, never stored.
//!
//! Contract rules (PROTOCOL.md): the serialized shape is protocol API.
//! Evolution is additive — new fields arrive with `#[serde(default)]`, and
//! consumers ignore fields they do not know. Effects and apparatus are
//! deliberately absent from v1: an effect must never fire without a
//! computed event behind it, so they enter when their state does.

use crate::appearance::{self, colour_word};
use crate::i18n::Locale;
use crate::ops::Confidence;
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Colour, Phase};
use crate::vessel::Vessel;
use crate::Bench;

mod types;

pub use types::*;
use types::{default_foam_colour_word, default_foam_srgb, say};

fn standing_partition(vessel: &Vessel) -> Vec<ScenePartition> {
    let Some(pair) = crate::layers::layers(vessel) else {
        return Vec::new();
    };
    let on_top = |organic: f64, aqueous: f64| {
        if pair.organic_on_top {
            (organic, aqueous)
        } else {
            (aqueous, organic)
        }
    };
    let mut solutes = std::collections::BTreeMap::<String, f64>::new();
    for portion in &vessel.contents {
        if portion.species.0 == "water"
            || pair.is_organic(&portion.species.0)
            || !matches!(portion.phase, Phase::Aqueous | Phase::Liquid)
        {
            continue;
        }
        *solutes.entry(portion.species.0.clone()).or_default() += portion.moles.0;
    }
    solutes
        .into_iter()
        .filter_map(|(species, total_moles)| {
            let share = crate::layers::share_between(
                vessel,
                &pair,
                &crate::SpeciesId::new(&species),
                total_moles,
            )
            .ok()
            .flatten()?;
            let (upper_moles, lower_moles) = on_top(share.organic_moles, share.aqueous_moles);
            Some(ScenePartition {
                species,
                lower_solvent: pair.lower().to_string(),
                upper_solvent: pair.upper().to_string(),
                total_moles,
                lower_moles,
                upper_moles,
                fraction_lower: share.fraction_lower(&pair),
                boundary: format!("instant equal-activity equilibrium at the current temperature and layer volumes; neutral dilute solutes only, with no mass-transfer rate, emulsion, interface geometry, ion partition, or concentration-dependent solute interaction; {}", share.prediction.model),
                provenance: share.prediction.provenance,
            })
        })
        .collect()
}

/// The whole bench, as a canvas paints it.
pub fn scene(bench: &Bench) -> Scene {
    Scene {
        stock: bench
            .stock
            .entries()
            .map(|(key, amount)| SceneStockBottle {
                key: key.to_string(),
                remaining: amount.amount,
                unit: amount.unit.label().to_string(),
            })
            .collect(),
        ..scene_of(&bench.vessels)
    }
}

/// The render model over any vessel slice — for callers that hold vessels
/// without a `Bench` (the CLI/MCP `--json` contract builder).
pub fn scene_of(vessels: &[Vessel]) -> Scene {
    Scene {
        scene: SCENE_VERSION,
        vessels: vessels.iter().map(scene_vessel).collect(),
        stock: Vec::new(),
    }
}

/// The plateau this vessel would be held at, and the one its liquid would
/// freeze at — `(boiling_k, melting_k)`, either or both `None`.
///
/// Water first, and deliberately: it is the solvent the whole phase model
/// in `states` is written around, and where there is liquid water its
/// transitions are the vessel's, colligative elevation and pressure shift
/// already in them. That is the same call `StateEquilibrator` makes, so the
/// standing scene value and the `state_changed.at` a boil reports are one
/// number rather than two that agree by inspection.
///
/// Any other liquid takes the registry's own reviewed normal transition
/// temperatures, with the boiling point shifted for the vessel's pressure
/// by the same cleared correlation the boiling-point apparatus uses
/// (BRD-031/BRD-032), anchored on the curated value so an open flask reads
/// exactly what the book says. Where several non-aqueous liquids share a
/// vessel the most abundant one answers: this is one vessel's plateau, not
/// a phase diagram of a mixture, and a mixture's real boiling range is
/// distillation's question rather than the stage's.
fn liquid_transitions(v: &Vessel) -> (Option<f64>, Option<f64>) {
    const SOLVENT: &str = "water";
    let liquid = |key: &str| -> f64 {
        v.contents
            .iter()
            .filter(|portion| {
                portion.species.0 == key && portion.phase == crate::species::Phase::Liquid
            })
            .map(|portion| portion.moles.0)
            .sum()
    };
    if liquid(SOLVENT) > 0.0 {
        let (transitions, _) = crate::solve::vessel_transitions(v);
        // Past the stated range of the model that supplied the solvent's
        // activity there is no plateau to draw. `StateEquilibrator` refuses
        // the transition in that case and names the boundary; a stage that
        // went on printing the extrapolated number beside the refusal would
        // be the same claim made quietly, which is the one thing the
        // boundary exists to prevent.
        let boiling = transitions
            .boiling_within_range()
            .then_some(transitions.boiling_k);
        if !transitions.within_model_range() {
            return (boiling, None);
        }
        // The eutectic boundary is one-sided, and so is this. Below 252 K
        // the liquidus needs a phase diagram this bench does not have —
        // `StateEquilibrator` will not freeze past it and says so — but the
        // BOIL of the same brine is an ordinary answer from a model that is
        // still inside its range, so only the melting point is withheld.
        //
        // A saturated chloride is the case: the relation puts its liquidus
        // at −25.7 °C, four degrees past the boundary the solver refuses to
        // cross, and a stage that drew that plateau would be promising a
        // temperature the bench has already declined to reach. It printed
        // −22.3 °C for the same beaker under the dilute law and was wrong
        // in the same way, only by less (2026-09-11).
        let freezing = (transitions.freezing_k >= crate::states::BRINE_MODEL_MIN_K)
            .then_some(transitions.freezing_k);
        return (boiling, freezing);
    }
    let Some(principal) = v
        .contents
        .iter()
        .filter(|portion| portion.phase == crate::species::Phase::Liquid && portion.moles.0 > 0.0)
        .max_by(|a, b| a.moles.0.total_cmp(&b.moles.0))
    else {
        return (None, None);
    };
    let Some(data) = crate::species::lookup(&principal.species) else {
        return (None, None);
    };
    let Some(transitions) = data.transitions else {
        return (None, None);
    };
    let boiling = transitions.boiling_k.map(|normal| {
        let (shift, route) =
            crate::states::boiling_shift_for_k(data.inchikey, v.pressure.0 / 1000.0);
        if route.routed() {
            normal + shift
        } else {
            normal
        }
    });
    (boiling, transitions.melting_k)
}

/// Registry-known display names for the canonical optical gap identities.
fn optical_species_names(
    seen: &appearance::Appearance,
) -> std::collections::BTreeMap<String, String> {
    seen.spectral_gaps
        .iter()
        .chain(&seen.optical_ph_gaps)
        .filter_map(|id| {
            crate::species::lookup_key(id).map(|data| (id.clone(), data.name.to_string()))
        })
        .collect()
}

/// One vessel's render model.
pub fn scene_vessel(v: &Vessel) -> SceneVessel {
    let seen = appearance::observe(v);
    let (boiling, melting) = liquid_transitions(v);
    let material_layers = crate::material::immiscible_liquid_layers(v);
    let emulsion_observation = crate::emulsion::observe(v);
    let curdling_observation = crate::curdling::observe(v);
    let swelling_observation = crate::swelling::observe(v);
    let gel_observation = crate::gel::observe(v);
    let chemiluminescence_observation = crate::chemiluminescence::observe(v);
    let enzyme_hydrolysis = crate::enzyme_activity::observe(v);
    let partition = standing_partition(v);
    let material_volume_l: f64 = material_layers.iter().map(|layer| layer.volume_l).sum();
    let resolved_volume_l = v.liquid_volume().0;
    let mixed_l = resolved_volume_l + crate::material::homogeneous_unresolved_liquid_volume_l(v);
    let occupied_l = mixed_l + material_volume_l;

    let mut liquid = seen
        .liquid
        .as_ref()
        .map(|c| SceneLiquid {
            volume_l: occupied_l,
            srgb: [c.r, c.g, c.b],
            colour_word: crate::solution_optics::indicator_colour_word(v)
                .unwrap_or_else(|| appearance::liquid_colour_word(c, seen.cloudiness))
                .to_string(),
            cloudiness: seen.cloudiness,
            path_length_cm: crate::vessel::path_cm_for(&v.label),
            water_viscosity_cp: None,
            surface_tension_n_m: None,
            spectral_gaps: seen.spectral_gaps.clone(),
            optical_ph_gaps: seen.optical_ph_gaps.clone(),
            optical_species_names: optical_species_names(&seen),
        })
        .or_else(|| {
            material_layers.first().map(|layer| SceneLiquid {
                volume_l: material_volume_l,
                srgb: layer.srgb,
                colour_word: layer.colour_word.clone(),
                cloudiness: 0.0,
                path_length_cm: crate::vessel::path_cm_for(&v.label),
                water_viscosity_cp: None,
                surface_tension_n_m: None,
                spectral_gaps: seen.spectral_gaps.clone(),
                optical_ph_gaps: seen.optical_ph_gaps.clone(),
                optical_species_names: optical_species_names(&seen),
            })
        });
    if let (Some(liquid), Some(emulsion)) = (&mut liquid, &emulsion_observation) {
        liquid.cloudiness = liquid.cloudiness.max(0.78 * emulsion.dispersed_fraction);
    }

    // Layers (GUI-058): the engine's computed phase split, made drawable.
    let mut layers = match (&liquid, crate::layers::layers(v)) {
        (Some(l), Some(pair)) => {
            let name = |key: &str| {
                species::lookup_key(key).map_or_else(|| key.to_string(), |d| d.name.to_string())
            };
            let colour = crate::layers::organic_colour(v)
                .or_else(|| species::lookup_key(pair.organic).and_then(|d| d.colour))
                .unwrap_or(Colour {
                    r: 235,
                    g: 238,
                    b: 240,
                    strength: 0.0,
                });
            // The aqueous layer wears the solution's own observed colour; its
            // volume is what the organic one left.
            let mut both = vec![
                SceneLayer {
                    species: "water".to_string(),
                    name: name("water"),
                    volume_l: mixed_l - pair.organic_l,
                    srgb: l.srgb,
                    colour_word: l.colour_word.clone(),
                },
                SceneLayer {
                    species: pair.organic.to_string(),
                    name: name(pair.organic),
                    volume_l: pair.organic_l,
                    srgb: [colour.r, colour.g, colour.b],
                    colour_word: colour_word(&colour, false).to_string(),
                },
            ];
            // From the bottom up.
            if !pair.organic_on_top {
                both.reverse();
            }
            both
        }
        (Some(l), None) if resolved_volume_l > 0.0 => vec![SceneLayer {
            species: "solution".to_string(),
            name: "solution".to_string(),
            volume_l: mixed_l,
            srgb: l.srgb,
            colour_word: l.colour_word.clone(),
        }],
        _ => Vec::new(),
    };
    layers.extend(material_layers.iter().map(|layer| SceneLayer {
        species: layer.key.clone(),
        name: layer.material.clone(),
        volume_l: layer.volume_l,
        srgb: layer.srgb,
        colour_word: layer.colour_word.clone(),
    }));
    if let Some(emulsion) = &emulsion_observation {
        if let Some(oil_layer) = layers.iter_mut().find(|layer| {
            layer.species
                == material_layers
                    .iter()
                    .find(|material| material.recipe_id == emulsion.oil_recipe_id)
                    .map(|material| material.key.as_str())
                    .unwrap_or("")
        }) {
            oil_layer.volume_l = (oil_layer.volume_l - emulsion.dispersed_volume_l).max(0.0);
        }
        if let Some(aqueous_layer) = layers.first_mut() {
            if !material_layers
                .iter()
                .any(|material| material.key == aqueous_layer.species)
            {
                aqueous_layer.volume_l += emulsion.dispersed_volume_l;
            }
        }
        layers.retain(|layer| layer.volume_l > 1e-9);
    }

    // A single stream cannot borrow one constituent's properties for
    // separate layers. Even a fully dispersed oil still makes an emulsion.
    let single_phase = layers.len() == 1
        && material_layers.is_empty()
        && emulsion_observation.is_none()
        && gel_observation.is_none()
        && curdling_observation.is_none();
    if let Some(liquid) = liquid.as_mut().filter(|_| single_phase) {
        let water_ml = crate::liquid_tension::water_ml(v);
        if water_ml > 0.5 * occupied_l * 1000.0 {
            liquid.water_viscosity_cp = crate::properties::water_viscosity_cp(v.temperature.0)
                .ok()
                .map(|p| p.value);
        }
        // The tension model clamps its water term outside this range.
        // Leave it absent instead of reporting an endpoint as a reading.
        if water_ml == 0.0 || (273.15..=373.15).contains(&v.temperature.0) {
            let gamma = crate::surface_tension::surface_gamma(v);
            liquid.surface_tension_n_m = gamma.filter(|g| g.is_finite() && *g > 0.0);
        }
    }

    let bulk_observations = crate::material::bulk_solid_objects(v);
    let coatings: Vec<SceneCoating> = crate::corrosion::BARRIERS
        .iter()
        .filter(|barrier| {
            crate::corrosion::barrier_for(v, barrier.metal) == Some(*barrier)
                && v.contents.iter().any(|portion| {
                    portion.species.0 == barrier.metal
                        && portion.phase == Phase::Solid
                        && portion.moles.0 > crate::OBSERVABLE_MOLES
                })
        })
        .map(|barrier| {
            let recipe_id = barrier
                .lot_source
                .strip_prefix("material recipe ")
                .unwrap_or(barrier.lot_source)
                .to_string();
            let (kind, phrase) = if recipe_id == "metal/painted-iron" {
                (
                    "paint",
                    Phrase::bare(
                        "scene.coating-paint",
                        "The painted iron has a complete protective paint film; scratches are not modeled.",
                    ),
                )
            } else {
                (
                    "passive_film",
                    Phrase::bare(
                        "scene.coating-passive-film",
                        "The stainless steel has a transparent protective passive film; its thickness is not drawn to scale.",
                    ),
                )
            };
            SceneCoating {
                kind: kind.to_string(),
                recipe_id,
                host_species: barrier.metal.to_string(),
                words: phrase.render(Locale::EN),
                phrase: Some(phrase),
            }
        })
        .collect();
    let corrosion_verdicts = crate::corrosion::verdicts(v);
    let corrosion: Vec<SceneCorrosion> = crate::corrosion::GATED_REACTIONS
        .iter()
        .filter_map(|(_, metal)| {
            let (locked, fraction) = crate::corrosion::corroded_extent(v, metal)?;
            let corroding = corrosion_verdicts
                .iter()
                .find(|verdict| verdict.metal == *metal)
                .is_some_and(|verdict| verdict.corroding);
            let phrase = Phrase::new(
                "scene.corrosion",
                "{percent}% of the tracked {metal} is currently locked in its modeled oxide. Oxide added directly is indistinguishable from oxide formed here; this is not a corrosion rate, history, thickness, or surface coverage.",
                vec![
                    (
                        "percent".to_string(),
                        Slot::number(format!("{:.0}", fraction * 100.0)),
                    ),
                    (
                        "metal".to_string(),
                        Slot::term(
                            "species",
                            species::lookup(&crate::SpeciesId::new(metal))
                                .map(|data| data.name)
                                .unwrap_or(*metal),
                        ),
                    ),
                ],
            );
            Some(SceneCorrosion {
                metal: (*metal).to_string(),
                corroding,
                metal_in_oxide_moles: locked.0,
                metal_in_oxide_fraction: fraction,
                words: phrase.render(Locale::EN),
                phrase: Some(phrase),
            })
        })
        .collect();
    let adsorption: Vec<SceneAdsorption> = crate::adsorption::standing(v)
        .into_iter()
        .map(|row| SceneAdsorption {
            sorbent: row.sorbent,
            sorbate: row.sorbate,
            held_mg: row.held_mg,
            still_dissolved_mg: row.still_dissolved_mg,
            held_fraction: row.held_fraction,
            loading_mg_per_g: row.loading_mg_per_g,
            loading_fraction: row.loading_fraction,
            boundary: row.boundary,
            provenance: row.provenance,
        })
        .collect();
    let bulk_component_keys: std::collections::BTreeSet<String> = bulk_observations
        .iter()
        .flat_map(|object| {
            crate::material::lookup_versioned(&object.recipe_id, 1)
                .into_iter()
                .flat_map(|recipe| recipe.components.into_iter().map(|part| part.species_id))
        })
        .collect();

    // Aggregate solids per species, keeping first-seen order, then sort by
    // amount so the biggest deposit paints first.
    let mut solids: Vec<SceneSolid> = Vec::new();
    for p in v.contents.iter().filter(|p| p.phase == Phase::Solid) {
        let data = species::lookup(&p.species);
        let volume_l = data
            .filter(|species| species.density.is_finite() && species.density > 0.0)
            .map(|species| species.liters_from_moles(crate::Moles(p.moles.0)).0)
            .unwrap_or(0.0);
        if let Some(existing) = solids.iter_mut().find(|s| s.species == p.species.0) {
            existing.moles += p.moles.0;
            existing.volume_l += volume_l;
            continue;
        }
        let colour = crate::appearance::thermochromic_colour(&p.species.0, v.temperature.0)
            .or_else(|| data.and_then(|d| d.colour))
            .unwrap_or(Colour {
                r: 220,
                g: 220,
                b: 220,
                strength: 0.0,
            });
        solids.push(SceneSolid {
            species: p.species.0.to_string(),
            name: data
                .map(|d| d.name.to_string())
                .unwrap_or_else(|| p.species.0.to_string()),
            moles: p.moles.0,
            volume_l,
            srgb: [colour.r, colour.g, colour.b],
            colour_word: colour_word(&colour, true).to_string(),
            metallic: crate::displacement::is_elemental_metal(&p.species.0),
            settled_fraction: v
                .suspended_fraction_of(&p.species)
                .map(|fraction| 1.0 - fraction)
                .unwrap_or(1.0),
            represented_by_bulk_object: bulk_component_keys.contains(&p.species.0),
        });
    }
    solids.sort_by(|a, b| b.moles.total_cmp(&a.moles));

    let liquid_density = crate::buoyancy::liquid_density_g_per_ml(v);
    let conserved = crate::material::conserved_unresolved_solids(v);
    let bulk_objects = bulk_observations
        .into_iter()
        .map(|object| {
            let srgb = conserved
                .iter()
                .find(|solid| solid.recipe_id == object.recipe_id)
                .map(|solid| solid.srgb)
                .or_else(|| {
                    crate::material::lookup_versioned(&object.recipe_id, 1).and_then(|recipe| {
                        recipe.components.iter().find_map(|component| {
                            species::lookup(&crate::SpeciesId(component.species_id.clone()))
                                .and_then(|data| data.colour)
                                .map(|colour| [colour.r, colour.g, colour.b])
                        })
                    })
                })
                .unwrap_or([176, 160, 128]);
            let position = match liquid_density {
                Some(liquid) if object.bulk_density_g_per_ml < liquid => "floating",
                Some(_) => "sunk",
                None => "dry",
            };
            SceneBulkObject {
                material: object.material,
                recipe_id: object.recipe_id,
                amount_g: object.amount,
                bulk_density_g_per_ml: object.bulk_density_g_per_ml,
                position: position.to_string(),
                srgb,
            }
        })
        .collect();

    let mut badges = Vec::new();
    if let Some(sol) = &v.solution {
        badges.push(Badge {
            key: "ph".into(),
            value: sol.ph,
            confidence: Confidence::Computed,
        });
        badges.push(Badge {
            key: "ionic_strength".into(),
            value: sol.ionic_strength,
            confidence: Confidence::Computed,
        });
        if let Some(pe) = sol.pe {
            badges.push(Badge {
                key: "pe".into(),
                value: pe,
                confidence: Confidence::Computed,
            });
        }
    }
    let foam = (v.foam.volume_liters > 1e-9).then(|| {
        let (height_cm, overflow_liters) = crate::foam::project(v, occupied_l);
        SceneFoam {
            trapped_gas_liters: v.foam.trapped_gas_liters,
            volume_liters: v.foam.volume_liters,
            height_cm,
            overflow_liters,
            srgb: liquid
                .as_ref()
                .map(|liquid| liquid.srgb)
                .unwrap_or_else(default_foam_srgb),
            colour_word: liquid
                .as_ref()
                .map(|liquid| liquid.colour_word.clone())
                .unwrap_or_else(default_foam_colour_word),
        }
    });
    if let Some(foam) = &foam {
        badges.push(Badge {
            key: "foam_height_cm".into(),
            value: foam.height_cm,
            confidence: Confidence::Modeled,
        });
    }
    let material_objects: Vec<_> = v
        .material_objects
        .iter()
        .map(|object| {
            let is_osmotic = crate::material::lookup(&object.material, None).is_some_and(|recipe| {
                    recipe.roles.iter().any(|role| {
                        matches!(role, crate::material::MaterialRole::OsmoticMembrane { .. })
                    })
                });
            let water_moles = object.state.exchanged_water_moles;
            let osmosis = is_osmotic.then(|| SceneOsmosis {
                water_moles,
                // The second of the two fallbacks; see `bench.rs` for why
                // neither survives. This is the readout side of the same
                // exchange that computes the mass there, so the two must
                // agree by construction rather than by both happening to
                // find the registry.
                mass_change_g: water_moles * crate::constants::WATER_MOLAR_MASS_G_PER_MOL,
                direction: if water_moles > 1e-15 {
                    "into_object"
                } else if water_moles < -1e-15 {
                    "out_of_object"
                } else {
                    "balanced"
                }
                .to_string(),
                basis: "stored cumulative output of the bounded osmolarity-gradient teaching model (20% water exchange per 1 osmol/L contrast over a 24 h exponential timescale, capped at 40% per step); not object size, membrane mechanics, ion selectivity, or final equilibrium"
                    .to_string(),
            });
            SceneMaterialObject {
                material: object.material.clone(),
                recipe_id: object.recipe_id.clone(),
                mass_g: object.mass_g,
                exchanged_water_moles: water_moles,
                browned_fraction: object.state.browned_fraction,
                osmosis,
            }
        })
        .collect();

    // I18N-11: every sentence below used to be a bare `format!` pushed onto
    // the finished English `words`, and the web bench paints from the scene
    // — so `appearance.rs` speaking German since I18N-7 bought a German
    // reader nothing here. They are clauses with named holes now, exactly
    // as #626 established, and the English is GENERATED from them rather
    // than written beside them: one sentence, not two to drift.
    let clauses = seen.clauses;
    let mut notes = seen.notes;
    for object in &material_objects {
        if let Some(osmosis) = &object.osmosis {
            if osmosis.water_moles.abs() <= 1e-15 {
                continue;
            }
            let slots = vec![
                (
                    "water".to_string(),
                    Slot::number(format!("{:.4}", osmosis.water_moles.abs())),
                ),
                (
                    "mass".to_string(),
                    Slot::number(format!("{:.3}", osmosis.mass_change_g.abs())),
                ),
                (
                    "material".to_string(),
                    Slot::term("material", object.material.clone()),
                ),
            ];
            // Three templates rather than one with a translated preposition:
            // German takes a different case for water going IN and water
            // coming OUT, and "into" is not a word that can be swapped in
            // place. The direction is a property of the sentence.
            notes.push(match osmosis.direction.as_str() {
                "into_object" => Phrase::new(
                    "scene.osmosis-in",
                    "Osmosis has moved {water} mol ({mass} g) of water into the {material} cumulatively in the teaching model; object size, membrane mechanics, and final equilibrium are not modeled.",
                    slots,
                ),
                "out_of_object" => Phrase::new(
                    "scene.osmosis-out",
                    "Osmosis has moved {water} mol ({mass} g) of water out of the {material} cumulatively in the teaching model; object size, membrane mechanics, and final equilibrium are not modeled.",
                    slots,
                ),
                _ => Phrase::new(
                    "scene.osmosis-either",
                    "Osmosis has moved {water} mol ({mass} g) of water into or out of the {material} cumulatively in the teaching model; object size, membrane mechanics, and final equilibrium are not modeled.",
                    slots,
                ),
            });
        }
    }
    if let Some(gel) = &gel_observation {
        notes.push(Phrase::new(
            "scene.gel",
            "A translucent cohesive gel contains {percent}% of the {polymer} polymer.",
            vec![
                (
                    "percent".to_string(),
                    Slot::number(format!("{:.0}", gel.gelled_fraction * 100.0)),
                ),
                ("polymer".to_string(), Slot::term("polymer", gel.polymer)),
            ],
        ));
    }
    notes.extend(coatings.iter().filter_map(|c| c.phrase.clone()));
    notes.extend(corrosion.iter().filter_map(|c| c.phrase.clone()));
    if let Some(swelling) = &swelling_observation {
        notes.push(Phrase::new(
            "scene.swelling",
            "The superabsorbent network retains {water} g of water ({ratio} times its dry mass).",
            vec![
                (
                    "water".to_string(),
                    Slot::number(format!("{:.1}", swelling.retained_water_g)),
                ),
                (
                    "ratio".to_string(),
                    Slot::number(format!("{:.1}", swelling.swelling_ratio_g_per_g)),
                ),
            ],
        ));
    }
    if let Some(glow) = &chemiluminescence_observation {
        notes.push(Phrase::new(
            "scene.chemiluminescence",
            "The luminol system is glowing blue at relative intensity {intensity}; its estimated half-life here is {half_life} seconds.",
            vec![
                (
                    "intensity".to_string(),
                    Slot::number(format!("{:.2}", glow.relative_intensity)),
                ),
                (
                    "half_life".to_string(),
                    Slot::number(format!("{:.1}", glow.half_life_s)),
                ),
            ],
        ));
    }
    for progress in &enzyme_hydrolysis {
        notes.push(Phrase::new(
            "scene.enzyme-conversion",
            "The bounded enzyme model reports {percent}% conversion of {substrate} in {material}.",
            vec![
                (
                    "percent".to_string(),
                    Slot::number(format!("{:.0}", progress.converted_fraction * 100.0)),
                ),
                (
                    "substrate".to_string(),
                    Slot::term("substrate", progress.substrate),
                ),
                (
                    "material".to_string(),
                    Slot::term("material", progress.material.clone()),
                ),
            ],
        ));
    }
    if !v.surface_colours.is_empty() {
        let spread = v
            .surface_colours
            .iter()
            .map(|spot| spot.spread_fraction)
            .fold(0.0, f64::max);
        notes.push(if spread > 0.01 {
            Phrase::bare(
                "scene.food-colour-spread",
                "Food-colour streaks have spread across the milk surface.",
            )
        } else {
            Phrase::bare(
                "scene.food-colour-resting",
                "Food-colour drops are resting on the milk surface.",
            )
        });
    }
    for row in &adsorption {
        notes.push(Phrase::new(
            "scene.adsorption",
            "{percent}% of the tracked {sorbate} is held on {sorbent}; {dissolved} mg remains dissolved. This is an equilibrium split, not a removal rate.",
            vec![
                (
                    "percent".to_string(),
                    Slot::number(format!("{:.0}", row.held_fraction * 100.0)),
                ),
                (
                    "sorbate".to_string(),
                    Slot::term(
                        "species",
                        species::lookup(&crate::SpeciesId::new(&row.sorbate))
                            .map(|data| data.name)
                            .unwrap_or(&row.sorbate),
                    ),
                ),
                (
                    "sorbent".to_string(),
                    Slot::term(
                        "species",
                        species::lookup(&crate::SpeciesId::new(&row.sorbent))
                            .map(|data| data.name)
                            .unwrap_or(&row.sorbent),
                    ),
                ),
                (
                    "dissolved".to_string(),
                    Slot::number(format!("{:.2}", row.still_dissolved_mg)),
                ),
            ],
        ));
    }
    for split in &partition {
        notes.push(Phrase::new(
            "scene.partition",
            "At equilibrium, {lower_percent}% of the modeled {species} is in the lower {lower} layer and {upper_percent}% is in the upper {upper} layer.",
            vec![
                (
                    "lower_percent".to_string(),
                    Slot::number(format!("{:.0}", split.fraction_lower * 100.0)),
                ),
                (
                    "species".to_string(),
                    Slot::term(
                        "species",
                        species::lookup(&crate::SpeciesId::new(&split.species))
                            .map(|data| data.name)
                            .unwrap_or(&split.species),
                    ),
                ),
                (
                    "lower".to_string(),
                    Slot::term(
                        "species",
                        species::lookup(&crate::SpeciesId::new(&split.lower_solvent))
                            .map(|data| data.name)
                            .unwrap_or(&split.lower_solvent),
                    ),
                ),
                (
                    "upper_percent".to_string(),
                    Slot::number(format!("{:.0}", (1.0 - split.fraction_lower) * 100.0)),
                ),
                (
                    "upper".to_string(),
                    Slot::term(
                        "species",
                        species::lookup(&crate::SpeciesId::new(&split.upper_solvent))
                            .map(|data| data.name)
                            .unwrap_or(&split.upper_solvent),
                    ),
                ),
            ],
        ));
    }
    if let Some(emulsion) = &emulsion_observation {
        notes.push(Phrase::new(
            "scene.emulsion",
            "Stirring has dispersed {percent}% of the {material} as cloudy droplets; the rest remains above the water.",
            vec![
                (
                    "percent".to_string(),
                    Slot::number(format!("{:.0}", emulsion.dispersed_fraction * 100.0)),
                ),
                (
                    "material".to_string(),
                    Slot::term("material", emulsion.material.clone()),
                ),
            ],
        ));
    } else if let Some(layer) = material_layers.first() {
        if resolved_volume_l > 0.0 {
            notes.push(Phrase::new(
                "scene.material-layer",
                "{material} forms a separate {colour} layer above the water.",
                vec![
                    (
                        "material".to_string(),
                        Slot::term("material", layer.material.clone()),
                    ),
                    (
                        "colour".to_string(),
                        Slot::term("appearance", layer.colour_word.clone()),
                    ),
                ],
            ));
        } else {
            notes.push(Phrase::new(
                "scene.vessel-contains",
                "The vessel contains {material}.",
                vec![(
                    "material".to_string(),
                    Slot::term("material", layer.material.clone()),
                )],
            ));
        }
    }
    if let Some(curds) = &curdling_observation {
        notes.push(Phrase::new(
            "scene.curdling",
            "Soft curds containing {mass} g of modeled aggregate solids have separated from the {material} into cloudy whey.",
            vec![
                (
                    "mass".to_string(),
                    Slot::number(format!("{:.2}", curds.curd_solids_mass_g)),
                ),
                (
                    "material".to_string(),
                    Slot::term("material", curds.material.clone()),
                ),
            ],
        ));
    }
    if let Some(foam) = &foam {
        notes.push(if foam.overflow_liters > 0.0 {
            Phrase::bare("scene.foam-overflow", "Foam is spilling over the rim.")
        } else {
            Phrase::bare("scene.foam-standing", "Foam is standing above the liquid.")
        });
    }
    let words = say(&clauses, &notes, Locale::EN);

    SceneVessel {
        calibrated_wall_j_per_k: v.calibrated_wall_j_per_k,
        can_calibrate_wall: v.is_empty(),
        id: v.id,
        label: v.label.clone(),
        liquid,
        layers,
        solids,
        bulk_objects,
        coatings,
        corrosion,
        adsorption,
        partition,
        material_objects,
        soap_scum: v.soap_scum.as_ref().map(|scum| SceneSoapScum {
            aggregate_mass_g: scum.aggregate_mass_g,
            divalent_ion_moles: scum.divalent_ion_moles,
        }),
        lemon_paper_mark: v.lemon_paper_mark.as_ref().map(|mark| SceneLemonPaperMark {
            dry: mark.dry,
            browned_fraction: mark.browned_fraction,
        }),
        gel: gel_observation.map(|gel| SceneGel {
            polymer: gel.polymer.to_string(),
            crosslinker: gel.crosslinker.to_string(),
            gelled_fraction: gel.gelled_fraction,
            polymer_grams: gel.polymer_grams,
            crosslinker_moles: gel.crosslinker_moles,
        }),
        bubbling: seen.bubbling,
        foam,
        surface_particles: v
            .surface_particles
            .as_ref()
            .map(|particles| SceneSurfaceParticles {
                material: particles.material.clone(),
                coverage_fraction: particles.coverage_fraction,
                cleared_fraction: particles.cleared_fraction,
            }),
        surface_colours: {
            let max_moles = v
                .surface_colours
                .iter()
                .map(|spot| spot.moles.0)
                .fold(0.0, f64::max)
                .max(1e-30);
            v.surface_colours
                .iter()
                .map(|spot| SceneSurfaceColour {
                    material: spot.material.clone(),
                    srgb: spot.srgb,
                    spread_fraction: spot.spread_fraction,
                    relative_amount: (spot.moles.0 / max_moles).clamp(0.0, 1.0),
                })
                .collect()
        },
        emulsion: emulsion_observation.map(|emulsion| SceneEmulsion {
            material: emulsion.material,
            dispersed_volume_l: emulsion.dispersed_volume_l,
            dispersed_fraction: emulsion.dispersed_fraction,
            half_life_seconds: emulsion.half_life_seconds,
        }),
        curds: curdling_observation.map(|curds| SceneCurds {
            material: curds.material,
            formed_fraction: curds.formed_fraction,
            separation_progress: curds.separation_progress,
            solids_mass_g: curds.curd_solids_mass_g,
            srgb: curds.curd_srgb,
        }),
        swelling: swelling_observation.map(|seen| SceneSwelling {
            dry_polymer_g: seen.dry_polymer_g,
            retained_water_g: seen.retained_water_g,
            swelling_ratio_g_per_g: seen.swelling_ratio_g_per_g,
            capacity_g_per_g: seen.capacity_g_per_g,
            saturated: seen.saturated,
        }),
        chemiluminescence: chemiluminescence_observation.map(|seen| SceneChemiluminescence {
            relative_intensity: seen.relative_intensity,
            half_life_s: seen.half_life_s,
            elapsed_s: seen.elapsed_s,
            temperature_k: seen.temperature_k,
        }),
        enzyme_hydrolysis: enzyme_hydrolysis
            .into_iter()
            .map(|seen| SceneEnzymeHydrolysis {
                family: seen.family,
                material: seen.material,
                substrate: seen.substrate.to_string(),
                converted_fraction: seen.converted_fraction,
            })
            .collect(),
        electrodes: v
            .electrodes
            .iter()
            .map(|electrode| SceneElectrode {
                label: electrode.label.clone(),
                material: electrode.material.clone(),
                surface_preparation: electrode.surface_preparation.clone(),
                geometric_area_m2: electrode.area_m2,
                roughness: electrode.roughness,
                interfacial_potential_v: electrode.interfacial_potential_v,
                diagnostics: electrode.diagnostics.clone(),
                surface_species: electrode
                    .interfacial_species
                    .iter()
                    .map(|state| SceneElectrodeSurfaceSpecies {
                        reaction_id: state.reaction_id.clone(),
                        species: state.species.clone(),
                        concentration_mol_per_m3: state.surface_concentration_mol_per_m3,
                    })
                    .collect(),
                deposits: electrode
                    .deposits
                    .iter()
                    .map(|deposit| SceneElectrodeDeposit {
                        species: deposit.species.clone(),
                        moles: deposit.moles,
                        thickness_m: deposit.thickness_m,
                        coverage_fraction: deposit.coverage_fraction,
                    })
                    .collect(),
            })
            .collect(),
        headspace: v.headspace,
        headspace_volume_l: v.headspace_volume().map(|litres| litres.0),
        headspace_moles: v.headspace_volume().map(|_| v.gas_moles().0),
        headspace_colour: crate::gas_colour::headspace_colour(v),
        boiling_point_k: boiling,
        melting_point_k: melting,
        temperature_k: v.temperature.0,
        pressure_pa: v.pressure.0,
        elapsed_s: v.elapsed_seconds,
        mass_g: v.mass().0,
        words,
        clauses,
        notes,
        badges,
    }
}

#[cfg(test)]
mod tests;
