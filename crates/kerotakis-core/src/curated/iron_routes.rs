//! Bounded acidic ferric-hexacyanoferrate (Prussian blue) precipitation,
//! warm strong-acid hematite dissolution, and alkaline carbonate discharge routes.

use crate::ops::Event;
use crate::species::{Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

use super::{acid_reserve, refresh_solute_charge, TRACE};

/// Ferric iron with hexacyanoferrate(II) in an acidic aqueous beaker gives
/// the classical Prussian blue precipitate: 4 Fe3+ + 3 Fe(CN)6^4- ->
/// Fe4[Fe(CN)6]3(s). The equilibrium phase lives in the borrowed minteq.v4
/// slice (Ksp 3.3e-41, PRUSSIAN_BLUE in potential_redox), but at the
/// concentrated acidic ionic strengths of a bisulfate extract the native
/// activity-model extrapolation can leave it undersaturated; this bounded
/// curated precipitation runs only while the vessel's characterized aqueous
/// state is acidic (pH at most 6), so carbonate/alkaline media still own
/// their discharge chemistry. No heat or rate is claimed.
fn aqueous_free_protons(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "H+" && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum()
}

pub(super) fn ferric_ferrocyanide_fires(vessel: &Vessel) -> bool {
    let solution_ph = vessel
        .solution
        .as_ref()
        .filter(|solution| {
            solution.scope == crate::vessel::SolutionScope::Complete && solution.ph.is_finite()
        })
        .map(|solution| solution.ph);
    let aqueous_fe3 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Fe+3" && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum::<f64>();
    let basic_species = vessel.contents.iter().any(|p| {
        p.phase == Phase::Aqueous
            && p.moles.0 > TRACE
            && matches!(
                p.species.0.as_str(),
                "CO3-2" | "HCO3-" | "OH-" | "base_equivalents"
            )
    });
    let water_kg: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL)
        .sum();
    let solute_molality = if water_kg > 0.0 {
        vessel
            .contents
            .iter()
            .filter(|p| matches!(p.phase, Phase::Aqueous | Phase::Liquid) && p.species.0 != "water")
            .map(|p| p.moles.0)
            .sum::<f64>()
            / water_kg
    } else {
        0.0
    };
    // The segregated hexacyanoferrate phase is only posed in a genuinely
    // acidic or concentrated ferric-salt medium (>= 0.5 mol/kg total
    // dissolved solute): dilute neutral Turnbull's-blue mixtures are left
    // to the aqueous equilibrium solver, which precipitates them itself.
    let concentrated_ferric_medium =
        aqueous_fe3 > crate::OBSERVABLE_MOLES && solute_molality >= 0.5 && !basic_species;
    let acidic = match solution_ph {
        Some(ph) => ph <= 6.0,
        None => {
            aqueous_free_protons(vessel) > crate::OBSERVABLE_MOLES
                || (!basic_species
                    && (acid_reserve(vessel) > crate::OBSERVABLE_MOLES
                        || concentrated_ferric_medium))
        }
    };
    if !acidic || !vessel.unresolved_materials.is_empty() {
        return false;
    }
    let has = |keys: &[&str]| {
        vessel.contents.iter().any(|p| {
            keys.contains(&p.species.0.as_str())
                && matches!(p.phase, Phase::Aqueous | Phase::Liquid | Phase::Solid)
                && p.moles.0 > TRACE
        })
    };
    has(&["Fe+3"]) && has(&["Fe(CN)6-4", "K4Fe(CN)6", "Na4Fe(CN)6"])
}

pub(super) fn ferric_ferrocyanide_apply(vessel: &mut Vessel, events: &mut Vec<Event>) -> bool {
    if !ferric_ferrocyanide_fires(vessel) {
        return false;
    }
    // A weighed hexacyanoferrate salt may still be sitting as its formula
    // unit before the solve; dissolve just enough of it into the conserved
    // anion and alkali counterion for the precipitation stoichiometry.
    let anion = {
        let amount = |key: &str| -> f64 {
            vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
                .map(|p| p.moles.0)
                .sum()
        };
        amount("Fe(CN)6-4")
    };
    let fe = {
        let amount = |key: &str| -> f64 {
            vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
                .map(|p| p.moles.0)
                .sum()
        };
        amount("Fe+3")
    };
    if anion <= TRACE {
        for (salt, cation, count) in [("K4Fe(CN)6", "K+", 4.0), ("Na4Fe(CN)6", "Na+", 4.0)] {
            let have: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == salt)
                .map(|p| p.moles.0)
                .sum();
            if have <= TRACE {
                continue;
            }
            let take = have.min((fe / 4.0).max(0.0));
            if take <= TRACE {
                break;
            }
            let mut remaining = take;
            for phase in [Phase::Aqueous, Phase::Liquid, Phase::Solid] {
                if remaining <= 0.0 {
                    break;
                }
                remaining -= vessel
                    .withdraw_phase(&SpeciesId::new(salt), Moles(remaining), phase)
                    .0;
            }
            vessel.deposit(SpeciesId::new("Fe(CN)6-4"), Moles(take), Phase::Aqueous);
            vessel.deposit(SpeciesId::new(cation), Moles(count * take), Phase::Aqueous);
            break;
        }
    }
    let amount = |key: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|p| p.species.0 == key && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
            .map(|p| p.moles.0)
            .sum()
    };
    let extent = (amount("Fe+3") / 4.0).min(amount("Fe(CN)6-4") / 3.0);
    if extent <= TRACE {
        return false;
    }
    let mut remaining = 4.0 * extent;
    for phase in [Phase::Aqueous, Phase::Liquid] {
        if remaining <= 0.0 {
            break;
        }
        remaining -= vessel
            .withdraw_phase(&SpeciesId::new("Fe+3"), Moles(remaining), phase)
            .0;
    }
    let mut remaining = 3.0 * extent;
    for phase in [Phase::Aqueous, Phase::Liquid] {
        if remaining <= 0.0 {
            break;
        }
        remaining -= vessel
            .withdraw_phase(&SpeciesId::new("Fe(CN)6-4"), Moles(remaining), phase)
            .0;
    }
    vessel.deposit(SpeciesId::new("Prussian_blue"), Moles(extent), Phase::Solid);
    refresh_solute_charge(vessel);
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: "4 Fe³⁺(aq) + 3 Fe(CN)₆⁴⁻(aq) → Fe₄[Fe(CN)₆]₃↓".to_string(),
    });
    true
}

