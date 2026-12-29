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
use serde::{Deserialize, Serialize};

mod groups;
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

/// One precisely attributed hazard found across exposed material.
///
/// Unlike [`SafetyVerdict`], this record retains the species and locations
/// that triggered the rule. Spill handling uses that attribution to explain
/// whether the danger was already present in one puddle or was created when
/// material reached an occupied spill compartment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExposureFinding {
    pub severity: Severity,
    /// Stable machine identity of the rule (untranslated across locales;
    /// additive, defaults empty on older serialized findings).
    #[serde(default)]
    pub rule: String,
    pub hazard: String,
    pub real_world: String,
    /// The two species participating in the rule. For a water-reactive rule,
    /// these are the water-reactive species and water, in that order.
    pub species: [String; 2],
    /// Stable caller-provided location labels corresponding to `species`.
    pub locations: [String; 2],
}

/// Reactive groups whose hazard is a gas the acid drives out, with the gas
/// it is. A DISSOLVED member of such a group can only effervesce once the
/// solution holds more of the gas than it can keep in solution at one
/// atmosphere (Henry's law, the registry's own coefficient at the vessel's
/// temperature). Below that the gas stays dissolved and nothing fizzes:
/// plain water carries a few micromoles of carbonate from the room's CO2,
/// and acidifying it releases no froth. Solids are never floored — a lump
/// of chalk in acid fizzes however little acid there is.
const GAS_RELEASING_GROUPS: &[(ReactiveGroup, &str)] = &[(ReactiveGroup::Carbonate, "CO2")];

/// Hydrogen fluoride or fluoride below this (mol/L) raises no rule. Our own
/// choice, not a published limit: fluorspar and drinking water stay below it
/// (0.2 mmol/L or less), a spoonful of any soluble fluoride is far above.
const FLUORIDE_FLOOR: f64 = 1e-3;

/// log K of H⁺ + F⁻ = HF at 25 °C, the value in the shipped `wateq4f.dat`.
const LOG_K_HF: f64 = 3.18;

fn is_dissolved_fluoride(key: &str) -> bool {
    matches!(key, "F-" | "HF")
}

/// Dissolved fluoride, protonated or not (mol/L). A solver without the acid
/// among its species books both as `F-`.
fn dissolved_fluoride(vessel: &Vessel) -> f64 {
    let volume_l = vessel.liquid_volume().0;
    if volume_l <= 0.0 {
        return 0.0;
    }
    let fluoride = |p: &&kerotakis_core::Portion| is_dissolved_fluoride(&p.species.0);
    let moles = vessel.contents.iter().filter(fluoride).map(|p| p.moles.0);
    moles.sum::<f64>() / volume_l
}

/// Whether the solved liquid holds a harmful amount of hydrogen fluoride. The
/// pH decides, not a list of acids: ammonium makes next to none, citric acid
/// makes plenty.
fn holds_hydrogen_fluoride(vessel: &Vessel) -> bool {
    vessel.solution.as_ref().is_some_and(|solved| {
        let share = 1.0 / (1.0 + 10f64.powf(solved.ph - LOG_K_HF));
        dissolved_fluoride(vessel) * share >= FLUORIDE_FLOOR
    })
}

/// The groups of [`GAS_RELEASING_GROUPS`] whose dissolved amount in this
/// vessel is too small to leave solution as a gas.
fn dissolved_groups_below_gas_floor(vessel: &Vessel) -> Vec<ReactiveGroup> {
    let volume_l = vessel.liquid_volume().0;
    GAS_RELEASING_GROUPS
        .iter()
        .filter(|(group, gas)| {
            let Some(coeff) = kerotakis_core::properties::henry_lookup(gas) else {
                return false;
            };
            let k_h = kerotakis_core::properties::henry_at_t(coeff, vessel.temperature.0).value;
            let floor = k_h * volume_l;
            let dissolved: f64 = vessel
                .contents
                .iter()
                .filter(|p| p.phase != kerotakis_core::Phase::Solid)
                .filter(|p| groups(p.species.0.as_str()).contains(group))
                .map(|p| p.moles.0)
                .sum();
            dissolved < floor
        })
        .map(|(group, _)| *group)
        .collect()
}

