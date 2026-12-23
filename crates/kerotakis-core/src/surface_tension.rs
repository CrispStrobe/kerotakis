//! Bounded surface-tension mechanics: floating objects, surfactant collapse,
//! Marangoni drift and a free-surface dome.
//!
//! The physical law here is the textbook vertical support limit
//! `2 γ L_perimeter` against weight `m g`. Water's clean surface tension is
//! 0.072 N/m; an organic solvent lowers it by the Tamura-Kurata-Odani
//! mixing rule, a saturated dish-soap film by a bounded factor. Dissolved
//! salts change it by a percent or two and are ignored.
//! The support length per gram and the dome volume are declared material/
//! geometry parameters, not a measured capillary model.

use crate::material::{self, MaterialRole};
use crate::phrase::Phrase;
use crate::vessel::Vessel;

const WATER_GAMMA_N_PER_M: f64 = 0.072;
const SOAPY_GAMMA_FRACTION: f64 = 0.35;
const G: f64 = 9.80665;
/// Share of clean water's surface tension below which a brim-full dome is
/// called collapsed. EDITORIAL, matched to the few percent at which a
/// detergent already counts.
const DOME_GAMMA_FRACTION: f64 = 0.95;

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

/// A pure liquid's surface tension at 25 degrees C, N/m, and the carbon
/// count `q` the mixing rule below wants for it (Jasper, J. Phys. Chem. Ref.
/// Data 1 (1972) 841, rounded to 1 mN/m; `q` as in Poling, Prausnitz and
/// O'Connell, *The Properties of Gases and Liquids*, 5th ed., table 12-7).
const SOLVENT_GAMMAS: &[(&str, f64, f64)] = &[
    ("methanol", 0.022, 1.0),
    ("ethanol", 0.022, 2.0),
    ("isopropanol", 0.021, 3.0),
    ("tert_butanol", 0.020, 4.0),
    ("propanone", 0.023, 2.0),
    ("CH3COOH", 0.027, 2.0),
];

/// Surface tension of the vessel's water with whatever water-miscible
/// solvent is in it, before any detergent.
///
/// Tamura, Kurata and Odani, Bull. Chem. Soc. Jpn. 28 (1955) 83: an organic
/// solute crowds the surface far beyond its share of the bulk. Good to
/// about ten percent for the liquids above, which is less than any
/// threshold here leaves room for. Several solvents are lumped by volume.
/// A liquid that does not mix with water is not considered.
fn solvent_gamma(vessel: &Vessel) -> f64 {
    const WATER_ML_PER_MOL: f64 = 18.07;
    let liquid = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && p.phase != crate::species::Phase::Gas)
            .filter(|p| p.phase != crate::species::Phase::Solid)
            .map(|p| p.moles.0)
            .sum()
    };
    let water = liquid("water");
    let (mut moles, mut volume, mut gamma_v, mut q_v) = (0.0, 0.0, 0.0, 0.0);
    for (key, gamma, q) in SOLVENT_GAMMAS {
        let n = liquid(key);
        let Some(data) = crate::species::lookup_key(key).filter(|_| n > 0.0) else {
            continue;
        };
        let ml = n * data.molar_mass / data.density;
        moles += n;
        volume += ml;
        gamma_v += gamma * ml;
        q_v += q * ml;
    }
    if volume <= 0.0 {
        return WATER_GAMMA_N_PER_M;
    }
    let (gamma_o, q, v_o) = (gamma_v / volume, q_v / volume, volume / moles);
    let phi_w = water * WATER_ML_PER_MOL / (water * WATER_ML_PER_MOL + volume);
    if phi_w <= 1e-6 {
        return gamma_o;
    }
    let b = (phi_w.powf(q) / (1.0 - phi_w)).log10();
    // The published coefficient takes dyn/cm.
    let w = 0.441 * q / vessel.temperature.0
        * (1000.0 * gamma_o * v_o.powf(2.0 / 3.0) / q
            - 1000.0 * WATER_GAMMA_N_PER_M * WATER_ML_PER_MOL.powf(2.0 / 3.0));
    let target = 10f64.powf(b + w);
    // Water's share of the surface, from share^q / (1 - share) = target.
    let (mut low, mut high) = (0.0f64, 1.0f64);
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if mid.powf(q) < target * (1.0 - mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    let share = 0.5 * (low + high);
    (share * WATER_GAMMA_N_PER_M.powf(0.25) + (1.0 - share) * gamma_o.powf(0.25)).powi(4)
}

