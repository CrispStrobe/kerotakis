//! Paper substrate state, dye/mobile-phase tracking, and post-step updates.

use serde::{Deserialize, Serialize};

use crate::ops::Operator;
use crate::species::Phase;
use crate::vessel::{Vessel, VesselId};

pub const PAPER_KINDS: &[&str] = &[
    "paper_sheet",
    "folded_paper",
    "perforated_paper",
    "filter_paper",
    "filter_paper_strip",
    "writing_paper_strip",
    "paper_towel",
];

/// The hottest a sheet held over a flame gets, K: 200 °C, where writing
/// scorches and the paper, taken away in time, does not catch. Estimate.
pub const HELD_OVER_FLAME_K: f64 = 473.15;

pub fn is_paper(vessel: &Vessel) -> bool {
    PAPER_KINDS.contains(&vessel.label.as_str())
}

/// Declared editorial provenance for T7 paper/chromatography observations.
pub const EDITORIAL_PROVENANCE: &str = "Kerotakis bounded editorial teaching rules for paper substrates: local drop sites, dry indicator strips, dried copper-sulfate invisible writing, permanent-marker resin-bound colorants held at the origin in water, and water-ethanol mobile-phase Rf shifts. No measured Rf, paper-grade calibration, solvent-system partition coefficient or retail ink formulation is claimed; the water Rf values and their water-ethanol shifts are editorial classroom orderings, not external handbook data.";

/// One local reagent application on a paper substrate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperSpot {
    /// 1-based application index on this substrate.
    pub index: usize,
    /// Reagent name as dispensed (species key or material recipe id).
    pub reagent: String,
    /// Role used by the observation rules: `acid`, `alkaline`, `ink`,
    /// `indicator` or `solution`. Older saves also hold `oxidant`, `copper`
    /// and `developer`, which no rule reads.
    pub role: String,
    /// Dyes carried by an ink or indicator application, if any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dyes: Vec<String>,
    /// Finite solution pH immediately after the application, if solved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ph: Option<f64>,
}

/// Bounded visible state of a paper device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PaperState {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub spots: Vec<PaperSpot>,
    /// True once a heat operation has actually been applied to this paper;
    /// dryness alone is not heating.
    #[serde(default, skip_serializing_if = "is_false")]
    pub heated: bool,
}

impl PaperState {
    pub fn is_default(&self) -> bool {
        self.spots.is_empty() && !self.heated
    }
}

pub(super) fn is_false(value: &bool) -> bool {
    !*value
}

/// Mobile phase composition read from the vessel's liquid inventory.
pub fn mobile_phase(vessel: &Vessel) -> crate::instrument::MobilePhase {
    let mut water = 0.0;
    let mut ethanol = 0.0;
    for p in &vessel.contents {
        if !matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
            continue;
        }
        match p.species.0.as_str() {
            "water" | "H2O" => water += p.moles.0,
            "ethanol" => ethanol += p.moles.0,
            _ => {}
        }
    }
    if water + ethanol > 0.0 {
        crate::instrument::MobilePhase::from_ethanol_moles(ethanol, water)
    } else {
        crate::instrument::MobilePhase::Water
    }
}

/// Whether this solid is deliberately not painted as a visible pile on paper.
/// Dried copper sulfate writing is an invisible ink until developed.
pub fn hides_solid_deposit(vessel: &Vessel, species: &str) -> bool {
    is_paper(vessel) && matches!(species, "CuSO4" | "Fe2(SO4)3")
}

/// How far a drop has to move the pH to count as acid or alkaline.
const MOVES_THE_PH: f64 = 0.3;

/// What a drop is to the paper, from what it does and holds, not from its name:
/// a colour that runs, an indicator, or an acid or alkaline drop by the way it
/// moves the pH. `from` and `to` are the pH before and with it.
pub(super) fn spot_role(
    recipe: Option<&str>,
    dyes: &[String],
    from: Option<f64>,
    to: Option<f64>,
) -> &'static str {
    if let Some(recipe) = recipe.filter(|_| !dyes.is_empty()) {
        // An ink may hold nothing but an indicator; the registry calls it ink.
        let only_shows_the_ph = dyes
            .iter()
            .all(|dye| crate::indicator::is_ph_dependent(dye));
        return if only_shows_the_ph && !recipe.contains("-ink") {
            "indicator"
        } else {
            "ink"
        };
    }
    if !dyes.is_empty() {
        return "indicator";
    }
    // Paper that was dry or only wet with water starts out neutral.
    match to.map(|to| to - from.unwrap_or(7.0)) {
        Some(moved) if moved < -MOVES_THE_PH => "acid",
        Some(moved) if moved > MOVES_THE_PH => "alkaline",
        _ => "solution",
    }
}

