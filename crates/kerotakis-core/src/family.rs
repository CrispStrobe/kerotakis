//! BRD-020: the reaction-family intermediate representation.
//!
//! One audited rule applies a known transformation to structurally
//! matching substrates — without becoming an arbitrary predictor. The
//! tree already holds three partial answers, each grown ad hoc:
//!
//! * `curated.rs` — exact species pairs, with three bolted-on gates
//!   (`solvent`, `min_temp_k`, `catalyst`) added one experiment at a time;
//! * `kerotakis-org::templates` — SMIRKS transformations with their own
//!   `TemplateConditions`, reachable only through the `react` verb;
//! * `kinetics.rs` — rate laws with a third, separate catalyst notion.
//!
//! This module is the one vocabulary those grow toward: a versioned
//! record carrying the mapped transformation, the complete gate set, a
//! deterministic conflict order, the outcome model, provenance, and —
//! load-bearing, per the honesty rule — the requirement that a family
//! says *why it fired or declined* in words a learner can check.
//!
//! Structural matching is deliberately behind a trait. Today it is
//! implemented over `chematic` in `kerotakis-org`; BRD-022's selected
//! engine (Indigo or RDKit) replaces the implementation without touching
//! a single record, which is the point of an IR.
//!
//! What this deliberately is not (BRD-020's out-of-scope list): reaction
//! planning, retrosynthesis, learned outcome prediction, or rule mining.
//! Every record is authored, sourced, and linted.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ops::{Event, NotModelledCause};
use crate::phrase::{Phrase, Slot};
use crate::solve::{Applicability, CapabilityReport, Equilibrator, SolveError, SolverRouteKind};
use crate::species::{self, Phase, SpeciesId};
use crate::units::Moles;
use crate::vessel::Vessel;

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

// ── The router ──────────────────────────────────────────────────────
//
// BRD-020's open question was WHERE family matching sits. Decided
// 2026-09-05: immediately after the exact curated pairs and before every
// general engine (see `kerotakis-stack`). The bench has already screened
// the operator for safety and resolved every species name at parse time
// when a solver first sees the vessel, so this position is the IR's
// "after safety and identity resolution, before the honesty fallback".
// Curated rows answer first because an exact pair is the more specific
// claim; a family is asked only about structures the registry curated,
// and only once its gates admit the vessel.

const TRACE: f64 = 1e-12;

/// Free hydroxide, as the aqueous tail MEASURES it. After a solve the tail
/// does not keep a strong base as a portion: it writes back `Na+` and
/// persists the hydroxide it found in the species distribution as
/// [`Vessel::free_hydroxide`]. A record whose substrate is hydroxide names
/// this key and the router backs it with that measurement.
///
/// Not with the charge. The first version of this key read
/// `solute_charge > 0` as free base, and net charge is free base only in a
/// vessel of strong electrolytes: a bicarbonate solution carries its charge
/// excess as carbonate alkalinity and a beaker handed a bare cation carries
/// it as nothing at all — both would have opened a hydroxide gate on a
/// vessel nobody added a base to. The tail measures; the router reads.
pub const FREE_HYDROXIDE: &str = "OH-";
/// Free protons, symmetric with [`FREE_HYDROXIDE`] and measured the same
/// way ([`Vessel::free_proton`]). This is the acidity that is LOOSE, not the
/// titratable total `displacement::unspent_acidity` keeps for the
/// neutralisation extent: a beaker of vinegar holds two hundred times
/// fewer free protons than its titratable total suggests, and a catalyst
/// gate that read the total would call it sulfuric acid.
pub const FREE_PROTON: &str = "H+";

/// The free-proton concentration at which an acid-catalysed family counts
/// its catalyst as present: 1e-3 mol/L, pH 3. A concentration rather than
/// an amount, so the gate says the same thing about a drop of sulfuric acid
/// in a test tube and in a beaker.
pub const CATALYTIC_ACIDITY_MOL_PER_L: f64 = 1e-3;

/// How much of `key` the vessel holds for the router's purposes: portions,
/// and the measured free ions for the two virtual keys. Analytical acid/base
/// equivalents are inventory coordinates, not additional free ions.
fn amount_of(vessel: &Vessel, key: &str) -> f64 {
    let portions = vessel.moles_of(&SpeciesId::new(key)).0;
    // The bench clears SolutionInfo before dispatch, but intentionally retains
    // its free-ion measurements for the family gates ahead of the aqueous tail.
    let measured =
        vessel.solution.is_some() || vessel.free_hydroxide > 0.0 || vessel.free_proton > 0.0;
    match key {
        FREE_HYDROXIDE if measured => vessel.free_hydroxide,
        FREE_PROTON if measured => vessel.free_proton,
        _ => portions,
    }
}

fn is_virtual(key: &str) -> bool {
    key == FREE_HYDROXIDE || key == FREE_PROTON
}

/// A family pack: `[[family]]` tables in TOML, every record linted on
/// load. A pack with one bad record is refused whole — a lint that let
/// the good records through would ship the bad one beside them.
pub fn load_records(toml_text: &str) -> Result<Vec<FamilyRecord>, String> {
    #[derive(Deserialize)]
    struct Pack {
        #[serde(default)]
        family: Vec<FamilyRecord>,
    }
    let pack: Pack =
        toml::from_str(toml_text).map_err(|e| format!("family pack does not parse: {e}"))?;
    let problems: Vec<String> = pack.family.iter().flat_map(lint_record).collect();
    if !problems.is_empty() {
        return Err(problems.join("; "));
    }
    Ok(pack.family)
}

/// How many mapped reactant molecules the SMIRKS names: top-level `.`
/// separators on its left-hand side, plus one. Zero for a ledger-only
/// record (empty SMIRKS), which fires on its ledger stoichiometry alone.
pub fn reactant_slots(smirks: &str) -> usize {
    let lhs = smirks.split(">>").next().unwrap_or("").trim();
    if lhs.is_empty() {
        return 0;
    }
    let mut depth = 0i32;
    let mut dots = 0usize;
    for ch in lhs.chars() {
        match ch {
            '[' => depth += 1,
            ']' => depth -= 1,
            '.' if depth == 0 => dots += 1,
            _ => {}
        }
    }
    dots + 1
}

/// One structural match of a record against a vessel: the substrates it
/// would consume (registry keys, coefficient one each) and the products
/// the oracle named for them.
#[derive(Debug, Clone)]
struct Matched {
    substrates: Vec<String>,
    products: Vec<String>,
}

/// What asking one record about a vessel came to, structurally.
enum MatchOutcome {
    Matched(Matched),
    NoMatch,
    /// The pattern matched but the oracle could not carry the products
    /// into the registry — a structure nobody curated, or a template that
    /// failed its own conservation check. The substrates are kept so the
    /// gates can still be asked: an unnameable product matters only where
    /// the family would actually fire.
    Refused {
        substrates: Vec<String>,
        why: Phrase,
    },
}

/// The key an oracle uses when the structure it made has no registry
/// name — the one refusal the router files as a REGISTRY gap rather than
/// a model boundary. Named here, beside the switch that reads it, so the
/// two cannot drift: an oracle lives in another crate.
pub const UNNAMEABLE_PRODUCT: &str = "not-modeled.unnameable-product";

/// A family whose structure matched and whose gates all admitted, with
/// the extent its outcome model allows.
#[derive(Debug, Clone)]
pub struct Ready {
    pub family: String,
    pub version: u32,
    pub gates_passed: Vec<String>,
    pub confidence: FamilyConfidence,
    pub substrates: Vec<String>,
    pub products: Vec<String>,
    /// Signed, in moles of the record as written. Negative runs the
    /// record toward its reactants — an equilibrium met from the product
    /// side.
    pub extent: f64,
}

/// What the router finds in a vessel, without touching it.
#[derive(Debug, Default)]
pub struct Evaluation {
    /// In conflict order.
    pub ready: Vec<Ready>,
    /// Structural matches a gate refused, each naming the gate.
    pub declined: Vec<Declined>,
    /// Structural matches whose gates admit but whose products the oracle
    /// could not carry into the registry — a product nobody curated, or a
    /// template that failed its own conservation check. Spoken as typed
    /// refusals, never dropped; the same match behind a refusing gate is
    /// a quiet decline instead.
    pub refused: Vec<Phrase>,
}

