//! The bench: a set of vessels, the operator log, and the step loop
//! (operator → L0 → apply → re-equilibrate → events).

use serde::{Deserialize, Serialize};

use crate::authority::SpillDestination;
use crate::combustion;
use crate::instrument::InstrumentContract;
use crate::material::{self, MaterialRole};
use crate::ops::{
    CentrifugeSeparation, DiscardedPortion, ElutedPeak, Event, ExtractionSplit, Instrument,
    LogEntry, MaterialComponentAdded, Operator,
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
use crate::units::{Joules, Kelvin, Liters, Moles};
use crate::vessel::{
    Headspace, MaterialLot, MaterialObject, MaterialObjectState, ObjectComponent, ThermalMode,
    UnresolvedMaterialPortion, Vessel, VesselId,
};
use crate::wait_course::{ReleasedHeat, Timed};

mod add_material;
mod coalesce;
mod cool;
mod electrolyse;
mod extract;
mod gas;
mod helpers;
mod inventory;
mod measure;
mod mechanical;
mod physical;
mod prepared;
mod react;
mod separation;
mod spill;
mod titrate;
mod transaction;
mod transfer;

use crate::gas_boundary::vent_headspace;
use coalesce::{coalesce_external_gas_crossings, coalesce_heat_passes, net_dissolving};
use helpers::{
    electrolysed_run, impact_threshold_ns, is_ionic, material_amount_to_moles, op_touches,
    require_electrolysis_water, stir_bar_tip_speed_m_s, trap_boundary_gas,
};
use prepared::{
    advance_vessel_time, brown_dry_lemon_mark, freezing_boundary_binds, precipitate_declared_soap,
    recognize_lemon_paper_mark,
};
use spill::SpillKind;
use titrate::{liquid_colour_word_of, GEL_VISIBLY_FIRMER};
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
        let checkpoint = transaction::Checkpoint::capture(self);
        let result = self.step_with_inner(op.clone(), solver, screen, &checkpoint.vessels);
        let result = checkpoint.finish(self, op, result);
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
        original: &[Vessel],
    ) -> Result<(Vec<Event>, ApplyDisposition), BenchError> {
        if let Operator::Titrate { .. } = &op {
            return self
                .titrate_loop(op, solver, screen)
                .map(|events| (events, ApplyDisposition::Reequilibrate));
        }
        // A wait advances every clock, but is not a direct dose or contact.
        // Keep the distinction for observers that only see direct operators.
        let direct = op_touches(&op);
        let before = |id| original.iter().find(|v| v.id == id);
        let all;
        let (touched, local_before): (&[VesselId], Vec<_>) = if matches!(op, Operator::Wait { .. })
        {
            all = original.iter().map(|v| v.id).collect::<Vec<_>>();
            (&all, original.iter().map(|v| (v.id, v)).collect())
        } else {
            (
                &direct,
                direct
                    .iter()
                    .filter_map(|&id| before(id).map(|v| (id, v)))
                    .collect(),
            )
        };
        let dose_before = if matches!(
            &op,
            Operator::Add { .. }
                | Operator::AddSolution { .. }
                | Operator::AddMaterial { .. }
                | Operator::Dilute { .. }
        ) {
            local_before.as_slice()
        } else {
            &[]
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
                let snap_a = before(*a).ok_or(BenchError::NoSuchVessel(*a))?;
                let snap_b = before(*b).ok_or(BenchError::NoSuchVessel(*b))?;
                Some((*into, snap_a, *fraction_a, snap_b, *fraction_b))
            }
            _ => None,
        };
        let curdling_before = direct
            .iter()
            .copied()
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
        let gel_before = direct
            .iter()
            .copied()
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
        let seen_before = local_before
            .iter()
            .map(|&(id, vessel)| (id, liquid_colour_word_of(vessel)))
            .collect::<Vec<_>>();
        let named_before = local_before
            .iter()
            .filter_map(|&(id, v)| crate::appearance::seen_liquid_word(v).map(|word| (id, word)))
            .collect::<Vec<_>>();
        let swelling_before = direct
            .iter()
            .copied()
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
        let glow_before = direct
            .iter()
            .copied()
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
        let cool_start = match &op {
            Operator::Cool { vessel, .. } => Some((*vessel, self.vessel(*vessel)?.temperature)),
            _ => None,
        };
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
        // Where each vessel stands before the clocks run.
        let began: Vec<(VesselId, f64)> = (self.vessels.iter())
            .map(|v| (v.id, v.temperature.0))
            .collect();
        let mut events = self.apply(&op, &direct, solver, screen, &mut disposition)?;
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
            for &id in touched {
                let mut local = Vec::new();
                if let Ok(vessel) = self.vessel_mut(id) {
                    crate::electrochem::ambient_step(vessel, phase, &mut local);
                }
                events.extend(local);
            }
        }
        self.dissolve_lumps(&op, &began, solver, &mut events);
        self.validate_numeric_state()?;
        if matches!(&op, Operator::Wait { seconds } if *seconds > 0.0) {
            for vessel in &self.vessels {
                events.extend(solver.time_boundaries(vessel));
            }
        }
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
                start.heat_kept = vessel.metal_heat_kept.map_or_else(
                    || crate::clock::heat_share_kept(vessel, *seconds),
                    |(kept, _)| kept,
                );
            }
            let heat_kept = start.heat_kept;
            // A dose of heat stands on the thermometer before anything in the
            // vessel has answered it. It came in while that happened, so what
            // the vessel began at is the temperature before the dose.
            let began = heat_start
                .filter(|(heated, ..)| *heated == id)
                .map_or(vessel.temperature, |(_, before, _)| before)
                .0;
            let waits = matches!(op, Operator::Wait { .. });
            let surface = crate::gas_boundary::surface_parcels(vessel);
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
            if let Some((mix_into, snap_a, frac_a, snap_b, frac_b)) = mix_sources {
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
            vessel.metal_heat_kept = None;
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
            if matches!(op, Operator::Cool { vessel, .. } if vessel == id) {
                self.draw_remaining_cold(id, solver, &mut events);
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
            // The gas that left went through the liquid and took vapour along.
            let gas = crate::gas_boundary::bubbled_through(&events, id, waits, surface);
            if gas > 0.0 {
                let before = vessel.temperature;
                let made: Vec<SpeciesId> = events
                    .iter()
                    .filter_map(Event::left_as_gas)
                    .filter(|(owner, ..)| *owner == id)
                    .map(|(_, species, _)| species)
                    .collect();
                let left = crate::gas_boundary::carry_vapour(
                    vessel,
                    gas,
                    heat_kept,
                    began,
                    &made,
                    &mut events,
                );
                if !left.is_empty() {
                    for (species, moles) in left {
                        events.push(Event::VapourCarried {
                            vessel: id,
                            species,
                            moles: Moles(moles),
                            path: crate::ops::VapourPath::Bubbles,
                        });
                    }
                    // An earlier announcement of the step is brought up to
                    // where the vessel ends; without one, this is the change.
                    let told = events.iter().any(
                        |e| matches!(e, Event::TemperatureChanged { vessel, .. } if *vessel == id),
                    );
                    // As much as a thermometer in tenths shows.
                    if !told && before.0 - vessel.temperature.0 >= 0.1 {
                        events.push(Event::TemperatureChanged {
                            vessel: id,
                            from: before,
                            to: vessel.temperature,
                        });
                    }
                    // No second solve: it would be a second round of
                    // chemistry. The next step settles what is dissolved
                    // in the water that is left, a few millionths of it.
                }
            }
            Self::dry_in_the_room(vessel, heat_kept, solver, &mut events);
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

        // The initial cooling debit precedes freezing and crystallisation.
        // Match heating's final-inventory convention after all solvers finish.
        // A reaction that warms the vessel produces a negative sensible debit.
        if let Some((id, start)) = cool_start {
            if let Some(Event::EnergyTransferred { sensible_j, wall_capacity_j_per_k, .. }) = events.iter_mut().find(|e|
                matches!(e, Event::EnergyTransferred { vessel, heating: false, .. } if *vessel == id))
            {
                let v = self.vessel(id)?;
                *sensible_j = v.energy_between(v.temperature.0, start.0);
                *wall_capacity_j_per_k = v.reported_wall_capacity();
            }
        }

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
            let (sensible, final_temperature, wall) = self
                .vessel(heated)
                .map(|v| {
                    (
                        v.energy_between(temperature_before.0, v.temperature.0),
                        v.temperature,
                        v.reported_wall_capacity(),
                    )
                })
                .unwrap_or((0.0, temperature_before, None));
            let _ = enthalpy_before;
            if let Some(Event::EnergyTransferred {
                sensible_j,
                wall_capacity_j_per_k,
                ..
            }) = events.iter_mut().find(|event| {
                matches!(event, Event::EnergyTransferred { vessel, heating: true, .. }
                        if *vessel == heated)
            }) {
                *sensible_j = sensible;
                *wall_capacity_j_per_k = wall;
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

        for &(_, before) in &local_before {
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

        crate::apparatus_geometry::update_luminol_acid_quench_from(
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
            let (gas, timed, after) = gas_made_this_step(&events, id);
            let Ok(vessel) = self.vessel_mut(id) else {
                continue;
            };
            // A transfer can deliver intact films without making any gas.
            // Report one final reading, even if mixing also caused a reaction.
            // An unchanged head on a later `look` still produces no event.
            let prior = local_before.iter().find(|(prior, _)| *prior == id);
            let prior_gas = prior.map_or(0.0, |(_, v)| v.foam.trapped_gas_liters);
            let received = matches!(&op, Operator::Decant { .. } | Operator::Mix { .. })
                && vessel.foam.trapped_gas_liters > prior_gas;
            if gas <= 0.0 && foam_seconds <= 0.0 && !received {
                continue;
            }
            // Wait for the solver's gas reports before choosing the source.
            // A gas-producing stir gets no second dose of mechanical air.
            let foam =
                if gas <= 0.0 && matches!(&op, Operator::Stir { vessel, .. } if *vessel == id) {
                    crate::foam::advance_stir(vessel, foam_seconds)
                } else {
                    crate::foam::advance_sources(vessel, foam_seconds, timed, gas - timed)
                };
            let Some(foam) = foam else {
                continue;
            };
            if foam.volume_liters >= 1e-6 || vessel.foam.peak_volume_liters > 0.0 {
                let at = after.map(|index| index + 1).unwrap_or(events.len());
                let before = prior.map_or(0.0, |(_, v)| v.foam.volume_liters);
                let subsiding = before > foam.volume_liters;
                foam_events.push((
                    at,
                    Event::FoamChanged {
                        vessel: id,
                        trapped_gas_liters: foam.trapped_gas_liters,
                        volume_liters: foam.volume_liters,
                        subsiding,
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

        // Crystals that melt over several passes melted once.
        for event in std::mem::take(&mut events) {
            let melted = matches!(event, Event::MeltedInOwnWater { .. });
            let again = |told: &mut Event| crate::clock::adds_up(told, &event);
            if !(melted && events.iter_mut().any(again)) {
                events.push(event);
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
            // Nor was a melting solid as hot as if it had not melted, or a
            // setting one as cold. A temperature that the step goes back from
            // was only the heat on its way; one that a reaction goes on from,
            // as iron and sulfur do once lit, was real.
            let warming = match op {
                Operator::Heat { .. } => Some(true),
                Operator::Cool { .. } => Some(false),
                _ => None,
            };
            if let Some(warming) = warming {
                let mut told: Option<usize> = None;
                let mut i = 0;
                while i < events.len() {
                    let step = match &events[i] {
                        Event::TemperatureChanged { vessel, from, to } if *vessel == id => {
                            Some((from.0, *to))
                        }
                        _ => None,
                    };
                    if let Some((from, to)) = step {
                        let goes_back = (to.0 < from) == warming;
                        if let (Some(before), true) = (told, goes_back) {
                            if let Event::TemperatureChanged { to: end, .. } = &mut events[before] {
                                *end = to;
                            }
                            events.remove(i);
                            continue;
                        }
                        told = Some(i);
                    }
                    i += 1;
                }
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
                let initial = before(*vessel).ok_or(BenchError::NoSuchVessel(*vessel))?;
                disposition =
                    physical::withdraw_spark(self.vessel_mut(*vessel)?, initial, &mut events);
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
                if disposition == ApplyDisposition::Unchanged {
                    // Checkpoint::finish restores the whole bench and records
                    // just the observations that survived the trial.
                    return Ok((events, disposition));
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

        crate::apparatus_geometry::after_step_from(
            &mut self.vessels,
            &op,
            &local_before,
            &mut events,
        );
        crate::paper::after_step_from(&mut self.vessels, &op, &local_before);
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
        began: &[(VesselId, f64)],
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
            let mut step = Timed {
                seconds,
                tip_speed_m_s: tip_speed,
                began_k: began
                    .iter()
                    .find(|(id, _)| *id == vessel.id)
                    .map_or(vessel.temperature.0, |(_, k)| *k),
                heat: ReleasedHeat::default(),
            };
            vessel.metal_heat_kept = None;
            match crate::mineral_rate::advance(vessel, &step, &mut settle) {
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
            let expose = |vessel: &mut Vessel, step: &Timed| {
                crate::potential_redox::expose_metals(vessel, step);
                crate::displacement::expose_metals(vessel, step);
                crate::amphoteric::expose_metals(vessel, step);
            };
            expose(vessel, &step);
            if let Some(heat) = Self::heat_of_attack(vessel, solver) {
                step.heat = heat;
                expose(vessel, &step);
            }
        }
    }

    /// The heat that dissolved oxidants release at metals in this step, by a
    /// trial solve of the step without it; none where it would not be felt.
    /// Only the solve knows it: what the ions do to each other can be most of
    /// it.
    fn heat_of_attack(vessel: &Vessel, solver: &mut dyn Equilibrator) -> Option<ReleasedHeat> {
        /// More than any couple of the shelf gives off, J per mole of oxidant.
        const AT_MOST: f64 = 6e5;
        let capacity = vessel.heat_capacity();
        // Alkali on aluminium knows its own.
        let reached: f64 = vessel
            .metal_reach
            .iter()
            .filter(|(oxidant, ..)| *oxidant != "OH-")
            .map(|(.., moles)| moles)
            .sum();
        if !matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
            || capacity <= 0.0
            || reached * AT_MOST < crate::wait_course::FELT_K * capacity
        {
            return None;
        }
        let mut trial = vessel.clone();
        trial.solution = None;
        trial.step_start = Some(crate::vessel::StepStart::capture(&trial));
        trial.zero_time_dose = false;
        trial.co2_film_boundary = matches!(trial.headspace, Headspace::Open);
        if !solver.applies(&trial) || solver.equilibrate(&mut trial).is_err() {
            return None;
        }
        let joules = (trial.temperature.0 - vessel.temperature.0) * capacity;
        (joules.abs() >= crate::wait_course::FELT_K * capacity)
            .then(|| ReleasedHeat::new(joules, &vessel.metal_reach))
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
        } else if candidate.fuel.0 == "sucrose"
            && v.thermal_state.sugar_ignition_barrier
            && crate::material::charring_catalyst_fraction(v).is_none()
        {
            Why::SugarBarrier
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
        // What boiled dry is no hotter than the flame when the solvers look at it.
        delivered -= self.hold_at_source_ceiling(id, ceiling, delivered, events);
        self.settle_what_boiled_dry(id, solver, events, 0);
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
            let said = events.len();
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
            self.settle_what_boiled_dry(id, solver, events, said);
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

    /// Water that boils away to the last drop leaves its salt, with all the
    /// heat that was not spent on the steam. By then the solvers of the pass
    /// have had their turn: they saw a solution. What the residue does with
    /// the heat (it loses crystal water, melts, falls apart) is asked now, or
    /// it would stand far above the temperature it cannot pass and drop back
    /// to it in the next step, with the burner on. `said` is where the events
    /// of the pass begin.
    fn settle_what_boiled_dry(
        &mut self,
        id: VesselId,
        solver: &mut dyn Equilibrator,
        events: &mut Vec<Event>,
        said: usize,
    ) {
        /// What dries can melt, and what melts can fall apart.
        const ROUNDS: usize = 4;
        let of_water = |event: &Event| {
            matches!(event, Event::StateChanged { vessel, species, from: Phase::Liquid, to: Phase::Gas, .. }
                if *vessel == id && species.0 == "water")
        };
        if !events[said..].iter().any(of_water) {
            return;
        }
        for _ in 0..ROUNDS {
            let Ok(vessel) = self.vessel_mut(id) else {
                return;
            };
            let wet = vessel.contents.iter().any(|p| {
                p.species.0 == "water"
                    && p.phase == Phase::Liquid
                    && p.moles.0 > crate::OBSERVABLE_MOLES
            }) && !crate::acid_nitrates::is_boiled_down(vessel);
            if wet || vessel.contents.is_empty() || !solver.applies(vessel) {
                return;
            }
            let as_dried = vessel.clone();
            let before = vessel.temperature;
            vessel.heat_input = Some(crate::vessel::HeatInput {
                contents: vessel.contents.clone(),
                temperature: before,
                delivered_j: 0.0,
            });
            vessel.step_start = Some(crate::vessel::StepStart::capture(vessel));
            let settled = solver.equilibrate_further(vessel);
            vessel.step_start = None;
            vessel.heat_input = None;
            vessel.refresh_pressure();
            let Ok(more) = settled else {
                *vessel = as_dried;
                return;
            };
            let moved = (vessel.temperature.0 - before.0).abs() > 1e-6;
            for event in more {
                if !(matches!(event, Event::NotYetModeled { .. }) && events.contains(&event)) {
                    events.push(event);
                }
            }
            if !moved {
                return;
            }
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

    /// The liquids of an open vessel dry for as long as the step stood it in the
    /// room, and what is dissolved settles in the water that is left. The second
    /// solve has no time to pass: the rates and the gases of the room had theirs.
    fn dry_in_the_room(
        vessel: &mut Vessel,
        heat_kept: f64,
        solver: &mut dyn Equilibrator,
        events: &mut Vec<Event>,
    ) {
        let airings = std::mem::take(&mut vessel.airings);
        let before = vessel.temperature;
        let id = vessel.id;
        let dried = crate::drying::dry_after_step(vessel, &airings, events);
        if dried == crate::drying::Dried::Nothing {
            return;
        }
        if dried == crate::drying::Dried::Stronger && solver.applies(vessel) {
            let mut start = crate::vessel::StepStart::capture(vessel);
            start.heat_kept = heat_kept;
            vessel.step_start = Some(start);
            vessel.zero_time_dose = true;
            vessel.co2_film_boundary = true;
            match solver.equilibrate(vessel) {
                Ok(mut more) => {
                    // What a solution reads is told as the step ends it.
                    let again = |told: &Event, now: &Event| match (told, now) {
                        (
                            Event::SolutionCharacterized { vessel: a, .. },
                            Event::SolutionCharacterized { vessel: b, .. },
                        ) => a == b,
                        (
                            Event::Supersaturated {
                                vessel: a,
                                species: one,
                                ..
                            },
                            Event::Supersaturated {
                                vessel: b,
                                species: two,
                                ..
                            },
                        ) => a == b && one == two,
                        _ => false,
                    };
                    events.retain(|told| !more.iter().any(|now| again(told, now)));
                    more.retain(|event| {
                        !matches!(event, Event::TemperatureChanged { vessel, .. } if *vessel == id)
                    });
                    // Settling a solution again shifts its acid by rounding.
                    more.retain(|event| {
                        !matches!(event, Event::Neutralised { .. }) || event.is_observable()
                    });
                    // A crystal that goes on growing is told once.
                    for event in more {
                        if !events
                            .iter_mut()
                            .any(|told| *told == event || crate::clock::adds_up(told, &event))
                        {
                            events.push(event);
                        }
                    }
                }
                Err(e) => events.push(Event::SolverFailed {
                    reason: e.owned_reason().cloned().map(Box::new),
                    vessel: id,
                    solver: solver.name().to_string(),
                    detail: e.to_string(),
                }),
            }
            vessel.step_start = None;
            vessel.zero_time_dose = false;
            vessel.co2_film_boundary = false;
            vessel.refresh_pressure();
        }
        // The last word on the temperature is where the vessel ends; without
        // one, a change is told that a thermometer in tenths shows.
        let last = events.iter_mut().rev().find_map(|event| match event {
            Event::TemperatureChanged { vessel, to, .. } if *vessel == id => Some(to),
            _ => None,
        });
        if let Some(to) = last {
            *to = vessel.temperature;
        } else if (before.0 - vessel.temperature.0).abs() >= 0.1 {
            events.push(Event::TemperatureChanged {
                vessel: id,
                from: before,
                to: vessel.temperature,
            });
        }
    }

    fn vent_if_burst(&mut self, id: VesselId, events: &mut Vec<Event>) -> bool {
        self.vessel_mut(id)
            .is_ok_and(|vessel| crate::gas_boundary::vent_if_burst(vessel, events))
    }

    fn apply(
        &mut self,
        op: &Operator,
        direct: &[VesselId],
        solver: &mut dyn Equilibrator,
        screen: &dyn SafetyScreen,
        disposition: &mut ApplyDisposition,
    ) -> Result<Vec<Event>, BenchError> {
        let mut events = Vec::new();
        for vessel in &mut self.vessels {
            vessel.thermal_state.hot_contact = None;
        }
        if !matches!(op, Operator::Impact { .. } | Operator::RemoveVessel { .. }) {
            if let Some(vessel) = direct.iter().copied().find(|id| self.is_broken(*id)) {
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
            Operator::CalibrateWall {
                vessel,
                joules_per_k,
            } => {
                if joules_per_k.is_some_and(|c| !crate::vessel::valid_wall_capacity(c)) {
                    return Err(BenchError::NonPositiveAmount);
                }
                let v = self.vessel_mut(*vessel)?;
                if !v.is_empty() {
                    return Err(BenchError::VesselNotEmpty(*vessel));
                }
                let capacity = joules_per_k.unwrap_or_else(|| {
                    // Prefer a material-specific wall over a generic glass estimate.
                    let nominal = crate::vessel::wall_heat_capacity(&v.label);
                    if nominal > 0.0 {
                        nominal
                    } else {
                        crate::clock::wall_heat_capacity_j_per_k(&v.label)
                    }
                });
                v.calibrated_wall_j_per_k = Some(capacity);
                events.push(Event::WallCalibrated {
                    vessel: *vessel,
                    joules_per_k: capacity,
                });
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
            Operator::Add { .. } => {
                return self.apply_add(op, screen, disposition);
            }
            Operator::AddSolution { .. } => {
                return self.apply_add_solution(op, screen, disposition);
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
            Operator::AddMaterial { .. } => {
                return self.apply_add_material(op, screen, disposition);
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
                        wall_capacity_j_per_k: None,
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
            Operator::Cool { .. } => {
                return self.apply_cool(op);
            }
            Operator::Stir { .. } => {
                return self.apply_stir(op);
            }
            Operator::Seal { .. }
            | Operator::SetClosure { .. }
            | Operator::TransferGas { .. }
            | Operator::Regulate { .. }
            | Operator::Sweep { .. }
            | Operator::Open { .. } => {
                return self.apply_gas_boundary(op);
            }
            Operator::Discard { .. } => {
                return self.apply_discard(op, screen, disposition);
            }
            Operator::Spill { .. } | Operator::Impact { .. } | Operator::RecoverSpill { .. } => {
                return self.apply_spill_ops(op, screen, disposition);
            }
            Operator::Decant { .. } => {
                return self.apply_decant(op, screen, disposition);
            }
            Operator::Mix { .. } => {
                return self.apply_mix(op, screen, disposition);
            }
            Operator::Filter { .. } => {
                return self.apply_filter(op, screen, disposition);
            }
            Operator::Magnet { .. } | Operator::Ignite { .. } => {
                return self.apply_magnet_and_ignite(op, disposition);
            }
            Operator::Evaporate { .. } => {
                return self.apply_evaporate(op, disposition);
            }
            Operator::Distil { .. } => {
                return self.apply_distil(op, disposition);
            }
            Operator::Drain { .. } => {
                return self.apply_drain(op, disposition);
            }
            Operator::Extract { .. } => {
                return self.apply_extract(op, screen, disposition);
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
                    other => measure::measure_other_instrument(vessel, v, other, &mut events),
                }
            }
            Operator::Electrolyse { .. } => {
                return self.apply_electrolyse(op);
            }
            Operator::Cell { .. } | Operator::Voltmeter { .. } | Operator::Grind { .. } => {
                return self.apply_cell_and_grind(op);
            }
            Operator::Centrifuge { .. } => {
                return self.apply_centrifuge(op);
            }
            Operator::Irradiate { .. }
            | Operator::Particles { .. }
            | Operator::Smell { .. }
            | Operator::Taste { .. }
            | Operator::Feel { .. }
            | Operator::SkimFoam { .. }
            | Operator::WipeSurface { .. } => {
                return self.apply_physical_and_sensory(op);
            }
            Operator::DipInWater { .. } => {
                return self.apply_dip_in_water(op);
            }
            Operator::BurnSpoon { .. } => {
                return self.apply_physical_and_sensory(op);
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
            Operator::React { .. } => {
                return self.apply_react(op, disposition);
            }
            Operator::Dilute { .. } => {
                return self.apply_dilute(op);
            }
            Operator::Transport { .. } => {
                return self.apply_transport(op, solver, disposition);
            }
            Operator::Titrate { .. } => {
                unreachable!("titrate is handled by titrate_loop in step_with")
            }
        }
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
/// Reconcile the two reports by species. A vent can repeat a kinetic
/// report, so keep the larger amount of each gas. Never let a CO₂ vent
/// hide simultaneously produced O₂. Without parcel IDs the unmatched
/// portion of a same-species release remains a conservative estimate.
///
/// Returns total moles, timed moles and the last reporting index, so
/// the foam can be told beside its own cause. A lesson like
/// `elephant-toothpaste-catalyst-dose` is a two-vessel fair comparison,
/// and a `wait` touches both: appending every vessel's foam after every
/// vessel's chemistry groups the transcript by event kind instead of by
/// vessel, which is the wrong axis for the one thing that lesson exists to
/// let a learner do. The gas line, then what the gas did.
fn gas_made_this_step(events: &[Event], vessel: VesselId) -> (f64, f64, Option<usize>) {
    let mut timed = 0.0;
    let mut amounts = std::collections::BTreeMap::<&SpeciesId, (f64, f64)>::new();
    let mut last = None;
    for (index, event) in events.iter().enumerate() {
        match event {
            Event::GasProduced {
                vessel: id,
                moles,
                species,
                rate_moles_per_second,
                ..
            } if *id == vessel => {
                amounts.entry(species).or_default().0 += moles.0;
                if *rate_moles_per_second > 0.0 {
                    timed += moles.0;
                }
                last = Some(index);
            }
            Event::GasEvolved {
                vessel: id,
                species,
                moles,
            }
            | Event::GasContained {
                vessel: id,
                species,
                moles,
            } if *id == vessel => {
                amounts.entry(species).or_default().1 += moles.0;
                last = Some(index);
            }
            _ => {}
        }
    }
    let total = amounts
        .values()
        .map(|&(made, reported)| made.max(reported))
        .sum();
    (total, timed, last)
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

/// Column/paper use the existing mole-fraction gamma ratio, while extraction
/// converts that ratio to the concentration basis its balance consumes.
/// How many times a heat dose may be offered before the bench gives up.
///
/// Each pass costs one solver call, and a dose that decomposes a solid
/// completely needs a handful. The cap is not a physical statement; it is
/// there so a solver that neither warms nor consumes cannot spin, and when
/// it is reached the event says so rather than pretending the dose ran out.
const HEAT_DELIVERY_PASSES: u32 = 32;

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
        "propan_1_ol" => {
            g.insert(1, 1); // CH3
            g.insert(2, 2); // CH2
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
        Some(groups) => activity_ratio(solute, &groups, &hexane_groups(), temperature)?,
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
    let mole_fraction_ratio = activity_ratio(solute, &groups, &organic, temperature_k)?;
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
    let groups_from = "Fredenslund, Jones & Prausnitz, AIChE Journal 21(6), 1086-1099 (1975); curated solvent and solute group decompositions";
    let (model, provenance) = if crate::thin_solution::is_measured(&solute.0) {
        (
            "UNIFAC infinite-dilution activity-coefficient ratio, corrected to the coefficients measured in water and in an alkane, converted from mole-fraction to concentration basis with solvent molar volumes",
            format!("{groups_from}; corrected by Henry's constants, data/solutions/thin-solutions-v1.toml"),
        )
    } else {
        (
            "UNIFAC infinite-dilution activity-coefficient ratio converted from mole-fraction to concentration basis with solvent molar volumes",
            groups_from.to_string(),
        )
    };
    Ok(Some(PartitionPrediction {
        k_organic_over_aqueous: k,
        pairs_l_per_mol: 0.0,
        model,
        provenance,
    }))
}

/// How many times more active than by its groups a little of `solute` is,
/// measured, in much water and in much of an alkane ([`crate::thin_solution`]).
/// One where nothing was measured.
pub fn measured_dilution_factors(solute: &SpeciesId, temperature_k: f64) -> (f64, f64) {
    partition_groups(solute).map_or((1.0, 1.0), |groups| {
        (
            crate::thin_solution::measured_over_modelled(&solute.0, temperature_k),
            crate::thin_solution::measured_over_modelled_in_alkane(&solute.0, &groups),
        )
    })
}

/// `γ∞(water) / γ∞(organic)` of a solute: UNIFAC's, corrected to the
/// measurements in water and, for an alkane, in the solvent.
fn activity_ratio(
    solute: &SpeciesId,
    groups: &kerotakis_thermo::unifac::GroupDecomposition,
    organic: &kerotakis_thermo::unifac::GroupDecomposition,
    temperature_k: f64,
) -> Result<f64, kerotakis_thermo::unifac::UnifacError> {
    use kerotakis_thermo::lle::try_infinite_dilution_gamma;
    let ratio = try_infinite_dilution_gamma(groups, &water_groups(), temperature_k)?
        / try_infinite_dilution_gamma(groups, organic, temperature_k)?;
    let (in_water, in_alkane) = measured_dilution_factors(solute, temperature_k);
    // Subgroups 1 to 4 are CH3, CH2, CH and C.
    let alkane = organic.keys().all(|group| *group <= 4);
    Ok(ratio * in_water / if alkane { in_alkane } else { 1.0 })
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
use react::curated_reaction_extent;

#[cfg(test)]
mod tests;
