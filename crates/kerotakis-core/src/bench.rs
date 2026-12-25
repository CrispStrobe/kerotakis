//! The bench: a set of vessels, the operator log, and the step loop
//! (operator → L0 → apply → re-equilibrate → events).

use serde::{Deserialize, Serialize};

use crate::authority::SpillDestination;
use crate::combustion;
use crate::instrument::InstrumentContract;
use crate::material::{self, MaterialBasis, MaterialRecipe, MaterialRole};
use crate::ops::{
    CentrifugeSeparation, DiscardedPortion, ElutedPeak, Endpoint, Event, ExtractionSplit,
    Instrument, LogEntry, MaterialComponentAdded, Operator,
};
use crate::phrase::{Phrase, Slot};
use crate::refusal::{Refusal, Refuses};
use crate::solve::{
    adiabatic_mix_into, portions_enthalpy, Equilibrator, HonestyEquilibrator, MixingEquilibrator,
    PermissiveScreen, SafetyScreen, SafetyVerdict, SolverRoute, SolverRouteKind,
    SolverRouteOutcome, SolverStack,
};
use crate::species::{self, Phase, SpeciesId};
use crate::spill::SpillCompartment;
use crate::units::{Grams, Joules, Kelvin, Liters, Moles, Pascal};
use crate::vessel::{
    Headspace, LemonPaperMarkState, MaterialLot, MaterialObject, MaterialObjectState,
    ObjectComponent, ThermalMode, UnresolvedMaterialPortion, Vessel, VesselId,
};

/// Whether applying an operator permits subsequent physical-state mutation.
/// Explicit atomic refusals keep their diagnostics/log entry but must not
/// turn an unchanged vessel into another equilibrium or contact-history step.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ApplyDisposition {
    Reequilibrate,
    Unchanged,
}

/// The measured aqueous coordinates accompanying a physical aliquot.
///
/// These are not additional ions or a cached solution. The aqueous heat
/// balance reads them from StepStart, separately from analytical H/O portions.
/// Leaving them behind on a pour prices transported hydroxide as newly formed
/// in the receiver (and leaves a stale hydroxide baseline in the source).
struct AqueousTransferSnapshot {
    free_hydroxide: f64,
    free_proton: f64,
    bound_heat_j: Option<f64>,
    solute_charge: f64,
    /// The share of the donor's heat of mixing and dilution that goes with
    /// the liquid: the same solution in another beaker is not mixed again.
    excess_enthalpy_j: f64,
}

impl AqueousTransferSnapshot {
    fn validate(vessel: &Vessel) -> Result<(), BenchError> {
        if !vessel.solute_charge.is_finite()
            || !vessel.free_hydroxide.is_finite()
            || vessel.free_hydroxide < 0.0
            || !vessel.free_proton.is_finite()
            || vessel.free_proton < 0.0
        {
            return Err(BenchError::InvalidState(
                "invalid measured aqueous transfer coordinates".into(),
            ));
        }
        Ok(())
    }

    /// Only for a common fraction of ALL liquid/aqueous contents: Filter,
    /// Decant and Mix (which withdraws the same fraction of every liquid and
    /// aqueous portion of each source). Phase-selective extraction needs its
    /// own proof.
    fn take(source: &mut Vessel, fraction: f64) -> Result<Option<Self>, BenchError> {
        // No measured aqueous parcel accompanies a dry/organic-only pour.
        // In particular, do not migrate old diagnostic fields when no water
        // carrier moves, or turn a zero-fraction rehearsal into a mutation.
        let carries_water = source.contents.iter().any(|portion| {
            portion.species.0 == "water"
                && portion.phase == Phase::Liquid
                && portion.moles.0 * fraction > 0.0
        });
        if !carries_water {
            return Ok(None);
        }
        Self::validate(source)?;
        let carried = Self {
            free_hydroxide: source.free_hydroxide * fraction,
            free_proton: source.free_proton * fraction,
            bound_heat_j: source.bound_heat_j.map(|heat| heat * fraction),
            solute_charge: source.solute_charge * fraction,
            excess_enthalpy_j: source.solution_heat().at(source.temperature.0) * fraction,
        };
        source.free_hydroxide *= 1.0 - fraction;
        source.free_proton *= 1.0 - fraction;
        source.bound_heat_j = source.bound_heat_j.map(|heat| heat * (1.0 - fraction));
        source.solute_charge *= 1.0 - fraction;
        source.excess_enthalpy_j *= 1.0 - fraction;
        source.solution_heat_capacity_j_per_k *= 1.0 - fraction;
        source.solution = None;
        source.resolved.invalidate();
        Ok(Some(carried))
    }

    fn deposit(self, destination: &mut Vessel) -> Result<(), BenchError> {
        Self::validate(destination)?;
        let hydroxide = destination.free_hydroxide + self.free_hydroxide;
        let proton = destination.free_proton + self.free_proton;
        let charge = destination.solute_charge + self.solute_charge;
        if !hydroxide.is_finite() || !proton.is_finite() || !charge.is_finite() {
            return Err(BenchError::InvalidState(
                "measured aqueous transfer coordinates overflow".into(),
            ));
        }
        destination.free_hydroxide = hydroxide;
        destination.free_proton = proton;
        destination.bound_heat_j = destination
            .bound_heat_j
            .zip(self.bound_heat_j)
            .map(|(there, carried)| there + carried);
        destination.solute_charge = charge;
        destination.excess_enthalpy_j += self.excess_enthalpy_j;
        destination.solution = None;
        destination.resolved.invalidate();
        Ok(())
    }
}

/// The temperature a match or spark brings its immediate surroundings to.
pub const IGNITION_K: f64 = 1200.0;

/// The one word a person would use for the liquid in this vessel.
///
/// EXP-39's self-indicating endpoint reads this and nothing else. There is
/// no visibility constant anywhere in the path: the word comes out of the
/// registry's ε(λ) for whatever is dissolved, Beer–Lambert over the
/// vessel's own path length, and the CIE observer — the same pipeline that
/// paints the bench. Permanganate is its own indicator here for the reason
/// it is one in a flask, that its molar absorptivity is enormous, and a
/// species without a curated spectrum simply cannot end a titration this
/// way, which is the honest answer rather than a silent one.
fn liquid_colour_word_of(vessel: &Vessel) -> &'static str {
    let seen = crate::appearance::observe(vessel);
    seen.liquid
        .as_ref()
        .map(|colour| crate::appearance::liquid_colour_word(colour, seen.cloudiness))
        .unwrap_or("colourless")
}

/// Elements named by a bottle key or a native species name. A name that
/// is neither a registry key nor a parseable formula carries no elements,
/// and so is never attributed to the titrant or the analyte.
fn elements_of_name(name: &str) -> std::collections::BTreeSet<String> {
    let formula = species::lookup_key(name).map(|d| d.formula).unwrap_or(name);
    crate::stoich::parse_formula_with(formula, crate::stoich::FormulaDialect::PhreeqcMaster)
        .map(|f| {
            f.counts
                .into_iter()
                .filter(|(_, n)| *n > 0.0)
                .map(|(e, _)| e)
                .collect()
        })
        .unwrap_or_default()
}

/// One dissolved or liquid thing the eye could be reading: a bottle
/// portion (`true`) or a native species row (`false`), by name.
type LiquidKey = (bool, String);

/// Moles of every dissolved or liquid portion and native species row.
/// Moles, not concentrations: the burette's water dilutes everything, and
/// a dilution is not a reaction.
fn liquid_amounts(v: &Vessel) -> std::collections::BTreeMap<LiquidKey, f64> {
    let mut out = std::collections::BTreeMap::new();
    for p in &v.contents {
        if matches!(p.phase, Phase::Aqueous | Phase::Liquid) {
            *out.entry((true, p.species.0.clone())).or_insert(0.0) += p.moles.0.max(0.0);
        }
    }
    if let Some(solution) = &v.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        for native in &solution.species {
            *out.entry((false, native.name.clone())).or_insert(0.0) +=
                native.molality.max(0.0) * kg;
        }
    }
    out
}

/// The flask's colour word with some of its dissolved matter taken out of
/// the light path. Solids are never removed: a colour endpoint is read
/// through the liquid.
fn colour_word_without(v: &Vessel, drop: impl Fn(&LiquidKey, f64) -> bool) -> &'static str {
    let mut seen = v.clone();
    seen.contents.retain(|p| {
        !(matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && drop(&(true, p.species.0.clone()), p.moles.0))
    });
    if let Some(solution) = &mut seen.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        solution
            .species
            .retain(|n| !drop(&(false, n.name.clone()), n.molality.max(0.0) * kg));
    }
    liquid_colour_word_of(&seen)
}

/// Least rise of the gelled share of a polymer that is worth a sentence.
const GEL_VISIBLY_FIRMER: f64 = 0.01;

/// Relative margin below which an amount counts as unchanged.
const COLOUR_ENDPOINT_MARGIN: f64 = 1e-9;

/// "Until colour persists": the colour the TITRANT brings survives.
///
/// The titrant-derived matter is every dissolved thing that carries one
/// of the titrant's characteristic elements (its elements other than H
/// and O, which water already supplies) and of which the flask now holds
/// more than it did before the first drop. Before equivalence the
/// titrant is consumed into its reduced or bound form; past it, its own
/// coloured form accumulates. The endpoint is reached when removing that
/// matter from the light path changes what the eye reports — so a colour
/// produced in the ANALYTE (iron(III) from iron(II), say) never ends a
/// titration, and a colourless titrant never "persists".
fn titrant_colour_persists(
    v: &Vessel,
    titrant_elements: &std::collections::BTreeSet<String>,
    baseline: &std::collections::BTreeMap<LiquidKey, f64>,
) -> bool {
    if titrant_elements.is_empty() {
        return false;
    }
    let increased_titrant = |key: &LiquidKey, moles: f64| {
        let before = baseline.get(key).copied().unwrap_or(0.0);
        moles > before * (1.0 + COLOUR_ENDPOINT_MARGIN)
            && !elements_of_name(&key.1).is_disjoint(titrant_elements)
    };
    let shown = liquid_colour_word_of(v);
    let without = colour_word_without(v, increased_titrant);
    if shown == without {
        return false;
    }
    // The titrant's own increased matter must itself be visibly coloured.
    // A colourless reduced product such as Mn(II) can shift the hue of a
    // strong iron(III) solution by a word without being the titrant's
    // purple endpoint; removing all analyte colour must leave the
    // titrant-derived species visible on their own.
    let mut titrant_only = v.clone();
    titrant_only.contents.retain(|p| {
        !(matches!(p.phase, Phase::Aqueous | Phase::Liquid)
            && p.species.0 != "water"
            && !increased_titrant(&(true, p.species.0.clone()), p.moles.0))
    });
    if let Some(solution) = &mut titrant_only.solution {
        let kg = solution
            .solvent_kg
            .filter(|kg| kg.is_finite() && *kg > 0.0)
            .unwrap_or(0.0);
        solution
            .species
            .retain(|n| increased_titrant(&(false, n.name.clone()), n.molality.max(0.0) * kg));
    }
    liquid_colour_word_of(&titrant_only) != "colourless"
}

/// "Until colour disappears": the colour the flask started with is gone.
///
/// The consumed matter is every dissolved thing of which the flask now
/// holds less than before the first drop. The endpoint is reached when
/// the colour of what is left of it no longer shows: removing it from
/// the light path changes nothing the eye reports. A colour that was
/// never there cannot disappear, so a colourless start never arrives.
fn consumed_colour_disappeared(
    v: &Vessel,
    baseline_colour: &str,
    baseline: &std::collections::BTreeMap<LiquidKey, f64>,
) -> bool {
    if baseline_colour == "colourless" {
        return false;
    }
    let shown = liquid_colour_word_of(v);
    let without = colour_word_without(v, |key, moles| {
        baseline
            .get(key)
            .is_some_and(|&before| moles < before * (1.0 - COLOUR_ENDPOINT_MARGIN))
    });
    shown == without
}

/// The endpoint pH of every acid–base indicator dissolved in this vessel.
fn indicator_endpoints_of(vessel: &Vessel) -> Vec<f64> {
    let mut out: Vec<f64> = vessel
        .contents
        .iter()
        .filter(|p| p.moles.0 > 0.0)
        .filter_map(|p| crate::indicator::lookup(&p.species.0))
        .map(|indicator| indicator.endpoint_ph())
        .collect();
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

/// KID-21: a refusal that has an obvious remedy states it.
///
/// Every message below was already correct and none of them said what to do
/// instead, which is a different kind of unhelpful from being wrong. The
/// children's corpus lost an experiment to each: `filter v1 v2` refused
/// because `v2` did not exist yet and never mentioned `new`, and a learner
/// who has just watched chalk dissolve is told there is no solid to grind
/// without being told that is *because* it dissolved.
#[derive(Debug)]
pub enum BenchError {
    NoSuchVessel(VesselId),
    UnknownSpecies(SpeciesId),
    UnknownMaterial(String),
    MaterialRecipeMismatch,
    NonPositiveAmount,
    InvalidState(String),
    UnstockableKey(String),
    StockExhausted {
        key: String,
        requested: f64,
        remaining: f64,
        unit: crate::stock::StockUnit,
    },
    BadFraction,
    SelfTransfer,
    VesselNotEmpty(VesselId),
    VesselSealed(VesselId),
    LastVessel,
    BrokenVessel(VesselId),
    NoSuchSpill,
    SolidNotPresent {
        vessel: VesselId,
        species: SpeciesId,
    },
    CentrifugeUnavailable(String),
    CentrifugeImbalance {
        sample_g: f64,
        counterbalance_g: f64,
        imbalance_g: f64,
    },
    Kinetics(crate::kinetics::IntegrationError),
    Transport(crate::transport::TransportError),
}

/// Why the sentences moved out of `#[error(...)]` and into here.
///
/// `thiserror` writes a `Display` from an attribute, which is exactly the
/// right amount of machinery for an error nobody but a programmer reads.
/// These are read by a fourteen-year-old, in the middle of an otherwise
/// German bench, and an attribute has nowhere to put a key. So each arm
/// now names a [`Refusal`] — the same key/English/holes shape every event
/// already renders through — and `Display` is `render(Locale::EN)`.
///
/// The English is therefore not duplicated: the sentence a CLI user sees
/// is *generated from the template a translation replaces*, so the two
/// cannot drift. `english_is_exactly_what_it_was` pins the wording of
/// every arm against the strings that shipped before this change.
impl Refuses for BenchError {
    fn refusal(&self) -> Refusal {
        match self {
            BenchError::NoSuchVessel(v) => Refusal::new(
                "error.no-such-vessel",
                "no vessel {vessel} — make it first with `new`, which creates the next free vessel",
            )
            .with("vessel", v),
            BenchError::UnknownSpecies(s) => Refusal::new(
                "error.unknown-species",
                "unknown species '{species}' — not in the registry",
            )
            .with("species", s),
            BenchError::UnknownMaterial(m) => Refusal::new(
                "error.unknown-material",
                "unknown material '{material}' — not in the recipe registry",
            )
            .with("material", m),
            BenchError::MaterialRecipeMismatch => Refusal::new(
                "error.material-recipe-mismatch",
                "material recipe identity does not match the pinned operator",
            ),
            BenchError::InvalidState(detail) => Refusal::new(
                "error.invalid-state",
                "operation exceeds the model's numeric domain: {detail}",
            )
            .with("detail", detail),
            BenchError::NonPositiveAmount => {
                Refusal::new("error.non-positive-amount", "amount must be positive")
            }
            BenchError::UnstockableKey(k) => Refusal::new(
                "error.unstockable-key",
                "nothing on the shelf is called '{key}' — it is neither a species nor a material",
            )
            .with("key", k),
            BenchError::StockExhausted {
                key,
                requested,
                remaining,
                unit,
            } => Refusal::new(
                "error.stock-exhausted",
                "the '{key}' bottle holds {remaining} {unit}, and {requested} {unit} was asked for",
            )
            .with("key", key)
            .with("unit", unit)
            .with_number("remaining", remaining.to_string())
            .with_number("requested", requested.to_string()),
            BenchError::BadFraction => {
                Refusal::new("error.bad-fraction", "fraction must be within 0..=1")
            }
            BenchError::SelfTransfer => Refusal::new(
                "error.self-transfer",
                "source and target vessel are the same",
            ),
            BenchError::VesselNotEmpty(v) => Refusal::new(
                "error.vessel-not-empty",
                "vessel {vessel} is not empty — transfer or dispose of its contents first",
            )
            .with("vessel", v),
            // The refusal has to say what to do about it. "Sealed" is a
            // fact; "open v1 first" is the next move, and a learner who is
            // told only the fact has to guess which of `open`, `remove`
            // and `decant` was meant.
            BenchError::VesselSealed(v) => Refusal::new(
                "error.vessel-sealed",
                "vessel {vessel} is closed — open {vessel} first, then discard it. Tipping a \
                 sealed vessel into the waste would empty a container that is still holding \
                 its own atmosphere, and the gas has to go somewhere you can see",
            )
            .with("vessel", v),
            BenchError::LastVessel => Refusal::new(
                "error.last-vessel",
                "the last vessel must stay on the bench",
            ),
            BenchError::BrokenVessel(v) => Refusal::new(
                "error.broken-vessel",
                "vessel {vessel} is broken and cannot be used",
            )
            .with("vessel", v),
            BenchError::NoSuchSpill => Refusal::new(
                "error.no-such-spill",
                "no spill exists at the requested destination",
            ),
            BenchError::SolidNotPresent { vessel, species } => Refusal::new(
                "error.solid-not-present",
                "vessel {vessel} contains no solid {species} to grind — grinding changes a \
                 solid's particle size, so it has to happen before the solid dissolves, not after",
            )
            .with("vessel", vessel)
            .with("species", species),
            BenchError::CentrifugeUnavailable(why) => Refusal::new(
                "error.centrifuge-unavailable",
                "centrifuge cannot run this vessel: {reason}",
            )
            .with("reason", why),
            BenchError::CentrifugeImbalance {
                sample_g,
                counterbalance_g,
                imbalance_g,
            } => Refusal::new(
                "error.centrifuge-imbalance",
                "centrifuge rotor is {imbalance_g} g out of balance (sample {sample_g} g, \
                 counterbalance {counterbalance_g} g); match within 0.10 g",
            )
            .with_number("imbalance_g", format!("{imbalance_g:.2}"))
            .with_number("sample_g", format!("{sample_g:.2}"))
            .with_number("counterbalance_g", format!("{counterbalance_g:.2}")),
            // The two nested error types keep their own English for now.
            // A pass-through key still gives the frame a place to live and
            // a translator somewhere to start; splitting `TransportError`
            // and `IntegrationError` into keys of their own is the same
            // exercise one layer down, and it is not this change.
            BenchError::Kinetics(e) => Refusal::new("error.kinetics", "{detail}").with("detail", e),
            // The one transport refusal a learner meets in ordinary use now
            // that a bench inlet is a finite feed by default (TR-006): it
            // has a key of its own, so it reads in the learner's language.
            BenchError::Transport(crate::transport::TransportError::InletExhausted {
                step,
                required_l,
                available_l,
            }) => Refusal::new(
                "error.transport-feed-exhausted",
                "the feed vessel holds {available_ml} mL of liquid but transport step {step} needs \
                 {required_ml} mL; the feed is a vessel on the bench and is debited by exactly what \
                 enters the column, so add more feed or declare 'reservoir' for an external \
                 constant-composition boundary",
            )
            .with("step", step)
            .with_number("available_ml", format!("{:.3}", available_l * 1000.0))
            .with_number("required_ml", format!("{:.3}", required_l * 1000.0)),
            BenchError::Transport(e) => {
                Refusal::new("error.transport", "{detail}").with("detail", e)
            }
        }
    }
}

impl std::fmt::Display for BenchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.refusal().render(crate::Locale::EN))
    }
}

impl std::error::Error for BenchError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            BenchError::Kinetics(e) => Some(e),
            BenchError::Transport(e) => Some(e),
            _ => None,
        }
    }
}

impl From<crate::kinetics::IntegrationError> for BenchError {
    fn from(e: crate::kinetics::IntegrationError) -> Self {
        BenchError::Kinetics(e)
    }
}

impl From<crate::transport::TransportError> for BenchError {
    fn from(e: crate::transport::TransportError) -> Self {
        BenchError::Transport(e)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Bench {
    pub vessels: Vec<Vessel>,
    pub log: Vec<LogEntry>,
    #[serde(default)]
    pub spills: Vec<SpillCompartment>,
    #[serde(default)]
    pub broken_vessels: Vec<VesselId>,
    /// BRD-002: how much of each shelf entry is left. Empty means every
    /// bottle is bottomless, which is what a sandbox wants and what every
    /// snapshot written before this field carried — hence `default`, so an
    /// older token still restores.
    #[serde(
        default,
        skip_serializing_if = "crate::stock::StockLedger::is_serialization_empty"
    )]
    pub stock: crate::stock::StockLedger,
}

/// How matter came to leave a vessel — which decides both what leaves and
/// what a safety veto can still do about it.
///
/// A tipped beaker loses its liquid and keeps its powder; a broken one
/// loses everything; a discard takes everything that is not gas, because
/// the gas above it belongs to the room and is vented where a reader can
/// see it go rather than filed silently into a bin.
///
/// The veto rule follows from the same distinction. A spill has already
/// happened by the time the screen sees it — the acid is on the floor
/// whatever the verdict — so a veto there can only warn loudly. A discard
/// has NOT happened yet, so a veto refuses, the way `add` refuses, and
/// nothing moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SpillKind {
    /// Poured or knocked over: the liquid goes, the powder stays.
    Poured,
    /// The container failed: everything in it is now outside it.
    Broken,
    /// Deliberate disposal into the waste ledger.
    Discarded,
}

impl SpillKind {
    fn takes(self, phase: Phase) -> bool {
        match self {
            SpillKind::Poured => matches!(phase, Phase::Liquid | Phase::Aqueous),
            SpillKind::Discarded => phase != Phase::Gas,
            SpillKind::Broken => true,
        }
    }

    /// Unresolved material portions have no `Phase`; only the poured case
    /// has to ask the recipe whether the portion runs out of the vessel.
    fn takes_unresolved(self, portion: &UnresolvedMaterialPortion) -> bool {
        match self {
            SpillKind::Poured => material::unresolved_portion_is_liquid(portion),
            SpillKind::Broken | SpillKind::Discarded => true,
        }
    }

    /// Whether a veto refuses the move rather than shouting about it.
    fn refusable(self) -> bool {
        matches!(self, SpillKind::Discarded)
    }
}

impl Default for Bench {
    fn default() -> Self {
        Self::new()
    }
}

impl Bench {
    /// A bench starts with one empty vessel — there is always something to
    /// pour into.
    pub fn new() -> Self {
        Bench {
            vessels: vec![Vessel::new(VesselId(0), "beaker")],
            log: Vec::new(),
            spills: Vec::new(),
            broken_vessels: Vec::new(),
            stock: crate::stock::StockLedger::default(),
        }
    }

    pub fn vessel(&self, id: VesselId) -> Result<&Vessel, BenchError> {
        self.vessels
            .iter()
            .find(|v| v.id == id)
            .ok_or(BenchError::NoSuchVessel(id))
    }

    pub fn spill(&self, destination: &SpillDestination) -> Option<&SpillCompartment> {
        self.spills
            .iter()
            .find(|spill| &spill.destination == destination)
    }

    pub fn is_broken(&self, vessel: VesselId) -> bool {
        self.broken_vessels.contains(&vessel)
    }

    fn vessel_mut(&mut self, id: VesselId) -> Result<&mut Vessel, BenchError> {
        self.vessels
            .iter_mut()
            .find(|v| v.id == id)
            .ok_or(BenchError::NoSuchVessel(id))
    }

    /// KID-15: a receiver a pour is aimed at, created if it is not there.
    ///
    /// `filter v1 v2` refused with "no vessel v2" until a learner worked out
    /// that `new` comes first. On a real bench you do not declare the jar
    /// before you pour into it — you put one under the funnel, which is what
    /// pouring *means*. So the three transfer verbs now bring their receiver
    /// into being at the moment they need it, and say so with the same
    /// `VesselCreated` event `new` emits, so nothing downstream can tell the
    /// difference between a jar the learner asked for and one the pour did.
    ///
    /// Only the *destination* is created. A pour out of a vessel that does
    /// not exist is still a refusal, because there is nothing to pour.
    fn ensure_destination(&mut self, id: VesselId, events: &mut Vec<Event>) {
        if self.vessels.iter().any(|v| v.id == id) {
            return;
        }
        if self.broken_vessels.contains(&id) {
            return;
        }
        self.vessels.push(Vessel::new(id, "beaker"));
        events.push(Event::VesselCreated { vessel: id });
    }

    /// Move a fraction of `from` into a spill compartment. `Ok(false)`
    /// means the safety screen refused a deliberate move; see [`SpillKind`].
    fn move_to_spill(
        &mut self,
        from: VesselId,
        destination: &SpillDestination,
        fraction: f64,
        kind: SpillKind,
        screen: &dyn SafetyScreen,
        events: &mut Vec<Event>,
    ) -> Result<bool, BenchError> {
        let source = self.vessel(from)?.clone();
        let eligible = |phase: Phase| kind.takes(phase);
        let moved = source
            .contents
            .iter()
            .filter(|portion| eligible(portion.phase))
            .map(|portion| {
                let mut moved = portion.clone();
                moved.moles.0 *= fraction;
                moved
            })
            .filter(|portion| portion.moles.0 > 1e-15)
            .collect::<Vec<_>>();
        let unresolved = source
            .unresolved_materials
            .iter()
            .filter(|portion| kind.takes_unresolved(portion))
            .map(|portion| {
                let mut moved = portion.clone();
                moved.amount *= fraction;
                moved
            })
            .filter(|portion| portion.amount > 1e-15)
            .collect::<Vec<_>>();

        let mut spill = self
            .spill(destination)
            .cloned()
            .unwrap_or_else(|| SpillCompartment::new(destination.clone(), source.temperature));
        // The same enthalpy balance the vessels use: a puddle that read a
        // different table from the beaker it came out of would not conserve
        // energy across a spill.
        let held = spill.temperature.0;
        let arriving = source.temperature.0;
        let settled =
            crate::solve::adiabatic_rest_temperature(held.min(arriving), held.max(arriving), |t| {
                crate::solve::portions_enthalpy(
                    spill
                        .contents
                        .iter()
                        .map(|portion| (&portion.species, portion.moles.0, portion.phase)),
                    held,
                    t,
                ) + crate::solve::portions_enthalpy(
                    moved
                        .iter()
                        .map(|portion| (&portion.species, portion.moles.0, portion.phase)),
                    arriving,
                    t,
                )
            });
        spill.temperature = settled;
        for portion in &moved {
            if let Some(existing) = spill.contents.iter_mut().find(|candidate| {
                candidate.species == portion.species && candidate.phase == portion.phase
            }) {
                existing.moles.0 += portion.moles.0;
            } else {
                spill.contents.push(portion.clone());
            }
        }
        spill.unresolved_materials.extend(unresolved.clone());
        if !spill.sources.contains(&from) {
            spill.sources.push(from);
        }
        let mut contributors = spill
            .contents
            .iter()
            .map(|portion| portion.species.clone())
            .collect::<Vec<_>>();
        contributors.sort_by(|a, b| a.0.cmp(&b.0));
        contributors.dedup();
        match screen.assess(&spill.as_vessel_probe()) {
            SafetyVerdict::Allow => {}
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } => events.push(Event::SpillHazard {
                destination: destination.clone(),
                severity,
                rule,
                hazard,
                real_world,
                contributors: contributors.clone(),
            }),
            SafetyVerdict::Veto { reason } => {
                if kind.refusable() {
                    events.push(Event::SafetyVeto { reason });
                    return Ok(false);
                }
                events.push(Event::SpillHazard {
                    destination: destination.clone(),
                    severity: crate::solve::Severity::Danger,
                    rule: String::new(),
                    hazard: reason,
                    real_world: "Do not touch the spill; follow the declared cleanup procedure."
                        .into(),
                    contributors,
                })
            }
        }

        // Only now, once the screen has let the move through: a refused
        // discard that had already announced its objects would be
        // describing a boundary nothing crossed.
        if !source.material_objects.is_empty() {
            events.push(Event::ObjectSpillBoundary {
                vessel: from,
                object_count: source.material_objects.len(),
            });
        }

        let source = self.vessel_mut(from)?;
        for portion in &mut source.contents {
            if eligible(portion.phase) {
                portion.moles.0 *= 1.0 - fraction;
            }
        }
        source.contents.retain(|portion| portion.moles.0 > 1e-15);
        for portion in &mut source.unresolved_materials {
            if kind.takes_unresolved(portion) {
                portion.amount *= 1.0 - fraction;
            }
        }
        source
            .unresolved_materials
            .retain(|portion| portion.amount > 1e-15);
        crate::hmix::excess_taken_from(source);
        if let Some(existing) = self
            .spills
            .iter_mut()
            .find(|item| item.destination == *destination)
        {
            *existing = spill;
        } else {
            self.spills.push(spill);
        }
        Ok(true)
    }

    fn recover_spill(
        &mut self,
        destination: &SpillDestination,
        to: VesselId,
        fraction: f64,
        screen: &dyn SafetyScreen,
        events: &mut Vec<Event>,
    ) -> Result<bool, BenchError> {
        let index = self
            .spills
            .iter()
            .position(|spill| spill.destination == *destination)
            .ok_or(BenchError::NoSuchSpill)?;
        let spill = self.spills[index].clone();
        let mut probe = self.vessel(to)?.clone();
        for portion in &spill.contents {
            probe.deposit(
                portion.species.clone(),
                Moles(portion.moles.0 * fraction),
                portion.phase,
            );
        }
        match screen.assess(&probe) {
            SafetyVerdict::Allow => {}
            SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } => events.push(Event::HazardWarning {
                severity,
                rule,
                hazard,
                real_world,
            }),
            SafetyVerdict::Veto { reason } => {
                events.push(Event::SafetyVeto { reason });
                return Ok(false);
            }
        }
        let receiver = self.vessel_mut(to)?;
        if matches!(receiver.thermal_mode, ThermalMode::Adiabatic) {
            let settled = adiabatic_mix_into(receiver, spill.temperature, |t| {
                portions_enthalpy(
                    spill.contents.iter().map(|portion| {
                        (&portion.species, portion.moles.0 * fraction, portion.phase)
                    }),
                    spill.temperature.0,
                    t,
                )
            });
            receiver.temperature = settled;
        }
        receiver.excess_enthalpy_j += crate::hmix::settled_heat(&spill.as_vessel_probe())
            .map_or(0.0, |heat| heat.at(spill.temperature.0) * fraction);
        for portion in &spill.contents {
            receiver.deposit(
                portion.species.clone(),
                Moles(portion.moles.0 * fraction),
                portion.phase,
            );
        }
        receiver
            .unresolved_materials
            .extend(spill.unresolved_materials.iter().map(|portion| {
                let mut moved = portion.clone();
                moved.amount *= fraction;
                moved
            }));
        for portion in &mut self.spills[index].contents {
            portion.moles.0 *= 1.0 - fraction;
        }
        self.spills[index]
            .contents
            .retain(|portion| portion.moles.0 > 1e-15);
        for portion in &mut self.spills[index].unresolved_materials {
            portion.amount *= 1.0 - fraction;
        }
        self.spills[index]
            .unresolved_materials
            .retain(|portion| portion.amount > 1e-15);
        if self.spills[index].contents.is_empty()
            && self.spills[index].unresolved_materials.is_empty()
        {
            self.spills.remove(index);
        }
        Ok(true)
    }

    /// Run one operator through the full loop with the default solver stack
    /// (physics + honesty, no chemistry engines) and a permissive screen.
    /// The returned events are also appended to the log.
    pub fn step(&mut self, op: Operator) -> Result<Vec<Event>, BenchError> {
        // The default numeric API refuses malformed typed input as an error.
        // Explicit solver callers retain the stock diagnostic event contract.
        if matches!(&op, Operator::Add { moles, .. } if !moles.0.is_finite()) {
            return Err(BenchError::NonPositiveAmount);
        }
        let mut default_stack = SolverStack::new(vec![
            Box::new(MixingEquilibrator),
            // EXP-25: the physics the gas tests read. A dissolved volatile
            // reaches an owned headspace here, so the path a learner types
            // — seal, add ammonia, test litmus — works on the core bench
            // and not only under the full stack.
            Box::new(crate::volatility::HeadspacePartitionEquilibrator),
            Box::new(crate::nonaqueous::NonAqueousEquilibrator),
            Box::new(crate::hmix::MixingEnthalpyEquilibrator),
            Box::new(HonestyEquilibrator),
        ]);
        self.step_with(op, &mut default_stack, &PermissiveScreen)
    }

    /// Run one operator with explicit solver and safety screen.
    pub fn step_with(
        &mut self,
        op: Operator,
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
    ) -> Result<Vec<Event>, BenchError> {
        let mut op = op;
        op.canonicalize_inputs();
        // One operator owns its continuation policy across every internal
        // dose/phase pass, even if those passes recapture StepStart.
        for vessel in &mut self.vessels {
            vessel.aqueous_heat = crate::vessel::AqueousHeatOwnership::WholeStep;
        }
        // Protect physical state and stock while keeping the append-only
        // journal cheap to restore. Solver-private state is outside this scope.
        let checkpoint = (
            self.vessels.clone(),
            self.spills.clone(),
            self.broken_vessels.clone(),
            self.stock.clone(),
            self.log.len(),
        );
        let result =
            self.step_with_inner(op.clone(), solver, screen)
                .and_then(|(events, disposition)| {
                    if disposition == ApplyDisposition::Unchanged
                        || events
                            .iter()
                            .any(|event| matches!(event, Event::SafetyVeto { .. }))
                    {
                        self.vessels = checkpoint.0.clone();
                        self.spills = checkpoint.1.clone();
                        self.broken_vessels = checkpoint.2.clone();
                        self.stock = checkpoint.3.clone();
                        self.log.truncate(checkpoint.4);
                        let vetoed = events
                            .iter()
                            .any(|event| matches!(event, Event::SafetyVeto { .. }));
                        let events: Vec<_> = events
                            .into_iter()
                            .filter(|event| !vetoed || matches!(event, Event::SafetyVeto { .. }))
                            .collect();
                        self.log.push(LogEntry {
                            step: self.log.len(),
                            operator: op,
                            events: events.clone(),
                        });
                        return Ok(events);
                    }
                    self.validate_numeric_state()?;
                    // What crossed the open boundary this step is what the
                    // eye sees bubbling and what a splint at the mouth meets.
                    let advanced = self
                        .vessels
                        .iter()
                        .zip(checkpoint.0.iter())
                        .map(|(now, before)| now.elapsed_seconds - before.elapsed_seconds)
                        .fold(0.0f64, f64::max);
                    crate::gas_boundary::record(&mut self.vessels, &events, advanced);
                    Ok(events)
                });
        if result.is_err() {
            self.vessels = checkpoint.0;
            self.spills = checkpoint.1;
            self.broken_vessels = checkpoint.2;
            self.stock = checkpoint.3;
            self.log.truncate(checkpoint.4);
        }
        for vessel in &mut self.vessels {
            vessel.aqueous_heat = crate::vessel::AqueousHeatOwnership::WholeStep;
        }
        result
    }

    fn validate_numeric_state(&self) -> Result<(), BenchError> {
        let errors: Vec<_> = self
            .vessels
            .iter()
            .flat_map(crate::delta::StateDelta::validate_state)
            .chain(self.spills.iter().flat_map(|spill| {
                crate::delta::StateDelta::validate_state(&spill.as_vessel_probe())
            }))
            .collect();
        if errors.is_empty() {
            Ok(())
        } else {
            Err(BenchError::InvalidState(
                errors
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("; "),
            ))
        }
    }

    fn step_with_inner(
        &mut self,
        op: Operator,
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
    ) -> Result<(Vec<Event>, ApplyDisposition), BenchError> {
        if let Operator::Titrate { .. } = &op {
            return self
                .titrate_loop(op, solver, screen)
                .map(|events| (events, ApplyDisposition::Reequilibrate));
        }
        let dose_before = if matches!(
            &op,
            Operator::Add { .. }
                | Operator::AddSolution { .. }
                | Operator::AddMaterial { .. }
                | Operator::Dilute { .. }
        ) {
            op_touches(&op)
                .into_iter()
                .filter_map(|id| self.vessel(id).ok().map(|vessel| (id, vessel.clone())))
                .collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let temperature_before = match &op {
            Operator::Ignite { vessel } => self.vessel(*vessel)?.temperature,
            _ => Kelvin::STANDARD,
        };
        // Pre-operator snapshots for bounded local/apparatus observations.
        // `wait` touches the whole bench; other operators touch their own
        // named vessels.
        let local_before: Vec<(VesselId, Vessel)> = match &op {
            Operator::Wait { .. } => self.vessels.iter().map(|v| (v.id, v.clone())).collect(),
            _ => op_touches(&op)
                .into_iter()
                .filter_map(|id| self.vessel(id).ok().map(|v| (id, v.clone())))
                .collect(),
        };
        // Snapshot source vessels before apply for MIX routing.
        let mix_sources = match &op {
            Operator::Mix {
                a,
                b,
                into,
                fraction_a,
                fraction_b,
            } => {
                let snap_a = self.vessel(*a)?.clone();
                let snap_b = self.vessel(*b)?.clone();
                Some((*into, snap_a, *fraction_a, snap_b, *fraction_b))
            }
            _ => None,
        };
        let curdling_before = op_touches(&op)
            .into_iter()
            .filter_map(|id| {
                self.vessel(id).ok().map(|vessel| {
                    (
                        id,
                        crate::curdling::observe(vessel)
                            .map(|curds| curds.formed_fraction)
                            .unwrap_or(0.0),
                    )
                })
            })
            .collect::<Vec<_>>();
        let gel_before = op_touches(&op)
            .into_iter()
            .filter_map(|id| {
                self.vessel(id).ok().map(|vessel| {
                    (
                        id,
                        crate::gel::observe(vessel)
                            .map(|gel| gel.gelled_fraction)
                            .unwrap_or(0.0),
                    )
                })
            })
            .collect::<Vec<_>>();
        // GUI-106: the word for the liquid in each touched vessel, before
        // the operator.
        //
        // The same before/after shape the three observers below already
        // use, asked of the one thing the lv1 gap sentence claims:
        // "nothing visible happens in {vessel}".
        //
        // The COLOUR WORD and not the whole observation, and the
        // difference decides two cases that look alike. Dropping a lump
        // of iron into water changes the observation — there is now iron
        // in the beaker — and changes nothing about how the water looks;
        // that vessel's gap note is K17's, the one the lv1 sentence was
        // written for, and it must keep it. Stirring cornstarch into
        // Lugol takes the liquid from brown to blue-black, and a note
        // saying nothing visible happened stands one line above the
        // lesson's whole point.
        //
        // `liquid_colour_word_of` is the bench's own existing answer to
        // "the one word a person would use for the liquid in this
        // vessel" — EXP-39's self-indicating endpoint reads it and
        // nothing else — so this asks the same question the titration
        // already asks, rather than inventing a second notion of visible.
        let seen_before = match &op {
            // A `wait` advances the whole bench, so every vessel is a
            // vessel this step may have changed the look of — the same
            // widening `touched` makes below, made here because the
            // "before" has to be read before `apply` runs.
            Operator::Wait { .. } => self.vessels.iter().map(|v| v.id).collect::<Vec<_>>(),
            _ => op_touches(&op),
        }
        .into_iter()
        .filter_map(|id| {
            self.vessel(id)
                .ok()
                .map(|vessel| (id, liquid_colour_word_of(vessel)))
        })
        .collect::<Vec<_>>();
        let named_before = seen_before
            .iter()
            .filter_map(|(id, _)| {
                let word = crate::appearance::seen_liquid_word(self.vessel(*id).ok()?)?;
                Some((*id, word))
            })
            .collect::<Vec<_>>();
        // For the hazards that only the solved liquid can show.
        let unsettled = match &op {
            Operator::Wait { .. } => self.vessels.clone(),
            _ => op_touches(&op)
                .into_iter()
                .filter_map(|id| self.vessel(id).ok().cloned())
                .collect::<Vec<_>>(),
        };
        let swelling_before = op_touches(&op)
            .into_iter()
            .filter_map(|id| {
                self.vessel(id).ok().map(|v| {
                    (
                        id,
                        crate::swelling::observe(v)
                            .map(|seen| seen.retained_water_g)
                            .unwrap_or(0.0),
                    )
                })
            })
            .collect::<Vec<_>>();
        let glow_before = op_touches(&op)
            .into_iter()
            .filter_map(|id| {
                self.vessel(id).ok().map(|v| {
                    (
                        id,
                        crate::chemiluminescence::observe(v)
                            .map(|seen| seen.relative_intensity)
                            .unwrap_or(0.0),
                    )
                })
            })
            .collect::<Vec<_>>();
        // The step's starting point for the energy ledger, read before the
        // operator has touched anything. `deliver_remaining_heat` needs the
        // temperature to keep offering the dose, and the report at the end
        // needs the enthalpy to say how much of what was delivered is still
        // warmth in the flask rather than chemistry that has been paid for.
        let heat_start = match &op {
            Operator::Heat { vessel, .. } => self
                .vessel(*vessel)
                .ok()
                .map(|v| (*vessel, v.temperature, v.enthalpy().0)),
            _ => None,
        };
        let mut disposition = ApplyDisposition::Reequilibrate;
        let mut mixed_in = Vec::new();
        if let Operator::Wait { seconds } = &op {
            for vessel in &mut self.vessels {
                // A liquid that just boiled has no pH on record; a rate that
                // depends on it would stand still for the whole wait. Take the pH
                // just below the boil, where the liquid is once it cools.
                if vessel.solution.is_none() && crate::kinetics::a_rate_needs_the_ph(vessel) {
                    let mut trial = vessel.clone();
                    trial.temperature.0 = (trial.temperature.0 - 0.1).min(373.0);
                    trial.step_start = Some(crate::vessel::StepStart::capture(&trial));
                    trial.zero_time_dose = false;
                    if solver.applies(&trial) && solver.equilibrate(&mut trial).is_ok() {
                        vessel.solution = trial.solution;
                    }
                }
            }
            // Mixing is over in minutes and its precipitation is instant; the
            // rate laws of the wait then see the mixed liquid.
            for vessel in &mut self.vessels {
                if !crate::electrochem::mix_bulk_zones(vessel, *seconds) {
                    continue;
                }
                if !solver.applies(vessel) {
                    vessel.solution = None;
                    continue;
                }
                match solver.equilibrate(vessel) {
                    Ok(more) => mixed_in.extend(more),
                    Err(e) => mixed_in.push(Event::SolverFailed {
                        reason: e.owned_reason().cloned().map(Box::new),
                        vessel: vessel.id,
                        solver: solver.name().to_string(),
                        detail: e.to_string(),
                    }),
                }
                crate::food::precipitate_prussian_blue_from_solution(vessel, &mut mixed_in);
                crate::iron_ferrocyanide::settle(vessel, &mut mixed_in);
            }
        }
        let mut events = self.apply(&op, solver, screen, &mut disposition)?;
        if !mixed_in.is_empty() {
            mixed_in.append(&mut events);
            events = mixed_in;
        }
        if disposition == ApplyDisposition::Unchanged {
            self.log.push(LogEntry {
                step: self.log.len(),
                operator: op,
                events: events.clone(),
            });
            return Ok((events, disposition));
        }
        // Bounded ambient electrode chemistry (copper-ammonia on damp paper,
        // ammoniacal peroxide copper etch/decomposition) runs on contact
        // additions and elapsed steps, before the aqueous solve so the
        // dissolved copper is speciated normally.
        let ambient_phase = match &op {
            Operator::Add { .. }
            | Operator::AddSolution { .. }
            | Operator::AddMaterial { .. }
            | Operator::Dilute { .. } => Some(crate::electrochem::AmbientPhase::Contact),
            Operator::Wait { seconds } if *seconds > 0.0 => {
                Some(crate::electrochem::AmbientPhase::Elapsed { seconds: *seconds })
            }
            Operator::Stir { .. } => Some(crate::electrochem::AmbientPhase::Stirred),
            _ => None,
        };
        if let Some(phase) = ambient_phase {
            let ids: Vec<VesselId> = match &op {
                Operator::Wait { .. } => self.vessels.iter().map(|v| v.id).collect(),
                _ => op_touches(&op),
            };
            for id in ids {
                let mut local = Vec::new();
                if let Ok(vessel) = self.vessel_mut(id) {
                    crate::electrochem::ambient_step(vessel, phase, &mut local);
                }
                events.extend(local);
            }
        }
        self.dissolve_lumps(&op, solver, &mut events);
        self.validate_numeric_state()?;
        if matches!(&op, Operator::Wait { seconds } if *seconds > 0.0) {
            for vessel in &self.vessels {
                events.extend(solver.time_boundaries(vessel));
            }
        }
        // Waiting advances the whole bench, so every vessel is re-settled.
        let touched: Vec<VesselId> = match &op {
            Operator::Wait { .. } => self.vessels.iter().map(|v| v.id).collect(),
            _ => op_touches(&op),
        };

        // Classical alkaline discharge of Prussian blue before the aqueous
        // solve (paper spot tests and the iron-cyanide sequence).
        for id in touched.iter().copied() {
            if let Some(removed) =
                crate::curated::dissolve_prussian_blue_with_carbonate(self.vessel_mut(id)?)
            {
                events.push(Event::Dissolved {
                    vessel: id,
                    species: SpeciesId::new("Prussian_blue"),
                    moles: removed,
                });
            }
        }
        // Re-equilibrate every vessel the operator touched (v0: mutating ops
        // touch at most two). A touched vessel's previous solution
        // characterisation is stale by definition; the solver stack either
        // recomputes it or the honesty pass reports the gap.
        let mut committed_gas_endpoint = false;
        for id in touched.iter().copied() {
            let vessel = self.vessel_mut(id)?;
            let carbonate_dose = dose_before
                .iter()
                .find(|(owner, _)| *owner == id)
                .and_then(|(_, before)| crate::carbonate_endpoint::prepare(before, vessel));
            vessel.mark_liquid_contact();
            vessel.solution = None;
            // The step's own "before": the operator applied, no solver run.
            // A solver that prices heat over the step reads this rather
            // than its own call-start (see `Vessel::step_start`).
            let mut start = crate::vessel::StepStart::capture(vessel);
            if let Operator::Wait { seconds } = &op {
                start.heat_kept = crate::clock::heat_share_kept(vessel, *seconds);
            }
            vessel.step_start = Some(start);
            // Every operation without a positive duration has the same gas
            // boundary: separation and native MIX cannot spend time diffusing
            // CO2 to room air any more than an addition can. Set this before
            // either solver entry point, including the native MIX shortcut.
            let zero_time = !matches!(
                &op,
                Operator::Wait { seconds }
                    | Operator::Stir { seconds, .. }
                    | Operator::Electrolyse { seconds, .. }
                    | Operator::Centrifuge { seconds, .. }
                    if *seconds > 0.0
            ) && matches!(vessel.headspace, Headspace::Open);
            vessel.zero_time_dose = zero_time;
            vessel.co2_film_boundary = matches!(vessel.headspace, Headspace::Open);
            // For MIX, try native solver mixing on the target vessel.
            if let Some((mix_into, ref snap_a, frac_a, ref snap_b, frac_b)) = mix_sources {
                if id == mix_into {
                    if let Some(result) = solver.mix(vessel, snap_a, frac_a, snap_b, frac_b) {
                        match result {
                            Ok(mut more) => {
                                events.append(&mut more);
                                vessel.refresh_pressure();
                                vessel.zero_time_dose = false;
                                vessel.co2_film_boundary = false;
                                vessel.step_start = None;
                                vessel.heat_input = None;
                                continue;
                            }
                            Err(_) => {
                                // MIX failed; fall through to normal equilibrate.
                            }
                        }
                    }
                }
            }
            if solver.applies(vessel) {
                vessel.zero_time_dose = zero_time;
                let mut outcome = solver.equilibrate(vessel);
                // The redox and nitrous acid rules ran before anyone knew the acid of this
                // step. If it lets one of them go now, solve once more, and
                // price that from here on: the heat so far is charged.
                if let Ok(more) = &mut outcome {
                    if crate::potential_redox::acid_lets_one_go(vessel)
                        || crate::nitrogen_oxides::fires(vessel)
                    {
                        vessel.step_start = Some(crate::vessel::StepStart::capture(vessel));
                        match solver.equilibrate(vessel) {
                            Ok(mut then) => more.append(&mut then),
                            Err(error) => outcome = Err(error),
                        }
                    }
                }
                if let (Some(dose), Ok(more)) = (carbonate_dose, &mut outcome) {
                    if let Some(aqueous) = solver.trusted_aqueous_readback() {
                        match crate::carbonate_endpoint::run(vessel, dose, aqueous, more) {
                            Ok(Some(mut endpoint)) => {
                                more.append(&mut endpoint);
                                committed_gas_endpoint = true;
                            }
                            Ok(None) => {}
                            Err(error) => more.push(Event::SolverFailed {
                                vessel: id,
                                solver: solver.name().to_string(),
                                reason: error.owned_reason().cloned().map(Box::new),
                                detail: error.to_string(),
                            }),
                        }
                    }
                }
                match outcome {
                    Ok(mut more) => events.append(&mut more),
                    Err(e) => events.push(Event::SolverFailed {
                        reason: e.owned_reason().cloned().map(Box::new),
                        vessel: id,
                        solver: solver.name().to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            crate::food::precipitate_prussian_blue_from_solution(vessel, &mut events);
            crate::iron_ferrocyanide::settle(vessel, &mut events);
            crate::anthocyanin_sulfite::settle(vessel, &mut events);
            crate::food::sequester_hardness_after_solve(vessel, &mut events);
            vessel.zero_time_dose = false;
            vessel.metal_reach.clear();
            vessel.step_seconds = 0.0;
            vessel.nitrous_seconds = 0.0;
            vessel.step_start = None;
            vessel.heat_input = None;
            vessel.ignition = false;
            vessel.lit_from = None;
            vessel.refresh_pressure();
            // A dose of heat is offered in passes, and the solver above has
            // just had the first of them. What happens next depends on
            // whether the contents did anything with it, which only the
            // solver can say — so the rest of the delivery lives here,
            // where the solver is in scope, rather than in `apply`.
            if heat_start.is_some_and(|(heated, _, _)| heated == id) {
                self.deliver_remaining_heat(id, solver, &mut events);
            }
            self.vessel_mut(id)?.co2_film_boundary = false;
            let vessel = self.vessel_mut(id)?;
            crate::protein::record_heat_history(vessel);
            if let Some(moles) = crate::soap::acidify_soap(vessel) {
                events.push(Event::ReactionOccurred {
                    vessel: id,
                    equation: format!(
                        "fatty-acid soap + H⁺ → insoluble fatty acid ({moles:.4} mol) precipitated"
                    ),
                });
            }
            if crate::electrochem::recover_precipitated_brine_salt(vessel).is_some() {
                // The fallback expanded-activity model can deposit Halite
                // outside its validated domain; undo both the solid and its
                // spurious precipitation narration.
                events.retain(|event| {
                    !matches!(
                        event,
                        Event::Precipitated { vessel, species, .. }
                            if *vessel == id && species.0 == "NaCl"
                    )
                });
            }
            // Water that was held liquid by the pressure flashes the moment
            // the glass is gone. Only that: the room's air drifting in to
            // what is hot takes time.
            if self.vent_if_burst(id, &mut events) {
                let vessel = self.vessel_mut(id)?;
                events.extend(crate::solve::flash_after_burst(vessel));
                vessel.refresh_pressure();
            }
        }

        if committed_gas_endpoint {
            coalesce_external_gas_crossings(&mut events);
        }
        crate::combustion::tell_flame_once(&mut events);

        // A dose offered in passes is one act of heating, not eight. Fold
        // the repeats back into a single account of the step, then say how
        // much of what actually crossed is still warmth in the flask.
        if let Some((heated, temperature_before, enthalpy_before)) = heat_start {
            let passes = events
                .iter()
                .find_map(|event| match event {
                    Event::EnergyTransferred {
                        vessel,
                        heating: true,
                        passes,
                        ..
                    } if *vessel == heated => Some(*passes),
                    _ => None,
                })
                .unwrap_or(1);
            // A dose that fitted under the flame in one go has nothing to
            // fold, and folding it anyway would quietly rewrite every step
            // that was already right.
            if passes > 1 {
                coalesce_heat_passes(heated, &mut events);
            }
            // "Warmth the vessel still holds" is Cp·ΔT over the step on the
            // contents as they END. An enthalpy difference said −6.95 kJ of
            // warmth for a beaker that boiled at 100 °C throughout: the
            // water that left as steam took its heat capacity with it, and
            // the difference booked that as the vessel cooling.
            let (sensible, final_temperature) = self
                .vessel(heated)
                .map(|v| {
                    (
                        v.energy_between(temperature_before.0, v.temperature.0),
                        v.temperature,
                    )
                })
                .unwrap_or((0.0, temperature_before));
            let _ = enthalpy_before;
            if let Some(Event::EnergyTransferred { sensible_j, .. }) =
                events.iter_mut().find(|event| {
                    matches!(event, Event::EnergyTransferred { vessel, heating: true, .. }
                        if *vessel == heated)
                })
            {
                *sensible_j = sensible;
            }
            // The equilibrium the step reports is where the vessel ENDS.
            // Folding the passes kept the last pass that had chemistry to
            // report, and a final pass that merely re-warmed the products
            // to the flame said nothing — so the line read 1057 °C over a
            // crucible standing at 1500.
            if let Some(Event::ThermalEquilibrium { temperature, .. }) =
                events.iter_mut().find(|event| {
                    matches!(event, Event::ThermalEquilibrium { vessel, .. } if *vessel == heated)
                })
            {
                *temperature = final_temperature;
            }
        }

        for before in &unsettled {
            let Ok(after) = self.vessel(before.id) else {
                continue;
            };
            let warned = events
                .iter()
                .filter_map(|event| match event {
                    Event::HazardWarning { rule, .. } => Some(rule.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>();
            if let SafetyVerdict::Warn {
                severity,
                rule,
                hazard,
                real_world,
            } = screen.assess_settled(before, after, &warned)
            {
                events.push(Event::HazardWarning {
                    severity,
                    rule,
                    hazard,
                    real_world,
                });
            }
        }

        for id in touched.iter().copied() {
            let before = curdling_before
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, fraction)| *fraction)
                .unwrap_or(0.0);
            let Some(after) = self.vessel(id).ok().and_then(crate::curdling::observe) else {
                continue;
            };
            if after.formed_fraction > before + 1e-9 {
                events.push(Event::CurdlingChanged {
                    vessel: id,
                    material: after.material,
                    from_formed_fraction: before,
                    to_formed_fraction: after.formed_fraction,
                    separation_progress: after.separation_progress,
                    curd_solids_mass_g: after.curd_solids_mass_g,
                    acid_species: SpeciesId::new(&after.acid_species),
                    acid_moles: Moles(after.acid_moles),
                });
            }
        }

        for event in &events {
            if let Event::SolutionCharacterized { vessel: id, ph, .. } = event {
                if ph.is_finite() {
                    if let Ok(vessel) = self.vessel_mut(*id) {
                        vessel.last_settled_ph = Some(*ph);
                    }
                }
            }
        }
        for id in touched.iter().copied() {
            if let Ok(vessel) = self.vessel_mut(id) {
                crate::food::after_step(vessel, &events);
            }
        }

        crate::apparatus_geometry::update_luminol_acid_quench(
            &mut self.vessels,
            &op,
            &local_before,
        );
        for id in touched.iter().copied() {
            let before = swelling_before
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, value)| *value)
                .unwrap_or(0.0);
            if let Some(after) = self.vessel(id).ok().and_then(crate::swelling::observe) {
                if !matches!(op, Operator::Wait { .. }) && after.retained_water_g > before + 1e-9 {
                    events.push(Event::PolymerSwelled {
                        vessel: id,
                        dry_polymer_g: after.dry_polymer_g,
                        retained_water_g: after.retained_water_g,
                        swelling_ratio_g_per_g: after.swelling_ratio_g_per_g,
                        capacity_g_per_g: after.capacity_g_per_g,
                        saturated: after.saturated,
                    });
                }
            }
            let before = glow_before
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, value)| *value)
                .unwrap_or(0.0);
            if let Ok(vessel) = self.vessel_mut(id) {
                if vessel.food_state.glow_started_at.is_none()
                    && crate::chemiluminescence::observe(vessel).is_some()
                {
                    vessel.food_state.glow_started_at = Some(vessel.elapsed_seconds);
                }
                if let Some(after) = crate::chemiluminescence::observe(vessel) {
                    if (after.relative_intensity - before).abs() > 1e-9 {
                        events.push(Event::ChemiluminescenceObserved {
                            vessel: id,
                            relative_intensity: after.relative_intensity,
                            half_life_s: after.half_life_s,
                            elapsed_s: after.elapsed_s,
                            temperature: Kelvin(after.temperature_k),
                            oxidant_moles: Moles(after.oxidant_moles),
                        });
                    }
                }
            }
        }

        // KID-11: foam is a property of gas meeting a surfactant, and it
        // used to be a property of one reaction id. The trap lives here
        // rather than in `advance_vessel_time` because the gas that makes a
        // volcano erupt leaves during the solver pass of the ADD step —
        // there is no `wait` in a volcano, and by the next one the carbon
        // dioxide is long gone from the ledger.
        let foam_seconds = match &op {
            Operator::Wait { seconds } => seconds.max(0.0),
            Operator::Stir { seconds, .. } => seconds.max(0.0),
            _ => 0.0,
        };
        let mut foam_events: Vec<(usize, Event)> = Vec::new();
        for id in touched.iter().copied() {
            let (gas, after) = gas_made_this_step(&events, id);
            // Nothing new to trap and no time to drain is not a foam
            // event. Without this, a vessel that had once foamed would
            // report its unchanged foam again on every later `look`,
            // which is noise in the log and churn in the goldens — the
            // old call site got this for free by running only on `stir`
            // and `wait`.
            if gas <= 0.0 && foam_seconds <= 0.0 {
                continue;
            }
            let Ok(vessel) = self.vessel_mut(id) else {
                continue;
            };
            let Some(foam) = crate::foam::advance(vessel, foam_seconds, gas) else {
                continue;
            };
            if foam.volume_liters >= 1e-6 || vessel.foam.peak_volume_liters > 0.0 {
                let at = after.map(|index| index + 1).unwrap_or(events.len());
                foam_events.push((
                    at,
                    Event::FoamChanged {
                        vessel: id,
                        trapped_gas_liters: foam.trapped_gas_liters,
                        volume_liters: foam.volume_liters,
                        height_cm: foam.height_cm,
                        overflow_liters: foam.overflow_liters,
                        half_life_seconds: foam.half_life_seconds,
                    },
                ));
            }
        }
        // Insert from the back so earlier positions stay valid.
        foam_events.sort_by_key(|(at, _)| std::cmp::Reverse(*at));
        for (at, event) in foam_events {
            events.insert(at.min(events.len()), event);
        }

        // H7: a basic oxide or hydroxide that an acid takes into solution
        // is a reaction, not only a dissolution — `CuO + H2SO4` used to say
        // "copper(II) oxide dissolved" and nothing more. The equation is
        // derived from the speciation the step left behind
        // (`ionic::acid_dissolution_equation`) and told right after the
        // dissolution it explains.
        let mut dissolution_equations: Vec<(usize, Event)> = Vec::new();
        for (index, event) in events.iter().enumerate() {
            let Event::Dissolved {
                vessel,
                species,
                moles,
            } = event
            else {
                continue;
            };
            if moles.0 < crate::OBSERVABLE_MOLES {
                continue;
            }
            let Ok(state) = self.vessel(*vessel) else {
                continue;
            };
            if let Some(equation) = crate::ionic::acid_dissolution_equation(state, species) {
                let already = events.iter().any(|e| {
                    matches!(e, Event::ReactionOccurred { vessel: v, equation: q }
                        if v == vessel && *q == equation)
                });
                if !already {
                    dissolution_equations.push((
                        index + 1,
                        Event::ReactionOccurred {
                            vessel: *vessel,
                            equation,
                        },
                    ));
                }
            }
        }
        for (at, event) in dissolution_equations.into_iter().rev() {
            events.insert(at.min(events.len()), event);
        }

        // KID-13: gas leaving the liquid is what the dancing raisin rides.
        // The trigger is the gas, not the clock — this bench degasses a
        // glass in one step, so the moment to say it is the moment the
        // bubbles appear, which is when the fizzy water meets the raisin.
        for id in touched.iter().copied() {
            let evolving = events.iter().any(|event| {
                matches!(event, Event::GasEvolved { vessel, moles, .. }
                    if *vessel == id && moles.0 >= crate::OBSERVABLE_MOLES)
            });
            if !evolving {
                continue;
            }
            let Some(ride) = self.vessel(id).ok().and_then(crate::buoyancy::observe) else {
                continue;
            };
            events.push(Event::BubbleRide {
                vessel: id,
                object: ride.material,
                object_density_g_per_ml: ride.object_density_g_per_ml,
                liquid_density_g_per_ml: ride.liquid_density_g_per_ml,
                lift_gas_fraction: ride.lift_gas_fraction,
            });
        }

        for id in touched.iter().copied() {
            let before = gel_before
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, fraction)| *fraction)
                .unwrap_or(0.0);
            let Some(after) = self.vessel(id).ok().and_then(crate::gel::observe) else {
                continue;
            };
            // Said when it sets and when it sets visibly firmer. The share of
            // borate moves by a hair with every solve.
            let set = before <= 1e-9 && after.gelled_fraction > 1e-9;
            if set || after.gelled_fraction > before + GEL_VISIBLY_FIRMER {
                events.push(Event::GelFormed {
                    vessel: id,
                    polymer: SpeciesId::new(after.polymer),
                    crosslinker: SpeciesId::new(after.crosslinker),
                    from_gelled_fraction: before,
                    to_gelled_fraction: after.gelled_fraction,
                    polymer_grams: after.polymer_grams,
                    crosslinker_moles: Moles(after.crosslinker_moles),
                });
            }
        }

        // A temperature announced mid-step may be overtaken by a later
        // solver: a phase change pins the vessel at its transition point,
        // so "cooled to -71 C" becomes false when the water froze at 0 C
        // and stayed there. Correct the last reading per vessel to the
        // temperature the vessel actually ended at, and drop it if nothing
        // moved after all.
        for id in touched.iter().copied() {
            let Ok(actual) = self.vessel(id).map(|v| v.temperature) else {
                continue;
            };
            // Nor was a boiling solution ever as hot as the heat on its way
            // into steam would have made it: only the start and the end are
            // temperatures it had.
            let boiled = events.iter().any(|e| {
                matches!(e, Event::StateChanged { vessel, from: Phase::Liquid, to: Phase::Gas, .. }
                    if *vessel == id)
            });
            if boiled {
                let mut first = true;
                events.retain(|e| {
                    let told =
                        matches!(e, Event::TemperatureChanged { vessel, .. } if *vessel == id);
                    !told || std::mem::take(&mut first)
                });
            }
            // A coupled solver can leave a trailing provisional event whose
            // `from` already equals the settled temperature.  Correcting
            // that event turns it into a no-op; after removing it, the
            // preceding temperature event becomes the final announcement
            // and must be reconciled too.  Continue until the last surviving
            // announcement describes a real move to the exposed state.
            while let Some(i) = events.iter().rposition(
                |e| matches!(e, Event::TemperatureChanged { vessel, .. } if *vessel == id),
            ) {
                if let Event::TemperatureChanged { from, to, .. } = &mut events[i] {
                    *to = actual;
                    let stale = (from.0 - to.0).abs() < 0.01;
                    if stale {
                        events.remove(i);
                        continue;
                    }
                }
                break;
            }
        }

        // A spark held to something that will not burn leaves nothing
        // behind: put the vessel back as it was, and say so.
        if let Operator::Ignite { vessel } = &op {
            // Did anything BURN? Only a combustion engine may say so, and
            // both of them — CEA's Gibbs minimisation and the curated fuel
            // table — say it the same way: a `ThermalEquilibrium` carrying
            // the energy the reaction released. Reading "something was
            // consumed or a gas came off" as fire was wrong: a beaker of
            // vinegar and baking soda fizzes on every step whether a match
            // is held over it or not, and that CO₂ was taken as ignition,
            // so the spark's 1200 K stayed, the water boiled and a lesson
            // logged "388 °C" over a beaker nothing in which can burn. What
            // fizzes is not what burns; the acid-base step's products are
            // kept (they were coming anyway) and only the flame is undone.
            let caught = events.iter().any(|e| {
                matches!(
                    e,
                    Event::ThermalEquilibrium {
                        reaction_energy_j: Some(released),
                        ..
                    } if *released > 0.0
                )
            });
            // A chemistry solver may quantify the heat released using its
            // own thermodynamic model. Carry that number on the ignition
            // event itself so every host can scale the flame without
            // reverse-engineering temperature or composition changes.
            let reaction_energy_j = events.iter().find_map(|event| match event {
                Event::ThermalEquilibrium {
                    reaction_energy_j, ..
                } => *reaction_energy_j,
                _ => None,
            });
            // The spark route (`combustion::flame_at_spark`) committed the
            // burn itself. A later equilibrium solver that declines the
            // closed boundary is then describing its own abstention, and
            // printed beside a committed burn it contradicts the ledger.
            // Drop it.
            let spark_burned = events.iter().any(|e| {
                matches!(
                    e,
                    Event::ThermalEquilibrium {
                        reaction_energy_j: Some(released),
                        provenance,
                        ..
                    } if *released > 0.0
                        && provenance.dataset == combustion::SPARK_FLAME_DATASET
                )
            });
            if spark_burned {
                events.retain(|e| {
                    !matches!(
                        e,
                        Event::NotYetModeled {
                            reason: Some(reason),
                            ..
                        } if reason.key == "not-modeled.cea-open-atmosphere-required"
                    )
                });
            }
            if caught {
                if let Some(Event::Ignited { energy_j, .. }) = events
                    .iter_mut()
                    .find(|event| matches!(event, Event::Ignited { .. }))
                {
                    *energy_j = reaction_energy_j;
                }
            }
            // Asked *before* the revert, while the vessel is still at flame
            // temperature: that is the state whose flammability was — or
            // was not — evaluated.
            let examined = self
                .vessel(*vessel)
                .map(|v| solver.chemistry_applies(v))
                .unwrap_or(false);
            if !caught {
                let mut refrozen = Vec::new();
                if let Ok(v) = self.vessel_mut(*vessel) {
                    v.temperature = temperature_before;
                    // The flame's heat is gone, so what it melted freezes
                    // back: see `phase_route::refreeze_flame_melts`.
                    refrozen = crate::phase_route::refreeze_flame_melts(v, &events);
                }
                events.retain(|e| {
                    !matches!(
                        e,
                        Event::Ignited { .. }
                            | Event::TemperatureChanged { .. }
                            | Event::ThermalEquilibrium { .. }
                    )
                });
                events.extend(refrozen);
                // It would not burn — but a metal salt still colours the
                // flame, which is the flame test and worth seeing. Every
                // cation with emission data is reported (`flame`).
                let painted = self
                    .vessel(*vessel)
                    .map(|v| crate::flame::flame_events(*vessel, &v.contents).0)
                    .unwrap_or_default();
                match painted.is_empty() {
                    false => events.extend(painted),
                    // "Nothing ignited" is a claim about the substance, and
                    // we may only make it if an engine actually looked.
                    // Ethanol has no condensed form in the NASA data, so
                    // the thermal solver never engages — and reporting that
                    // silence as "it does not burn" would be a false
                    // observation dressed as a result.
                    // The spark route already said which absence this
                    // is (a fuel gas outside its flammability limits).
                    // A smothered flame (`FlameStarved`) has said so too,
                    // and the spark route resolves it at room temperature,
                    // where no solver would claim to have examined it.
                    true if events.iter().any(|event| {
                        matches!(
                            event,
                            Event::DidNotIgnite { .. } | Event::FlameStarved { .. }
                        )
                    }) => {}
                    true if !examined => events.push(Event::not_modeled(
                                                         *vessel,
                                                         crate::ops::NotModelledCause::NoSolver,
                                                         Phrase::bare(
                                                             "not-modeled.combustion-no-solver",
                                                             "whether these contents burn: no wired solver models combustion for them, so the lab cannot say either way",
                                                         ),
                                                     )),
                    // KID-12: "nothing happens, not everything burns" is
                    // the wrong sentence when the bench has just said
                    // WHY nothing happened. A smothered candle is not an
                    // unburnable one, and telling a learner otherwise
                    // teaches the opposite of the demonstration.
                    true if events
                        .iter()
                        .any(|event| matches!(event, Event::FlameStarved { .. })) => {}
                    true => {
                        let absence = self.ignition_absence(*vessel, &events);
                        events.push(absence);
                    }
                }
            }
        }

        net_dissolving(&mut events);

        // GUI-106: a gap note beside a vessel that visibly changed.
        //
        // Asked LAST, after every solver and every correction above, so
        // the "after" is the vessel as the step leaves it — and asked
        // only of the vessels a note was actually raised about, because
        // the answer costs an `observe` and changes nothing anywhere
        // else.
        let mut noted: Vec<VesselId> = events
            .iter()
            .filter_map(|event| match event {
                Event::NotYetModeled { vessel, .. } => Some(*vessel),
                _ => None,
            })
            .collect();
        // By the id inside, because `VesselId` is deliberately not `Ord`.
        noted.sort_unstable_by_key(|vessel| vessel.0);
        noted.dedup();
        for id in noted {
            let before = seen_before
                .iter()
                .find(|(candidate, _)| *candidate == id)
                .map(|(_, word)| *word);
            // No "before" means this vessel did not exist when the step
            // began, and a vessel that has just been created has not
            // CHANGED how it looks. Claiming it had would be the same
            // overclaim in the other direction.
            let Some(before) = before else { continue };
            let Ok(vessel) = self.vessel(id) else {
                continue;
            };
            // The colour is not the only thing to see: a cloud of solid, a
            // fizz or a flame is reported in the same breath.
            let seen_to_happen = events.iter().any(|event| {
                event.is_observable()
                    && match event {
                        Event::Precipitated { vessel, .. }
                        | Event::GasEvolved { vessel, .. }
                        | Event::Plated { vessel, .. }
                        | Event::Ignited { vessel, .. } => *vessel == id,
                        _ => false,
                    }
            });
            if liquid_colour_word_of(vessel) == before && !seen_to_happen {
                continue;
            }
            for event in events.iter_mut() {
                if let Event::NotYetModeled {
                    vessel,
                    beside_a_visible_change,
                    ..
                } = event
                {
                    if *vessel == id {
                        *beside_a_visible_change = true;
                    }
                }
            }
        }

        crate::apparatus_geometry::after_step(&mut self.vessels, &op, &local_before, &mut events);
        crate::paper::after_step(&mut self.vessels, &op, &local_before);
        // Local drop plumes and poured density streaks are recorded from the
        // pre-step and final state; they are transient visual geometry only.
        if matches!(
            &op,
            Operator::Add { .. }
                | Operator::AddSolution { .. }
                | Operator::AddMaterial { .. }
                | Operator::Dilute { .. }
                | Operator::Decant { .. }
        ) {
            let mut touched: Vec<(VesselId, Vessel)> = Vec::new();
            for (id, pre) in &local_before {
                let is_drop_target = match &op {
                    Operator::Decant { to, .. } => *to == *id,
                    _ => true,
                };
                if !is_drop_target {
                    continue;
                }
                let Some(post) = self.vessels.iter().find(|v| v.id == *id) else {
                    continue;
                };
                if pre.liquid_volume().0 > 1e-5 && post.liquid_volume().0 > 1e-5 {
                    let pre_ph = pre.solution.as_ref().map(|s| s.ph);
                    let post_ph = post.solution.as_ref().map(|s| s.ph);
                    let indicator = pre.contents.iter().chain(post.contents.iter()).any(|p| {
                        matches!(
                            p.species.0.as_str(),
                            "litmus" | "anthocyanin" | "universal_indicator" | "luminol"
                        )
                    });
                    if let (Some(a), Some(b)) = (pre_ph, post_ph) {
                        if indicator && (b - a).abs() > 0.08 {
                            touched.push((*id, post.clone()));
                            if let Some(v) = self.vessels.iter_mut().find(|v| v.id == *id) {
                                crate::locality::add_drop_plume(v, b < a);
                            }
                        }
                    }
                }
                if let Operator::Decant { from, fraction, .. } = &op {
                    if *fraction < 0.1 {
                        continue;
                    }
                    if let Some(src_pre) = local_before
                        .iter()
                        .find(|(candidate, _)| *candidate == *from)
                        .map(|(_, v)| v)
                    {
                        if src_pre.liquid_volume().0 > 1e-6 && pre.liquid_volume().0 > 1e-6 {
                            if let (Some(a), Some(b)) = (
                                crate::buoyancy::liquid_density_g_per_ml(src_pre),
                                crate::buoyancy::liquid_density_g_per_ml(pre),
                            ) {
                                if (a - b).abs() > 0.02 {
                                    if let Some(v) = self.vessels.iter_mut().find(|v| v.id == *id) {
                                        crate::locality::add_density_layer(v, a - b);
                                    }
                                }
                            }
                        }
                    }
                }
            }
            let _ = touched;
        }
        // Said once per vessel and only for a liquid that was there before.
        for (id, before) in named_before {
            let after = self
                .vessel(id)
                .ok()
                .and_then(crate::appearance::seen_liquid_word);
            // Powder stirred up or settled makes water white or clear again;
            // that is cloudiness, and dissolving and precipitating are told.
            let uncoloured = |word: &str| matches!(word, "colourless" | "white");
            let changed =
                |after: &String| *after != before && !(uncoloured(after) && uncoloured(&before));
            if let Some(after) = after.filter(changed) {
                events.push(Event::LiquidColourChanged {
                    vessel: id,
                    from: before,
                    to: after,
                });
            }
        }
        self.record_direct_model_route(&op, &events, solver);

        self.log.push(LogEntry {
            step: self.log.len(),
            operator: op,
            events: events.clone(),
        });
        Ok((events, disposition))
    }

    /// Mineral lumps give up what they lose over a timed step
    /// ([`crate::mineral_rate`]); the solve that follows dissolves it. The same
    /// solve reacts the oxidant that reaches a metal meanwhile.
    fn dissolve_lumps(
        &mut self,
        op: &Operator,
        solver: &mut dyn Equilibrator,
        events: &mut Vec<Event>,
    ) {
        let (only, seconds, tip_speed) = match op {
            Operator::Wait { seconds } => (None, *seconds, 0.0),
            Operator::Stir {
                vessel,
                rpm,
                seconds,
            } => (Some(*vessel), *seconds, stir_bar_tip_speed_m_s(*rpm)),
            _ => return,
        };
        for vessel in &mut self.vessels {
            if only.is_some_and(|id| id != vessel.id) {
                continue;
            }
            let mut settle = |trial: &mut Vessel| {
                trial.solution = None;
                trial.step_start = Some(crate::vessel::StepStart::capture(trial));
                trial.zero_time_dose = false;
                trial.co2_film_boundary = matches!(trial.headspace, Headspace::Open);
                if solver.applies(trial) && solver.equilibrate(trial).is_err() {
                    trial.solution = None;
                }
            };
            match crate::mineral_rate::advance(vessel, seconds, tip_speed, &mut settle) {
                Ok(dissolved) => {
                    for solid in dissolved {
                        if solid.moles < crate::OBSERVABLE_MOLES {
                            continue;
                        }
                        events.push(Event::Reacted {
                            vessel: vessel.id,
                            reaction: format!("mineral-dissolution:{}", solid.species.0),
                            equation: solid.equation,
                            moles: Moles(solid.moles),
                            seconds,
                            catalyst: None,
                            activation_energy: solid.activation_energy,
                        });
                    }
                }
                Err(crate::mineral_rate::MineralRateError::UncharacterisedSolution) => {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::NoSolution,
                        Phrase::bare(
                            "not-modeled.lump-in-uncharacterised-solution",
                            "how fast the lumps dissolve — no engine characterised the solution around them, so they are left whole",
                        ),
                    ))
                }
            }
            vessel.step_seconds = seconds;
            crate::potential_redox::expose_metals(vessel, seconds, tip_speed);
            crate::displacement::expose_metals(vessel, seconds, tip_speed);
            crate::amphoteric::expose_metals(vessel, seconds);
        }
    }

    /// Direct bench operations can be model evaluations even though they do
    /// not pass through an [`Equilibrator`]. Keep their provenance in the same
    /// diagnostic stream as equilibrium routes, but only after a valid result
    /// event exists. A refusal therefore never masquerades as a successful
    /// model route.
    fn record_direct_model_route(
        &self,
        op: &Operator,
        events: &[Event],
        solver: &mut dyn Equilibrator,
    ) {
        let route = match op {
            Operator::TestGas { vessel, test }
                if events.iter().any(
                    |event| matches!(event, Event::GasTested { test: seen, .. } if seen == test),
                ) =>
            {
                Some((
                    format!("gas-test:{test}"),
                    SolverRouteKind::Curated,
                    false,
                    *vessel,
                ))
            }
            Operator::Measure {
                vessel,
                instrument: Instrument::PressureGauge,
            } if events.iter().any(|event| {
                matches!(
                    event,
                    Event::Measured {
                        instrument: Instrument::PressureGauge,
                        ..
                    }
                )
            }) =>
            {
                Some((
                    "instrument:pressure-gauge".to_string(),
                    SolverRouteKind::Computed,
                    false,
                    *vessel,
                ))
            }
            Operator::Measure {
                vessel,
                instrument: Instrument::Eyes,
            } if events
                .iter()
                .any(|event| matches!(event, Event::Observed { .. }))
                && self
                    .vessel(*vessel)
                    .is_ok_and(|state| crate::starch_iodine::complex_moles(state) > 0.0) =>
            {
                Some((
                    "appearance:starch-iodine".to_string(),
                    SolverRouteKind::Curated,
                    false,
                    *vessel,
                ))
            }
            Operator::React { vessel, reaction }
                if events.iter().any(
                    |event| matches!(event, Event::OrgReacted { name, .. } if name == reaction),
                ) =>
            {
                Some((
                    format!("curated-reaction:{reaction}"),
                    SolverRouteKind::Curated,
                    true,
                    *vessel,
                ))
            }
            _ => None,
        };
        if let Some((name, kind, chemistry, vessel)) = route {
            solver.record_route(SolverRoute {
                solver: name,
                kind,
                chemistry,
                outcome: SolverRouteOutcome::Succeeded { event_count: 1 },
                vessel: Some(vessel),
                reason: None,
            });
        }
    }

    /// The `DidNotIgnite` a vessel has earned, read off the vessel the
    /// learner is left with.
    ///
    /// `ignite` puts the spark back out before this is called, so the
    /// temperature here is the one on the bench and not the 1200 K the
    /// middle of the step ran at — which is the whole reason a gap to an
    /// autoignition point is a real number rather than always negative.
    ///
    /// Where `cea-thermal` has already said `BelowAutoignition` in this
    /// same step, that event is believed over anything recomputed here:
    /// it is the solver that declined, it named the fuel it declined for,
    /// and two sentences about one vessel must not disagree about which
    /// substance they are describing.
    fn ignition_absence(&self, vessel: VesselId, events: &[Event]) -> Event {
        use crate::ops::DidNotIgniteReason as Why;
        let Ok(v) = self.vessel(vessel) else {
            return Event::DidNotIgnite {
                vessel,
                reason: Why::NotModelled,
                fuel: None,
                fuel_moles: None,
                oxygen_fraction: None,
                gap_k: None,
            };
        };
        let oxygen = combustion::oxygen_fraction(v);
        let stated = events.iter().find_map(|event| match event {
            Event::BelowAutoignition {
                vessel: id,
                fuel,
                autoignition,
                temperature,
            } if *id == vessel => Some((fuel.clone(), autoignition.0 - temperature.0)),
            _ => None,
        });
        if let Some((fuel, gap)) = stated {
            let moles = v.moles_of(&fuel);
            return Event::DidNotIgnite {
                vessel,
                reason: Why::BelowAutoignition,
                fuel: Some(fuel),
                fuel_moles: Some(moles),
                oxygen_fraction: Some(oxygen),
                gap_k: Some(gap.max(0.0)),
            };
        }
        let Some(candidate) = combustion::ignition_candidate(v) else {
            // Nothing in there is a fuel at all. The oxygen fraction is
            // still a true reading of the vessel and still worth carrying
            // — it is what says a beaker of water sat in ordinary air —
            // but there is no gap to anything and nothing to draw.
            return Event::DidNotIgnite {
                vessel,
                reason: Why::NoFuel,
                fuel: None,
                fuel_moles: None,
                oxygen_fraction: Some(oxygen),
                gap_k: None,
            };
        };
        let gap = candidate.autoignition_k - v.temperature.0;
        // A vessel open to the room always has the room's air, so the
        // oxygen reading can only condemn a boundary that owns its gas.
        let starved = oxygen < combustion::limiting_oxygen_fraction(&candidate.fuel.0);
        let reason = if starved {
            Why::NoOxygen
        } else if gap > 0.0 {
            Why::BelowAutoignition
        } else {
            // Fuel, air, and hot enough on paper — and a solver looked and
            // burned none of it. The bench does not know why, and says so
            // rather than inventing the fourth reason.
            Why::NotModelled
        };
        Event::DidNotIgnite {
            vessel,
            reason,
            fuel: Some(candidate.fuel),
            fuel_moles: Some(candidate.moles),
            oxygen_fraction: Some(oxygen),
            gap_k: (reason == Why::BelowAutoignition).then_some(gap),
        }
    }

    /// Offer what is left of a heat dose, pass by pass, until the vessel
    /// stops taking it.
    ///
    /// A burner has a temperature of its own, so `apply` could only push
    /// the vessel as far as the flame and no further. Everything beyond
    /// that has to be bought from chemistry: a solid that decomposes, a
    /// liquid that boils, a crystal that melts all sit at their own
    /// temperature and swallow energy without the thermometer moving, and
    /// when the solver has done that the vessel is below the flame again
    /// and can take more. That is the loop. It ends when the dose is spent,
    /// when a pass at the ceiling buys nothing (the remainder is then
    /// simply undeliverable with this equipment), or at the pass cap —
    /// which the event reports rather than hiding.
    fn deliver_remaining_heat(
        &mut self,
        id: VesselId,
        solver: &mut dyn Equilibrator,
        events: &mut Vec<Event>,
    ) {
        let Some((requested, first, ceiling)) = events.iter().rev().find_map(|event| match event {
            Event::EnergyTransferred {
                vessel,
                heating: true,
                requested_j,
                delivered_j,
                ceiling_k: Some(ceiling),
                ..
            } if *vessel == id => Some((*requested_j, *delivered_j, *ceiling)),
            _ => None,
        }) else {
            return;
        };

        let mut delivered = first;
        delivered -= self.hold_at_source_ceiling(id, ceiling, delivered, events);
        let mut passes = 1u32;
        let mut capped = false;
        loop {
            let remaining = requested - delivered;
            // A joule is not an observation; stopping a millijoule short of
            // the dose is not a claim worth making.
            if remaining <= 1e-6 {
                break;
            }
            if passes >= HEAT_DELIVERY_PASSES {
                capped = true;
                break;
            }
            let chunk = {
                let Ok(vessel) = self.vessel_mut(id) else {
                    break;
                };
                let cp = vessel.heat_capacity();
                if cp <= 0.0 {
                    break;
                }
                let now = vessel.temperature;
                // What still fits below the flame is the area under this
                // vessel's own heat capacity between here and the ceiling.
                // Billed at the room-temperature rectangle, a crucible on
                // its way to 1500 K is charged about a third too little,
                // which is most of the hole the #488 balance named.
                let room = vessel
                    .energy_between(now.0, ceiling)
                    .max(0.0)
                    .min(remaining);
                // The vessel is as hot as the flame and the last pass
                // bought nothing: there is no route left for the rest.
                if room <= 1e-9 {
                    break;
                }
                vessel.heat_input = Some(crate::vessel::HeatInput {
                    contents: vessel.contents.clone(),
                    temperature: now,
                    delivered_j: room,
                });
                let landed = vessel.temperature_after(room);
                vessel.temperature = Kelvin(landed);
                vessel.solution = None;
                vessel.step_start = Some(crate::vessel::StepStart::capture(vessel));
                room
            };
            delivered += chunk;
            passes += 1;
            {
                let Ok(vessel) = self.vessel_mut(id) else {
                    break;
                };
                if solver.applies(vessel) {
                    match solver.equilibrate(vessel) {
                        Ok(mut more) => events.append(&mut more),
                        Err(e) => events.push(Event::SolverFailed {
                            reason: e.owned_reason().cloned().map(Box::new),
                            vessel: id,
                            solver: solver.name().to_string(),
                            detail: e.to_string(),
                        }),
                    }
                }
            }
            delivered -= self.hold_at_source_ceiling(id, ceiling, delivered, events);
            if let Ok(vessel) = self.vessel_mut(id) {
                vessel.step_start = None;
                vessel.heat_input = None;
                vessel.refresh_pressure();
            }
        }

        if let Some(Event::EnergyTransferred {
            delivered_j,
            passes: reported,
            capped: hit_cap,
            ..
        }) = events.iter_mut().find(|event| {
            matches!(event, Event::EnergyTransferred { vessel, heating: true, .. }
                if *vessel == id)
        }) {
            *delivered_j = delivered;
            *reported = passes;
            *hit_cap = capped;
        }
    }

    /// A heat source cannot make anything hotter than itself.
    ///
    /// `apply` and each later pass only ever offer what fits below the
    /// flame, but the solver may then spend that offer on a phase change
    /// and hand the leftover to whatever remains. When the remainder is a
    /// vessel boiled dry, its heat capacity can be almost nothing (stranded
    /// solutes the bench cannot crystallise carry little or no tabulated
    /// Cp), and a few kilojoules over a fraction of a millijoule per kelvin
    /// read as millions of degrees. Physically the flame stops heating at
    /// its own temperature: the part of the dose that would lift the
    /// vessel past the ceiling never left the burner. So the vessel is put
    /// back at the ceiling and exactly that energy — the integral of the
    /// residue's heat capacity between the ceiling and where the solver put
    /// it — is returned as undelivered. Returns the joules taken back.
    fn hold_at_source_ceiling(
        &mut self,
        id: VesselId,
        ceiling: f64,
        delivered: f64,
        events: &mut [Event],
    ) -> f64 {
        // Only the boil-dry route: heat that chemistry RELEASES (a
        // combustion, an iron-sulfur synthesis) can legitimately carry a
        // vessel past the flame, and is not the burner's to take back.
        //
        // KNOWN GAP (reviewed 2026-11-25, deliberately left open): reaction
        // heat released into a very small mass with no heat source has no
        // ceiling at all. There is no flame temperature to hold it at, and
        // the bound a real tube supplies - the glass itself, roughly
        // 0.8 J/(g K) for borosilicate times its mass - is not available:
        // the bench models no vessel mass (`VESSEL_KINDS` carries only a
        // light path), and a per-kind glass mass would be an editorial
        // number that shifts every temperature on the bench. Kopp's-rule
        // residue Cp (#920) and the sourced boiling/decomposition routes
        // (e.g. H2SO4, 2026-11-25) are the physically justified limits that
        // exist; where a product has none, the adiabatic temperature
        // stands and the closed-flame upper-bound note applies.
        let boiled = events.iter().any(|e| {
            matches!(e, Event::StateChanged { vessel, from: Phase::Liquid, to: Phase::Gas, .. }
                if *vessel == id)
        });
        // A burner never cools: a vessel already hotter than the flame
        // when the dose began is held where it started, not below.
        let started = events
            .iter()
            .find_map(|e| match e {
                Event::TemperatureChanged { vessel, from, .. } if *vessel == id => Some(from.0),
                _ => None,
            })
            .unwrap_or(ceiling);
        let cap = ceiling.max(started);
        let Ok(vessel) = self.vessel_mut(id) else {
            return 0.0;
        };
        let overshot = vessel.temperature.0;
        if !boiled || overshot.is_nan() || overshot <= cap || !cap.is_finite() || delivered <= 0.0 {
            return 0.0;
        }
        let excess = vessel.energy_between(cap, overshot).max(0.0);
        // Never take back more than the burner put in.
        let taken = excess.min(delivered);
        let landed = if taken < excess {
            vessel.temperature_after_from(overshot, -taken)
        } else {
            cap
        };
        vessel.temperature = Kelvin(landed);
        vessel.solution = None;
        vessel.refresh_pressure();
        for event in events.iter_mut() {
            if let Event::TemperatureChanged { vessel, to, .. } = event {
                if *vessel == id && to.0 == overshot {
                    *to = Kelvin(landed);
                }
            }
        }
        taken
    }

    /// CAP-25: sealed glass has a limit, and exceeding it is an event, not
    /// a scripted animation. The seal fails, the gases vent, and the ledger
    /// stays exact through the bang.
    fn vent_if_burst(&mut self, id: VesselId, events: &mut Vec<Event>) -> bool {
        let Ok(vessel) = self.vessel_mut(id) else {
            return false;
        };
        if !vessel.is_sealed() || vessel.pressure.0 <= crate::senses::GLASS_BURST_PA {
            return false;
        }
        // Whether a closed flame's burst is certain, the flame itself says
        // (`combustion::closed_flame_notes`).
        let at = vessel.pressure.0;
        let gases = vent_headspace(vessel);
        vessel.headspace = Headspace::Open;
        vessel.refresh_pressure();
        events.push(Event::Burst {
            vessel: id,
            at_pa: at,
            rating_pa: crate::senses::GLASS_BURST_PA,
        });
        events.push(Event::HazardWarning {
            severity: crate::solve::Severity::Danger,
            rule: "sealed-vessel-burst".to_string(),
            hazard: "sealed vessel over-pressurised and burst".to_string(),
            real_world: "flying glass and a pressure wave — a sealed \
                         vessel that makes gas or warms up is how real \
                         labs get hurt"
                .to_string(),
        });
        for (species, moles) in gases {
            events.push(Event::GasEvolved {
                vessel: id,
                species,
                moles,
            });
        }
        true
    }

    fn apply(
        &mut self,
        op: &Operator,
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        for vessel in &mut self.vessels {
            vessel.thermal_state.hot_contact = None;
        }
        if !matches!(op, Operator::Impact { .. } | Operator::RemoveVessel { .. }) {
            if let Some(vessel) = op_touches(op).into_iter().find(|id| self.is_broken(*id)) {
                return Err(BenchError::BrokenVessel(vessel));
            }
        }
        match op {
            Operator::NewVessel { kind } => {
                let label = kind.as_deref().unwrap_or("beaker");
                let id = VesselId(
                    self.vessels
                        .iter()
                        .map(|v| v.id.0)
                        .chain(self.broken_vessels.iter().map(|id| id.0))
                        .max()
                        .map_or(0, |id| id + 1),
                );
                self.vessels.push(Vessel::new(id, label));
                events.push(Event::VesselCreated { vessel: id });
            }
            Operator::RemoveVessel { vessel } => {
                if self.vessels.len() <= 1 {
                    return Err(BenchError::LastVessel);
                }
                if !self.vessel(*vessel)?.is_empty() {
                    return Err(BenchError::VesselNotEmpty(*vessel));
                }
                self.vessels.retain(|candidate| candidate.id != *vessel);
                events.push(Event::VesselRemoved { vessel: *vessel });
            }
            Operator::Add {
                vessel,
                species: sid,
                moles,
                at,
            } => {
                if !moles.0.is_finite() {
                    events.push(stock_refusal_event(
                        *vessel,
                        &sid.0,
                        crate::stock::StockRefusal::InvalidRequest { requested: moles.0 },
                    ));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
                if moles.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let data =
                    species::lookup(sid).ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;

                // A reagent arrives at the room's temperature unless the
                // learner said otherwise — or unless it is a condensed gas,
                // which arrives at its own sublimation or boiling point,
                // because dry ice at 25 °C is not a thing a bottle can hold.
                let t_in = at.unwrap_or_else(|| {
                    crate::phase_route::arrives_at_k(&sid.0).map_or(Kelvin::STANDARD, Kelvin)
                });
                // And it arrives in the phase its own melting point gives at
                // that temperature, not the 25 °C `standard_phase`: cetane
                // poured at 10 °C is a solid (see `stocked_phase`).
                let arriving = crate::phase_route::stocked_phase(data, t_in.0);

                // L0 runs against the prospective state, before mutation.
                let mut probe = self.vessel(*vessel)?.clone();
                probe.deposit(sid.clone(), *moles, arriving);
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // BRD-002: the bottle is drawn only once the safety screen
                // has let the operation through — a vetoed dispense must
                // not cost the shelf anything, because it never happened.
                if let Err(refusal) = self.stock.draw(&sid.0, moles.0) {
                    events.push(stock_refusal_event(*vessel, &sid.0, refusal));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }

                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, t_in, |t| {
                        portions_enthalpy([(sid, moles.0, arriving)], t_in.0, t)
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: v.id,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                v.deposit_lot(
                    sid.clone(),
                    *moles,
                    arriving,
                    Some("reagent bottle".to_string()),
                    None,
                );
                // An acid the registry gives no heat of dissolving is taken as
                // arriving dissolved, at the strength it has in this water, so
                // it brings the heat it still holds there.
                if arriving == Phase::Liquid && data.dissolution_enthalpy_kj.is_none() {
                    v.excess_enthalpy_j +=
                        crate::electrolyte::joining_enthalpy_j(v, &sid.0, moles.0);
                }
                let total_after = v.moles_of(sid);
                events.push(Event::Added {
                    vessel: *vessel,
                    species: sid.clone(),
                    moles: *moles,
                    total_after: Some(total_after),
                });
                // A dose of a soluble gas (SO2, H2S) poured into an open
                // vessel has no headspace to wait in: it dissolves up to its
                // bubble threshold and the rest escapes, exactly as the same
                // gas made by a rate law does (C1 sulfur lane, 2026-11-24).
                if arriving == Phase::Gas
                    && crate::volatility::OPEN_BOUNDARY_UPTAKE.contains(&sid.0.as_str())
                {
                    events.extend(crate::volatility::settle_open_vessel_gas(
                        v,
                        &[(sid.clone(), moles.0)],
                    ));
                }
            }
            Operator::AddSolution {
                vessel,
                solute,
                solute_moles,
                water_moles,
                label,
                density_basis,
                at,
            } => {
                if !solute_moles.0.is_finite()
                    || !water_moles.0.is_finite()
                    || solute_moles.0 <= 0.0
                    || water_moles.0 < 0.0
                {
                    return Err(BenchError::NonPositiveAmount);
                }
                let water = SpeciesId::new("water");
                let mut portions = vec![(solute.clone(), *solute_moles)];
                if water_moles.0 > 0.0 {
                    portions.push((water.clone(), *water_moles));
                }
                let mut portions = portions
                    .into_iter()
                    .map(|(sid, moles)| {
                        let data = species::lookup(&sid)
                            .ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;
                        Ok((sid, data.standard_phase, moles))
                    })
                    .collect::<Result<Vec<_>, BenchError>>()?;
                let held_j = crate::hmix::as_bottled(&mut portions);
                // It is called a solution, so the solute is in it dissolved, and
                // a salt has come apart.
                if water_moles.0 > 0.0 && portions[0].1 == Phase::Solid {
                    portions[0].1 = Phase::Aqueous;
                }
                let mut in_bottle = portions.clone();
                let apart = species::lookup(solute)
                    .filter(|_| water_moles.0 > 0.0)
                    .and_then(|data| crate::solution_stock::as_ions(data, solute_moles.0));
                if let Some((ions, crystal_water)) = apart {
                    in_bottle[1].2 .0 += crystal_water.0;
                    let ions = ions
                        .into_iter()
                        .map(|(ion, moles)| (ion, Phase::Aqueous, moles));
                    in_bottle.splice(..1, ions);
                }

                // One bottle: the screen sees the solute with its water,
                // exactly as a reviewed material recipe is screened.
                let before = self.vessel(*vessel)?.clone();
                let mut probe = before.clone();
                for (sid, phase, moles) in &portions {
                    probe.deposit(sid.clone(), *moles, *phase);
                }
                match screen.assess_pour(&before, &probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // Draw both bottles or neither.
                let mut stock = self.stock.clone();
                for (sid, _, moles) in &portions {
                    if let Err(refusal) = stock.draw(&sid.0, moles.0) {
                        events.push(stock_refusal_event(*vessel, &sid.0, refusal));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }
                self.stock = stock;

                let t_in = at.unwrap_or(Kelvin::STANDARD);
                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, t_in, |t| {
                        portions_enthalpy(
                            in_bottle
                                .iter()
                                .map(|(sid, phase, moles)| (sid, moles.0, *phase)),
                            t_in.0,
                            t,
                        )
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: v.id,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                // What the bottled solution still holds at its own strength
                // comes out as the vessel's water dilutes it.
                v.excess_enthalpy_j += held_j;
                for (sid, phase, moles) in &in_bottle {
                    v.deposit_lot(
                        sid.clone(),
                        *moles,
                        *phase,
                        Some(format!("{label} {} solution", solute.0)),
                        None,
                    );
                }
                for (sid, _, moles) in &portions {
                    let total_after = v.moles_of(sid);
                    events.push(Event::Added {
                        vessel: *vessel,
                        species: sid.clone(),
                        moles: *moles,
                        total_after: Some(total_after),
                    });
                }
                events.push(Event::SolutionAdded {
                    vessel: *vessel,
                    solute: solute.clone(),
                    label: label.clone(),
                    solute_moles: *solute_moles,
                    water_moles: *water_moles,
                    density_basis: density_basis.clone(),
                });
            }
            Operator::StockShelf { key, amount } => {
                if !amount.is_finite() || *amount < 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let key = crate::stock::legacy_stock_key(key);
                let unit = crate::stock::stock_unit(&key)
                    .ok_or_else(|| BenchError::UnstockableKey(key.clone()))?;
                self.stock.stock(&key, *amount, unit);
                events.push(Event::ShelfStocked {
                    key: key.clone(),
                    amount: *amount,
                    unit,
                });
            }
            Operator::AddMaterial {
                vessel,
                material: material_name,
                recipe_id,
                recipe_version,
                total_amount,
                basis,
                sample_seed,
                at,
            } => {
                if !total_amount.is_finite() || *total_amount <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let current = material::lookup(material_name, None)
                    .ok_or_else(|| BenchError::UnknownMaterial(material_name.clone()))?;
                let recipe = material::lookup_versioned(recipe_id, *recipe_version)
                    .ok_or(BenchError::MaterialRecipeMismatch)?;
                if current.id != recipe.id
                    || current.canonical_key != recipe.canonical_key
                    || recipe.basis != *basis
                {
                    return Err(BenchError::MaterialRecipeMismatch);
                }
                let expansion = recipe
                    .expand(*total_amount, *sample_seed)
                    .ok_or(BenchError::NonPositiveAmount)?;
                let components = expansion
                    .components
                    .iter()
                    .map(|component| {
                        let sid = SpeciesId::new(&component.species_id);
                        let data = species::lookup(&sid)
                            .ok_or_else(|| BenchError::UnknownSpecies(sid.clone()))?;
                        let moles = material_amount_to_moles(&recipe, component.amount, data);
                        Ok((sid, data.standard_phase, component.amount, moles))
                    })
                    .collect::<Result<Vec<_>, BenchError>>()?;
                let mut components = components;
                let mut held_j = 0.0;
                if matches!(
                    recipe.physical_form,
                    kerotakis_data::MaterialPhysicalForm::HomogeneousLiquid
                ) {
                    let mut bottled: Vec<_> = components
                        .iter()
                        .map(|(sid, phase, _, moles)| (sid.clone(), *phase, *moles))
                        .collect();
                    held_j = crate::hmix::as_bottled(&mut bottled);
                    for (component, (_, phase, _)) in components.iter_mut().zip(bottled) {
                        component.1 = phase;
                    }
                }

                // Assess the fully expanded prospective mixture once. This
                // avoids allowing a hazardous combination merely because its
                // ingredients happened to be deposited one at a time.
                //
                // KID-3: the screen is told what the vessel held *before*
                // the pour, so it can tell a mixture the learner made from
                // the contents of one reviewed bottle. Lugol's iodine ships
                // iodine and iodide together; screening them against each
                // other raised a "can detonate" banner on a starch test.
                let before = self.vessel(*vessel)?.clone();
                let mut probe = before.clone();
                for (sid, phase, _, moles) in &components {
                    probe.deposit(sid.clone(), *moles, *phase);
                }
                match screen.assess_pour(&before, &probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // The recipe's own basis amount is what the bottle is
                // counted in, so a 5% vinegar bottle empties in millilitres
                // poured — not in moles of acetic acid, which is a number
                // nobody reads off a label.
                let stock_key = material::revision_key(&recipe);
                if let Err(refusal) = self.stock.draw(&stock_key, *total_amount) {
                    events.push(stock_refusal_event(*vessel, &stock_key, refusal));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }

                let t_in = at.unwrap_or(Kelvin::STANDARD);
                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, t_in, |t| {
                        portions_enthalpy(
                            components.iter().filter_map(|(sid, _, _, moles)| {
                                species::lookup(sid).map(|data| (sid, moles.0, data.standard_phase))
                            }),
                            t_in.0,
                            t,
                        )
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: v.id,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                let coherent = recipe
                    .roles
                    .iter()
                    .any(|role| matches!(role, MaterialRole::CoherentObject));
                if coherent {
                    v.material_objects.push(MaterialObject {
                        material: recipe.canonical_key.clone(),
                        recipe_id: recipe_id.clone(),
                        recipe_version: *recipe_version,
                        mass_g: *total_amount,
                        components: components
                            .iter()
                            .map(|(species, _, _, moles)| ObjectComponent {
                                species: species.clone(),
                                moles: *moles,
                            })
                            .collect(),
                        state: MaterialObjectState::default(),
                    });
                    // A freshly cut fruit surface in contact with water
                    // releases part of its fruit acid into the liquid even
                    // while the tissue remains a coherent object. This is a
                    // bounded teaching extraction (half the acid moves to
                    // the immediate liquid), not a transport solver.
                    let has_free_water = v.contents.iter().any(|p| {
                        matches!(p.phase, Phase::Aqueous | Phase::Liquid)
                            && matches!(p.species.0.as_str(), "water" | "H2O")
                            && p.moles.0 > 1e-6
                    });
                    if has_free_water {
                        let mut transfers: Vec<(SpeciesId, Moles)> = Vec::new();
                        for object in &mut v.material_objects {
                            let Some(object_recipe) = material::lookup_versioned(
                                &object.recipe_id,
                                object.recipe_version,
                            ) else {
                                continue;
                            };
                            if !object_recipe
                                .roles
                                .iter()
                                .any(|role| matches!(role, MaterialRole::BrowningSurface))
                            {
                                continue;
                            }
                            for component in &mut object.components {
                                if matches!(
                                    component.species.0.as_str(),
                                    "malic_acid" | "citric_acid"
                                ) && component.moles.0 > 1e-9
                                {
                                    let release = component.moles.0 * 0.5;
                                    component.moles = Moles(component.moles.0 - release);
                                    if let Some(data) = species::lookup(&component.species) {
                                        object.mass_g =
                                            (object.mass_g - release * data.molar_mass).max(0.0);
                                    }
                                    transfers.push((component.species.clone(), Moles(release)));
                                }
                            }
                        }
                        for (sid, moles) in transfers {
                            let phase = species::lookup(&sid)
                                .map(|data| data.standard_phase)
                                .unwrap_or(Phase::Liquid);
                            v.deposit(sid, moles, phase);
                        }
                    }
                } else {
                    let (lump_um, piece) = match &recipe.physical_form {
                        kerotakis_data::MaterialPhysicalForm::CompositeObject {
                            geometry: Some(geometry),
                        } => (
                            geometry.characteristic_length_m.map(|m| m * 1e6),
                            geometry.piece,
                        ),
                        _ => Default::default(),
                    };
                    v.excess_enthalpy_j += held_j;
                    for (sid, phase, _, moles) in &components {
                        v.deposit_lot(
                            sid.clone(),
                            *moles,
                            *phase,
                            Some(format!("material recipe {recipe_id}")),
                            // The rate models read a grain of a mineral or a metal.
                            (*phase == Phase::Solid
                                && (crate::mineral_rate::lookup(&sid.0).is_some()
                                    || crate::potential_redox::attacks_metal(&sid.0)
                                    || crate::kinetics::acid_dissolution_row(&sid.0).is_some()))
                            .then_some(lump_um)
                            .flatten(),
                        );
                        if let Some(lot) = v.lots.last_mut() {
                            if lot.particle_size_um.is_some() {
                                lot.piece = piece;
                            }
                        }
                    }
                }
                if !coherent && expansion.unresolved_amount > 0.0 {
                    v.unresolved_materials.push(UnresolvedMaterialPortion {
                        material: material_name.clone(),
                        recipe_id: recipe_id.clone(),
                        recipe_version: *recipe_version,
                        basis: *basis,
                        amount: expansion.unresolved_amount,
                        protein_denatured_fraction: 0.0,
                        protein_extracted_fraction: 0.0,
                        enzyme_hydrolysis: None,
                    });
                }
                events.push(Event::MaterialAdded {
                    vessel: *vessel,
                    material: material_name.clone(),
                    recipe_id: recipe_id.clone(),
                    recipe_version: *recipe_version,
                    total_amount: *total_amount,
                    basis: *basis,
                    sample_seed: *sample_seed,
                    components: components
                        .iter()
                        .map(|(species, _, basis_amount, moles)| MaterialComponentAdded {
                            species: species.clone(),
                            basis_amount: *basis_amount,
                            moles: *moles,
                        })
                        .collect(),
                    unresolved_amount: expansion.unresolved_amount,
                });
                if let Some(spread) = crate::surface_spread::after_material_added(v, &recipe) {
                    let material = v
                        .surface_particles
                        .as_ref()
                        .map(|particles| particles.material.clone())
                        .unwrap_or_else(|| "floating particles".to_string());
                    events.push(Event::SurfaceSpread {
                        vessel: *vessel,
                        material,
                        from_cleared_fraction: spread.from_cleared_fraction,
                        to_cleared_fraction: spread.to_cleared_fraction,
                        coverage_fraction: spread.coverage_fraction,
                    });
                }
                let colour_components = components
                    .iter()
                    .map(|(species, _, _, moles)| (species.clone(), *moles))
                    .collect::<Vec<_>>();
                if let Some(spread) =
                    crate::surface_colour::after_material_added(v, &recipe, &colour_components)
                {
                    events.push(Event::SurfaceColourSpread {
                        vessel: *vessel,
                        from_spread_fraction: spread.from_spread_fraction,
                        to_spread_fraction: spread.to_spread_fraction,
                        spot_count: spread.spot_count,
                    });
                }
                precipitate_declared_soap(v, &recipe, &mut events);
                recognize_lemon_paper_mark(v, &mut events);
            }
            Operator::Heat {
                vessel,
                energy,
                source,
            } => {
                if !energy.0.is_finite() || energy.0 < 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                // A script that names no apparatus is standing at a school
                // bench, and the thing under the tripod there is a burner.
                let mut source = source.clone().unwrap_or_default();
                let v = self.vessel_mut(*vessel)?;
                if crate::paper::is_paper(v) && source.ceiling.0 > crate::paper::HELD_OVER_FLAME_K {
                    source.ceiling = Kelvin(crate::paper::HELD_OVER_FLAME_K);
                }
                let cp = v.heat_capacity();
                if cp > 0.0 {
                    let from = v.temperature;
                    // Only the part of the dose that fits below the flame
                    // crosses now. Whether the rest can be delivered at all
                    // is not arithmetic but chemistry: if the contents
                    // decompose, melt or boil once they reach the ceiling
                    // they pull the vessel back down and make room for
                    // more, which is what `deliver_remaining_heat` finds
                    // out — it has the solver, and `apply` does not.
                    let head = source.headroom_for(v).min(energy.0);
                    // The disclosed COOL floor has no valid native feed record.
                    v.heat_input = (from.0 > 0.0).then(|| crate::vessel::HeatInput {
                        contents: v.contents.clone(),
                        temperature: from,
                        delivered_j: head,
                    });
                    let to = Kelvin(v.temperature_after(head));
                    v.temperature = to;
                    events.push(Event::TemperatureChanged {
                        vessel: *vessel,
                        from,
                        to,
                    });
                    // Provisional: `step_with` rewrites the delivered,
                    // sensible and pass counts once the solver has had its
                    // say. Pushed here rather than there so that the one
                    // place that knows the requested dose is the one place
                    // that reports it.
                    events.push(Event::EnergyTransferred {
                        vessel: *vessel,
                        heating: true,
                        requested_j: energy.0,
                        delivered_j: head,
                        time_coupled: false,
                        source: Some(source.name.clone()),
                        ceiling_k: Some(source.ceiling.0),
                        sensible_j: head,
                        passes: 1,
                        capped: false,
                    });
                    brown_dry_lemon_mark(v, &mut events);
                    events.extend(crate::dryness::estimated_heat_capacity_event(v));
                } else {
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::NoSolver,
                        Phrase::bare(
                            "not-modeled.heating-an-empty-vessel",
                            "heating an empty vessel (container heat capacity not modelled)",
                        ),
                    ));
                }
            }
            Operator::Cool { vessel, energy } => {
                if !energy.0.is_finite() || energy.0 < 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let signed = -energy.0;
                let v = self.vessel_mut(*vessel)?;
                let cp = v.heat_capacity();
                if cp > 0.0 {
                    let from = v.temperature;
                    'cool: {
                        // A cooled solution that reaches saturation with a salt
                        // whose curve and dissolution heat are reviewed pays
                        // part of the dose in crystallisation heat, in this one
                        // ledger (`crystallisation`). Unsaturated paths return
                        // `None` and cool exactly as below.
                        let crystallising = {
                            let start: &Vessel = v;
                            let sensible_after = |t_f: f64, n: f64| -> f64 {
                                let mut end = start.clone();
                                if let Some(Ok((curve, _))) =
                                    crate::crystallisation::binary_solution(start)
                                {
                                    crate::crystallisation::apply(&mut end, curve, n);
                                }
                                end.energy_between(t_f, from.0)
                            };
                            crate::crystallisation::cool_with_crystallisation(
                                start,
                                energy.0,
                                &sensible_after,
                            )
                        };
                        match crystallising {
                            Some(Ok(owned)) => {
                                if let Some(curve) = crate::crystallisation::curve_for(owned.salt) {
                                    crate::crystallisation::apply(v, curve, owned.moles);
                                }
                                let to = Kelvin(owned.final_k);
                                let sensible = v.energy_between(to.0, from.0);
                                v.temperature = to;
                                v.resolved.invalidate();
                                events.push(Event::TemperatureChanged {
                                    vessel: *vessel,
                                    from,
                                    to,
                                });
                                if owned.moles > 0.0 {
                                    events.push(Event::Precipitated {
                                        vessel: *vessel,
                                        species: SpeciesId::new(owned.salt),
                                        moles: Moles(owned.moles),
                                        dry: false,
                                    });
                                }
                                events.push(Event::EnergyTransferred {
                                    vessel: *vessel,
                                    heating: false,
                                    requested_j: energy.0,
                                    delivered_j: sensible + owned.heat_j,
                                    time_coupled: false,
                                    source: None,
                                    ceiling_k: None,
                                    // The rest of what crossed was paid by the
                                    // crystals, not by the thermometer.
                                    sensible_j: sensible,
                                    passes: 1,
                                    capped: false,
                                });
                                brown_dry_lemon_mark(v, &mut events);
                                break 'cool;
                            }
                            Some(Err(refusal)) => {
                                let phrase = match refusal {
                                crate::crystallisation::Refusal::Unpriced { salt } => Phrase::new(
                                    "not-modeled.crystallisation-heat-unpriced",
                                    "cooling saturates this solution with {salt}, and the routed \
             engine prices no enthalpy of dissolution for it, so its crystallisation \
             and the heat that comes with it are not computed; the temperature below \
             is sensible cooling alone",
                                    vec![("salt".to_string(), Slot::term("species", salt))],
                                ),
                                crate::crystallisation::Refusal::BelowCurveDomain {
                                    salt,
                                    floor_k,
                                } => Phrase::new(
                                    "not-modeled.crystallisation-below-curve-domain",
                                    "this cooling would carry a saturated {salt} solution below \
             {floor} K, the lowest measured point of its solubility curve, toward \
             the salt-ice eutectic, which is not modelled; crystallisation and ice \
             formation there are not computed",
                                    vec![
                                        ("salt".to_string(), Slot::term("species", salt)),
                                        (
                                            "floor".to_string(),
                                            Slot::number(format!("{floor_k:.2}")),
                                        ),
                                    ],
                                ),
                                crate::crystallisation::Refusal::AboveCurveDomain {
                                    salt,
                                    ceiling_k,
                                } => Phrase::new(
                                    "not-modeled.crystallisation-above-curve-domain",
                                    "this solution is supersaturated with {salt}, and the heat its \
             crystallisation would release carries it above {ceiling} K, the highest \
             measured point of its solubility curve, so its crystallisation is not \
             computed",
                                    vec![
                                        ("salt".to_string(), Slot::term("species", salt)),
                                        (
                                            "ceiling".to_string(),
                                            Slot::number(format!("{ceiling_k:.2}")),
                                        ),
                                    ],
                                ),
                                crate::crystallisation::Refusal::NoRoutedPhase { salt } => {
                                    Phrase::new(
                                        "not-modeled.crystallisation-no-routed-phase",
                                        "cooling saturates this solution with {salt}, and no \
             routed aqueous database defines a {salt} phase whose solubility has been \
             validated against measurement, so its crystallisation and the heat that \
             comes with it are not computed; the temperature below is sensible cooling \
             alone",
                                        vec![("salt".to_string(), Slot::term("species", salt))],
                                    )
                                }
                                crate::crystallisation::Refusal::NotBinary { salt } => {
                                    Phrase::new(
                                        "not-modeled.crystallisation-not-binary",
                                        "the solubility curve of {salt} is measured in pure \
             water, and this solution holds other dissolved ions, so whether and how \
             much {salt} crystallises on cooling is not computed",
                                        vec![("salt".to_string(), Slot::term("species", salt))],
                                    )
                                }
                            };
                                events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    phrase,
                                ));
                            }
                            None => {}
                        }
                        // `from + signed/Cp` no longer: the heat a vessel can
                        // give up between here and there is the area under its
                        // own capacity, and `temperature_after` inverts that.
                        // Below absolute zero the integral runs out first, so
                        // the shortfall is measured against what the vessel
                        // actually holds rather than against a rectangle.
                        let holds = -v.energy_between(from.0, 0.0);
                        let wanted = if -signed > holds {
                            // Asked for more than there is; the clamp below and
                            // the `NotYetModeled` note both key off this being
                            // negative, as they did.
                            -1.0
                        } else {
                            v.temperature_after(signed)
                        };
                        // A vessel can only give up the heat it has. Clamping
                        // at absolute zero and saying nothing let a request for
                        // more be silently granted: two grams of magnesia at
                        // 2769 °C, asked for 10 kJ it did not hold, came back
                        // at exactly −273.15 °C as though that were an answer.
                        //
                        // No coolant is modelled — `cool` removes energy without
                        // a reservoir to remove it into — so the only bound
                        // available is the vessel's own heat content, and the
                        // bench has to say when a request runs past it. That
                        // this bound is absolute zero is itself the tell: long
                        // before it the heat capacities have stopped describing
                        // anything, because even a tabulated curve runs out of
                        // table around 100-300 K and is held flat below it.
                        // S6 (2026-11-28 sweep): a liquid solution whose
                        // freezing the state equilibrator cannot place above
                        // its own partial-freezing boundary (an out-of-range
                        // or non-finite liquidus, or one at or below the
                        // boundary) has no computed phase change to absorb
                        // the dose there. Carrying the thermometer past the
                        // boundary the bench itself announces produced a
                        // KNO3 brine "colourless and clear" at -67.9 C. The
                        // sensible arm therefore stops AT the boundary and
                        // says how much of the dose was not removed. A
                        // solution whose freezing IS owned above the
                        // boundary keeps the existing path, where latent
                        // heat pays the dose.
                        let boundary = crate::states::BRINE_MODEL_MIN_K;
                        let stops_at_freezing_boundary =
                            wanted < boundary && freezing_boundary_binds(v);
                        let wanted = if stops_at_freezing_boundary {
                            wanted.max(from.0.min(boundary))
                        } else {
                            wanted
                        };
                        let to = Kelvin(wanted.max(0.0));
                        let moved = -v.energy_between(from.0, to.0);
                        v.temperature = to;
                        events.push(Event::TemperatureChanged {
                            vessel: *vessel,
                            from,
                            to,
                        });
                        events.push(Event::EnergyTransferred {
                            vessel: *vessel,
                            heating: false,
                            requested_j: energy.0,
                            delivered_j: moved,
                            time_coupled: false,
                            // No coolant is modelled, so there is no cold body
                            // to name and no floor of its temperature to quote.
                            source: None,
                            ceiling_k: None,
                            // Cooling here is pure sensible heat by
                            // construction: this arm moves the thermometer and
                            // nothing else.
                            sensible_j: moved,
                            passes: 1,
                            capped: false,
                        });
                        brown_dry_lemon_mark(v, &mut events);
                        if stops_at_freezing_boundary {
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::ModelBoundary,
                                Phrase::new(
                                    "not-modeled.cooling-stopped-at-freezing-boundary",
                                    "cooling stopped at the partial-freezing model boundary of \
             {temperature} °C: below it this solution needs salt crystallisation and a \
             solute-specific eutectic phase diagram, which are not modelled, so the \
             remaining {remaining} kJ of the {asked} kJ asked for were not removed",
                                    vec![
                                        (
                                            "temperature".to_string(),
                                            Slot::number(format!(
                                                "{:.1}",
                                                Kelvin(boundary).to_celsius()
                                            )),
                                        ),
                                        (
                                            "remaining".to_string(),
                                            Slot::number(format!(
                                                "{:.2}",
                                                ((energy.0 - moved) / 1000.0).max(0.0)
                                            )),
                                        ),
                                        (
                                            "asked".to_string(),
                                            Slot::number(format!("{:.2}", energy.0 / 1000.0)),
                                        ),
                                    ],
                                ),
                            ));
                        }
                        if wanted < 0.0 {
                            let could_pay = holds / 1000.0;
                            events.push(Event::not_modeled(
                            *vessel,
                            crate::ops::NotModelledCause::ModelBoundary,
                            Phrase::new(
                                "not-modeled.cooling-below-absolute-zero",
                                "this vessel had only {available} kJ to give up before absolute \
             zero, and {asked} kJ were asked of it. No coolant \
             is modelled here — nothing sets how cold the \
             surroundings are — so the rest simply could not \
             be removed. The heat a substance holds is \
             integrated over its own heat capacity where \
             the registry carries one, but below about \
             200 K even a tabulated curve has run out of \
             table and is held flat, so this floor is a \
             model boundary rather than a measurement",
                                vec![
                                    (
                                        "available".to_string(),
                                        Slot::number(format!("{:.2}", could_pay)),
                                    ),
                                    (
                                        "asked".to_string(),
                                        Slot::number(format!("{:.2}", energy.0 / 1000.0)),
                                    ),
                                ],
                            ),
                        ));
                        }
                    }
                } else {
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::NoSolver,
                        Phrase::bare(
                            "not-modeled.cooling-an-empty-vessel",
                            "cooling an empty vessel (container heat capacity not modelled)",
                        ),
                    ));
                }
            }
            Operator::Stir {
                vessel,
                rpm,
                seconds,
            } => {
                if !rpm.is_finite() || !seconds.is_finite() || *rpm <= 0.0 || *seconds <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel(*vessel)?;
                // A 25 mm bar is the default bench-scale stir bar. The
                // delivered linear speed is physical state, not an animation
                // preset: clients and future transport models consume it.
                let bar_length_m = STIR_BAR_LENGTH_M;
                let tip_speed_m_s = stir_bar_tip_speed_m_s(*rpm);
                let resuspended_fraction =
                    (1.0 - (-tip_speed_m_s * seconds / 0.3).exp()).clamp(0.0, 1.0);
                let solid_portions = v
                    .contents
                    .iter()
                    .filter(|portion| {
                        portion.phase == Phase::Solid
                            && !crate::displacement::is_elemental_metal(&portion.species.0)
                    })
                    .cloned()
                    .collect::<Vec<_>>();
                let rate_coupled = solid_portions
                    .iter()
                    .any(|portion| crate::kinetics::is_surface_catalyst(&portion.species));
                let elapsed_seconds = v.elapsed_seconds;
                let has_liquid = v.liquid_volume().0 > 0.0;
                let vessel_id = v.id;
                let v = self.vessel_mut(*vessel)?;
                let mixed_surface_colours = crate::surface_colour::homogenize(v);
                if has_liquid {
                    for portion in solid_portions {
                        let mut found = false;
                        for lot in &mut v.lots {
                            if lot.species == portion.species && lot.phase == Phase::Solid {
                                lot.suspended_fraction = Some(
                                    lot.suspended_fraction
                                        .unwrap_or(0.0)
                                        .max(resuspended_fraction),
                                );
                                found = true;
                            }
                        }
                        if !found {
                            v.lots.push(MaterialLot {
                                species: portion.species,
                                moles: portion.moles,
                                phase: Phase::Solid,
                                added_at: elapsed_seconds,
                                hydrated_at: None,
                                source: Some("legacy vessel state".to_string()),
                                particle_size_um: None,
                                piece: Default::default(),
                                suspended_fraction: Some(resuspended_fraction),
                                heat_denatured: false,
                            });
                        }
                    }
                    v.resolved.invalidate();
                }
                events.push(Event::Stirred {
                    vessel: vessel_id,
                    rpm: *rpm,
                    seconds: *seconds,
                    bar_length_m,
                    tip_speed_m_s,
                    resuspended_fraction,
                    rate_coupled,
                });
                // KID-13: a suspension dense enough to argue back. Reported
                // here because it is a property of the mixture under *this*
                // stir — the same mixture at rest is a liquid, which is the
                // whole of what oobleck has to teach.
                if let Some(thick) = self
                    .vessel(*vessel)
                    .ok()
                    .and_then(|v| crate::rheology::observe(v, tip_speed_m_s))
                {
                    events.push(Event::Thickened {
                        vessel: vessel_id,
                        solid: SpeciesId::new(thick.solid),
                        strength: thick.strength,
                        solid_mass_fraction: thick.solid_mass_fraction,
                        tip_speed_m_s: thick.tip_speed_m_s,
                        sheared_hard: thick.sheared_hard,
                    });
                }
                if mixed_surface_colours > 0 {
                    events.push(Event::SurfaceColourMixed {
                        vessel: vessel_id,
                        spot_count: mixed_surface_colours,
                    });
                }
                // Stirring is a timed bench operation, not a decorative
                // gesture. Let the selected vessel's slow chemistry run for
                // the delivered duration after the solid has been lifted
                // into suspension. Gravity settling is deliberately disabled
                // while the bar is turning.
                let vessel = self.vessel_mut(*vessel)?;
                let luminol = vessel
                    .unresolved_materials
                    .iter()
                    .any(|p| p.recipe_id.contains("luminol") || p.material.contains("luminol"))
                    || vessel.contents.iter().any(|p| p.species.0 == "luminol");
                let dark_copper = vessel.contents.iter().any(|p| {
                    p.phase == Phase::Solid
                        && p.moles.0 > crate::OBSERVABLE_MOLES
                        && matches!(p.species.0.as_str(), "CuO" | "Cu(OH)2")
                });
                if luminol && dark_copper && *rpm > 50.0 && *seconds > 0.0 {
                    vessel.thermal_state.luminol_copper_stirred = true;
                }
                advance_vessel_time(
                    vessel,
                    *seconds,
                    false,
                    crate::kinetics::KineticContext {
                        mixing_tip_speed_m_s: tip_speed_m_s,
                    },
                    &mut events,
                )?;
                let before = crate::emulsion::observe(vessel)
                    .map(|observation| observation.dispersed_fraction)
                    .unwrap_or(0.0);
                if let Some(emulsion) = crate::emulsion::after_stir(vessel, resuspended_fraction) {
                    if emulsion.dispersed_fraction > before + 1e-9 {
                        events.push(Event::EmulsionChanged {
                            vessel: vessel.id,
                            material: emulsion.material,
                            from_dispersed_fraction: before,
                            to_dispersed_fraction: emulsion.dispersed_fraction,
                            dispersed_volume_l: emulsion.dispersed_volume_l,
                            half_life_seconds: emulsion.half_life_seconds,
                        });
                    }
                }
                // Mechanical air entrainment is for shaking a surfactant
                // solution with no reaction gas; when the same stir makes
                // gas, the gas-driven foam model owns the dose response.
                let gas_event_this_step = events.iter().any(|event| {
                    matches!(
                        event,
                        Event::GasProduced { .. }
                            | Event::GasEvolved { .. }
                            | Event::GasContained { .. }
                    )
                });
                if !gas_event_this_step {
                    if let Some(foam) = crate::foam::agitate_air(vessel, *seconds) {
                        events.push(Event::FoamChanged {
                            vessel: vessel.id,
                            trapped_gas_liters: foam.trapped_gas_liters,
                            volume_liters: foam.volume_liters,
                            height_cm: foam.height_cm,
                            overflow_liters: foam.overflow_liters,
                            half_life_seconds: foam.half_life_seconds,
                        });
                    }
                }
            }
            Operator::Seal {
                vessel,
                headspace_volume,
            } => {
                if headspace_volume.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let previous = v.headspace;
                let source_pressure = v.pressure;
                v.headspace = Headspace::Sealed {
                    volume: *headspace_volume,
                };
                // A dense-gas layer already occupying part of the vessel
                // displaces the room air that can enter when it is sealed:
                // trap room air only in the free volume above the dense gas.
                let dense_total: f64 = v.dense_gas.iter().map(|l| l.moles.0).sum();
                let dense_volume_l = if dense_total > 0.0 {
                    let r = 8_314.462_618;
                    let t = v.temperature.0.max(1.0);
                    dense_total * r * t / source_pressure.0.max(1.0)
                } else {
                    0.0
                };
                let free_volume = (headspace_volume.0 - dense_volume_l).max(0.0);
                let trapped = trap_boundary_gas(v, previous, Liters(free_volume), source_pressure);
                if !v.dense_gas.is_empty() {
                    let dense = std::mem::take(&mut v.dense_gas);
                    for layer in dense {
                        v.deposit(layer.species, layer.moles, Phase::Gas);
                    }
                }
                v.refresh_pressure();
                events.push(Event::VesselSealed {
                    vessel: *vessel,
                    headspace_volume: *headspace_volume,
                    trapped_air: trapped,
                });
            }
            Operator::SetClosure { vessel, closure } => {
                let v = self.vessel_mut(*vessel)?;
                v.closure = *closure;
                events.push(Event::VesselSealed {
                    vessel: *vessel,
                    headspace_volume: v.headspace_volume().unwrap_or(Liters(0.0)),
                    trapped_air: Moles(0.0),
                });
                // A closure is a physical state; the look/test report its
                // effect. Replacing the event with no extra chemistry is
                // deliberate: a stopper fitted to an open vessel has not
                // sealed gas yet until `seal` is used.
            }
            Operator::TransferGas {
                from,
                to,
                fraction,
                dense,
            } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                if !fraction.is_finite() || *fraction < 0.0 || *fraction > 1.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                // Tipping pours a gas down only when the mixture as a whole is
                // heavier than air; its heavy trace does not sort itself out.
                let sinks =
                    !*dense || crate::kit_apparatus::gas_heavier_than_air(self.vessel(*from)?);
                if *fraction > 0.0 && !sinks {
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::bare(
                            "not-modeled.gas-does-not-pour-down",
                            "the gas here is no heavier than air, so it does not flow down into the other vessel when this one is tipped",
                        ),
                    ));
                }
                if *fraction > 0.0 && sinks {
                    let receiver_is_collection_tube = self.vessel(*to)?.label == "collection_tube";
                    let src = self.vessel_mut(*from)?;
                    let mut moved: std::collections::BTreeMap<SpeciesId, f64> =
                        std::collections::BTreeMap::new();
                    for p in src.contents.iter_mut() {
                        if p.phase == Phase::Gas {
                            if *dense
                                && !crate::species::lookup(&p.species)
                                    .is_some_and(|d| d.molar_mass > 33.0)
                            {
                                // Pouring a dense gas transfers the heavy
                                // fraction (CO2/SO2/Cl2/HCl), leaving room-air
                                // nitrogen and oxygen behind in the source.
                                continue;
                            }
                            let take = p.moles.0 * fraction;
                            if take > 0.0 {
                                *moved.entry(p.species.clone()).or_default() += take;
                                p.moles = Moles(p.moles.0 - take);
                            }
                        }
                    }
                    src.contents.retain(|p| p.moles.0 > 1e-15);
                    for layer in src.dense_gas.iter_mut() {
                        let take = layer.moles.0 * fraction;
                        if take > 0.0 {
                            *moved.entry(layer.species.clone()).or_default() += take;
                            layer.moles = Moles(layer.moles.0 - take);
                        }
                    }
                    src.dense_gas.retain(|layer| layer.moles.0 > 1e-15);
                    // Gas held locally at a heated delivery mouth is moved
                    // with the ordinary headspace gas.
                    for region in &mut src.local_regions {
                        for portion in &mut region.products {
                            if portion.phase == Phase::Gas {
                                let take = portion.moles.0 * fraction;
                                if take > 0.0 {
                                    *moved.entry(portion.species.clone()).or_default() += take;
                                    portion.moles = Moles(portion.moles.0 - take);
                                }
                            }
                        }
                        region.products.retain(|portion| portion.moles.0 > 1e-15);
                    }
                    src.local_regions.retain(|region| {
                        !region.products.is_empty()
                            || region.ttl_s > 0.0
                            || region.kind != crate::locality::RegionKind::MouthGas
                    });
                    // A collection tube over water fills its headspace at
                    // roughly atmospheric pressure; excess gas remains with
                    // the source instead of being compressed into a burst.
                    if !*dense && receiver_is_collection_tube {
                        let total: f64 = moved.values().sum();
                        let capacity = 101_325.0 * 0.030 / 1000.0 / (8.314 * 298.15);
                        if total > capacity && total > 0.0 {
                            let scale = capacity / total;
                            for (species, moles) in moved.iter_mut() {
                                let kept = *moles * scale;
                                let excess = *moles - kept;
                                *moles = kept;
                                if excess > 0.0 {
                                    src.deposit(species.clone(), Moles(excess), Phase::Gas);
                                }
                            }
                        }
                    }
                    let dst = self.vessel_mut(*to)?;
                    if moved.keys().any(|species| species.0 == "HCl") {
                        dst.geometry.received_gas_fog = Some("HCl".to_string());
                    }
                    if *dense {
                        for (species, moles) in moved {
                            if let Some(existing) =
                                dst.dense_gas.iter_mut().find(|l| l.species == species)
                            {
                                existing.moles = Moles(existing.moles.0 + moles);
                            } else {
                                dst.dense_gas.push(crate::vessel::DenseGasLayer {
                                    species: species.clone(),
                                    moles: Moles(moles),
                                });
                            }
                            if dst.flame_burning
                                && (species.0 == "CO2" || species.0 == "N2")
                                && moles > crate::kit_apparatus::DENSE_LAYER_MIN_MOLES
                            {
                                dst.flame_burning = false;
                            }
                        }
                    } else {
                        let volume = match dst.label.as_str() {
                            "collection_tube" => 0.030,
                            "gas_jar" => 0.150,
                            _ => 0.100,
                        };
                        if matches!(dst.headspace, Headspace::Open) {
                            dst.headspace = Headspace::Sealed {
                                volume: Liters(volume),
                            };
                        }
                        for (species, moles) in moved {
                            dst.deposit(species, Moles(moles), Phase::Gas);
                        }
                        dst.refresh_pressure();
                    }
                }
            }
            Operator::Regulate {
                vessel,
                pressure,
                initial_volume,
            } => {
                if pressure.0 <= 0.0 || initial_volume.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let previous = v.headspace;
                v.headspace = Headspace::PressureControlled {
                    pressure: *pressure,
                    volume: *initial_volume,
                };
                let trapped = trap_boundary_gas(v, previous, *initial_volume, *pressure);
                v.refresh_pressure();
                events.push(Event::VesselPressureControlled {
                    vessel: *vessel,
                    pressure: *pressure,
                    initial_volume: *initial_volume,
                    trapped_gas: trapped,
                });
            }
            Operator::Sweep { vessel, pressure } => {
                if pressure.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                let gases = vent_headspace(v);
                v.headspace = Headspace::Swept {
                    pressure: *pressure,
                };
                v.refresh_pressure();
                events.push(Event::VesselSwept {
                    vessel: *vessel,
                    pressure: *pressure,
                });
                for (species, moles) in gases {
                    events.push(Event::GasEvolved {
                        vessel: *vessel,
                        species,
                        moles,
                    });
                }
            }
            Operator::Open { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let release_to_flame =
                    v.closure != crate::vessel::MouthClosure::Open && v.label == "collection_tube";
                v.closure = crate::vessel::MouthClosure::Open;
                if release_to_flame {
                    // Removing the stopper from a water-sealed collection
                    // tube exposes the mouth to a flame: the gas is still
                    // there for the immediate pop/blue-flame test.
                    v.refresh_pressure();
                    events.push(Event::VesselOpened { vessel: *vessel });
                } else {
                    let gases = vent_headspace(v);
                    v.headspace = Headspace::Open;
                    v.refresh_pressure();
                    events.push(Event::VesselOpened { vessel: *vessel });
                    for (species, moles) in gases {
                        events.push(Event::GasEvolved {
                            vessel: *vessel,
                            species,
                            moles,
                        });
                    }
                }
            }
            Operator::Discard { vessel } => {
                // A closed boundary is holding an atmosphere of its own.
                // Tipping it into the bin would make that gas vanish with
                // no line saying where it went, so the refusal names the
                // one move that fixes it.
                let source = self.vessel(*vessel)?;
                if matches!(
                    source.headspace,
                    Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
                ) {
                    return Err(BenchError::VesselSealed(*vessel));
                }

                // The ledger is read before anything moves, so a refusal
                // costs nothing and the line cannot describe a state that
                // never existed.
                let mut discarded: Vec<DiscardedPortion> = source
                    .contents
                    .iter()
                    .filter(|portion| portion.phase != Phase::Gas)
                    .filter(|portion| portion.moles.0 > 1e-15)
                    .map(|portion| DiscardedPortion {
                        species: portion.species.clone(),
                        moles: portion.moles,
                        phase: portion.phase,
                    })
                    .collect();
                // Largest first, ties broken by name: a total order, because
                // the same discard has to print the same way on the desktop
                // and in the browser.
                discarded.sort_by(|a, b| {
                    b.moles
                        .0
                        .partial_cmp(&a.moles.0)
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then_with(|| a.species.0.cmp(&b.species.0))
                });
                let mut materials: Vec<String> = source
                    .unresolved_materials
                    .iter()
                    .filter(|portion| portion.amount > 1e-15)
                    .map(|portion| portion.material.clone())
                    .collect();
                materials.sort();
                materials.dedup();
                let moles_total = Moles(discarded.iter().map(|portion| portion.moles.0).sum());
                let mass_before = source.mass().0;

                if self.move_to_spill(
                    *vessel,
                    &SpillDestination::Waste,
                    1.0,
                    SpillKind::Discarded,
                    screen,
                    &mut events,
                )? {
                    // Weighed as a difference, so whatever the vessel holds
                    // that this move does not take — a sorbent bed, a lump
                    // of chalk, an exchanger's load — cannot be counted as
                    // thrown away.
                    let grams_total = mass_before - self.vessel(*vessel)?.mass().0;

                    // The headspace above what was tipped away goes to the
                    // room, exactly as it does when a vessel is opened. The
                    // boundary itself is untouched: an open vessel stays
                    // open, and a swept one keeps its carrier gas.
                    let v = self.vessel_mut(*vessel)?;
                    let gases = vent_headspace(v);
                    v.refresh_pressure();
                    for (species, moles) in gases {
                        events.push(Event::GasEvolved {
                            vessel: *vessel,
                            species,
                            moles,
                        });
                    }

                    events.push(Event::Discarded {
                        vessel: *vessel,
                        into: SpillDestination::Waste,
                        moles_total,
                        grams_total,
                        species: discarded,
                        materials,
                    });
                } else {
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
            }
            Operator::Spill {
                from,
                destination,
                fraction,
                replay_seed,
            } => {
                if !fraction.is_finite() || !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                if *fraction == 0.0 {
                    return Ok(events);
                }
                if self.is_broken(*from) {
                    return Err(BenchError::BrokenVessel(*from));
                }
                self.move_to_spill(
                    *from,
                    destination,
                    *fraction,
                    SpillKind::Poured,
                    screen,
                    &mut events,
                )?;
                events.push(Event::SpillCreated {
                    destination: destination.clone(),
                    source: *from,
                    fraction: *fraction,
                    replay_seed: *replay_seed,
                });
            }
            Operator::Impact {
                vessel,
                impulse_ns,
                destination_if_broken,
                replay_seed,
            } => {
                if !impulse_ns.is_finite() || *impulse_ns < 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                if self.is_broken(*vessel) {
                    return Err(BenchError::BrokenVessel(*vessel));
                }
                let kind = self.vessel(*vessel)?.label.as_str();
                let threshold = impact_threshold_ns(kind);
                if *impulse_ns < threshold {
                    events.push(Event::CollisionWithstood {
                        vessel: *vessel,
                        impulse_ns: *impulse_ns,
                        replay_seed: *replay_seed,
                    });
                } else {
                    self.move_to_spill(
                        *vessel,
                        destination_if_broken,
                        1.0,
                        SpillKind::Broken,
                        screen,
                        &mut events,
                    )?;
                    self.broken_vessels.push(*vessel);
                    events.push(Event::ContainerBroken {
                        vessel: *vessel,
                        destination: destination_if_broken.clone(),
                        impulse_ns: *impulse_ns,
                        replay_seed: *replay_seed,
                    });
                    events.push(Event::SpillCreated {
                        destination: destination_if_broken.clone(),
                        source: *vessel,
                        fraction: 1.0,
                        replay_seed: *replay_seed,
                    });
                }
            }
            Operator::RecoverSpill {
                destination,
                to,
                fraction,
            } => {
                if !fraction.is_finite() || !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                if *fraction == 0.0 {
                    return Ok(events);
                }
                if self.is_broken(*to) {
                    return Err(BenchError::BrokenVessel(*to));
                }
                if self.recover_spill(destination, *to, *fraction, screen, &mut events)? {
                    events.push(Event::SpillRecovered {
                        destination: destination.clone(),
                        to: *to,
                        fraction: *fraction,
                    });
                } else {
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
            }
            Operator::Decant { from, to, fraction } => {
                if !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                // Work out what would move, without mutating yet.
                let (would_move, unresolved_move, t_from) = {
                    let src = self.vessel(*from)?;
                    let moved: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                        .filter_map(|p| {
                            let n = Moles(p.moles.0 * fraction);
                            (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                        })
                        .collect();
                    let unresolved: Vec<_> = src
                        .unresolved_materials
                        .iter()
                        .filter(|portion| material::unresolved_portion_is_liquid(portion))
                        .map(|portion| {
                            let mut moved = portion.clone();
                            moved.amount *= fraction;
                            moved
                        })
                        .filter(|portion| portion.amount > 1e-15)
                        .collect();
                    (moved, unresolved, src.temperature)
                };

                let created_destination = !self.vessels.iter().any(|vessel| vessel.id == *to);
                self.ensure_destination(*to, &mut events);

                // L0 on the prospective target state, before mutation —
                // pouring one vessel into another can create the hazard.
                let mut probe = self.vessel(*to)?.clone();
                for (s, n, phase) in &would_move {
                    probe.deposit(s.clone(), *n, *phase);
                }
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        if created_destination {
                            self.vessels.retain(|vessel| vessel.id != *to);
                            events.retain(|event| {
                                !matches!(event, Event::VesselCreated { vessel } if *vessel == *to)
                            });
                        }
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // Pouring disturbs both free surfaces. Release any localized
                // dye into the ordinary conserved liquid inventory before
                // proportional withdrawal; a zero-fraction rehearsal changes
                // no physical state.
                if *fraction > 0.0 {
                    for id in [*from, *to] {
                        let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
                        if count > 0 {
                            events.push(Event::SurfaceColourMixed {
                                vessel: id,
                                spot_count: count,
                            });
                        }
                    }
                }

                // Apply: take the liquid fraction out of `from`…
                let (portions, aqueous_snapshot, moved_protein, moved_protein_denatured) = {
                    let src = self.vessel_mut(*from)?;
                    let aqueous_snapshot = AqueousTransferSnapshot::take(src, *fraction)?;
                    for p in src.contents.iter_mut() {
                        if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                            p.moles = Moles(p.moles.0 * (1.0 - fraction));
                        }
                    }
                    src.contents.retain(|p| p.moles.0 > 1e-15);
                    for portion in &mut src.unresolved_materials {
                        if material::unresolved_portion_is_liquid(portion) {
                            portion.amount *= 1.0 - fraction;
                        }
                    }
                    src.unresolved_materials
                        .retain(|portion| portion.amount > 1e-15);
                    let moved_protein = src.dissolved_protein_g * fraction;
                    let protein_denatured = src.dissolved_protein_denatured_fraction;
                    src.dissolved_protein_g -= moved_protein;
                    if src.dissolved_protein_g <= 1e-15 {
                        src.dissolved_protein_g = 0.0;
                        src.dissolved_protein_denatured_fraction = 0.0;
                    }
                    (
                        would_move,
                        aqueous_snapshot,
                        moved_protein,
                        protein_denatured,
                    )
                };
                // …and mix it into `to` with the energy balance.
                let dst = self.vessel_mut(*to)?;
                dst.dissolved_protein_g += moved_protein;
                if moved_protein > 0.0 {
                    dst.dissolved_protein_denatured_fraction = moved_protein_denatured;
                }
                if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(dst, t_from, |t| {
                        portions_enthalpy(
                            portions.iter().map(|(s, n, p)| (s, n.0, *p)),
                            t_from.0,
                            t,
                        )
                    });
                    if !portions.is_empty() && (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *to,
                            from: dst.temperature,
                            to: t_new,
                        });
                    }
                    dst.temperature = t_new;
                }
                for (s, n, phase) in portions {
                    dst.deposit(s, n, phase);
                }
                dst.unresolved_materials.extend(unresolved_move);
                if let Some(aqueous_snapshot) = aqueous_snapshot {
                    aqueous_snapshot.deposit(dst)?;
                }
                events.push(Event::Transferred {
                    from: *from,
                    to: *to,
                    fraction: *fraction,
                });
            }
            Operator::Mix {
                a,
                b,
                into,
                fraction_a,
                fraction_b,
            } => {
                if !(0.0..=1.0).contains(fraction_a) || !(0.0..=1.0).contains(fraction_b) {
                    return Err(BenchError::BadFraction);
                }
                if a == into || b == into {
                    return Err(BenchError::SelfTransfer);
                }
                if a == b {
                    return Err(BenchError::SelfTransfer);
                }
                // Gather what would move from each source.
                let (move_a, unresolved_a, t_a) = {
                    let src = self.vessel(*a)?;
                    let moved: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                        .filter_map(|p| {
                            let n = Moles(p.moles.0 * fraction_a);
                            (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                        })
                        .collect();
                    let unresolved: Vec<_> = src
                        .unresolved_materials
                        .iter()
                        .filter(|portion| material::unresolved_portion_is_liquid(portion))
                        .map(|portion| {
                            let mut moved = portion.clone();
                            moved.amount *= fraction_a;
                            moved
                        })
                        .filter(|portion| portion.amount > 1e-15)
                        .collect();
                    (moved, unresolved, src.temperature)
                };
                let (move_b, unresolved_b, t_b) = {
                    let src = self.vessel(*b)?;
                    let moved: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                        .filter_map(|p| {
                            let n = Moles(p.moles.0 * fraction_b);
                            (n.0 > 0.0).then(|| (p.species.clone(), n, p.phase))
                        })
                        .collect();
                    let unresolved: Vec<_> = src
                        .unresolved_materials
                        .iter()
                        .filter(|portion| material::unresolved_portion_is_liquid(portion))
                        .map(|portion| {
                            let mut moved = portion.clone();
                            moved.amount *= fraction_b;
                            moved
                        })
                        .filter(|portion| portion.amount > 1e-15)
                        .collect();
                    (moved, unresolved, src.temperature)
                };

                // L0 on the prospective target state.
                let mut probe = self.vessel(*into)?.clone();
                for (s, n, phase) in move_a.iter().chain(move_b.iter()) {
                    probe.deposit(s.clone(), *n, *phase);
                }
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // Combining streams is itself mechanical mixing. Only a
                // source that contributes liquid is disturbed; the receiving
                // surface is disturbed when either stream contributes.
                for (id, active) in [
                    (*a, *fraction_a > 0.0),
                    (*b, *fraction_b > 0.0),
                    (*into, *fraction_a > 0.0 || *fraction_b > 0.0),
                ] {
                    if active {
                        let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
                        if count > 0 {
                            events.push(Event::SurfaceColourMixed {
                                vessel: id,
                                spot_count: count,
                            });
                        }
                    }
                }

                // The measured hydroxide/proton coordinates travel with
                // their liquid exactly as on a pour. Left behind, a mixed
                // strong acid and strong base met no hydroxide in the
                // receiver's StepStart and the neutralisation heat
                // (~-55.8 kJ/mol) was never charged: the mixture sat at
                // the average of its two inlet temperatures.
                let snapshot_a = AqueousTransferSnapshot::take(self.vessel_mut(*a)?, *fraction_a)?;
                let snapshot_b = AqueousTransferSnapshot::take(self.vessel_mut(*b)?, *fraction_b)?;
                // Withdraw fractions from sources.
                {
                    let src_a = self.vessel_mut(*a)?;
                    for p in src_a.contents.iter_mut() {
                        if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                            p.moles = Moles(p.moles.0 * (1.0 - fraction_a));
                        }
                    }
                    src_a.contents.retain(|p| p.moles.0 > 1e-15);
                    for portion in &mut src_a.unresolved_materials {
                        if material::unresolved_portion_is_liquid(portion) {
                            portion.amount *= 1.0 - fraction_a;
                        }
                    }
                    src_a
                        .unresolved_materials
                        .retain(|portion| portion.amount > 1e-15);
                    src_a.solution = None;
                }
                {
                    let src_b = self.vessel_mut(*b)?;
                    for p in src_b.contents.iter_mut() {
                        if matches!(p.phase, Phase::Liquid | Phase::Aqueous) {
                            p.moles = Moles(p.moles.0 * (1.0 - fraction_b));
                        }
                    }
                    src_b.contents.retain(|p| p.moles.0 > 1e-15);
                    for portion in &mut src_b.unresolved_materials {
                        if material::unresolved_portion_is_liquid(portion) {
                            portion.amount *= 1.0 - fraction_b;
                        }
                    }
                    src_b
                        .unresolved_materials
                        .retain(|portion| portion.amount > 1e-15);
                    src_b.solution = None;
                }

                // Deposit into target with adiabatic energy balance.
                let dst = self.vessel_mut(*into)?;
                if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                    // Three-body adiabatic mix: vessel + stream_a + stream_b.
                    // One root, three enthalpies, all measured from where
                    // their own matter currently is.
                    let held = dst.temperature.0;
                    let lo = held.min(t_a.0).min(t_b.0);
                    let hi = held.max(t_a.0).max(t_b.0);
                    let t_new = crate::solve::adiabatic_rest_temperature(lo, hi, |t| {
                        dst.energy_between(held, t)
                            + portions_enthalpy(
                                move_a.iter().map(|(s, n, p)| (s, n.0, *p)),
                                t_a.0,
                                t,
                            )
                            + portions_enthalpy(
                                move_b.iter().map(|(s, n, p)| (s, n.0, *p)),
                                t_b.0,
                                t,
                            )
                    });
                    if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *into,
                            from: dst.temperature,
                            to: t_new,
                        });
                    }
                    dst.temperature = t_new;
                }
                for (s, n, phase) in move_a.into_iter().chain(move_b) {
                    dst.deposit(s, n, phase);
                }
                let protein_from_a = self.vessel(*a)?.dissolved_protein_g * fraction_a;
                let protein_from_b = self.vessel(*b)?.dissolved_protein_g * fraction_b;
                let protein_denatured_a = self.vessel(*a)?.dissolved_protein_denatured_fraction;
                let protein_denatured_b = self.vessel(*b)?.dissolved_protein_denatured_fraction;
                for (id, fraction) in [(*a, *fraction_a), (*b, *fraction_b)] {
                    let src = self.vessel_mut(id)?;
                    src.dissolved_protein_g *= 1.0 - fraction;
                    if src.dissolved_protein_g <= 1e-15 {
                        src.dissolved_protein_g = 0.0;
                        src.dissolved_protein_denatured_fraction = 0.0;
                    }
                }
                let dst = self.vessel_mut(*into)?;
                dst.unresolved_materials
                    .extend(unresolved_a.into_iter().chain(unresolved_b));
                dst.dissolved_protein_g += protein_from_a + protein_from_b;
                if protein_from_a + protein_from_b > 0.0 {
                    dst.dissolved_protein_denatured_fraction = if protein_from_a >= protein_from_b {
                        protein_denatured_a
                    } else {
                        protein_denatured_b
                    };
                }
                for snapshot in [snapshot_a, snapshot_b].into_iter().flatten() {
                    snapshot.deposit(dst)?;
                }
                events.push(Event::Mixed {
                    a: *a,
                    b: *b,
                    into: *into,
                    fraction_a: *fraction_a,
                    fraction_b: *fraction_b,
                    temperature_a: t_a,
                    temperature_b: t_b,
                    temperature_into: dst.temperature,
                });
            }
            Operator::Filter { from, to } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                let separated = self
                    .vessel_mut(*from)
                    .ok()
                    .and_then(crate::biopolymer::separate_curds_and_whey);
                if let Some(sep) = &separated {
                    events.push(Event::ReactionOccurred {
                        vessel: *from,
                        equation: format!(
                            "milk curds separate as retained casein ({:.3} g) and whey carrying dissolved lactose ({:.3} g)",
                            sep.casein_mass_g, sep.lactose_mass_g
                        ),
                    });
                }
                // Everything liquid + dissolved would move; probe the target.
                let (would_move, t_from) = {
                    let src = self.vessel(*from)?;
                    let moved: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| matches!(p.phase, Phase::Liquid | Phase::Aqueous))
                        .map(|p| (p.species.clone(), p.moles, p.phase))
                        .collect();
                    (moved, src.temperature)
                };
                let created_destination = !self.vessels.iter().any(|vessel| vessel.id == *to);
                self.ensure_destination(*to, &mut events);
                let mut probe = self.vessel(*to)?.clone();
                for (s, n, phase) in &would_move {
                    probe.deposit(s.clone(), *n, *phase);
                }
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        if created_destination {
                            self.vessels.retain(|vessel| vessel.id != *to);
                            events.retain(|event| {
                                !matches!(event, Event::VesselCreated { vessel } if *vessel == *to)
                            });
                        }
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }

                // A full filtration pour also destroys localized surface-drop
                // geometry on both sides; dye conservation remains in the
                // resolved portions transferred below.
                for id in [*from, *to] {
                    let count = crate::surface_colour::homogenize(self.vessel_mut(id)?);
                    if count > 0 {
                        events.push(Event::SurfaceColourMixed {
                            vessel: id,
                            spot_count: count,
                        });
                    }
                }

                let src = self.vessel_mut(*from)?;
                let aqueous_snapshot = AqueousTransferSnapshot::take(src, 1.0)?;
                // Filtration is the bench's liquid/solid separation step:
                // water-extractable protein in meat and similar materials
                // leaches into the filtrate while the solid remains.
                crate::protein::extract_into_liquid(src);
                let dissolved_protein = src.dissolved_protein_g;
                let dissolved_protein_denatured = src.dissolved_protein_denatured_fraction;
                let dissolved_protein_share = if src.dissolved_protein_g > 0.0 {
                    1.0
                } else {
                    0.0
                };
                src.dissolved_protein_g = 0.0;
                src.dissolved_protein_denatured_fraction = 0.0;
                // Filtering selects only liquid/aqueous matter. Gas is not
                // a filtrate or an implicit exhaust; preserve its owner.
                src.contents
                    .retain(|p| !matches!(p.phase, Phase::Liquid | Phase::Aqueous));
                let dst = self.vessel_mut(*to)?;
                if dissolved_protein_share > 0.0 {
                    dst.dissolved_protein_g += dissolved_protein;
                    if dissolved_protein > 0.0 {
                        dst.dissolved_protein_denatured_fraction = dissolved_protein_denatured;
                    }
                }
                if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                    let settled = adiabatic_mix_into(dst, t_from, |t| {
                        portions_enthalpy(
                            would_move.iter().map(|(s, n, p)| (s, n.0, *p)),
                            t_from.0,
                            t,
                        )
                    });
                    dst.temperature = settled;
                }
                for (s, n, phase) in would_move {
                    dst.deposit(s, n, phase);
                }
                if let Some(aqueous_snapshot) = aqueous_snapshot {
                    aqueous_snapshot.deposit(dst)?;
                }
                events.push(Event::Filtered {
                    from: *from,
                    to: *to,
                });
            }
            Operator::Magnet { from, to } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                let (magnetic_solids, remained_ids) = {
                    let src = self.vessel(*from)?;
                    let mag: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| {
                            p.phase == Phase::Solid
                                && species::lookup(&p.species).is_some_and(|d| d.magnetic)
                        })
                        .map(|p| (p.species.clone(), p.moles, p.phase))
                        .collect();
                    let rem: Vec<_> = src
                        .contents
                        .iter()
                        .filter(|p| {
                            p.phase == Phase::Solid
                                && !species::lookup(&p.species).is_some_and(|d| d.magnetic)
                        })
                        .map(|p| p.species.clone())
                        .collect();
                    (mag, rem)
                };
                if magnetic_solids.is_empty() {
                    events.push(Event::MagnetSeparated {
                        from: *from,
                        to: *to,
                        attracted: vec![],
                        remained: remained_ids,
                    });
                } else {
                    let src = self.vessel_mut(*from)?;
                    src.contents.retain(|p| {
                        !(p.phase == Phase::Solid
                            && species::lookup(&p.species).is_some_and(|d| d.magnetic))
                    });
                    let dst = self.vessel_mut(*to)?;
                    let attracted_ids: Vec<_> =
                        magnetic_solids.iter().map(|(s, _, _)| s.clone()).collect();
                    for (s, n, phase) in magnetic_solids {
                        dst.deposit(s, n, phase);
                    }
                    events.push(Event::MagnetSeparated {
                        from: *from,
                        to: *to,
                        attracted: attracted_ids,
                        remained: remained_ids,
                    });
                }
            }
            Operator::Ignite { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                if v.label == "tea_light"
                    && v.contents
                        .iter()
                        .any(|p| matches!(p.species.0.as_str(), "paraffin" | "candle_wax" | "wax"))
                {
                    v.flame_burning = true;
                }
                if v.is_empty() {
                    // Nothing there is nothing to describe: no candidate,
                    // no gas to take an oxygen fraction of, no gap to any
                    // temperature. `NoFuel` with every reading absent is
                    // the honest shape of an empty beaker.
                    events.push(Event::DidNotIgnite {
                        vessel: *vessel,
                        reason: crate::ops::DidNotIgniteReason::NoFuel,
                        fuel: None,
                        fuel_moles: None,
                        oxygen_fraction: None,
                        gap_k: None,
                    });
                } else if crate::flame::is_flame_test_sample(&v.contents) {
                    // A salt in a flame is a flame test, not a combustion:
                    // nothing here can burn, so no solver is asked whether
                    // it does (AN-001: NaBr went through the thermal solver
                    // and came back "not converged, no fuel"). The cations
                    // colour the flame and the vessel is left as it was.
                    let (lit, refused) = crate::flame::flame_events(*vessel, &v.contents);
                    events.extend(lit);
                    events.extend(refused);
                    *disposition = ApplyDisposition::Unchanged;
                } else if let Some(refused) =
                    crate::flash_point::refusal(v).or_else(|| combustion::metal_will_not_burn(v))
                {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(refused);
                } else if let Some(flame) = combustion::flame_at_spark(v) {
                    // The spark resolved where it is held — in the
                    // headspace gas, on a candle over water, on magnesium
                    // in a closed jar — without raising the whole vessel
                    // to flame temperature (`combustion::flame_at_spark`).
                    if !flame.iter().any(|e| matches!(e, Event::Ignited { .. })) {
                        *disposition = ApplyDisposition::Unchanged;
                    }
                    events.extend(flame);
                } else {
                    // A match brings a small volume to flame temperature.
                    // Whether anything catches is for the solvers to say;
                    // if nothing does, `step_with` puts the spark back out.
                    let from = v.temperature;
                    if from.0 < IGNITION_K {
                        v.temperature = Kelvin(IGNITION_K);
                    }
                    v.ignition = true;
                    v.lit_from = Some(from);
                    let flame = v
                        .contents
                        .iter()
                        .filter_map(|p| species::lookup(&p.species))
                        .find_map(|d| d.flame_colour)
                        .map(str::to_string);
                    events.push(Event::Ignited {
                        vessel: *vessel,
                        flame,
                        energy_j: None,
                    });
                }
            }
            Operator::Evaporate { vessel, fraction } => {
                if !(0.0..=1.0).contains(fraction) {
                    return Err(BenchError::BadFraction);
                }
                let v = self.vessel_mut(*vessel)?;
                let water = SpeciesId::new("water");
                // Only liquid water evaporates here; ice and vapour are not debited.
                let present = Moles(
                    v.contents
                        .iter()
                        .filter(|p| p.species == water && p.phase == Phase::Liquid)
                        .map(|p| p.moles.0)
                        .sum(),
                );
                if present.0 <= 0.0 {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::NothingToActOn,
                        Phrase::bare(
                            "not-modeled.nothing-to-evaporate",
                            "nothing to evaporate — no water in the vessel",
                        ),
                    ));
                } else {
                    let leaving = Moles(present.0 * fraction);
                    // On the hotplate it boils, whatever the thermometer says.
                    let carried = crate::solve::carried_by_steam(v, leaving.0);
                    let removed = v.withdraw_phase(&water, leaving, Phase::Liquid);
                    events.extend(carried.leave(v));
                    if *fraction >= 1.0 {
                        // Nor does what the gases gave back stay behind.
                        let crumb = v.moles_of(&water);
                        v.withdraw_phase(&water, crumb, Phase::Liquid);
                    }
                    // The hotplate also pays for parting the water from what
                    // is dissolved in it.
                    crate::hmix::excess_taken_from(v);
                    events.push(Event::Evaporated {
                        vessel: *vessel,
                        moles: removed,
                    });
                    // Taking the last of the solvent leaves dissolved
                    // matter with nothing to be dissolved in.
                    //
                    // The mass is right and the chemistry is not: 0.1 mol of
                    // chloride ion, labelled Aqueous, in a beaker holding no
                    // water. Nothing catches it either, because with no
                    // solvent left no aqueous solver applies — so unlike
                    // evaporating to 99%, where all three databases refuse
                    // the 100 mol/kgw brine out loud, the impossible state
                    // arrives in silence.
                    //
                    // The bench cannot fix it by crystallising, because
                    // which solids form is not decidable from the ions
                    // alone: sodium, potassium, chloride and nitrate in one
                    // beaker can dry to more than one set of salts, and
                    // guessing one would be inventing a result. So it says
                    // what it is holding and what it cannot decide.
                    // A liquid at least as ready to leave as the water has
                    // gone with it; what is left liquid is involatile.
                    if v.moles_of(&water).0 <= 0.0 {
                        crate::dryness::release_volatile_liquids(v, &mut events);
                    }
                    let dry = v.moles_of(&water).0 <= 0.0
                        && !v.contents.iter().any(|p| p.phase == Phase::Liquid);
                    if dry {
                        if let Some(mark) = v.lemon_paper_mark.as_mut() {
                            if !mark.dry {
                                mark.dry = true;
                                events.push(Event::LemonPaperDried { vessel: *vessel });
                            }
                        }
                    }
                    // Said from here, and not from the honesty pass, and
                    // the reason is evidence rather than tidiness. "There
                    // is no water and something is still filed as
                    // dissolved" looks like a stranded solution and is
                    // not always one: a kneaded dough holds its water in
                    // the flour matrix and pours NONE into the beaker, so
                    // a fermentation product filed aqueous beside it
                    // would trip that test with nothing wrong. What makes
                    // the claim safe is knowing the water LEFT, and only
                    // the two places that removed it know that. This is
                    // one of them; `solve::StateEquilibrator`'s boiling
                    // branch is the other, and it says the same sentence.
                    //
                    // Since 2026-11-24 (C1 audit) the residue a dry dish CAN
                    // only form is booked first (`dryness`): a common-ion
                    // residue is decidable, and a molecular solute is its
                    // own solid. What is left after that is the genuinely
                    // undecidable part, and only that is named stranded.
                    let stranded: Vec<&str> = if dry {
                        let residue = crate::dryness::crystallise_to_dryness(v);
                        events.extend(residue.events);
                        events.extend(crate::dryness::residue_heat_capacity_event(v));
                        residue.stranded
                    } else {
                        Vec::new()
                    };
                    if dry && !stranded.is_empty() {
                        events.push(Event::not_modeled(
                            *vessel,
                            crate::ops::NotModelledCause::NoSolver,
                            crate::solve::stranded_solutes(&stranded),
                        ));
                    }
                    // No energy is charged for the vaporisation, and that
                    // is decided rather than forgotten: `evaporate` means
                    // the dish is on a hotplate, and the ~40.7 kJ/mol comes
                    // from outside the ledger as it does in the lab.
                    // Charging for it without modelling the burner would
                    // have a beaker freeze itself dry, which is further
                    // from the truth than saying nothing. The consequence,
                    // written up in PLAN's known gaps: the thermometer
                    // after this operator is not a claim.
                    //
                    // While water is left, other liquids would co-evaporate
                    // by relative volatility, which is `distil`'s job; say
                    // so. Once it has gone the volatile ones went above, and
                    // an involatile one is simply still there.
                    let other_liquids: Vec<&str> = v
                        .contents
                        .iter()
                        .filter(|p| p.phase == Phase::Liquid && p.species != water)
                        .filter_map(|p| species::lookup(&p.species).map(|d| d.name))
                        .collect();
                    if v.moles_of(&water).0 > 0.0 && !other_liquids.is_empty() {
                        events.push(Event::not_modeled(
                                        *vessel,
                                        crate::ops::NotModelledCause::NoSolver,
                                        Phrase::new(
                                            "not-modeled.co-evaporation",
                                            "co-evaporation of {liquids} needs vapour-liquid equilibrium — that is `distil`'s job; only the water was removed",
                                            vec![(
                                                "liquids".to_string(),
                                                Slot::terms("species", other_liquids),
                                            )],
                                        ),
                                    ));
                    }
                }
            }
            Operator::Distil {
                from,
                to,
                fraction,
                energy,
                stages,
            } => {
                let take = match (fraction, energy) {
                    (Some(f), None) => {
                        if !(0.0..=1.0).contains(f) {
                            return Err(BenchError::BadFraction);
                        }
                        kerotakis_thermo::vle::StillTake::Fraction(*f)
                    }
                    (None, Some(e)) => {
                        if e.0 < 0.0 {
                            return Err(BenchError::BadFraction);
                        }
                        kerotakis_thermo::vle::StillTake::EnergyKj(e.0 / 1000.0)
                    }
                    // Exactly one way of asking; both or neither is a
                    // malformed request, not a chemistry question.
                    _ => return Err(BenchError::BadFraction),
                };
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                self.vessel(*to)?; // the receiver must exist before the boil
                let water = SpeciesId::new("water");
                let ethanol = SpeciesId::new("ethanol");
                let src = self.vessel_mut(*from)?;
                match crate::volatility::additional_solvent_cut(src, take, *stages) {
                    Err(reason) => {
                        *disposition = ApplyDisposition::Unchanged;
                        events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            reason,
                        ));
                        return Ok(events);
                    }
                    Ok(Some((ids, cut))) => {
                        let t_from = src.temperature;
                        let mut components = Vec::new();
                        for (id, amount) in ids.into_iter().zip(cut.overhead) {
                            let liquid = src.withdraw_phase(&id, Moles(amount), Phase::Liquid);
                            let aqueous = src.withdraw_phase(
                                &id,
                                Moles((amount - liquid.0).max(0.0)),
                                Phase::Aqueous,
                            );
                            components.push((id, Moles(liquid.0 + aqueous.0)));
                        }
                        // The burner pays for parting them.
                        crate::hmix::excess_taken_from(src);
                        let dst = self.vessel_mut(*to)?;
                        dst.excess_enthalpy_j += crate::hmix::condensed_together(
                            components.iter().map(|(id, n)| (id, n.0)),
                        );
                        if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                            // The condensate is priced along each component's
                            // own Cp(T), the same way the receiver charges its
                            // own contents. A flat `n · Cp` for the incoming
                            // side against an integrated one for the vessel is
                            // exactly the mismatch #509 removed everywhere else.
                            let t_new = adiabatic_mix_into(dst, t_from, |t| {
                                portions_enthalpy(
                                    components.iter().map(|(id, n)| (id, n.0, Phase::Liquid)),
                                    t_from.0,
                                    t,
                                )
                            });
                            if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                                events.push(Event::TemperatureChanged {
                                    vessel: *to,
                                    from: dst.temperature,
                                    to: t_new,
                                });
                            }
                            dst.temperature = t_new;
                        }
                        for (id, n) in &components {
                            if n.0 > 0.0 {
                                dst.deposit(id.clone(), *n, Phase::Liquid);
                            }
                        }
                        let amount_of = |key: &SpeciesId| {
                            components
                                .iter()
                                .find(|(id, _)| id == key)
                                .map(|(_, n)| *n)
                                .unwrap_or(Moles(0.0))
                        };
                        events.push(Event::Distilled {
                            from: *from, to: *to, water: amount_of(&water), ethanol: amount_of(&ethanol),
                            components,
                            model: "Rayleigh batch cut. Activities from measured mutual solubilities (van Laar) for water and a liquid that does not mix with it, from the UNIFAC group model otherwise, and ideal where neither applies; azeotropes and two boiling layers follow from them. Vapour pressures by Clausius-Clapeyron with a constant latent heat within 80 K of every normal boiling point; USCG CHRIS June 1999 fields 9.2/9.3/9.12 for methanol and 2-propanol. Dissolved solids without registered volatility stay behind and lower the vapour pressure of the water. Stages are ideal, at total reflux: an upper bound for a column. Reported energy counts only withdrawn condensate latent heat, excluding reflux/reboiler circulation and sensible heating. Sensible condensate mixing uses the source temperature.".to_string(),
                            at: Kelvin(cut.t_start_k), ended: Kelvin(cut.t_end_k),
                            stages: *stages, energy_kj: cut.energy_kj, azeotropic: false,
                        });
                        return Ok(events);
                    }
                    Ok(None) => {}
                }
                // Ethanol counts in either label: with water present the
                // aqueous pass files it as dissolved (it has no derived
                // role, so it dissolves without speciation), and alone it
                // is a liquid. Both are the same volatile matter.
                let w: f64 = src
                    .contents
                    .iter()
                    .filter(|p| p.species == water && p.phase == Phase::Liquid)
                    .map(|p| p.moles.0)
                    .sum();
                let e: f64 = src
                    .contents
                    .iter()
                    .filter(|p| {
                        p.species == ethanol
                            && (p.phase == Phase::Liquid || p.phase == Phase::Aqueous)
                    })
                    .map(|p| p.moles.0)
                    .sum();
                let volatile = w + e;
                if volatile <= 0.0 {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::NotParameterised,
                        Phrase::bare(
                            "not-modeled.distil-without-water-or-ethanol",
                            "distillation of a vessel in which no liquid can boil off",
                        ),
                    ));
                } else {
                    let pressure_kpa = src.pressure.0 / 1000.0;
                    match kerotakis_thermo::vle::ethanol_water_still_checked(
                        w,
                        e,
                        take,
                        *stages,
                        pressure_kpa,
                    ) {
                        Err(error) => {
                            *disposition = ApplyDisposition::Unchanged;
                            events.push(Event::not_modeled(
                                *from,
                                crate::ops::NotModelledCause::ModelBoundary,
                                binary_still_refusal_phrase(error),
                            ));
                            return Ok(events);
                        }
                        Ok(cut) => {
                            // The Rayleigh cut: vapour composition follows
                            // the pot as it drifts, through `stages` ideal
                            // stages at total reflux — the honest upper
                            // bound a real column cannot beat. The energy
                            // number is the latent heat the burner paid
                            // and the condenser dumped; it never touches
                            // the vessel ledger, and the event says so.
                            let removed_e = src.withdraw_phases(
                                &ethanol,
                                Moles(cut.ethanol_over),
                                &[Phase::Liquid, Phase::Aqueous],
                            );
                            let removed_w =
                                src.withdraw_phase(&water, Moles(cut.water_over), Phase::Liquid);
                            let at = Kelvin(cut.t_start_c + 273.15);
                            let ended = Kelvin(cut.t_end_c + 273.15);
                            let energy_kj = cut.energy_kj;
                            let azeotropic = cut.azeotrope_limited;
                            // The condensate carries the source's sensible
                            // enthalpy into the receiver (adiabatic mixing,
                            // the decant rule): the boil's latent and
                            // sensible surplus came from the burner and is
                            // externally powered, so the ledger must not
                            // invent it. `at` reports where it boiled, not
                            // what the receiver's thermometer reads.
                            let t_from = src.temperature;
                            crate::hmix::excess_taken_from(src);
                            let dst = self.vessel_mut(*to)?;
                            dst.excess_enthalpy_j += crate::hmix::condensed_together(
                                [(&water, removed_w.0), (&ethanol, removed_e.0)].into_iter(),
                            );
                            if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                                // The distillate arrives as liquid, which is
                                // what it condenses to in the receiver.
                                let t_new = adiabatic_mix_into(dst, t_from, |t| {
                                    portions_enthalpy(
                                        [
                                            (&water, removed_w.0, Phase::Liquid),
                                            (&ethanol, removed_e.0, Phase::Liquid),
                                        ],
                                        t_from.0,
                                        t,
                                    )
                                });
                                if (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                                    events.push(Event::TemperatureChanged {
                                        vessel: *to,
                                        from: dst.temperature,
                                        to: t_new,
                                    });
                                }
                                dst.temperature = t_new;
                            }
                            if removed_w.0 > 0.0 {
                                dst.deposit(water.clone(), removed_w, Phase::Liquid);
                            }
                            if removed_e.0 > 0.0 {
                                dst.deposit(ethanol.clone(), removed_e, Phase::Liquid);
                            }
                            // Like `evaporate`, the still is externally
                            // powered: the latent heat is billed on the
                            // event, not the ledger, and the thermometer
                            // after this operator is not a claim (PLAN,
                            // known gaps).
                            events.push(Event::Distilled {
                                from: *from,
                                to: *to,
                                water: removed_w,
                                ethanol: removed_e,
                                components: vec![(water, removed_w), (ethanol, removed_e)],
                                model: String::new(),
                                at,
                                ended,
                                stages: *stages,
                                energy_kj,
                                azeotropic,
                            });
                        }
                    }
                }
            }
            Operator::Drain { from, to } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                let source = self.vessel(*from)?.clone();
                self.validate_numeric_state()?;
                let pair = match crate::layers::try_layers(&source) {
                    Ok(pair) => pair,
                    Err(error) => {
                        events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            liquid_partition_refusal(
                                &SpeciesId::new("hexane"),
                                source.temperature.0,
                                error,
                            ),
                        ));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                };
                let Some(pair) = pair else {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::NothingToActOn,
                        Phrase::bare(
                            "not-modeled.drain-a-single-phase-liquid",
                            "draining a single-phase liquid — the funnel only separates \
                               what the thermodynamics has already split into layers",
                        ),
                    ));
                    return Ok(events);
                };
                let lower_id = SpeciesId::new(pair.lower());
                let organic_id = SpeciesId::new(pair.organic);
                let water_id = SpeciesId::new("water");
                // The lower layer takes its solvent and everything dissolved
                // in it: ions and most solutes go where the water goes, an
                // organic liquid divides by its solubility, and a neutral
                // solute with a distribution coefficient by that. Solids
                // stay behind: a stopcock passes liquid, and a solid sitting
                // in the funnel is a filtration question, not a separation
                // one.
                let lower_of = |aqueous: f64| {
                    if pair.organic_on_top {
                        aqueous
                    } else {
                        1.0 - aqueous
                    }
                };
                let t_k = source.temperature.0;
                let mut partitioned: Vec<(SpeciesId, f64)> = Vec::new();
                let mut moved: Vec<(SpeciesId, Moles, Phase)> = Vec::new();
                for p in &source.contents {
                    let is_solvent = p.phase == Phase::Liquid
                        && (p.species == water_id || pair.is_organic(&p.species.0));
                    let dissolved = matches!(p.phase, Phase::Aqueous | Phase::Liquid);
                    if is_solvent {
                        let f = lower_of(pair.aqueous_share_of_liquid(&p.species.0));
                        if f > 0.0 {
                            moved.push((p.species.clone(), Moles(p.moles.0 * f), p.phase));
                        }
                    } else if dissolved {
                        if let Some(row) = crate::apparatus::partition_coefficient_row(
                            &p.species,
                            &organic_id,
                            &water_id,
                        ) {
                            if crate::apparatus::partition_coefficient(
                                &p.species,
                                &organic_id,
                                &water_id,
                                t_k,
                            )
                            .is_none()
                            {
                                events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    coefficient_temperature_refusal(row, t_k),
                                ));
                                *disposition = ApplyDisposition::Unchanged;
                                return Ok(events);
                            }
                        }
                        match crate::layers::share_between(
                            &source,
                            &pair,
                            &p.species,
                            crate::layers::dissolved_moles(&source, &p.species.0).max(p.moles.0),
                        ) {
                            Err(error) => {
                                self.validate_numeric_state()?;
                                events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    liquid_partition_refusal(&p.species, t_k, error),
                                ));
                                *disposition = ApplyDisposition::Unchanged;
                                return Ok(events);
                            }
                            Ok(Some(share)) => {
                                let f = share.fraction_lower(&pair);
                                moved.push((p.species.clone(), Moles(p.moles.0 * f), p.phase));
                                if !partitioned.iter().any(|(s, _)| *s == p.species) {
                                    partitioned.push((p.species.clone(), f));
                                }
                            }
                            Ok(None) if pair.organic_on_top => {
                                moved.push((p.species.clone(), p.moles, p.phase))
                            }
                            Ok(None) => {}
                        }
                    }
                }
                self.ensure_destination(*to, &mut events);
                self.vessel(*to)?;
                let solvent_moles = moved
                    .iter()
                    .filter(|(s, ..)| *s == lower_id)
                    .map(|(_, m, _)| m.0)
                    .sum::<f64>();
                let excess_moved = {
                    let src = self.vessel_mut(*from)?;
                    for (spec, m, phase) in &moved {
                        src.withdraw_phase(spec, *m, *phase);
                    }
                    crate::hmix::excess_taken_from(src)
                };
                let t_from = source.temperature;
                let dst = self.vessel_mut(*to)?;
                if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(dst, t_from, |t| {
                        portions_enthalpy(moved.iter().map(|(s, n, p)| (s, n.0, *p)), t_from.0, t)
                    });
                    if !moved.is_empty() && (t_new.0 - dst.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *to,
                            from: dst.temperature,
                            to: t_new,
                        });
                    }
                    dst.temperature = t_new;
                }
                for (spec, m, phase) in moved {
                    dst.deposit(spec, m, phase);
                }
                dst.excess_enthalpy_j += excess_moved;
                for (species, f) in partitioned {
                    events.push(Event::Partitioned {
                        vessel: *from,
                        species,
                        fraction_lower: f,
                    });
                }
                events.push(Event::Drained {
                    from: *from,
                    to: *to,
                    solvent: lower_id,
                    moles: Moles(solvent_moles),
                });
            }
            Operator::Extract {
                from,
                to,
                solvent,
                total_solvent,
                stages,
            } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                if !total_solvent.0.is_finite() || total_solvent.0 <= 0.0 || *stages == 0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let solvent_data = species::lookup(solvent)
                    .ok_or_else(|| BenchError::UnknownSpecies(solvent.clone()))?;
                if solvent_data.standard_phase != Phase::Liquid {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                        *from,
                        crate::ops::NotModelledCause::ModelBoundary,
                        Phrase::new(
                            "not-modeled.not-an-extracting-solvent",
                            "{solvent} is not a liquid extracting solvent at room conditions",
                            vec![(
                                "solvent".to_string(),
                                Slot::term("species", solvent_data.name),
                            )],
                        ),
                    ));
                    return Ok(events);
                }

                let water = SpeciesId::new("water");
                let source = self.vessel(*from)?.clone();
                self.validate_numeric_state()?;
                let pair = match crate::solve::try_layered_pair(&source) {
                    Ok(pair) => pair,
                    Err(error) => {
                        events.push(Event::not_modeled(
                            *from,
                            crate::ops::NotModelledCause::ModelBoundary,
                            liquid_partition_refusal(
                                &SpeciesId::new("hexane"),
                                source.temperature.0,
                                error,
                            ),
                        ));
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                };
                if pair.is_some() {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    Phrase::bare(
                                        "not-modeled.staged-extraction-needs-fresh-aqueous",
                                        "fresh staged extraction requires one aqueous liquid phase at the start; drain an existing organic layer first",
                                    ),
                                ));
                    return Ok(events);
                }
                let water_moles: f64 = source
                    .contents
                    .iter()
                    .filter(|portion| portion.species == water && portion.phase == Phase::Liquid)
                    .map(|portion| portion.moles.0)
                    .sum();
                let water_volume_l = species::lookup(&water)
                    .and_then(|data| data.molar_volume_l_per_mol())
                    .map(|volume| volume * water_moles)
                    .unwrap_or(0.0);
                let organic_volume_l = solvent_data
                    .molar_volume_l_per_mol()
                    .map(|volume| volume * total_solvent.0)
                    .unwrap_or(0.0);
                if water_volume_l <= 0.0 || organic_volume_l <= 0.0 {
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::NoSolution,
                                    Phrase::bare(
                                        "not-modeled.extraction-needs-water-and-solvent",
                                        "liquid-liquid extraction needs a water phase and a liquid extracting solvent with a known molar volume",
                                    ),
                                ));
                    return Ok(events);
                }

                // Track dissolved and crystalline inventory separately.
                // A distribution coefficient acts on the first. A solid
                // can join only when the empirical row also carries a
                // reviewed aqueous solubility bound.
                //
                // A minor liquid-labelled component of this single liquid
                // phase is owned matter too (the layered-pair gate above
                // already refused a second liquid layer). A reviewed
                // water-miscible liquid such as ethanol is dissolved in the
                // aqueous phase whatever its label; any other liquid owner is
                // named as unsupported rather than silently left behind, the
                // defect that skipped the ester and ethanol of an
                // esterification mixture without a word.
                let mut inventory = std::collections::BTreeMap::<SpeciesId, (f64, f64)>::new();
                let mut unadmitted_liquids = std::collections::BTreeSet::<SpeciesId>::new();
                // Liquid-labelled owners of a partly miscible liquid: admitted
                // as dissolved below only when the whole owned amount is within
                // the reviewed dissolved bound for this much water.
                let mut partly_miscible = std::collections::BTreeMap::<SpeciesId, f64>::new();
                for portion in &source.contents {
                    if portion.moles.0 > 0.0
                        && portion.species != water
                        && portion.species != *solvent
                    {
                        let entry = inventory.entry(portion.species.clone()).or_default();
                        if portion.phase == Phase::Aqueous {
                            entry.0 += portion.moles.0;
                        } else if portion.phase == Phase::Solid {
                            entry.1 += portion.moles.0;
                        } else if portion.phase == Phase::Liquid {
                            if crate::apparatus::is_water_miscible_liquid(&portion.species) {
                                entry.0 += portion.moles.0;
                            } else {
                                *partly_miscible.entry(portion.species.clone()).or_default() +=
                                    portion.moles.0;
                            }
                        }
                    }
                }
                for (liquid, liquid_moles) in partly_miscible {
                    let owned =
                        inventory.get(&liquid).map(|e| e.0 + e.1).unwrap_or(0.0) + liquid_moles;
                    match crate::apparatus::partly_miscible_dissolved_limit_mol(
                        &liquid,
                        water_moles,
                        source.temperature.0,
                    ) {
                        Some(limit) if owned <= limit => {
                            inventory.entry(liquid).or_default().0 += liquid_moles;
                        }
                        _ => {
                            unadmitted_liquids.insert(liquid);
                        }
                    }
                }
                let mut splits = Vec::new();
                let mut outside = Vec::new();
                // SE-002: a small ion facing a hydrocarbon solvent is not a
                // missing coefficient. It stays in the water by a stated,
                // cited rule (`ion_partition`), and the extraction event
                // says so beside the solutes that did move.
                let mut retained = Vec::<crate::ops::RetainedSolute>::new();
                let dissolved_keys: Vec<SpeciesId> = inventory.keys().cloned().collect();
                for (solute, (aqueous_moles, solid_moles)) in inventory {
                    if solid_moles <= 0.0
                        && aqueous_moles > 0.0
                        && crate::ion_partition::retained_in_aqueous(
                            &solute,
                            solvent,
                            dissolved_keys.iter(),
                        )
                    {
                        retained.push(crate::ops::RetainedSolute {
                            class: crate::ion_partition::ion_class(&solute)
                                .unwrap_or("ion")
                                .to_string(),
                            species: solute,
                            moles: Moles(aqueous_moles),
                            rule: crate::ion_partition::RULE.to_string(),
                            provenance: crate::ion_partition::PROVENANCE.to_string(),
                        });
                        continue;
                    }
                    if unadmitted_liquids.contains(&solute) {
                        // A separate or unreviewed liquid owner has no
                        // admitted dissolved share; its partition is not
                        // computed from the other labels of the same key.
                        outside.push(solute);
                        continue;
                    }
                    let empirical =
                        crate::apparatus::partition_coefficient_row(&solute, solvent, &water);
                    if let Some(row) = empirical {
                        if crate::apparatus::partition_coefficient(
                            &solute,
                            solvent,
                            &water,
                            source.temperature.0,
                        )
                        .is_none()
                        {
                            events.push(Event::not_modeled(
                                            *from,
                                            crate::ops::NotModelledCause::ModelBoundary,
                                            Phrase::new(
                                                "not-modeled.water-distribution-coefficient-temperature",
                                                "the {solute} {solvent}/water distribution coefficient is only reviewed at {reviewed} K (tolerance +/- {tolerance} K); this vessel is at {actual} K",
                                                vec![("solute".to_string(), Slot::text(solute.0.clone())), ("solvent".to_string(), Slot::text(solvent.0.clone())), ("reviewed".to_string(), Slot::number(format!("{:.2}", row.reference_temperature_k))), ("tolerance".to_string(), Slot::number(format!("{:.2}", row.temperature_tolerance_k))), ("actual".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                                            ),
                                        ));
                            continue;
                        }
                    }
                    let prediction =
                        match try_partition_k(&solute, solvent, &water, source.temperature.0) {
                            Ok(Some(prediction)) => prediction,
                            Err(error) => {
                                self.validate_numeric_state()?;
                                events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    liquid_partition_refusal(&solute, source.temperature.0, error),
                                ));
                                continue;
                            }
                            Ok(None) => {
                                if aqueous_moles > 0.0 || solid_moles > 0.0 {
                                    outside.push(solute);
                                }
                                continue;
                            }
                        };
                    let solubility = species::lookup(&solute).and_then(|data| {
                        data.aqueous_solubility_at(source.temperature.0)
                            .map(|grams_per_100_ml| grams_per_100_ml * 10.0 / data.molar_mass)
                    });
                    let moles = if solid_moles > 0.0 {
                        if solubility.is_none() {
                            outside.push(solute);
                            continue;
                        }
                        aqueous_moles + solid_moles
                    } else {
                        aqueous_moles
                    };
                    if moles <= 0.0 {
                        continue;
                    }
                    // SP-011: a distribution coefficient holds for the
                    // FREE neutral solute. Where the solute also forms an
                    // aqueous-only complex with a dissolved ligand (I2 + I-
                    // -> I3-), only the free share partitions and the
                    // complex re-equilibrates after every stage.
                    let complexation = crate::apparatus::aqueous_only_complex(&solute)
                        .map(|row| (row, (row.ligand_moles)(&source)))
                        .filter(|(_, ligand)| *ligand > 0.0);
                    if let Some((row, ligand)) = complexation {
                        if !row.covers(source.temperature.0) {
                            events.push(Event::not_modeled(
                                *from,
                                crate::ops::NotModelledCause::ModelBoundary,
                                Phrase::new(
                                    "not-modeled.aqueous-complex-temperature",
                                    "{solute} also forms {complex} with {ligand} in the water, and that association constant is only reviewed at {reviewed} K (tolerance +/- {tolerance} K); this vessel is at {actual} K, so the free {solute} that partitions is not computed",
                                    vec![("solute".to_string(), Slot::text(solute.0.clone())), ("complex".to_string(), Slot::text(row.complex.to_string())), ("ligand".to_string(), Slot::text(row.ligand.to_string())), ("reviewed".to_string(), Slot::number(format!("{:.2}", row.reference_temperature_k))), ("tolerance".to_string(), Slot::number(format!("{:.2}", row.temperature_tolerance_k))), ("actual".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                                ),
                            ));
                            continue;
                        }
                        if solid_moles > 0.0 {
                            events.push(Event::not_modeled(
                                *from,
                                crate::ops::NotModelledCause::ModelBoundary,
                                Phrase::new(
                                    "not-modeled.aqueous-complex-with-solid",
                                    "undissolved {solute} beside {ligand}: a solid reservoir that also feeds the aqueous {complex} complex during extraction is not yet modelled",
                                    vec![("solute".to_string(), Slot::text(solute.0.clone())), ("complex".to_string(), Slot::text(row.complex.to_string())), ("ligand".to_string(), Slot::text(row.ligand.to_string()))],
                                ),
                            ));
                            continue;
                        }
                        let single = crate::apparatus::extract_free_solute(
                            moles,
                            ligand,
                            water_volume_l,
                            organic_volume_l,
                            prediction.k_organic_over_aqueous,
                            row.association_k_at(source.temperature.0),
                            1,
                        );
                        let repeated = crate::apparatus::extract_free_solute(
                            moles,
                            ligand,
                            water_volume_l,
                            organic_volume_l / f64::from(*stages),
                            prediction.k_organic_over_aqueous,
                            row.association_k_at(source.temperature.0),
                            *stages as usize,
                        );
                        splits.push(ExtractionSplit {
                            species: solute,
                            extracted: Moles(repeated.organic_moles),
                            remaining: Moles(repeated.aqueous_moles),
                            partition_k: prediction.k_organic_over_aqueous,
                            single_stage_efficiency: single.efficiency,
                            staged_efficiency: repeated.efficiency,
                            model: format!(
                                "ideal equilibrium stages; fresh equal solvent portions; {}; only free {} partitions, aqueous-only {} with {} re-equilibrated after each stage",
                                prediction.model, row.solute, row.complex, row.ligand
                            ),
                            provenance: format!("{}; {}", prediction.provenance, row.source),
                        });
                        continue;
                    }
                    let forms = crate::layers::Undissociated::of(&source, &solute, &solvent.0);
                    let (single, repeated) = if prediction.pairs_l_per_mol > 0.0 || !forms.is_all()
                    {
                        let saturated = (solid_moles > 0.0)
                            .then(|| forms.concentration(aqueous_moles, water_volume_l));
                        let shaken = |portion: f64, times: u32| {
                            forms.shaken_out(
                                moles,
                                water_volume_l,
                                portion,
                                prediction.k_organic_over_aqueous,
                                prediction.pairs_l_per_mol,
                                saturated,
                                times,
                            )
                        };
                        (
                            shaken(organic_volume_l, 1),
                            shaken(organic_volume_l / f64::from(*stages), *stages),
                        )
                    } else if solid_moles > 0.0 {
                        let limit = solubility.expect("solid inventory was gated on solubility");
                        let single = crate::apparatus::extract_repeated_with_aqueous_solubility(
                            moles,
                            water_volume_l,
                            organic_volume_l,
                            prediction.k_organic_over_aqueous,
                            limit,
                            1,
                        );
                        let repeated = crate::apparatus::extract_repeated_with_aqueous_solubility(
                            moles,
                            water_volume_l,
                            organic_volume_l / f64::from(*stages),
                            prediction.k_organic_over_aqueous,
                            limit,
                            *stages as usize,
                        );
                        let (Some(single), Some(repeated)) = (single, repeated) else {
                            events.push(Event::not_modeled(
                                            *from,
                                            crate::ops::NotModelledCause::ModelBoundary,
                                            Phrase::new(
                                                "not-modeled.loading-exceeds-capacity",
                                                "the {solute} loading exceeds the reviewed water/{solvent} capacity implied by its {solubility} mol/L aqueous solubility at {temperature} K; a persistent solid/liquid/organic three-phase equilibrium is not yet modelled",
                                                vec![("solute".to_string(), Slot::text(solute.0.clone())), ("solvent".to_string(), Slot::text(solvent.0.clone())), ("solubility".to_string(), Slot::number(format!("{:.6}", limit))), ("temperature".to_string(), Slot::number(format!("{:.2}", source.temperature.0)))],
                                            ),
                                        ));
                            continue;
                        };
                        (single, repeated)
                    } else {
                        (
                            crate::apparatus::extract(
                                moles,
                                water_volume_l,
                                organic_volume_l,
                                prediction.k_organic_over_aqueous,
                            ),
                            crate::apparatus::extract_repeated(
                                moles,
                                water_volume_l,
                                organic_volume_l / f64::from(*stages),
                                prediction.k_organic_over_aqueous,
                                *stages as usize,
                            ),
                        )
                    };
                    splits.push(ExtractionSplit {
                        species: solute,
                        extracted: Moles(repeated.organic_moles),
                        remaining: Moles(repeated.aqueous_moles),
                        partition_k: prediction.k_organic_over_aqueous,
                        single_stage_efficiency: single.efficiency,
                        staged_efficiency: repeated.efficiency,
                        model: format!(
                            "ideal equilibrium stages; fresh equal solvent portions; {}{}",
                            prediction.model,
                            if solid_moles > 0.0 {
                                "; crystalline reservoir replenishes water only to the reviewed saturation concentration"
                            } else {
                                ""
                            }
                        ),
                        provenance: prediction.provenance,
                    });
                }
                if splits.is_empty()
                    && (retained.is_empty() || !outside.is_empty() || !events.is_empty())
                {
                    if events.is_empty() || !outside.is_empty() {
                        // Named rather than inlined: which of the two it is depends
                        // on the vessel, and only one of them is a sentence.
                        let solutes = if outside.is_empty() {
                            Slot::phrase(Phrase::bare(
                                "not-modeled.any-solute-here",
                                "any solute in this vessel",
                            ))
                        } else {
                            Slot::texts(outside.iter().map(|species| species.0.as_str()))
                        };
                        events.push(Event::not_modeled(
                                        *from,
                                        crate::ops::NotModelledCause::NotParameterised,
                                        Phrase::new(
                                            "not-modeled.no-distribution-coefficient",
                                            "no reviewed {solvent}/water distribution coefficient for {solutes}; no solvent was dispensed and the receiver is unchanged",
                                            vec![
                                                (
                                                    "solvent".to_string(),
                                                    Slot::text(solvent.0.clone()),
                                                ),
                                                ("solutes".to_string(), solutes),
                                            ],
                                        ),
                                    ));
                    }
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
                if !outside.is_empty() {
                    events.push(Event::not_modeled(
                                    *from,
                                    crate::ops::NotModelledCause::NotParameterised,
                                    Phrase::new(
                                        "not-modeled.extraction-without-coefficient",
                                        "the extraction moved the supported solutes, but has no reviewed {solvent}/water distribution coefficient for {solutes}",
                                        vec![("solvent".to_string(), Slot::text(solvent.0.clone())), (
                                                "solutes".to_string(),
                                                Slot::texts(
                                                    outside.iter().map(|species| species.0.as_str()),
                                                ),
                                            )],
                                    ),
                                ));
                }

                let mut probe = source.clone();
                probe.deposit(solvent.clone(), *total_solvent, Phase::Liquid);
                match screen.assess(&probe) {
                    SafetyVerdict::Allow => {}
                    SafetyVerdict::Warn {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    } => events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    }),
                    SafetyVerdict::Veto { reason } => {
                        events.push(Event::SafetyVeto { reason });
                        *disposition = ApplyDisposition::Unchanged;
                        return Ok(events);
                    }
                }
                if let Ok(existing) = self.vessel(*to) {
                    let mut receiver_probe = existing.clone();
                    receiver_probe.deposit(solvent.clone(), *total_solvent, Phase::Liquid);
                    for split in &splits {
                        receiver_probe.deposit(
                            split.species.clone(),
                            split.extracted,
                            Phase::Aqueous,
                        );
                    }
                    match screen.assess(&receiver_probe) {
                        SafetyVerdict::Allow => {}
                        SafetyVerdict::Warn {
                            severity,
                            rule,
                            hazard,
                            real_world,
                        } => {
                            if !events.iter().any(
                                |event| matches!(event, Event::HazardWarning { rule: seen, .. } if seen == &rule),
                            ) {
                                events.push(Event::HazardWarning {
                                    severity,
                                    rule,
                                    hazard,
                                    real_world,
                                });
                            }
                        }
                        SafetyVerdict::Veto { reason } => {
                            events.push(Event::SafetyVeto { reason });
                            *disposition = ApplyDisposition::Unchanged;
                            return Ok(events);
                        }
                    }
                }
                // Refusals above are atomic: a command that cannot be
                // computed must not leave behind even an empty receiver.
                // A broken target is not creatable, so detect that before
                // consuming stock; every other absent target can safely be
                // materialised after the stock draw succeeds.
                if !self.vessels.iter().any(|vessel| vessel.id == *to)
                    && self.broken_vessels.contains(to)
                {
                    return Err(BenchError::NoSuchVessel(*to));
                }
                if let Err(refusal) = self.stock.draw(&solvent.0, total_solvent.0) {
                    events.push(stock_refusal_event(*from, &solvent.0, refusal));
                    *disposition = ApplyDisposition::Unchanged;
                    return Ok(events);
                }
                self.ensure_destination(*to, &mut events);

                let source_temperature = source.temperature;
                let contact_temperature = if matches!(source.thermal_mode, ThermalMode::Adiabatic) {
                    adiabatic_mix_into(&source, Kelvin::STANDARD, |temperature| {
                        portions_enthalpy(
                            [(solvent, total_solvent.0, Phase::Liquid)],
                            Kelvin::STANDARD.0,
                            temperature,
                        )
                    })
                } else {
                    source_temperature
                };
                if (contact_temperature.0 - source_temperature.0).abs() > 1e-9 {
                    events.push(Event::TemperatureChanged {
                        vessel: *from,
                        from: source_temperature,
                        to: contact_temperature,
                    });
                }
                {
                    let src = self.vessel_mut(*from)?;
                    src.temperature = contact_temperature;
                    for split in &splits {
                        src.withdraw(&split.species, Moles(split.extracted.0 + split.remaining.0));
                        src.deposit(split.species.clone(), split.remaining, Phase::Aqueous);
                    }
                }
                let incoming = std::iter::once((solvent, total_solvent.0, Phase::Liquid)).chain(
                    splits
                        .iter()
                        .map(|split| (&split.species, split.extracted.0, Phase::Aqueous)),
                );
                let receiver_temperature = {
                    let dst = self.vessel(*to)?;
                    if matches!(dst.thermal_mode, ThermalMode::Adiabatic) {
                        adiabatic_mix_into(dst, contact_temperature, |temperature| {
                            portions_enthalpy(incoming.clone(), contact_temperature.0, temperature)
                        })
                    } else {
                        dst.temperature
                    }
                };
                {
                    let dst = self.vessel_mut(*to)?;
                    dst.temperature = receiver_temperature;
                    dst.deposit_lot(
                        solvent.clone(),
                        *total_solvent,
                        Phase::Liquid,
                        Some("fresh extracting solvent".to_string()),
                        None,
                    );
                    for split in &splits {
                        dst.deposit(split.species.clone(), split.extracted, Phase::Aqueous);
                    }
                }
                events.push(Event::Extracted {
                    from: *from,
                    to: *to,
                    solvent: solvent.clone(),
                    total_solvent: *total_solvent,
                    stages: *stages,
                    solutes: splits,
                    retained,
                });
            }
            Operator::Wait { seconds } => {
                // Kinetics runs here, before the solver stack: rates change
                // the composition, and the fast equilibria — speciation,
                // acid-base — then re-settle around whatever is left. That
                // ordering is operator splitting, and it is the right way
                // round because equilibrium is the faster process.
                let seconds = seconds.max(0.0);
                for vessel in self.vessels.iter_mut() {
                    advance_vessel_time(
                        vessel,
                        seconds,
                        true,
                        crate::kinetics::KineticContext::default(),
                        &mut events,
                    )?;
                }
            }
            Operator::Measure { vessel, instrument } => {
                let v = self.vessel(*vessel)?;
                match instrument {
                    Instrument::Thermometer => {
                        // A solid above where it melts with no latent heat
                        // paid: the reading is sensible heat only and says
                        // so on itself (po-009).
                        let qualifier = crate::melting_range::thermometer_qualifier(v);
                        events.push(Event::Measured {
                            vessel: *vessel,
                            instrument: *instrument,
                            value: v.temperature.to_celsius(),
                            unit: "°C".to_string(),
                            note: qualifier
                                .as_ref()
                                .map(|reason| reason.render(crate::Locale::EN)),
                            note_reason: qualifier,
                        })
                    }
                    Instrument::Balance => events.push(Event::Measured {
                        vessel: *vessel,
                        instrument: *instrument,
                        value: v.mass().0,
                        unit: "g".to_string(),
                        note: None,
                        note_reason: None,
                    }),
                    Instrument::Eyes => events.push(Event::Observed {
                        vessel: *vessel,
                        appearance: crate::appearance::observe(v),
                    }),
                    Instrument::PhMeter => match &v.solution {
                        Some(info) => events.push(Event::Measured {
                            vessel: *vessel,
                            instrument: *instrument,
                            value: info.ph,
                            unit: "pH".to_string(),
                            note: None,
                            note_reason: None,
                        }),
                        // The solution was withdrawn because the activity
                        // model was outside its stated range: say which
                        // range, not "no solution", and never a number.
                        None if v.activity_range_refusal.is_some() => {
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::ModelBoundary,
                                v.activity_range_refusal
                                    .clone()
                                    .expect("guard established a recorded refusal"),
                            ))
                        }
                        None if matches!(
                            crate::solve::solvent_state(v),
                            crate::solve::SolventState::Boiling
                        ) && v.last_settled_ph.is_some() =>
                        {
                            let value = v.last_settled_ph.expect("guard established a settled pH");
                            let reason = Phrase::bare(
                                "measured.boiling-last-settled-ph",
                                "the last settled pH just before the open boil; the boiling mixture itself is still a changing composition, so this is a bounded pre-boil reading rather than a settled boiling pH",
                            );
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value,
                                unit: "pH".to_string(),
                                note: Some(reason.render(crate::Locale::EN)),
                                note_reason: Some(reason),
                            })
                        }
                        None if crate::conductivity::neutral_aqueous_ph(v).is_some() => {
                            let reason = Phrase::bare(
                                "measured.neutral-water-baseline",
                                "ideal 25 °C water-autoprotolysis baseline; listed neutral unspeciated solutes are assumed to add no acidity or basicity. Dissolved CO₂, activity effects, temperature dependence and trace contamination are outside this blank",
                            );
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: crate::conductivity::neutral_aqueous_ph(v)
                                    .expect("guard established a neutral aqueous blank"),
                                unit: "pH".to_string(),
                                note: Some(reason.render(crate::Locale::EN)),
                                note_reason: Some(reason),
                            })
                        }
                        None => events.push(Event::not_modeled(
                                                *vessel,
                                                crate::ops::NotModelledCause::NoSolution,
                                                Phrase::bare(
                                                    "not-modeled.ph-meter-has-no-solution",
                                                    "the pH meter reads nothing — no aqueous solution has been characterised in this vessel",
                                                ),
                                            )),
                    },
                    Instrument::PressureGauge => events.push(Event::Measured {
                        vessel: *vessel,
                        instrument: *instrument,
                        value: v.pressure.0 / 1000.0,
                        unit: "kPa".to_string(),
                        note: None,
                        note_reason: None,
                    }),
                    // This meter reads the SEALED HEADSPACE, not the liquid.
                    // On an open vessel it used to report `0.00 mL`, which is
                    // a confident wrong number: a beaker holding 500 mL of
                    // water measured 0.00 mL while `inspect` on the same
                    // vessel printed "500.0 mL liquid". Nothing about that
                    // reads as a gap — it reads as an answer.
                    //
                    // The conductivity meter immediately below is the pattern:
                    // when it has nothing it can report, it says so. An
                    // instrument that cannot make its measurement must refuse,
                    // not return a zero that a learner will read as a volume.
                    Instrument::VolumeMeter => match v.headspace {
                        crate::vessel::Headspace::Sealed { volume }
                        | crate::vessel::Headspace::PressureControlled { volume, .. } => {
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: volume.0 * 1000.0,
                                unit: "mL".to_string(),
                                note: None,
                                note_reason: None,
                            })
                        }
                        _ => events.push(Event::not_modeled(
                                             *vessel,
                                             crate::ops::NotModelledCause::BoundaryMismatch,
                                             Phrase::bare(
                                                 "not-modeled.volume-meter-on-an-open-vessel",
                                                 "the volume meter reads a sealed vessel's headspace, and \
                                   this one is open — seal it to give the gas a measured \
                                   volume. The liquid's own volume is on the vessel line.",
                                             ),
                                         )),
                    },
                    Instrument::ConductivityMeter => match &v.solution {
                        Some(info) => {
                            let est = crate::conductivity::specific_conductance(info);
                            // The number carries a model with a range, and
                            // the range is the part a reader cannot see. A
                            // Kohlrausch sum is the infinite-dilution limit;
                            // above it the reading only means anything
                            // because of a fitted attenuation, and where
                            // that fit is doing the work it has to say so.
                            //
                            // On the reading, not beside it. A boundary
                            // filed as a `NotYetModeled` would make the
                            // coverage census read a beaker the meter
                            // answered as one it could not, which is the
                            // opposite of what saying it is for.
                            let note_reason = (!est.within_dilute_limit).then(|| {
                                let where_it_stands = if est.within_fitted_range {
                                    crate::phrase::Phrase::new(
                                        "measured.conductivity-fitted-correction",
                                        "the ion–ion drag is corrected by an empirical factor ({factor}× the infinite-dilution sum here), fitted to sodium and potassium chloride between 0.01 and {limit} mol/kgw",
                                        vec![
                                            ("factor".to_string(), crate::phrase::Slot::number(format!("{:.2}", est.concentration_factor))),
                                            ("limit".to_string(), crate::phrase::Slot::number(format!("{:.0}", crate::conductivity::FITTED_LIMIT_MOLAL))),
                                        ],
                                    )
                                } else {
                                    crate::phrase::Phrase::new(
                                        "measured.conductivity-extrapolated",
                                        "this solution is at I = {ionic_strength} mol/kgw, ABOVE the {limit} mol/kgw the correction was fitted to, so the factor applied ({factor}×) is an extrapolation",
                                        vec![
                                            ("ionic_strength".to_string(), crate::phrase::Slot::number(format!("{:.1}", info.ionic_strength))),
                                            ("limit".to_string(), crate::phrase::Slot::number(format!("{:.0}", crate::conductivity::FITTED_LIMIT_MOLAL))),
                                            ("factor".to_string(), crate::phrase::Slot::number(format!("{:.2}", est.concentration_factor))),
                                        ],
                                    )
                                };
                                crate::phrase::Phrase::new(
                                    "measured.conductivity-past-the-dilute-limit",
                                    "past I = {limit} mol/kgw a sum of limiting molar conductivities is no longer a calibrated reading: {where_it_stands}. Charge type and ion size are not in the correction, so a 2:2 salt is a weaker claim than a 1:1 one",
                                    vec![
                                        ("limit".to_string(), crate::phrase::Slot::number(format!("{:.2}", crate::conductivity::DILUTE_LIMIT_MOLAL))),
                                        ("where_it_stands".to_string(), crate::phrase::Slot::phrase(where_it_stands)),
                                    ],
                                )
                            });
                            let note = note_reason
                                .as_ref()
                                .map(|reason| reason.render(crate::i18n::Locale::EN));
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: est.microsiemens_per_cm,
                                unit: "µS/cm".to_string(),
                                note,
                                note_reason,
                            });
                        }
                        // The dry-solid path: one isolated solid with a
                        // curated resistivity reads as a material property
                        // in S/m (copper wire against iron wire). A dry
                        // solid the registry has no resistivity for is a
                        // missing datum, which is a different refusal from
                        // "no solution here" and is named as one.
                        None => if let Some(value) =
                            crate::conductivity::nonionic_aqueous_conductance(v)
                        {
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value,
                                unit: "µS/cm".to_string(),
                                note: Some(
                                    "25 °C limiting-law water baseline from H⁺/OH⁻ autoprotolysis; explicitly nonionic solutes add no charge carriers. Temperature dependence, dissolved CO₂ and trace contamination are outside this ideal blank"
                                        .to_string(),
                                ),
                                note_reason: None,
                            });
                        } else {
                            match crate::conductivity::dry_solid_conductance(v) {
                            Some(solid) => events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: solid.conductivity_s_per_m,
                                unit: "S/m".to_string(),
                                note: None,
                                note_reason: None,
                            }),
                            None => {
                                let lone_dry_solid = v.liquid_volume().0 <= 0.0
                                    && v.unresolved_materials.is_empty()
                                    && v
                                        .contents
                                        .iter()
                                        .filter(|p| p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES)
                                        .count()
                                        == 1;
                                if lone_dry_solid {
                                    events.push(Event::not_modeled(
                                                    *vessel,
                                                    crate::ops::NotModelledCause::NoReviewedDatum,
                                                    Phrase::bare(
                                                        "not-modeled.conductivity-on-a-dry-solid",
                                                        "the conductivity meter is on a dry solid the registry carries no electrical resistivity for — the reading needs a reviewed value, not a guess",
                                                    ),
                                                ));
                                } else {
                                    events.push(Event::not_modeled(
                                                    *vessel,
                                                    crate::ops::NotModelledCause::NoSolution,
                                                    Phrase::bare(
                                                        "not-modeled.conductivity-has-no-solution",
                                                        "the conductivity meter reads nothing — no aqueous solution has been characterised",
                                                    ),
                                                ));
                                }
                            }
                            }
                        },
                    },
                    // KID-19a: density is a measurement, and it is the one
                    // that answers a question a balance cannot. Five grams
                    // of copper, five grams of zinc and five grams of
                    // aluminium all weigh five grams; what tells them apart
                    // is that the aluminium is a much bigger piece.
                    Instrument::Densitometer => {
                        // A hydrometer floats in the liquid, so a liquid
                        // answers even when solids are sitting in it.
                        if let Some(density) = crate::buoyancy::liquid_density_g_per_ml(v) {
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: density,
                                unit: "g/mL".to_string(),
                                note: None,
                                note_reason: None,
                            });
                            // KID-19b: and say what the number leaves out.
                            if crate::buoyancy::ionic_volume_unaccounted(v) {
                                events.push(Event::not_modeled(
                                                *vessel,
                                                crate::ops::NotModelledCause::NoReviewedDatum,
                                                Phrase::bare(
                                                    "not-modeled.density-of-the-dissolved-ions",
                                                    "the dissolved ions' share of this density: every ion in the registry carries water's density as a structural default rather than a measured one, so a salt solution reads as the water it was made from. The solvent's figure is right and the solutes' is missing",
                                                ),
                                            ));
                            }
                        } else {
                            // Dry: then the instrument is a balance and a
                            // measuring cylinder, and the reading is the
                            // substance's own density. That is a property
                            // of ONE substance — a heap of two powders has
                            // a mass and a volume but no density anyone
                            // should be told — so more than one refuses,
                            // and says which ones it found.
                            let solids: Vec<&crate::vessel::Portion> = v
                                .contents
                                .iter()
                                .filter(|portion| {
                                    portion.phase == Phase::Solid
                                        && portion.moles.0 > crate::OBSERVABLE_MOLES
                                })
                                .collect();
                            let objects: Vec<&crate::vessel::UnresolvedMaterialPortion> =
                                v.unresolved_materials.iter().collect();
                            match (solids.as_slice(), objects.as_slice()) {
                                ([portion], []) => {
                                    match species::lookup(&portion.species)
                                        .map(|data| data.density)
                                        .filter(|density| *density > 0.0)
                                    {
                                        Some(density) => events.push(Event::Measured {
                                            vessel: *vessel,
                                            instrument: *instrument,
                                            value: density,
                                            unit: "g/mL".to_string(),
                                            note: None,
                                            note_reason: None,
                                        }),
                                        None => events.push(Event::not_modeled(
                                                                *vessel,
                                                                crate::ops::NotModelledCause::NoReviewedDatum,
                                                                Phrase::new(
                                                                    "not-modeled.no-reviewed-density",
                                                                    "the density of {species} — the registry carries no reviewed density for it, so the piece has a mass here and no size",
                                                                    vec![("species".to_string(), Slot::text(portion.species.0.clone()))],
                                                                ),
                                                            )),
                                    }
                                }
                                ([], [portion]) => {
                                    match crate::material::lookup(&portion.material, None)
                                        .and_then(|recipe| {
                                            recipe.bulk_density.map(|density| density.value)
                                        }) {
                                        Some(density) => events.push(Event::Measured {
                                            vessel: *vessel,
                                            instrument: *instrument,
                                            value: density,
                                            unit: "g/mL".to_string(),
                                            note: None,
                                            note_reason: None,
                                        }),
                                        None => events.push(Event::not_modeled(
                                                                *vessel,
                                                                crate::ops::NotModelledCause::NoReviewedDatum,
                                                                Phrase::new(
                                                                    "not-modeled.no-reviewed-bulk-density",
                                                                    "the density of {material} — the recipe carries no reviewed bulk density",
                                                                    vec![("material".to_string(), Slot::term("material", portion.material.clone()))],
                                                                ),
                                                            )),
                                    }
                                }
                                ([], []) => events.push(Event::not_modeled(
                                                            *vessel,
                                                            crate::ops::NotModelledCause::NothingToActOn,
                                                            Phrase::bare(
                                                                "not-modeled.density-of-an-empty-vessel",
                                                                "a density — the vessel is empty, and there is nothing to float the hydrometer in and nothing to weigh",
                                                            ),
                                                        )),
                                _ => {
                                    // A species and a material are looked up
                                    // in different tables, and the merged
                                    // `Vec<String>` this used to build threw
                                    // that away before anything could ask.
                                    let mut named: Vec<Slot> = solids
                                        .iter()
                                        .map(|portion| {
                                            Slot::term(
                                                "species",
                                                species::lookup(&portion.species)
                                                    .map(|data| data.name.to_string())
                                                    .unwrap_or_else(|| portion.species.0.clone()),
                                            )
                                        })
                                        .collect();
                                    named.extend(
                                        objects
                                            .iter()
                                            .map(|portion| {
                                                Slot::term("material", portion.material.clone())
                                            }),
                                    );
                                    events.push(Event::not_modeled(
                                                    *vessel,
                                                    crate::ops::NotModelledCause::NoSolver,
                                                    Phrase::new(
                                                        "not-modeled.density-of-a-mixture",
                                                        "a single density for this vessel: it holds {contents}, and a density belongs to one substance rather than to a mixture of them. Weigh them separately",
                                                        vec![("contents".to_string(), Slot::List { items: named })],
                                                    ),
                                                ));
                                }
                            }
                        }
                    }
                    Instrument::Spectrophotometer => {
                        let spec = crate::instrument::Spectrophotometer::default();
                        let coverage = crate::solution_optics::coverage(v);
                        let gaps = coverage.missing_spectra;
                        if let Some(reading) = spec.measure(v) {
                            // Iodine absorbance is integrated over the
                            // triiodide split; the reading names that split
                            // (one function feeds both), so I3⁻ is reported
                            // wherever it is coloured.
                            let iodine = crate::iodine_chemistry::optical_split(v).map(|s| {
                                Phrase::new(
                                    "measured.iodine-triiodide-split",
                                    "iodine read as {iodine} mol free I₂, {triiodide} mol I₃⁻ and {iodide} mol free I⁻ (I₂ + I⁻ ⇌ I₃⁻, K = {k} L/mol at this temperature, ideal activities); oxidised iodine I₂ + I₃⁻ = {oxidised} mol",
                                    vec![
                                        ("iodine".to_string(), Slot::number(format!("{:.4e}", s.iodine))),
                                        ("triiodide".to_string(), Slot::number(format!("{:.4e}", s.triiodide))),
                                        ("iodide".to_string(), Slot::number(format!("{:.4e}", s.iodide))),
                                        ("k".to_string(), Slot::number(format!("{:.0}", crate::iodine_chemistry::triiodide_k(v.temperature.0)))),
                                        ("oxidised".to_string(), Slot::number(format!("{:.4e}", s.iodine + s.triiodide))),
                                    ],
                                )
                            });
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: reading.value,
                                unit: reading.observable,
                                note: iodine.as_ref().map(|r| r.render(crate::Locale::EN)),
                                note_reason: iodine,
                            });
                        } else if !coverage.missing_ph.is_empty() {
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NoSolution,
                                Phrase::new(
                                    "not-modeled.indicator-optics-missing-ph",
                                    "complete absorbance is unavailable: a finite aqueous pH is required for {species}",
                                    vec![("species".to_string(), Slot::terms("species", coverage.missing_ph))],
                                ),
                            ));
                            if !gaps.is_empty() {
                                events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    Phrase::new(
                                        "not-modeled.incomplete-absorbance",
                                        "complete absorbance is unavailable: no absorption spectrum for {species}",
                                        vec![("species".to_string(), Slot::terms("species", gaps))],
                                    ),
                                ));
                            }
                        } else if gaps.is_empty() && !coverage.missing_absorptivity.is_empty() {
                            // Coloured inventory with no reviewed molar
                            // absorptivity (iodine): a zero would claim the
                            // sample is transparent, so refuse instead.
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::ModelBoundary,
                                Phrase::new(
                                    "not-modeled.unreviewed-molar-absorptivity",
                                    "absorbance is unavailable: {species} absorbs visible light and has no reviewed molar absorptivity",
                                    vec![("species".to_string(), Slot::terms("species", coverage.missing_absorptivity))],
                                ),
                            ));
                        } else if gaps.is_empty() && coverage.starch_iodine_complex {
                            // The starch–iodine complex is coloured for the
                            // eye from an editorial band; with no reviewed
                            // molar absorptivity it has no instrument number.
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NoReviewedDatum,
                                Phrase::bare(
                                    "not-modeled.starch-iodine-absorptivity",
                                    "absorbance is unavailable: the starch–iodine complex absorbs visible light, but no reviewed molar absorptivity exists for it, so its blue-black colour is described and not measured",
                                ),
                            ));
                        } else if gaps.is_empty() {
                            // Written out rather than folded into one push with
                            // two conditionals: `every_fixed_gap_reason_has_german`
                            // only sees a reason whose literal follows `what:`
                            // directly, and this one has a German row to keep.
                            events.push(Event::not_modeled(
                                            *vessel,
                                            crate::ops::NotModelledCause::NoSolution,
                                            Phrase::bare(
                                                "not-modeled.spectrophotometer-has-no-solution",
                                                "no aqueous solution for spectrophotometer",
                                            ),
                                        ));
                        } else {
                            events.push(Event::not_modeled(
                                            *vessel,
                                            crate::ops::NotModelledCause::ModelBoundary,
                                            Phrase::new(
                                                "not-modeled.incomplete-absorbance",
                                                "complete absorbance is unavailable: no absorption spectrum for {species}",
                                                // The same list `appearance.rs` renders for the same
                                                // gap, and rendered the same way: a term per
                                                // species, joined by the reader's list grammar.
                                                // Two sites saying one thing differently is how
                                                // one product starts reading like two.
                                                vec![("species".to_string(), Slot::terms("species", gaps))],
                                            ),
                                        ));
                        }
                        // Cited single-wavelength readings (lane F,
                        // 2026-11-11): one per analytical wavelength of a
                        // present species with a cited ε, Beer–Lambert
                        // summed over every cited species there; refused
                        // with a typed reason when anything present could
                        // absorb at that wavelength without a cited ε.
                        if spec.applies(v) {
                            for cited in crate::uvvis_absorptivity::readings(v, spec.path_cm) {
                                let nm = format!("{:.0}", cited.nm);
                                if cited.blocked.is_empty() {
                                    let terms: Vec<String> = cited
                                        .contributions
                                        .iter()
                                        .map(|(s, e, c)| format!("{s} (ε {e:.1} L/mol/cm, {c:.4e} mol/L)"))
                                        .collect();
                                    let note = Phrase::new(
                                        "measured.cited-absorptivity",
                                        "Beer–Lambert sum at {wavelength} nm through {path} cm over {contributions}, each with a cited molar absorptivity",
                                        vec![
                                            ("wavelength".to_string(), Slot::number(nm.clone())),
                                            ("path".to_string(), Slot::number(format!("{}", spec.path_cm))),
                                            ("contributions".to_string(), Slot::texts(terms)),
                                        ],
                                    );
                                    events.push(Event::Measured {
                                        vessel: *vessel,
                                        instrument: *instrument,
                                        value: cited.absorbance,
                                        unit: format!("absorbance at {nm} nm (cited molar absorptivity)"),
                                        note: Some(note.render(crate::Locale::EN)),
                                        note_reason: Some(note),
                                    });
                                } else {
                                    events.push(Event::not_modeled(
                                        *vessel,
                                        crate::ops::NotModelledCause::NoReviewedDatum,
                                        Phrase::new(
                                            "not-modeled.uvvis-absorptivity-no-data",
                                            "absorbance at {wavelength} nm is unavailable: no cited molar absorptivity at this wavelength and condition for {species}",
                                            vec![
                                                ("wavelength".to_string(), Slot::number(nm)),
                                                ("species".to_string(), Slot::texts(cited.blocked)),
                                            ],
                                        ),
                                    ));
                                }
                            }
                        }
                    }
                    Instrument::Calorimeter => {
                        let cal = crate::instrument::Calorimeter;
                        if let Some(reading) = cal.measure(v) {
                            events.push(Event::Measured {
                                vessel: *vessel,
                                instrument: *instrument,
                                value: reading.value,
                                unit: reading.unit,
                                note: None,
                                note_reason: None,
                            });
                        }
                    }
                    // EXP-33: not a scalar `Measured`, because the useful
                    // answer is often a refusal with a reason, and because
                    // a curated constant travels with its citation.
                    Instrument::MeltingPointApparatus => {
                        events.push(Event::TransitionPointRead {
                            vessel: *vessel,
                            reading: crate::instrument::read_transition(
                                v,
                                crate::instrument::TransitionRead::Melting,
                            ),
                        });
                    }
                    Instrument::BoilingPointApparatus => {
                        events.push(Event::TransitionPointRead {
                            vessel: *vessel,
                            reading: crate::instrument::read_transition(
                                v,
                                crate::instrument::TransitionRead::Boiling,
                            ),
                        });
                    }
                    Instrument::GeigerCounter => {
                        events.push(Event::Measured {
                            vessel: *vessel,
                            instrument: *instrument,
                            value: crate::nuclide::total_activity_bq(&v.nuclides),
                            unit: "Bq".to_string(),
                            note: None,
                            note_reason: None,
                        });
                    }
                    Instrument::Chromatograph => {
                        // The mobile phase is water: the sample is whatever
                        // sits dissolved in it. K per solute is the same
                        // γ∞(water)/γ∞(alkane) ratio the separating funnel
                        // partitions on, so column and funnel cannot
                        // disagree about hydrophobicity. Nothing is
                        // consumed: an analytical injection is an aliquot
                        // too small for the ledger to see.
                        let water = SpeciesId::new("water");
                        let mobile_moles: f64 = v
                            .contents
                            .iter()
                            .filter(|p| p.species == water && p.phase == Phase::Liquid)
                            .map(|p| p.moles.0)
                            .sum();
                        if mobile_moles <= 0.0 {
                            events.push(Event::not_modeled(
                                            *vessel,
                                            crate::ops::NotModelledCause::NoSolution,
                                            Phrase::bare(
                                                "not-modeled.chromatography-needs-an-aqueous-sample",
                                                "chromatography needs an aqueous sample — \
                                       the column's mobile phase is water",
                                            ),
                                        ));
                        } else {
                            let column =
                                crate::instrument::ChromatographyColumn::school();
                            let plate = crate::instrument::PaperPlate::school();
                            let t_k = v.temperature.0;
                            let paper_vessel = crate::paper::is_paper(v);
                            let mobile_phase = if paper_vessel {
                                crate::paper::mobile_phase(v)
                            } else {
                                crate::instrument::MobilePhase::Water
                            };
                            let permanent_marker = paper_vessel
                                && crate::material::vessel_has_permanent_marker(v);
                            let mut injectable: std::collections::BTreeMap<
                                SpeciesId,
                                (f64, f64),
                            > = std::collections::BTreeMap::new();
                            let mut outside: std::collections::BTreeSet<SpeciesId> =
                                std::collections::BTreeSet::new();
                            // Kept apart from `outside`, because "this method
                            // cannot separate ions" and "this model has no groups
                            // for that dye" are different sentences and only one
                            // of them is a result.
                            let mut unparameterised: std::collections::BTreeSet<SpeciesId> =
                                std::collections::BTreeSet::new();
                            let mut refused = std::collections::BTreeMap::<SpeciesId, kerotakis_thermo::unifac::UnifacError>::new();
                            for p in v.contents.iter() {
                                let dissolved = p.phase == Phase::Aqueous
                                    || (p.phase == Phase::Liquid && p.species != water);
                                if !dissolved || p.moles.0 <= 0.0 {
                                    continue;
                                }
                                // Analytical acid/base basis coordinates and
                                // dissolved gas carriers (CO2(aq) and similar)
                                // are background/mobile-phase bookkeeping, not
                                // sample analytes: a dye spot on damp
                                // carbonate-bearing paper must not be reported
                                // as an unparameterised chromatographic peak.
                                let key = p.species.0.as_str();
                                if species::is_acid_base_basis(key) {
                                    continue;
                                }
                                if let Some(gas) = key.strip_suffix("(aq)") {
                                    if species::lookup(&SpeciesId::new(gas))
                                        .is_some_and(|data| data.standard_phase == Phase::Gas)
                                    {
                                        continue;
                                    }
                                }
                                // On a paper strip the carrier solvents are
                                // the mobile phase, not injected analytes:
                                // water and ethanol move the dyes rather
                                // than appearing as sample peaks.
                                if paper_vessel
                                    && matches!(
                                        p.species.0.as_str(),
                                        "water" | "H2O" | "ethanol" | "methanol"
                                    )
                                {
                                    continue;
                                }
                                // KID-9: a group decomposition where one is
                                // honest, a reviewed coefficient where it
                                // would not be. A food dye is a large
                                // glycoside; splitting it into UNIFAC groups
                                // would be a fiction dressed as a
                                // calculation, and leaving it out meant the
                                // ink experiment every child does had
                                // nothing to separate.
                                let coefficient = if paper_vessel
                                    && crate::instrument::curated_partition_k(&p.species.0)
                                        .is_some()
                                {
                                    if permanent_marker && mobile_phase.is_water() {
                                        // Resin-bound permanent-marker dyes are
                                        // held at the origin in water alone.
                                        Ok(Some(1e-4))
                                    } else {
                                        Ok(mobile_phase
                                            .curated_partition_k(&p.species.0)
                                            .map(|(k, _)| k))
                                    }
                                } else {
                                    column_partition_k(&p.species, t_k)
                                };
                                if let Ok(Some(k)) = coefficient {
                                    injectable.entry(p.species.clone()).or_insert((0.0, k)).0 += p.moles.0;
                                } else if let Err(error) = coefficient {
                                    refused.insert(p.species.clone(), error);
                                } else if is_ionic(&p.species) {
                                    // Genuinely outside the METHOD: a partition
                                    // column separates by how a neutral solute
                                    // divides between two phases, and an ion does
                                    // not do that — it wants ion exchange, which
                                    // this column is not.
                                    outside.insert(p.species.clone());
                                } else {
                                    // Outside this MODEL, not outside the method:
                                    // a neutral solute with no curated UNIFAC
                                    // decomposition is one the column would
                                    // separate on a real bench. Saying "not
                                    // separated" would be a confident negative
                                    // about a gap — the two food dyes in bio-104
                                    // are the case, and paper chromatography
                                    // separating them is the classic demonstration.
                                    unparameterised.insert(p.species.clone());
                                }
                            }
                            if !refused.is_empty() {
                                let names = refused.keys().map(|id| species::lookup(id).map(|entry| entry.name.to_string()).unwrap_or_else(|| id.0.clone()));
                                let reasons = refused.iter().map(|(id, error)| Slot::phrase(Phrase::new(
                                    "partition.species-refusal",
                                    "{species}: {why}",
                                    vec![("species".into(), Slot::term("species", species::lookup(id).map(|entry| entry.name).unwrap_or(id.0.as_str()))), ("why".into(), Slot::phrase(partition_input_refusal(*error)))],
                                ))).collect();
                                events.push(Event::not_modeled(
                                    *vessel,
                                    crate::ops::NotModelledCause::ModelBoundary,
                                    Phrase::new(
                                        "not-modeled.column-partition-refused",
                                        "the column cannot calculate a finite partition coefficient for {species} at {temperature} K: {why}; the sample is retained and no peak is predicted for these species",
                                        vec![("species".into(), Slot::terms("species", names)), ("temperature".into(), Slot::number(format!("{t_k:.2}"))), ("why".into(), Slot::list(reasons))],
                                    ),
                                ));
                            }
                            if !unparameterised.is_empty() {
                                // A solute this model cannot decompose is a GAP,
                                // and must stay one. The column would separate it
                                // on a real bench; reporting "not separated" would
                                // dress a missing parameter set as a result.
                                let names: Vec<&str> = unparameterised
                                    .iter()
                                    .map(|s| s.0.as_str())
                                    .collect();
                                events.push(Event::not_modeled(
                                                *vessel,
                                                crate::ops::NotModelledCause::NotParameterised,
                                                Phrase::new(
                                                    "not-modeled.no-group-decomposition",
                                                    "the column has no curated group decomposition for \
             {species} — a real column would separate these, so this \
             is a gap in the model rather than a result",
                                                    vec![("species".to_string(), Slot::texts(names))],
                                                ),
                                            ));
                            }
                            if injectable.is_empty()
                                && outside.is_empty()
                                && unparameterised.is_empty()
                                && refused.is_empty()
                            {
                                // Nothing dissolved at all: there is no sample,
                                // which is a different thing from a sample the
                                // method cannot see.
                                events.push(Event::not_modeled(
                                                *vessel,
                                                crate::ops::NotModelledCause::NothingToActOn,
                                                Phrase::bare(
                                                    "not-modeled.chromatography-needs-a-solute",
                                                    "chromatography needs something dissolved to \
                                           inject — this vessel holds only its mobile \
                                           phase",
                                                ),
                                            ));
                            } else if injectable.is_empty() && !outside.is_empty() {
                                // A sample the method cannot see is an ANSWER, not a
                                // gap, and the answer was already computed: `outside`
                                // holds exactly the species this column cannot
                                // separate. It used to be discarded and replaced with
                                // "the column's method is silent", which reports the
                                // engine's silence rather than the column's result —
                                // and the question a learner asked ("will dissolved
                                // salt appear in this neutral-solute method?") has a
                                // real answer: no, and here is what passed through
                                // unseparated.
                                //
                                // An empty chromatogram is a chromatogram. The run
                                // happened, the detector saw nothing, and naming what
                                // went past it is the whole of the method's scope.
                                events.push(Event::Chromatographed {
                                    vessel: *vessel,
                                    plates: column.plates,
                                    void_time_s: column.void_time_s,
                                    peaks: Vec::new(),
                                    outside_method: outside.into_iter().collect(),
                                });
                            } else if !injectable.is_empty() {
                                let mut peaks: Vec<ElutedPeak> = injectable
                                    .into_iter()
                                    .map(|(species, (moles, k))| {
                                        let tr = column.retention_time(k);
                                        ElutedPeak {
                                            species,
                                            retention_time_s: tr,
                                            width_s: column.peak_width(tr),
                                            relative_area: moles,
                                            partition_k: k,
                                            rf: plate.rf(k),
                                        }
                                    })
                                    .collect();
                                peaks.sort_by(|a, b| {
                                    a.retention_time_s.total_cmp(&b.retention_time_s)
                                });
                                let largest = peaks
                                    .iter()
                                    .map(|p| p.relative_area)
                                    .fold(0.0_f64, f64::max);
                                for p in &mut peaks {
                                    p.relative_area /= largest;
                                }
                                events.push(Event::Chromatographed {
                                    vessel: *vessel,
                                    plates: column.plates,
                                    void_time_s: column.void_time_s,
                                    peaks,
                                    outside_method: outside.into_iter().collect(),
                                });
                            }
                        }
                    }
                }
            }
            Operator::Electrolyse {
                vessel,
                amps,
                seconds,
            } => {
                if *amps <= 0.0 || *seconds <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                // Generic paper-wick cell and state-driven multi-electrode
                // / sacrificial-anode bulk cell. Dilute solvent-only cases
                // without those states keep the existing routes below.
                {
                    let v = self.vessel(*vessel)?;
                    if crate::paper::is_paper(v) {
                        let electrons = *amps * *seconds / crate::displacement::FARADAY;
                        require_electrolysis_water(v, electrons)?;
                        let mut local = Vec::new();
                        let v = self.vessel_mut(*vessel)?;
                        crate::electrochem::electrolyse_paper(v, *amps, *seconds, &mut local);
                        events.extend(local);
                        return Ok(events);
                    }
                    let old_half_cell = crate::displacement::electrolyse(v, *amps, *seconds)
                        .is_some()
                        && !crate::electrochem::half_cell_metal_is_anode(v, *amps);
                    let generic_bulk = crate::electrochem::has_multiple_electrode_metals(v)
                        || (!old_half_cell
                            && (crate::electrochem::wants_bulk_cell(v)
                                || crate::electrochem::halide_is_transport_starved(v, *amps)));
                    if generic_bulk {
                        let electrons = *amps * *seconds / crate::displacement::FARADAY;
                        require_electrolysis_water(v, electrons)?;
                        let mut local = Vec::new();
                        let v = self.vessel_mut(*vessel)?;
                        crate::electrochem::electrolyse_bulk(v, *amps, *seconds, &mut local);
                        events.extend(local);
                        return Ok(events);
                    }
                }
                let v = self.vessel(*vessel)?;
                match crate::displacement::electrolyse(v, *amps, *seconds) {
                    Some(run) => {
                        require_electrolysis_water(v, run.electrons / 2.0)?;
                        // The counter-electrode's half-reaction, named
                        // before the event rather than only booked after
                        // it: an inert anode splits water,
                        // 2 H₂O → O₂ + 4 H⁺ + 4 e⁻, so a quarter of an
                        // electron's worth of oxygen leaves for every
                        // electron the cathode spends. Carried on the
                        // event so a renderer can size each end of the
                        // cell by what actually comes off it.
                        //
                        // Note which electron count this is: the WHOLE
                        // current's, not the plated metal's. The anode does
                        // not know the beaker ran out of copper, and the
                        // hydrogen below is what makes those two agree.
                        let oxygen = Moles(run.electrons / 4.0);
                        let anode_evolves = oxygen.0 > crate::OBSERVABLE_MOLES;
                        // What the metal did not take. 2 H₂O + 2 e⁻ → H₂ +
                        // 2 OH⁻: in this undivided cell that hydroxide meets
                        // the anode's acid and gives the water back, so the
                        // only new thing leaving the beaker is the gas.
                        let hydrogen = Moles(run.hydrogen_moles);
                        let cathode_co_evolves = hydrogen.0 > crate::OBSERVABLE_MOLES;
                        if run.moles > crate::OBSERVABLE_MOLES {
                            let (species, moles) = (run.species.clone(), Moles(run.moles));
                            let taken = (run.ion.clone(), Moles(run.moles * run.ion_per_metal));
                            let v = self.vessel_mut(*vessel)?;
                            v.deposit(species.clone(), moles, Phase::Solid);
                            v.withdraw_phase(&taken.0, taken.1, Phase::Aqueous);
                            // Oxygen evolution supplies one proton per
                            // electron, but cathodic hydrogen cancels its
                            // share. Only the metal's electron share remains
                            // acidic. Book it as matter before speciation;
                            // a pH charge-balance adjustment cannot restore
                            // missing hydrogen atoms or formal charge.
                            v.deposit(
                                SpeciesId::new("H+"),
                                Moles(run.electrons_to_metal),
                                Phase::Aqueous,
                            );
                            events.push(Event::Electrolysed {
                                vessel: *vessel,
                                species: species.clone(),
                                amps: *amps,
                                seconds: *seconds,
                                coulombs: run.coulombs,
                                electrons: Moles(run.electrons),
                                moles,
                                grams: run.grams,
                                per_ion: run.per_ion,
                                anode_species: anode_evolves.then(|| SpeciesId::new("O2")),
                                anode_moles: anode_evolves.then_some(oxygen),
                                cathode_species: Some(species),
                                cathode_moles: Some(moles),
                                current_efficiency: run.current_efficiency,
                            });
                            // This route uses an inert anode: water supplies
                            // oxygen and the net acid booked above. A copper
                            // anode replacing the plated ions is a different
                            // electrorefining model and is not inferred here.
                            if anode_evolves {
                                let v = self.vessel_mut(*vessel)?;
                                v.withdraw_phase(
                                    &SpeciesId::new("water"),
                                    Moles(oxygen.0 * 2.0),
                                    Phase::Liquid,
                                );
                                let oxygen_id = SpeciesId::new("O2");
                                if v.retain_gas(oxygen_id.clone(), oxygen) {
                                    events.push(Event::GasContained {
                                        vessel: *vessel,
                                        species: oxygen_id,
                                        moles: oxygen,
                                    });
                                } else {
                                    events.push(Event::GasEvolved {
                                        vessel: *vessel,
                                        species: oxygen_id,
                                        moles: oxygen,
                                    });
                                }
                            }
                        }
                        // The charge asked for more than the beaker had.
                        //
                        // This used to be a refusal: the bench said the
                        // rest of the charge "went nowhere". Nowhere is not
                        // a place a coulomb can go. The supply of ion is
                        // not what limits a galvanostat — the current is
                        // held, so once the copper is gone the cathode
                        // reduces the only other thing in reach, which is
                        // water. Booking it is what closes the electron
                        // ledger the anode above already opened at the full
                        // current, and it is why the mass on the electrode
                        // stops rising while the cell keeps running.
                        if cathode_co_evolves {
                            let v = self.vessel_mut(*vessel)?;
                            let hydrogen_id = SpeciesId::new("H2");
                            if v.retain_gas(hydrogen_id.clone(), hydrogen) {
                                events.push(Event::GasContained {
                                    vessel: *vessel,
                                    species: hydrogen_id,
                                    moles: hydrogen,
                                });
                            } else {
                                events.push(Event::GasEvolved {
                                    vessel: *vessel,
                                    species: hydrogen_id,
                                    moles: hydrogen,
                                });
                            }
                        }
                    }
                    // No metal half-cell is not the same as nothing to
                    // electrolyse. Brine needs no metal at all — carbon
                    // rods, hydrogen at one and chlorine at the other — and
                    // the refusal below was accurate about the model and
                    // wrong about the chemistry.
                    None => match crate::displacement::electrolyse_solvent(
                        self.vessel(*vessel)?,
                        *amps,
                        *seconds,
                    ) {
                        Some(run) => {
                            require_electrolysis_water(self.vessel(*vessel)?, run.water_spent)?;
                            let v = self.vessel_mut(*vessel)?;
                            if run.water_spent > crate::OBSERVABLE_MOLES {
                                v.withdraw_phase(
                                    &SpeciesId::new("water"),
                                    Moles(run.water_spent),
                                    Phase::Liquid,
                                );
                            }
                            // Cathode.
                            if run.cathode_moles > crate::OBSERVABLE_MOLES {
                                if run.cathode_plates {
                                    v.deposit(
                                        run.cathode.clone(),
                                        Moles(run.cathode_moles),
                                        Phase::Solid,
                                    );
                                    if let Some((ion, taken)) = &run.cathode_ion {
                                        v.withdraw_phase(ion, Moles(*taken), Phase::Aqueous);
                                    }
                                    events.push(electrolysed_run(*vessel, *amps, *seconds, &run));
                                    // The plating ion ran out part-way and
                                    // the current did not. Same half-reaction
                                    // the no-metal branch below uses, and
                                    // booking it here is what makes the
                                    // cathode's electrons add up to the
                                    // anode's.
                                    let co = Moles(run.cathode_hydrogen_moles);
                                    if co.0 > crate::OBSERVABLE_MOLES {
                                        let h2 = SpeciesId::new("H2");
                                        if v.retain_gas(h2.clone(), co) {
                                            events.push(Event::GasContained {
                                                vessel: *vessel,
                                                species: h2,
                                                moles: co,
                                            });
                                        } else {
                                            events.push(Event::GasEvolved {
                                                vessel: *vessel,
                                                species: h2,
                                                moles: co,
                                            });
                                        }
                                    }
                                } else {
                                    let m = Moles(run.cathode_moles);
                                    // The cell that splits water reported
                                    // nothing at all before this: the two
                                    // gases left as `gas_evolved` and the
                                    // run that made them — the charge, the
                                    // electrons, Faraday's chain — was
                                    // never spoken. The lesson this bench
                                    // ships for it is called "two gases, in
                                    // a two-to-one ratio", and the ratio
                                    // was the one thing not on the wire.
                                    events.push(electrolysed_run(*vessel, *amps, *seconds, &run));
                                    if v.retain_gas(run.cathode.clone(), m) {
                                        events.push(Event::GasContained {
                                            vessel: *vessel,
                                            species: run.cathode.clone(),
                                            moles: m,
                                        });
                                    } else {
                                        events.push(Event::GasEvolved {
                                            vessel: *vessel,
                                            species: run.cathode.clone(),
                                            moles: m,
                                        });
                                    }
                                }
                            }
                            // The caustic soda the chloralkali cell is FOR.
                            if run.hydroxide_made > crate::OBSERVABLE_MOLES {
                                v.deposit(
                                    SpeciesId::new("OH-"),
                                    Moles(run.hydroxide_made),
                                    Phase::Aqueous,
                                );
                            }
                            if run.protons_made > crate::OBSERVABLE_MOLES {
                                v.deposit(
                                    SpeciesId::new("H+"),
                                    Moles(run.protons_made),
                                    Phase::Aqueous,
                                );
                            }
                            // Anode: the halide it oxidised, if any.
                            if let Some((ion, spent)) = &run.anion_spent {
                                if *spent > crate::OBSERVABLE_MOLES {
                                    v.withdraw_phase(ion, Moles(*spent), Phase::Aqueous);
                                }
                            }
                            // Iodine and bromine stay in the solution they
                            // colour (D2, 2026-12-01 sweep); the Electrolysed
                            // event above already names them and their moles.
                            if run.anode_moles > crate::OBSERVABLE_MOLES
                                && run.anode_phase != Phase::Gas
                            {
                                v.deposit(
                                    run.anode.clone(),
                                    Moles(run.anode_moles),
                                    run.anode_phase,
                                );
                            } else if run.anode_moles > crate::OBSERVABLE_MOLES {
                                let m = Moles(run.anode_moles);
                                if v.retain_gas(run.anode.clone(), m) {
                                    events.push(Event::GasContained {
                                        vessel: *vessel,
                                        species: run.anode.clone(),
                                        moles: m,
                                    });
                                } else {
                                    events.push(Event::GasEvolved {
                                        vessel: *vessel,
                                        species: run.anode.clone(),
                                        moles: m,
                                    });
                                }
                            }
                        }
                        None => {
                            let v = self.vessel(*vessel)?;
                            let has_water = v.contents.iter().any(|p| {
                                p.species.0 == "water"
                                    && p.phase == Phase::Liquid
                                    && p.moles.0 > crate::OBSERVABLE_MOLES
                            });
                            // One half of this is a sentence this file
                            // writes, so it is keyed by its place. The
                            // other is built elsewhere and arrives as
                            // data, so it is a term looked up by value —
                            // which at least lets a catalogue reach it.
                            let why = if has_water {
                                Slot::phrase(Phrase::bare(
                                    "not-modeled.electrolysis-needs-an-electrolyte",
                                    "the solvent-electrolysis model requires a dissolved supporting electrolyte; pure water has finite but very low conductivity, and the voltage, electrode spacing and overpotentials needed to sustain the requested current are not modelled",
                                ))
                            } else {
                                Slot::term(
                                    "electrolysis-gap",
                                    crate::displacement::why_no_electrode(v),
                                )
                            };
                            events.push(Event::not_modeled(
                                *vessel,
                                if has_water {
                                    crate::ops::NotModelledCause::ModelBoundary
                                } else {
                                    crate::ops::NotModelledCause::NothingToActOn
                                },
                                Phrase::new(
                                    "not-modeled.nothing-to-electrolyse",
                                    "nothing here can be electrolysed: {why}",
                                    vec![("why".to_string(), why)],
                                ),
                            ));
                        }
                    },
                }
            }
            Operator::Cell { a, b }
            | Operator::Voltmeter {
                positive: a,
                negative: b,
            } => {
                if a == b {
                    return Err(BenchError::SelfTransfer);
                }
                let (va, vb) = (self.vessel(*a)?, self.vessel(*b)?);
                match crate::displacement::cell(va, vb) {
                    Ok(cell) => {
                        let (anode, cathode) = if cell.anode_is_first {
                            (*a, *b)
                        } else {
                            (*b, *a)
                        };
                        if matches!(op, Operator::Voltmeter { .. }) {
                            events.push(Event::VoltmeterRead {
                                positive: *a,
                                negative: *b,
                                volts: if cell.anode_is_first {
                                    -cell.volts
                                } else {
                                    cell.volts
                                },
                            });
                        }
                        events.push(Event::CellVoltage {
                            anode,
                            cathode,
                            volts: cell.volts,
                            standard_volts: cell.standard_volts,
                            notation: cell.notation(),
                            equation: cell.equation(),
                        });
                    }
                    Err(why) => {
                        // A valid equal-potential pair has a signed zero reading.
                        // Keep the legacy cell refusal and every electrode guard.
                        let equal_electrodes = matches!(op, Operator::Voltmeter { .. })
                            && matches!((crate::displacement::open_circuit_electrode(va), crate::displacement::open_circuit_electrode(vb)),
                                (Some(ea), Some(eb)) if (ea.volts - eb.volts).abs() < 1e-12);
                        if equal_electrodes {
                            events.push(Event::VoltmeterRead {
                                positive: *a,
                                negative: *b,
                                volts: 0.0,
                            });
                        } else if let Some(cell) =
                            crate::displacement::acid_zinc_copper_cell(va, vb)
                        {
                            let (anode, cathode) = if cell.anode_is_first {
                                (*a, *b)
                            } else {
                                (*b, *a)
                            };
                            if matches!(op, Operator::Voltmeter { .. }) {
                                events.push(Event::VoltmeterRead {
                                    positive: *a,
                                    negative: *b,
                                    volts: if cell.anode_is_first {
                                        -cell.volts
                                    } else {
                                        cell.volts
                                    },
                                });
                            }
                            events.push(Event::AcidMetalCellVoltage {
                                anode,
                                cathode,
                                volts: cell.volts,
                                ph: cell.ph,
                            });
                        } else {
                            events.push(Event::NoCell { a: *a, b: *b, why });
                        }
                    }
                }
            }
            Operator::Grind {
                vessel,
                species,
                diameter_um,
            } => {
                if *diameter_um <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let data = species::lookup(species)
                    .ok_or_else(|| BenchError::UnknownSpecies(species.clone()))?;
                let v = self.vessel_mut(*vessel)?;
                let solid_moles = Moles(
                    v.contents
                        .iter()
                        .filter(|portion| {
                            portion.species == *species && portion.phase == Phase::Solid
                        })
                        .map(|portion| portion.moles.0)
                        .sum(),
                );
                if solid_moles.0 <= 0.0 {
                    return Err(BenchError::SolidNotPresent {
                        vessel: *vessel,
                        species: species.clone(),
                    });
                }

                let mut found_lot = false;
                for lot in &mut v.lots {
                    if lot.species == *species && lot.phase == Phase::Solid {
                        lot.particle_size_um = Some(*diameter_um);
                        lot.piece = Default::default();
                        found_lot = true;
                    }
                }
                // Saves created before lot tracking still gain real particle state.
                if !found_lot {
                    let has_liquid = v.liquid_volume().0 > 0.0;
                    v.lots.push(MaterialLot {
                        species: species.clone(),
                        moles: solid_moles,
                        phase: Phase::Solid,
                        added_at: v.elapsed_seconds,
                        hydrated_at: None,
                        source: Some("legacy vessel state".to_string()),
                        particle_size_um: Some(*diameter_um),
                        piece: Default::default(),
                        suspended_fraction: Some(if has_liquid { 1.0 } else { 0.0 }),
                        heat_denatured: false,
                    });
                }
                v.resolved.invalidate();

                let volume_m3 = solid_moles.0 * data.molar_mass / data.density * 1e-6;
                let surface_area_m2 = 6.0 * volume_m3 / (*diameter_um * 1e-6);
                events.push(Event::Ground {
                    vessel: *vessel,
                    species: species.clone(),
                    diameter_um: *diameter_um,
                    solid_moles,
                    surface_area_m2,
                    rate_coupled: crate::kinetics::is_surface_catalyst(species)
                        || crate::potential_redox::attacks_metal(&species.0)
                        || (crate::mineral_rate::lookup(&species.0).is_some()
                            && *diameter_um > crate::mineral_rate::FINE_POWDER_UM),
                });
            }
            Operator::Centrifuge {
                vessel,
                rpm,
                seconds,
                rotor_radius_m,
                counterbalance_g,
            } => {
                let v = self.vessel(*vessel)?;
                if *rpm < 0.0 || *seconds < 0.0 || *rotor_radius_m <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let sample_mass_g = v.mass().0;
                let counterbalance_g = counterbalance_g.unwrap_or(sample_mass_g);
                let imbalance_g = (sample_mass_g - counterbalance_g).abs();
                if imbalance_g > 0.10 {
                    return Err(BenchError::CentrifugeImbalance {
                        sample_g: sample_mass_g,
                        counterbalance_g,
                        imbalance_g,
                    });
                }
                let liquid_volume_l = v.liquid_volume().0;
                if liquid_volume_l <= 0.0 {
                    return Err(BenchError::CentrifugeUnavailable(
                        "a liquid medium is required".to_string(),
                    ));
                }
                let fluid_density_kg_m3 =
                    1000.0 * crate::buoyancy::liquid_density_g_per_ml(v).unwrap_or(1.0);
                let viscosity_cp = crate::properties::water_viscosity_cp(v.temperature.0)
                    .map_err(BenchError::CentrifugeUnavailable)?
                    .value;
                let dynamic_viscosity_pa_s = viscosity_cp / 1000.0;
                let mut separations = Vec::new();
                let mut rcf = 0.0;
                for portion in v
                    .contents
                    .iter()
                    .filter(|portion| portion.is_physical_solid())
                {
                    let data = species::lookup(&portion.species)
                        .ok_or_else(|| BenchError::UnknownSpecies(portion.species.clone()))?;
                    let diameter = v
                        .lots
                        .iter()
                        .rev()
                        .find(|lot| lot.species == portion.species && lot.phase == Phase::Solid)
                        .and_then(|lot| lot.particle_size_um);
                    let particle_size_assumed = diameter.is_none();
                    let particle_diameter_um = diameter.unwrap_or(100.0);
                    let result = crate::centrifuge::run(crate::centrifuge::CentrifugeInput {
                        rpm: *rpm,
                        seconds: *seconds,
                        rotor_radius_m: *rotor_radius_m,
                        tube_path_m: 0.04,
                        particle_diameter_m: particle_diameter_um * 1e-6,
                        particle_density_kg_m3: data.density * 1000.0,
                        fluid_density_kg_m3,
                        dynamic_viscosity_pa_s,
                    })
                    .map_err(|error| BenchError::CentrifugeUnavailable(error.to_string()))?;
                    rcf = result.rcf;
                    separations.push(CentrifugeSeparation {
                        species: portion.species.clone(),
                        particle_diameter_um,
                        particle_size_assumed,
                        particle_density_kg_m3: data.density * 1000.0,
                        terminal_speed_m_s: result.terminal_speed_m_s,
                        distance_m: result.distance_m,
                        separated_fraction: result.separated_fraction,
                        direction: result.direction,
                    });
                }
                if separations.is_empty() {
                    return Err(BenchError::CentrifugeUnavailable(
                        "no solid particles are present".to_string(),
                    ));
                }
                let v = self.vessel_mut(*vessel)?;
                for separation in &separations {
                    let remaining = 1.0 - separation.separated_fraction;
                    let mut found = false;
                    for lot in &mut v.lots {
                        if lot.species == separation.species && lot.phase == Phase::Solid {
                            lot.suspended_fraction =
                                Some(lot.suspended_fraction.unwrap_or(1.0) * remaining);
                            found = true;
                        }
                    }
                    if !found {
                        let moles = v.moles_of(&separation.species);
                        v.lots.push(MaterialLot {
                            species: separation.species.clone(),
                            moles,
                            phase: Phase::Solid,
                            added_at: v.elapsed_seconds,
                            hydrated_at: None,
                            source: Some("solver-created solid".to_string()),
                            particle_size_um: Some(separation.particle_diameter_um),
                            piece: Default::default(),
                            suspended_fraction: Some(remaining),
                            heat_denatured: false,
                        });
                    }
                }
                v.resolved.invalidate();
                events.push(Event::Centrifuged {
                    vessel: *vessel,
                    rpm: *rpm,
                    seconds: *seconds,
                    rotor_radius_m: *rotor_radius_m,
                    rcf,
                    sample_mass_g,
                    counterbalance_g,
                    imbalance_g,
                    fluid_density_kg_m3,
                    dynamic_viscosity_pa_s,
                    separations,
                    state_coupled: true,
                });
            }
            Operator::Irradiate {
                vessel,
                wavelength_nm,
                irradiance_w_m2,
            } => {
                let v = self.vessel(*vessel)?;
                events.push(Event::Irradiated {
                    vessel: *vessel,
                    wavelength_nm: *wavelength_nm,
                    irradiance_w_m2: *irradiance_w_m2,
                    photolysis_coupled: false,
                });
                // BRD-014.S05: a named material with a UV-attenuation
                // role answers a UV wavelength with the fraction it lets
                // through; everything else is as silent as before.
                for reading in crate::uv::attenuate(v, *wavelength_nm) {
                    events.push(Event::UvAttenuated {
                        vessel: *vessel,
                        material: reading.material,
                        wavelength_nm: reading.wavelength_nm,
                        band: reading.band.as_str().to_string(),
                        transmitted_fraction: reading.transmitted_fraction,
                        mechanism: reading.mechanism,
                    });
                }
            }
            Operator::Particles { vessel } => {
                let v = self.vessel(*vessel)?;
                events.push(Event::ParticlesCounted {
                    vessel: *vessel,
                    census: crate::particles::census(v, 30),
                });
            }
            Operator::Smell { vessel } => {
                let v = self.vessel(*vessel)?;
                let noticed = crate::senses::waft(v);
                for o in &noticed {
                    if o.hazardous {
                        events.push(Event::HazardWarning {
                            severity: crate::solve::Severity::Caution,
                            rule: "hazardous-vapour".to_string(),
                            hazard: format!("{} vapour is hazardous to inhale", o.species),
                            real_world: "on a real bench this one is never \
                                         smelled directly — fume hood, waft \
                                         only, and some not even then"
                                .to_string(),
                        });
                    }
                }
                events.push(Event::Smelled {
                    vessel: *vessel,
                    notes: noticed
                        .iter()
                        .map(|o| (SpeciesId::new(o.species), o.description.to_string()))
                        .collect(),
                });
            }
            Operator::Taste { vessel } => {
                let v = self.vessel(*vessel)?;
                let notes = crate::sensory::taste(v)
                    .into_iter()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
                events.push(Event::Tasted {
                    vessel: *vessel,
                    notes,
                });
            }
            Operator::Feel { vessel } => {
                let v = self.vessel(*vessel)?;
                let notes = crate::sensory::feel(v)
                    .into_iter()
                    .map(str::to_string)
                    .collect::<Vec<_>>();
                events.push(Event::Felt {
                    vessel: *vessel,
                    notes,
                });
            }
            Operator::SkimFoam { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let removed = v.foam.volume_liters;
                v.foam.trapped_gas_liters = 0.0;
                v.foam.volume_liters = 0.0;
                v.foam.peak_volume_liters = 0.0;
                v.foam.removed_with_spoon = true;
                events.push(Event::FoamRemoved {
                    vessel: *vessel,
                    volume_liters: removed,
                });
            }
            Operator::WipeSurface { from, to, fraction } => {
                if from == to {
                    return Err(BenchError::SelfTransfer);
                }
                if !fraction.is_finite() || *fraction < 0.0 || *fraction > 1.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let f = *fraction;
                let mut moved: Vec<(SpeciesId, Moles)> = Vec::new();
                {
                    let src = self.vessel_mut(*from)?;
                    for zone in &mut src.electrode_zones {
                        for portion in &mut zone.products {
                            if portion.phase != Phase::Solid || portion.moles.0 <= 0.0 {
                                continue;
                            }
                            let take = portion.moles.0 * f;
                            if take > 0.0 {
                                portion.moles = Moles(portion.moles.0 - take);
                                moved.push((portion.species.clone(), Moles(take)));
                            }
                        }
                        zone.products.retain(|portion| portion.moles.0 > 1e-15);
                    }
                }
                if !moved.is_empty() {
                    let dst = self.vessel_mut(*to)?;
                    for (species, moles) in moved {
                        dst.deposit(species.clone(), moles, Phase::Solid);
                        events.push(Event::Wiped {
                            from: *from,
                            to: *to,
                            species,
                            moles,
                        });
                    }
                }
            }
            Operator::DipInWater { vessel, water } => {
                if vessel == water {
                    return Err(BenchError::SelfTransfer);
                }
                let atm = crate::units::Pascal::ATMOSPHERIC.0;
                let water_liquid = self.vessel(*water)?.liquid_volume().0;
                if water_liquid <= 1e-9 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let (headspace_volume, pressure_before, removable_gas, gas_total) = {
                    let target = self.vessel(*vessel)?;
                    let volume = match target.headspace {
                        crate::vessel::Headspace::Sealed { volume } => volume.0,
                        _ => return Err(BenchError::NonPositiveAmount),
                    };
                    let soluble = ["HCl", "NH3", "SO2", "H2S"];
                    let mut removable = Vec::new();
                    let mut total = 0.0;
                    for p in &target.contents {
                        if p.phase != Phase::Gas || p.moles.0 <= 0.0 {
                            continue;
                        }
                        total += p.moles.0;
                        if soluble.contains(&p.species.0.as_str()) {
                            removable.push((p.species.clone(), p.moles.0));
                        }
                    }
                    (volume, target.pressure.0, removable, total)
                };
                let absorbed: f64 = removable_gas.iter().map(|(_, n)| *n).sum();
                let remaining_fraction = if gas_total > 0.0 {
                    ((gas_total - absorbed) / gas_total).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let pressure_after = pressure_before * remaining_fraction;
                let deficit = if pressure_after > 0.0 {
                    (1.0 - pressure_after / atm).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                let target_capacity = headspace_volume * 0.95;
                let drawn_litres = (headspace_volume * deficit)
                    .min(water_liquid * 0.90)
                    .min(target_capacity)
                    .max(0.0);
                if drawn_litres <= 1e-9 && absorbed <= 1e-12 {
                    return Ok(events);
                }
                // Move the proportionally mixed basin liquid into the tube.
                let fraction = (drawn_litres / water_liquid).clamp(0.0, 1.0);
                let src_portions = self.vessel(*water)?.contents.clone();
                let mut moved_liquid: Vec<(SpeciesId, Moles, Phase)> = Vec::new();
                {
                    let src = self.vessel_mut(*water)?;
                    for portion in src_portions {
                        if !matches!(portion.phase, Phase::Liquid | Phase::Aqueous)
                            || portion.moles.0 <= 0.0
                        {
                            continue;
                        }
                        let take = portion.moles.0 * fraction;
                        if take > 0.0 {
                            src.withdraw_phase(&portion.species, Moles(take), portion.phase);
                            moved_liquid.push((portion.species, Moles(take), portion.phase));
                        }
                    }
                }
                let target = self.vessel_mut(*vessel)?;
                for (species, moles, phase) in moved_liquid {
                    target.deposit(species, moles, phase);
                }
                for (species, moles) in &removable_gas {
                    target.withdraw_phase(species, Moles(*moles), Phase::Gas);
                    target.deposit(species.clone(), Moles(*moles), Phase::Aqueous);
                }
                target.contents.retain(|p| p.moles.0 > 1e-15);
                let new_volume = (headspace_volume - drawn_litres).max(1e-5);
                target.headspace = crate::vessel::Headspace::Sealed {
                    volume: crate::units::Liters(new_volume),
                };
                target.geometry.orientation = crate::apparatus_geometry::Orientation::Inverted;
                target.geometry.submersion = Some(crate::apparatus_geometry::Submersion {
                    basin: true,
                    mouth_depth_m: 0.05,
                    basin_water_liters: water_liquid - drawn_litres,
                });
                target.geometry.water_column_rises += 1.0;
                target.geometry.water_column_has_risen = true;
                target.refresh_pressure();
                let hiss = absorbed > crate::OBSERVABLE_MOLES;
                for (species, moles) in &removable_gas {
                    events.push(Event::GasAbsorbed {
                        vessel: *vessel,
                        species: species.clone(),
                        moles: Moles(*moles),
                    });
                }
                events.push(Event::Dipped {
                    vessel: *vessel,
                    water: *water,
                    litres: drawn_litres,
                    hiss,
                });
            }
            Operator::BurnSpoon { vessel } => {
                let v = self.vessel_mut(*vessel)?;
                let sulfur: f64 = v
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "S" && p.phase == Phase::Solid)
                    .map(|p| p.moles.0)
                    .sum();
                let oxygen: f64 = v
                    .contents
                    .iter()
                    .filter(|p| p.species.0 == "O2" && p.phase == Phase::Gas)
                    .map(|p| p.moles.0)
                    .sum();
                let extent = sulfur.min(oxygen);
                if extent <= crate::OBSERVABLE_MOLES {
                    return Err(BenchError::NonPositiveAmount);
                }
                v.withdraw_phase(&SpeciesId::new("S"), Moles(extent), Phase::Solid);
                v.withdraw_phase(&SpeciesId::new("O2"), Moles(extent), Phase::Gas);
                v.deposit(SpeciesId::new("SO2"), Moles(extent), Phase::Gas);
                v.contents.retain(|p| p.moles.0 > 1e-15);
                v.refresh_pressure();
                v.geometry.last_ignition = Some(crate::apparatus_geometry::IgnitionRecord {
                    fuel: "sulfur".to_string(),
                    flame: crate::apparatus_geometry::FlameKind::SulfurAir,
                });
                events.push(Event::ReactionOccurred {
                    vessel: *vessel,
                    equation: "S + O₂ → SO₂↑ (sulfur burns in the suspended spoon inside the covered jar over the water)".to_string(),
                });
            }
            Operator::TestGas { vessel, test } => {
                let v = self.vessel_mut(*vessel)?;
                events.extend(crate::gas_tests::dispatch(v, *vessel, *test));
            }
            Operator::SpikeNuclide {
                vessel,
                nuclide,
                moles,
            } => {
                if moles.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let Some(data) = crate::nuclide::lookup_notation(nuclide) else {
                    self.vessel(*vessel)?;
                    *disposition = ApplyDisposition::Unchanged;
                    let known: Vec<&str> = crate::nuclide::TEACHING_NUCLIDES
                        .iter()
                        .map(|n| n.nuclide)
                        .collect();
                    events.push(Event::not_modeled(
                        *vessel,
                        crate::ops::NotModelledCause::NotParameterised,
                        Phrase::new(
                            "not-modeled.no-curated-nuclide",
                            "no curated nuclide '{nuclide}' — the teaching set: {known}",
                            vec![
                                ("nuclide".to_string(), Slot::text(nuclide.clone())),
                                ("known".to_string(), Slot::texts(known)),
                            ],
                        ),
                    ));
                    return Ok(events);
                };
                let v = self.vessel_mut(*vessel)?;
                let parsed = crate::nuclide::Nuclide::parse(nuclide)
                    .expect("lookup_notation vetted the notation");
                v.nuclides.deposit(parsed, moles.0);
                let activity = data
                    .decay
                    .as_ref()
                    .map(|d| {
                        let lambda = (2.0_f64).ln() / d.half_life_s;
                        moles.0 * 6.022e23 * lambda
                    })
                    .unwrap_or(0.0);
                events.push(Event::HazardWarning {
                    severity: crate::solve::Severity::Caution,
                    rule: "ionising-radiation".to_string(),
                    hazard: "radioactive source: ionising radiation".to_string(),
                    real_world: "on a real bench this needs shielding, \
                                 dosimetry and a licence; safe only because \
                                 this lab is virtual"
                        .to_string(),
                });
                events.push(Event::NuclideSpiked {
                    vessel: *vessel,
                    nuclide: nuclide.clone(),
                    moles: *moles,
                    activity_bq: activity,
                });
            }
            Operator::React { vessel, reaction } => {
                if crate::selectivity::is_selectivity_verb(reaction) {
                    let v = self.vessel_mut(*vessel)?;
                    events.extend(crate::selectivity::dispatch(v));
                } else {
                    match crate::curated::ORG_REACTIONS
                        .iter()
                        .find(|r| r.name == reaction)
                    {
                        None => {
                            self.vessel(*vessel)?;
                            *disposition = ApplyDisposition::Unchanged;
                            // The parser vets names, but an operator can arrive
                            // by JSON; refuse out loud rather than panic.
                            events.push(Event::not_modeled(
                                *vessel,
                                crate::ops::NotModelledCause::NotParameterised,
                                Phrase::new(
                                    "not-modeled.no-curated-reaction",
                                    "no curated reaction named '{reaction}' — curated: {known}",
                                    vec![
                                        ("reaction".to_string(), Slot::text(reaction.clone())),
                                        (
                                            "known".to_string(),
                                            Slot::texts(
                                                crate::curated::ORG_REACTIONS
                                                    .iter()
                                                    .map(|r| r.name),
                                            ),
                                        ),
                                    ],
                                ),
                            ));
                        }
                        Some(r) if r.name == "saponification" => {
                            let v = self.vessel_mut(*vessel)?;
                            let result = crate::named_alkaline::saponify(v);
                            let ionic = result.as_ref().is_ok_and(|outcome| outcome.ionic);
                            let extent = result.map(|outcome| outcome.extent).map_err(|detail| {
                                Phrase::new(
                                    "not-modeled.unproven-strong-base-capacity",
                                    "Named hydrolysis cannot certify its strong-base reserve: {detail}",
                                    vec![("detail".into(), Slot::text(detail))],
                                )
                            });
                            if let Some(extent) = curated_reaction_extent(
                                extent,
                                &crate::family::OutcomeModel::ToCompletion,
                                r,
                                *vessel,
                                true,
                                &mut events,
                            ) {
                                events.push(Event::OrgReacted {
                                    vessel: *vessel, name: r.name.into(),
                                    equation: if ionic { "CH3COOC2H5 + OH- → CH3COO- + C2H5OH".into() } else { r.equation.into() },
                                    extent: Moles(extent),
                                    boundary: if ionic { format!("{} Strong-base capacity is certified from the admitted alkali/anion/acetate inventory; counterions remain owned. This is a requested net ionic conversion, not a rate or heat prediction.", r.boundary) } else { r.boundary.into() },
                                });
                            }
                        }
                        Some(r) => {
                            let v = self.vessel_mut(*vessel)?;
                            let model = r.equilibrium_log_k.map_or(
                                crate::family::OutcomeModel::ToCompletion,
                                |log_k| crate::family::OutcomeModel::Equilibrium {
                                    log_k,
                                    source: r.source.into(),
                                },
                            );
                            let reactants = r
                                .reactants
                                .iter()
                                .map(|(k, c)| (k.to_string(), *c))
                                .collect::<Vec<_>>();
                            let products = r
                                .products
                                .iter()
                                .map(|(k, c, _)| (k.to_string(), *c))
                                .collect::<Vec<_>>();
                            let forward_available = !r.reactants.is_empty()
                                && r.reactants.iter().all(|(key, coefficient)| {
                                    v.moles_of(&SpeciesId::new(key)).0 / coefficient > 1e-12
                                });
                            let reverse_available =
                                matches!(model, crate::family::OutcomeModel::Equilibrium { .. })
                                    && !r.products.is_empty()
                                    && r.products.iter().all(|(key, coefficient, _)| {
                                        v.moles_of(&SpeciesId::new(key)).0 / coefficient > 1e-12
                                    });
                            if let Some(extent) = curated_reaction_extent(
                                crate::family::outcome_extent(&model, v, &reactants, &products),
                                &model,
                                r,
                                *vessel,
                                forward_available || reverse_available,
                                &mut events,
                            ) {
                                if extent >= 0.0 {
                                    for (key, coeff) in r.reactants {
                                        v.withdraw(&SpeciesId::new(key), Moles(extent * coeff));
                                    }
                                    for (key, coeff, phase) in r.products {
                                        v.deposit(
                                            SpeciesId::new(key),
                                            Moles(extent * coeff),
                                            *phase,
                                        );
                                    }
                                } else {
                                    for (key, coeff, _) in r.products {
                                        v.withdraw(&SpeciesId::new(key), Moles(-extent * coeff));
                                    }
                                    for (key, coeff) in r.reactants {
                                        let phase = species::lookup_key(key)
                                            .expect("curated reactant")
                                            .standard_phase;
                                        v.deposit(
                                            SpeciesId::new(key),
                                            Moles(-extent * coeff),
                                            phase,
                                        );
                                    }
                                }
                                events.push(Event::OrgReacted {
                                    vessel: *vessel,
                                    name: r.name.to_string(),
                                    equation: r.equation.to_string(),
                                    extent: Moles(extent),
                                    boundary: r.boundary.to_string(),
                                });
                            }
                        }
                    }
                }
            }
            Operator::Dilute { vessel, volume } => {
                let water = SpeciesId::new("water");
                let data = species::lookup(&water)
                    .ok_or_else(|| BenchError::UnknownSpecies(water.clone()))?;
                let moles = data.moles_from_liters(*volume);
                if moles.0 <= 0.0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                crate::dry_reactions::note_hot_contact(v);
                if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                    let t_new = adiabatic_mix_into(v, Kelvin::STANDARD, |t| {
                        portions_enthalpy([(&water, moles.0, Phase::Liquid)], Kelvin::STANDARD.0, t)
                    });
                    if (t_new.0 - v.temperature.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *vessel,
                            from: v.temperature,
                            to: t_new,
                        });
                    }
                    v.temperature = t_new;
                }
                v.deposit(water, moles, data.standard_phase);
                events.push(Event::Diluted {
                    vessel: *vessel,
                    volume: *volume,
                    moles,
                });
            }
            Operator::Transport {
                chain,
                inlet,
                receiver,
                steps,
                courant,
                drain,
            } => {
                let drain = *drain;
                if chain.is_empty() {
                    return Err(BenchError::NonPositiveAmount);
                }
                if *steps == 0 {
                    return Err(BenchError::NonPositiveAmount);
                }
                for cid in chain.iter() {
                    self.vessel(*cid)?;
                }
                self.vessel(*inlet)?;
                self.vessel(*receiver)?;
                // Alias guards: chain/inlet/receiver are distinct finite
                // boundaries. A receiver that is also a chain cell would have
                // its chain-mutated state overwritten by the receiver proposal,
                // silently losing ownership; similarly inlet must be external.
                {
                    use std::collections::HashSet;
                    let mut seen = HashSet::new();
                    for cid in chain.iter() {
                        if !seen.insert(*cid) {
                            return Err(crate::transport::TransportError::DuplicateChainCell {
                                vessel: *cid,
                            }
                            .into());
                        }
                    }
                    if chain.contains(inlet) {
                        return Err(crate::transport::TransportError::InletIsChainCell {
                            vessel: *inlet,
                        }
                        .into());
                    }
                    if chain.contains(receiver) {
                        return Err(crate::transport::TransportError::ReceiverIsChainCell {
                            vessel: *receiver,
                        }
                        .into());
                    }
                    if inlet == receiver {
                        return Err(crate::transport::TransportError::ReceiverIsInlet {
                            vessel: *receiver,
                        }
                        .into());
                    }
                }
                // Zero-Courant is validated no-movement: geometry checks run
                // but caches and temperatures must not be cleared. The outer
                // step_with loop unconditionally clears touched vessels, so
                // mark this as Unchanged to preserve caches and still emit
                // Transported with zero effluent.
                if *courant == 0.0 {
                    let mut inlet_vessel = self.vessel(*inlet)?.clone();
                    let chain_vessels: Vec<crate::vessel::Vessel> = chain
                        .iter()
                        .map(|id| self.vessel(*id).cloned())
                        .collect::<Result<_, _>>()?;
                    let mut cell_chain = crate::transport::CellChain::new(chain_vessels)?;
                    // With zero movement every requested step has identical
                    // inputs, so validate once rather than repeat a no-op.
                    if drain {
                        cell_chain.advance_from_feed(&mut inlet_vessel, *courant, 1)?;
                    } else {
                        cell_chain.advance(&inlet_vessel, *courant)?;
                    }
                    *disposition = ApplyDisposition::Unchanged;
                    events.push(Event::Transported {
                        chain: chain.clone(),
                        receiver: *receiver,
                        steps: *steps,
                        courant: *courant,
                        effluent_moles: Vec::new(),
                        inflow_moles: Vec::new(),
                        drain,
                        inlet: Some(*inlet),
                    });
                    return Ok(events);
                }
                // Every vessel below is a local proposal; nothing is published
                // until all steps succeeded, and `step_with` restores the
                // checkpoint on any error.
                let mut inlet_vessel = self.vessel(*inlet)?.clone();
                let chain_vessels: Vec<crate::vessel::Vessel> = chain
                    .iter()
                    .map(|id| self.vessel(*id).cloned())
                    .collect::<Result<_, _>>()?;
                let mut cell_chain = crate::transport::CellChain::new(chain_vessels)?;

                // Bounded-memory receiver proposal: mix each actual effluent
                // parcel directly into a local clone, retaining only the
                // aggregated Event ABI. The bench previously collapsed every
                // parcel to (SpeciesId, Moles) and priced enthalpy as Liquid
                // at the inlet temperature, losing hot-cell heat and
                // inventing solid/charge.
                let mut receiver_proposal = self.vessel(*receiver)?.clone();
                let temp_before = receiver_proposal.temperature;
                let mut total_effluent: Vec<(SpeciesId, Moles)> = Vec::new();
                let mut total_inflow: Vec<(SpeciesId, Moles)> = Vec::new();
                let accumulate =
                    |total: &mut Vec<(SpeciesId, Moles)>,
                     parcel: &crate::transport::MobileParcel| {
                        for portion in &parcel.contents {
                            if let Some(entry) =
                                total.iter_mut().find(|(s, _)| *s == portion.species)
                            {
                                entry.1 = Moles(entry.1 .0 + portion.moles.0);
                            } else {
                                total.push((portion.species.clone(), portion.moles));
                            }
                        }
                    };
                let mut has_movement = false;
                for step_index in 0..*steps {
                    // Operator splitting per step: the cells re-equilibrate
                    // after EVERY transport step, not once per command, so a
                    // reactive bed (cementation, precipitation, sorption,
                    // mineral dissolution) acts on each pore volume as it
                    // arrives. The last step's solve is the ordinary
                    // post-operator pass over the touched vessels.
                    if step_index > 0 {
                        for (offset, cell) in cell_chain.cells_mut().iter_mut().enumerate() {
                            cell.mark_liquid_contact();
                            cell.solution = None;
                            cell.step_start = Some(crate::vessel::StepStart::capture(cell));
                            if solver.applies(cell) {
                                match solver.equilibrate(cell) {
                                    Ok(mut more) => events.append(&mut more),
                                    Err(e) => events.push(Event::SolverFailed {
                                        reason: e.owned_reason().cloned().map(Box::new),
                                        vessel: chain[offset],
                                        solver: solver.name().to_string(),
                                        detail: e.to_string(),
                                    }),
                                }
                            }
                            cell.step_start = None;
                            cell.heat_input = None;
                            cell.refresh_pressure();
                        }
                    }
                    let step = if drain {
                        cell_chain.advance_from_feed(&mut inlet_vessel, *courant, step_index + 1)?
                    } else {
                        cell_chain.advance(&inlet_vessel, *courant)?
                    };
                    accumulate(&mut total_inflow, &step.injected);
                    accumulate(&mut total_effluent, &step.effluent);
                    let effluent = step.effluent;
                    let is_empty = effluent.contents.is_empty()
                        && effluent.solute_charge == 0.0
                        && effluent.free_hydroxide == 0.0
                        && effluent.free_proton == 0.0;
                    if is_empty {
                        continue;
                    }
                    has_movement = true;
                    if matches!(receiver_proposal.thermal_mode, ThermalMode::Adiabatic) {
                        let t_new =
                            adiabatic_mix_into(&receiver_proposal, effluent.temperature, |t| {
                                effluent.energy_between(effluent.temperature.0, t)
                            });
                        receiver_proposal.temperature = t_new;
                    }
                    receiver_proposal.bound_heat_j = receiver_proposal
                        .bound_heat_j
                        .zip(effluent.bound_heat_j)
                        .map(|(there, carried)| there + carried);
                    for portion in &effluent.contents {
                        receiver_proposal.deposit(
                            portion.species.clone(),
                            portion.moles,
                            portion.phase,
                        );
                    }
                    receiver_proposal.solute_charge += effluent.solute_charge;
                    receiver_proposal.excess_enthalpy_j += effluent.excess_enthalpy_j;
                    receiver_proposal.free_hydroxide += effluent.free_hydroxide;
                    receiver_proposal.free_proton += effluent.free_proton;
                }
                // Publish chain only after every domain check succeeded. The
                // whole cell is published: the intermediate solves may have
                // moved interfaces, solids or gas, not just the mobile phase.
                for (i, cid) in chain.iter().enumerate() {
                    *self.vessel_mut(*cid)? = cell_chain.cells()[i].clone();
                }
                if drain {
                    *self.vessel_mut(*inlet)? = inlet_vessel;
                }
                if has_movement {
                    receiver_proposal.solution = None;
                    receiver_proposal.resolved.invalidate();
                    let temp_after = receiver_proposal.temperature;
                    if (temp_after.0 - temp_before.0).abs() > 1e-9 {
                        events.push(Event::TemperatureChanged {
                            vessel: *receiver,
                            from: temp_before,
                            to: temp_after,
                        });
                    }
                    *self.vessel_mut(*receiver)? = receiver_proposal;
                }

                events.push(Event::Transported {
                    chain: chain.clone(),
                    receiver: *receiver,
                    steps: *steps,
                    courant: *courant,
                    effluent_moles: total_effluent,
                    inflow_moles: total_inflow,
                    drain,
                    inlet: Some(*inlet),
                });
            }
            Operator::Titrate { .. } => {
                unreachable!("titrate is handled by titrate_loop in step_with")
            }
        }
        Ok(events)
    }

    fn titrate_loop(
        &mut self,
        op: Operator,
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
    ) -> Result<Vec<Event>, BenchError> {
        let (vessel, titrant, concentration, step, target_ph, max_steps, endpoint) = match &op {
            Operator::Titrate {
                vessel,
                titrant,
                concentration,
                step,
                target_ph,
                max_steps,
                endpoint,
            } => (
                *vessel,
                titrant.clone(),
                *concentration,
                *step,
                *target_ph,
                *max_steps,
                *endpoint,
            ),
            _ => unreachable!(),
        };

        // Validate the individual inputs before multiplication: two negative
        // factors must not manufacture a positive dose, and NaN must not pass
        // through an ordered comparison. No endpoint range is invented here.
        if !concentration.is_finite() || !step.0.is_finite() || !target_ph.is_finite() {
            return Err(BenchError::InvalidState(
                "titration concentration, volume and pH target must be finite".into(),
            ));
        }
        if concentration <= 0.0 || step.0 <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }
        self.validate_numeric_state()?;

        let data =
            species::lookup(&titrant).ok_or_else(|| BenchError::UnknownSpecies(titrant.clone()))?;
        // The burette holds a standard solution: each step delivers
        // concentration × volume moles of titrant, carried by the water
        // of the step volume. (Delivering the *pure* substance by volume
        // — the previous reading — doses ~50× per mL for NaOH and leaps
        // the whole curve in one step; no practical is run that way.)
        let moles_per_step = Moles(concentration * step.0);
        let water = SpeciesId::new("water");
        let water_data =
            species::lookup(&water).ok_or_else(|| BenchError::UnknownSpecies(water.clone()))?;
        let water_per_step = water_data.moles_from_liters(step);
        if !moles_per_step.0.is_finite() || !water_per_step.0.is_finite() {
            return Err(BenchError::InvalidState(
                "titration dose and carrier amount must be finite".into(),
            ));
        }
        if moles_per_step.0 <= 0.0 || water_per_step.0 <= 0.0 {
            return Err(BenchError::NonPositiveAmount);
        }

        let mut events = Vec::new();
        let mut curve: Vec<(f64, f64)> = Vec::new();
        // EXP-39: the redox half of the same curve, sparse by design —
        // a step where the engine withholds pe contributes no point,
        // because at equivalence pe is undefined rather than large.
        let mut pe_curve: Vec<(f64, f64)> = Vec::new();

        // Read initial pH if available.
        {
            let v = self.vessel(vessel)?;
            if let Some(info) = &v.solution {
                curve.push((0.0, info.ph));
                if let Some(pe) = info.pe {
                    pe_curve.push((0.0, pe));
                }
            }
        }

        // EXP-39: the flask as the eye finds it before the first drop.
        // A self-indicating endpoint is a *change* from this, not an
        // absolute colour — a titration into an already-yellow solution
        // still has an endpoint, and hard-coding "not colourless" would
        // have declared it reached before the burette was opened.
        let baseline_colour = liquid_colour_word_of(self.vessel(vessel)?);
        // An acid–base indicator in the flask makes the colour endpoint a
        // statement about the indicator, not about whichever colour word a
        // dilution happens to tip over: the eye reads the indicator's
        // change, and that change happens where its sourced transition puts
        // it (`Indicator::endpoint_ph`). Reading the word alone let an
        // overdosed dye "change" colour at pH 0.4 merely by being diluted,
        // and stopped titrations long before equivalence.
        let indicator_endpoints = indicator_endpoints_of(self.vessel(vessel)?);
        let baseline_ph = self.vessel(vessel)?.solution.as_ref().map(|s| s.ph);
        // The colour endpoints are judged against the flask's dissolved
        // inventory before the first drop: what the titrant ADDS (persists)
        // and what it CONSUMES (disappears).
        let baseline_amounts = liquid_amounts(self.vessel(vessel)?);
        let titrant_elements: std::collections::BTreeSet<String> = elements_of_name(&titrant.0)
            .into_iter()
            .filter(|e| e != "H" && e != "O")
            .collect();

        let mut total_volume = Liters(0.0);
        let mut reached = false;
        let mut pe_ever_pinned = false;

        // Every trial starts from the SAME pre-increment inventory. This avoids
        // accumulating matter, heat or gas-exchange events during root finding.
        enum TrialFailure {
            Invalid(BenchError),
            Veto(String),
            Solver(crate::solve::SolveError),
        }
        let validate_trial = |v: &Vessel| {
            let errors = crate::delta::StateDelta::validate_state(v);
            if errors.is_empty() {
                Ok(())
            } else {
                Err(TrialFailure::Invalid(BenchError::InvalidState(
                    errors
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join("; "),
                )))
            }
        };
        let dose = |start: &Vessel, fraction: f64, solver: &mut dyn Equilibrator| {
            let mut v = start.clone();
            if matches!(v.thermal_mode, ThermalMode::Adiabatic) {
                // Main integrates each side along its own Cp(T) rather than
                // multiplying two flat rectangles, and this dose is a FRACTION
                // of the increment while the root is being found — so the
                // enthalpy it carries in is that fraction too. Charging a whole
                // increment's heat for a tenth of a drop moves the very curve
                // the bisection is reading.
                let settled = adiabatic_mix_into(&v, Kelvin::STANDARD, |t| {
                    portions_enthalpy(
                        [
                            (&titrant, fraction * moles_per_step.0, data.standard_phase),
                            (&water, fraction * water_per_step.0, Phase::Liquid),
                        ],
                        Kelvin::STANDARD.0,
                        t,
                    )
                });
                v.temperature = settled;
            }
            v.deposit(
                titrant.clone(),
                Moles(fraction * moles_per_step.0),
                data.standard_phase,
            );
            v.deposit(
                water.clone(),
                Moles(fraction * water_per_step.0),
                Phase::Liquid,
            );
            v.solution = None;
            v.step_start = Some(crate::vessel::StepStart::capture(&v));
            // One increment is delivered with no elapsed time: an open
            // boundary may release only effervescing gas, not relax the
            // solution to room air (see `Vessel::zero_time_dose`).
            v.zero_time_dose = true;
            // Both the full dose and every refinement candidate are checked
            // before safety, applicability or equilibrium hooks see them.
            validate_trial(&v)?;
            let mut trial_events = Vec::new();
            match screen.assess(&v) {
                SafetyVerdict::Allow => {}
                SafetyVerdict::Warn {
                    severity,
                    rule,
                    hazard,
                    real_world,
                } => {
                    trial_events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    });
                }
                SafetyVerdict::Veto { reason } => return Err(TrialFailure::Veto(reason)),
            }
            let before_solve = v.clone();
            let result = if solver.applies(&v) {
                solver.equilibrate(&mut v)
            } else {
                Ok(Vec::new())
            };
            v.step_start = None;
            v.heat_input = None;
            v.zero_time_dose = false;
            v.refresh_pressure();
            let mut solved_events = result.map_err(TrialFailure::Solver)?;
            validate_trial(&v)?;
            // Keep settled-state hazards with this private trial. Refinement
            // discards the full-dose events when it accepts a smaller dose.
            match screen.assess_equilibrated(&before_solve, &v) {
                SafetyVerdict::Allow => {}
                SafetyVerdict::Warn {
                    severity,
                    rule,
                    hazard,
                    real_world,
                } => {
                    trial_events.push(Event::HazardWarning {
                        severity,
                        rule,
                        hazard,
                        real_world,
                    });
                }
                SafetyVerdict::Veto { reason } => return Err(TrialFailure::Veto(reason)),
            }
            trial_events.append(&mut solved_events);
            Ok((v, trial_events))
        };

        for _ in 0..max_steps {
            let start = self.vessel(vessel)?.clone();
            if matches!(endpoint, Endpoint::Ph)
                && start
                    .solution
                    .as_ref()
                    .is_some_and(|s| (s.ph - target_ph).abs() <= 1e-4)
            {
                reached = true;
                break;
            }
            let (mut accepted, mut accepted_events) = match dose(&start, 1.0, solver) {
                Ok(result) => result,
                Err(TrialFailure::Invalid(error)) => return Err(error),
                Err(TrialFailure::Veto(reason)) => return Ok(vec![Event::SafetyVeto { reason }]),
                Err(TrialFailure::Solver(e)) => {
                    events.push(Event::SolverFailed {
                        reason: e.owned_reason().cloned().map(Box::new),
                        vessel,
                        solver: solver.name().to_string(),
                        detail: e.to_string(),
                    });
                    break;
                }
            };
            let mut fraction = 1.0;
            let mut refined = false;
            if let (Endpoint::Ph, Some(before), Some(after)) =
                (endpoint, &start.solution, &accepted.solution)
            {
                let mut lo_value = before.ph - target_ph;
                if lo_value * (after.ph - target_ph) <= 0.0 {
                    let (mut lo, mut hi) = (0.0, 1.0);
                    let mut error = (after.ph - target_ph).abs();
                    for _ in 0..48 {
                        if error <= 1e-4 {
                            break;
                        }
                        let mid = 0.5 * (lo + hi);
                        let (trial, trial_events) = match dose(&start, mid, solver) {
                            Ok(result) => result,
                            Err(TrialFailure::Invalid(error)) => return Err(error),
                            Err(TrialFailure::Veto(reason)) => {
                                return Ok(vec![Event::SafetyVeto { reason }]);
                            }
                            Err(TrialFailure::Solver(_)) => break,
                        };
                        let Some(info) = &trial.solution else {
                            break;
                        };
                        let value = info.ph - target_ph;
                        if !value.is_finite() {
                            break;
                        }
                        if lo_value * value <= 0.0 {
                            hi = mid;
                        } else {
                            lo = mid;
                            lo_value = value;
                        }
                        if value.abs() < error {
                            error = value.abs();
                            fraction = mid;
                            accepted = trial;
                            accepted_events = trial_events;
                        }
                    }
                    refined = error <= 1e-4;
                    if !refined {
                        events.push(Event::not_modeled(
                                        vessel,
                                        crate::ops::NotModelledCause::ModelBoundary,
                                        Phrase::bare(
                                            "not-modeled.titration-endpoint-not-refined",
                                            "pH crossing bracketed, but endpoint refinement did not converge to 0.0001 pH; the closest computed state is retained",
                                        ),
                                    ));
                    }
                }
            }
            *self.vessel_mut(vessel)? = accepted;
            // A limitation is said once per titration, not once per drop: a
            // methyl-orange run repeated the indicator-dye notice at every
            // increment, about forty times (D9, 2026-12-01 sweep). Only an
            // identical notice (same key, same slots) is dropped, so a
            // limitation that changes along the curve is still reported.
            accepted_events.retain(|event| {
                !(matches!(event, Event::NotYetModeled { .. }) && events.contains(event))
            });
            events.append(&mut accepted_events);
            total_volume = Liters(total_volume.0 + step.0 * fraction);

            // Read pH after this step.
            let v = self.vessel(vessel)?;
            // The colour is read from the same equilibrated vessel, so a
            // colour seen here is a colour that stays: the endpoint of a
            // self-indicating titration is a statement about equilibrium,
            // not about how long you stand and watch.
            let colour = liquid_colour_word_of(v);
            match &v.solution {
                Some(info) => {
                    let ml = total_volume.0 * 1000.0;
                    let ph = info.ph;
                    curve.push((ml, ph));
                    if let Some(pe) = info.pe {
                        pe_curve.push((ml, pe));
                        pe_ever_pinned = true;
                    }
                    let arrived = match endpoint {
                        Endpoint::Ph => refined || (ph - target_ph).abs() <= 1e-4,
                        Endpoint::Pe { compare, value } => {
                            info.pe.is_some_and(|pe| compare.holds(pe, value))
                        }
                        // An acid–base indicator turns where its sourced
                        // transition puts it, which is both a colour that
                        // appears and one that disappears.
                        Endpoint::ColourPersists | Endpoint::ColourDisappears
                            if baseline_ph.is_some() && !indicator_endpoints.is_empty() =>
                        {
                            let start = baseline_ph.unwrap_or(f64::NAN);
                            indicator_endpoints
                                .iter()
                                .any(|&turn| (start - turn) * (ph - turn) <= 0.0 && start != turn)
                        }
                        Endpoint::ColourPersists => {
                            colour != baseline_colour
                                && titrant_colour_persists(v, &titrant_elements, &baseline_amounts)
                        }
                        Endpoint::ColourDisappears => {
                            consumed_colour_disappeared(v, baseline_colour, &baseline_amounts)
                        }
                    };
                    if arrived {
                        reached = true;
                        break;
                    }
                }
                None => {
                    // Without a characterised solution there is no pH and
                    // no speciation, so no endpoint of any kind can be
                    // read. The colour endpoint is the one exception worth
                    // naming: it is read off the vessel, not the solve —
                    // but an unsolved vessel holds the titrant as the
                    // solid it was added as, and a solid has no ε(λ).
                    events.push(Event::not_modeled(
                        vessel,
                        crate::ops::NotModelledCause::NoSolver,
                        Phrase::bare(
                            "not-modeled.titration-needs-an-aqueous-solver",
                            "titration needs an aqueous solver to compute pH \
                               after each addition — none is wired",
                        ),
                    ));
                    break;
                }
            }
        }

        // CAP-12 promised a titration that "refuses politely when no
        // endpoint is reachable and says why". The pH endpoint keeps its
        // original silence — changing it would rewrite curves that are
        // already pinned — but the EXP-39 endpoints say so, and say which
        // of the two ways they failed: the target was never met, or, for
        // the potentiometric one, no potential was ever definable at all.
        // Those are different findings and a reader is owed the difference:
        // a flask holding only the reduced half of a couple has no
        // potential, and reporting that as "pe never got high enough"
        // would invent a measurement to explain a missing one.
        if !reached && !curve.is_empty() {
            // `{steps}` is a COUNT, `{target}` is the comparison as the
            // reader typed it (`>=`, a number) — notation, not words —
            // and the liquid's colour is an appearance word, which is
            // exactly the distinction a flat `format!` could not carry.
            let steps = || ("steps".to_string(), Slot::number(max_steps.to_string()));
            let target = |compare: crate::ops::Compare, value: f64| {
                (
                    "target".to_string(),
                    Slot::text(format!("{} {value}", compare.symbol())),
                )
            };
            let reason = match endpoint {
                Endpoint::Ph => None,
                Endpoint::Pe { compare, value } if !pe_ever_pinned => Some(Phrase::new(
                    "not-modeled.titration-pe-never-pinned",
                    "the burette ran to its {steps}-step limit without reaching \
                     pe {target}: no potential was pinned at any point in this \
                     titration. With only one oxidation state of a couple in the \
                     flask the electron balance has no root, so pe is undefined \
                     rather than low — add the other half of a redox couple, or \
                     titrate to a colour instead",
                    vec![steps(), target(compare, value)],
                )),
                Endpoint::Pe { compare, value } => Some(Phrase::new(
                    "not-modeled.titration-pe-out-of-reach",
                    "the burette ran to its {steps}-step limit without reaching \
                     pe {target}; the last potential this flask pinned was {last}",
                    vec![
                        steps(),
                        target(compare, value),
                        (
                            "last".to_string(),
                            Slot::number(format!(
                                "{:.2}",
                                pe_curve.last().map(|&(_, pe)| pe).unwrap_or(f64::NAN)
                            )),
                        ),
                    ],
                )),
                Endpoint::ColourPersists => Some(Phrase::new(
                    "not-modeled.titration-colour-persists",
                    "the burette ran to its {steps}-step limit and the liquid is \
                     still {colour}: either the endpoint is further away \
                     than {steps} increments, or nothing here carries a curated \
                     absorption spectrum for the eye to read. Raise `max`, or \
                     titrate to a pH or a pe instead",
                    vec![
                        steps(),
                        (
                            "colour".to_string(),
                            Slot::term("appearance", baseline_colour),
                        ),
                    ],
                )),
                Endpoint::ColourDisappears => Some(Phrase::new(
                    "not-modeled.titration-colour-disappears",
                    "the burette ran to its {steps}-step limit and the colour \
                     it was meant to remove still shows: the liquid is \
                     {colour}. Either the endpoint is further away than \
                     {steps} increments, or the flask began without a colour \
                     the titrant consumes. Raise `max`, or titrate to a pH or \
                     a pe instead",
                    vec![
                        steps(),
                        (
                            "colour".to_string(),
                            Slot::term("appearance", liquid_colour_word_of(self.vessel(vessel)?)),
                        ),
                    ],
                )),
            };
            if let Some(reason) = reason {
                events.push(Event::not_modeled(
                    vessel,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
            }
        }

        let final_ph = curve.last().map(|&(_, p)| p).unwrap_or(f64::NAN);
        let step_count = if curve.is_empty() {
            0
        } else {
            (curve.len() as u32).saturating_sub(1)
        };

        if step_count > 0 || reached {
            events.push(Event::Titrated {
                vessel,
                titrant,
                concentration,
                steps: step_count,
                total_volume,
                final_ph,
                curve,
                pe_curve,
                endpoint_reached: Some(reached),
                endpoint,
            });
        }

        self.log.push(LogEntry {
            step: self.log.len(),
            operator: op,
            events: events.clone(),
        });
        Ok(events)
    }

    /// Total moles of one species across the whole bench.
    pub fn total_moles(&self, species: &SpeciesId) -> Moles {
        Moles(self.vessels.iter().map(|v| v.moles_of(species).0).sum())
    }

    /// Total sensible enthalpy across the bench, J (see `Vessel::enthalpy`).
    pub fn total_enthalpy(&self) -> Joules {
        Joules(
            self.vessels
                .iter()
                .map(|v| v.enthalpy().0 + v.excess_enthalpy_j)
                .sum(),
        )
    }
}

/// Advance the slow clocks for one vessel. `WAIT` calls this for the whole
/// bench; timed apparatus calls it only for the vessel being operated.
/// The clocks themselves, and their order, live in `clock.rs`.
fn advance_prepared_objects(vessel: &mut Vessel, seconds: f64, events: &mut Vec<Event>) {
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

fn recognize_lemon_paper_mark(vessel: &mut Vessel, events: &mut Vec<Event>) {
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

/// A salt that cools its water as it dissolves is found to have dissolved a
/// little too much and gives that back within the same step. Nobody sees it
/// go and come: the step says what dissolved, or what came out, in the end.
fn net_dissolving(events: &mut Vec<Event>) {
    let mut at = 0;
    while at < events.len() {
        let Event::Dissolved {
            vessel,
            species,
            moles,
        } = &events[at]
        else {
            at += 1;
            continue;
        };
        let back = events[at + 1..].iter().position(|event| {
            matches!(event, Event::Precipitated { vessel: v, species: s, dry: false, .. }
                if v == vessel && s == species)
        });
        let Some(back) = back.map(|offset| at + 1 + offset) else {
            at += 1;
            continue;
        };
        let dissolved = moles.0;
        let Event::Precipitated { moles, .. } = &mut events[back] else {
            unreachable!("just matched")
        };
        let net = dissolved - moles.0;
        moles.0 = -net;
        if net >= 0.0 {
            events.remove(back);
            if let Event::Dissolved { moles, .. } = &mut events[at] {
                moles.0 = net;
            }
            if net < crate::OBSERVABLE_MOLES {
                events.remove(at);
            }
        } else {
            events.remove(at);
        }
    }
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
fn freezing_boundary_binds(v: &Vessel) -> bool {
    let liquid_water = v
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > 0.0);
    if !liquid_water || crate::cryohydrate::floor_k(v).is_some() {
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

fn brown_dry_lemon_mark(vessel: &mut Vessel, events: &mut Vec<Event>) {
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

fn precipitate_declared_soap(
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

fn advance_vessel_time(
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

/// KID-11: how much gas was made in this vessel this step, from whichever
/// engine saw it.
///
/// Two engines report gas and they report it in different words. A curated
/// kinetic reaction announces `GasProduced`; the aqueous solver announces
/// `GasEvolved` when gas leaves an open vessel and `GasContained` when a
/// closed one keeps it. A baking-soda volcano is entirely the second kind
/// — 0.049 mol of carbon dioxide, in two parcels, with no `GasProduced`
/// anywhere — and peroxide is entirely the first.
///
/// The two totals are combined with `max`, not `+`. They are two VIEWS of
/// one step, and a parcel that both engines described would otherwise be
/// counted twice, which would inflate an observable rather than a number
/// anyone can check. No shipped path reports the same parcel both ways
/// today; `max` means that if one ever does, the foam is under-claimed
/// rather than doubled, and under-claiming is the safe direction for a
/// bounded teaching observable.
///
/// Returns the gas and the index of the last event that reported it, so
/// the foam can be told beside its own cause. A lesson like
/// `elephant-toothpaste-catalyst-dose` is a two-vessel fair comparison,
/// and a `wait` touches both: appending every vessel's foam after every
/// vessel's chemistry groups the transcript by event kind instead of by
/// vessel, which is the wrong axis for the one thing that lesson exists to
/// let a learner do. The gas line, then what the gas did.
fn gas_made_this_step(events: &[Event], vessel: VesselId) -> (f64, Option<usize>) {
    let mut produced = 0.0;
    let mut reported = 0.0;
    let mut last = None;
    for (index, event) in events.iter().enumerate() {
        match event {
            Event::GasProduced {
                vessel: id, moles, ..
            } if *id == vessel => {
                produced += moles.0;
                last = Some(index);
            }
            Event::GasEvolved {
                vessel: id, moles, ..
            }
            | Event::GasContained {
                vessel: id, moles, ..
            } if *id == vessel => {
                reported += moles.0;
                last = Some(index);
            }
            _ => {}
        }
    }
    (produced.max(reported), last)
}

/// Keep numerical refusal categories distinct from unsupported phase domains.
/// Literal keys keep every shipped catalogue covered by the composed-key gate.
fn binary_still_refusal_phrase(error: kerotakis_thermo::vle::StillError) -> Phrase {
    use kerotakis_thermo::vle::StillError;
    match error {
        StillError::InvalidInput => Phrase::bare(
            "not-modeled.still-invalid-input",
            "the binary still needs finite nonnegative stocks, a valid cut, a supported stage count and positive pressure; no material was transferred",
        ),
        StillError::UnrepresentableRequest => Phrase::bare(
            "not-modeled.still-request-precision",
            "the requested binary still cut or a required integration step is too small to retain at this inventory scale; no material was transferred",
        ),
        StillError::PhaseEvaluation => Phrase::bare(
            "not-modeled.still-phase-evaluation",
            "a pot or column-stage boiling calculation could not return a supported phase state; no material was transferred",
        ),
        StillError::UnrepresentableComposition => Phrase::bare(
            "not-modeled.still-composition-precision",
            "a positive component is too small to retain in the binary still phase composition; no material was transferred",
        ),
        StillError::UnrepresentableCondensate => Phrase::bare(
            "not-modeled.still-condensate-precision",
            "a positive component cannot be retained in the accumulated condensate: at this cut and stage count the column strips one component from the pot below the precision the collected distillate can resolve; a smaller cut or fewer stages stays representable; no material was transferred",
        ),
        StillError::UnrepresentableResidue => Phrase::bare(
            "not-modeled.still-residue-precision",
            "a positive remaining component cannot be retained separately from the condensate; no material was transferred",
        ),
        StillError::UnrepresentableEnergy => Phrase::bare(
            "not-modeled.still-energy-precision",
            "the binary still latent heat cannot be retained within numerical precision or range; no material was transferred",
        ),
        StillError::IntegrationLimit => Phrase::bare(
            "not-modeled.still-integration-limit",
            "the binary still cut did not finish within the supported integration limit; no material was transferred",
        ),
        StillError::IncompleteCut => Phrase::bare(
            "not-modeled.still-incomplete-cut",
            "the retained binary condensate does not match the requested cut; no material was transferred",
        ),
        _ => Phrase::bare(
            "not-modeled.still-unsupported-boundary",
            "the binary still encountered an unsupported model or numerical boundary; no material was transferred",
        ),
    }
}

/// BRD-002: carry a typed shelf refusal into the event stream so it reaches
/// the register in all three voices.
///
/// It is an event and not a returned `Err` on purpose, and the choice is
/// the same one `SafetyVeto` already made: a refusal the learner caused is
/// something the lab should *say*, in the journal, next to everything else
/// that happened — not an error string thrown past the narrative. The typed
/// form still exists ([`crate::stock::StockRefusal`], and
/// [`BenchError::StockExhausted`] for callers who reach the ledger
/// directly); this is how it speaks.
fn stock_refusal_event(vessel: VesselId, key: &str, refusal: crate::stock::StockRefusal) -> Event {
    match refusal {
        crate::stock::StockRefusal::Exhausted { requested, remaining, unit } =>
            Event::StockExhausted { key: key.into(), requested, remaining, unit },
        crate::stock::StockRefusal::InvalidRequest { requested } => Event::not_modeled(
            vessel, crate::ops::NotModelledCause::ModelBoundary,
            Phrase::new("not-modeled.stock-invalid-draw", "stock withdrawal must be finite and nonnegative, got {requested}",
                vec![("requested".into(), Slot::text(requested.to_string()))])),
        crate::stock::StockRefusal::Precision { requested, remaining, unit } => Event::not_modeled(
            vessel, crate::ops::NotModelledCause::ModelBoundary,
            Phrase::new("not-modeled.stock-draw-precision",
                "cannot represent a {requested} {unit} withdrawal from {remaining} {unit} of {key}; no stock was withdrawn",
                vec![("requested".into(), Slot::number(requested.to_string())),
                    ("remaining".into(), Slot::number(remaining.to_string())),
                    ("unit".into(), Slot::text(unit.label())), ("key".into(), Slot::text(key))])),
    }
}

const STIR_BAR_LENGTH_M: f64 = 0.025;

fn stir_bar_tip_speed_m_s(rpm: f64) -> f64 {
    std::f64::consts::PI * STIR_BAR_LENGTH_M * rpm / 60.0
}

/// How many times a heat dose may be offered before the bench gives up.
///
/// Each pass costs one solver call, and a dose that decomposes a solid
/// completely needs a handful. The cap is not a physical statement; it is
/// there so a solver that neither warms nor consumes cannot spin, and when
/// it is reached the event says so rather than pretending the dose ran out.
const HEAT_DELIVERY_PASSES: u32 = 32;

/// Refuse the whole current dose before any electrode product is booked.
/// The represented route is aqueous: exhausting the last observable solvent
/// would require a different phase/voltage model, so that endpoint is declined.
fn require_electrolysis_water(vessel: &Vessel, required: f64) -> Result<(), BenchError> {
    let available: f64 = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == "water" && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum();
    if !required.is_finite()
        || required < 0.0
        || !available.is_finite()
        || available - required <= crate::OBSERVABLE_MOLES
    {
        return Err(BenchError::InvalidState(format!(
            "electrolysis water budget: requested dose requires {required} mol liquid water, \
             available {available} mol; an observable aqueous solvent remainder is required. \
             No electrode products or partial current dose were applied"
        )));
    }
    Ok(())
}

/// One `Electrolysed` for a solvent-electrolysis run, with BOTH electrodes
/// named.
///
/// The top-level fields describe the CATHODE, because that is the product
/// the register's Faraday chain walks; `anode_*` and `cathode_*` carry the
/// two half-reactions the run actually resolved. Electrolysing water
/// evolves twice as much hydrogen as oxygen — the whole point of the
/// experiment — and a wire carrying one product's moles cannot say so.
fn electrolysed_run(
    vessel: VesselId,
    amps: f64,
    seconds: f64,
    run: &crate::displacement::SolventElectrolysis,
) -> Event {
    let cathode_moles = Moles(run.cathode_moles);
    let anode_evolves = run.anode_moles > crate::OBSERVABLE_MOLES;
    Event::Electrolysed {
        vessel,
        species: run.cathode.clone(),
        amps,
        seconds,
        coulombs: run.coulombs,
        electrons: Moles(run.electrons),
        moles: cathode_moles,
        grams: crate::species::lookup(&run.cathode)
            .map(|d| run.cathode_moles * d.molar_mass)
            .unwrap_or(0.0),
        // Electrons per unit of THIS product, which is the electrons that
        // reached it and not every electron the cell passed. Those are the
        // same number until the plating ion runs out; after that, dividing
        // by the full charge would report copper as taking more than two
        // electrons an atom, which is arithmetic reporting a shortage as a
        // change in the chemistry.
        per_ion: (run.electrons * run.current_efficiency)
            / run.cathode_moles.max(f64::MIN_POSITIVE),
        anode_species: anode_evolves.then(|| run.anode.clone()),
        anode_moles: anode_evolves.then_some(Moles(run.anode_moles)),
        cathode_species: Some(run.cathode.clone()),
        cathode_moles: Some(cathode_moles),
        current_efficiency: run.current_efficiency,
    }
}

/// Preserve the existing numerical no-conversion threshold, while keeping a
/// computed equilibrium root distinct from unavailable reactants or a refusal.
fn curated_reaction_extent(
    result: Result<f64, Phrase>,
    model: &crate::family::OutcomeModel,
    reaction: &crate::curated::OrgReaction,
    vessel: VesselId,
    direction_available: bool,
    events: &mut Vec<Event>,
) -> Option<f64> {
    let extent = match result {
        Err(detail) => {
            events.push(Event::not_modeled(
                vessel,
                crate::ops::NotModelledCause::ModelBoundary,
                detail,
            ));
            return None;
        }
        Ok(extent) if !extent.is_finite() => {
            events.push(Event::not_modeled(
                vessel,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.non-finite-extent",
                    "{reaction} returned a non-finite reaction extent; no conversion applied",
                    vec![("reaction".to_string(), Slot::text(reaction.name))],
                ),
            ));
            return None;
        }
        Ok(extent) => extent,
    };
    if extent.abs() > 1e-12 {
        return Some(extent);
    }
    match model {
        crate::family::OutcomeModel::Equilibrium { .. } if !direction_available => events.push(Event::not_modeled(
                                                                                                   vessel,
                                                                                                   crate::ops::NotModelledCause::NothingToActOn,
                                                                                                   Phrase::new(
                                                                                                       "not-modeled.no-capacity-either-direction",
                                                                                                       "No conversion for {reaction}: neither forward nor reverse reactants provide capacity above the 1e-12 mol no-conversion tolerance",
                                                                                                       vec![("reaction".to_string(), Slot::text(reaction.name))],
                                                                                                   ),
                                                                                               )),
        crate::family::OutcomeModel::Equilibrium { .. } => events.push(Event::OrgReacted {
            vessel,
            name: reaction.name.into(),
            equation: reaction.equation.into(),
            extent: Moles(0.0),
            boundary: format!(
                "Computed equilibrium extent is within the 1e-12 mol no-conversion tolerance; inventory unchanged. {}",
                reaction.boundary
            ),
        }),
        crate::family::OutcomeModel::ToCompletion => events.push(Event::not_modeled(
                                                                     vessel,
                                                                     crate::ops::NotModelledCause::NothingToActOn,
                                                                     Phrase::new(
                                                                         "not-modeled.no-limiting-reactant",
                                                                         "No to-completion conversion for {reaction}: a limiting reactant is absent, depleted, or its capacity is within the 1e-12 mol no-conversion tolerance",
                                                                         vec![("reaction".to_string(), Slot::text(reaction.name))],
                                                                     ),
                                                                 )),
        crate::family::OutcomeModel::KineticLaw { .. } => events.push(Event::not_modeled(
                                                                          vessel,
                                                                          crate::ops::NotModelledCause::ModelBoundary,
                                                                          Phrase::bare(
                                                                              "not-modeled.kinetic-outcome-needs-a-time-model",
                                                                              "A kinetic outcome requires a routed time model; zero extent does not establish equilibrium",
                                                                          ),
                                                                      )),
    }
    None
}

/// Publish successive internal parcels as one signed external crossing per
/// vessel and species. Call only after their owners have validated and
/// committed every parcel: this changes the public account, never inventory,
/// receipts, retained headspace gas or the energy ledger.
fn coalesce_external_gas_crossings(events: &mut Vec<Event>) {
    let mut out = Vec::with_capacity(events.len());
    let mut crossings: Vec<(VesselId, SpeciesId, f64, usize)> = Vec::new();
    for event in std::mem::take(events) {
        let crossing = match &event {
            Event::GasEvolved {
                vessel,
                species,
                moles,
            } => Some((*vessel, species.clone(), moles.0)),
            Event::GasAbsorbed {
                vessel,
                species,
                moles,
            } => Some((*vessel, species.clone(), -moles.0)),
            _ => None,
        };
        if let Some((vessel, species, signed)) = crossing {
            if let Some((_, _, total, _)) = crossings
                .iter_mut()
                .find(|(owner, gas, _, _)| *owner == vessel && *gas == species)
            {
                *total += signed;
                continue;
            }
            crossings.push((vessel, species, signed, out.len()));
        }
        out.push(event);
    }
    for (vessel, species, total, index) in crossings {
        out[index] = if total < 0.0 {
            Event::GasAbsorbed {
                vessel,
                species,
                moles: Moles(-total),
            }
        } else {
            Event::GasEvolved {
                vessel,
                species,
                moles: Moles(total),
            }
        };
    }
    // No observability cutoff: every genuine nonzero signed flux survives.
    out.retain(|event| {
        !matches!(event,
        Event::GasEvolved { moles, .. } | Event::GasAbsorbed { moles, .. }
            if moles.0 == 0.0)
    });
    *events = out;
}

/// The quantity a repeated event carries, and what makes two of them the
/// same claim about the same thing.
fn extensive_key(event: &Event) -> Option<(u8, VesselId, SpeciesId)> {
    match event {
        Event::GasEvolved {
            vessel, species, ..
        } => Some((0, *vessel, species.clone())),
        Event::GasContained {
            vessel, species, ..
        } => Some((1, *vessel, species.clone())),
        Event::Precipitated {
            vessel, species, ..
        } => Some((2, *vessel, species.clone())),
        Event::Consumed {
            vessel, species, ..
        } => Some((3, *vessel, species.clone())),
        _ => None,
    }
}

fn extensive_moles(event: &mut Event) -> Option<&mut Moles> {
    match event {
        Event::GasEvolved { moles, .. }
        | Event::GasContained { moles, .. }
        | Event::Precipitated { moles, .. }
        | Event::Consumed { moles, .. } => Some(moles),
        _ => None,
    }
}

/// Fold the repeats a chunked heat delivery leaves behind into one account
/// of the step.
///
/// Offering the dose in passes is a numerical device, not a sequence of
/// separate experiments. The crucible does not evolve carbon dioxide eight
/// times; it evolves it once, over the while the burner holds it at the
/// decomposition temperature. So the extensive quantities are summed into
/// their first appearance, a qualitative claim made twice is made once,
/// only the last thermal equilibrium survives (it is the one describing the
/// vessel as it ended, and it carries the chemical energy of all of them),
/// and the temperature is left to the reconciliation pass at the end of
/// `step_with`, which knows where the vessel actually finished. Without
/// this a learner reads eight temperature swings and eight bubble events
/// for one turn of the gas tap.
fn coalesce_heat_passes(id: VesselId, events: &mut Vec<Event>) {
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    let mut announced_temperature = false;
    for event in std::mem::take(events) {
        // Extensive quantities fold into their first appearance.
        let key = extensive_key(&event);
        if let Some(key) = key {
            if let Some(slot) = out
                .iter_mut()
                .find(|candidate| extensive_key(candidate).is_some_and(|found| found == key))
            {
                let mut event = event;
                let add = extensive_moles(&mut event).map(|m| m.0).unwrap_or(0.0);
                // What is left after the LAST pass is what is left.
                let left = match &event {
                    Event::Consumed { remaining, .. } => *remaining,
                    _ => None,
                };
                if let Some(total) = extensive_moles(slot) {
                    total.0 += add;
                }
                if let (Event::Consumed { remaining, .. }, Some(left)) = (&mut *slot, left) {
                    *remaining = Some(left);
                }
                continue;
            }
        }
        // A crystal dries once, over the whole dose.
        if let Event::Dehydrated {
            vessel,
            hydrate,
            formula_units,
            water,
            ..
        } = &event
        {
            let same = out.iter_mut().find_map(|seen| match seen {
                Event::Dehydrated {
                    vessel: v,
                    hydrate: h,
                    formula_units: units,
                    water: lost,
                    ..
                } if v == vessel && h == hydrate => Some((units, lost)),
                _ => None,
            });
            if let Some((units, lost)) = same {
                units.0 += formula_units.0;
                lost.0 += water.0;
                continue;
            }
        }
        match &event {
            // One temperature announcement per heated vessel; the
            // reconciliation pass rewrites its `to` to the settled value.
            Event::TemperatureChanged { vessel, .. } if *vessel == id => {
                if announced_temperature {
                    continue;
                }
                announced_temperature = true;
            }
            // One equilibrium, carrying the chemical energy of every pass.
            Event::ThermalEquilibrium {
                vessel,
                temperature,
                reaction_energy_j,
                holds_nothing,
                provenance,
            } if *vessel == id => {
                if let Some(slot) = out.iter_mut().find(|candidate| {
                    matches!(candidate, Event::ThermalEquilibrium { vessel: seen, .. }
                        if *seen == id)
                }) {
                    if let Event::ThermalEquilibrium {
                        temperature: settled,
                        reaction_energy_j: total,
                        holds_nothing: emptied,
                        provenance: source,
                        ..
                    } = slot
                    {
                        *settled = *temperature;
                        *total = match (*total, *reaction_energy_j) {
                            (Some(a), Some(b)) => Some(a + b),
                            (a, b) => a.or(b),
                        };
                        // Whether the vessel is empty is a fact about how
                        // it ENDS, like the temperature beside it, so the
                        // last pass's answer is the step's: a dose that
                        // burned the last of the fuel on its fourth pass
                        // leaves an empty vessel however full it was on
                        // the first.
                        *emptied = *holds_nothing;
                        *source = provenance.clone();
                    }
                    continue;
                }
            }
            _ => {}
        }
        // Anything else said twice in identical words was said once.
        if out.contains(&event) {
            continue;
        }
        out.push(event);
    }
    *events = out;
}

/// Which vessels an operator touches (for re-equilibration).
fn op_touches(op: &Operator) -> Vec<VesselId> {
    match op {
        Operator::NewVessel { .. }
        | Operator::RemoveVessel { .. }
        // Stocking the shelf changes the cabinet, not a vessel.
        | Operator::StockShelf { .. } => vec![],
        Operator::Add { vessel, .. }
        | Operator::AddSolution { vessel, .. }
        | Operator::AddMaterial { vessel, .. }
        | Operator::Heat { vessel, .. }
        | Operator::Cool { vessel, .. }
        | Operator::Stir { vessel, .. }
        | Operator::Seal { vessel, .. }
        | Operator::SetClosure { vessel, .. }
        | Operator::Regulate { vessel, .. }
        | Operator::Sweep { vessel, .. }
        | Operator::Open { vessel } => vec![*vessel],
        Operator::Evaporate { vessel, .. } | Operator::Ignite { vessel } => vec![*vessel],
        // Electrolysis moves matter, so the vessel is re-settled after it.
        Operator::Electrolyse { vessel, .. } => vec![*vessel],
        Operator::Spill { from, .. } => vec![*from],
        Operator::Discard { vessel } => vec![*vessel],
        Operator::Impact { vessel, .. } => vec![*vessel],
        Operator::RecoverSpill { to, .. } => vec![*to],
        Operator::TransferGas { from, to, .. }
        | Operator::Decant { from, to, .. }
        | Operator::Filter { from, to }
        | Operator::Magnet { from, to }
        | Operator::Distil { from, to, .. }
        | Operator::Drain { from, to }
        | Operator::Extract { from, to, .. } => vec![*from, *to],
        Operator::Mix { a, b, into, .. } => vec![*a, *b, *into],
        Operator::Grind { vessel, .. }
        | Operator::Centrifuge { vessel, .. }
        | Operator::Irradiate { vessel, .. }
        | Operator::Dilute { vessel, .. }
        | Operator::React { vessel, .. }
        | Operator::SpikeNuclide { vessel, .. }
        | Operator::Smell { vessel }
        | Operator::Taste { vessel }
        | Operator::Feel { vessel }
        | Operator::SkimFoam { vessel }
        | Operator::BurnSpoon { vessel }
        | Operator::Particles { vessel }
        | Operator::TestGas { vessel, .. }
        | Operator::Titrate { vessel, .. } => vec![*vessel],
        Operator::WipeSurface { from, to, .. } | Operator::DipInWater { vessel: from, water: to } => {
            vec![*from, *to]
        }
        Operator::Transport {
            chain,
            inlet,
            receiver,
            drain,
            ..
        } => {
            let mut touched = chain.clone();
            touched.push(*receiver);
            // A finite feed is drained, so its solution state is stale too.
            if *drain {
                touched.push(*inlet);
            }
            touched
        }
        Operator::Measure { .. } | Operator::Cell { .. } | Operator::Voltmeter { .. } => vec![],
        Operator::Wait { .. } => vec![],
    }
}

/// Conservative deterministic break thresholds in N·s. Unknown glassware
/// uses the beaker threshold; replay therefore never depends on scene timing.
fn impact_threshold_ns(kind: &str) -> f64 {
    match kind {
        "tube" => 0.8,
        "flask" => 1.2,
        "cylinder" => 1.0,
        "crucible" => 2.5,
        _ => 1.5,
    }
}

fn material_amount_to_moles(
    recipe: &MaterialRecipe,
    amount: f64,
    data: &species::SpeciesData,
) -> Moles {
    match recipe.basis {
        MaterialBasis::MassFraction => data.moles_from_grams(Grams(amount)),
        MaterialBasis::MoleFraction => Moles(amount),
        MaterialBasis::VolumeFraction => data.moles_from_liters(Liters(amount / 1000.0)),
    }
}

fn vent_headspace(vessel: &mut Vessel) -> Vec<(SpeciesId, Moles)> {
    let gases = vessel
        .contents
        .iter()
        .filter(|portion| portion.phase == Phase::Gas)
        .map(|portion| (portion.species.clone(), portion.moles))
        .collect();
    vessel
        .contents
        .retain(|portion| portion.phase != Phase::Gas);
    gases
}

/// Fill a newly material-closed boundary from the environment it replaced.
/// An open room contributes dry air; an inert sweep contributes nitrogen.
/// Reconfiguring an already closed boundary preserves its existing inventory.
fn trap_boundary_gas(
    vessel: &mut Vessel,
    previous: Headspace,
    volume: Liters,
    pressure: Pascal,
) -> Moles {
    if matches!(
        previous,
        Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
    ) {
        return Moles(0.0);
    }

    const R_LITRE_PASCAL: f64 = 8_314.462_618;
    const AIR_N2: f64 = 0.7901;
    const AIR_O2: f64 = 0.2095;
    const AIR_CO2: f64 = 0.0004;
    let moles = pressure.0 * volume.0 / (R_LITRE_PASCAL * vessel.temperature.0);
    if matches!(previous, Headspace::Swept { .. }) {
        vessel.deposit(SpeciesId::new("N2"), Moles(moles), Phase::Gas);
    } else {
        vessel.deposit(SpeciesId::new("N2"), Moles(moles * AIR_N2), Phase::Gas);
        vessel.deposit(SpeciesId::new("O2"), Moles(moles * AIR_O2), Phase::Gas);
        vessel.deposit(SpeciesId::new("CO2"), Moles(moles * AIR_CO2), Phase::Gas);
    }
    Moles(moles)
}

/// UNIFAC group decompositions for the partitioning solutes and the two
/// curated layer solvents. A solute earns partitioning by entering this
/// table; everything else travels entirely with the water it is
/// dissolved in, which is exactly right for ions.
/// Whether a dissolved species carries a charge.
///
/// The line between "outside the method" and "outside the model" for a
/// partition column: a column separates by how a NEUTRAL solute divides
/// between two phases, so an ion is genuinely outside the method however
/// good the parameters get — it wants ion exchange. A neutral solute with
/// no curated decomposition is merely unparameterised, and a real column
/// would separate it.
fn is_ionic(species: &SpeciesId) -> bool {
    crate::stoich::parse_formula(&species.0)
        .map(|f| f.charge != 0.0)
        .unwrap_or(false)
}

pub(crate) fn partition_groups(
    species: &SpeciesId,
) -> Option<kerotakis_thermo::unifac::GroupDecomposition> {
    let mut g = kerotakis_thermo::unifac::GroupDecomposition::new();
    match species.0.as_str() {
        "ethanol" => {
            g.insert(1, 1); // CH3
            g.insert(2, 1); // CH2
            g.insert(14, 1); // OH
        }
        "methanol" => {
            g.insert(15, 1); // Dedicated CH3OH subgroup in the approved table.
        }
        "propanone" => {
            g.insert(1, 1); // CH3
            g.insert(18, 1); // CH3CO — the ketone carries its own methyl
        }
        // Neutral acetic acid only. Acetate and H+ are ions and have no
        // decomposition: a weak acid partitions as its neutral form, so
        // how much is extractable is set by the speciation (the pH) of the
        // aqueous phase, and the conjugate base stays behind.
        "CH3COOH" => {
            g.insert(1, 1); // CH3
            g.insert(42, 1); // COOH
        }
        "ethyl_acetate" => {
            g.insert(1, 1); // CH3 of the ethyl
            g.insert(2, 1); // CH2
            g.insert(21, 1); // CH3COO — the ester carries its acyl methyl
        }
        "isopropanol" => {
            g.insert(1, 2); // CH3
            g.insert(3, 1); // CH
            g.insert(14, 1); // OH
        }
        "tert_butanol" => {
            g.insert(1, 3); // CH3
            g.insert(4, 1); // C
            g.insert(14, 1); // OH
        }
        "naphthalene" => {
            g.insert(9, 8); // ACH
            g.insert(10, 2); // AC, the two ring-fusion carbons
        }
        _ => return None,
    }
    Some(g)
}

/// Column/paper use the existing mole-fraction gamma ratio, while extraction
/// converts that ratio to the concentration basis its balance consumes.
fn column_partition_k(
    solute: &SpeciesId,
    temperature: f64,
) -> Result<Option<f64>, kerotakis_thermo::unifac::UnifacError> {
    use kerotakis_thermo::unifac::UnifacError;
    let groups = partition_groups(solute);
    let curated = crate::instrument::curated_partition_k(&solute.0);
    if groups.is_none() && curated.is_none() {
        return Ok(None);
    }
    if !temperature.is_finite() || temperature <= 0.0 {
        return Err(UnifacError::InvalidTemperature {
            kelvin: temperature,
        });
    }
    let k = match groups {
        Some(groups) => {
            kerotakis_thermo::lle::try_infinite_dilution_gamma(
                &groups,
                &water_groups(),
                temperature,
            )? / kerotakis_thermo::lle::try_infinite_dilution_gamma(
                &groups,
                &hexane_groups(),
                temperature,
            )?
        }
        None => curated.expect("a reviewed coefficient was checked above").0,
    };
    if k.is_finite() && k > 0.0 {
        Ok(Some(k))
    } else {
        Err(UnifacError::NumericalRange { component: 0 })
    }
}

/// App-owned explanations stay as recipes; raw Rust errors remain structured
/// technical data. Component slots are one-based display indices.
fn partition_input_refusal(error: kerotakis_thermo::unifac::UnifacError) -> Phrase {
    use kerotakis_thermo::unifac::UnifacError as E;
    match error {
        E::MissingGroup { component, group_id } => Phrase::new("partition.unknown-group", "component {component} uses unknown molecular subgroup {group}", vec![("component".into(), Slot::number((component + 1).to_string())), ("group".into(), Slot::text(group_id.to_string()))]),
        E::InvalidGroupParameters { group_id } => Phrase::new("partition.invalid-group-data", "molecular subgroup {group} has invalid volume or surface data", vec![("group".into(), Slot::text(group_id.to_string()))]),
        E::InvalidDecomposition { component } => Phrase::new("partition.invalid-decomposition", "component {component} has no valid positive molecular group inventory", vec![("component".into(), Slot::number((component + 1).to_string()))]),
        E::InvalidTemperature { kelvin } => Phrase::new("partition.invalid-temperature", "{temperature} K is not a finite positive temperature", vec![("temperature".into(), Slot::number(format!("{kelvin:.2}")))]),
        E::InvalidComposition { component } => Phrase::new("partition.invalid-composition", "component {component} has a mole fraction outside the finite interval from zero to one", vec![("component".into(), Slot::number((component + 1).to_string()))]),
        E::CompositionNotNormalized { total } => Phrase::new("partition.composition-sum", "the mole fractions sum to {sum}, not one within numerical summation tolerance", vec![("sum".into(), Slot::number(format!("{total:.6}")))]),
        E::MissingInteraction(pair) => Phrase::new("partition.missing-interaction", "directional group interaction {interaction} is missing from the parameter set", vec![("interaction".into(), Slot::text(format!("a_{}_{}", pair.from_main_group, pair.to_main_group)))]),
        E::InvalidInteraction { from_main_group, to_main_group } => Phrase::new("partition.invalid-interaction", "directional group interaction {interaction} is not finite", vec![("interaction".into(), Slot::text(format!("a_{from_main_group}_{to_main_group}")))]),
        E::InteractionFactorRange { from_main_group, to_main_group } => Phrase::new("partition.interaction-range", "directional group interaction {interaction} has no representable finite positive Boltzmann factor at this temperature", vec![("interaction".into(), Slot::text(format!("a_{from_main_group}_{to_main_group}")))]),
        E::NumericalRange { component } => Phrase::new("partition.numerical-range", "the activity coefficient for component {component} cannot be represented as a finite positive value", vec![("component".into(), Slot::number((component + 1).to_string()))]),
    }
}

pub(crate) struct PartitionPrediction {
    pub k_organic_over_aqueous: f64,
    /// See [`crate::apparatus::PartitionCoefficient::pairs_l_per_mol`].
    pub pairs_l_per_mol: f64,
    pub model: &'static str,
    pub provenance: String,
}

pub(crate) fn liquid_partition_refusal(
    solute: &SpeciesId,
    temperature: f64,
    error: kerotakis_thermo::unifac::UnifacError,
) -> Phrase {
    Phrase::new(
        "not-modeled.liquid-partition-refused",
        "a finite liquid/liquid partition coefficient for {species} at {temperature} K is unavailable: {why}; no unsupported solute transfer is applied",
        vec![
            ("species".into(), Slot::term("species", species::lookup(solute).map(|s| s.name).unwrap_or(solute.0.as_str()))),
            ("temperature".into(), Slot::number(format!("{temperature:.2}"))),
            ("why".into(), Slot::phrase(partition_input_refusal(error))),
        ],
    )
}

/// A reviewed coefficient that does not reach the vessel's temperature.
pub(crate) fn coefficient_temperature_refusal(
    row: &crate::apparatus::PartitionCoefficient,
    temperature_k: f64,
) -> Phrase {
    Phrase::new(
        "not-modeled.distribution-coefficient-temperature",
        "the {species} {upper}/{lower} distribution coefficient is only reviewed at {reviewed} K (tolerance +/- {tolerance} K); this vessel is at {actual} K",
        vec![
            ("species".to_string(), Slot::text(row.solute)),
            ("upper".to_string(), Slot::text(row.organic_solvent)),
            ("lower".to_string(), Slot::text(row.aqueous_solvent)),
            ("reviewed".to_string(), Slot::number(format!("{:.2}", row.reference_temperature_k))),
            ("tolerance".to_string(), Slot::number(format!("{:.2}", row.temperature_tolerance_k))),
            ("actual".to_string(), Slot::number(format!("{temperature_k:.2}"))),
        ],
    )
}

/// Which reviewed authority, if any, gives `extract` a distribution
/// coefficient for `solute` between `organic_solvent` and water: an
/// empirical row of [`crate::apparatus::PARTITION_COEFFICIENTS`] or the
/// curated UNIFAC group model. `None` is the typed
/// `not-modeled.no-distribution-coefficient` refusal. This is the runtime
/// half of `docs/separation-coverage-20261109.json`.
pub fn extraction_partition_basis(
    solute: &SpeciesId,
    organic_solvent: &SpeciesId,
) -> Option<&'static str> {
    let water = SpeciesId::new("water");
    if crate::apparatus::partition_coefficient_row(solute, organic_solvent, &water).is_some() {
        return Some("empirical");
    }
    (solvent_groups(organic_solvent).is_some() && partition_groups(solute).is_some())
        .then_some("unifac-group-model")
}

/// A direction-safe coefficient shared by every liquid/liquid operation.
/// Empirical rows win where molecular group decomposition would be fiction;
/// otherwise UNIFAC computes the infinite-dilution coefficient from the
/// curated structure groups.
/// Every caller but `extract` reaches it through [`crate::layers`].
pub(crate) fn try_partition_k(
    solute: &SpeciesId,
    organic_solvent: &SpeciesId,
    aqueous_solvent: &SpeciesId,
    temperature_k: f64,
) -> Result<Option<PartitionPrediction>, kerotakis_thermo::unifac::UnifacError> {
    if let Some(row) = crate::apparatus::partition_coefficient(
        solute,
        organic_solvent,
        aqueous_solvent,
        temperature_k,
    ) {
        return Ok(Some(PartitionPrediction {
            k_organic_over_aqueous: row.k_at(temperature_k),
            pairs_l_per_mol: row.pairs_at(temperature_k),
            model: match (row.pairs_l_per_mol > 0.0, row.undissociated.is_some()) {
                (true, _) => "distribution of the undissociated molecule, single and in pairs",
                (false, true) => "constant distribution coefficient of the undissociated molecule",
                (false, false) => "constant dilute-solution distribution coefficient",
            },
            provenance: row.source.to_string(),
        }));
    }
    if aqueous_solvent.0 != "water" {
        return Ok(None);
    }
    let (Some(groups), Some(organic)) = (partition_groups(solute), solvent_groups(organic_solvent))
    else {
        return Ok(None);
    };
    let mole_fraction_ratio =
        kerotakis_thermo::lle::try_infinite_dilution_gamma(
            &groups,
            &water_groups(),
            temperature_k,
        )? / kerotakis_thermo::lle::try_infinite_dilution_gamma(&groups, &organic, temperature_k)?;
    // UNIFAC gives an infinite-dilution mole-fraction ratio. The extraction
    // operator consumes a concentration ratio, so convert with the pure
    // solvent molar concentrations. This makes the volume formula exactly
    // agree with the existing equal-activity mole-balance formula.
    let Some(water_molar_volume) =
        species::lookup(aqueous_solvent).and_then(|s| s.molar_volume_l_per_mol())
    else {
        return Ok(None);
    };
    let Some(organic_molar_volume) =
        species::lookup(organic_solvent).and_then(|s| s.molar_volume_l_per_mol())
    else {
        return Ok(None);
    };
    let k = mole_fraction_ratio * water_molar_volume / organic_molar_volume;
    if !k.is_finite() || k <= 0.0 {
        return Err(kerotakis_thermo::unifac::UnifacError::NumericalRange { component: 0 });
    }
    Ok(Some(PartitionPrediction {
        k_organic_over_aqueous: k,
        pairs_l_per_mol: 0.0,
        model: "UNIFAC infinite-dilution activity-coefficient ratio converted from mole-fraction to concentration basis with solvent molar volumes",
        provenance: "Fredenslund, Jones & Prausnitz, AIChE Journal 21(6), 1086-1099 (1975); curated solvent and solute group decompositions"
            .to_string(),
    }))
}

pub(crate) fn water_groups() -> kerotakis_thermo::unifac::GroupDecomposition {
    let mut g = kerotakis_thermo::unifac::GroupDecomposition::new();
    g.insert(16, 1);
    g
}

/// Whether a solute is known to pass from water into some other liquid: the
/// ones a missing coefficient says something about.
pub(crate) fn known_to_cross(solute: &SpeciesId) -> bool {
    partition_groups(solute).is_some()
        || crate::apparatus::PARTITION_COEFFICIENTS
            .iter()
            .any(|row| row.solute == solute.0)
}

/// The groups of an organic solvent whose layer lies beside water, for the
/// solvents the approved table can spell.
fn solvent_groups(solvent: &SpeciesId) -> Option<kerotakis_thermo::unifac::GroupDecomposition> {
    let mut g = kerotakis_thermo::unifac::GroupDecomposition::new();
    let (methyl, methylene) = match solvent.0.as_str() {
        "hexane" => return Some(hexane_groups()),
        "pentane" => (2, 3),
        "heptane" => (2, 5),
        "octane" => (2, 6),
        "dodecane" => (2, 10),
        "hexadecane" => (2, 14),
        "cyclohexane" => (0, 6),
        "benzene" => {
            g.insert(9, 6); // ACH
            return Some(g);
        }
        _ => return None,
    };
    if methyl > 0 {
        g.insert(1, methyl);
    }
    g.insert(2, methylene);
    Some(g)
}

pub(crate) fn hexane_groups() -> kerotakis_thermo::unifac::GroupDecomposition {
    let mut g = kerotakis_thermo::unifac::GroupDecomposition::new();
    g.insert(1, 2);
    g.insert(2, 4);
    g
}

/// First acid dissociation constant of carbonic acid,
/// pK1(T) = 3404.71/T − 14.8435 + 0.032786 T (6.352 at 25 °C): Harned &
/// Davis, J. Am. Chem. Soc. 65 (1943) 2030-2037, doi:10.1021/ja01250a059.
/// Below it, H2CO3* (dissolved CO2) is the dominant form of dissolved
/// inorganic carbon.
pub(crate) fn carbonic_acid_pk1(temperature_k: f64) -> f64 {
    3404.71 / temperature_k - 14.8435 + 0.032786 * temperature_k
}

#[cfg(test)]
mod react_diagnostic_tests {
    use super::*;

    #[test]
    fn external_gas_parcels_preserve_signed_flux_and_boundary_ownership() {
        for (outward, inward) in [
            (3.0, 1.0),
            (1.0, 3.0),
            (1e-14, 0.0),
            (0.0, 1e-14),
            (1.0, 1.0),
        ] {
            let retained = Event::GasContained {
                vessel: VesselId(0),
                species: SpeciesId::new("CO2"),
                moles: Moles(4.0),
            };
            let other_vessel = Event::GasEvolved {
                vessel: VesselId(1),
                species: SpeciesId::new("CO2"),
                moles: Moles(5.0),
            };
            let other_gas = Event::GasEvolved {
                vessel: VesselId(0),
                species: SpeciesId::new("O2"),
                moles: Moles(6.0),
            };
            let mut events = vec![
                Event::GasEvolved {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(outward / 2.0),
                },
                retained.clone(),
                other_vessel.clone(),
                other_gas.clone(),
                Event::GasAbsorbed {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(inward),
                },
                Event::GasEvolved {
                    vessel: VesselId(0),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(outward / 2.0),
                },
            ];
            coalesce_external_gas_crossings(&mut events);
            let mut expected = vec![retained, other_vessel, other_gas];
            let net = outward - inward;
            if net != 0.0 {
                expected.insert(
                    0,
                    if net < 0.0 {
                        Event::GasAbsorbed {
                            vessel: VesselId(0),
                            species: SpeciesId::new("CO2"),
                            moles: Moles(-net),
                        }
                    } else {
                        Event::GasEvolved {
                            vessel: VesselId(0),
                            species: SpeciesId::new("CO2"),
                            moles: Moles(net),
                        }
                    },
                );
            }
            assert_eq!(events, expected);
            coalesce_external_gas_crossings(&mut events);
            assert_eq!(events, expected, "publication must be idempotent");
        }
    }

    #[test]
    fn react_diagnostic_refusal_and_nonfinite_are_single_model_boundaries() {
        let reaction = &crate::curated::ORG_REACTIONS[0];
        let model = crate::family::OutcomeModel::Equilibrium {
            log_k: 0.6,
            source: "test".into(),
        };
        for result in [
            Err(Phrase::bare("not-modeled.test-only", "unavailable model")),
            Ok(f64::NAN),
            Ok(f64::INFINITY),
            Ok(f64::NEG_INFINITY),
        ] {
            let mut events = Vec::new();
            assert!(curated_reaction_extent(
                result,
                &model,
                reaction,
                VesselId(0),
                true,
                &mut events
            )
            .is_none());
            assert!(matches!(
                events.as_slice(),
                [Event::NotYetModeled {
                    cause: crate::ops::NotModelledCause::ModelBoundary,
                    ..
                }]
            ));
        }
    }

    #[test]
    fn react_diagnostic_zero_and_small_signed_extents_preserve_numerical_threshold() {
        let reaction = &crate::curated::ORG_REACTIONS[0];
        let model = crate::family::OutcomeModel::Equilibrium {
            log_k: 0.6,
            source: "test".into(),
        };
        for extent in [0.0, 1e-13, -1e-13, 1e-12, -1e-12] {
            let mut events = Vec::new();
            assert!(curated_reaction_extent(
                Ok(extent),
                &model,
                reaction,
                VesselId(0),
                true,
                &mut events
            )
            .is_none());
            assert!(
                matches!(events.as_slice(), [Event::OrgReacted { extent: Moles(0.0), boundary, .. }] if !boundary.is_empty())
            );
        }
        for extent in [-1e-11, 1e-11] {
            let mut events = Vec::new();
            assert_eq!(
                curated_reaction_extent(
                    Ok(extent),
                    &model,
                    reaction,
                    VesselId(0),
                    true,
                    &mut events
                ),
                Some(extent)
            );
            assert!(events.is_empty());
        }
    }
}