pub(crate) fn dye_key(key: &str) -> bool {
    matches!(
        key,
        "indigo_carmine" | "betanin" | "anthocyanin" | "litmus" | "curcumin"
    )
}

pub(super) fn recipe_dyes(recipe_id: &str, recipe_version: u32) -> Vec<String> {
    crate::material::lookup_versioned(recipe_id, recipe_version)
        .map(|recipe| {
            recipe
                .components
                .into_iter()
                .filter(|component| dye_key(&component.species_id))
                .map(|component| component.species_id)
                .collect()
        })
        .unwrap_or_default()
}

/// Where the pH that sorts a drop comes from.
#[derive(Clone, Copy)]
enum Drop {
    /// A liquid from another vessel, with its pH there.
    Poured(Option<f64>),
    /// Matter added to the paper, which had this pH before.
    Dosed { onto: Option<f64> },
}

fn record_spot(
    vessel: &mut Vessel,
    reagent: &str,
    recipe_id: Option<(&str, u32)>,
    species_key: Option<&str>,
    drop: Drop,
) {
    let dyes = match (recipe_id, species_key) {
        (Some((id, version)), _) => recipe_dyes(id, version),
        (None, Some(key)) if dye_key(key) => vec![key.to_string()],
        _ => Vec::new(),
    };
    let recipe = recipe_id.map(|(id, _)| id);
    let role = match drop {
        // A poured liquid has a pH of its own.
        Drop::Poured(ph) => spot_role(recipe, &dyes, None, ph),
        Drop::Dosed { onto } => spot_role(recipe, &dyes, onto, solved_ph(vessel)),
    };
    let index = vessel.paper_state.spots.len() + 1;
    let ph = solved_ph(vessel);
    vessel.paper_state.spots.push(PaperSpot {
        index,
        reagent: reagent.to_string(),
        role: role.to_string(),
        dyes,
        ph,
    });
}

pub(super) fn solved_ph(vessel: &Vessel) -> Option<f64> {
    vessel
        .solution
        .as_ref()
        .map(|solution| solution.ph)
        .filter(|ph| ph.is_finite())
}

pub(super) fn source_has(vessel: Option<&Vessel>, predicate: impl Fn(&str) -> bool) -> bool {
    vessel.is_some_and(|v| {
        v.contents
            .iter()
            .any(|p| p.moles.0 > 1e-9 && predicate(&p.species.0))
    })
}

/// Record paper substrate history after an operator has completed. No
/// chemistry or matter moves here; only local application sites and heat
/// history are recorded so observations stay state-driven.
pub fn after_step(vessels: &mut [Vessel], op: &Operator, before: &[(VesselId, Vessel)]) {
    after_step_from(vessels, op, before);
}

pub(crate) fn after_step_from(
    vessels: &mut [Vessel],
    op: &Operator,
    before: &[(VesselId, impl std::borrow::Borrow<Vessel>)],
) {
    let before_of = |id: VesselId| {
        before
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .map(|(_, vessel)| vessel.borrow())
    };
    let dosed = |id: VesselId| Drop::Dosed {
        onto: before_of(id).and_then(solved_ph),
    };
    match op {
        Operator::Heat { vessel, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if is_paper(v) {
                    v.paper_state.heated = true;
                }
            }
        }
        Operator::Add {
            vessel, species, ..
        } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if is_paper(v)
                    && !matches!(species.0.as_str(), "water" | "H2O")
                    && species.0 != "oxygen"
                {
                    let key = species.0.clone();
                    record_spot(v, &key, None, Some(&key), dosed(v.id));
                }
            }
        }
        Operator::AddSolution { vessel, solute, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if is_paper(v) && !matches!(solute.0.as_str(), "water" | "H2O") {
                    let key = solute.0.clone();
                    record_spot(v, &key, None, Some(&key), dosed(v.id));
                }
            }
        }
        Operator::AddMaterial {
            vessel,
            material,
            recipe_id,
            recipe_version,
            ..
        } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if is_paper(v) {
                    let label = if material.trim().is_empty() {
                        recipe_id.clone()
                    } else {
                        material.clone()
                    };
                    if !label.to_lowercase().contains("water") {
                        record_spot(
                            v,
                            &label,
                            Some((recipe_id, *recipe_version)),
                            None,
                            dosed(v.id),
                        );
                    }
                }
            }
        }
        Operator::Decant { from, to, .. } => {
            let source = before_of(*from);
            let source_label = if source_has(source, |k| {
                k.to_lowercase().contains("ammonia")
                    || matches!(k, "NH3" | "NH4+" | "ammonia_solution")
            }) {
                "ammonia solution"
            } else if source_has(source, |k| k.contains("Fe(CN)6")) {
                "hexacyanoferrate solution"
            } else if source_has(source, |k| k.starts_with("Cu")) {
                "copper sulfate solution"
            } else {
                "decanted solution"
            };
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *to) {
                if is_paper(v) {
                    record_spot(
                        v,
                        source_label,
                        None,
                        None,
                        Drop::Poured(source.and_then(solved_ph)),
                    );
                }
            }
        }
        _ => {}
    }
}