/// The reaction-family equilibrator: audited records, matched through a
/// structural oracle, gated, and applied to the vessel ledger.
pub struct FamilyRouter<O: StructureOracle> {
    oracle: O,
    records: Vec<FamilyRecord>,
}

impl<O: StructureOracle> FamilyRouter<O> {
    pub fn new(oracle: O, mut records: Vec<FamilyRecord>) -> Self {
        records.sort_by(conflict_order);
        FamilyRouter { oracle, records }
    }

    pub fn records(&self) -> &[FamilyRecord] {
        &self.records
    }

    /// Species in the vessel the oracle can see the structure of, in a
    /// fixed order. A species without a curated structure is never a
    /// candidate: a family asked about it has not matched — it was
    /// never asked.
    fn candidates(&self, vessel: &Vessel) -> Vec<String> {
        let mut keys: Vec<String> = vessel
            .contents
            .iter()
            .filter(|p| p.moles.0 > TRACE)
            .map(|p| p.species.0.clone())
            .chain(
                // The measured hydroxide: a candidate exactly when the tail
                // found free base in its last solve.
                (vessel.free_hydroxide > TRACE).then(|| FREE_HYDROXIDE.to_string()),
            )
            .filter(|k| self.oracle.groups_of(k).is_some())
            .collect();
        keys.sort();
        keys.dedup();
        keys
    }

    /// The first candidate tuple the record's pattern matches cleanly, in
    /// a fixed order — so the same vessel always yields the same match
    /// regardless of pouring order. Two-slot templates try ordered pairs
    /// of DISTINCT species; a record needing three mapped reactants is
    /// not asked here (none exists yet, and the IR says such a record
    /// should say which slot is which). A tuple whose products the oracle
    /// cannot name does not end the search — another pair in the same
    /// vessel may match cleanly — but is remembered and reported if
    /// nothing does.
    fn find_match(&self, record: &FamilyRecord, candidates: &[String]) -> MatchOutcome {
        let tuples: Vec<Vec<&str>> = match reactant_slots(&record.smirks) {
            0 => {
                return MatchOutcome::Matched(Matched {
                    substrates: Vec::new(),
                    products: Vec::new(),
                })
            }
            1 => candidates.iter().map(|k| vec![k.as_str()]).collect(),
            2 => {
                let mut pairs = Vec::new();
                for a in candidates {
                    for b in candidates {
                        if a != b {
                            pairs.push(vec![a.as_str(), b.as_str()]);
                        }
                    }
                }
                pairs
            }
            _ => return MatchOutcome::NoMatch,
        };
        let mut refused = None;
        for keys in tuples {
            // Structural group requirements are part of the match, not just
            // operating conditions. For example, a carboxylic OH must not
            // masquerade as an alcohol and produce an esterification warning
            // in an acid-only vessel before its temperature gate is checked.
            let groups: Vec<_> = keys
                .iter()
                .filter_map(|key| self.oracle.groups_of(key))
                .flatten()
                .collect();
            if record
                .gates
                .required_groups
                .iter()
                .any(|group| !groups.contains(group))
            {
                continue;
            }
            match self.oracle.apply(record, &keys) {
                Ok(Some(products)) => {
                    return MatchOutcome::Matched(Matched {
                        substrates: keys.iter().map(|k| k.to_string()).collect(),
                        products,
                    })
                }
                Ok(None) => {}
                Err(why) => {
                    if refused.is_none() {
                        refused = Some(MatchOutcome::Refused {
                            substrates: keys.iter().map(|k| k.to_string()).collect(),
                            why,
                        });
                    }
                }
            }
        }
        refused.unwrap_or(MatchOutcome::NoMatch)
    }

    /// Every gate in order; the first refusing gate names itself.
    fn check_gates(
        &self,
        record: &FamilyRecord,
        vessel: &Vessel,
        substrates: &[String],
    ) -> Result<Vec<String>, Declined> {
        let g = &record.gates;
        let declined = |gate: &str, reason: Phrase| Declined {
            detail: Some(Box::new(reason.clone())),
            family: record.id.clone(),
            version: record.version,
            gate: gate.to_string(),
            reason: reason.render(crate::i18n::Locale::EN),
        };
        let mut passed = Vec::new();
        if let Some(medium) = &g.medium {
            medium_admits(medium, vessel).map_err(|why| declined("medium", why))?;
            passed.push("medium".to_string());
        }
        // A rate row speaks only when time passes: on an operation with no
        // elapsed time (an addition, a pour, a named reaction request) the
        // second-order law has had no seconds to run, so the family keeps
        // its temperature gate there and the row decides on `wait`.
        let rate_row = record
            .rate_rows
            .iter()
            .find(|r| substrates.contains(&r.substrate))
            .filter(|_| !vessel.zero_time_dose);
        if let Some(row) = rate_row {
            // A sourced rate replaces the temperature gate for this substrate.
            let kelvin = vessel.temperature.0;
            let litres = vessel.liquid_volume().0;
            // Hydroxide enters the rate law as the certified strong-base
            // reserve, never the instantaneous free OH- of a measurement: a
            // buffer, a weak base or the acetate a finished hydrolysis left
            // behind holds free OH- that the reaction itself would
            // regenerate, and the rate row is measured for caustic soda.
            // The same reserve the named saponification spends
            // (`named_alkaline`); a pool it cannot certify gives none.
            let conc: Vec<f64> = substrates
                .iter()
                .map(|k| {
                    let n = if *k == FREE_HYDROXIDE {
                        crate::named_alkaline::strong_base_reserve(vessel)
                    } else {
                        amount_of(vessel, k)
                    };
                    if litres > 0.0 && n > crate::OBSERVABLE_MOLES {
                        n / litres
                    } else {
                        0.0
                    }
                })
                .collect();
            let a = conc.iter().cloned().fold(f64::INFINITY, f64::min);
            let b = conc.iter().cloned().fold(0.0, f64::max);
            let seconds = if conc.len() >= 2 {
                row.seconds_to_half(kelvin, a, b)
            } else {
                f64::INFINITY
            };
            if seconds.is_nan() || seconds > RATE_ROW_WINDOW_S {
                return Err(declined(
                    "temperature_k",
                    Phrase::new(
                        "family-gate.rate-row-too-slow",
                        "at {actual} K the sourced rate for {species} gives a half-life of {seconds} s here, longer than the {window} s this family runs within",
                        vec![
                            ("actual".into(), Slot::number(format!("{kelvin:.1}"))),
                            ("species".into(), Slot::term("family-species", row.substrate.clone())),
                            (
                                "seconds".into(),
                                Slot::number(if seconds.is_finite() {
                                    format!("{seconds:.0}")
                                } else {
                                    "∞".to_string()
                                }),
                            ),
                            ("window".into(), Slot::number(format!("{RATE_ROW_WINDOW_S:.0}"))),
                        ],
                    ),
                ));
            }
            passed.push("temperature_k".to_string());
        } else if let Some(w) = &g.temperature_k {
            if !w.admits(vessel.temperature.0) {
                return Err(declined(
                    "temperature_k",
                    Phrase::new(
                        "family-gate.temperature",
                        "the vessel stands at {actual} K and the family needs {window} K",
                        vec![
                            (
                                "actual".into(),
                                Slot::number(format!("{:.1}", vessel.temperature.0)),
                            ),
                            ("window".into(), Slot::phrase(describe_window(w.min, w.max))),
                        ],
                    ),
                ));
            }
            passed.push("temperature_k".to_string());
        }
        if let Some(w) = &g.ph {
            match vessel.solution.as_ref().map(|s| s.ph) {
                None => {
                    return Err(declined(
                        "ph",
                        Phrase::bare(
                            "family-gate.ph-uncharacterised",
                            "no characterised aqueous solution to read a pH from — the gate declines rather than assuming neutrality",
                        ),
                    ))
                }
                Some(ph) => {
                    if !(w.min.is_none_or(|m| ph >= m) && w.max.is_none_or(|m| ph <= m)) {
                        return Err(declined(
                            "ph",
                            Phrase::new(
                                "family-gate.ph-outside",
                                "pH {actual} is outside {window}",
                                vec![
                                    ("actual".into(), Slot::number(format!("{ph:.2}"))),
                                    ("window".into(), Slot::phrase(describe_window(w.min, w.max))),
                                ],
                            ),
                        ));
                    }
                }
            }
            passed.push("ph".to_string());
        }
        if let Some(c) = &g.catalyst {
            // A species is present by amount; free acidity is present by
            // concentration, so the gate does not depend on the beaker.
            let present = |key: &str| {
                if key == FREE_PROTON {
                    let litres = vessel.liquid_volume().0;
                    litres > 0.0 && amount_of(vessel, key) / litres >= CATALYTIC_ACIDITY_MOL_PER_L
                } else {
                    amount_of(vessel, key) > TRACE
                }
            };
            let (ok, wanted) = match c {
                CatalystGate::Species { key } => {
                    (present(key), Slot::term("family-species", key.clone()))
                }
                CatalystGate::AnyOf { keys } => {
                    (keys.iter().any(|k| present(k)), catalyst_alternatives(keys))
                }
            };
            if !ok {
                return Err(declined(
                    "catalyst",
                    Phrase::new(
                        "family-gate.catalyst-missing",
                        "no {wanted} in the vessel — the family needs its catalyst present",
                        vec![("wanted".into(), wanted)],
                    ),
                ));
            }
            passed.push("catalyst".to_string());
        }
        if g.light.is_some() {
            return Err(declined(
                "light",
                Phrase::bare(
                    "family-gate.light-unreadable",
                    "irradiation reaches the bench as a typed event, not as a state the vessel keeps (BRD-076); a light gate cannot yet be read, so it declines",
                ),
            ));
        }
        if !g.required_groups.is_empty() {
            let mut seen: Vec<String> = Vec::new();
            for key in substrates {
                match self.oracle.groups_of(key) {
                    Some(groups) => seen.extend(groups),
                    None => {
                        return Err(declined(
                            "required_groups",
                            Phrase::new(
                                "family-gate.structure-missing",
                                "{species} has no curated structure, so its groups cannot be seen",
                                vec![("species".into(), Slot::term("family-species", key.clone()))],
                            ),
                        ))
                    }
                }
            }
            if let Some(missing) = g.required_groups.iter().find(|r| !seen.contains(r)) {
                return Err(declined(
                    "required_groups",
                    Phrase::new(
                        "family-gate.required-group-missing",
                        "no substrate carries a {group} group",
                        vec![("group".into(), Slot::term("family-group", missing.clone()))],
                    ),
                ));
            }
            passed.push("required_groups".to_string());
        }
        if !g.forbidden_groups.is_empty() {
            for p in vessel.contents.iter().filter(|p| p.moles.0 > TRACE) {
                if let Some(groups) = self.oracle.groups_of(&p.species.0) {
                    if let Some(f) = g.forbidden_groups.iter().find(|f| groups.contains(f)) {
                        return Err(declined(
                            "forbidden_groups",
                            Phrase::new(
                                "family-gate.forbidden-group-present",
                                "{species} carries a {group} group, which this family refuses to run beside",
                                vec![
                                    ("species".into(), Slot::term("family-species", p.species.0.clone())),
                                    ("group".into(), Slot::term("family-group", f.clone())),
                                ],
                            ),
                        ));
                    }
                }
            }
            passed.push("forbidden_groups".to_string());
        }
        Ok(passed)
    }

