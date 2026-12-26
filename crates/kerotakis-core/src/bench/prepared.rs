//! Prepared-object, paper-mark, soap-precipitation, and vessel-time helpers for `Bench`.

use crate::material::{self, MaterialRecipe, MaterialRole};
use crate::ops::Event;
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::{Headspace, LemonPaperMarkState, Vessel};

use super::BenchError;

/// Advance the slow clocks for one vessel. `WAIT` calls this for the whole
/// bench; timed apparatus calls it only for the vessel being operated.
/// The clocks themselves, and their order, live in `clock.rs`.
pub(super) fn advance_prepared_objects(vessel: &mut Vessel, seconds: f64, events: &mut Vec<Event>) {
    if seconds <= 0.0 {
        return;
    }
    let volume_l = vessel.liquid_volume().0.max(1e-9);
    let external_osmolarity = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 != "water" && matches!(p.phase, Phase::Aqueous | Phase::Liquid))
        .map(|p| p.moles.0)
        .sum::<f64>()
        / volume_l;
    let external_water = vessel
        .contents
        .iter()
        .find(|p| p.species.0 == "water")
        .map_or(0.0, |p| p.moles.0);
    let ascorbate = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "ascorbic_acid")
        .map(|p| p.moles.0)
        .sum::<f64>();
    let oxygen_fraction = if matches!(vessel.headspace, Headspace::Open) {
        0.21
    } else {
        0.0
    };
    let mut water_delta = 0.0;
    for object in &mut vessel.material_objects {
        let Some(recipe) = material::lookup(&object.material, None) else {
            continue;
        };
        object.state.elapsed_seconds += seconds;
        if let Some(internal) = recipe.roles.iter().find_map(|role| match role {
            MaterialRole::OsmoticMembrane {
                internal_osmolarity_mol_per_litre,
            } => Some(*internal_osmolarity_mol_per_litre),
            _ => None,
        }) {
            if let Some(prediction) =
                crate::kitchen_biology::egg_osmosis(internal, external_osmolarity, seconds)
            {
                if let Some(water) = object
                    .components
                    .iter_mut()
                    .find(|c| c.species.0 == "water")
                {
                    let requested = water.moles.0 * prediction.water_fraction;
                    let signed = match prediction.direction {
                        crate::kitchen_biology::OsmosisDirection::IntoObject => {
                            requested.min((external_water - water_delta).max(0.0))
                        }
                        crate::kitchen_biology::OsmosisDirection::OutOfObject => {
                            -requested.min(water.moles.0)
                        }
                        crate::kitchen_biology::OsmosisDirection::Balanced => 0.0,
                    };
                    water.moles.0 += signed;
                    water_delta += signed;
                    // No fallback. This used to read
                    // `.map_or(18.01528, |d| d.molar_mass)`, which is a
                    // silent disagreement waiting to happen: the registry
                    // record says 18.015, so the two branches of that
                    // expression returned different numbers, and the branch
                    // that could not be reached was the one that would have
                    // been wrong. The constant IS the record, generated from
                    // the pack at build time, so there is nothing left to
                    // miss.
                    let grams = signed * crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
                    object.mass_g += grams;
                    object.state.exchanged_water_moles += signed;
                    if signed.abs() > 1e-15 {
                        events.push(Event::OsmosisChanged {
                            vessel: vessel.id,
                            material: object.material.clone(),
                            water_moles: signed,
                            mass_change_g: grams,
                        });
                    }
                }
            }
        }
        if recipe
            .roles
            .iter()
            .any(|role| matches!(role, MaterialRole::BrowningSurface))
        {
            if let Some(fraction) = crate::kitchen_biology::apple_browning(
                object.state.elapsed_seconds,
                oxygen_fraction,
                ascorbate / object.mass_g.max(1e-9),
            ) {
                if fraction > object.state.browned_fraction + 1e-9 {
                    object.state.browned_fraction = fraction;
                    events.push(Event::BrowningChanged {
                        vessel: vessel.id,
                        material: object.material.clone(),
                        browned_fraction: fraction,
                    });
                }
            }
        }
    }
    if water_delta > 0.0 {
        vessel.withdraw_phase(&SpeciesId::new("water"), Moles(water_delta), Phase::Liquid);
    } else if water_delta < 0.0 {
        vessel.deposit(SpeciesId::new("water"), Moles(-water_delta), Phase::Liquid);
    }
}