pub(super) fn moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

pub(super) fn any_moles(vessel: &Vessel, predicate: impl Fn(&str) -> bool) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| predicate(&p.species.0))
        .map(|p| p.moles.0)
        .sum()
}

pub(super) fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

pub(super) fn has_ammonia(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| matches!(k, "NH3" | "NH4+" | "ammonia_solution")) > 1e-9
}

pub(super) fn has_ferro(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "K4Fe(CN)6" | "Fe(CN)6-4" | "HFe(CN)6-3" | "H2Fe(CN)6-2" | "Na4Fe(CN)6"
        ) || k.contains("Fe(CN)6")
    }) > 1e-9
        || vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && (p.species.0 == "Prussian_blue" || p.species.0.contains("Cu2Fe(CN)6"))
        })
}

pub(super) fn has_ferri(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "K3Fe(CN)6" | "Fe(CN)6-3" | "Na3Fe(CN)6")
    }) > 1e-9
}

pub(super) fn has_iron(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        !is_iron_metal_key(k) && is_dissolved_iron_key(k)
    }) > 1e-9
        || vessel.contents.iter().any(|p| {
            p.phase == Phase::Solid
                && p.moles.0 > crate::OBSERVABLE_MOLES
                && matches!(
                    p.species.0.as_str(),
                    "Prussian_blue" | "Fe2(SO4)3" | "FeSO4"
                )
        })
}

pub(super) fn has_dissolved_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k != "Cu" && (k.starts_with("Cu+") || k.starts_with("Cu(") || k.starts_with("CuSO4"))
    }) > 1e-9
}

pub(super) fn has_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k == "Cu"
            || k.starts_with("Cu+")
            || k.starts_with("Cu(")
            || k.starts_with("CuSO4")
            || k == "Cu(OH)2"
            || k == "CuO"
    }) > 1e-9
}

pub(super) fn is_iron_metal_key(k: &str) -> bool {
    k == "Fe"
}

pub(super) fn is_dissolved_iron_key(k: &str) -> bool {
    !k.contains("Fe(CN)6")
        && (k.starts_with("Fe+")
            || k.starts_with("Fe(")
            || k.contains("FeSO4")
            || k.contains("NH4Fe")
            || k.starts_with("FeOH")
            || k == "Fe(OH)3")
}

pub(super) fn has_carbonate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "CO3-2" | "HCO3-" | "CO2(aq)"
        )
    }) > 1e-9
}

pub(super) fn has_salt(vessel: &Vessel) -> bool {
    moles(vessel, "NaCl") > 1e-4
}

pub(super) fn has_sugar(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "sucrose" | "glucose" | "fructose" | "table_sugar")
    }) > 1e-6
}

pub(super) fn has_citrate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k.contains("Citrate") || k == "citric_acid" || k == "C6H5O7-3"
    }) > 1e-9
}

pub(super) fn has_acid_ink(vessel: &Vessel) -> bool {
    // A volatile vinegar/acetic-acid mark applied to paper is retained as a
    // substrate spot even after the bulk aqueous acetic acid co-evaporates
    // during drying: the dry mark is what chars when the sheet is warmed.
    let paper_acid_mark = vessel.paper_state.spots.iter().any(|spot| {
        if spot.role != "acid" {
            return false;
        }
        let r = spot.reagent.to_lowercase();
        r.contains("vinegar") || r.contains("acetic") || r.contains("ch3cooh")
    });
    paper_acid_mark
        || any_moles(vessel, |k| {
            matches!(k, "CH3COOH" | "acetic_acid" | "HCH3COO" | "CH3COO-")
        }) > 1e-9
}

pub(super) fn has_organic_ink(vessel: &Vessel) -> bool {
    has_acid_ink(vessel)
        || any_moles(vessel, |k| {
            matches!(
                k,
                "citric_acid" | "malic_acid" | "lactic_acid" | "glucose" | "fructose" | "sucrose"
            )
        }) > 1e-6
}

