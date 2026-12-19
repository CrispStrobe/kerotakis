//! Bounded wheat-dough/gluten, milk-curd/whey and peroxidase material
//! observables.
//!
//! These models are state-driven teaching observables. They do not claim
//! viscoelasticity, protein speciation of casein, or enzyme kinetics beyond
//! the declared relative-activity ordering in [`crate::food`].

use crate::material::{self, MaterialBasis, MaterialRole};
use crate::ops::Event;
use crate::phrase::Phrase;
use crate::species::{self, Phase};
use crate::units::Moles;
use crate::vessel::Vessel;
use crate::SpeciesId;

const TRACE: f64 = 1e-12;

/// Casein molar mass is represented as a placeholder macromolecule, not a
/// single molecular formula (individual caseins are ~19-25 kDa).
pub const CASEIN_MOLAR_MASS_G_PER_MOL: f64 = 20_000.0;
/// Lactose mass share of the whole-milk recipe's unresolved solids:
/// 4.81 g lactose per 100 g milk (USDA FoodData Central Foundation Foods
/// 746782, already used by the whole-milk recipe) divided by the recipe's
/// 0.1220149 unresolved fraction.
pub const MILK_LACTOSE_SHARE_OF_UNRESOLVED: f64 = 0.0481 / 0.122_014_9;

fn material_mass_g(
    portion: &crate::vessel::UnresolvedMaterialPortion,
    recipe: &material::MaterialRecipe,
) -> f64 {
    match portion.basis {
        MaterialBasis::MassFraction => portion.amount,
        MaterialBasis::VolumeFraction => recipe
            .bulk_density
            .as_ref()
            .map(|d| portion.amount * d.value)
            .unwrap_or(0.0),
        MaterialBasis::MoleFraction => 0.0,
    }
}

fn dispensed_mass_g(
    portion: &crate::vessel::UnresolvedMaterialPortion,
    recipe: &material::MaterialRecipe,
) -> f64 {
    let unresolved = recipe
        .unresolved_fraction
        .map(|f| f.lower.max(f.upper))
        .unwrap_or(0.0);
    if unresolved <= 0.0 {
        return 0.0;
    }
    material_mass_g(portion, recipe) / unresolved
}

