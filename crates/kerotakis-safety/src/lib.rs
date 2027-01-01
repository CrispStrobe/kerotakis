//! # kerotakis-safety
//!
//! The L0 reactivity screen: runs before any chemistry, on the *prospective*
//! vessel state (PLAN.md, L0).
//!
//! This is a pedagogical tool, so known hazards produce a **strong warning
//! and then proceed** — being precise about what would happen is the lesson,
//! and the virtual lab is the one place it can be watched safely. The actual
//! outcome (chloramine gas, chlorine gas) is computed by the curated
//! reaction layer; this screen's job is to make sure the warning always
//! comes first. `Veto` is reserved for the product-safety boundary.
//!
//! The matrix is our own reimplementation of the reactive-group
//! compatibility methodology published by NOAA's Office of Response and
//! Restoration (see PLAN.md for sourcing and the legal position). Every
//! entry is our own encoding of published, non-copyrightable reactivity
//! facts.
//!
//! CAP-11: every registry species has an explicit reactive-group row
//! (totality enforced by CI); the incompatibility matrix covers
//! the groups those species populate.

use kerotakis_core::{SafetyScreen, SafetyVerdict, Severity, Vessel};
use serde::Serialize;

mod exposure;
mod groups;
pub use exposure::{assess_exposures, ExposureFinding};
use exposure::{
    holds_hydrogen_fluoride, same_final_finding, AMMONIUM_BASE, INCOMPATIBLE, WEAK_ACID_FLUORIDE,
};
pub use groups::COVERED_KEYS;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReactiveGroup {
    AcidStrong,
    BaseStrong,
    OxidizerStrong,
    OxidizerHypochlorite,
    ReducingAgent,
    ActiveMetal,
    FlammableLiquid,
    FlammableGas,
    WaterReactive,
    AmmoniaAmines,
    Carbonate,
    /// A sulfide that strong acid turns into hydrogen sulfide gas: sodium
    /// sulfide and the ion a solved vessel books it as (`HS-`). The group
    /// exists for one rule, `acid-sulfide-h2s`, the analogue of
    /// `acid-carbonate-co2`; the gas it is about is toxic and flammable
    /// (ILO/WHO ICSC 0165, hydrogen sulfide). Hydrogen sulfide itself is
    /// not a member: it is the product, not something acid releases a gas
    /// from.
    Sulfide,
    /// A fluoride that acid turns into hydrogen fluoride. Hydrofluoric acid
    /// is weak (pKa 3.2), so vinegar is enough: the group meets both acid
    /// groups. The product is toxic and corrosive (ILO/WHO ICSC 0283,
    /// hydrogen fluoride; ICSC 0951, sodium fluoride, for its reaction with
    /// acids).
    Fluoride,
    /// A salt whose solution is acidic by hydrolysis rather than by
    /// dissociation: iron(III) chloride reaches about pH 2 at 0.1 mol/L
    /// and etches metals, but it is not a strong acid and does not carry
    /// `AcidStrong`'s rules. The group states what the substance is; the
    /// mixture rules stay with the chemistry that is modelled.
    AcidicSalt,
    /// A vessel holding acid that is mostly UNDISSOCIATED — vinegar, citric
    /// acid, a soft drink. Never carried by a species key: it is a property
    /// of the beaker, computed from how much of its acidity is free.
    ///
    /// `AcidStrong` means "essentially all of it is dissociated", which is
    /// what makes its rules right; vinegar is about 6% dissociated and
    /// putting it in that group would attach a "strong acid" warning to
    /// every school experiment that uses it. But bleach does not care how
    /// strong the acid is. Household bleach and household vinegar is one of
    /// the commonest domestic poisonings there is, and this bench was silent
    /// on it, so the hypochlorite rule takes this group as well and nothing
    /// else does.
    AcidTitratable,
    /// A soluble salt whose *dissolved ion* is an acute systemic
    /// toxicant. NOAA's methodology screens mixtures, not intrinsic
    /// toxicity, so this row is the same kind of extension
    /// `AmmoniaAmines`'s "toxic" label already is: our own encoding of a
    /// published, non-copyrightable fact about the substance, carried so
    /// the shelf cannot show a soluble barium salt with no hazard on it.
    /// Membership follows solubility — barite is the counter-example, and
    /// deliberately not a member.
    ///
    /// EXP-39 widened it from *cation* to *ion*: soluble oxalate is an
    /// acute systemic toxicant by exactly the same argument as soluble
    /// barium — it is absorbed and it interferes with calcium — and which
    /// end of the salt carries the toxicity is not a distinction the
    /// shelf label should turn on. The solubility test is unchanged, and
    /// so is the barite counter-example.
    ToxicSoluble,
}