    /// Look, without touching.
    pub fn evaluate(&self, vessel: &Vessel) -> Evaluation {
        let mut out = Evaluation::default();
        let candidates = self.candidates(vessel);
        for record in &self.records {
            let matched = match self.find_match(record, &candidates) {
                MatchOutcome::Matched(m) => m,
                MatchOutcome::NoMatch => continue,
                // Citric acid beside a sugar's alcohol group matches the
                // esterification pattern in every glass of lemonade; the
                // ester nobody curated is worth a word only where the
                // family would actually run. Cold and uncatalysed, it
                // declines at its gate like any other match.
                MatchOutcome::Refused { substrates, why } => {
                    match self.check_gates(record, vessel, &substrates) {
                        Ok(_) => out.refused.push(why),
                        Err(d) => out.declined.push(d),
                    }
                    continue;
                }
            };
            let gates = match self.check_gates(record, vessel, &matched.substrates) {
                Ok(g) => g,
                Err(d) => {
                    out.declined.push(d);
                    continue;
                }
            };
            let (reactants, products) = sides(record, &matched);
            match solve_extent(record, vessel, &reactants, &products) {
                Ok(x) if x.abs() > TRACE => out.ready.push(Ready {
                    family: record.id.clone(),
                    version: record.version,
                    gates_passed: gates,
                    confidence: record.confidence,
                    substrates: matched.substrates,
                    products: matched.products,
                    extent: x,
                }),
                Ok(_) => {}
                Err(why) => out.declined.push(Declined {
                    family: record.id.clone(),
                    version: record.version,
                    gate: "outcome".to_string(),
                    reason: why.render(crate::i18n::Locale::EN),
                    detail: Some(Box::new(why)),
                }),
            }
        }
        out
    }
}