#[derive(Debug, Clone)]
struct PresentSpecies<'a> {
    key: &'a str,
    location: &'a str,
    groups: &'static [ReactiveGroup],
}

/// Assess all material sharing an exposed area, including incompatibilities
/// whose two reactants came from different vessels or spill deposits.
///
/// `location` is deliberately an opaque stable label: core can pass a spill
/// destination while tests and other clients can use their own identifiers.
/// Findings are deterministic, deduplicated, and retain enough attribution
/// for a precise safety event or notebook entry.
pub fn assess_exposures<'a>(
    exposures: impl IntoIterator<Item = (&'a str, &'a Vessel)>,
) -> Vec<ExposureFinding> {
    let mut present = Vec::new();
    let mut without_hydrogen_fluoride = Vec::new();
    for (location, vessel) in exposures {
        let below_gas_floor = dissolved_groups_below_gas_floor(vessel);
        for portion in &vessel.contents {
            if portion.moles.0 <= 1e-12 {
                continue;
            }
            if portion.phase != kerotakis_core::Phase::Solid
                && groups(portion.species.0.as_str())
                    .iter()
                    .any(|g| below_gas_floor.contains(g))
            {
                continue;
            }
            if is_dissolved_fluoride(&portion.species.0)
                && vessel.liquid_volume().0 > 0.0
                && dissolved_fluoride(vessel) < FLUORIDE_FLOOR
            {
                continue;
            }
            present.push(PresentSpecies {
                key: portion.species.0.as_str(),
                location,
                groups: groups(portion.species.0.as_str()),
            });
        }
        let hydrogen_fluoride = holds_hydrogen_fluoride(vessel);
        if !hydrogen_fluoride {
            without_hydrogen_fluoride.push(location);
        }
        // Acidity is a property of the vessel, not of a species in it.
        //
        // `groups()` recognises an acid by key — `HCl`, `H2SO4` — and the
        // aqueous readback replaces those keys the moment the vessel is
        // solved: hydrochloric acid is booked as `Cl⁻` plus a charge
        // imbalance, and chloride is not an acid. So the bleach-and-acid
        // warning, the one that names chlorine as a chemical weapon, went
        // silent whenever the acid had been in the beaker long enough to be
        // solved. Pour bleach into acid and nothing was said; pour acid
        // into bleach and it warned. A hazard that depends on which bottle
        // you pick up first is not a hazard anyone can learn.
        //
        // The dissociated part only. That is what a STRONG acid leaves
        // behind, which is what this group means — a weak acid holds its
        // protons and is not covered here, exactly as `CH3COOH` is absent
        // from the key list above.
        let titratable = kerotakis_core::displacement::unspent_acidity(vessel);
        let dissociated = (-vessel.solute_charge).max(0.0);
        if titratable > 1e-9 || hydrogen_fluoride {
            // Which group it is, decided by the chemistry rather than by a
            // list: a strong acid is one that has essentially all come
            // apart. Hydrochloric acid reads 1.0 here and vinegar reads
            // about 0.06, so the two are nowhere near the line.
            //
            // The dissociated FRACTION is not the whole test, though, and
            // taking it for the whole test is what put a strong-acid
            // warning on a beaker of copper sulfate. `solute_charge` is a
            // charge imbalance over the solved portions, and a solution
            // whose cation has partly hydrolysed or partly plated out
            // carries one: 0.2 mol/L copper sulfate with iron in it read a
            // 2 mmol deficit, called it wholly dissociated, and warned
            // that "strong acid dissolves this metal" at pH 3.7. So where
            // a solver has actually characterised the solution, the pH has
            // the last word — a strong acid in water is strongly acidic,
            // and if it is not then whatever the ledger is carrying is not
            // a bottle of hydrochloric acid. An uncharacterised vessel
            // keeps the fraction test alone, because the alternative there
            // is silence about a real hazard.
            let strongly_acidic = vessel
                .solution
                .as_ref()
                .is_none_or(|solved| solved.ph <= STRONG_ACID_PH);
            present.push(PresentSpecies {
                key: "H+",
                location,
                groups: if dissociated > 0.5 * titratable && strongly_acidic {
                    &[ReactiveGroup::AcidStrong]
                } else {
                    &[ReactiveGroup::AcidTitratable]
                },
            });
        }
    }

    let mut findings = Vec::new();
    // Preserve the historical screen priority: water-reactive exposure is
    // reported first even if another incompatible pair appears earlier in
    // vessel order.
    for (index, a) in present.iter().enumerate() {
        for b in present.iter().skip(index + 1) {
            let water_reactive =
                if a.key == "water" && b.groups.contains(&ReactiveGroup::WaterReactive) {
                    Some((b, a))
                } else if b.key == "water" && a.groups.contains(&ReactiveGroup::WaterReactive) {
                    Some((a, b))
                } else {
                    None
                };
            if let Some((reactive, water)) = water_reactive {
                // The real-world sentence belongs to the substance, not to
                // the rule: sodium in water was told about quicklime (D9,
                // 2026-12-01 sweep). Metals that make hydrogen get their
                // own sentence; the oxide keeps the slaking one.
                let finding = if reactive.groups.contains(&ReactiveGroup::ActiveMetal) {
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: WATER_REACTIVE_SLAKING.rule.to_string(),
                        hazard: "this substance reacts violently with water, releasing a large amount of heat".to_string(),
                        real_world: "Reactive metals such as sodium, potassium and calcium react with water to give flammable hydrogen and caustic hydroxide; sodium and potassium release enough heat to ignite the hydrogen, so only a piece the size of a lentil is used, behind a safety screen.".to_string(),
                        species: [reactive.key.to_string(), water.key.to_string()],
                        locations: [reactive.location.to_string(), water.location.to_string()],
                    }
                } else {
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: WATER_REACTIVE_SLAKING.rule.to_string(),
                        hazard: "this substance reacts violently with water, releasing a large amount of heat".to_string(),
                        real_world: if reactive.key == "CaO" {
"Quicklime (CaO) in water can reach 100 °C and cause severe burns. Always add the solid to the water slowly, never the reverse."
} else {
"Oxides that take up water, such as sodium, barium or phosphorus(V) oxide, can make it boil and spatter, and leave strong lye or acid. Add small portions to much cold water, never water to the oxide, and wear goggles and gloves."
}.to_string(),
                        species: [reactive.key.to_string(), water.key.to_string()],
                        locations: [reactive.location.to_string(), water.location.to_string()],
                    }
                };
                push_unique(&mut findings, finding);
            }
        }
    }

    let ammonia = present
        .iter()
        .any(|p| p.groups.contains(&ReactiveGroup::AmmoniaAmines));
    for (index, a) in present.iter().enumerate() {
        for b in present.iter().skip(index + 1) {
            if frees_ammonia(a, b) || frees_ammonia(b, a) {
                push_unique(
                    &mut findings,
                    ExposureFinding {
                        severity: Severity::Caution,
                        rule: AMMONIUM_BASE.rule.to_string(),
                        hazard: "a strong base drives ammonia gas out of an ammonium salt".to_string(),
                        real_world: "Ammonia stings the eyes and the airways and makes you cough. In a school lab this is done with very small amounts, in a fume hood or by an open window, and the gas is only ever fanned towards the nose.".to_string(),
                        species: [a.key.to_string(), b.key.to_string()],
                        locations: [a.location.to_string(), b.location.to_string()],
                    },
                );
            }
            for inc in INCOMPATIBLE {
                // Ammonia solution holds ammonium too; one finding is enough.
                let bleached_ammonium = |a: &PresentSpecies, b: &PresentSpecies| {
                    inc.rule == BLEACH_AMMONIA
                        && !ammonia
                        && a.groups.contains(&ReactiveGroup::OxidizerHypochlorite)
                        && is_ammonium(b.key)
                };
                // Within one vessel the solved pH says whether a weak acid
                // has made hydrogen fluoride; the final screen reports it.
                if inc.rule == WEAK_ACID_FLUORIDE
                    && a.location == b.location
                    && without_hydrogen_fluoride.contains(&a.location)
                {
                    continue;
                }
                if a.groups.contains(&inc.a) && b.groups.contains(&inc.b)
                    || a.groups.contains(&inc.b) && b.groups.contains(&inc.a)
                    || bleached_ammonium(a, b)
                    || bleached_ammonium(b, a)
                {
                    push_unique(
                        &mut findings,
                        ExposureFinding {
                            severity: inc.severity,
                            rule: inc.rule.to_string(),
                            hazard: inc.hazard.to_string(),
                            real_world: inc.real_world.to_string(),
                            species: [a.key.to_string(), b.key.to_string()],
                            locations: [a.location.to_string(), b.location.to_string()],
                        },
                    );
                }
            }
        }
    }
    findings
}