/// Intrinsic handling hazards that are not chemical incompatibility groups.
/// They affect storage, supervision and warnings without participating in the
/// NOAA-derived reactive-group matrix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HandlingHazard {
    Cryogen,
    Asphyxiant,
    /// Acutely toxic by inhalation (a gas or a fuming liquid).
    Toxic,
    /// Corrodes skin and eyes on contact without being a strong acid or
    /// base class.
    Corrosive,
    /// A recognised human carcinogen (IARC Group 1).
    Carcinogen,
}

pub fn handling_hazards(species_key: &str) -> &'static [HandlingHazard] {
    use HandlingHazard::*;
    match species_key {
        // This first slice is deliberately narrow: the authored investigation
        // handles liquid nitrogen. Dry ice and compressed inert gases need
        // their own quantity/container policy before this metadata should
        // change their Story availability.
        "liquid_nitrogen" => &[Cryogen, Asphyxiant],
        // ICSC 0930 / 1311: nitrogen dioxide and monoxide are toxic by
        // inhalation (lung oedema; methaemoglobin for NO).
        "NO2" | "NO" => &[Toxic],
        // ICSC 0107: bromine is "very toxic by inhalation" and corrosive to
        // the eyes, skin and respiratory tract.
        "Br2" => &[Toxic, Corrosive],
        // IARC Monographs vol. 100C (2012): chromium(VI) compounds are
        // carcinogenic to humans (Group 1). The classification is of the
        // hexavalent element, so the dissolved ions a solved vessel books
        // the bottles as carry it too.
        "K2Cr2O7" | "K2CrO4" | "Cr2O7-2" | "CrO4-2" | "HCrO4-" | "CrO3" => &[Carcinogen],
        // The same monograph names lead chromate among the evaluated
        // chromium(VI) compounds; the sparingly soluble silver and barium
        // chromates are hexavalent chromium too, and the classification is of
        // the element's state, not of its solubility.
        "PbCrO4" | "Ag2CrO4" | "BaCrO4" => &[Carcinogen],
        // IARC Monographs vol. 100C (2012): nickel compounds are
        // carcinogenic to humans (Group 1). As for chromium(VI), the
        // classification is of the element's compounds, so the precipitate
        // and the dissolved ion a solved vessel books both carry it.
        "Ni(OH)2" | "Ni+2" => &[Carcinogen],
        // IARC Monographs vol. 100F (2012): formaldehyde is carcinogenic to
        // humans (Group 1). ICSC 0275: toxic by inhalation.
        "formaldehyde" => &[Toxic, Carcinogen],
        // ICSC 0485: corrosive to the eyes, the skin and the respiratory
        // tract. It is a weak acid all the same, so it is in no acid group.
        "formic_acid" => &[Corrosive],
        // ICSC 0283: hydrogen fluoride is corrosive to the eyes, the skin and
        // the respiratory tract, and its burns may not hurt at first.
        "HF" => &[Corrosive],
        _ => &[],
    }
}

pub fn hazard_labels(species_key: &str) -> Vec<&'static str> {
    let (labels, _) = hazard_assessment(species_key);
    labels
}

#[derive(Debug, Clone, Serialize)]
pub struct HazardInfo {
    pub assessed: bool,
    pub classes: Vec<&'static str>,
}

pub fn hazard_assessment(species_key: &str) -> (Vec<&'static str>, bool) {
    // A bulk reagent or a reaction product outside the curated registry is
    // assessed when somebody wrote it a row.
    let assessed = COVERED_KEYS.contains(&species_key)
        || !groups(species_key).is_empty()
        || !handling_hazards(species_key).is_empty();
    let mut labels: Vec<&'static str> = groups(species_key)
        .iter()
        .map(|g| match g {
            ReactiveGroup::AcidStrong => "corrosive",
            ReactiveGroup::BaseStrong => "corrosive",
            ReactiveGroup::OxidizerStrong => "oxidiser",
            ReactiveGroup::OxidizerHypochlorite => "oxidiser",
            ReactiveGroup::ReducingAgent => "reducing_agent",
            ReactiveGroup::ActiveMetal => "flammable_solid",
            ReactiveGroup::FlammableLiquid => "flammable",
            ReactiveGroup::FlammableGas => "flammable",
            ReactiveGroup::WaterReactive => "water_reactive",
            ReactiveGroup::AmmoniaAmines => "toxic",
            ReactiveGroup::Carbonate => "irritant",
            ReactiveGroup::Sulfide => "toxic",
            ReactiveGroup::Fluoride => "toxic",
            ReactiveGroup::AcidicSalt => "irritant",
            // No species key carries this one — it is a property of a
            // vessel, not of a bottle on the shelf, so this arm exists to
            // keep the match total rather than to label anything. If a
            // species ever does carry it, "irritant" is what a weak acid
            // is.
            ReactiveGroup::AcidTitratable => "irritant",
            ReactiveGroup::ToxicSoluble => "toxic",
        })
        .collect();
    labels.extend(
        handling_hazards(species_key)
            .iter()
            .map(|hazard| match hazard {
                HandlingHazard::Cryogen => "cryogen",
                HandlingHazard::Asphyxiant => "asphyxiant",
                HandlingHazard::Toxic => "toxic",
                HandlingHazard::Corrosive => "corrosive",
                HandlingHazard::Carcinogen => "carcinogen",
            }),
    );
    // Two groups can carry the same label; the shelf shows it once.
    let mut seen = std::collections::BTreeSet::new();
    labels.retain(|label| seen.insert(*label));
    (labels, assessed)
}