fn medium_admits(medium: &MediumGate, vessel: &Vessel) -> Result<(), Phrase> {
    let liquid = |p: &crate::vessel::Portion| {
        matches!(p.phase, Phase::Liquid | Phase::Aqueous) && p.moles.0 > TRACE
    };
    let water_liquid = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && liquid(p));
    let any_liquid = vessel.contents.iter().any(liquid);
    match medium {
        MediumGate::Any => Ok(()),
        MediumGate::Aqueous => {
            let watery = water_liquid && crate::nonaqueous::aqueous_model_admits(vessel);
            // A cached solution describes an earlier question; it cannot
            // override the current liquid inventory's medium admission.
            if watery {
                Ok(())
            } else {
                Err(Phrase::bare(
                    "family-gate.medium-water",
                    "the family runs in water, and this vessel holds no water-majority liquid",
                ))
            }
        }
        MediumGate::OrganicSolvent { solvent } => {
            match crate::nonaqueous::single_organic_solvent(vessel) {
                Some(s) if s == solvent => Ok(()),
                Some(s) => Err(Phrase::new(
                    "family-gate.medium-other-solvent",
                    "the liquid is {actual}, and the family runs in {wanted}",
                    vec![
                        ("actual".into(), Slot::term("family-species", s.to_string())),
                        (
                            "wanted".into(),
                            Slot::term("family-species", solvent.clone()),
                        ),
                    ],
                )),
                None => Err(Phrase::new(
                    "family-gate.medium-no-solvent",
                    "no single water-free {wanted} phase to run in",
                    vec![(
                        "wanted".into(),
                        Slot::term("family-species", solvent.clone()),
                    )],
                )),
            }
        }
        MediumGate::Anhydrous => {
            if vessel.moles_of(&SpeciesId::new("water")).0 > TRACE {
                Err(Phrase::bare(
                    "family-gate.medium-water-present",
                    "water is present, and this family needs it absent",
                ))
            } else {
                Ok(())
            }
        }
        MediumGate::Dry => {
            if any_liquid {
                Err(Phrase::bare(
                    "family-gate.medium-liquid-present",
                    "a liquid is present, and this family runs between dry solids and gases",
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn describe_window(min: Option<f64>, max: Option<f64>) -> Phrase {
    match (min, max) {
        (Some(a), Some(b)) => Phrase::new(
            "family-gate.window-between",
            "between {min} and {max}",
            vec![
                ("min".into(), Slot::number(format!("{a:.1}"))),
                ("max".into(), Slot::number(format!("{b:.1}"))),
            ],
        ),
        (Some(a), None) => Phrase::new(
            "family-gate.window-min",
            "at least {min}",
            vec![("min".into(), Slot::number(format!("{a:.1}")))],
        ),
        (None, Some(b)) => Phrase::new(
            "family-gate.window-max",
            "at most {max}",
            vec![("max".into(), Slot::number(format!("{b:.1}")))],
        ),
        (None, None) => Phrase::bare("family-gate.window-any", "any"),
    }
}

fn catalyst_alternatives(keys: &[String]) -> Slot {
    let mut choices = keys.iter().rev();
    let Some(last) = choices.next() else {
        return Slot::text("");
    };
    choices.fold(Slot::term("family-species", last.clone()), |rest, first| {
        Slot::phrase(Phrase::new(
            "family-gate.alternative",
            "{first} or {rest}",
            vec![
                ("first".into(), Slot::term("family-species", first.clone())),
                ("rest".into(), rest),
            ],
        ))
    })
}

/// One side of a record as (registry key, coefficient) pairs.
type Side = Vec<(String, f64)>;

/// The two sides of a matched record: the structural substrates and
/// products at one each, then the ledger bridge for the species the
/// structural layer does not model.
fn sides(record: &FamilyRecord, m: &Matched) -> (Side, Side) {
    let mut reactants: Side = m.substrates.iter().map(|k| (k.clone(), 1.0)).collect();
    reactants.extend(record.ledger_reactants.iter().map(|(k, c)| (k.clone(), *c)));
    let mut products: Side = m.products.iter().map(|k| (k.clone(), 1.0)).collect();
    products.extend(record.ledger_products.iter().map(|(k, c)| (k.clone(), *c)));
    (reactants, products)
}

/// The extent the outcome model allows, signed. `ToCompletion` runs to
/// the limiting reagent. `Equilibrium` finds the extent at which the
/// mole-basis quotient meets K — valid where the stoichiometric sums
/// match so the volume cancels, which the record is checked for — and
/// may be negative when the mixture already stands past K.
fn solve_extent(
    record: &FamilyRecord,
    vessel: &Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> Result<f64, Phrase> {
    outcome_extent(&record.outcome, vessel, reactants, products)
}

/// Compute a signed reaction extent from the current inventory, not a preset yield.
/// Shared by the family router and explicit reaction requests.
pub(crate) fn outcome_extent(
    outcome: &OutcomeModel,
    vessel: &Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> Result<f64, Phrase> {
    let amount = |k: &str| amount_of(vessel, k);
    let forward_max = reactants
        .iter()
        .map(|(k, c)| amount(k) / c)
        .fold(f64::INFINITY, f64::min);
    if !forward_max.is_finite() {
        return Ok(0.0);
    }
    match outcome {
        OutcomeModel::ToCompletion => Ok(forward_max.max(0.0)),
        OutcomeModel::KineticLaw { kinetics_id } => Err(Phrase::new(
            "not-modeled.kinetic-law-not-routed",
            "outcome model kinetic_law ({kinetics}) is not yet routed — BRD-050 owns admitting \
             a rate law from a family",
            vec![("kinetics".to_string(), Slot::text(kinetics_id.clone()))],
        )),
        OutcomeModel::Equilibrium { log_k, .. } => {
            let sum_r: f64 = reactants.iter().map(|(_, c)| c).sum();
            let sum_p: f64 = products.iter().map(|(_, c)| c).sum();
            if (sum_r - sum_p).abs() > 1e-9 {
                return Err(Phrase::new(
                    "not-modeled.unequal-stoichiometric-sums",
                    "the equilibrium model needs equal stoichiometric sums so the volume cancels; \
                     this record has {in_sum} in and {out_sum} out",
                    vec![
                        ("in_sum".to_string(), Slot::number(sum_r.to_string())),
                        ("out_sum".to_string(), Slot::number(sum_p.to_string())),
                    ],
                ));
            }
            let reverse_max = products
                .iter()
                .map(|(k, c)| amount(k) / c)
                .fold(f64::INFINITY, f64::min);
            let ln_k = log_k * std::f64::consts::LN_10;
            // ln Q(x) − ln K: rises with x, because products grow and
            // reactants shrink. Its zero is the extent.
            let f = |x: f64| -> f64 {
                let mut v = -ln_k;
                for (k, c) in products {
                    v += c * (amount(k) + c * x).max(1e-300).ln();
                }
                for (k, c) in reactants {
                    v -= c * (amount(k) - c * x).max(1e-300).ln();
                }
                v
            };
            let lo = if reverse_max.is_finite() {
                -reverse_max
            } else {
                0.0
            };
            let hi = forward_max;
            if f(hi) <= 0.0 {
                return Ok(hi);
            }
            if f(lo) >= 0.0 {
                return Ok(lo);
            }
            let (mut a, mut b) = (lo, hi);
            for _ in 0..200 {
                let mid = 0.5 * (a + b);
                if f(mid) < 0.0 {
                    a = mid;
                } else {
                    b = mid;
                }
            }
            Ok(0.5 * (a + b))
        }
    }
}

fn phase_of(key: &str) -> Result<Phase, String> {
    species::lookup_key(key)
        .map(|d| d.standard_phase)
        .ok_or_else(|| format!("the registry has no species '{key}' to deposit"))
}

#[derive(Debug)]
enum FamilyExtentRefusal {
    Solvent,
    ProductPhase { key: String, detail: String },
}

impl FamilyExtentRefusal {
    fn phrase(&self) -> Phrase {
        match self {
            Self::Solvent => Phrase::bare(
                "solver-reason.family.solvent",
                "The reaction family has insufficient solvent to supply the measured acid/base ions conservatively.",
            ),
            Self::ProductPhase { key, .. } => Phrase::new(
                "solver-reason.family.product-phase",
                "The reaction family cannot resolve a product phase for registry key {key}.",
                vec![("key".into(), Slot::text(key))],
            ),
        }
    }
}

impl std::fmt::Display for FamilyExtentRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Solvent => f.write_str(
                "insufficient solvent to supply the measured acid/base ions conservatively",
            ),
            Self::ProductPhase { detail, .. } => f.write_str(detail),
        }
    }
}

/// Move the matter. Every product phase is resolved BEFORE the first
/// withdrawal: a half-applied transformation would be the one thing
/// worse than none.
fn apply_extent(
    vessel: &mut Vessel,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
    x: f64,
) -> Result<(), FamilyExtentRefusal> {
    let (consumed, formed) = if x >= 0.0 {
        (reactants, products)
    } else {
        (products, reactants)
    };
    let n = x.abs();
    // Free-ion measurements and analytical equivalents are different pools.
    // If a measured ion has no matching analytical portion, its H/O must
    // still come from solvent: H2O -> H+ + OH-. Preflight that withdrawal
    // before changing anything, so a missing solvent cannot half-apply a row.
    let solvent_needed: f64 = consumed
        .iter()
        .map(|(key, coefficient)| {
            if is_virtual(key) {
                (n * coefficient - vessel.moles_of(&SpeciesId::new(key)).0).max(0.0)
            } else if key == "water" {
                n * coefficient
            } else {
                0.0
            }
        })
        .sum();
    if solvent_needed > vessel.moles_of(&SpeciesId::new("water")).0 + TRACE {
        return Err(FamilyExtentRefusal::Solvent);
    }
    let phases: Vec<Option<Phase>> = formed
        .iter()
        .map(|(k, _)| {
            if is_virtual(k) {
                Ok(Some(Phase::Aqueous))
            } else {
                phase_of(k)
                    .map(Some)
                    .map_err(|detail| FamilyExtentRefusal::ProductPhase {
                        key: k.clone(),
                        detail,
                    })
            }
        })
        .collect::<Result<_, _>>()?;
    for (k, c) in consumed {
        let withdrawn = vessel.withdraw(&SpeciesId::new(k), Moles(n * c)).0;
        let deficit = (n * c - withdrawn).max(0.0);
        if is_virtual(k) && deficit > 0.0 {
            vessel.withdraw(&SpeciesId::new("water"), Moles(deficit));
            let counterpart = if k == FREE_HYDROXIDE {
                FREE_PROTON
            } else {
                FREE_HYDROXIDE
            };
            vessel.deposit(SpeciesId::new(counterpart), Moles(deficit), Phase::Aqueous);
        }
        match k.as_str() {
            FREE_HYDROXIDE => vessel.free_hydroxide = (vessel.free_hydroxide - n * c).max(0.0),
            FREE_PROTON => vessel.free_proton = (vessel.free_proton - n * c).max(0.0),
            _ => {}
        }
    }
    for ((k, c), phase) in formed.iter().zip(phases) {
        if let Some(phase) = phase {
            vessel.deposit(SpeciesId::new(k), Moles(n * c), phase);
        }
    }
    // The aqueous tail reads this current; a family that moves ions has
    // to leave it right, exactly as `curated.rs` does.
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    Ok(())
}

fn equation_of(
    record: &FamilyRecord,
    reactants: &[(String, f64)],
    products: &[(String, f64)],
) -> String {
    let side = |s: &[(String, f64)]| {
        s.iter()
            .map(|(k, c)| {
                if (*c - 1.0).abs() < 1e-12 {
                    k.clone()
                } else {
                    format!("{c} {k}")
                }
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let arrow = match record.outcome {
        OutcomeModel::Equilibrium { .. } => "⇌",
        _ => "→",
    };
    format!("{} {arrow} {}", side(reactants), side(products))
}

fn boundary_of(record: &FamilyRecord, ready: &Ready) -> String {
    let gates = if ready.gates_passed.is_empty() {
        "none required".to_string()
    } else {
        ready.gates_passed.join(", ")
    };
    let direction = if ready.extent < 0.0 {
        "; ran toward the reactants, because the mixture stood past its equilibrium"
    } else {
        ""
    };
    format!(
        "{} (family {} v{}, {:?}; gates passed: {gates}{direction})",
        record.refusal_domain, record.id, record.version, record.confidence
    )
}

impl<O: StructureOracle> Equilibrator for FamilyRouter<O> {
    fn name(&self) -> &'static str {
        "reaction-families"
    }

    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Curated
    }

    /// A family that would fire, or a match the registry cannot carry —
    /// both are this solver having something to say. A gate decline is
    /// not: the vessel was examined and the answer is "not under these
    /// conditions", which `capability` reports in words without adding
    /// a line to every step of a lesson that never meant to esterify.
    fn applies(&self, vessel: &Vessel) -> bool {
        let e = self.evaluate(vessel);
        !e.ready.is_empty() || !e.refused.is_empty()
    }

    fn capability(&self, vessel: &Vessel) -> CapabilityReport {
        let e = self.evaluate(vessel);
        let applicability = if !e.ready.is_empty() {
            Applicability::Applicable
        } else if !e.declined.is_empty() {
            Applicability::NotApplicable {
                reason: e
                    .declined
                    .iter()
                    .map(|d| {
                        format!(
                            "{} v{} declined at {}: {}",
                            d.family, d.version, d.gate, d.reason
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("; "),
            }
        } else {
            Applicability::NotApplicable {
                reason: "no reaction family's pattern matches this vessel".to_string(),
            }
        };
        CapabilityReport {
            solver: self.name(),
            applicability,
            is_chemistry: self.chemistry_applies(vessel),
            validity: None,
        }
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();
        let mut spoken: Vec<Phrase> = Vec::new();
        // One family per pass, then look again: what the first one made
        // may be what the next one needs, and an equilibrium record
        // re-evaluates to nothing once it stands at K.
        for _ in 0..8 {
            let evaluation = self.evaluate(vessel);
            for why in evaluation.refused {
                if spoken.contains(&why) {
                    continue;
                }
                // On the KEY, not on the English. This test read
                // `why.contains("cannot name")` until I18N-10, so a
                // reworded refusal would have quietly refiled itself as a
                // model boundary — an English sentence doing structural
                // work, which is the whole defect this pass exists to
                // remove.
                let cause = if why.key == UNNAMEABLE_PRODUCT {
                    NotModelledCause::PhaseNotInRegistry
                } else {
                    NotModelledCause::ModelBoundary
                };
                events.push(Event::not_modeled(vessel.id, cause, why.clone()));
                spoken.push(why);
            }
            let Some(ready) = evaluation.ready.into_iter().next() else {
                break;
            };
            let record = self
                .records
                .iter()
                .find(|r| r.id == ready.family)
                .expect("a ready family is one of this router's records");
            let matched = Matched {
                substrates: ready.substrates.clone(),
                products: ready.products.clone(),
            };
            let (reactants, products) = sides(record, &matched);
            apply_extent(vessel, &reactants, &products, ready.extent).map_err(|error| {
                SolveError::NotConverged {
                    reason: Some(Box::new(error.phrase())),
                    solver: "reaction-families".to_string(),
                    detail: error.to_string(),
                }
            })?;
            events.push(Event::OrgReacted {
                vessel: vessel.id,
                name: record.id.clone(),
                equation: equation_of(record, &reactants, &products),
                extent: Moles(ready.extent.abs()),
                boundary: boundary_of(record, &ready),
            });
        }
        Ok(events)
    }

    fn time_boundaries(&self, vessel: &Vessel) -> Vec<Event> {
        self.evaluate(vessel).declined.into_iter().map(|d| {
            // Owned gates retain their structured recipe; old/external
            // declines without one keep the honest by-value fallback.
            let reason = Phrase::new(
                "not-modeled.family-declined-at-gate",
                "{family} v{version} matched, but declined at {gate}: {why}. Waiting does not supply a missing reaction rate or satisfy the condition gate",
                vec![
                    ("family".to_string(), Slot::text(d.family.clone())),
                    ("version".to_string(), Slot::text(d.version.to_string())),
                    ("gate".to_string(), Slot::term("family-gate-label", d.gate.clone())),
                    (
                        "why".to_string(),
                        match &d.detail {
                            Some(recipe) => Slot::phrase((**recipe).clone()),
                            None => Slot::term("family-gate", d.reason.clone()),
                        },
                    ),
                ],
            );
            Event::not_modeled(vessel.id, NotModelledCause::ModelBoundary, reason)
        }).collect()
    }
}

#[cfg(test)]
mod router_tests {
    use super::*;
    use crate::vessel::VesselId;

    #[test]
    fn measured_ions_and_reverse_products_keep_their_atoms() {
        for extent in [1e-8, 1e-6, 1e-4, 1e-2] {
            let mut v = Vessel::new(VesselId(0), "beaker");
            v.deposit(SpeciesId::new("water"), Moles(1.0), Phase::Liquid);
            v.deposit(SpeciesId::new("ethyl_acetate"), Moles(0.1), Phase::Liquid);
            v.free_hydroxide = extent;
            let before = crate::ledger::ConservedLedger::from_vessel(&v);
            let reactants = vec![("ethyl_acetate".into(), 1.0), ("OH-".into(), 1.0)];
            let products = vec![("CH3COO-".into(), 1.0), ("ethanol".into(), 1.0)];
            for direction in [1.0, -1.0] {
                apply_extent(&mut v, &reactants, &products, direction * extent).unwrap();
                let after = crate::ledger::ConservedLedger::from_vessel(&v);
                for (element, amount) in &before.elements {
                    assert!(
                        (after.elements.get(element).copied().unwrap_or(0.0) - amount).abs()
                            < 1e-12
                    );
                }
                assert!((after.charge - before.charge).abs() < 1e-12);
            }
        }
    }

    /// A structural oracle with no chemistry toolkit behind it: the
    /// router's own logic is what these tests weigh. `kerotakis-org`
    /// tests the same router over the real chematic oracle.
    struct FakeOracle;

    impl StructureOracle for FakeOracle {
        fn groups_of(&self, key: &str) -> Option<Vec<String>> {
            match key {
                "CH3COOH" => Some(vec!["carboxylic acid".to_string()]),
                "ethanol" | "methanol" => Some(vec!["alcohol".to_string()]),
                "ethyl_acetate" => Some(vec!["ester".to_string()]),
                "water" | "OH-" => Some(Vec::new()),
                _ => None,
            }
        }

        fn apply(
            &self,
            record: &FamilyRecord,
            keys: &[&str],
        ) -> Result<Option<Vec<String>>, Phrase> {
            if record.id == "fake-saponification" {
                return Ok(match keys {
                    ["ethyl_acetate", "OH-"] => {
                        Some(vec!["CH3COO-".to_string(), "ethanol".to_string()])
                    }
                    _ => None,
                });
            }
            if !record.id.starts_with("fake-esterification") {
                return Ok(None);
            }
            match keys {
                ["CH3COOH", "ethanol"] => {
                    Ok(Some(vec!["ethyl_acetate".to_string(), "water".to_string()]))
                }
                ["CH3COOH", "methanol"] => Err(Phrase::new(
                    UNNAMEABLE_PRODUCT,
                    "family {family} produced a structure the registry cannot name ({smiles})",
                    vec![
                        ("family".to_string(), Slot::text(record.id.clone())),
                        ("smiles".to_string(), Slot::text("COC(C)=O")),
                    ],
                )),
                _ => Ok(None),
            }
        }
    }

    fn esterification(id: &str, priority: i32) -> FamilyRecord {
        FamilyRecord {
            id: id.to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]".to_string(),
            substrates: vec!["CH3COOH".to_string(), "ethanol".to_string()],
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates: GateSet {
                temperature_k: Some(KelvinWindow {
                    min: Some(333.15),
                    max: None,
                }),
                catalyst: Some(CatalystGate::Species {
                    key: "H2SO4".to_string(),
                }),
                required_groups: vec!["carboxylic acid".to_string(), "alcohol".to_string()],
                ..GateSet::default()
            },
            priority,
            outcome: OutcomeModel::Equilibrium {
                log_k: 4f64.log10(),
                source: "test".to_string(),
            },
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    fn vessel(portions: &[(&str, f64)], kelvin: f64) -> Vessel {
        let mut v = Vessel::new(VesselId(0), "v1");
        for (key, moles) in portions {
            let phase = species::lookup_key(key)
                .map(|d| d.standard_phase)
                .unwrap_or(Phase::Liquid);
            v.deposit(SpeciesId::new(key), Moles(*moles), phase);
        }
        v.temperature = crate::units::Kelvin(kelvin);
        v
    }

    fn mass_g(v: &Vessel) -> f64 {
        v.contents
            .iter()
            .map(|p| {
                p.moles.0
                    * species::lookup(&p.species)
                        .expect("registry species")
                        .molar_mass
            })
            .sum()
    }

    fn router() -> FamilyRouter<FakeOracle> {
        FamilyRouter::new(FakeOracle, vec![esterification("fake-esterification", 0)])
    }

    #[test]
    fn hot_and_catalysed_it_runs_to_k_and_conserves_mass() {
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let before = mass_g(&v);
        let events = router().equilibrate(&mut v).expect("equilibrates");
        // K = 4 for an equimolar pair: x/(0.1 − x) = 2, x = 0.0667.
        let ester = v.moles_of(&SpeciesId::new("ethyl_acetate")).0;
        assert!((ester - 0.2 / 3.0).abs() < 1e-6, "ester {ester}");
        assert!((v.moles_of(&SpeciesId::new("water")).0 - 0.2 / 3.0).abs() < 1e-6);
        assert!((mass_g(&v) - before).abs() < 1e-9, "mass drifted");
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, equation, .. }
                if name == "fake-esterification" && equation.contains("⇌")
        )));
        // The catalyst is present, not consumed.
        assert!((v.moles_of(&SpeciesId::new("H2SO4")).0 - 0.001).abs() < 1e-12);
    }

    #[test]
    fn cold_it_declines_and_names_the_temperature_gate() {
        let v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            298.15,
        );
        let r = router();
        assert!(!r.applies(&v));
        let e = r.evaluate(&v);
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
        match r.capability(&v).applicability {
            Applicability::NotApplicable { reason } => assert!(reason.contains("temperature_k")),
            other => panic!("expected a decline, got {other:?}"),
        }
    }

    #[test]
    fn without_its_catalyst_it_declines_by_name() {
        let v = vessel(&[("CH3COOH", 0.1), ("ethanol", 0.1)], 340.0);
        let e = router().evaluate(&v);
        assert_eq!(e.declined[0].gate, "catalyst");
        assert!(e.declined[0].reason.contains("H2SO4"));
    }

    #[test]
    fn added_water_pushes_the_equilibrium_back() {
        let mut dry = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let mut wet = vessel(
            &[
                ("CH3COOH", 0.1),
                ("ethanol", 0.1),
                ("H2SO4", 0.001),
                ("water", 1.0),
            ],
            340.0,
        );
        router().equilibrate(&mut dry).unwrap();
        router().equilibrate(&mut wet).unwrap();
        let ester = |v: &Vessel| v.moles_of(&SpeciesId::new("ethyl_acetate")).0;
        assert!(
            ester(&wet) < 0.5 * ester(&dry),
            "{} vs {}",
            ester(&wet),
            ester(&dry)
        );
        // 3x² − 1.8x + 0.04 = 0 with a mole of water present.
        assert!((ester(&wet) - 0.023_1).abs() < 5e-4, "{}", ester(&wet));
    }

    #[test]
    fn past_its_equilibrium_the_record_runs_backward() {
        // Mostly ester and water, a trace of acid and alcohol: Q > K.
        let mut v = vessel(
            &[
                ("CH3COOH", 0.001),
                ("ethanol", 0.001),
                ("ethyl_acetate", 0.1),
                ("water", 0.1),
                ("H2SO4", 0.001),
            ],
            340.0,
        );
        let events = router().equilibrate(&mut v).unwrap();
        assert!(v.moles_of(&SpeciesId::new("CH3COOH")).0 > 0.001);
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 0.1);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { boundary, .. } if boundary.contains("toward the reactants")
        )));
    }

    #[test]
    fn pouring_order_does_not_change_the_answer() {
        let mut ab = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.15), ("H2SO4", 0.001)],
            340.0,
        );
        let mut ba = vessel(
            &[("H2SO4", 0.001), ("ethanol", 0.15), ("CH3COOH", 0.1)],
            340.0,
        );
        router().equilibrate(&mut ab).unwrap();
        router().equilibrate(&mut ba).unwrap();
        for key in ["CH3COOH", "ethanol", "ethyl_acetate", "water"] {
            let id = SpeciesId::new(key);
            assert!(
                (ab.moles_of(&id).0 - ba.moles_of(&id).0).abs() < 1e-12,
                "{key}"
            );
        }
    }

    #[test]
    fn a_species_without_a_structure_is_never_asked() {
        let v = vessel(
            &[("CH3COOH", 0.1), ("hexane", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let e = router().evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
        assert!(!router().applies(&v));
    }

    #[test]
    fn a_product_the_registry_cannot_name_is_a_typed_refusal() {
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("methanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let mut r = router();
        assert!(r.applies(&v), "the router has something to say");
        let events = r.equilibrate(&mut v).unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            Event::NotYetModeled { cause: NotModelledCause::PhaseNotInRegistry, what, .. }
                if what.contains("cannot name")
        ));
        // Said once, not once per pass.
        assert!((v.moles_of(&SpeciesId::new("CH3COOH")).0 - 0.1).abs() < 1e-12);
    }

    #[test]
    fn an_unnameable_product_behind_a_closed_gate_is_a_quiet_decline() {
        // Every glass of lemonade holds an acid and an alcohol group; a
        // refusal spoken there would be noise, not honesty.
        let v = vessel(&[("CH3COOH", 0.1), ("methanol", 0.1)], 298.15);
        let r = router();
        assert!(!r.applies(&v));
        let e = r.evaluate(&v);
        assert!(e.refused.is_empty());
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
    }

    /// Tsujikawa & Inoue (1966), as shipped in families-v1.toml.
    fn ethyl_acetate_row(substrate: &str) -> RateRow {
        RateRow {
            substrate: substrate.to_string(),
            k_298_l_per_mol_s: 0.1120,
            ea_kj_per_mol: 48.37,
            source: "test".to_string(),
        }
    }

    fn rated_saponification(substrate: &str) -> FamilyRecord {
        let mut r = saponification();
        r.rate_rows = vec![ethyl_acetate_row(substrate)];
        r
    }

    fn cold_alkaline_ester(ester: f64, base: f64) -> Vessel {
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", ester),
                ("Na+", base),
                ("OH-", base),
            ],
            298.15,
        );
        v.solute_charge = base;
        v.free_hydroxide = base;
        v
    }

    #[test]
    fn a_rate_row_runs_the_ester_at_room_temperature() {
        let mut v = cold_alkaline_ester(0.01, 0.01);
        let mut r = FamilyRouter::new(FakeOracle, vec![rated_saponification("ethyl_acetate")]);
        let e = r.evaluate(&v);
        assert_eq!(e.ready.len(), 1, "{e:?}");
        assert!(e.ready[0]
            .gates_passed
            .contains(&"temperature_k".to_string()));
        let events = r.equilibrate(&mut v).unwrap();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, .. } if name == "fake-saponification"
        )));
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.01).abs() < 1e-12);
    }

    #[test]
    fn an_ester_without_a_rate_row_keeps_the_temperature_gate() {
        let v = cold_alkaline_ester(0.01, 0.01);
        let r = FamilyRouter::new(FakeOracle, vec![rated_saponification("methyl_acetate")]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty(), "{e:?}");
        assert_eq!(e.declined.len(), 1);
        assert_eq!(e.declined[0].gate, "temperature_k");
        assert_eq!(
            e.declined[0].detail.as_ref().unwrap().key,
            "family-gate.temperature"
        );
    }

    #[test]
    fn a_rate_row_too_slow_for_the_window_declines_and_says_how_slow() {
        // 1 µmol each in 18 mL: about 5e-5 M, a half-life of days.
        let v = cold_alkaline_ester(1e-6, 1e-6);
        let r = FamilyRouter::new(FakeOracle, vec![rated_saponification("ethyl_acetate")]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty(), "{e:?}");
        assert_eq!(e.declined[0].gate, "temperature_k");
        assert_eq!(
            e.declined[0].detail.as_ref().unwrap().key,
            "family-gate.rate-row-too-slow"
        );
    }

    #[test]
    fn rate_row_arithmetic_follows_arrhenius_and_the_second_order_law() {
        let row = ethyl_acetate_row("ethyl_acetate");
        assert!((row.k_at(298.15) - 0.1120).abs() < 1e-12);
        let ratio = row.k_at(308.15) / row.k_at(298.15);
        let expected = (48.37_f64 / 8.314_462_618e-3 * (1.0 / 298.15 - 1.0 / 308.15)).exp();
        assert!((ratio - expected).abs() < 1e-12 && ratio > 1.8 && ratio < 1.95);
        // Equal 0.1 M: t½ = 1 / (k a), about 89 s.
        let t = row.seconds_to_half(298.15, 0.1, 0.1);
        assert!((t - 1.0 / (0.1120 * 0.1)).abs() < 1e-6, "{t}");
        // Unequal: the excess shortens the time, and order does not matter.
        let t2 = row.seconds_to_half(298.15, 0.1, 0.2);
        assert!(t2 < t);
        assert!((t2 - row.seconds_to_half(298.15, 0.2, 0.1)).abs() < 1e-9);
        assert!(row.seconds_to_half(298.15, 0.0, 0.1).is_infinite());
    }

    fn saponification() -> FamilyRecord {
        FamilyRecord {
            id: "fake-saponification".to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[O:3][C:4].[OH-:5]>>[C:1](=[O:2])[O-:5].[OH:3][C:4]".to_string(),
            substrates: vec!["ethyl_acetate".to_string(), FREE_HYDROXIDE.to_string()],
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates: GateSet {
                temperature_k: Some(KelvinWindow {
                    min: Some(323.15),
                    max: None,
                }),
                ..GateSet::default()
            },
            priority: 0,
            outcome: OutcomeModel::ToCompletion,
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    #[test]
    fn hydroxide_the_tail_measured_is_a_substrate() {
        // What the aqueous tail leaves after dissolving NaOH: sodium as a
        // portion, the charge, and the hydroxide it measured — no
        // hydroxide portion.
        let mut v = vessel(
            &[("water", 1.0), ("ethyl_acetate", 0.1), ("Na+", 0.1)],
            340.0,
        );
        v.solute_charge = 0.1;
        v.free_hydroxide = 0.1;
        let mut r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        assert!(r.applies(&v));
        let events = r.equilibrate(&mut v).unwrap();
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { name, .. } if name == "fake-saponification"
        )));
        assert!(v.moles_of(&SpeciesId::new("ethyl_acetate")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.1).abs() < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("ethanol")).0 - 0.1).abs() < 1e-12);
        // Na+ stays; the acetate now balances it; the alkalinity is spent.
        assert!((v.moles_of(&SpeciesId::new("Na+")).0 - 0.1).abs() < 1e-12);
        assert!(v.solute_charge.abs() < 1e-12, "charge {}", v.solute_charge);
        // Nothing invented: no OH- portion appeared or vanished.
        assert!(v.moles_of(&SpeciesId::new("OH-")).0 < 1e-12);
    }

    #[test]
    fn charge_without_measured_hydroxide_opens_nothing() {
        // A bicarbonate solution, or a beaker handed a bare cation: net
        // charge excess with no hydroxide in the species distribution.
        let mut v = vessel(
            &[("water", 1.0), ("ethyl_acetate", 0.1), ("Na+", 0.1)],
            340.0,
        );
        v.solute_charge = 0.1;
        v.free_hydroxide = 0.0;
        let r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
        assert!(!r.applies(&v));
    }

    #[test]
    fn a_neutral_salt_does_not_open_the_hydroxide_gate() {
        // Net cation excess is free base only while nothing else
        // unbalanced is dissolved; a balanced salt has none.
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", 0.1),
                ("Na+", 0.1),
                ("Cl-", 0.1),
            ],
            340.0,
        );
        v.solute_charge = crate::displacement::solute_charge(&v);
        assert!(v.solute_charge.abs() < 1e-12);
        let r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        let e = r.evaluate(&v);
        assert!(e.ready.is_empty() && e.declined.is_empty() && e.refused.is_empty());
    }

    #[test]
    fn a_hydroxide_portion_and_the_charge_do_not_double_count() {
        let mut v = vessel(
            &[
                ("water", 1.0),
                ("ethyl_acetate", 0.3),
                ("Na+", 0.1),
                ("OH-", 0.1),
            ],
            340.0,
        );
        v.solute_charge = crate::displacement::solute_charge(&v);
        assert_eq!(amount_of(&v, FREE_HYDROXIDE), 0.1 + v.free_hydroxide);
        let mut r = FamilyRouter::new(FakeOracle, vec![saponification()]);
        r.equilibrate(&mut v).unwrap();
        // Exactly the hydroxide there was, not twice it.
        assert!((v.moles_of(&SpeciesId::new("CH3COO-")).0 - 0.1).abs() < 1e-9);
        assert!((v.moles_of(&SpeciesId::new("ethyl_acetate")).0 - 0.2).abs() < 1e-9);
    }

    #[test]
    fn measured_free_protons_open_the_catalyst_gate_by_concentration() {
        // Sulfuric acid after the tail: sulfate as a portion, the protons
        // measured loose. The gate asks for H2SO4 or free acidity at pH 3.
        let mut record = esterification("fake-esterification", 0);
        record.gates.catalyst = Some(CatalystGate::AnyOf {
            keys: vec!["H2SO4".to_string(), FREE_PROTON.to_string()],
        });
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("SO4-2", 0.001)],
            340.0,
        );
        v.free_proton = 0.002;
        let r = FamilyRouter::new(FakeOracle, vec![record.clone()]);
        assert!(r.applies(&v), "{:?}", r.evaluate(&v).declined);

        // Vinegar's own loose protons in a litre of water: two hundred
        // times fewer than its titratable total, and not a catalyst.
        let mut weak = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("water", 55.5)],
            340.0,
        );
        weak.free_proton = 4.5e-4;
        let r = FamilyRouter::new(FakeOracle, vec![record]);
        let e = r.evaluate(&weak);
        assert!(e.ready.is_empty());
        assert_eq!(e.declined[0].gate, "catalyst", "{:?}", e.declined);
    }

    #[test]
    fn to_completion_consumes_the_limiting_reagent() {
        let mut record = esterification("fake-esterification-complete", 0);
        record.outcome = OutcomeModel::ToCompletion;
        let mut r = FamilyRouter::new(FakeOracle, vec![record]);
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.25), ("H2SO4", 0.001)],
            340.0,
        );
        let events = r.equilibrate(&mut v).unwrap();
        assert!(v.moles_of(&SpeciesId::new("CH3COOH")).0 < 1e-12);
        assert!((v.moles_of(&SpeciesId::new("ethanol")).0 - 0.15).abs() < 1e-12);
        assert!(events.iter().any(|e| matches!(
            e,
            Event::OrgReacted { equation, extent, .. }
                if equation.contains("→") && (extent.0 - 0.1).abs() < 1e-12
        )));
    }

    #[test]
    fn the_higher_priority_record_answers_first() {
        let mut fast = esterification("fake-esterification-priority", 5);
        fast.outcome = OutcomeModel::ToCompletion;
        let slow = esterification("fake-esterification", 0);
        let mut r = FamilyRouter::new(FakeOracle, vec![slow, fast]);
        assert_eq!(r.records()[0].id, "fake-esterification-priority");
        let mut v = vessel(
            &[("CH3COOH", 0.1), ("ethanol", 0.1), ("H2SO4", 0.001)],
            340.0,
        );
        let events = r.equilibrate(&mut v).unwrap();
        // The completion record ran and left nothing for the equilibrium
        // record to weigh: exactly one firing.
        let fired: Vec<&String> = events
            .iter()
            .filter_map(|e| match e {
                Event::OrgReacted { name, .. } => Some(name),
                _ => None,
            })
            .collect();
        assert_eq!(fired, vec!["fake-esterification-priority"]);
    }

    #[test]
    fn a_pack_loads_and_a_bad_record_refuses_the_pack() {
        let good = r#"
[[family]]
id = "x"
version = 1
smirks = "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]"
confidence = "curated_family"
provenance = "p"
refusal_domain = "r"
[family.gates]
medium = { organic_solvent = { solvent = "ethanol" } }
[family.gates.catalyst]
any_of = { keys = ["H2SO4", "HCl"] }
[family.outcome.equilibrium]
log_k = 0.6
source = "s"
"#;
        let records = load_records(good).expect("parses and lints");
        assert_eq!(records.len(), 1);
        assert!(matches!(
            records[0].gates.medium,
            Some(MediumGate::OrganicSolvent { ref solvent }) if solvent == "ethanol"
        ));
        assert!(
            matches!(records[0].outcome, OutcomeModel::Equilibrium { log_k, .. } if (log_k - 0.6).abs() < 1e-12)
        );
        let bad = good.replace("refusal_domain = \"r\"", "refusal_domain = \"\"");
        let err = load_records(&bad).expect_err("a boundaryless rule refuses the pack");
        assert!(err.contains("without a boundary"));
    }

    #[test]
    fn reactant_slots_counts_top_level_separators_only() {
        assert_eq!(reactant_slots(""), 0);
        assert_eq!(
            reactant_slots("[C:1][Br:2].[OH-:3]>>[C:1][OH:3].[Br-:2]"),
            2
        );
        assert_eq!(reactant_slots("[CH2:1]=[CH2:2]>>[CH2:1][CH2:2]"), 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn minimal(id: &str, priority: i32, gates: GateSet) -> FamilyRecord {
        FamilyRecord {
            id: id.to_string(),
            version: 1,
            smirks: "[C:1](=[O:2])[OH:3].[OH:4][C:5]>>[C:1](=[O:2])[O:4][C:5].[OH2:3]".to_string(),
            substrates: Vec::new(),
            ledger_reactants: BTreeMap::new(),
            ledger_products: BTreeMap::new(),
            gates,
            priority,
            outcome: OutcomeModel::ToCompletion,
            rate_rows: Vec::new(),
            confidence: FamilyConfidence::CuratedFamily,
            provenance: "test".to_string(),
            refusal_domain: "test boundary".to_string(),
        }
    }

    #[test]
    fn conflict_order_is_total_and_deterministic() {
        let plain = minimal("b-plain", 0, GateSet::default());
        let gated = minimal(
            "a-gated",
            0,
            GateSet {
                medium: Some(MediumGate::Anhydrous),
                ..GateSet::default()
            },
        );
        let prioritised = minimal("z-priority", 1, GateSet::default());
        let mut set = [&plain, &gated, &prioritised];
        set.sort_by(|a, b| conflict_order(a, b));
        // Priority beats specificity beats id.
        assert_eq!(
            set.map(|r| r.id.as_str()),
            ["z-priority", "a-gated", "b-plain"]
        );
        // Reversing the input changes nothing: the order is total.
        let mut reversed = [&prioritised, &gated, &plain];
        reversed.sort_by(|a, b| conflict_order(a, b));
        assert_eq!(set.map(|r| r.id.as_str()), reversed.map(|r| r.id.as_str()));
    }

    #[test]
    fn the_lint_refuses_a_boundaryless_rule() {
        let mut r = minimal("no-boundary", 0, GateSet::default());
        r.refusal_domain = String::new();
        let problems = lint_record(&r);
        assert!(problems.iter().any(|p| p.contains("without a boundary")));
    }

    #[test]
    fn the_lint_refuses_an_instance_without_substrates() {
        let mut r = minimal("instance", 0, GateSet::default());
        r.confidence = FamilyConfidence::CuratedInstance;
        let problems = lint_record(&r);
        assert!(problems.iter().any(|p| p.contains("names none")));
    }

    #[test]
    fn records_round_trip_through_serde() {
        let r = minimal(
            "esterification",
            2,
            GateSet {
                medium: Some(MediumGate::OrganicSolvent {
                    solvent: "ethanol".into(),
                }),
                temperature_k: Some(KelvinWindow {
                    min: Some(298.15),
                    max: None,
                }),
                catalyst: Some(CatalystGate::Species {
                    key: "H2SO4".into(),
                }),
                required_groups: vec!["carboxylic_acid".into(), "alcohol".into()],
                ..GateSet::default()
            },
        );
        let json = serde_json::to_string(&r).unwrap();
        let back: FamilyRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(back.id, r.id);
        assert_eq!(back.gates.required_groups, r.gates.required_groups);
        assert!(matches!(
            back.gates.catalyst,
            Some(CatalystGate::Species { ref key }) if key == "H2SO4"
        ));
    }

    #[test]
    fn windows_admit_and_refuse() {
        let w = KelvinWindow {
            min: Some(300.0),
            max: Some(400.0),
        };
        assert!(w.admits(350.0));
        assert!(!w.admits(299.9));
        assert!(!w.admits(400.1));
        assert!(KelvinWindow::default().admits(5.0));
    }
}

#[cfg(test)]
mod extent_refusal_contract {
    use super::apply_extent;
    use crate::{Vessel, VesselId};

    #[test]
    fn actual_solvent_preflight_refusal_preserves_inventory_and_raw_detail() {
        let mut vessel = Vessel::new(VesselId(0), "preflight-fixture");
        let before = format!("{vessel:?}");
        let error = apply_extent(
            &mut vessel,
            &[("H+".into(), 1.0)],
            &[("water".into(), 1.0)],
            1.0,
        )
        .unwrap_err();
        assert_eq!(format!("{vessel:?}"), before);
        assert_eq!(error.phrase().key, "solver-reason.family.solvent");
        assert_eq!(
            error.to_string(),
            "insufficient solvent to supply the measured acid/base ions conservatively"
        );
    }

    #[test]
    fn actual_unknown_product_phase_keeps_the_technical_label_and_inventory() {
        let mut vessel = Vessel::new(VesselId(0), "phase-fixture");
        let before = format!("{vessel:?}");
        let label = "unregistered-product_ä";
        let error = apply_extent(&mut vessel, &[], &[(label.into(), 1.0)], 1.0).unwrap_err();
        assert_eq!(format!("{vessel:?}"), before);
        assert_eq!(error.phrase().key, "solver-reason.family.product-phase");
        assert_eq!(
            error.to_string(),
            "the registry has no species 'unregistered-product_ä' to deposit"
        );
        assert!(error
            .phrase()
            .render(crate::i18n::Locale::EN)
            .contains(label));
    }
}
