//! Cross-vessel and in-vessel reactive-group exposure screening and finding
//! deduplication.

use kerotakis_core::{Severity, Vessel};
use serde::{Deserialize, Serialize};

use crate::{
    groups, is_registry_strong_acid, FinalScreen, Incompatibility, ReactiveGroup, RuleMetadata,
    STRONG_ACID_PH, WATER_REACTIVE_SLAKING,
};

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
pub(crate) fn holds_hydrogen_fluoride(vessel: &Vessel) -> bool {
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

pub(crate) fn push_unique(findings: &mut Vec<ExposureFinding>, finding: ExposureFinding) {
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

pub(crate) const AMMONIUM_BASE: RuleMetadata = RuleMetadata {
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

pub(crate) const WEAK_ACID_FLUORIDE: &str = "weak-acid-fluoride-hf";
const HYDROGEN_FLUORIDE_REAL_WORLD: &str = "Hydrofluoric acid can burn the skin without hurting at first, and it poisons the body through the burn. Even a small splash needs medical help at once. Never mix fluorides with acids, not even with weak ones.";

/// The incompatibility matrix. Symmetric; checked both ways.
pub(crate) const INCOMPATIBLE: &[Incompatibility] = &[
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

pub(crate) fn same_final_finding(before: &ExposureFinding, after: &ExposureFinding) -> bool {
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