/// Registry-key → reactive groups. Assignment is total over the registry;
/// the CI totality test (`tests/totality.rs`) fails if a species is added
/// without a row in [`groups::groups_for_key`]. Inert species (solvents,
/// spectator ions, salts, indicators) get `&[]`.
pub fn groups(species_key: &str) -> &'static [ReactiveGroup] {
    groups::groups_for_key(species_key)
}

/// The pH at or below which a solved vessel counts as strongly acidic.
///
/// A strong acid at any concentration a school bench dispenses is below
/// this: 0.01 mol/L hydrochloric acid reads pH 2, and the 0.1 mol/L the
/// lessons use reads 1. Above it a solution may still be acidic — a
/// copper sulfate solution sits near 3.7 by hydrolysis, vinegar near 2.4
/// — and neither is a bottle of acid. The gate only ever fires on a
/// vessel a solver has characterised, so it is the measurement talking
/// and not a guess.
const STRONG_ACID_PH: f64 = 2.0;

struct Incompatibility {
    a: ReactiveGroup,
    b: ReactiveGroup,
    severity: Severity,
    /// Stable machine identity, carried through `ExposureFinding` and
    /// `SafetyVerdict::Warn` into the `HazardWarning` event so contracts
    /// and tests can recognise WHICH rule fired without matching
    /// localized prose.
    rule: &'static str,
    hazard: &'static str,
    real_world: &'static str,
    /// Whether a solved (post-equilibration) state is screened for this
    /// rule. Rule metadata, not a separate whitelist: see [`RULE_METADATA`].
    final_screen: FinalScreen,
}

/// How the final (post-equilibration) screen treats one rule.
///
/// Every rule this crate can emit carries one of these, and
/// `every_emitted_rule_has_final_screen_metadata` fails when a rule is
/// added without deciding. `Exempt` must say why, so "not screened" is a
/// reviewed state rather than an omission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FinalScreen {
    Screened,
    Exempt(&'static str),
}

/// One rule this crate can emit, with its final-screen decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RuleMetadata {
    pub rule: &'static str,
    pub final_screen: FinalScreen,
}

/// The water-reactive rule is a special case of the pair scan, not a row of
/// [`INCOMPATIBLE`]; its metadata lives here so it cannot be forgotten.
const WATER_REACTIVE_SLAKING: RuleMetadata = RuleMetadata {
    rule: "water-reactive-slaking",
    final_screen: FinalScreen::Screened,
};

/// The cryogen handling rule is a per-species check, not a pair. On the
/// final screen it fires only when liquid nitrogen is NEWLY present after
/// equilibration (a bottle that was already in the vessel was warned about
/// prospectively, exactly as the pair rules compare with the prior state).
const LIQUID_NITROGEN_HANDLING: RuleMetadata = RuleMetadata {
    rule: "liquid-nitrogen-handling",
    final_screen: FinalScreen::Screened,
};

/// Every rule this crate can emit, derived from the rule definitions
/// themselves: the incompatibility matrix plus the two special-case rules.
pub fn rule_metadata() -> Vec<RuleMetadata> {
    INCOMPATIBLE
        .iter()
        .map(|inc| RuleMetadata {
            rule: inc.rule,
            final_screen: inc.final_screen,
        })
        .chain([
            WATER_REACTIVE_SLAKING,
            LIQUID_NITROGEN_HANDLING,
            AMMONIUM_BASE,
        ])
        .collect()
}

/// Whether the final screen covers `rule`. Unknown rules are not screened
/// (and cannot be emitted: see the completeness test).
fn final_screened(rule: &str) -> bool {
    rule_metadata()
        .iter()
        .any(|meta| meta.rule == rule && meta.final_screen == FinalScreen::Screened)
}

fn has_liquid_nitrogen(vessel: &Vessel) -> bool {
    vessel
        .contents
        .iter()
        .any(|portion| portion.species.0 == "liquid_nitrogen" && portion.moles.0 > 1e-12)
}

