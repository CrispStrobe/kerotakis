//! Reaction-family IR record schema, condition gates, conflict ordering, and record linting.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::phrase::Phrase;

/// The confidence vocabulary of ROADMAP R5, carried per record. A family
/// is never presented as more certain than its curation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FamilyConfidence {
    /// A verified template with condition gates: the family claims every
    /// structurally matching substrate inside its gates.
    CuratedFamily,
    /// Only the exact substrates named in the record are claimed; the
    /// template exists for checking, not for generalisation.
    CuratedInstance,
    /// Direction or site only — no quantitative yield or rate claim.
    Qualitative,
}

/// A temperature window in kelvin. Either bound may be open.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct KelvinWindow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

impl KelvinWindow {
    pub fn admits(&self, t: f64) -> bool {
        self.min.is_none_or(|m| t >= m) && self.max.is_none_or(|m| t <= m)
    }
}

/// A pH window. Meaningful only where an aqueous solution is
/// characterised; a gate on pH in an uncharacterised vessel DECLINES
/// (with the reason) rather than assuming neutrality.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PhWindow {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
}

/// What medium the family needs around its substrates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediumGate {
    /// Characterised aqueous solution (the engine's, not a label).
    Aqueous,
    /// A single named organic solvent, water absent — the CAP-23 bench.
    OrganicSolvent { solvent: String },
    /// Water must be absent entirely (the Grignard teaching case:
    /// EXP-46's moisture-kills-the-reagent is a computed verdict here).
    Anhydrous,
    /// Dry solids and gases — the thermal bench.
    Dry,
    /// The family does not care.
    Any,
}

/// A catalyst requirement. Present-but-not-consumed, like
/// `CuratedReaction::catalyst` — but named per family, with the honest
/// distinction between "this species" and "this kind of surface".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatalystGate {
    Species {
        key: String,
    },
    /// Any of the named species satisfies the gate (nickel-class for
    /// EXP-46's couplings).
    AnyOf {
        keys: Vec<String>,
    },
}

/// Light requirement, for the photochemical families. The lamp state is
/// engine-owned (BRD-076's typed irradiation events); the gate merely
/// names what it needs.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct LightGate {
    /// Maximum wavelength (nm) that can drive the transformation; the
    /// gate admits any applied wavelength at or below it.
    pub max_wavelength_nm: f64,
}

/// The complete condition set. Every field is a *gate*: all present
/// gates must admit the vessel, and the first gate that declines names
/// itself in the [`Declined`] explanation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct GateSet {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub medium: Option<MediumGate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_k: Option<KelvinWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ph: Option<PhWindow>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalyst: Option<CatalystGate>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<LightGate>,
    /// Functional groups (by the `kerotakis-org` perception vocabulary)
    /// every mapped substrate must carry.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_groups: Vec<String>,
    /// Groups whose presence anywhere in the vessel forbids the family —
    /// the ORG-008 incompatibility idea, promoted into the IR.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden_groups: Vec<String>,
}

/// How the transformed matter behaves once the family fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutcomeModel {
    /// Runs to the limiting reagent — the honest default for the school
    /// preparations where equilibrium data is not curated.
    ToCompletion,
    /// An equilibrium constant with its provenance; the extent solver
    /// stops at K rather than at exhaustion.
    Equilibrium { log_k: f64, source: String },
    /// The family's time behaviour is owned by a registered kinetic law;
    /// firing the family means admitting that law, not reacting now.
    KineticLaw { kinetics_id: String },
}

/// A sourced second-order rate row for one substrate of a family:
/// `rate = k(T) [substrate][co-reactant]`, with `k(T)` from the cited
/// value at 298.15 K and an Arrhenius activation energy. Where a row
/// exists for a matched substrate it replaces the family's temperature
/// gate: the family runs when the integrated second-order law brings the
/// limiting reagent to half conversion within [`RATE_ROW_WINDOW_S`] at the
/// vessel's temperature and concentrations, and declines (naming the
/// computed time) when it would not. Substrates without a row keep the
/// temperature gate unchanged. A new ester is a data row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateRow {
    /// Registry key of the substrate this row is measured for.
    pub substrate: String,
    /// Second-order rate constant at 298.15 K, L mol⁻¹ s⁻¹.
    pub k_298_l_per_mol_s: f64,
    /// Arrhenius activation energy, kJ/mol.
    pub ea_kj_per_mol: f64,
    /// Primary source of both numbers.
    pub source: String,
}