fn material_total_g(vessel: &Vessel, recipe_id: &str) -> Option<f64> {
    let recipe = material::all().into_iter().find(|r| r.id == recipe_id)?;
    let unresolved_fraction = recipe.unresolved_fraction?.lower;
    (unresolved_fraction > 0.0).then(|| {
        vessel
            .unresolved_materials
            .iter()
            .filter(|p| p.recipe_id == recipe_id)
            .map(|p| p.amount / unresolved_fraction)
            .sum()
    })
}

pub(super) fn recognize_lemon_paper_mark(vessel: &mut Vessel, events: &mut Vec<Event>) {
    if vessel.lemon_paper_mark.is_some() {
        return;
    }
    let Some(lemon_amount_g) = material_total_g(vessel, "household/lemon-juice-surrogate") else {
        return;
    };
    let Some(paper_amount_g) = material_total_g(vessel, "household/paper-sheet") else {
        return;
    };
    if lemon_amount_g <= 0.0 || paper_amount_g <= 0.0 {
        return;
    }
    vessel.lemon_paper_mark = Some(LemonPaperMarkState {
        lemon_amount_g,
        paper_amount_g,
        dry: false,
        browned_fraction: 0.0,
    });
    events.push(Event::LemonPaperMarked {
        vessel: vessel.id,
        lemon_amount_g,
        paper_amount_g,
    });
}

/// Does sensible cooling of this vessel have to stop at the partial-freezing
/// model boundary ([`crate::states::BRINE_MODEL_MIN_K`])?
///
/// Yes when it holds liquid water with something dissolved in it AND the
/// state equilibrator cannot place that solution's freezing above the
/// boundary: its liquidus is non-finite, outside the solvent model's stated
/// range, or itself at or below the boundary. Below the boundary such a
/// solution owes salt crystallisation and a eutectic phase diagram the bench
/// does not model, and the equilibrator refuses there without moving the
/// temperature, so nothing else would stop the thermometer.
pub(super) fn freezing_boundary_binds(v: &Vessel) -> bool {
    let liquid_water = v
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);
    if !liquid_water
        || crate::cryohydrate::floor_k(v).is_some()
        || crate::cold_brine::reaches(v)
        || crate::freezing_curve::of(v).is_some()
    {
        return false;
    }
    let (mut t, _) = crate::solve::vessel_transitions(v);
    if !(t.solute_molality.is_finite() && t.solute_molality > 0.0) {
        // No particle census yet (nothing solved this vessel): count the
        // dissolved stock as ideal particles, the same fallback the state
        // equilibrator's solvent activity takes.
        let water_kg: f64 = v
            .contents
            .iter()
            .filter(|p| p.species.0 == "water" && p.phase == Phase::Liquid)
            .map(|p| p.moles.0)
            .sum::<f64>()
            * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let dissolved: f64 = v
            .contents
            .iter()
            .filter(|p| p.phase == Phase::Aqueous)
            .map(|p| p.moles.0)
            .sum();
        if dissolved <= 0.0 || water_kg <= 0.0 {
            return false;
        }
        t = crate::states::transitions_with(
            crate::states::SolventActivity::ideal(),
            dissolved / water_kg,
            v.pressure.0 / 1000.0,
        )
        .0;
    }
    let owned_above = t.freezing_k.is_finite()
        && t.within_model_range()
        && t.freezing_k > crate::states::BRINE_MODEL_MIN_K;
    !owned_above
}

pub(super) fn brown_dry_lemon_mark(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let Some(mark) = vessel.lemon_paper_mark.as_mut() else {
        return;
    };
    // A narrow classroom observable: a dry lemon mark becomes visibly brown
    // across 350–450 K. This is not a molecular caramelisation/Maillard model.
    if !mark.dry || vessel.temperature.0 < 350.0 {
        return;
    }
    let fraction = ((vessel.temperature.0 - 350.0) / 100.0).clamp(0.0, 1.0);
    if fraction <= mark.browned_fraction + 1e-9 {
        return;
    }
    mark.browned_fraction = fraction;
    events.push(Event::LemonPaperBrowned {
        vessel: vessel.id,
        browned_fraction: fraction,
        temperature_k: vessel.temperature.0,
    });
}