fn surface_gamma(vessel: &Vessel) -> f64 {
    let reducer = reducer_fraction(vessel);
    let solvent = solvent_gamma(vessel);
    // A detergent brings the surface down to its own film, never below what
    // the solvent has already done.
    solvent.min(solvent - (solvent - SOAPY_GAMMA_FRACTION * WATER_GAMMA_N_PER_M).max(0.0) * reducer)
}

/// Length of the edge one piece of `grams` presents to the surface.
///
/// A needle ten times heavier is not ten times longer: a solid of the same
/// shape grows with the cube root of its mass. The reviewed length per gram
/// holds at the everyday mass below. Matchsticks and the like come as
/// several pieces, and their length simply adds up.
fn support_length_m(recipe_id: &str, grams: f64, per_gram: f64) -> f64 {
    let piece = match recipe_id {
        "household/sewing-needle" => 0.3,
        "household/razor-blade" => 0.6,
        _ => return grams * per_gram,
    };
    per_gram * piece * (grams / piece).cbrt()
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
            existing.support_length_m += support_length_m(&recipe.id, grams, support_per_gram);
            existing.weight_n += grams * 1e-3 * G;
        } else {
            out.push(SurfaceObjectState {
                recipe_id: recipe.id.clone(),
                name: recipe.name.clone(),
                support_length_m: support_length_m(&recipe.id, grams, support_per_gram),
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
    let reducer = reducer_fraction(vessel);

    // Free-surface dome on an overfilled beaker (corpus A). Dissolved salt
    // takes up room and leaves the surface alone; a solvent or a detergent
    // weakens the surface that holds the dome up.
    let gamma = surface_gamma(vessel);
    if let Some(capacity) = nominal_capacity_l(&vessel.label) {
        let volume = crate::buoyancy::solution_volume_ml(vessel).unwrap_or(0.0) / 1000.0;
        if volume > capacity + 0.0005 && volume <= capacity + 0.015 {
            if reducer > 0.05 {
                out.push(Phrase::bare(
                    "look.surface-dome-collapsed",
                    "detergent lowers the surface tension and the water dome collapses, overflowing the beaker",
                ));
            } else if gamma < DOME_GAMMA_FRACTION * WATER_GAMMA_N_PER_M {
                out.push(Phrase::bare(
                    "look.surface-dome-collapsed-solvent",
                    "the mixed-in solvent lowers the surface tension: the dome above the rim collapses and the liquid overflows the beaker",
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
    } else if joined.to_ascii_lowercase().contains("needle") {
        out.push(Phrase::bare(
            "look.surface-needle-too-heavy",
            "the steel sewing needle sinks: the surface of this liquid cannot carry its weight",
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
    use crate::species::Phase;
    use crate::units::Moles;
    use crate::{SpeciesId, VesselId};

    fn mixture(water_g: f64, solvent: &str, solvent_g: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "beaker");
        for (key, grams) in [("water", water_g), (solvent, solvent_g)] {
            let data = crate::species::lookup_key(key).expect("registry liquid");
            if grams > 0.0 {
                v.deposit(
                    SpeciesId::new(key),
                    Moles(grams / data.molar_mass),
                    Phase::Liquid,
                );
            }
        }
        v
    }

    /// Ethanol pulls water down steeply at first and then flattens out:
    /// about 48 mN/m at 10 % by mass and 30 mN/m at 40 % (Vazquez, Alvarez
    /// and Navaza, J. Chem. Eng. Data 40 (1995) 611, doi:10.1021/je00019a016).
    #[test]
    fn alcohol_lowers_the_surface_tension_as_measured() {
        assert!((solvent_gamma(&mixture(100.0, "ethanol", 0.0)) - 0.072).abs() < 1e-9);
        assert!((solvent_gamma(&mixture(0.0, "ethanol", 100.0)) - 0.022).abs() < 1e-3);
        let ten = solvent_gamma(&mixture(90.0, "ethanol", 10.0));
        let forty = solvent_gamma(&mixture(60.0, "ethanol", 40.0));
        assert!((ten - 0.048).abs() < 0.006, "{ten}");
        assert!((forty - 0.030).abs() < 0.004, "{forty}");
    }

    #[test]
    fn a_heavier_needle_does_not_grow_its_edge_in_proportion() {
        let edge = |grams| support_length_m("household/sewing-needle", grams, 0.13);
        assert!((edge(0.3) - 0.039).abs() < 1e-12);
        assert!((edge(2.4) / edge(0.3) - 2.0).abs() < 1e-12);
    }
}