fn liquid_nitrogen_warning() -> SafetyVerdict {
    SafetyVerdict::Warn {
        severity: Severity::Danger,
        rule: LIQUID_NITROGEN_HANDLING.rule.to_string(),
        hazard: "liquid nitrogen is a cryogen and its boil-off displaces breathable air"
            .to_string(),
        real_world: "Virtual investigation only. Real liquid nitrogen requires trained supervision, eye and face protection, cryogenic gloves, ventilation, and an open pressure-relief path; never seal it in glass or handle it in an unventilated room."
            .to_string(),
    }
}

/// Every species of the compiled registry whose own reactive groups make it
/// a strong acid. Derived from [`groups`], so a strong acid added to the
/// registry and classified there is projected without editing a list.
fn is_registry_strong_acid(key: &str) -> bool {
    key != "H+" && groups(key).contains(&ReactiveGroup::AcidStrong)
}

/// The L0 screen: warns (strongly, precisely) on states whose species carry
/// incompatible reactive groups; the simulation then shows what happens.
///
/// Water-reactive species are also checked against the presence of water
/// in the vessel — this is not a group-vs-group rule but a special case.
pub struct ReactiveGroupScreen;

impl SafetyScreen for ReactiveGroupScreen {
    fn assess_equilibrated(&self, before: &Vessel, after: &Vessel) -> SafetyVerdict {
        if final_screened(LIQUID_NITROGEN_HANDLING.rule)
            && has_liquid_nitrogen(after)
            && !has_liquid_nitrogen(before)
        {
            return liquid_nitrogen_warning();
        }
        let prior = assess_exposures([("vessel", before)]);
        for finding in assess_exposures([("vessel", after)]) {
            // Final coverage is derived from each rule's metadata
            // (`final_screen`), never from a hand-kept list.
            if !final_screened(&finding.rule)
                || prior.iter().any(|old| same_final_finding(old, &finding))
            {
                continue;
            }
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }

    fn assess_settled(&self, before: &Vessel, after: &Vessel, warned: &[&str]) -> SafetyVerdict {
        let told = [WEAK_ACID_FLUORIDE, "acid-fluoride-hf"]
            .iter()
            .any(|rule| warned.contains(rule));
        if told || holds_hydrogen_fluoride(before) || !holds_hydrogen_fluoride(after) {
            return SafetyVerdict::Allow;
        }
        assess_exposures([("vessel", after)])
            .into_iter()
            .find(|finding| finding.rule == WEAK_ACID_FLUORIDE)
            .map_or(SafetyVerdict::Allow, |finding| SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            })
    }

    fn assess(&self, vessel: &Vessel) -> SafetyVerdict {
        if has_liquid_nitrogen(vessel) {
            return liquid_nitrogen_warning();
        }
        if let Some(finding) = assess_exposures([("vessel", vessel)]).into_iter().next() {
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }

    fn assess_pour(&self, before: &Vessel, after: &Vessel) -> SafetyVerdict {
        let present_before = |key: &str| {
            before
                .contents
                .iter()
                .any(|portion| portion.species.0.as_str() == key && portion.moles.0 > 1e-12)
        };
        for finding in assess_exposures([("vessel", after)]) {
            let [a, b] = &finding.species;
            let arrived_together = !present_before(a) && !present_before(b);
            if arrived_together && co_shipped_in_one_bottle(a, b) {
                continue;
            }
            return SafetyVerdict::Warn {
                severity: finding.severity,
                rule: finding.rule,
                hazard: finding.hazard,
                real_world: finding.real_world,
            };
        }
        SafetyVerdict::Allow
    }
}

/// KID-3: do these two species come out of a single reviewed bottle?
///
/// The reactivity matrix asks whether two *reactive groups* are compatible,
/// which is the right question about a mixture someone made and the wrong
/// question about a manufactured reagent. This exception was introduced
/// after a stable pharmacy reagent raised a Danger-level warning merely
/// because two components arrived together. It remains necessary for other
/// reviewed multi-component bottles even though molecular iodine is now
/// correctly outside the strong-oxidiser group.
///
/// The recipes are the authority: if a reviewed `MaterialRecipe` lists both
/// species as components of one bottle, that pairing was reviewed when the
/// recipe was, and it is not something the pour created. Every other pair
/// still warns, and two species poured from two bottles always warn even
/// when some third bottle happens to contain both.
fn co_shipped_in_one_bottle(a: &str, b: &str) -> bool {
    if a == b {
        return false;
    }
    kerotakis_core::material::all().iter().any(|recipe| {
        let has = |key: &str| {
            recipe
                .components
                .iter()
                .any(|component| component.species_id == key)
        };
        has(a) && has(b)
    })
}

#[cfg(test)]
mod tests;