pub(super) fn precipitate_declared_soap(
    vessel: &mut Vessel,
    recipe: &MaterialRecipe,
    events: &mut Vec<Event>,
) {
    let Some(eq_per_g) = recipe.roles.iter().find_map(|role| match role {
        MaterialRole::FattySoapEquivalent { moles_per_gram } => Some(*moles_per_gram),
        _ => None,
    }) else {
        return;
    };
    let Some(index) = vessel
        .unresolved_materials
        .iter()
        .rposition(|p| p.recipe_id == recipe.id)
    else {
        return;
    };
    let soap_g = vessel.unresolved_materials[index].amount;
    // A visible soap-scum aggregate needs enough dissolved divalent
    // hardness to balance the soap (not a nanomole trace left after a
    // builder softened the water); editorial classroom visibility floor,
    // not a measured scum threshold.
    const SCUM_VISIBLE_MOL: f64 = 5.0e-6;
    let ca = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Ca+2")
        .map(|p| p.moles.0)
        .sum::<f64>();
    let mg = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == "Mg+2")
        .map(|p| p.moles.0)
        .sum::<f64>();
    let Some(scum) = crate::kitchen_biology::soap_scum(ca + mg, soap_g * eq_per_g) else {
        return;
    };
    if scum.divalent_ion_bound_moles < SCUM_VISIBLE_MOL {
        return;
    }
    let ca_take = scum.divalent_ion_bound_moles.min(ca);
    let mg_take = scum.divalent_ion_bound_moles - ca_take;
    let soap_mass_g = scum.soap_bound_moles / eq_per_g;
    let ion_mass_g = ca_take
        * species::lookup(&SpeciesId::new("Ca+2")).map_or(40.078, |data| data.molar_mass)
        + mg_take * species::lookup(&SpeciesId::new("Mg+2")).map_or(24.305, |data| data.molar_mass);
    let sodium_mass_g = scum.soap_bound_moles
        * species::lookup(&SpeciesId::new("Na+")).map_or(22.989_769, |data| data.molar_mass);
    // The aggregate receives exactly the consumed sodium-soap mass plus the
    // bound Ca/Mg mass, less the sodium returned to solution. This keeps the
    // ledger exact for calcium, magnesium, and mixtures of the two.
    let aggregate_mass_g = soap_mass_g + ion_mass_g - sodium_mass_g;
    vessel.withdraw_phase(&SpeciesId::new("Ca+2"), Moles(ca_take), Phase::Aqueous);
    vessel.withdraw_phase(&SpeciesId::new("Mg+2"), Moles(mg_take), Phase::Aqueous);
    vessel.deposit(
        SpeciesId::new("Na+"),
        Moles(scum.soap_bound_moles),
        Phase::Aqueous,
    );
    vessel.unresolved_materials[index].amount =
        (soap_g - scum.soap_bound_moles / eq_per_g).max(0.0);
    let state = vessel.soap_scum.get_or_insert_with(Default::default);
    state.aggregate_mass_g += aggregate_mass_g;
    state.divalent_ion_moles += scum.divalent_ion_bound_moles;
    state.soap_equivalent_moles += scum.soap_bound_moles;
    events.push(Event::SoapScumFormed {
        vessel: vessel.id,
        aggregate_mass_g,
        divalent_ion_moles: scum.divalent_ion_bound_moles,
    });
}

pub(super) fn advance_vessel_time(
    vessel: &mut Vessel,
    seconds: f64,
    settle_under_gravity: bool,
    kinetic_context: crate::kinetics::KineticContext,
    events: &mut Vec<Event>,
) -> Result<(), BenchError> {
    crate::clock::advance(
        vessel,
        seconds,
        crate::clock::ClockContext {
            settle_under_gravity,
            kinetic: kinetic_context,
            excluded_kinetic_reactions: Vec::new(),
            ..Default::default()
        },
        events,
    )?;
    advance_prepared_objects(vessel, seconds.max(0.0), events);
    Ok(())
}
