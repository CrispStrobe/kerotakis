//! Runtime mechanism documents and their strict YAML front end.
//!
//! Parsing and execution are deliberately separated. [`ParsedMechanism`]
//! owns untrusted file data and can be inspected without constructing solver
//! state. [`ParsedMechanism::compile_in`] then lowers that validated data into
//! the same borrowed reaction-network IR used by curated kinetics. The caller
//! owns the arena, so runtime mechanisms neither leak memory nor acquire a
//! second evaluator.

use std::collections::{BTreeMap, BTreeSet};

use bumpalo::Bump;
use serde::{Deserialize, Serialize};

use super::{
    ColliderEfficiency, EquilibriumTerm, IdealGasEquilibrium, KineticReaction, Locality,
    Nasa7Thermo, OrderTerm, PressureDependence, PressureRate, Range, RateExpression, RateLaw,
    ReactionNetwork, SiteTerm, StoichiometricTerm, ThirdBody, Troe, Uncertainty, Validity,
};
use crate::species::Phase;

mod validate;
use validate::*;

/// Storage for a compiled mechanism network.
///
/// Drop this value after every network borrowed from it. Reusing an arena for
/// several compilations is supported, but retains all of their allocations
/// until the arena itself is dropped.
#[derive(Debug, Default)]
pub struct MechanismArena {
    storage: Bump,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParsedMechanism {
    name: String,
    species: Vec<MechanismSpecies>,
    reactions: Vec<OwnedReaction>,
    units: ResolvedUnits,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MechanismSummary {
    pub name: String,
    pub species: usize,
    pub reactions: usize,
    pub elements: Vec<String>,
    pub reaction_details: Vec<MechanismReactionSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MechanismReactionSummary {
    pub id: String,
    pub equation: String,
    pub total_order: f64,
    pub pre_exponential: f64,
    pub temperature_exponent: f64,
    pub activation_energy_j_per_mol: f64,
    pub rate_model: String,
    pub low_pressure_pre_exponential: Option<f64>,
    pub pressure_points_pa: Vec<f64>,
    pub reversible: bool,
}

#[derive(Debug, Clone, PartialEq)]
struct MechanismSpecies {
    name: String,
    composition: BTreeMap<String, f64>,
    phase: Phase,
    thermo: Option<Nasa7Thermo>,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedReaction {
    id: String,
    equation: String,
    stoichiometry: Vec<OwnedTerm>,
    orders: Vec<OwnedOrder>,
    reverse_orders: Option<Vec<OwnedOrder>>,
    rate: RateLaw,
    pressure_dependence: OwnedPressureDependence,
    equilibrium: Vec<OwnedEquilibriumTerm>,
    validity_temperature_k: Option<Range>,
    phase: Phase,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedEquilibriumTerm {
    species: String,
    coefficient: f64,
    thermo: Nasa7Thermo,
}

#[derive(Debug, Clone, PartialEq)]
enum OwnedPressureDependence {
    None,
    ThirdBody {
        collider: OwnedThirdBody,
    },
    Falloff {
        collider: OwnedThirdBody,
        low_pressure: RateLaw,
        troe: Option<Troe>,
    },
    Plog {
        rates: Vec<PressureRate>,
    },
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedThirdBody {
    default_efficiency: f64,
    efficiencies: Vec<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedTerm {
    species: String,
    coefficient: f64,
    phase: Phase,
}

#[derive(Debug, Clone, PartialEq)]
struct OwnedOrder {
    species: String,
    phase: Phase,
    order: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ResolvedUnits {
    concentration_mol_per_litre: f64,
    seconds: f64,
    activation_j_per_mol: f64,
    pressure_pa: f64,
}

#[derive(Debug, thiserror::Error)]
pub enum MechanismError {
    #[error("invalid mechanism YAML: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),
    #[error("mechanism has no phases")]
    MissingPhases,
    #[error("mechanism has no species")]
    MissingSpecies,
    #[error("mechanism has no reactions")]
    MissingReactions,
    #[error("duplicate {kind} name '{name}'")]
    DuplicateName { kind: &'static str, name: String },
    #[error(
        "phase '{phase}': only ideal-gas kinetics are supported in KIN-006 (got thermo '{thermo}')"
    )]
    UnsupportedPhase { phase: String, thermo: String },
    #[error("phase '{phase}' names unknown species '{species}'")]
    UnknownPhaseSpecies { phase: String, species: String },
    #[error("species '{species}' is not assigned to exactly one phase")]
    UnassignedSpecies { species: String },
    #[error("species '{species}' is claimed by more than one phase")]
    DuplicatePhaseAssignment { species: String },
    #[error("species '{species}' has invalid element count for '{element}': {count}")]
    InvalidComposition {
        species: String,
        element: String,
        count: f64,
    },
    #[error("species '{species}' has invalid NASA7 thermochemistry: {detail}")]
    InvalidThermo { species: String, detail: String },
    #[error("reaction {reaction}: {detail}")]
    InvalidReaction { reaction: usize, detail: String },
    #[error("reaction {reaction}: unsupported reaction type '{kind}'")]
    UnsupportedReactionType { reaction: usize, kind: String },
    #[error("reaction {reaction}: unknown species '{species}'")]
    UnknownReactionSpecies { reaction: usize, species: String },
    #[error("reaction {reaction}: element {element} has net coefficient {imbalance:+.6}")]
    ElementImbalance {
        reaction: usize,
        element: String,
        imbalance: f64,
    },
    #[error("unsupported {kind} unit '{unit}'")]
    UnsupportedUnit { kind: &'static str, unit: String },
    #[error("reaction {reaction}: {field} must be finite and positive (got {value})")]
    InvalidRate {
        reaction: usize,
        field: &'static str,
        value: f64,
    },
    /// BRD-041: `Ea` in a fitted Arrhenius expression is a fitted parameter,
    /// not a barrier height, so it may be negative — barrierless
    /// radical-radical reactions such as `CO + OH -> CO2 + H` genuinely get
    /// faster as they cool. BRD-040 counted four negative activation energies
    /// in Cantera's own `h2o2.yaml` and thirty-two in `gri30.yaml`, and
    /// recommended (§7, item 3) that the `Ea >= 0` guard become a finiteness
    /// check. It has. What is still refused is a value that is not a number:
    /// a NaN activation energy makes every rate downstream of it NaN, and
    /// silently.
    #[error("reaction {reaction}: Ea must be finite (got {value})")]
    NonFiniteActivationEnergy { reaction: usize, value: f64 },
    /// A Cantera YAML key the portable subset does not model.
    ///
    /// Every such key is refused rather than skipped: silently dropping a field
    /// that changes a rate law, a reaction order, or a unit scale would answer
    /// a different question than the file asks.
    #[error("{owner}: unsupported Cantera field '{field}' (BRD-040: not modelled by the portable subset)")]
    UnsupportedField { owner: String, field: String },
    /// A named top-level document section the portable subset cannot attribute
    /// to a phase, so it cannot know whether its contents are in play.
    #[error("unsupported Cantera document section '{section}' (BRD-040: only description/units/phases/species/reactions and ck2yaml provenance keys are modelled)")]
    UnsupportedSection { section: String },
    /// A supported key carrying a value outside the portable subset.
    #[error("{owner}: unsupported value '{value}' for Cantera field '{field}' (BRD-040)")]
    UnsupportedFieldValue {
        owner: String,
        field: &'static str,
        value: String,
    },
}

/// YAML keys the portable subset may ignore without changing any answer.
///
/// Everything outside these lists is refused by [`reject_unknown_fields`]. The
/// asymmetry is deliberate: an allowlist of provenance/annotation keys is
/// auditable, whereas serde's default of dropping unknown keys silently would
/// let a future Cantera rate modifier change a mechanism's meaning unnoticed.
const IGNORABLE_DOCUMENT_KEYS: &[&str] = &[
    "generator",
    "input-files",
    "cantera-version",
    "date",
    "note",
    "references",
    "elements",
];
const IGNORABLE_PHASE_KEYS: &[&str] = &[
    "elements",
    "note",
    "state",
    "transport",
    "adjacent-phases",
    "skip-undeclared-elements",
    "skip-undeclared-third-bodies",
    "explicit-third-body-duplicates",
];
/// Species keys that cannot reach an ideal-gas rate. Transport data is never
/// read by the kinetics path. `equation-of-state` carries real-gas parameters
/// (Redlich-Kwong coefficients in Cantera's own `h2o2.yaml` and
/// `nDodecane_Reitz.yaml`) that Cantera itself ignores for an `ideal-gas`
/// phase, and only `ideal-gas` phases are accepted here.
const IGNORABLE_SPECIES_KEYS: &[&str] = &[
    "note",
    "transport",
    "critical-parameters",
    "equation-of-state",
];
const IGNORABLE_THERMO_KEYS: &[&str] = &["note"];
/// `duplicate` is an assertion, not a rate modifier: Cantera keeps duplicate
/// reactions separate and sums their rates, which is exactly what compiling
/// each entry independently already does.
const IGNORABLE_REACTION_KEYS: &[&str] = &["note", "id", "duplicate"];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawMechanism {
    #[serde(default)]
    description: String,
    #[serde(default)]
    units: RawUnits,
    #[serde(default)]
    phases: Vec<RawPhase>,
    #[serde(default)]
    species: Vec<RawSpecies>,
    #[serde(default)]
    reactions: Vec<RawReaction>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawUnits {
    length: Option<String>,
    time: Option<String>,
    quantity: Option<String>,
    energy: Option<String>,
    activation_energy: Option<String>,
    pressure: Option<String>,
    temperature: Option<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Deserialize)]
struct RawPhase {
    name: String,
    thermo: String,
    /// Cantera accepts a species list, the string `all` (also the default when
    /// the key is absent), or cross-file section references. The reference
    /// forms are refused by name rather than through a serde type error.
    #[serde(default)]
    species: Option<serde_yaml_ng::Value>,
    #[serde(default)]
    kinetics: Option<String>,
    #[serde(default)]
    reactions: Option<serde_yaml_ng::Value>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Deserialize)]
struct RawSpecies {
    name: String,
    composition: BTreeMap<String, f64>,
    #[serde(default)]
    thermo: Option<RawThermo>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawThermo {
    model: String,
    temperature_ranges: Vec<f64>,
    data: Vec<Vec<f64>>,
    #[serde(default)]
    reference_pressure: Option<Scalar>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
struct RawReaction {
    equation: String,
    #[serde(default = "elementary")]
    r#type: String,
    #[serde(default)]
    rate_constant: Option<RawRate>,
    #[serde(default, rename = "high-P-rate-constant")]
    high_p_rate_constant: Option<RawRate>,
    #[serde(default, rename = "low-P-rate-constant")]
    low_p_rate_constant: Option<RawRate>,
    #[serde(default)]
    rate_constants: Vec<RawPressureRate>,
    #[serde(default)]
    efficiencies: BTreeMap<String, f64>,
    #[serde(default = "unit_efficiency")]
    default_efficiency: f64,
    #[serde(default, rename = "Troe")]
    troe: Option<RawTroe>,
    /// BRD-041: explicit reaction orders, replacing the exponents the
    /// equation would otherwise imply. A global step is a curve fit to a
    /// flame rather than a molecular event, and its orders are measured
    /// separately from its stoichiometry — Westbrook and Dryer's methane
    /// fit is first order overall while the equation says third.
    #[serde(default)]
    orders: BTreeMap<String, f64>,
    /// Cantera's acknowledgement flag for an order below zero. A negative
    /// order says the fuel INHIBITS its own consumption, which is a real
    /// and well-documented feature of global hydrocarbon fits and a
    /// spectacular typo if it was not meant, so it must be declared.
    #[serde(default)]
    negative_orders: bool,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

/// Resolve a phase's `species` selector into concrete names.
///
/// Cantera's default (key absent) and the explicit string `all` both mean every
/// species declared in the document. Cross-file and per-section selectors are
/// refused by name.
fn phase_species(
    owner: &str,
    selector: Option<&serde_yaml_ng::Value>,
    declared: &BTreeSet<String>,
) -> Result<Vec<String>, MechanismError> {
    let unsupported = |value: &serde_yaml_ng::Value| MechanismError::UnsupportedFieldValue {
        owner: owner.to_string(),
        field: "species",
        value: render_yaml_value(value),
    };
    match selector {
        None => Ok(declared.iter().cloned().collect()),
        Some(value) if value.as_str() == Some("all") => Ok(declared.iter().cloned().collect()),
        Some(value) => {
            let items = value.as_sequence().ok_or_else(|| unsupported(value))?;
            items
                .iter()
                .map(|item| {
                    item.as_str()
                        .map(ToString::to_string)
                        .ok_or_else(|| unsupported(item))
                })
                .collect()
        }
    }
}

/// Refuse any key outside the modelled set, naming the offending field.
fn reject_unknown_fields(
    owner: &str,
    extra: &BTreeMap<String, serde_yaml_ng::Value>,
    ignorable: &[&str],
) -> Result<(), MechanismError> {
    for field in extra.keys() {
        if !ignorable.contains(&field.as_str()) {
            return Err(MechanismError::UnsupportedField {
                owner: owner.to_string(),
                field: field.clone(),
            });
        }
    }
    Ok(())
}

fn elementary() -> String {
    "elementary".to_string()
}

const fn unit_efficiency() -> f64 {
    1.0
}

#[derive(Debug, Deserialize)]
struct RawRate {
    /// Cantera also accepts a unit-bearing string here (`A: 1.0e12 cm^3/mol/s`).
    /// Accepting the scalar form and typing the string form keeps the failure
    /// legible instead of surfacing serde's "invalid type: string".
    #[serde(rename = "A")]
    pre_exponential: Scalar,
    #[serde(default)]
    b: f64,
    #[serde(rename = "Ea")]
    activation_energy: Scalar,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Deserialize)]
struct RawPressureRate {
    #[serde(rename = "P")]
    pressure: Scalar,
    #[serde(flatten)]
    rate: RawRate,
}

#[derive(Debug, Deserialize)]
struct RawTroe {
    #[serde(rename = "A")]
    a: f64,
    #[serde(rename = "T3")]
    t3: f64,
    #[serde(rename = "T1")]
    t1: f64,
    #[serde(default, rename = "T2")]
    t2: Option<f64>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReactionKind {
    Elementary,
    ThirdBody,
    Falloff,
    Plog,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Scalar {
    Number(f64),
    Text(String),
}

/// Parse and validate the KIN-006 portable mechanism subset.
pub fn parse_yaml(text: &str) -> Result<ParsedMechanism, MechanismError> {
    let raw: RawMechanism = serde_yaml_ng::from_str(text)?;
    for section in raw.extra.keys() {
        if !IGNORABLE_DOCUMENT_KEYS.contains(&section.as_str()) {
            return Err(MechanismError::UnsupportedSection {
                section: section.clone(),
            });
        }
    }
    if raw.phases.is_empty() {
        return Err(MechanismError::MissingPhases);
    }
    if raw.species.is_empty() {
        return Err(MechanismError::MissingSpecies);
    }
    if raw.reactions.is_empty() {
        return Err(MechanismError::MissingReactions);
    }

    let units = ResolvedUnits::new(&raw.units)?;
    let mut names = BTreeSet::new();
    for species in &raw.species {
        reject_unknown_fields(
            &format!("species '{}'", species.name),
            &species.extra,
            IGNORABLE_SPECIES_KEYS,
        )?;
        if let Some(thermo) = &species.thermo {
            reject_unknown_fields(
                &format!("species '{}' thermo", species.name),
                &thermo.extra,
                IGNORABLE_THERMO_KEYS,
            )?;
        }
        if !names.insert(species.name.clone()) {
            return Err(MechanismError::DuplicateName {
                kind: "species",
                name: species.name.clone(),
            });
        }
        for (element, count) in &species.composition {
            if element.is_empty() || !count.is_finite() || *count <= 0.0 {
                return Err(MechanismError::InvalidComposition {
                    species: species.name.clone(),
                    element: element.clone(),
                    count: *count,
                });
            }
        }
    }

    let mut assignments = BTreeMap::new();
    for phase in &raw.phases {
        let owner = format!("phase '{}'", phase.name);
        // The phase model is checked first so that a surface or edge phase is
        // named as such, rather than tripping over whichever of its own keys
        // (`site-density`, `adjacent-phases`) happens to be inspected first.
        if phase.thermo != "ideal-gas" {
            return Err(MechanismError::UnsupportedPhase {
                phase: phase.name.clone(),
                thermo: phase.thermo.clone(),
            });
        }
        reject_unknown_fields(&owner, &phase.extra, IGNORABLE_PHASE_KEYS)?;
        // A phase may restrict which reaction sections apply to it. Only the
        // Cantera default (`all`) can be honoured without modelling section
        // selection, so `none`, `declared-species` and section lists are
        // refused rather than quietly compiling every reaction in the file.
        if let Some(selector) = &phase.reactions {
            let all = selector.as_str().is_some_and(|value| value == "all");
            if !all {
                return Err(MechanismError::UnsupportedFieldValue {
                    owner: owner.clone(),
                    field: "reactions",
                    value: render_yaml_value(selector),
                });
            }
        }
        if let Some(kinetics) = phase.kinetics.as_deref() {
            if kinetics != "gas" && kinetics != "bulk" {
                return Err(MechanismError::UnsupportedFieldValue {
                    owner: owner.clone(),
                    field: "kinetics",
                    value: kinetics.to_string(),
                });
            }
        }
        let members = phase_species(&owner, phase.species.as_ref(), &names)?;
        for species in members {
            if !names.contains(&species) {
                return Err(MechanismError::UnknownPhaseSpecies {
                    phase: phase.name.clone(),
                    species: species.clone(),
                });
            }
            if assignments.insert(species.clone(), Phase::Gas).is_some() {
                return Err(MechanismError::DuplicatePhaseAssignment { species });
            }
        }
    }

    let species: Vec<_> = raw
        .species
        .into_iter()
        .map(|entry| {
            let phase = assignments.get(&entry.name).copied().ok_or_else(|| {
                MechanismError::UnassignedSpecies {
                    species: entry.name.clone(),
                }
            })?;
            let thermo = entry
                .thermo
                .as_ref()
                .map(|raw| validate_nasa7(&entry.name, raw))
                .transpose()?;
            Ok(MechanismSpecies {
                name: entry.name,
                composition: entry.composition,
                phase,
                thermo,
            })
        })
        .collect::<Result<_, MechanismError>>()?;
    let species_by_name: BTreeMap<_, _> = species
        .iter()
        .map(|species| (species.name.as_str(), species))
        .collect();

    let mut reactions = Vec::with_capacity(raw.reactions.len());
    for (offset, reaction) in raw.reactions.into_iter().enumerate() {
        let number = offset + 1;
        reject_unknown_fields(
            &format!("reaction {number}"),
            &reaction.extra,
            IGNORABLE_REACTION_KEYS,
        )?;
        // Validate every declared nested owner before dispatching the rate law.
        // Otherwise unused high/low rates or Troe fields can silently swallow
        // an unsupported modifier. P belongs to RawPressureRate and is consumed
        // before its remaining fields are flattened into RawRate.
        for (field, rate) in [
            ("rate-constant", reaction.rate_constant.as_ref()),
            (
                "high-P-rate-constant",
                reaction.high_p_rate_constant.as_ref(),
            ),
            ("low-P-rate-constant", reaction.low_p_rate_constant.as_ref()),
        ] {
            if let Some(rate) = rate {
                reject_unknown_fields(&format!("reaction {number} {field}"), &rate.extra, &[])?;
            }
        }
        for (index, entry) in reaction.rate_constants.iter().enumerate() {
            reject_unknown_fields(
                &format!("reaction {number} rate-constants entry {}", index + 1),
                &entry.rate.extra,
                &[],
            )?;
        }
        if let Some(troe) = &reaction.troe {
            reject_unknown_fields(&format!("reaction {number} Troe"), &troe.extra, &[])?;
        }
        let kind = match reaction.r#type.as_str() {
            "elementary" => ReactionKind::Elementary,
            "three-body" => ReactionKind::ThirdBody,
            "falloff" => ReactionKind::Falloff,
            "pressure-dependent-Arrhenius" => ReactionKind::Plog,
            _ => {
                return Err(MechanismError::UnsupportedReactionType {
                    reaction: number,
                    kind: reaction.r#type,
                })
            }
        };
        let equation = parse_equation(&reaction.equation, number)?;
        // BRD-040 §4 items 1 and 2. A reversible pressure-dependent reaction
        // needs no new rate law, and refusing it was the single obstacle
        // between this subset and the teaching set: §3.5 recorded that
        // `gri30.yaml` and `air.yaml` both stopped here and nowhere else.
        //
        // Both corrections multiply the rate CONSTANT, not one direction of
        // it. `RateExpression`'s evaluator already computes the third-body or
        // falloff factor before dividing the reverse direction by Kc, so
        // k_reverse = F(T, [M], P) · k_infinity / Kc — which is what Cantera
        // computes. Kc itself is untouched: a bare `M` or a `(+M)` never
        // enters the stoichiometry vector, and an explicitly written collider
        // cancels between the two sides, so the equilibrium constant is that
        // of the reaction without its third body, as it must be.
        let reversible = equation.reversible;
        match (kind, equation.has_collider) {
            (ReactionKind::Elementary | ReactionKind::Plog, true) => {
                return Err(MechanismError::InvalidReaction {
                    reaction: number,
                    detail: "elementary reaction contains a third-body marker".to_string(),
                })
            }
            (ReactionKind::ThirdBody | ReactionKind::Falloff, false) => {
                return Err(MechanismError::InvalidReaction {
                    reaction: number,
                    detail: "pressure-dependent reaction is missing M or (+M)".to_string(),
                })
            }
            _ => {}
        }
        // Mass-action orders follow the coefficients written on each SIDE of the
        // equation, not the net stoichiometry. `H + 2 O2 <=> HO2 + O2` is second
        // order in O2 even though O2's net coefficient is -1; deriving orders
        // from the net vector silently produced a second-order rate law with a
        // third-order pre-exponential, mis-scaling A by one concentration unit.
        let mut reactant_totals = BTreeMap::<String, f64>::new();
        for (name, coefficient) in equation.reactants {
            if !species_by_name.contains_key(name.as_str()) {
                return Err(MechanismError::UnknownReactionSpecies {
                    reaction: number,
                    species: name,
                });
            }
            *reactant_totals.entry(name).or_default() += coefficient;
        }
        let mut product_totals = BTreeMap::<String, f64>::new();
        for (name, coefficient) in equation.products {
            if !species_by_name.contains_key(name.as_str()) {
                return Err(MechanismError::UnknownReactionSpecies {
                    reaction: number,
                    species: name,
                });
            }
            *product_totals.entry(name).or_default() += coefficient;
        }
        let mut stoichiometry = BTreeMap::<String, f64>::new();
        for (name, coefficient) in &reactant_totals {
            *stoichiometry.entry(name.clone()).or_default() -= *coefficient;
        }
        for (name, coefficient) in &product_totals {
            *stoichiometry.entry(name.clone()).or_default() += *coefficient;
        }
        stoichiometry.retain(|_, coefficient| coefficient.abs() > 1e-14);
        if stoichiometry.is_empty() {
            return Err(MechanismError::InvalidReaction {
                reaction: number,
                detail: "reaction has no net stoichiometric change".to_string(),
            });
        }
        validate_balance(number, &stoichiometry, &species_by_name)?;

        let side_orders = |totals: &BTreeMap<String, f64>| {
            totals
                .iter()
                .map(|(name, coefficient)| OwnedOrder {
                    species: name.clone(),
                    phase: species_by_name[name.as_str()].phase,
                    order: *coefficient,
                })
                .collect::<Vec<_>>()
        };
        let mut orders = side_orders(&reactant_totals);
        if reaction.negative_orders && reaction.orders.is_empty() {
            return Err(MechanismError::InvalidReaction {
                reaction: number,
                detail: "negative-orders is declared without any orders to relax".to_string(),
            });
        }
        if !reaction.orders.is_empty() && (kind != ReactionKind::Elementary || reversible) {
            return Err(MechanismError::InvalidReaction {
                reaction: number,
                detail: "explicit orders are modelled only for irreversible elementary reactions"
                    .to_string(),
            });
        }
        apply_explicit_orders(
            number,
            &mut orders,
            &reaction.orders,
            reaction.negative_orders,
        )?;
        let reverse_orders = reversible.then(|| side_orders(&product_totals));
        let (equilibrium, validity_temperature_k) = if reversible {
            let mut min_temperature_k: f64 = 0.0;
            let mut max_temperature_k = f64::INFINITY;
            let mut terms = Vec::with_capacity(stoichiometry.len());
            for (name, coefficient) in &stoichiometry {
                let thermo = species_by_name[name.as_str()].thermo.ok_or_else(|| {
                    MechanismError::InvalidReaction {
                        reaction: number,
                        detail: format!(
                            "reversible reaction species '{name}' is missing NASA7 thermochemistry"
                        ),
                    }
                })?;
                min_temperature_k = min_temperature_k.max(thermo.min_temperature_k);
                max_temperature_k = max_temperature_k.min(thermo.max_temperature_k);
                terms.push(OwnedEquilibriumTerm {
                    species: name.clone(),
                    coefficient: *coefficient,
                    thermo,
                });
            }
            if min_temperature_k > max_temperature_k {
                return Err(MechanismError::InvalidReaction {
                    reaction: number,
                    detail: "reversible species have no shared NASA7 temperature range".to_string(),
                });
            }
            (
                terms,
                Some(Range {
                    min: min_temperature_k,
                    max: max_temperature_k,
                }),
            )
        } else {
            (Vec::new(), None)
        };
        let total_order: f64 = orders.iter().map(|order| order.order).sum();
        if kind != ReactionKind::Plog && !reaction.rate_constants.is_empty() {
            return Err(MechanismError::InvalidReaction {
                reaction: number,
                detail: "rate-constants requires type pressure-dependent-Arrhenius".to_string(),
            });
        }
        let collider = validate_collider(
            number,
            reaction.default_efficiency,
            reaction.efficiencies,
            &species_by_name,
        )?;
        let (rate, pressure_dependence) = match kind {
            ReactionKind::Elementary => {
                if collider.is_some() || reaction.troe.is_some() {
                    return Err(MechanismError::InvalidReaction {
                        reaction: number,
                        detail: "elementary reaction declares collider/falloff parameters"
                            .to_string(),
                    });
                }
                let raw_rate = reaction
                    .rate_constant
                    .as_ref()
                    .ok_or_else(|| missing_rate(number, "rate-constant"))?;
                (
                    normalize_rate(raw_rate, total_order, units, number)?,
                    OwnedPressureDependence::None,
                )
            }
            ReactionKind::ThirdBody => {
                let raw_rate = reaction
                    .rate_constant
                    .as_ref()
                    .ok_or_else(|| missing_rate(number, "rate-constant"))?;
                (
                    normalize_rate(raw_rate, total_order + 1.0, units, number)?,
                    OwnedPressureDependence::ThirdBody {
                        collider: collider.unwrap_or_else(default_collider),
                    },
                )
            }
            ReactionKind::Falloff => {
                let high = reaction
                    .high_p_rate_constant
                    .as_ref()
                    .ok_or_else(|| missing_rate(number, "high-P-rate-constant"))?;
                let low = reaction
                    .low_p_rate_constant
                    .as_ref()
                    .ok_or_else(|| missing_rate(number, "low-P-rate-constant"))?;
                let troe = reaction
                    .troe
                    .map(|parameters| validate_troe(number, parameters))
                    .transpose()?;
                let high = normalize_rate(high, total_order, units, number)?;
                let low = normalize_rate(low, total_order + 1.0, units, number)?;
                (
                    high,
                    OwnedPressureDependence::Falloff {
                        collider: collider.unwrap_or_else(default_collider),
                        low_pressure: low,
                        troe,
                    },
                )
            }
            ReactionKind::Plog => {
                if collider.is_some()
                    || reaction.troe.is_some()
                    || reaction.rate_constant.is_some()
                    || reaction.high_p_rate_constant.is_some()
                    || reaction.low_p_rate_constant.is_some()
                {
                    return Err(MechanismError::InvalidReaction {
                        reaction: number,
                        detail:
                            "pressure-dependent-Arrhenius reaction declares incompatible rate fields"
                                .to_string(),
                    });
                }
                if reaction.rate_constants.is_empty() {
                    return Err(missing_rate(number, "rate-constants"));
                }
                let mut rates = reaction
                    .rate_constants
                    .iter()
                    .map(|entry| {
                        Ok(PressureRate {
                            pressure_pa: parse_reaction_pressure(
                                &entry.pressure,
                                units.pressure_pa,
                                number,
                            )?,
                            arrhenius: normalize_rate(&entry.rate, total_order, units, number)?,
                        })
                    })
                    .collect::<Result<Vec<_>, MechanismError>>()?;
                rates.sort_by(|left, right| left.pressure_pa.total_cmp(&right.pressure_pa));
                if rates
                    .windows(2)
                    .all(|pair| pair[0].pressure_pa == pair[1].pressure_pa)
                {
                    return Err(MechanismError::InvalidReaction {
                        reaction: number,
                        detail:
                            "rate-constants requires at least two distinct interpolation pressures"
                                .to_string(),
                    });
                }
                (rates[0].arrhenius, OwnedPressureDependence::Plog { rates })
            }
        };

        let terms = stoichiometry
            .into_iter()
            .map(|(name, coefficient)| OwnedTerm {
                phase: species_by_name[name.as_str()].phase,
                species: name,
                coefficient,
            })
            .collect();
        reactions.push(OwnedReaction {
            id: format!("reaction-{number}"),
            equation: reaction.equation,
            stoichiometry: terms,
            orders,
            reverse_orders,
            rate,
            pressure_dependence,
            equilibrium,
            validity_temperature_k,
            phase: Phase::Gas,
        });
    }

    Ok(ParsedMechanism {
        name: if raw.description.trim().is_empty() {
            "runtime-mechanism".to_string()
        } else {
            raw.description
        },
        species,
        reactions,
        units,
    })
}

impl ParsedMechanism {
    /// Species names admitted by this validated mechanism, in document order.
    pub fn species_names(&self) -> impl ExactSizeIterator<Item = &str> {
        self.species.iter().map(|species| species.name.as_str())
    }

    /// Call one species by another name everywhere the mechanism uses it:
    /// the species list, every stoichiometric term, every order, every
    /// equilibrium term and every third-body efficiency. Returns how many
    /// places changed.
    ///
    /// A pack is written in the formulas its evaluation used — `CH4`,
    /// `H2O` — and the bench keeps its ledger by registry key — `methane`,
    /// `water`. The two have to agree before a network can read a vessel
    /// or write products into it, and the honest place to reconcile them
    /// is here, on the validated document, not by editing the pack text
    /// the tests and the provenance point at. The `equation` strings are
    /// left as written: they are what a learner reads.
    pub fn rename_species(&mut self, from: &str, to: &str) -> usize {
        let mut changed = 0usize;
        let mut rename = |name: &mut String| {
            if name == from {
                *name = to.to_string();
                changed += 1;
            }
        };
        for species in &mut self.species {
            rename(&mut species.name);
        }
        for reaction in &mut self.reactions {
            for term in &mut reaction.stoichiometry {
                rename(&mut term.species);
            }
            for order in &mut reaction.orders {
                rename(&mut order.species);
            }
            if let Some(orders) = &mut reaction.reverse_orders {
                for order in orders {
                    rename(&mut order.species);
                }
            }
            for term in &mut reaction.equilibrium {
                rename(&mut term.species);
            }
            match &mut reaction.pressure_dependence {
                OwnedPressureDependence::ThirdBody { collider }
                | OwnedPressureDependence::Falloff { collider, .. } => {
                    for (name, _) in &mut collider.efficiencies {
                        rename(name);
                    }
                }
                OwnedPressureDependence::None | OwnedPressureDependence::Plog { .. } => {}
            }
        }
        changed
    }

    pub fn summary(&self) -> MechanismSummary {
        let elements = self
            .species
            .iter()
            .flat_map(|species| species.composition.keys().cloned())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        MechanismSummary {
            name: self.name.clone(),
            species: self.species.len(),
            reactions: self.reactions.len(),
            elements,
            reaction_details: self
                .reactions
                .iter()
                .map(|reaction| MechanismReactionSummary {
                    id: reaction.id.clone(),
                    equation: reaction.equation.clone(),
                    total_order: reaction.orders.iter().map(|order| order.order).sum(),
                    pre_exponential: reaction.rate.pre_exponential,
                    temperature_exponent: reaction.rate.temperature_exponent,
                    activation_energy_j_per_mol: reaction.rate.activation_energy,
                    rate_model: match &reaction.pressure_dependence {
                        OwnedPressureDependence::None => "elementary",
                        OwnedPressureDependence::ThirdBody { .. } => "three_body",
                        OwnedPressureDependence::Falloff { troe: Some(_), .. } => "troe",
                        OwnedPressureDependence::Falloff { troe: None, .. } => "lindemann",
                        OwnedPressureDependence::Plog { .. } => "pressure_dependent_arrhenius",
                    }
                    .to_string(),
                    low_pressure_pre_exponential: match &reaction.pressure_dependence {
                        OwnedPressureDependence::Falloff { low_pressure, .. } => {
                            Some(low_pressure.pre_exponential)
                        }
                        _ => None,
                    },
                    pressure_points_pa: match &reaction.pressure_dependence {
                        OwnedPressureDependence::Plog { rates } => unique_pressures(rates),
                        _ => Vec::new(),
                    },
                    reversible: reaction.reverse_orders.is_some(),
                })
                .collect(),
        }
    }

    /// Lower this validated document into the runtime reaction-network IR.
    pub fn compile_in<'a>(&self, arena: &'a MechanismArena) -> ReactionNetwork<'a> {
        let provenance = arena
            .storage
            .alloc_str("runtime mechanism YAML; parameters supplied by the loaded document");
        let note = arena
            .storage
            .alloc_str("runtime mechanism validity, including shared thermochemistry range");
        let reactions = self.reactions.iter().map(|reaction| {
            let stoichiometry =
                arena
                    .storage
                    .alloc_slice_fill_iter(reaction.stoichiometry.iter().map(|term| {
                        StoichiometricTerm {
                            species: arena.storage.alloc_str(&term.species),
                            coefficient: term.coefficient,
                            phase: term.phase,
                        }
                    }));
            let orders = arena
                .storage
                .alloc_slice_fill_iter(reaction.orders.iter().map(|term| OrderTerm {
                    species: arena.storage.alloc_str(&term.species),
                    phase: Some(term.phase),
                    order: term.order,
                }));
            let reverse = reaction.reverse_orders.as_ref().map(|terms| {
                let orders = arena
                    .storage
                    .alloc_slice_fill_iter(terms.iter().map(|term| OrderTerm {
                        species: arena.storage.alloc_str(&term.species),
                        phase: Some(term.phase),
                        order: term.order,
                    }));
                RateExpression {
                    arrhenius: reaction.rate,
                    orders,
                }
            });
            let equilibrium = (!reaction.equilibrium.is_empty()).then(|| {
                let terms = arena
                    .storage
                    .alloc_slice_fill_iter(reaction.equilibrium.iter().map(|term| {
                        EquilibriumTerm {
                            species: arena.storage.alloc_str(&term.species),
                            coefficient: term.coefficient,
                            thermo: term.thermo,
                        }
                    }));
                IdealGasEquilibrium { terms }
            });
            let pressure_dependence = match &reaction.pressure_dependence {
                OwnedPressureDependence::None => None,
                OwnedPressureDependence::ThirdBody { collider } => {
                    Some(PressureDependence::ThirdBody {
                        collider: compile_collider(collider, arena),
                    })
                }
                OwnedPressureDependence::Falloff {
                    collider,
                    low_pressure,
                    troe,
                } => Some(PressureDependence::Falloff {
                    collider: compile_collider(collider, arena),
                    low_pressure: *low_pressure,
                    troe: *troe,
                }),
                OwnedPressureDependence::Plog { rates } => {
                    let rates = arena.storage.alloc_slice_copy(rates);
                    Some(PressureDependence::Plog { rates })
                }
            };
            KineticReaction {
                id: arena.storage.alloc_str(&reaction.id),
                equation: arena.storage.alloc_str(&reaction.equation),
                stoichiometry,
                locality: Locality::Bulk(reaction.phase),
                forward: RateExpression {
                    arrhenius: reaction.rate,
                    orders,
                },
                reverse,
                equilibrium,
                pressure_dependence,
                catalysts: &[],
                sites: &[] as &[SiteTerm<'_>],
                electrons: 0.0,
                validity: Validity {
                    temperature_k: reaction.validity_temperature_k,
                    pressure_pa: None,
                    note,
                },
                uncertainty: Uncertainty {
                    relative: None,
                    note: "uncertainty not declared by the loaded mechanism",
                },
                source_ids: &[],
                provenance,
            }
        });
        let reactions = arena.storage.alloc_slice_fill_iter(reactions);
        ReactionNetwork {
            id: arena.storage.alloc_str(&self.name),
            reactions,
        }
    }

    pub fn concentration_unit_mol_per_litre(&self) -> f64 {
        self.units.concentration_mol_per_litre
    }
}

#[cfg(test)]
mod tests;