fn push_unique(findings: &mut Vec<ExposureFinding>, finding: ExposureFinding) {
    // By RULE, not by the sentence the rule says. Two rules that happened to
    // word their hazard identically would have deduplicated to one here, and
    // the one silently dropped would be a safety warning a learner never saw.
    // No two rules share wording today, so this changes nothing now — which
    // is the moment to change it, rather than after the first collision.
    let duplicate = findings.iter().any(|existing| {
        existing.rule == finding.rule
            && ((existing.species == finding.species && existing.locations == finding.locations)
                || (existing.species == [finding.species[1].clone(), finding.species[0].clone()]
                    && existing.locations
                        == [finding.locations[1].clone(), finding.locations[0].clone()]))
    });
    if !duplicate {
        findings.push(finding);
    }
}

const BLEACH_AMMONIA: &str = "bleach-ammonia-chloramine";
/// Ammonium in any bottle: an alkaline bleach frees ammonia from it, and
/// from there on it is the bleach-and-ammonia accident.
fn is_ammonium(key: &str) -> bool {
    key.starts_with("NH4") || key.starts_with("(NH4)")
}

const AMMONIUM_BASE: RuleMetadata = RuleMetadata {
    rule: "ammonium-strong-base-ammonia",
    final_screen: FinalScreen::Exempt(
        "every ammonia solution holds ammonium and hydroxide: only the bottles tell this mixing from a solution at rest",
    ),
};
/// Is this a strong base out of a bottle, not the hydroxide any alkaline
/// solution holds?
fn is_bottled_base(p: &PresentSpecies) -> bool {
    p.groups.contains(&ReactiveGroup::BaseStrong)
        && p.key != "OH-"
        && p.key != kerotakis_core::species::BASE_EQUIVALENTS
}
/// A strong base takes the proton off ammonium and ammonia leaves. One of
/// the two must come out of its bottle; the other may already be dissolved.
fn frees_ammonia(base: &PresentSpecies, salt: &PresentSpecies) -> bool {
    base.groups.contains(&ReactiveGroup::BaseStrong)
        && is_ammonium(salt.key)
        && (is_bottled_base(base) || salt.key != "NH4+")
}