/// The half-life within which a rate row lets the family fire as
/// `to_completion` in one bench step: half an hour, a lesson's timescale.
/// The time course itself is not resolved — the record says so in its
/// refusal domain. Editorial, and named here so the decline can quote it.
pub const RATE_ROW_WINDOW_S: f64 = 1800.0;

impl RateRow {
    /// `k(T)` by Arrhenius from the 298.15 K value.
    pub fn k_at(&self, kelvin: f64) -> f64 {
        const R: f64 = 8.314_462_618e-3; // kJ mol⁻¹ K⁻¹
        self.k_298_l_per_mol_s * (-(self.ea_kj_per_mol / R) * (1.0 / kelvin - 1.0 / 298.15)).exp()
    }

    /// Seconds for the integrated second-order law
    /// `ln(b(a−x)/(a(b−x))) = k(a−b)t`, a ≤ b in mol/L, to reach x = a/2:
    /// the half-life of the limiting reagent.
    pub fn seconds_to_half(&self, kelvin: f64, a: f64, b: f64) -> f64 {
        let (a, b) = if a <= b { (a, b) } else { (b, a) };
        let k = self.k_at(kelvin);
        if !(a > 0.0 && k > 0.0) {
            return f64::INFINITY;
        }
        let x = 0.5 * a;
        if (b - a) / b < 1e-6 {
            // Equal concentrations: 1/(a−x) − 1/a = kt.
            return (1.0 / (a - x) - 1.0 / a) / k;
        }
        ((b * (a - x)) / (a * (b - x))).ln() / (k * (a - b))
    }
}

/// A versioned, audited reaction family.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FamilyRecord {
    /// Stable identifier; never re-bound (the CAP/OPT/EXP law).
    pub id: String,
    pub version: u32,
    /// The atom-mapped transformation, in the SMIRKS dialect the
    /// structure oracle accepts. For `CuratedInstance` records this may
    /// be accompanied by the exact substrate list below.
    pub smirks: String,
    /// Exact substrates claimed (registry keys). Required for
    /// `CuratedInstance`; optional exemplars for `CuratedFamily`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub substrates: Vec<String>,
    /// Non-structural co-reactants and products by registry key with
    /// stoichiometric coefficients — the bridge into the conserved
    /// ledger for species the structural layer does not model (ions,
    /// water, the NaOAc ledger bridge the esterification tests state).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ledger_reactants: BTreeMap<String, f64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub ledger_products: BTreeMap<String, f64>,
    pub gates: GateSet,
    /// Deterministic conflict order: higher fires first. Ties break by
    /// gate specificity, then id — see [`conflict_order`].
    #[serde(default)]
    pub priority: i32,
    pub outcome: OutcomeModel,
    /// Sourced per-substrate rate rows; see [`RateRow`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rate_rows: Vec<RateRow>,
    pub confidence: FamilyConfidence,
    /// Primary-literature or editorial provenance; the lint refuses an
    /// empty one, exactly as the codex refuses an empty `fails_at`.
    pub provenance: String,
    /// Where the family STOPS being claimed, in words. Shown when the
    /// family declines an almost-matching ask; the lint refuses records
    /// without one, because a rule without a boundary is presented as
    /// truth.
    pub refusal_domain: String,
}

/// Why a family fired: every clause a learner could check.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Fired {
    pub family: String,
    pub version: u32,
    /// The gates that were consulted and admitted, in order.
    pub gates_passed: Vec<String>,
    pub confidence: FamilyConfidence,
}

/// Why a family declined. `gate` names the first refusing gate; `reason`
/// is the sentence. A structural non-match is not a decline — a family
/// whose pattern does not match was never asked.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Declined {
    pub family: String,
    pub version: u32,
    pub gate: String,
    /// Legacy English rendering of the gate's structured explanation.
    pub reason: String,
    /// …unless it has a hole in it, in which case the recipe is here and
    /// a by-value lookup could never have reached it (I18N-10). The same
    /// `Option<Phrase>` beside a finished sentence that `Inert.why` and
    /// `NotYetModeled.what` carry, for the same reason and with the same
    /// meaning: `None` is the honest by-value state.
    ///
    /// Boxed because `Declined` travels as the `Err` of `check_gates`,
    /// and a `Phrase` inline takes that variant past clippy's 128-byte
    /// `result_large_err` floor — every gate that ADMITS would pay for
    /// the one that does not.
    pub detail: Option<Box<Phrase>>,
}

