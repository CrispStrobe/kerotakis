//! Bounded paper-substrate observations for classroom spot tests, strips,
//! capillary wicks, radial flow, ink charring and paper-towel cells.
//!
//! These are geometry/observation models, not a pore-scale transport solver:
//! the chemistry stays in the ordinary vessel inventory (and in the aqueous
//! solver), while this module turns recognised combinations on a declared
//! paper device into what a learner sees on the paper. A paper device is a
//! new vessel kind (`new paper_sheet`, `new filter_paper_strip`, ...).
//!
//! T7 adds bounded substrate state: local drop sites, dry-strip no-change
//! readouts, dried invisible copper-sulfate writing, and paper dye tracks
//! read from the same curated partition model the column uses. All dye Rf
//! shifts for a water-ethanol mobile phase and the permanent-marker origin
//! rule are declared editorial teaching relations (no measured Rf or
//! solvent-system calibration is claimed).

use serde::{Deserialize, Serialize};

use crate::ops::Operator;
use crate::phrase::Phrase;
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
    /// Bounded role used by the observation rules: `acid`, `alkaline`,
    /// `oxidant`, `copper`, `developer`, `ammonia`, `ink`, `indicator` or
    /// `solution`.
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

fn is_false(value: &bool) -> bool {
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

fn spot_role(reagent: &str, ph: Option<f64>) -> &'static str {
    let lower = reagent.to_lowercase();
    if lower.contains("vinegar")
        || lower.contains("acetic")
        || lower.contains("citric")
        || lower.contains("malic")
        || lower.contains("lactic")
        || lower.contains("tartaric")
        || lower.contains("acid")
    {
        "acid"
    } else if lower.contains("na2co3")
        || lower.contains("carbonate")
        || lower.contains("baking")
        || lower.contains("ammonia")
        || lower.contains("nh3")
        || lower.contains("naoh")
        || lower.contains("hydroxide")
    {
        "alkaline"
    } else if lower.contains("naocl")
        || lower.contains("hypochlor")
        || lower.contains("bleach")
        || lower.contains("clo")
        || lower.contains("peroxide")
        || lower.contains("h2o2")
        || lower.contains("chlorine")
    {
        "oxidant"
    } else if lower.contains("cuso4")
        || lower.contains("copper sulfate")
        || lower.contains("copper")
    {
        "copper"
    } else if lower.contains("fe(cn)6")
        || lower.contains("ferrocyan")
        || lower.contains("ferricyan")
        || lower.contains("hexacyanoferr")
    {
        "developer"
    } else if lower.contains("ink") || lower.contains("marker") || lower.contains("felt-tip") {
        "ink"
    } else if matches!(
        lower.as_str(),
        "litmus" | "anthocyanin" | "betanin" | "curcumin" | "indigo_carmine"
    ) || lower.contains("litmus")
        || lower.contains("anthocyanin")
    {
        "indicator"
    } else if let Some(ph) = ph {
        if ph <= 5.0 {
            "acid"
        } else if ph >= 8.5 {
            "alkaline"
        } else {
            "solution"
        }
    } else {
        "solution"
    }
}

pub(crate) fn dye_key(key: &str) -> bool {
    matches!(
        key,
        "indigo_carmine" | "betanin" | "anthocyanin" | "litmus" | "curcumin"
    )
}

fn recipe_dyes(recipe_id: &str, recipe_version: u32) -> Vec<String> {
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

fn record_spot(
    vessel: &mut Vessel,
    reagent: &str,
    recipe_id: Option<(&str, u32)>,
    species_key: Option<&str>,
    poured_ph: Option<f64>,
) {
    // A poured liquid has its own pH; a dose has the one it gives the paper.
    let role = spot_role(reagent, poured_ph.or_else(|| solved_ph(vessel)));
    let mut dyes = Vec::new();
    if role == "ink" {
        if let Some((id, version)) = recipe_id {
            dyes = recipe_dyes(id, version);
        }
    } else if role == "indicator" {
        if let Some(key) = species_key.filter(|key| dye_key(key)) {
            dyes.push((*key).to_string());
        } else {
            for component in [
                "anthocyanin",
                "litmus",
                "betanin",
                "curcumin",
                "indigo_carmine",
            ] {
                if reagent.eq_ignore_ascii_case(component) {
                    dyes.push(component.to_string());
                }
            }
        }
    }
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

fn solved_ph(vessel: &Vessel) -> Option<f64> {
    vessel
        .solution
        .as_ref()
        .map(|solution| solution.ph)
        .filter(|ph| ph.is_finite())
}

fn source_has(vessel: Option<&Vessel>, predicate: impl Fn(&str) -> bool) -> bool {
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
    let before_of = |id: VesselId| {
        before
            .iter()
            .find(|(candidate, _)| *candidate == id)
            .map(|(_, vessel)| vessel)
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
                    record_spot(v, &key, None, Some(&key), None);
                }
            }
        }
        Operator::AddSolution { vessel, solute, .. } => {
            if let Some(v) = vessels.iter_mut().find(|v| v.id == *vessel) {
                if is_paper(v) && !matches!(solute.0.as_str(), "water" | "H2O") {
                    let key = solute.0.clone();
                    record_spot(v, &key, None, Some(&key), None);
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
                        record_spot(v, &label, Some((recipe_id, *recipe_version)), None, None);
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
                    record_spot(v, source_label, None, None, source.and_then(solved_ph));
                }
            }
        }
        _ => {}
    }
}