const WEAK_ACID_FLUORIDE: &str = "weak-acid-fluoride-hf";
const HYDROGEN_FLUORIDE_REAL_WORLD: &str = "Hydrofluoric acid can burn the skin without hurting at first, and it poisons the body through the burn. Even a small splash needs medical help at once. Never mix fluorides with acids, not even with weak ones.";

/// The incompatibility matrix. Symmetric; checked both ways.
const INCOMPATIBLE: &[Incompatibility] = &[
    // ── toxic-gas producers ───────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AmmoniaAmines,
        severity: Severity::Danger,
        rule: "bleach-ammonia-chloramine",
        hazard: "mixing bleach with ammonia makes chloramine, a toxic gas",
        real_world: "People are hospitalised every year from mixing bleach with \
                     ammonia-based household cleaners.",
        final_screen: FinalScreen::Screened,
    },
    // Bleach does not care how strong the acid is, and the commonest
    // version of this accident at home uses vinegar. Same hazard, same
    // words; only the trigger is wider.
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AcidTitratable,
        severity: Severity::Danger,
        rule: "bleach-weak-acid-chlorine",
        hazard: "mixing bleach with vinegar or another weak acid releases \
                 chlorine, a toxic gas",
        real_world: "Bleach mixed with an acid such as vinegar is one of the \
                     commonest household poisonings there is — both are \
                     ordinary kitchen bottles, which is exactly why people mix \
                     them.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::AcidStrong,
        severity: Severity::Danger,
        rule: "bleach-acid-chlorine",
        hazard: "mixing bleach with acid releases chlorine, a toxic gas",
        real_world: "Chlorine gas was used as a chemical weapon; even \
                     small amounts damage lungs.",
        final_screen: FinalScreen::Screened,
    },
    // ── fire / explosion risks ────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::FlammableLiquid,
        severity: Severity::Danger,
        rule: "oxidizer-flammable-liquid",
        hazard: "a strong oxidizer mixed with a flammable liquid \
                 can ignite or explode",
        real_world: "Strong oxidizers can ignite flammable liquids on contact — \
                     potassium permanganate with glycerol is the classic \
                     demonstration; such mixtures cause laboratory fires.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::FlammableGas,
        severity: Severity::Danger,
        rule: "oxidizer-flammable-gas",
        hazard: "a strong oxidizer in the presence of a flammable gas \
                 creates an explosion risk",
        real_world: "A flammable gas mixed with a strong oxidizer can explode \
                     from a spark, a flame or even bright light — hydrogen with \
                     chlorine is the textbook example.",
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::OxidizerStrong,
        b: ReactiveGroup::ReducingAgent,
        severity: Severity::Danger,
        rule: "oxidizer-reducer",
        hazard: "mixing a strong oxidizer with a reducing agent can \
                 cause a violent, potentially explosive reaction",
        real_world: "Strong oxidizers and reducing agents can react vigorously \
                     and release heat quickly; at scale, such mixtures can \
                     detonate.",
        final_screen: FinalScreen::Screened,
    },
    // Hypochlorite is its own group (its acid and ammonia rules are
    // specific to it), so `oxidizer-reducer` never saw it: bleach with
    // sulfite, thiosulfate, iodide or ascorbic acid was silent. The pair
    // is the ordinary way bleach is quenched, so it is a Caution, not the
    // Danger of the general oxidizer row; the heat is the hazard.
    Incompatibility {
        a: ReactiveGroup::OxidizerHypochlorite,
        b: ReactiveGroup::ReducingAgent,
        severity: Severity::Caution,
        rule: "hypochlorite-reducer",
        hazard: "mixing bleach with a reducing agent reacts quickly and releases heat",
        real_world: "Bleach is a strong oxidiser: with a reducing agent it \
                     reacts fast and gives off heat, and concentrated \
                     solutions can boil and spatter.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + metal → hydrogen gas ───────────────────────────────
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::ActiveMetal,
        severity: Severity::Caution,
        rule: "acid-metal-hydrogen",
        hazard: "strong acid dissolves this metal, releasing hydrogen \
                 gas which is flammable",
        // The anecdote used to be magnesium ribbon in hydrochloric acid,
        // named as though that were what the beaker held. It was printed
        // over iron in copper sulfate, which is neither reagent, and a
        // learner reading a warning that names two substances not in front
        // of them learns to skip warnings. Neither string can carry the
        // actual pair — both are looked up by their exact English to be
        // translated, so a template would break every locale — so the
        // sentence says what is true of every acid-and-metal pair and
        // gives the school demo as the example it is.
        real_world: "Any metal above hydrogen in the activity series \
                     gives off hydrogen gas in acid; magnesium ribbon in \
                     hydrochloric acid is the school version, where the \
                     gas pops with a lit splint. The gas is genuinely \
                     flammable whichever metal and acid made it.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + carbonate → CO₂ ────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Carbonate,
        severity: Severity::Caution,
        rule: "acid-carbonate-co2",
        hazard: "strong acid and carbonate fizz vigorously, releasing \
                 carbon dioxide — the mixture can spatter",
        real_world: "Adding acid to a carbonate such as chalk or baking soda \
                     foams over if the vessel is too small. CO₂ displaces air \
                     in enclosed spaces.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + sulfide → H₂S ──────────────────────────────────────
    // The analogue of `acid-carbonate-co2`, but the gas is the hazard
    // rather than the froth: hydrogen sulfide is acutely toxic by
    // inhalation, deadens the sense of smell at harmful concentrations,
    // and is extremely flammable (ILO/WHO ICSC 0165; GHS H220, H330).
    // Danger, as the other toxic-gas row `bleach-acid-chlorine` is.
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Sulfide,
        severity: Severity::Danger,
        rule: "acid-sulfide-h2s",
        hazard: "strong acid and a sulfide release hydrogen sulfide, \
                 a toxic and flammable gas",
        real_world: "Hydrogen sulfide smells of rotten eggs at low levels, \
                     but at harmful levels it deadens the sense of smell, \
                     so the smell is no warning. It is also highly \
                     flammable.",
        final_screen: FinalScreen::Screened,
    },
    // ── acid + fluoride → HF ──────────────────────────────────────
    // The hazard outlives the gas: hydrogen fluoride stays in the liquid as
    // hydrofluoric acid, whose burns can be painless at first and which
    // lowers blood calcium (ILO/WHO ICSC 0283).
    Incompatibility {
        a: ReactiveGroup::AcidStrong,
        b: ReactiveGroup::Fluoride,
        severity: Severity::Danger,
        rule: "acid-fluoride-hf",
        hazard: "strong acid turns a fluoride into hydrogen fluoride, which is toxic and corrosive",
        real_world: HYDROGEN_FLUORIDE_REAL_WORLD,
        final_screen: FinalScreen::Screened,
    },
    Incompatibility {
        a: ReactiveGroup::AcidTitratable,
        b: ReactiveGroup::Fluoride,
        severity: Severity::Danger,
        rule: "weak-acid-fluoride-hf",
        hazard:
            "even a weak acid turns a fluoride into hydrogen fluoride, which is toxic and corrosive",
        real_world: HYDROGEN_FLUORIDE_REAL_WORLD,
        final_screen: FinalScreen::Screened,
    },
    // ── water-reactive ────────────────────────────────────────────
    Incompatibility {
        a: ReactiveGroup::WaterReactive,
        b: ReactiveGroup::BaseStrong,
        severity: Severity::Caution,
        rule: "water-reactive-base",
        hazard: "this water-reactive substance already reacted with \
                 water; combining with a strong base adds further heat",
        real_world: "Quicklime (CaO) generates enough heat on contact with \
                     water to cause burns; adding a strong base on top is \
                     reckless.",
        final_screen: FinalScreen::Screened,
    },
];

