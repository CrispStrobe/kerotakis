//! Minimal recipe-level protein state for named biological materials.
//!
//! Proteins are polydisperse macromolecules, not honest small-molecule
//! species with one formula and molar mass. This bridge therefore keeps mass
//! in the conserved material portion and exposes only reviewed, bounded
//! material behaviour: protein inventory and heat denaturation.

use crate::material::{self, MaterialBasis};
use crate::vessel::Vessel;

#[derive(Debug, Clone, PartialEq)]
pub struct ProteinObservation {
    pub material: String,
    pub recipe_id: String,
    pub protein_mass_g: f64,
    pub denatured_fraction: f64,
    pub coagulated: bool,
}

#[derive(Clone, Copy)]
struct ProteinProfile {
    recipe_id: &'static str,
    protein_share_of_unresolved: f64,
    denaturation_onset_c: Option<f64>,
    denaturation_full_c: Option<f64>,
    coagulates: bool,
    /// Share of this material's protein that water can leach out when the
    /// material is shaken/filtered with liquid water. A recipe-level
    /// extraction descriptor, not a kinetic solubility law.
    water_extractable_fraction: f64,
}

const PROFILES: &[ProteinProfile] = &[
    ProteinProfile {
        recipe_id: "food/egg-white",
        protein_share_of_unresolved: 0.95,
        denaturation_onset_c: Some(62.0),
        denaturation_full_c: Some(70.0),
        coagulates: true,
        water_extractable_fraction: 0.0,
    },
    ProteinProfile {
        recipe_id: "food/gelatin",
        protein_share_of_unresolved: 1.0,
        // Gelatine is collagen that has already been denatured during
        // manufacture; cooling gelation is a separate structural transition.
        denaturation_onset_c: None,
        denaturation_full_c: None,
        coagulates: false,
        water_extractable_fraction: 0.0,
    },
    ProteinProfile {
        recipe_id: "food/cream",
        protein_share_of_unresolved: 0.071,
        denaturation_onset_c: Some(70.0),
        denaturation_full_c: Some(85.0),
        coagulates: false,
        water_extractable_fraction: 0.0,
    },
    // Whole milk: 3.15 g protein per 100 g (USDA FoodData Central, SR Legacy
    // NDB 01077, milk, whole, 3.25 % milkfat), out of the recipe's 12.20 %
    // unresolved remainder. Casein does not heat-set; the whey proteins
    // denature over the same window as cream's, and milk does not coagulate
    // on heating alone.
    ProteinProfile {
        recipe_id: "household/whole-milk-surrogate",
        protein_share_of_unresolved: 0.0315 / 0.122_014_9,
        denaturation_onset_c: Some(70.0),
        denaturation_full_c: Some(85.0),
        coagulates: false,
        water_extractable_fraction: 0.0,
    },
    ProteinProfile {
        recipe_id: "food/albumin",
        protein_share_of_unresolved: 1.0,
        denaturation_onset_c: Some(60.0),
        denaturation_full_c: Some(75.0),
        coagulates: true,
        water_extractable_fraction: 0.0,
    },
    // Raw lean muscle: about 21% of the wet mass is protein (28% unresolved
    // remainder x three quarters protein), and water leaches a bounded share
    // of it (sarcoplasmic proteins and myoglobin) when chopped meat is
    // shaken and filtered. The extractable share is editorial: about a
    // quarter of muscle protein is water-soluble, while the myofibrillar
    // and connective-tissue majority stays with the meat.
    ProteinProfile {
        recipe_id: "food/meat",
        protein_share_of_unresolved: 0.75,
        denaturation_onset_c: Some(45.0),
        denaturation_full_c: Some(70.0),
        coagulates: true,
        water_extractable_fraction: 0.25,
    },
];

pub fn is_protein_recipe(recipe_id: &str) -> bool {
    PROFILES
        .iter()
        .any(|profile| profile.recipe_id == recipe_id)
}