/// Warm strong-acid dissolution of hematite: Fe2O3(s) + 6 H+ -> 2Fe3+ + 3H2O.
/// The dry bisulfate fusion row cannot see an aqueous bisulfate salt (the
/// solve books it as sodium, sulfate and free proton), so on warming in an
/// acidic characterized solution the oxide is extracted by the same ionic
/// stoichiometry. Neutral/alkaline and carbonate-buffered media are outside
/// this bounded route.
pub(super) fn hematite_acid_dissolution_fires(vessel: &Vessel) -> bool {
    let acidic = vessel.solution.as_ref().is_some_and(|solution| {
        solution.scope == crate::vessel::SolutionScope::Complete
            && solution.ph.is_finite()
            && solution.ph <= 3.0
    }) || aqueous_free_protons(vessel) > crate::OBSERVABLE_MOLES;
    // Unresolved mineral/ash matrix beside the oxide is not an acid sink by
    // itself: the solved pH already reflects any carbonate or alkali in the
    // vessel, so warm strong acid can still extract hematite from ash once
    // residual acidity survives the ash's carbonate.
    if !acidic || vessel.temperature.0 < 305.0 {
        return false;
    }
    let oxide: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Fe2O3" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    oxide > TRACE && acid_reserve(vessel) > TRACE
}

pub(super) fn hematite_acid_dissolution_apply(
    vessel: &mut Vessel,
    events: &mut Vec<Event>,
) -> bool {
    if !hematite_acid_dissolution_fires(vessel) {
        return false;
    }
    let oxide: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Fe2O3" && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    let extent = oxide.min(acid_reserve(vessel) / 6.0);
    if extent <= TRACE {
        return false;
    }
    let need = 6.0 * extent;
    let ledger = crate::displacement::unspent_acidity(vessel).min(need);
    crate::displacement::consume_acidity(vessel, ledger);
    let _ = crate::strong_reserve::consume_literal_acid(vessel, need - ledger);
    vessel.withdraw_phase(&SpeciesId::new("Fe2O3"), Moles(extent), Phase::Solid);
    vessel.deposit(SpeciesId::new("Fe+3"), Moles(2.0 * extent), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("water"), Moles(3.0 * extent), Phase::Liquid);
    refresh_solute_charge(vessel);
    events.push(Event::ReactionOccurred {
        vessel: vessel.id,
        equation: "Fe₂O₃ + 6 H⁺ → 2 Fe³⁺ + 3 H₂O".to_string(),
    });
    true
}

/// A Prussian blue precipitate is discharged by alkaline carbonate:
/// Fe4[Fe(CN)6]3 + 12 H2O -> 4 Fe(OH)3 + 3 Fe(CN)6^4- + 12 H+.
/// The protons are neutralised by carbonate in the following solve. This is
/// the classical alkaline decomposition of Berlin blue and is kept as a
/// bounded core reaction so the paper/spot-test discharging step does not
/// depend on a PHREEQC phase-projection edge case.
pub fn dissolve_prussian_blue_with_carbonate(vessel: &mut Vessel) -> Option<Moles> {
    let carbonate = vessel.contents.iter().any(|p| {
        matches!(
            p.species.0.as_str(),
            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "CO3-2" | "HCO3-" | "CO2(aq)" | "CO2"
        ) && p.moles.0 > 0.0
    });
    if !carbonate {
        return None;
    }
    let blue = SpeciesId::new("Prussian_blue");
    let present: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species == blue && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    if present <= crate::OBSERVABLE_MOLES {
        return None;
    }
    let removed = vessel.withdraw_phase(&blue, Moles(present), Phase::Solid);
    if removed.0 <= 0.0 {
        return None;
    }
    let n = removed.0;
    // Existing ferrous hydroxide is re-posed as ions together with the
    // discharging step; this avoids carrying a metastable Fe(OH)2 solid
    // alongside the freshly precipitated ferric hydroxide into the same
    // two-oxidation-state readback.
    let ferrous = SpeciesId::new("Fe(OH)2");
    let ferrous_present: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species == ferrous && p.phase == Phase::Solid)
        .map(|p| p.moles.0)
        .sum();
    if ferrous_present > 0.0 {
        vessel.withdraw_phase(&ferrous, Moles(ferrous_present), Phase::Solid);
        vessel.deposit(
            SpeciesId::new("Fe+2"),
            Moles(ferrous_present),
            Phase::Aqueous,
        );
        vessel.deposit(
            SpeciesId::new("OH-"),
            Moles(2.0 * ferrous_present),
            Phase::Aqueous,
        );
    }
    vessel.deposit(SpeciesId::new("Fe(OH)3"), Moles(4.0 * n), Phase::Solid);
    vessel.deposit(SpeciesId::new("Fe(CN)6-4"), Moles(3.0 * n), Phase::Aqueous);
    vessel.deposit(SpeciesId::new("H+"), Moles(12.0 * n), Phase::Aqueous);
    Some(removed)
}