fn has_liquid_water(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DoughObservation {
    pub material: String,
    pub recipe_id: String,
    pub dispensed_mass_g: f64,
    pub gluten_mass_g: f64,
    pub paste: bool,
    pub rise_fraction: f64,
}

/// Wheat-flour/dough matrix in liquid water. A `DoughMatrix` recipe supplies
/// the gluten share and gas-retention efficiency; no role means no dough.
pub fn dough_observation(vessel: &Vessel) -> Option<DoughObservation> {
    if !has_liquid_water(vessel) {
        return None;
    }
    let mut best: Option<DoughObservation> = None;
    for portion in &vessel.unresolved_materials {
        let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let Some((gluten_fraction, retention)) = recipe.roles.iter().find_map(|role| match role {
            MaterialRole::DoughMatrix {
                gluten_fraction_of_unresolved,
                gas_retention_efficiency,
            } => Some((*gluten_fraction_of_unresolved, *gas_retention_efficiency)),
            _ => None,
        }) else {
            continue;
        };
        let dispensed = dispensed_mass_g(portion, &recipe);
        let unresolved = material_mass_g(portion, &recipe);
        let rise = (vessel.food_state.dough_rise_fraction * retention).clamp(0.0, 1.0);
        let candidate = DoughObservation {
            material: recipe.name,
            recipe_id: recipe.id,
            dispensed_mass_g: dispensed,
            gluten_mass_g: unresolved * gluten_fraction,
            paste: dispensed > 0.0,
            rise_fraction: rise,
        };
        if best
            .as_ref()
            .is_none_or(|seen| candidate.dispensed_mass_g > seen.dispensed_mass_g)
        {
            best = Some(candidate);
        }
    }
    best
}

/// Record carbon dioxide evolved or retained in a step when a dough matrix
/// is present in warm liquid. The rise fraction is a bounded volume ratio:
/// CO2 at room molar volume against the dough's own volume (~1 g/mL); an
/// editorial classroom observable, not dough rheology.
pub fn record_leavening(vessel: &mut Vessel, events: &[Event]) {
    let Some(dough) = dough_observation(vessel) else {
        return;
    };
    let mut co2_moles = 0.0;
    for event in events {
        match event {
            Event::GasEvolved {
                vessel: id,
                species,
                moles,
            }
            | Event::GasContained {
                vessel: id,
                species,
                moles,
            }
            | Event::GasProduced {
                vessel: id,
                species,
                moles,
                ..
            } if *id == vessel.id && species.0 == "CO2" => {
                co2_moles += moles.0.max(0.0);
            }
            _ => {}
        }
    }
    if co2_moles <= TRACE || dough.dispensed_mass_g <= TRACE {
        return;
    }
    if vessel.temperature.0 < 293.0 {
        return;
    }
    let gas_litres = co2_moles * 24.465;
    let dough_litres = dough.dispensed_mass_g / 1000.0;
    let rise = (0.85 * gas_litres / dough_litres).clamp(0.0, 1.0);
    if rise > vessel.food_state.dough_rise_fraction {
        vessel.food_state.dough_rise_fraction = rise;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurdSeparation {
    pub material: String,
    pub casein_mass_g: f64,
    pub lactose_mass_g: f64,
}

/// Separate acid-curdled milk solids into retained casein curds and dissolved
/// whey lactose before filtration. Conserves mass exactly: the unresolved
/// aggregate loses the casein and lactose masses; solid casein and aqueous
/// lactose gain them.
pub fn separate_curds_and_whey(vessel: &mut Vessel) -> Option<CurdSeparation> {
    let curd = crate::curdling::observe(vessel)?;
    if curd.separation_progress <= TRACE {
        return None;
    }
    let mut result: Option<CurdSeparation> = None;
    let mut casein_total = 0.0;
    let mut lactose_total = 0.0;
    let mut name = String::new();
    let total_milk_g: f64 = vessel
        .unresolved_materials
        .iter()
        .filter(|p| p.recipe_id == curd.recipe_id)
        .filter_map(|p| {
            let recipe = material::lookup_versioned(&p.recipe_id, p.recipe_version)?;
            Some(material_mass_g(p, &recipe))
        })
        .sum();
    for portion in &mut vessel.unresolved_materials {
        if portion.recipe_id != curd.recipe_id {
            continue;
        }
        let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let unresolved_g = material_mass_g(portion, &recipe);
        if unresolved_g <= TRACE || total_milk_g <= TRACE {
            continue;
        }
        let casein_g = (curd.curd_solids_mass_g * unresolved_g / total_milk_g).min(unresolved_g);
        let lactose_g =
            (unresolved_g * MILK_LACTOSE_SHARE_OF_UNRESOLVED * curd.separation_progress)
                .min((unresolved_g - casein_g).max(0.0));
        if portion.basis == MaterialBasis::MassFraction {
            portion.amount = (portion.amount - casein_g - lactose_g).max(0.0);
        }
        casein_total += casein_g;
        lactose_total += lactose_g;
        name = recipe.name;
    }
    vessel
        .unresolved_materials
        .retain(|portion| portion.amount > 1e-12);
    if casein_total > TRACE {
        vessel.deposit(
            SpeciesId::new("casein"),
            Moles(casein_total / CASEIN_MOLAR_MASS_G_PER_MOL),
            Phase::Solid,
        );
    }
    if lactose_total > TRACE {
        let lactose_m = species::lookup_key("lactose")
            .map(|d| d.molar_mass)
            .unwrap_or(342.297);
        vessel.deposit(
            SpeciesId::new("lactose"),
            Moles(lactose_total / lactose_m),
            Phase::Aqueous,
        );
    }
    if casein_total > TRACE || lactose_total > TRACE {
        result = Some(CurdSeparation {
            material: name,
            casein_mass_g: casein_total,
            lactose_mass_g: lactose_total,
        });
    }
    result
}

/// Whether a retained casein curd residue is present, and whether it is dry.
pub fn casein_residue(vessel: &Vessel) -> Option<bool> {
    let casein_g: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "casein" && p.phase == Phase::Solid)
        .map(|p| p.moles.0 * CASEIN_MOLAR_MASS_G_PER_MOL)
        .sum();
    if casein_g <= crate::OBSERVABLE_MOLES * CASEIN_MOLAR_MASS_G_PER_MOL {
        return None;
    }
    let has_liquid = vessel.liquid_volume().0 > 1e-9;
    Some(!has_liquid)
}

/// Whether dissolved lactose is present in a milk-like aqueous phase.
pub fn has_lactose(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.species.0 == "lactose"
            && matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
    })
}

/// Generic food/biopolymer observation clauses for `look`.
pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    let mut out = Vec::new();
    if let Some(dough) = dough_observation(vessel) {
        out.push(Phrase::new(
            "look.dough-paste",
            "the flour and water form a thick, sticky dough paste with a developed gluten network",
            Vec::new(),
        ));
        if dough.rise_fraction >= 0.08 {
            out.push(Phrase::new(
                "look.dough-leavened-rise",
                "the dough rises noticeably in the warm place as carbon dioxide bubbles are trapped in its gluten network",
                Vec::new(),
            ));
        }
    }
    let mut has_dough_matrix = false;
    let mut has_fermentation_culture = false;
    for portion in &vessel.unresolved_materials {
        let Some(recipe) =
            crate::material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        if recipe
            .roles
            .iter()
            .any(|role| matches!(role, crate::material::MaterialRole::DoughMatrix { .. }))
        {
            has_dough_matrix = true;
        }
        if recipe.roles.iter().any(|role| {
            matches!(
                role,
                crate::material::MaterialRole::FermentationCulture { .. }
            )
        }) {
            has_fermentation_culture = true;
        }
    }
    if has_dough_matrix && has_fermentation_culture {
        out.push(Phrase::bare(
            "look.dough-with-yeast",
            "dry yeast is mixed into the moist dough and begins to hydrate in the flour matrix",
        ));
    }
    if let Some(dry) = casein_residue(vessel) {
        if dry {
            out.push(Phrase::bare(
                "look.casein-curd-residue-drying",
                "there is a pale-yellow curd residue of casein, the milk protein, which slowly hardens as it dries",
            ));
        } else {
            out.push(Phrase::bare(
                "look.casein-curd-residue",
                "pale-yellow curd lumps of casein are suspended in the liquid",
            ));
        }
    }
    if has_lactose(vessel) {
        out.push(Phrase::bare(
            "look.whey-lactose-filtrate",
            "the filtrate is whey, carrying dissolved lactose (milk sugar)",
        ));
    }
    out
}