/// Record the irreversible envelope of the existing temperature thresholds.
/// This is a qualitative history model, not a measured time-dependent rate law.
/// Call after physical state changes; observing a sample never mutates it.
pub fn record_heat_history(vessel: &mut Vessel) {
    let celsius = vessel.temperature.to_celsius();
    if !celsius.is_finite() {
        return;
    }
    // Enzyme lots (the catalase in dry yeast, a weighed-out protease) are
    // proteins too: past their profile's denaturation temperature they are
    // marked dead for good, which the kinetic catalyst reads.
    let kelvin = vessel.temperature.0;
    for lot in &mut vessel.lots {
        if crate::enzyme::profile(&lot.species.0)
            .is_some_and(|profile| kelvin > profile.denatures_above_k)
        {
            lot.heat_denatured = true;
        }
    }
    if vessel.dissolved_protein_g > 0.0 {
        if let Some(profile) = PROFILES.iter().find(|p| p.recipe_id == "food/meat") {
            vessel.dissolved_protein_denatured_fraction = vessel
                .dissolved_protein_denatured_fraction
                .max(temperature_fraction(profile, celsius))
                .clamp(0.0, 1.0);
        }
    }
    let chemical = chemical_fraction(vessel);
    for portion in &mut vessel.unresolved_materials {
        if let Some(profile) = PROFILES.iter().find(|p| p.recipe_id == portion.recipe_id) {
            portion.protein_denatured_fraction = portion
                .protein_denatured_fraction
                .max(temperature_fraction(profile, celsius))
                .max(chemical)
                .clamp(0.0, 1.0);
        }
    }
}

/// Relative permittivity of the liquid below which dissolved protein is
/// treated as precipitated: a solvent less polar than water stops keeping the
/// charged molecules apart. EDITORIAL: cold-ethanol fractionation of plasma
/// proteins (Cohn et al., J. Am. Chem. Soc. 68 (1946) 459) precipitates most
/// protein between about 8 and 40 % ethanol depending on pH and temperature;
/// this is the permittivity of water with a quarter of its volume ethanol.
const PRECIPITATES_BELOW_PERMITTIVITY: f64 = 65.0;

const WATER_PERMITTIVITY: f64 = 78.54;

/// Static permittivities at 25 °C (acetonitrile: 20 °C) of solvents that mix
/// with water in all proportions. A. A. Maryott and E. R. Smith, NBS Circular
/// 514 (1951). Glycols and glycerol are left out on purpose: they keep a
/// protein folded in spite of their permittivity.
const PRECIPITATING_SOLVENTS: &[(&str, f64)] = &[
    ("methanol", 32.63),
    ("ethanol", 24.30),
    ("propan_1_ol", 20.1),
    ("isopropanol", 18.3),
    ("propanone", 20.7),
    ("acetonitrile", 37.5),
];

/// pH below which a mineral acid coagulates protein. EDITORIAL: egg white
/// clouds with vinegar's pH hardly at all and sets in molar mineral acid.
const ACID_COAGULATES_BELOW_PH: f64 = 0.8;

/// Heavy-metal cations that denature and precipitate protein by binding to
/// its side chains (the reason egg white is a first-aid antidote for them).
const HEAVY_METAL_IONS: &[&str] = &["Cu+2", "Ag+", "Pb+2", "Zn+2", "Fe+3"];

/// Protein denatured by the solution itself rather than by heat: a
/// qualitative history like the heat envelope, not a rate law.
fn chemical_fraction(vessel: &Vessel) -> f64 {
    use crate::species::Phase;
    // Tea tannin coagulates egg-white protein (corpus A).
    let protein_mass: f64 = vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let profile = PROFILES
                .iter()
                .find(|profile| profile.recipe_id == portion.recipe_id)?;
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            let grams = match portion.basis {
                MaterialBasis::MassFraction => portion.amount,
                MaterialBasis::VolumeFraction => portion.amount * recipe.bulk_density?.value,
                MaterialBasis::MoleFraction => return None,
            };
            Some(grams * profile.protein_share_of_unresolved)
        })
        .sum();
    if crate::tannin::coagulates_protein(vessel, protein_mass) {
        return 1.0;
    }
    let litres = vessel.solvent_volume().0;
    if litres <= 0.0 {
        return 0.0;
    }
    // Volume-fraction average of the permittivities.
    let lowering: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid)
        .filter_map(|p| {
            let (_, permittivity) = PRECIPITATING_SOLVENTS
                .iter()
                .find(|(key, _)| *key == p.species.0)?;
            let data = crate::species::lookup(&p.species)?;
            let share = p.moles.0 * data.molar_mass / data.density / 1000.0 / litres;
            Some(share * (WATER_PERMITTIVITY - permittivity))
        })
        .sum();
    if WATER_PERMITTIVITY - lowering <= PRECIPITATES_BELOW_PERMITTIVITY {
        return 1.0;
    }
    if vessel
        .solution
        .as_ref()
        .is_some_and(|solution| solution.ph < ACID_COAGULATES_BELOW_PH)
    {
        return 1.0;
    }
    // In strong alkali copper is held by the biuret chelate instead, which
    // leaves the solution clear and violet.
    if crate::reducing_sugar::alkaline(vessel) {
        return 0.0;
    }
    let metal: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && HEAVY_METAL_IONS.contains(&p.species.0.as_str()))
        .map(|p| p.moles.0)
        .sum();
    let sites = crate::biuret::peptide_sites(vessel);
    if metal <= 0.0 || sites <= 0.0 {
        return 0.0;
    }
    (metal / sites).clamp(0.0, 1.0)
}

