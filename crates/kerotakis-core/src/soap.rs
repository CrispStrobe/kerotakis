//! Bounded acid-soap precipitation observable for C1000 experiments 103/104.
//!
//! Fatty-acid soaps are recipe-level sodium soap equivalents. A mineral or
//! organic acid converts a bounded portion of that equivalent into a white
//! insoluble fatty-acid solid (represented by stearic acid as the standard
//! saturated fatty-acid teaching surrogate) and collapses mechanically
//! entrained foam. Detergent-only recipes carry no FattySoapEquivalent role
//! and keep their foam. No micelle, pKa, calcium-soap crystal or exact
//! retail formulation model is claimed.

use crate::material::{self, MaterialRole};
use crate::species::SpeciesId;
use crate::species::{self, Phase};
use crate::units::Moles;
use crate::vessel::Vessel;

const FATTY_ACID: &str = "stearic_acid";
const TRACE: f64 = 1e-12;

fn acid_present(vessel: &Vessel) -> bool {
    if vessel
        .solution
        .as_ref()
        .is_some_and(|s| s.ph.is_finite() && s.ph < 5.5)
    {
        return true;
    }
    // Only an explicitly acidic molecular acid counts; free H+ at any pH
    // and spectator anions like citrate/acetate are not an acid condition.
    vessel
        .contents
        .iter()
        .any(|p| matches!(p.species.0.as_str(), "CH3COOH" | "citric_acid") && p.moles.0 > 1e-6)
}

/// Convert part of any FattySoapEquivalent unresolved material into solid
/// fatty acid when the vessel is acidic, and drop entrapped foam. Returns
/// the precipitated moles when it acted.
pub fn acidify_soap(vessel: &mut Vessel) -> Option<f64> {
    if !acid_present(vessel) {
        return None;
    }
    // Already precipitated by an earlier step: do not manufacture more.
    if vessel
        .contents
        .iter()
        .any(|p| p.species.0 == FATTY_ACID && p.moles.0 > TRACE)
    {
        return None;
    }
    let (index, eq_per_g) =
        vessel
            .unresolved_materials
            .iter()
            .enumerate()
            .find_map(|(index, portion)| {
                let recipe =
                    material::lookup_versioned(&portion.recipe_id, portion.recipe_version)?;
                recipe.roles.iter().find_map(|role| match role {
                    MaterialRole::FattySoapEquivalent { moles_per_gram } => {
                        Some((index, *moles_per_gram))
                    }
                    _ => None,
                })
            })?;
    let soap_g = vessel.unresolved_materials[index].amount;
    let available_moles = (soap_g * eq_per_g).max(0.0);
    if available_moles <= TRACE {
        return None;
    }
    species::lookup(&SpeciesId::new(FATTY_ACID))?;
    // At bench acid doses the conversion is partial: keep the other half
    // of the soap equivalent, matching the manual's light precipitate from
    // an excess of soap solution.
    let precipitated_moles = (available_moles * 0.5).max(0.0);
    let consumed_mass_g = precipitated_moles / eq_per_g;
    vessel.unresolved_materials[index].amount = (soap_g - consumed_mass_g).max(0.0);
    vessel.deposit(
        SpeciesId::new(FATTY_ACID),
        Moles(precipitated_moles),
        Phase::Solid,
    );
    vessel.foam = Default::default();
    Some(precipitated_moles)
}