// Final-safety identity is deliberately limited to the reporting aliases
// covered by the frozen production identity controls. Do not equate every
// member of a reactive group: a newly introduced second oxidizer or fuel
// must still warn even when the rule ID was already present.
fn final_species_identity(key: &str) -> &str {
    match key {
        "ClO-" | "HClO" => "NaOCl",
        "MnO4-" => "KMnO4",
        "HF" | "LiF" | "NaF" | "KF" | "NH4F" | "CaF2" => "F-",
        _ => key,
    }
}

fn same_final_finding(before: &ExposureFinding, after: &ExposureFinding) -> bool {
    let matches = |before_index: usize, after_index: usize| {
        let prior_species = before.species[before_index].as_str();
        let final_species = after.species[after_index].as_str();
        // Only the reviewed forward reporting projections are equivalent.
        // Named acids remain distinct, and the partner/location must match.
        let strong_acid_projection = final_species == "H+"
            && is_registry_strong_acid(prior_species)
            && matches!(
                before.rule.as_str(),
                "bleach-acid-chlorine"
                    | "acid-metal-hydrogen"
                    | "acid-carbonate-co2"
                    | "acid-sulfide-h2s"
                    | "acid-fluoride-hf"
            );
        (final_species_identity(prior_species) == final_species_identity(final_species)
            || strong_acid_projection)
            && before.locations[before_index] == after.locations[after_index]
    };
    // Fluoride takes up a strong acid's protons and leaves a weak one; that is
    // still the mixture the strong-acid rule named.
    let one_fluoride_hazard = before.rule == "acid-fluoride-hf" && after.rule == WEAK_ACID_FLUORIDE;
    one_fluoride_hazard && before.locations == after.locations
        || before.rule == after.rule
            && ((matches(0, 0) && matches(1, 1)) || (matches(0, 1) && matches(1, 0)))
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
