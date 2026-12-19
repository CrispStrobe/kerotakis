//! Bounded surface-tension mechanics: floating objects, surfactant collapse,
//! Marangoni drift and a free-surface dome.
//!
//! The only physical law here is the textbook vertical support limit
//! `2 γ L_perimeter` against weight `m g`. Water's clean surface tension is
//! 0.072 N/m; a saturated dish-soap film lowers it by a bounded factor.
//! The support length per gram and the dome volume are declared material/
//! geometry parameters, not a measured capillary model.

use crate::material::{self, MaterialRole};
use crate::phrase::Phrase;
use crate::vessel::Vessel;

const WATER_GAMMA_N_PER_M: f64 = 0.072;
const SOAPY_GAMMA_FRACTION: f64 = 0.35;
const G: f64 = 9.80665;

fn reducer_fraction(vessel: &Vessel) -> f64 {
    vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            recipe.roles.iter().find_map(|role| match role {
                MaterialRole::SurfaceTensionReducer {
                    saturation_amount, ..
                } if *saturation_amount > 0.0 => {
                    Some((portion.amount / saturation_amount).clamp(0.0, 1.0))
                }
                _ => None,
            })
        })
        .fold(0.0, f64::max)
}

fn surface_gamma(vessel: &Vessel) -> f64 {
    let reducer = reducer_fraction(vessel);
    WATER_GAMMA_N_PER_M * (1.0 - (1.0 - SOAPY_GAMMA_FRACTION) * reducer)
}

#[derive(Debug, Clone)]
pub struct SurfaceObjectState {
    pub recipe_id: String,
    pub name: String,
    pub support_length_m: f64,
    pub weight_n: f64,
    pub surfactant_propelled: bool,
    pub self_propelled: bool,
}

pub fn object_states(vessel: &Vessel) -> Vec<SurfaceObjectState> {
    let mut out: Vec<SurfaceObjectState> = Vec::new();
    for portion in &vessel.unresolved_materials {
        let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let Some((support_per_gram, surfactant_propelled, self_propelled)) =
            recipe.roles.iter().find_map(|role| match role {
                MaterialRole::SurfaceTensionObject {
                    support_length_m_per_gram,
                    surfactant_propelled,
                    self_propelled,
                } => Some((
                    *support_length_m_per_gram,
                    *surfactant_propelled,
                    *self_propelled,
                )),
                _ => None,
            })
        else {
            continue;
        };
        let grams = portion.amount.max(0.0);
        if grams <= 1e-12 {
            continue;
        }
        if let Some(existing) = out.iter_mut().find(|item| item.recipe_id == recipe.id) {
            existing.support_length_m += grams * support_per_gram;
            existing.weight_n += grams * 1e-3 * G;
        } else {
            out.push(SurfaceObjectState {
                recipe_id: recipe.id.clone(),
                name: recipe.name.clone(),
                support_length_m: grams * support_per_gram,
                weight_n: grams * 1e-3 * G,
                surfactant_propelled,
                self_propelled,
            });
        }
    }
    out
}

pub fn floating_recipe_ids(vessel: &Vessel) -> Vec<String> {
    let objects = object_states(vessel);
    if objects.is_empty() || vessel.liquid_volume().0 <= 1e-9 {
        return Vec::new();
    }
    let gamma = surface_gamma(vessel);
    let total_weight: f64 = objects.iter().map(|o| o.weight_n).sum();
    let total_support_length: f64 = objects.iter().map(|o| o.support_length_m).sum();
    let support = 2.0 * gamma * total_support_length;
    if support + 1e-12 >= total_weight {
        objects
            .iter()
            .filter(|o| o.support_length_m > 0.0)
            .map(|o| o.recipe_id.clone())
            .collect()
    } else {
        Vec::new()
    }
}

fn nominal_capacity_l(label: &str) -> Option<f64> {
    match label {
        "beaker" => Some(0.250),
        "flask" => Some(0.250),
        _ => None,
    }
}

pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let volume = vessel.liquid_volume().0;
    let reducer = reducer_fraction(vessel);

    // Free-surface dome on an overfilled pure-water beaker (C1000
    // E041/E042); a salt or solvent load changes the volume and the lesson
    // beakers do not claim this observation.
    let only_water_solutes = vessel.contents.iter().all(|p| p.species.0 == "water");
    let dome_allowed = only_water_solutes || reducer > 0.05;
    if let Some(capacity) = nominal_capacity_l(&vessel.label) {
        if dome_allowed && volume > capacity + 0.0005 && volume <= capacity + 0.015 {
            if reducer > 0.05 {
                out.push(Phrase::bare(
                    "look.surface-dome-collapsed",
                    "detergent lowers the surface tension and the water dome collapses, overflowing the beaker",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.surface-dome",
                    "a curved skin-like dome of water rises above the beaker rim before overflowing",
                ));
            }
        }
    }

    if let Some(name) = crate::food::dissolving_surfactant_present(vessel) {
        out.push(Phrase::new(
            "look.soap-dissolves-in-water",
            "the {material} dissolves in the water, lowering the surface tension of the solution",
            vec![(
                "material".to_string(),
                crate::phrase::Slot::term("material", name),
            )],
        ));
    }
    let objects = object_states(vessel);
    if objects.is_empty() || vessel.liquid_volume().0 <= 1e-9 {
        return out;
    }
    let gamma = surface_gamma(vessel);
    let total_weight: f64 = objects.iter().map(|o| o.weight_n).sum();
    let total_support_length: f64 = objects.iter().map(|o| o.support_length_m).sum();
    let support = 2.0 * gamma * total_support_length;
    let floats = support + 1e-12 >= total_weight;
    let names: Vec<String> = objects.iter().map(|o| o.name.clone()).collect();
    let joined = if names.len() == 1 {
        names[0].clone()
    } else if names.len() == 2 {
        format!("{} and {}", names[0], names[1])
    } else {
        let mut s = names[..names.len() - 1].join(", ");
        s.push_str(", and ");
        s.push_str(&names[names.len() - 1]);
        s
    };

    if floats {
        if objects.iter().any(|o| o.self_propelled) {
            out.push(Phrase::bare(
                "look.surface-soap-matchbox",
                "the soap-driven matchbox moves forward across the water until the soap dissolves",
            ));
        } else if reducer > 0.05 && objects.iter().any(|o| o.surfactant_propelled) {
            out.push(Phrase::bare(
                "look.surface-matchsticks-drift",
                "surface-tension gradients propel the floating matchsticks away from the detergent patch",
            ));
        } else if joined.to_ascii_lowercase().contains("razor")
            && joined.to_ascii_lowercase().contains("clip")
        {
            out.push(Phrase::bare(
                "look.surface-blade-floats",
                "the razor blade floats on the water with the paper clip as cargo and makes a slight surface dimple",
            ));
        } else if joined.to_ascii_lowercase().contains("needle") {
            out.push(Phrase::bare(
                "look.surface-needle-floats",
                "the steel sewing needle floats on the surface and makes a slight dimple",
            ));
        } else {
            out.push(Phrase::new(
                "look.surface-objects-float",
                "the {objects} float on the water surface and make a slight dimple",
                vec![(
                    "objects".to_string(),
                    crate::phrase::Slot::text(joined.clone()),
                )],
            ));
        }
    } else if reducer > 0.05 {
        if joined.to_ascii_lowercase().contains("razor") {
            out.push(Phrase::bare(
                "look.surface-blade-sinks",
                "adding detergent collapses the surface dimple, water creeps over the razor blade and it sinks gradually",
            ));
        } else if joined.to_ascii_lowercase().contains("needle") {
            out.push(Phrase::bare(
                "look.surface-needle-sinks",
                "adding soap lowers the surface tension and the floating needle sinks abruptly",
            ));
        } else {
            out.push(Phrase::new(
                "look.surface-objects-sink-soap",
                "adding soap lowers the surface tension and the {objects} sink",
                vec![("objects".to_string(), crate::phrase::Slot::text(joined))],
            ));
        }
    } else {
        out.push(Phrase::new(
            "look.surface-objects-sink",
            "the {objects} sink in the water",
            vec![("objects".to_string(), crate::phrase::Slot::text(joined))],
        ));
    }
    out
}
