//! Bounded tea/apple tannin observations for the corpus A experiments.
//!
//! This is a qualitative classroom observable, not a tannin speciation
//! model. The unresolved remainder of the tea and apple-juice recipes is
//! taken to contain a fixed small tannin share; with iron(III) it shows the
//! familiar black iron-gall coloration, citrate/lemon lightens it, and the
//! tea tannin coagulates egg-white protein. No molecule, rate law, acid
//! equilibrium of gallotannins, or measured ink formulation is claimed.

use crate::species::Phase;
use crate::vessel::Vessel;

// Shares of each recipe's unresolved remainder (portion.amount already
// holds the unresolved mass, not the total sample mass).
const TEA_TANNIN_SHARE: f64 = 0.80;
const APPLE_TANNIN_SHARE: f64 = 0.30;
const TRACE: f64 = 1e-9;

/// True when the vessel holds a source whose unresolved matter includes
/// the reviewed tea/apple tannin share.
pub fn tannin_mass_g(vessel: &Vessel) -> f64 {
    vessel
        .unresolved_materials
        .iter()
        .map(|portion| {
            let share = match portion.recipe_id.as_str() {
                "household/sweetened-tea" => TEA_TANNIN_SHARE,
                "household/apple-juice-surrogate" => APPLE_TANNIN_SHARE,
                _ => 0.0,
            };
            portion.amount * share
        })
        .sum()
}

/// Dissolved iron(III) inventory in the aqueous phase, across the routed
/// complexes the aqueous engine books.
pub fn iron_iii_moles(vessel: &Vessel) -> f64 {
    const SPECIES: &[&str] = &[
        "Fe+3",
        "FeOH+2",
        "Fe(OH)2+",
        "Fe2(OH)2+4",
        "Fe3(OH)4+5",
        "FeCl+2",
        "FeCl2+",
        "FeSO4+",
        "Fe(SO4)2-",
        "FeHSO4+2",
        "FeOH2+",
        "Fe(OH)3",
    ];
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && SPECIES.contains(&p.species.0.as_str()))
        .map(|p| p.moles.0)
        .sum()
}

fn dissolved(vessel: &Vessel, keys: &[&str]) -> bool {
    vessel.contents.iter().any(|p| {
        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.moles.0 > TRACE
            && keys.contains(&p.species.0.as_str())
    })
}

fn citrate_present(vessel: &Vessel) -> bool {
    dissolved(
        vessel,
        &["C6H5O7-3", "citric_acid", "H2(Citrate)-", "H(Citrate)-2"],
    ) || vessel
        .unresolved_materials
        .iter()
        .any(|p| p.recipe_id == "household/lemon-juice-surrogate" && p.amount > 1e-6)
}

/// Share of the dissolved iron(III) from which the ink counts as bleached.
/// Editorial: a tenth of the ink left is brown, not black. Kerotakis has no
/// constant for iron(III) on tea tannin, so which ligand wins is not solved.
const IRON_TAKEN: f64 = 0.9;

/// The share of the dissolved iron(III) that the solve finds in oxalate
/// complexes; zero without a characterised solution.
fn iron_iii_share_in_oxalate(vessel: &Vessel) -> f64 {
    let Some(solution) = vessel.solution.as_ref() else {
        return 0.0;
    };
    // The iron(II) complexes are neutral and -2.
    let held: f64 = solution
        .species
        .iter()
        .filter(|s| {
            matches!(
                s.name.as_str(),
                "Fe(Oxalate)+" | "Fe(Oxalate)2-" | "Fe(Oxalate)3-3"
            )
        })
        .map(|s| s.molality)
        .sum();
    // Litres stand in for kilograms of water.
    let kg = vessel.solvent_volume().0;
    let total = iron_iii_moles(vessel);
    if total <= TRACE || kg <= 0.0 {
        return 0.0;
    }
    held * kg / total
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TanninColour {
    None,
    BlackInk,
    Lightened,
    /// The solve finds the iron(III) in oxalate complexes.
    HeldByOxalate,
}

/// The visible tannin-iron state in this vessel.
pub fn colour(vessel: &Vessel) -> TanninColour {
    if tannin_mass_g(vessel) <= TRACE || iron_iii_moles(vessel) <= TRACE {
        return TanninColour::None;
    }
    if citrate_present(vessel) {
        TanninColour::Lightened
    } else if iron_iii_share_in_oxalate(vessel) >= IRON_TAKEN {
        TanninColour::HeldByOxalate
    } else {
        TanninColour::BlackInk
    }
}

/// Whether tea tannin is present in enough quantity to coagulate the
/// recipe-level protein in this vessel.
pub fn coagulates_protein(vessel: &Vessel, protein_mass_g: f64) -> bool {
    protein_mass_g > TRACE && tannin_mass_g(vessel) / protein_mass_g >= 0.05
}
