//! Bounded surface-tension mechanics: floating objects, surfactant collapse,
//! Marangoni drift and a free-surface dome.
//!
//! An object floats while `2 γ L` along its edge carries its weight `m g`. A
//! dome stands up to `√(2 γ / ρ g)` above the rim, 3.8 mm for water. The tension
//! `γ` is that of the actual liquid ([`crate::liquid_tension`]); a saturated
//! dish-soap film lowers it to a bounded value. The support length per gram and
//! the beaker's rim are declared geometry, not a measured capillary model.

use crate::material::{self, MaterialRole};
use crate::phrase::Phrase;
use crate::vessel::Vessel;

const WATER_GAMMA_N_PER_M: f64 = 0.072;
/// Water saturated with dish soap, 0.35 of clean water.
const SOAPY_GAMMA_N_PER_M: f64 = 0.0252;
/// What the 250 mL beaker's rim, 7 cm across, holds as a dome of clean water.
const WATER_DOME_L: f64 = 0.015;
/// Below this much above the rim nobody would see a dome.
const VISIBLE_DOME_L: f64 = 0.0005;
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

/// N/m, or `None` for a liquid without data.
pub(crate) fn surface_gamma(vessel: &Vessel) -> Option<f64> {
    let clean = crate::liquid_tension::surface_tension_mn_m(vessel)? * 1e-3;
    let soap = reducer_fraction(vessel);
    Some(clean - (clean - SOAPY_GAMMA_N_PER_M).max(0.0) * soap)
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
        let Some((support_per_gram, piece_g, surfactant_propelled, self_propelled)) =
            recipe.roles.iter().find_map(|role| match role {
                MaterialRole::SurfaceTensionObject {
                    support_length_m_per_gram,
                    piece_g,
                    surfactant_propelled,
                    self_propelled,
                } => Some((
                    *support_length_m_per_gram,
                    *piece_g,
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
        // One addition is one piece: twice the needle is not twice as long.
        let support_length_m = match piece_g {
            Some(piece) if grams > piece => support_per_gram * piece * (grams / piece).cbrt(),
            _ => support_per_gram * grams,
        };
        if let Some(existing) = out.iter_mut().find(|item| item.recipe_id == recipe.id) {
            existing.support_length_m += support_length_m;
            existing.weight_n += grams * 1e-3 * G;
        } else {
            out.push(SurfaceObjectState {
                recipe_id: recipe.id.clone(),
                name: recipe.name.clone(),
                support_length_m,
                weight_n: grams * 1e-3 * G,
                surfactant_propelled,
                self_propelled,
            });
        }
    }
    out
}

/// Whether a tension carries all the objects, a paper clip riding on a razor
/// blade included.
fn carries(gamma: f64, objects: &[SurfaceObjectState]) -> bool {
    let weight: f64 = objects.iter().map(|o| o.weight_n).sum();
    let length: f64 = objects.iter().map(|o| o.support_length_m).sum();
    2.0 * gamma * length + 1e-12 >= weight
}

pub fn floating_recipe_ids(vessel: &Vessel) -> Vec<String> {
    let objects = object_states(vessel);
    if objects.is_empty() || vessel.liquid_volume().0 <= 1e-9 {
        return Vec::new();
    }
    if surface_gamma(vessel).is_some_and(|gamma| carries(gamma, &objects)) {
        objects
            .iter()
            .filter(|o| o.support_length_m > 0.0)
            .map(|o| o.recipe_id.clone())
            .collect()
    } else {
        Vec::new()
    }
}

/// What the rim can hold above itself, litres: the height of the dome goes
/// with the square root of tension over density.
fn dome_limit_l(gamma: f64, density_g_per_ml: f64) -> f64 {
    WATER_DOME_L * (gamma / WATER_GAMMA_N_PER_M / density_g_per_ml).sqrt()
}

fn nominal_capacity_l(label: &str) -> Option<f64> {
    if let Some([_, _, _, ml, _]) = crate::vessel::flask_dimensions(label) {
        return Some(ml / 1000.0);
    }
    match label {
        "beaker" => Some(0.250),
        "flask" | "wide_flask" => Some(0.250),
        _ => None,
    }
}

pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    let reducer = reducer_fraction(vessel);
    let gamma = surface_gamma(vessel);

    if let (Some(capacity), Some(gamma), Some((grams, ml))) = (
        nominal_capacity_l(&vessel.label),
        gamma,
        crate::buoyancy::liquid_mass_and_volume(vessel),
    ) {
        let above = ml / 1000.0 - capacity;
        // The mark stands for the rim here, though a real one lies higher. A
        // little salt lifts the liquid of a full beaker over it. A dome can
        // only be too high where water was poured past the mark: a solution
        // made up in the full beaker says nothing about its rim.
        let overfilled =
            crate::liquid_tension::water_ml(vessel) / 1000.0 > capacity + VISIBLE_DOME_L;
        // Scale the capillary layer by the opening relative to the 70 mm beaker.
        let area_ratio = crate::vessel::flask_dimensions(&vessel.label)
            .map_or(1.0, |[mouth, ..]| (mouth / 70.0).powi(2));
        let holds = above <= dome_limit_l(gamma, grams / ml) * area_ratio;
        if above > VISIBLE_DOME_L && above <= WATER_DOME_L && (overfilled || holds) {
            // Soapy water also wets the rim and runs over it.
            if reducer > 0.05 {
                out.push(Phrase::bare(
                    "look.surface-dome-collapsed",
                    "detergent lowers the surface tension and the water dome collapses, overflowing the beaker",
                ));
            } else if !holds {
                out.push(Phrase::bare(
                    "look.surface-dome-too-high",
                    "the surface tension of this liquid is too low for so high a dome, which collapses and overflows the beaker",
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
    let floats = gamma.is_some_and(|gamma| carries(gamma, &objects));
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
    } else if gamma.is_none() {
        out.push(Phrase::new(
            "look.surface-objects-unknown",
            "whether the {objects} would float is not modelled, because the surface tension of this liquid is not recorded",
            vec![("objects".to_string(), crate::phrase::Slot::text(joined))],
        ));
    } else if carries(WATER_GAMMA_N_PER_M, &objects) {
        out.push(Phrase::new(
            "look.surface-objects-sink-low-tension",
            "the surface tension of this liquid is too low to carry the {objects}, so everything sinks",
            vec![("objects".to_string(), crate::phrase::Slot::text(joined))],
        ));
    } else {
        out.push(Phrase::new(
            "look.surface-objects-sink",
            "the {objects} sink in the water",
            vec![("objects".to_string(), crate::phrase::Slot::text(joined))],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_declared_dome_of_water_is_what_the_capillary_height_gives() {
        let height_m = (2.0 * WATER_GAMMA_N_PER_M / (997.0 * G)).sqrt();
        let rim_m2 = std::f64::consts::PI * 0.035_f64.powi(2);
        let litres = height_m * rim_m2 * 1000.0;
        assert!((litres - WATER_DOME_L).abs() < 0.001, "{litres}");
        // A tenth of alcohol by weight still holds a low dome, not a high one.
        let alcohol = dome_limit_l(0.044, 0.98);
        assert!(alcohol > 0.004 && alcohol < 0.013, "{alcohol}");
    }
}