pub(super) fn has_blue_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0 == "Prussian_blue" || p.species.0.contains("Prussian_blue"))
    })
}

pub(super) fn has_brown_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && p.species.0.contains("Cu2Fe(CN)6")
    })
}

/// The largest coloured solid, wet enough to print off on the other half of a
/// folded sheet: its colour word and name. Metals do not print.
pub(super) fn wet_stain(vessel: &Vessel) -> Option<(&'static str, &'static str)> {
    let wet = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);
    if !wet {
        return None;
    }
    vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES)
        .filter(|p| !crate::displacement::is_elemental_metal(&p.species.0))
        .filter_map(|p| {
            let data = crate::species::lookup(&p.species)?;
            let word = crate::appearance::colour_word(data.colour.as_ref()?, true);
            (word != "white").then_some((p.moles.0, word, data.name))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, word, name)| (word, name))
}

pub(super) fn has_char(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.species.0 == "C" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    })
}

pub(super) fn has_dye(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "betanin" | "curcumin" | "indigo_carmine" | "anthocyanin" | "black_ink"
        )
    }) > 1e-9
}

pub(super) fn heated(vessel: &Vessel) -> bool {
    vessel.paper_state.heated || vessel.temperature.0 > 340.0
}

pub(super) fn has_dry_acidic_residue(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && matches!(
                p.species.0.as_str(),
                "citric_acid"
                    | "CH3COOH"
                    | "acetic_acid"
                    | "HCH3COO"
                    | "malic_acid"
                    | "lactic_acid"
                    | "tartaric_acid"
                    | "oxalic_acid"
                    | "ascorbic_acid"
                    | "H2SO4"
                    | "NaHSO4"
                    | "HCl"
            )
    })
}

pub(super) fn has_dry_alkaline_residue(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && matches!(
                p.species.0.as_str(),
                "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "NaOH" | "KOH"
            )
    })
}

pub(super) fn has_oxidised_pigment(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k.ends_with("_ox") || k.contains("oxidised") || k.contains("oxidized")
    }) > 1e-9
}

pub(super) fn has_copper_sulfate(vessel: &Vessel) -> bool {
    let solid = vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0 == "CuSO4" || p.species.0.starts_with("CuSO4"))
    });
    let dissolved = has_dissolved_copper(vessel)
        && any_moles(vessel, |k| {
            k.starts_with("SO4") || k.starts_with("HSO4") || k == "sulfate ion" || k.contains("SO4")
        }) > 1e-9;
    solid || dissolved
}

pub(super) fn has_permanent_marker(vessel: &Vessel) -> bool {
    crate::material::vessel_has_permanent_marker(vessel)
}

pub(super) fn visible_dyes(vessel: &Vessel) -> Vec<&'static str> {
    let mut found = Vec::new();
    for key in [
        "indigo_carmine",
        "betanin",
        "anthocyanin",
        "litmus",
        "curcumin",
    ] {
        if any_moles(vessel, |k| k == key) > 1e-9 {
            found.push(key);
        }
    }
    found
}

pub(super) fn dye_label(key: &str) -> (&'static str, &'static str) {
    match key {
        "indigo_carmine" => ("indigo carmine", "blue"),
        "betanin" => ("betanin", "red"),
        "anthocyanin" => ("anthocyanin", "violet"),
        "litmus" => ("litmus", "blue"),
        "curcumin" => ("curcumin", "yellow"),
        _ => ("dye", "coloured"),
    }
}

pub(super) fn water_rf(key: &str) -> Option<f64> {
    let plate = crate::instrument::PaperPlate::school();
    crate::instrument::curated_partition_k(key).map(|(k, _)| plate.rf(k))
}

pub(super) fn mobile_phase_rf(key: &str, phase: crate::instrument::MobilePhase) -> Option<f64> {
    phase.rf_for_curated_dye(key)
}

pub(super) fn bands_phrase(dyes: &[&str], phase: crate::instrument::MobilePhase) -> String {
    dyes.iter()
        .filter_map(|key| {
            let (name, colour) = dye_label(key);
            let rf = mobile_phase_rf(key, phase)?;
            Some(if rf <= 1e-6 {
                format!("{name} ({colour}) stays at the starting line (Rf 0.00)")
            } else {
                format!(
                    "{name} ({colour}) at Rf {rf:.2} (about {:.0} mm up)",
                    rf * crate::instrument::PaperPlate::school().front_mm
                )
            })
        })
        .collect::<Vec<_>>()
        .join(", ")
}