fn moles(vessel: &Vessel, key: &str) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == key)
        .map(|p| p.moles.0)
        .sum()
}

fn any_moles(vessel: &Vessel, predicate: impl Fn(&str) -> bool) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| predicate(&p.species.0))
        .map(|p| p.moles.0)
        .sum()
}

fn has_liquid(vessel: &Vessel) -> bool {
    vessel.liquid_volume().0 > 1e-9
}

fn has_ammonia(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| matches!(k, "NH3" | "NH4+" | "ammonia_solution")) > 1e-9
}

fn has_ferro(vessel: &Vessel) -> bool {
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

fn has_ferri(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "K3Fe(CN)6" | "Fe(CN)6-3" | "Na3Fe(CN)6")
    }) > 1e-9
}

fn has_iron(vessel: &Vessel) -> bool {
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

fn has_dissolved_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k != "Cu" && (k.starts_with("Cu+") || k.starts_with("Cu(") || k.starts_with("CuSO4"))
    }) > 1e-9
}

fn has_copper(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k == "Cu"
            || k.starts_with("Cu+")
            || k.starts_with("Cu(")
            || k.starts_with("CuSO4")
            || k == "Cu(OH)2"
            || k == "CuO"
    }) > 1e-9
}

fn is_iron_metal_key(k: &str) -> bool {
    k == "Fe"
}

fn is_dissolved_iron_key(k: &str) -> bool {
    !k.contains("Fe(CN)6")
        && (k.starts_with("Fe+")
            || k.starts_with("Fe(")
            || k.contains("FeSO4")
            || k.contains("NH4Fe")
            || k.starts_with("FeOH")
            || k == "Fe(OH)3")
}

fn has_carbonate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "CO3-2" | "HCO3-" | "CO2(aq)"
        )
    }) > 1e-9
}

fn has_salt(vessel: &Vessel) -> bool {
    moles(vessel, "NaCl") > 1e-4
}

fn has_sugar(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(k, "sucrose" | "glucose" | "fructose" | "table_sugar")
    }) > 1e-6
}

fn has_citrate(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k.contains("Citrate") || k == "citric_acid" || k == "C6H5O7-3"
    }) > 1e-9
}

fn has_acid_ink(vessel: &Vessel) -> bool {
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

fn has_organic_ink(vessel: &Vessel) -> bool {
    has_acid_ink(vessel)
        || any_moles(vessel, |k| {
            matches!(
                k,
                "citric_acid" | "malic_acid" | "lactic_acid" | "glucose" | "fructose" | "sucrose"
            )
        }) > 1e-6
}

fn has_blue_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && (p.species.0 == "Prussian_blue" || p.species.0.contains("Prussian_blue"))
    })
}

fn has_brown_solid(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && p.species.0.contains("Cu2Fe(CN)6")
    })
}

/// The largest coloured solid, wet enough to print off on the other half of a
/// folded sheet: its colour word and name. Metals do not print.
fn wet_stain(vessel: &Vessel) -> Option<(&'static str, &'static str)> {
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

fn has_char(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.species.0 == "C" && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
    })
}

fn has_dye(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        matches!(
            k,
            "betanin" | "curcumin" | "indigo_carmine" | "anthocyanin" | "black_ink"
        )
    }) > 1e-9
}

fn heated(vessel: &Vessel) -> bool {
    vessel.paper_state.heated || vessel.temperature.0 > 340.0
}