fn temperature_fraction(profile: &ProteinProfile, celsius: f64) -> f64 {
    match (profile.denaturation_onset_c, profile.denaturation_full_c) {
        (Some(onset), Some(full)) => ((celsius - onset) / (full - onset)).clamp(0.0, 1.0),
        // Manufactured gelatine begins in the denatured state.
        _ => 1.0,
    }
}

/// Leach the water-extractable protein fraction from unresolved biological
/// material into the vessel's dissolved-protein pool. Called by operations
/// that separate liquid from solids (filtration) while liquid water is
/// present; the conserved unresolved mass stays with the solid, and the
/// extracted protein is tracked as a separate dissolved pool that carries
/// through pours and filtrations. Idempotent per portion: a second filter
/// of the same solid does not re-extract the same share.
pub fn extract_into_liquid(vessel: &mut Vessel) {
    use crate::species::Phase;
    let has_liquid_water = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 1e-9);
    if !has_liquid_water {
        return;
    }
    let mut extracted = 0.0;
    for portion in &mut vessel.unresolved_materials {
        let Some(profile) = PROFILES
            .iter()
            .find(|profile| profile.recipe_id == portion.recipe_id)
        else {
            continue;
        };
        if profile.water_extractable_fraction <= 0.0 {
            continue;
        }
        let Some(recipe) = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)
        else {
            continue;
        };
        let unresolved_mass_g = match portion.basis {
            MaterialBasis::MassFraction => portion.amount,
            MaterialBasis::VolumeFraction => {
                let Some(density) = recipe.bulk_density.as_ref() else {
                    continue;
                };
                portion.amount * density.value
            }
            MaterialBasis::MoleFraction => continue,
        };
        let already = portion.protein_extracted_fraction.clamp(0.0, 1.0);
        let target = (already + profile.water_extractable_fraction * (1.0 - already)).min(1.0);
        let newly = (target - already).max(0.0);
        if newly > 0.0 {
            extracted += unresolved_mass_g * profile.protein_share_of_unresolved * newly;
            portion.protein_extracted_fraction = target;
        }
    }
    if extracted > 0.0 {
        vessel.dissolved_protein_g += extracted;
    }
}

pub fn observe(vessel: &Vessel) -> Vec<ProteinObservation> {
    let celsius = vessel.temperature.to_celsius();
    vessel
        .unresolved_materials
        .iter()
        .filter_map(|portion| {
            let profile = PROFILES
                .iter()
                .find(|profile| profile.recipe_id == portion.recipe_id)?;
            let recipe = material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
            let unresolved_mass_g = match portion.basis {
                MaterialBasis::MassFraction => portion.amount,
                MaterialBasis::VolumeFraction => portion.amount * recipe.bulk_density?.value,
                MaterialBasis::MoleFraction => return None,
            };
            let denatured_fraction = portion
                .protein_denatured_fraction
                .max(temperature_fraction(profile, celsius))
                .clamp(0.0, 1.0);
            Some(ProteinObservation {
                material: recipe.name,
                recipe_id: recipe.id,
                protein_mass_g: unresolved_mass_g
                    * profile.protein_share_of_unresolved
                    * (1.0 - portion.protein_extracted_fraction.clamp(0.0, 1.0)),
                denatured_fraction,
                coagulated: profile.coagulates && denatured_fraction >= 0.5,
            })
        })
        .filter(|observation| observation.protein_mass_g > 1e-12)
        .chain(
            (vessel.dissolved_protein_g > 1e-12).then(|| ProteinObservation {
                material: "dissolved protein".to_string(),
                recipe_id: "dissolved/protein".to_string(),
                protein_mass_g: vessel.dissolved_protein_g,
                denatured_fraction: vessel.dissolved_protein_denatured_fraction.clamp(0.0, 1.0),
                coagulated: vessel.dissolved_protein_denatured_fraction >= 0.5,
            }),
        )
        .collect()
}