/// Deterministic conflict order over candidate families whose structure
/// and gates both admit the same vessel: priority descending, then more
/// total gates first (the more specific rule wins, the way `NH4` is
/// matched before the acetate signature in `derived.rs`), then id
/// ascending. Total, reproducible, and independent of record file order.
pub fn conflict_order(a: &FamilyRecord, b: &FamilyRecord) -> std::cmp::Ordering {
    b.priority
        .cmp(&a.priority)
        .then_with(|| gate_count(&b.gates).cmp(&gate_count(&a.gates)))
        .then_with(|| a.id.cmp(&b.id))
}

fn gate_count(g: &GateSet) -> usize {
    g.medium.is_some() as usize
        + g.temperature_k.is_some() as usize
        + g.ph.is_some() as usize
        + g.catalyst.is_some() as usize
        + g.light.is_some() as usize
        + g.required_groups.len()
        + g.forbidden_groups.len()
}

/// Structural services the IR needs, implemented outside this crate.
/// `kerotakis-org` provides the chematic-backed implementation today;
/// BRD-022's engine replaces it behind the same seam.
pub trait StructureOracle {
    /// Functional groups present on a species (by registry key), in the
    /// perception vocabulary `GateSet` gates on. `None` when the species
    /// has no modelled structure — which is an honest DECLINE for any
    /// family gating on groups, never a silent pass.
    fn groups_of(&self, species_key: &str) -> Option<Vec<String>>;
    /// Whether the family's mapped pattern matches the given substrates,
    /// and if so, the product species (by registry key where nameable).
    /// An unnameable product is an error by the honesty rule: the pool
    /// of the nameable is the boundary, exactly as in the thermal pool.
    ///
    /// The error is a [`Phrase`], not a `String` (I18N-10): it reaches a
    /// reader as a `NotYetModeled` refusal, and a finished English
    /// sentence crossing this trait boundary is one no catalogue can
    /// ever translate. Its KEY is also what the router switches the
    /// refusal's cause on, so a reworded sentence no longer silently
    /// reclassifies the event — which is what `why.contains("cannot
    /// name")` did here until this signature changed.
    fn apply(
        &self,
        record: &FamilyRecord,
        substrate_keys: &[&str],
    ) -> Result<Option<Vec<String>>, Phrase>;
}

/// The record lint (BRD-020 acceptance): every family must conserve
/// atoms and charge across its ledger sides, carry provenance and a
/// refusal domain, and declare substrates when it claims only instances.
pub fn lint_record(record: &FamilyRecord) -> Vec<String> {
    let mut problems = Vec::new();
    if record.provenance.trim().is_empty() {
        problems.push(format!("{}: empty provenance", record.id));
    }
    if record.refusal_domain.trim().is_empty() {
        problems.push(format!(
            "{}: empty refusal_domain — a rule without a boundary is presented as truth",
            record.id
        ));
    }
    if record.confidence == FamilyConfidence::CuratedInstance && record.substrates.is_empty() {
        problems.push(format!(
            "{}: curated_instance claims exact substrates but names none",
            record.id
        ));
    }
    if record.smirks.trim().is_empty() && record.ledger_reactants.is_empty() {
        problems.push(format!(
            "{}: neither a mapped transformation nor ledger stoichiometry — the record does nothing",
            record.id
        ));
    }
    for row in &record.rate_rows {
        if !(row.k_298_l_per_mol_s.is_finite() && row.k_298_l_per_mol_s > 0.0) {
            problems.push(format!(
                "{}: rate row for {} needs a positive k",
                record.id, row.substrate
            ));
        }
        if !(row.ea_kj_per_mol.is_finite() && row.ea_kj_per_mol >= 0.0) {
            problems.push(format!(
                "{}: rate row for {} needs a finite Ea",
                record.id, row.substrate
            ));
        }
        if row.source.trim().is_empty() {
            problems.push(format!(
                "{}: rate row for {} has no source",
                record.id, row.substrate
            ));
        }
    }
    // Element/charge conservation over the ledger sides, where both are
    // expressed in registry keys with parsable formulas, is enforced by
    // the caller with the registry in hand (`lint_ledger_balance`); this
    // function checks what needs no registry.
    problems
}