fn has_dry_acidic_residue(vessel: &Vessel) -> bool {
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

fn has_dry_alkaline_residue(vessel: &Vessel) -> bool {
    vessel.contents.iter().any(|p| {
        p.phase == Phase::Solid
            && p.moles.0 > crate::OBSERVABLE_MOLES
            && matches!(
                p.species.0.as_str(),
                "Na2CO3" | "K2CO3" | "NaHCO3" | "KHCO3" | "NaOH" | "KOH"
            )
    })
}

fn has_oxidised_pigment(vessel: &Vessel) -> bool {
    any_moles(vessel, |k| {
        k.ends_with("_ox") || k.contains("oxidised") || k.contains("oxidized")
    }) > 1e-9
}

fn has_copper_sulfate(vessel: &Vessel) -> bool {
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

fn has_permanent_marker(vessel: &Vessel) -> bool {
    crate::material::vessel_has_permanent_marker(vessel)
}

fn visible_dyes(vessel: &Vessel) -> Vec<&'static str> {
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

fn dye_label(key: &str) -> (&'static str, &'static str) {
    match key {
        "indigo_carmine" => ("indigo carmine", "blue"),
        "betanin" => ("betanin", "red"),
        "anthocyanin" => ("anthocyanin", "violet"),
        "litmus" => ("litmus", "blue"),
        "curcumin" => ("curcumin", "yellow"),
        _ => ("dye", "coloured"),
    }
}

fn water_rf(key: &str) -> Option<f64> {
    let plate = crate::instrument::PaperPlate::school();
    crate::instrument::curated_partition_k(key).map(|(k, _)| plate.rf(k))
}

fn mobile_phase_rf(key: &str, phase: crate::instrument::MobilePhase) -> Option<f64> {
    phase.rf_for_curated_dye(key)
}

fn bands_phrase(dyes: &[&str], phase: crate::instrument::MobilePhase) -> String {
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

pub fn clauses(vessel: &Vessel) -> Vec<Phrase> {
    if !is_paper(vessel) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let liquid = has_liquid(vessel);
    let blue = has_blue_solid(vessel);
    let brown = has_brown_solid(vessel);
    let iron = has_iron(vessel);
    let copper = has_copper(vessel);
    let dissolved_copper = has_dissolved_copper(vessel);
    let ferro = has_ferro(vessel) || has_ferri(vessel);
    let carbonate = has_carbonate(vessel);
    let salt = has_salt(vessel);
    let sugar = has_sugar(vessel);
    let dye = has_dye(vessel);
    // The mark is scorched into the sheet and outlasts the loose char, which
    // may burn off while the paper is still hot.
    let char = has_char(vessel) || vessel.thermal_state.dry_residue_charred;
    let label = vessel.label.as_str();
    let litmus_dye = moles(vessel, "litmus") > 1e-9;
    let anthocyanin_dye =
        moles(vessel, "anthocyanin") + moles(vessel, crate::anthocyanin_sulfite::ADDUCT) > 1e-9;
    let paper_ph = solved_ph(vessel);
    if label != "paper_towel" {
        if litmus_dye {
            if let Some(ph) = paper_ph {
                if ph <= 5.0 {
                    out.push(Phrase::bare(
                        "look.litmus-paper-red",
                        "the moist blue litmus paper turns red in the acidic solution",
                    ));
                } else if ph >= 7.5 {
                    out.push(Phrase::bare(
                        "look.litmus-paper-blue",
                        "the moist red litmus paper turns blue in the alkaline solution",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.litmus-paper-neutral",
                        "the moist litmus paper stays purple-blue in the neutral solution",
                    ));
                }
            } else if !liquid {
                if has_dry_acidic_residue(vessel) {
                    out.push(Phrase::bare(
                        "look.litmus-paper-dry-acid",
                        "the dry litmus-paper strip remains unchanged without heating or charring: no red coloration appears while the paper and the acidic solid are dry, and water is needed to moisten the paper and dissolve the acid",
                    ));
                } else if has_dry_alkaline_residue(vessel) {
                    out.push(Phrase::bare(
                        "look.litmus-paper-dry-alkali",
                        "the dry litmus-paper strip remains unchanged without heating or charring: no blue coloration appears while the paper and the alkaline solid are dry, and water is needed to moisten the paper and dissolve the base",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.litmus-paper-dry",
                        "the dried litmus-impregnated test paper is ready for dipping or moistening",
                    ));
                }
            }
        }
        if anthocyanin_dye {
            if let Some(ph) = paper_ph {
                let (key, text) = if crate::anthocyanin_sulfite::bleached_fraction(vessel) > 0.9 {
                    (
                        "look.anthocyanin-paper-bleached",
                        "the anthocyanin-impregnated paper is bleached: hydrogen sulfite holds the dye in a colourless form, which strong acid sets free again",
                    )
                } else if ph < 3.0 {
                    (
                        "look.anthocyanin-paper-red",
                        "the anthocyanin-impregnated paper turns red in the acidic solution",
                    )
                } else if ph < 4.0 {
                    (
                        "look.anthocyanin-paper-red-violet",
                        "the anthocyanin-impregnated paper turns red-violet in the acidic solution",
                    )
                } else if ph < 6.5 {
                    (
                        "look.anthocyanin-paper-pale-violet",
                        "the anthocyanin-impregnated paper loses its green and shows a pale violet shimmer typical of a weak acid",
                    )
                } else if ph < 7.5 {
                    (
                        "look.anthocyanin-paper-purple",
                        "the anthocyanin-impregnated paper turns purple near neutral pH",
                    )
                } else if ph < 9.5 {
                    (
                        "look.anthocyanin-paper-blue-green",
                        "the anthocyanin-impregnated paper turns blue-green in the alkaline solution",
                    )
                } else {
                    (
                        "look.anthocyanin-paper-yellow-green",
                        "the anthocyanin-impregnated paper turns yellow-green in the strongly alkaline solution",
                    )
                };
                out.push(Phrase::bare(key, text));
            } else if !liquid {
                if has_dry_acidic_residue(vessel) {
                    out.push(Phrase::bare(
                        "look.anthocyanin-paper-dry-acid",
                        "the dry anthocyanin-impregnated test paper remains unchanged without heating or charring: no red or violet coloration appears while the paper and the acidic solid are dry, and water is needed to moisten the paper and dissolve the acid",
                    ));
                } else if has_dry_alkaline_residue(vessel) {
                    out.push(Phrase::bare(
                        "look.anthocyanin-paper-dry-alkali",
                        "the dry anthocyanin-impregnated test paper remains unchanged without heating or charring: no blue or green coloration appears while the paper and the alkaline solid are dry, and water is needed to moisten the paper and dissolve the base",
                    ));
                } else {
                    out.push(Phrase::bare(
                        "look.anthocyanin-paper-dry",
                        "the dried anthocyanin-impregnated test paper is ready for dipping or moistening",
                    ));
                }
            }
        }
    }

    // Paper soaked in any other indicator shows the word its table row has.
    if let Some(ph) = paper_ph {
        for indicator in crate::indicator::INDICATORS {
            if indicator.key == "litmus" || moles(vessel, indicator.key) <= 1e-9 {
                continue;
            }
            let (Some(colour), Some(data)) = (
                indicator.form_word(ph),
                crate::species::lookup_key(indicator.key),
            ) else {
                continue;
            };
            out.push(Phrase::new(
                "look.indicator-paper",
                "the damp paper is {colour} with {name}",
                vec![
                    (
                        "colour".to_string(),
                        crate::phrase::Slot::term("appearance", colour),
                    ),
                    (
                        "name".to_string(),
                        crate::phrase::Slot::term("species", data.name),
                    ),
                ],
            ));
        }
    }

    // Faded/bleached indicator paper: the pigment is destroyed, so local
    // acidic and alkaline drops on separate parts of the paper stay colourless.
    if has_oxidised_pigment(vessel) && label != "paper_towel" {
        let spots = &vessel.paper_state.spots;
        let acid_spot = spots.iter().any(|spot| spot.role == "acid");
        let alkaline_spot = spots.iter().any(|spot| spot.role == "alkaline");
        if acid_spot && alkaline_spot && spots.len() >= 2 {
            out.push(Phrase::bare(
                "look.paper-faded-not-recoloured",
                "adding acidic or alkaline drops to the faded test paper produces neither a red nor a blue nor a green colour because the indicator pigments have been destroyed",
            ));
            out.push(Phrase::bare(
                "look.paper-faded-spots",
                "the drops are applied to different parts of the faded test paper, leaving separate colourless spots",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-faded-pigment",
                "the faded test paper stays colourless where the indicator pigment has been destroyed",
            ));
        }
    }

    if label == "paper_towel" {
        let ferrous_hydroxide = vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "Fe(OH)2" && p.moles.0 > crate::OBSERVABLE_MOLES);
        let ferric_hydroxide = vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "Fe(OH)3" && p.moles.0 > crate::OBSERVABLE_MOLES);
        if ferric_hydroxide {
            out.push(Phrase::bare(
                "look.paper-cell-ferric-brown",
                "the damp paper towel spot turns brown with iron(III) hydroxide",
            ));
        } else if ferrous_hydroxide {
            out.push(Phrase::bare(
                "look.paper-cell-ferrous-green",
                "the damp paper towel turns greenish where iron(II) hydroxide forms at the iron contact",
            ));
        }
        let paper_copper_contact = crate::electrochem::paper_zone_has(
            vessel,
            crate::electrochem::ZoneTerminal::Anode,
            crate::electrochem::ZoneFeature::CopperDissolved,
        );
        let copper_ammonia = has_ammonia(vessel) && (dissolved_copper || paper_copper_contact);
        if copper_ammonia {
            out.push(Phrase::bare(
                "look.paper-cell-copper-ammine-blue",
                "the greenish copper spot on the damp paper towel turns bright blue as the copper-ammonia compound forms around the contact, weak at first and then increasingly distinct",
            ));
        } else if (dissolved_copper || paper_copper_contact) && ferro {
            out.push(Phrase::bare(
                "look.paper-cell-copper-imprint",
                "a greenish imprint of dissolved copper appears under the copper contact and turns brownish-red where hexacyanoferrate solution reaches it",
            ));
        } else if (dissolved_copper || paper_copper_contact) && liquid {
            out.push(Phrase::bare(
                "look.paper-cell-copper",
                "a greenish copper imprint develops on the damp paper towel around the positive contact",
            ));
        }
        if crate::electrochem::paper_zone_has(
            vessel,
            crate::electrochem::ZoneTerminal::Anode,
            crate::electrochem::ZoneFeature::IodineBrown,
        ) {
            out.push(Phrase::bare(
                "look.paper-cell-iodine-imprint",
                "pressing the positive carbon electrode on the damp paper leaves a blackish-brown iodine impression in the paper, elemental iodine rather than charcoal",
            ));
        }
        if blue && !dissolved_copper && ferro {
            out.push(Phrase::bare(
                "look.paper-cell-iron-imprint",
                "the iron dissolved at the positive pole gives a blue hexacyanoferrate colour on the paper towel",
            ));
        } else if iron && !dissolved_copper && liquid {
            out.push(Phrase::bare(
                "look.paper-cell-iron",
                "a pale imprint develops on the damp paper towel around the iron positive pole",
            ));
        }
        let litmus = moles(vessel, "litmus") > 1e-9;
        let alkaline = vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.ph >= 8.5);
        let positive_bleached = crate::electrochem::paper_zone_has(
            vessel,
            crate::electrochem::ZoneTerminal::Anode,
            crate::electrochem::ZoneFeature::BleachedLitmus,
        );
        let negative_alkali = crate::electrochem::paper_zone_has(
            vessel,
            crate::electrochem::ZoneTerminal::Cathode,
            crate::electrochem::ZoneFeature::Hydroxide,
        );
        let litmus_started_red = crate::electrochem::paper_litmus_started_red(vessel);
        if litmus && positive_bleached {
            if alkaline {
                out.push(Phrase::bare(
                    "look.paper-cell-litmus-pale-blue-sides",
                    "the bleached contact point remains pale while blue colour appears to the left and right of the faded spot",
                ));
            } else {
                out.push(Phrase::bare(
                    "look.paper-cell-litmus-bleached-red-sides",
                    "the damp litmus is bleached pale at the positive carbon contact, while the paper to either side turns red in places where the acid reaches it",
                ));
            }
        } else if litmus && negative_alkali && litmus_started_red == Some(true) {
            out.push(Phrase::bare(
                "look.paper-cell-litmus-negative-spot",
                "a blue spot forms at the negative terminal where the wire contacts the damp salt-soaked red litmus paper",
            ));
        } else if litmus && alkaline {
            out.push(Phrase::bare(
                "look.paper-cell-litmus-alkaline-drop",
                "the damp litmus paper turns blue where the alkaline solution reaches it",
            ));
        } else if litmus && negative_alkali && cupric_or_iron_present(dissolved_copper, iron) {
            out.push(Phrase::bare(
                "look.paper-cell-litmus-red",
                "the litmus stays red away from the negative pole",
            ));
        }
        return out;
    }

    match label {
        "folded_paper" => {
            let copper_ammonia = has_ammonia(vessel) && (copper || dissolved_copper);
            if copper_ammonia {
                out.push(Phrase::bare(
                    "look.paper-folded-copper-ammonia",
                    "a few dark spots of copper lie on the damp folded paper and gradually turn blue with the ammonia solution as the copper-ammonia compound forms, weak at first and then increasingly distinct",
                ));
            } else if iron && ferro {
                out.push(Phrase::bare(
                    "look.paper-folded-mirror",
                    "opening the pressed folded sheet shows a mirror-inverted Berlin blue copy of the drawing",
                ));
            } else if let Some((colour, name)) = wet_stain(vessel) {
                out.push(Phrase::new(
                    "look.paper-folded-copy",
                    "opening the pressed folded sheet shows a mirror-inverted {colour} copy of the {name} stain",
                    vec![
                        (
                            "colour".to_string(),
                            crate::phrase::Slot::term("appearance", colour),
                        ),
                        (
                            "name".to_string(),
                            crate::phrase::Slot::term("species", name),
                        ),
                    ],
                ));
            } else if copper {
                out.push(Phrase::bare(
                    "look.paper-folded-copper-spots",
                    "a few dark spots of copper from the wiped foil lie on the folded filter paper",
                ));
            } else if liquid {
                out.push(Phrase::bare(
                    "look.paper-folded-damp",
                    "the folded sheet is damp where the two solutions met across the fold",
                ));
            }
        }
        "perforated_paper" => {
            if dye && liquid {
                out.push(Phrase::bare(
                    "look.paper-holes-radial",
                    "the cut diamond holes alter the pattern of the dye as water spreads radially across the paper",
                ));
            } else if liquid {
                out.push(Phrase::bare(
                    "look.paper-holes-spread",
                    "water spreads radially through the perforated paper, following the cut pattern",
                ));
            }
        }
        "filter_paper" => {
            if liquid && !dye && !iron && !copper && !carbonate {
                out.push(Phrase::bare(
                    "look.filter-paper-fast",
                    "water runs quickly through the filter paper",
                ));
            }
        }
        "paper_sheet" => {
            if liquid && !dye && !iron && !copper && !carbonate && !sugar {
                out.push(Phrase::bare(
                    "look.writing-paper-holds",
                    "the writing paper holds the water back and only softens where it is wet",
                ));
            }
        }
        "filter_paper_strip" | "writing_paper_strip" => {
            if label == "writing_paper_strip" && liquid && !dye {
                out.push(Phrase::bare(
                    "look.writing-strip-softens",
                    "the writing-paper strip only softens where it is dipped into the water and holds the water back",
                ));
            }
            if label == "filter_paper_strip" && liquid && !dye && !iron && !copper {
                out.push(Phrase::bare(
                    "look.filter-strip-climbs",
                    "water climbs the filter-paper strip and wets it well above the dipped part",
                ));
            }
            if iron && copper && ferro {
                out.push(Phrase::bare(
                    "look.paper-strip-separated-spots",
                    "the copper salt climbs farther than the iron salt on the filter-paper strip; pressing hexacyanoferrate paper reveals separate reddish copper and dark iron spots",
                ));
            } else if iron && copper && !ferro {
                out.push(Phrase::bare(
                    "look.paper-strip-climb-order",
                    "the copper salt climbs farther than the iron salt on the filter-paper strip",
                ));
            }
        }
        _ => {}
    }

    // Spot-test and ink observations shared by sheets and strips.
    if carbonate && iron && ferro && (blue || salt) {
        if salt {
            out.push(Phrase::bare(
                "look.paper-jagged-ring",
                "a deep-blue jagged ring forms away from the centre while carbonate prevents the blue from forming in the centre",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-carbonate-clears",
                "the blue writing disappears when dabbed with sodium carbonate solution",
            ));
        }
    } else if iron && copper && ferro {
        out.push(Phrase::bare(
            "look.paper-mixed-stain",
            "the mixture gives a dark stain on the paper with a brownish edge after a short delay",
        ));
    } else if blue {
        if iron || copper || ferro {
            out.push(Phrase::bare(
                "look.paper-berlin-blue-spot",
                "a deep Berlin blue spot forms where the drops meet on the paper",
            ));
        }
    } else if brown {
        out.push(Phrase::bare(
            "look.paper-copper-brown-spot",
            "a reddish-brown copper hexacyanoferrate spot appears on the paper",
        ));
    } else if copper && ferro {
        out.push(Phrase::bare(
            "look.paper-copper-brown-test",
            "the copper salt gives a reddish-brown spot on the hexacyanoferrate test paper",
        ));
    }

    if iron && ferro && carbonate && !blue && !has_citrate(vessel) && !salt {
        out.push(Phrase::bare(
            "look.paper-carbonate-removes-blue",
            "the blue writing disappears when dabbed with sodium carbonate solution",
        ));
    }
    // Carbonate + citrate after Berlin blue: carbonate removes the blue and
    // citric acid does not restore it.
    if iron && ferro && carbonate && has_citrate(vessel) && !blue {
        out.push(Phrase::bare(
            "look.paper-blue-not-restored",
            "the blue writing disappears when dabbed with sodium carbonate and the citric acid leaves only a pale yellow spot, not a restored blue message",
        ));
    }

    // Copper sulfate writing on paper: pale blue hidden ink while wet,
    // invisible once dry, and a clear deep blue copper-ammonia message when
    // developed. Only the writing-capable paper devices are addressed here.
    let writable_paper =
        paper_sheet_like(label) || matches!(label, "writing_paper_strip" | "filter_paper_strip");
    if writable_paper && has_copper_sulfate(vessel) && !ferro {
        if has_ammonia(vessel) && (dissolved_copper || copper) {
            out.push(Phrase::bare(
                "look.paper-copper-ammonia-writing",
                "the ammonia-soaked paper develops the hidden copper sulfate writing into a clear deep blue copper-ammonia colour",
            ));
        } else if !liquid {
            out.push(Phrase::bare(
                "look.paper-invisible-copper-ink",
                "the dried copper sulfate writing is invisible on the paper and can be developed later with hexacyanoferrate(II) solution",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-copper-sulfate-writing",
                "the pale blue copper sulfate solution writes a faint hidden message on the light paper that is not obvious until developed with ammonia",
            ));
        }
    }

    // Invisible iron-salt ink on paper.
    if paper_sheet_like(label)
        && iron
        && !ferro
        && !blue
        && !copper
        && !liquid
        && !has_organic_ink(vessel)
    {
        out.push(Phrase::bare(
            "look.paper-invisible-iron-ink",
            "the dried iron-salt writing is invisible on paper and can be developed later with hexacyanoferrate solution",
        ));
    }

    // Test strips soaked in ferrocyanide and dried.
    if matches!(label, "filter_paper_strip" | "paper_sheet")
        && ferro
        && !iron
        && !copper
        && !liquid
        && !dye
    {
        out.push(Phrase::bare(
            "look.paper-test-strips-ready",
            "dried hexacyanoferrate-impregnated test strips are ready for later spot tests",
        ));
    }

    // Organic ink charring by heat: only after heat has actually been
    // applied (or the paper is hot), never from dryness alone.
    if has_organic_ink(vessel) && heated(vessel) && !liquid {
        if has_acid_ink(vessel) {
            out.push(Phrase::bare(
                "look.paper-vinegar-char",
                "heating makes the dried vinegar writing appear slowly as a brown char",
            ));
        } else if sugar {
            out.push(Phrase::bare(
                "look.paper-onion-char",
                "heating the dried onion-juice writing turns it brown/black and visible",
            ));
        } else {
            out.push(Phrase::bare(
                "look.paper-organic-char",
                "heating makes the dried organic writing appear as a brown char",
            ));
        }
    }
    if char && paper_sheet_like(label) {
        out.push(Phrase::bare(
            "look.paper-char",
            "the writing appears as a brown-black char on the paper",
        ));
    }

    // Filter-paper dye tracks, bands and solvent front. The visible bands
    // read the same curated partition coefficients the column reports.
    if label == "filter_paper_strip" && liquid {
        let phase = mobile_phase(vessel);
        let ink_spots: Vec<&PaperSpot> = vessel
            .paper_state
            .spots
            .iter()
            .filter(|spot| spot.role == "ink" && !spot.dyes.is_empty())
            .collect();
        let permanent = has_permanent_marker(vessel);
        if permanent && phase.is_water() {
            out.push(Phrase::bare(
                "look.paper-permanent-marker-origin",
                "with water alone the permanent marker spot stays at the starting line on the filter-paper strip and hardly moves because its water-insoluble dyes are held in the marker resin",
            ));
        } else if permanent {
            let dyes: Vec<&str> = visible_dyes(vessel);
            let bands = bands_phrase(&dyes, phase);
            out.push(Phrase::new(
                "look.paper-permanent-marker-alcohol-zones",
                "the water-alcohol mobile phase carries the permanent marker colour up the filter-paper strip and separates its dyes into visible colour zones: {bands}; water alone left the spot at the starting line, so the alcohol gives a different separation",
                vec![("bands".to_string(), crate::phrase::Slot::text(bands))],
            ));
        } else if !ink_spots.is_empty() {
            let dyes: Vec<&str> = visible_dyes(vessel);
            let bands = bands_phrase(&dyes, phase);
            if phase.is_water() {
                if ink_spots.len() >= 2 {
                    let tracks = ink_spots
                        .iter()
                        .map(|spot| {
                            let spot_dyes: Vec<&str> = spot
                                .dyes
                                .iter()
                                .filter(|key| dyes.contains(&key.as_str()))
                                .map(String::as_str)
                                .collect();
                            if spot_dyes.is_empty() {
                                spot.reagent.clone()
                            } else {
                                let list = spot_dyes
                                    .iter()
                                    .filter_map(|key| {
                                        mobile_phase_rf(key, phase).map(|rf| {
                                            let (name, colour) = dye_label(key);
                                            if rf <= 1e-6 {
                                                format!("{name} ({colour}) at the starting line")
                                            } else {
                                                format!("{name} ({colour}) at Rf {rf:.2}")
                                            }
                                        })
                                    })
                                    .collect::<Vec<_>>()
                                    .join(" and ");
                                format!("{} gives {}", spot.reagent, list)
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("; ");
                    out.push(Phrase::new(
                        "look.paper-strip-tracks",
                        "the different ink spots run in their own tracks up the filter-paper strip as separate visible coloured bands: {tracks}; the climbing solvent leaves coloured patches along the strip with the solvent front above them",
                        vec![("tracks".to_string(), crate::phrase::Slot::text(tracks))],
                    ));
                } else {
                    out.push(Phrase::new(
                        "look.paper-strip-bands",
                        "the climbing solvent pulls the ink up the filter-paper strip into visible coloured patches toward the solvent front: {bands}",
                        vec![("bands".to_string(), crate::phrase::Slot::text(bands))],
                    ));
                }
            } else {
                let faster: Vec<&str> = dyes
                    .iter()
                    .filter(|key| {
                        matches!((water_rf(key), mobile_phase_rf(key, phase)), (Some(w), Some(m)) if m > w + 0.02)
                    })
                    .map(|key| dye_label(key).0)
                    .collect();
                let slower: Vec<&str> = dyes
                    .iter()
                    .filter(|key| {
                        matches!((water_rf(key), mobile_phase_rf(key, phase)), (Some(w), Some(m)) if m < w - 0.02)
                    })
                    .map(|key| dye_label(key).0)
                    .collect();
                let spread = |f: &dyn Fn(&str) -> Option<f64>| {
                    let values: Vec<f64> = dyes.iter().filter_map(|key| f(key)).collect();
                    if values.is_empty() {
                        0.0
                    } else {
                        values.iter().copied().fold(f64::MIN, f64::max)
                            - values.iter().copied().fold(f64::MAX, f64::min)
                    }
                };
                let water_spread = spread(&|key| water_rf(key));
                let mixed_spread = spread(&|key| mobile_phase_rf(key, phase));
                let comparison = if mixed_spread > water_spread + 0.02 {
                    "the water-alcohol mixture separates the ink into a wider spread of coloured patches than water alone, separating it even better"
                } else {
                    "the water-alcohol mixture changes the spacing of the coloured patches compared with water alone"
                };
                let speed_words = match (slower.is_empty(), faster.is_empty()) {
                    (false, false) => format!(
                        "compared with water alone, {} move more slowly while {} move faster and which runners move faster changes",
                        slower.join(" and "),
                        faster.join(" and ")
                    ),
                    (false, true) => format!(
                        "compared with water alone, {} move more slowly along the water-alcohol track",
                        slower.join(" and ")
                    ),
                    (true, false) => format!(
                        "compared with water alone, {} move faster along the water-alcohol track",
                        faster.join(" and ")
                    ),
                    (true, true) => "the water-alcohol track runs the dyes at different speeds from water alone".to_string(),
                };
                if ink_spots.len() >= 2 {
                    out.push(Phrase::new(
                        "look.paper-strip-tracks-alcohol",
                        "the different ink spots run in their own tracks along the filter-paper strip in the water-alcohol mobile phase, giving visible coloured bands: {bands}; {speed}; {comparison}, with the solvent front above the bands",
                        vec![
                            ("bands".to_string(), crate::phrase::Slot::text(bands)),
                            ("speed".to_string(), crate::phrase::Slot::text(speed_words)),
                            ("comparison".to_string(), crate::phrase::Slot::text(comparison.to_string())),
                        ],
                    ));
                } else {
                    out.push(Phrase::new(
                        "look.paper-strip-bands-alcohol",
                        "the water-alcohol mobile phase pulls the ink up the filter-paper strip into visible coloured patches toward the solvent front: {bands}; {speed}; {comparison}",
                        vec![
                            ("bands".to_string(), crate::phrase::Slot::text(bands)),
                            ("speed".to_string(), crate::phrase::Slot::text(speed_words)),
                            ("comparison".to_string(), crate::phrase::Slot::text(comparison.to_string())),
                        ],
                    ));
                }
            }
        }
    }

    // Radial dye demonstrations.
    if paper_sheet_like(label) && dye && liquid {
        if salt {
            out.push(Phrase::bare(
                "look.paper-saline-holds-dye",
                "saline solution delays the red dye and leaves it behind the advancing front",
            ));
        } else if label == "paper_sheet" {
            out.push(Phrase::bare(
                "look.paper-radial-dye-rings",
                "water spreads radially from the centre of the paper and separates the mixed dye into rings",
            ));
        }
    }

    // Drops on solid heaps on white paper.
    if paper_sheet_like(label) && copper && !iron && !ferro {
        if salt {
            out.push(Phrase::bare(
                "look.paper-heap-salt-green",
                "copper sulfate solution turns green on the salt heap",
            ));
        } else if sugar {
            out.push(Phrase::bare(
                "look.paper-heap-sugar-blue",
                "copper sulfate solution stays light blue on the sugar heap",
            ));
        }
    }

    out
}

fn paper_sheet_like(label: &str) -> bool {
    matches!(
        label,
        "paper_sheet" | "folded_paper" | "perforated_paper" | "filter_paper"
    )
}

fn cupric_or_iron_present(copper: bool, iron: bool) -> bool {
    copper || iron
}
