//! The solver router and the L0 safety screen traits, with the v0
//! implementations: a physical mixing equilibrator (mass + energy balance,
//! no chemistry) and a permissive safety screen.
//!
//! The real L2/L2g/L3 engines plug in behind `Equilibrator`; the real
//! reactive-group matrix plugs in behind `SafetyScreen` (PLAN.md, P1/P2).

use crate::i18n::Locale;
use crate::ops::Event;
use crate::phrase::{Phrase, Slot};
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{ThermalMode, Vessel};

// ── ARCH-010: structured capability/validity reports ───────────────

/// Why a solver does or does not apply to a given vessel state.
#[derive(Debug, Clone)]
pub enum Applicability {
    /// The solver can handle this vessel state.
    Applicable,
    /// The solver cannot handle this state and explains why.
    NotApplicable { reason: String },
    /// The solver can handle it partially (some species/phases covered).
    Partial {
        covered: Vec<String>,
        uncovered: Vec<String>,
    },
}

impl Applicability {
    pub fn is_applicable(&self) -> bool {
        matches!(
            self,
            Applicability::Applicable | Applicability::Partial { .. }
        )
    }

    pub fn is_fully_applicable(&self) -> bool {
        matches!(self, Applicability::Applicable)
    }
}

/// A structured report of what a solver can do with a given vessel.
#[derive(Debug, Clone)]
pub struct CapabilityReport {
    pub solver: &'static str,
    pub applicability: Applicability,
    /// Whether this solver claims to handle chemistry (not just physics).
    pub is_chemistry: bool,
    /// Optional validity bounds on the result.
    pub validity: Option<ValidityBounds>,
}

/// Bounds within which the solver's result is expected to be valid.
#[derive(Debug, Clone)]
pub struct ValidityBounds {
    pub temperature_range: Option<(f64, f64)>,
    pub pressure_range: Option<(f64, f64)>,
    pub ionic_strength_max: Option<f64>,
}

#[derive(Debug, thiserror::Error)]
pub enum SolveError {
    #[error("{solver} could not solve this state: {detail}")]
    NotConverged {
        solver: String,
        detail: String,
        /// Source-owned learner reason; raw native detail and Display stay intact.
        reason: Option<Box<crate::phrase::Phrase>>,
    },
}

impl SolveError {
    /// The typed reason attached by the rejecting source owner, if available.
    /// Native/vendor text is never parsed to manufacture one.
    pub fn owned_reason(&self) -> Option<&crate::phrase::Phrase> {
        match self {
            Self::NotConverged { reason, .. } => reason.as_deref(),
        }
    }
}

/// Scientific authority of a solver route, independent of its display name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolverRouteKind {
    Computed,
    Curated,
    Qualitative,
}

/// Re-equilibrates one vessel after an operator touched it.
pub trait Equilibrator {
    fn name(&self) -> &'static str;
    /// Explicit opt-in to current-input aqueous characterization. Generic
    /// equilibrium output does not establish this trusted adapter contract.
    /// Wrappers may forward their concrete aqueous adapter; they must not
    /// manufacture receipts from a cached `Some(solution)` field.
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn crate::aqueous_continuation::TrustedAqueousReadback> {
        None
    }
    /// Opt into element-balance enforcement for routes with complete inventories
    /// and explicit gas inlet/outlet events. Unsupported ledgers must not claim
    /// this contract merely because their individual amounts are finite.
    fn element_conservation_tolerance(&self) -> Option<f64> {
        None
    }
    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Computed
    }
    /// Whether this solver has anything to say about this vessel's state.
    fn applies(&self, _vessel: &Vessel) -> bool {
        true
    }
    /// Whether this solver lets water freeze and ice melt.
    fn settles_ice(&self) -> bool {
        false
    }
    /// Cheap probe: only a curated row with typed aqueous overlap requires
    /// the stack to seek a later trusted owner.
    fn has_delegable_aqueous_overlap(&self, _vessel: &Vessel) -> bool {
        false
    }
    /// Route eligibility with an actual later aqueous owner selected.
    fn applies_with_aqueous_owner(&self, vessel: &Vessel, _owned: bool) -> bool {
        self.applies(vessel)
    }
    /// Route execution with the same ownership decision as eligibility.
    fn equilibrate_with_aqueous_owner(
        &mut self,
        vessel: &mut Vessel,
        _owned: bool,
    ) -> Result<Vec<Event>, SolveError> {
        self.equilibrate(vessel)
    }
    /// Whether a *chemistry* engine claims this state — one that decides
    /// what reacts, as opposed to the physical mixing pass that moves heat
    /// around and the honesty pass that only reports.
    ///
    /// The bench needs this to tell two very different situations apart:
    /// a solver that examined the vessel and found no reaction, and no
    /// solver having examined it at all. Reporting the second as the first
    /// turns a gap in our modelling into a claim about the world.
    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        self.applies(vessel)
    }
    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError>;

    /// Equilibrate again within one question, once an answer has changed what
    /// there is to ask. The routes that gave the first answer stay on record.
    fn equilibrate_further(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        self.equilibrate(vessel)
    }

    /// Record a model-backed operation that runs directly on the bench rather
    /// than through an equilibrium pass. Most equilibrators ignore this;
    /// [`SolverStack`] retains it beside equilibrium routes so diagnostics can
    /// attribute a pressure reading, gas test, or explicitly requested
    /// curated reaction to the model that actually produced it.
    fn record_route(&mut self, _route: SolverRoute) {}

    /// Missing time models relevant to a wait, without claiming a rate from an
    /// equilibrium calculation. Ordinary additions need not repeat these notes.
    fn time_boundaries(&self, _vessel: &Vessel) -> Vec<Event> {
        Vec::new()
    }

    /// Mix two solutions by fraction into a target vessel using the solver's
    /// native mixing (PHREEQC MIX). Returns `None` if the solver does not
    /// support native mixing; the caller falls back to `equilibrate`.
    fn mix(
        &mut self,
        _vessel: &mut Vessel,
        _soln_a: &Vessel,
        _frac_a: f64,
        _soln_b: &Vessel,
        _frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        None
    }

    /// ARCH-012: produce a delta and events without mutating the vessel.
    ///
    /// The default clones the vessel, runs `equilibrate()` on the clone,
    /// and diffs the result into a `StateDelta`. Solvers that can produce
    /// deltas directly (without cloning) override this for efficiency.
    fn equilibrate_delta(
        &mut self,
        vessel: &Vessel,
    ) -> Result<(crate::delta::StateDelta, Vec<Event>), SolveError> {
        let mut copy = vessel.clone();
        let events = self.equilibrate(&mut copy)?;
        Ok((
            crate::orchestrator::diff_vessels(vessel, &copy, self.name()),
            events,
        ))
    }

    /// ARCH-010: structured capability report.
    /// Default adapter wraps the existing boolean `applies()`/`chemistry_applies()`.
    fn capability(&self, vessel: &Vessel) -> CapabilityReport {
        let applicability = if self.applies(vessel) {
            Applicability::Applicable
        } else {
            Applicability::NotApplicable {
                reason: format!("{} does not apply to this vessel state", self.name()),
            }
        };
        CapabilityReport {
            solver: self.name(),
            applicability,
            is_chemistry: self.chemistry_applies(vessel),
            validity: None,
        }
    }
}

/// Runs every applicable solver in order, concatenating their events. The
/// order is the routing: physics first, chemistry engines next, the honesty
/// pass last.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolverRouteOutcome {
    NotApplicable,
    Succeeded { event_count: usize },
    Failed,
}

/// How many of a solver's events are an ANSWER, which is what
/// [`SolverRouteOutcome::Succeeded`] counts.
///
/// **Not every event a solver emits is a result.** `Event::SolutionRouted`
/// says WHERE the numbers came from — which dataset answers this beaker
/// and why — and it is narration about the answer rather than the answer.
/// The distinction is not decorative: `kero coverage curiosity` reads this
/// count as "the computed route produced something"
/// (`succeeded(SolverRouteKind::Computed)`), and the aqueous pass
/// announces its routing on vessels it computes no chemistry for at all. A
/// beaker of plain water would otherwise be filed as a computed answer
/// because the lab told the reader which water relation it used.
///
/// This is a no-op on everything that shipped before it: the only producer
/// of `SolutionRouted` is the aqueous solver, which until now emitted one
/// only on the path where `chemistry_applies` is already true, and
/// coverage's chemistry branch does not look at the count. An explicit
/// `NotYetModeled` boundary is likewise not an answer: its presence must
/// not give an otherwise silent route precedence over an independent result.
#[must_use]
pub fn answer_event_count(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| {
            !matches!(
                event,
                Event::SolutionRouted { .. } | Event::NotYetModeled { .. }
            )
        })
        .count()
}

/// Machine-readable evidence for the most recent stack equilibrium pass.
/// This deliberately sits beside the stack rather than in rendered events:
/// observing routing must not alter a simulation's event stream.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SolverRoute {
    pub solver: String,
    pub kind: SolverRouteKind,
    pub chemistry: bool,
    pub outcome: SolverRouteOutcome,
    /// The vessel this pass examined. A step may equilibrate more than one
    /// vessel, and a routing record that cannot say which one it belongs to
    /// can be read against the wrong beaker.
    ///
    /// `serde(default)` so route records written before this field existed
    /// still load; absent rather than null on the wire.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vessel: Option<crate::vessel::VesselId>,
    /// The solver's own sentence for declining, where it gives one.
    ///
    /// `applies()` answers yes or no; `capability()` answers why. Only a
    /// decline pays for the second call, and only a solver that overrides
    /// `capability()` says anything a reader could not have guessed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// The sentence a solver gives for declining this vessel, if it gives one.
///
/// Kept beside `SolverRoute` rather than inside `applies()` because it costs
/// a second pass over the vessel: the stack asks for it only where a solver
/// has already declined, so an applicable route pays nothing.
pub fn decline_reason(solver: &dyn Equilibrator, vessel: &Vessel) -> Option<String> {
    match solver.capability(vessel).applicability {
        Applicability::NotApplicable { reason } => Some(reason),
        Applicability::Applicable | Applicability::Partial { .. } => None,
    }
}

pub struct SolverStack {
    pub solvers: Vec<Box<dyn Equilibrator>>,
    pub last_routes: Vec<SolverRoute>,
    required_conservation_tolerance: Option<f64>,
    pending_aqueous_overlap: Option<PendingAqueousOverlap>,
    aqueous_overlap_refused: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AqueousOverlapOwner {
    Installed(usize),
    External(usize),
}

#[derive(Clone, Copy, Debug)]
struct PendingAqueousOverlap {
    owner: AqueousOverlapOwner,
    vessel: crate::vessel::VesselId,
}

fn external_owner_identity(solver: &mut dyn Equilibrator) -> usize {
    let pointer: *mut dyn Equilibrator = solver;
    pointer as *mut () as usize
}

enum OverlapRefusal {
    NotExecuted,
    NoUniqueIdentity,
    MultipleOwners,
    TerminalOwnerAbsent,
    NoAcceptedAnswer,
    OwnerOrVesselChanged,
}

impl OverlapRefusal {
    fn phrase(self) -> crate::phrase::Phrase {
        match self {
            Self::NotExecuted => crate::phrase::Phrase::bare("solver-reason.stack.owner-not-executed", "The selected aqueous owner was not executed before the next installed solver stage."),
            Self::NoUniqueIdentity => crate::phrase::Phrase::bare("solver-reason.stack.owner-no-unique-identity", "The borrowed aqueous adapter has no unique instance identity; its delegated reaction was not consumed."),
            Self::MultipleOwners => crate::phrase::Phrase::bare("solver-reason.stack.multiple-owners", "More than one trusted aqueous owner applies to this delegated reaction."),
            Self::TerminalOwnerAbsent => crate::phrase::Phrase::bare("solver-reason.stack.terminal-owner-absent", "The selected aqueous owner was absent from the final installed solver stage."),
            Self::NoAcceptedAnswer => crate::phrase::Phrase::bare("solver-reason.stack.no-accepted-answer", "The deferred reaction received no accepted complete answer from its aqueous owner."),
            Self::OwnerOrVesselChanged => crate::phrase::Phrase::bare("solver-reason.stack.owner-or-vessel-changed", "The borrowed aqueous stage belongs to a different adapter instance or vessel."),
        }
    }
}

impl SolverStack {
    pub fn new(solvers: Vec<Box<dyn Equilibrator>>) -> Self {
        SolverStack {
            solvers,
            last_routes: Vec::new(),
            required_conservation_tolerance: None,
            pending_aqueous_overlap: None,
            aqueous_overlap_refused: false,
        }
    }

    /// Begin one complete equilibrium question, including a browser's
    /// borrowed aqueous route between installed ranges.
    pub fn begin_equilibration(&mut self) {
        self.last_routes.clear();
        self.pending_aqueous_overlap = None;
        self.aqueous_overlap_refused = false;
    }

    /// A typed refusal in this equilibrium question. A host with a borrowed
    /// aqueous stage must stop its remaining stages when this is true.
    pub fn aqueous_overlap_refused(&self) -> bool {
        self.aqueous_overlap_refused
    }

    fn overlap_failure(
        &mut self,
        vessel: &mut Vessel,
        refusal: OverlapRefusal,
        detail: &str,
    ) -> Event {
        self.aqueous_overlap_refused = true;
        vessel.invalidate_aqueous_diagnostics();
        self.last_routes.push(SolverRoute {
            solver: "aqueous-overlap-ownership".into(),
            kind: SolverRouteKind::Computed,
            chemistry: true,
            outcome: SolverRouteOutcome::Failed,
            vessel: Some(vessel.id),
            reason: Some(detail.into()),
        });
        Event::SolverFailed {
            reason: Some(Box::new(refusal.phrase())),
            vessel: vessel.id,
            solver: "aqueous-overlap-ownership".into(),
            detail: detail.into(),
        }
    }
    /// Require represented molecular-inventory and formal-charge closure from
    /// every accepted route, including custom routes without their own policy.
    /// Unsupported owned matter explicitly refuses this bounded certificate.
    /// Differences precede elemental sums; tolerance is relative to changed
    /// reaction throughput, with no absolute trace floor. Gas inlet/outlet events
    /// extend that inventory boundary. This does not certify reaction energy or
    /// the correctness of a derived aqueous-species distribution. A tighter
    /// individual route tolerance is preserved. Legacy `new` enforces only individually opted-in
    /// element policies; existing routes keep their current disposition.
    pub fn with_required_conservation(
        solvers: Vec<Box<dyn Equilibrator>>,
        tolerance: f64,
    ) -> Result<Self, SolveError> {
        if !tolerance.is_finite() || tolerance <= 0.0 || tolerance >= 1.0 {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(crate::phrase::Phrase::bare("solver-reason.stack.tolerance", "The required conservation tolerance must be finite and lie strictly between zero and one."))),
                solver: "solver-stack".into(),
                detail: "required conservation tolerance must be finite and between zero and one"
                    .into(),
            });
        }
        Ok(Self {
            solvers,
            last_routes: Vec::new(),
            required_conservation_tolerance: Some(tolerance),
            pending_aqueous_overlap: None,
            aqueous_overlap_refused: false,
        })
    }

    /// Run a contiguous installed route range with the same transaction policy
    /// as a complete stack. Earlier route records remain available to the caller.
    pub fn equilibrate_range(
        &mut self,
        range: std::ops::Range<usize>,
        vessel: &mut Vessel,
    ) -> Result<Vec<Event>, SolveError> {
        self.equilibrate_range_owned(range, vessel, None)
    }

    /// The browser passes the SAME borrowed aqueous adapter here and to
    /// `equilibrate_external`. Ownership is selected at the curated rung,
    /// after any preceding installed route has changed the vessel.
    pub fn equilibrate_range_with_external_aqueous(
        &mut self,
        range: std::ops::Range<usize>,
        vessel: &mut Vessel,
        external: &mut dyn Equilibrator,
    ) -> Result<Vec<Event>, SolveError> {
        self.equilibrate_range_owned(range, vessel, Some(external))
    }

    fn equilibrate_range_owned(
        &mut self,
        range: std::ops::Range<usize>,
        vessel: &mut Vessel,
        mut external: Option<&mut dyn Equilibrator>,
    ) -> Result<Vec<Event>, SolveError> {
        if range.start > range.end || range.end > self.solvers.len() {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(crate::phrase::Phrase::bare(
                    "solver-reason.stack.route-range",
                    "The requested solver range is outside the installed stack.",
                ))),
                solver: "solver-stack".into(),
                detail: "requested route range is outside the installed stack".into(),
            });
        }
        let mut events = Vec::new();
        if self.pending_aqueous_overlap.is_some() {
            events.push(self.overlap_failure(
                vessel,
                OverlapRefusal::NotExecuted,
                "selected aqueous owner was not executed before the next installed range",
            ));
            self.pending_aqueous_overlap = None;
            return Ok(events);
        }
        for index in range.clone() {
            let overlap = self.solvers[index].has_delegable_aqueous_overlap(vessel);
            let mut delegated = false;
            let mut ambiguous = false;
            let mut unidentifiable_external = false;
            if overlap {
                let mut owners = Vec::new();
                for (later, solver) in self
                    .solvers
                    .iter_mut()
                    .enumerate()
                    .take(range.end)
                    .skip(index + 1)
                {
                    let solver = solver.as_mut();
                    if solver.trusted_aqueous_readback().is_some()
                        && solver.applies(vessel)
                        && solver.chemistry_applies(vessel)
                    {
                        owners.push(AqueousOverlapOwner::Installed(later));
                    }
                }
                if let Some(solver) = external.as_deref_mut() {
                    if solver.trusted_aqueous_readback().is_some()
                        && solver.applies(vessel)
                        && solver.chemistry_applies(vessel)
                    {
                        // A zero-sized trait object has no unique data address;
                        // it cannot prove that the subsequently borrowed route
                        // is the same selected instance.
                        if std::mem::size_of_val(solver) == 0 {
                            unidentifiable_external = true;
                        } else {
                            owners.push(AqueousOverlapOwner::External(external_owner_identity(
                                solver,
                            )));
                        }
                    }
                }
                match (unidentifiable_external, owners.as_slice()) {
                    (true, _) => {
                        delegated = true;
                        ambiguous = true;
                        events.push(self.overlap_failure(vessel, OverlapRefusal::NoUniqueIdentity, "borrowed zero-sized aqueous owner has no unique instance identity; curated overlap was not consumed"));
                    }
                    (false, []) => {}
                    (false, [owner]) => {
                        delegated = true;
                        self.pending_aqueous_overlap = Some(PendingAqueousOverlap {
                            owner: *owner,
                            vessel: vessel.id,
                        });
                    }
                    (false, _) => {
                        delegated = true;
                        ambiguous = true;
                        events.push(self.overlap_failure(vessel, OverlapRefusal::MultipleOwners, "multiple trusted applicable aqueous owners; curated overlap was not consumed"));
                    }
                }
            }
            let selected = self.pending_aqueous_overlap.is_some_and(|pending| {
                pending.vessel == vessel.id
                    && pending.owner == AqueousOverlapOwner::Installed(index)
            });
            let checkpoint = selected.then(|| vessel.clone());
            if selected {
                // A selected owner must answer this input. An inherited
                // complete answer cannot certify a no-op or a late decline.
                vessel.solution = None;
                vessel.resolved.invalidate();
            }
            let mut more = run_solver_route_with_aqueous_owner(
                self.solvers[index].as_mut(),
                vessel,
                self.required_conservation_tolerance,
                &mut self.last_routes,
                delegated,
            );
            if selected {
                more = self.finish_selected_aqueous(
                    vessel,
                    checkpoint.expect("selected checkpoint"),
                    more,
                );
            }
            events.append(&mut more);
            if ambiguous || self.aqueous_overlap_refused {
                // There is no selected authority. Do not run either
                // candidate or any later route and mistake its answer for
                // this row's.
                return Ok(events);
            }
        }
        if range.end == self.solvers.len()
            && self
                .pending_aqueous_overlap
                .is_some_and(|pending| matches!(pending.owner, AqueousOverlapOwner::Installed(_)))
        {
            events.push(self.overlap_failure(
                vessel,
                OverlapRefusal::TerminalOwnerAbsent,
                "selected aqueous owner was absent from the terminal installed range",
            ));
            self.pending_aqueous_overlap = None;
        }
        Ok(events)
    }

    fn finish_selected_aqueous(
        &mut self,
        vessel: &mut Vessel,
        checkpoint: Vessel,
        events: Vec<Event>,
    ) -> Vec<Event> {
        self.pending_aqueous_overlap = None;
        let succeeded = self.last_routes.last().is_some_and(|route| {
            matches!(route.outcome, SolverRouteOutcome::Succeeded { .. })
                && route.chemistry
                && route.vessel == Some(vessel.id)
        });
        let complete = vessel.solution.as_ref().is_some_and(|info| {
            info.scope == crate::vessel::SolutionScope::Complete && info.provenance.is_some()
        });
        let no_nested_failure = !events
            .iter()
            .any(|event| matches!(event, Event::SolverFailed { .. }));
        if succeeded && complete && no_nested_failure {
            return events;
        }
        *vessel = checkpoint;
        vessel.invalidate_aqueous_diagnostics();
        if let Some(route) = self.last_routes.last_mut() {
            // Preserve an explicit owner decline or failure; the separate
            // overlap route records that the deferred row had no owner answer.
            if matches!(route.outcome, SolverRouteOutcome::Succeeded { .. }) {
                route.outcome = SolverRouteOutcome::Failed;
                route.reason = Some(
                    "deferred curated overlap received no accepted complete aqueous answer".into(),
                );
            }
        }
        let mut retained: Vec<Event> = events
            .into_iter()
            .filter(|event| {
                matches!(
                    event,
                    Event::NotYetModeled { .. } | Event::SolverFailed { .. }
                )
            })
            .collect();
        retained.push(self.overlap_failure(
            vessel,
            OverlapRefusal::NoAcceptedAnswer,
            "deferred curated overlap received no accepted complete aqueous answer",
        ));
        retained
    }

    /// Run a borrowed owning adapter between installed stages. This preserves
    /// the stack's acceptance policy, route records and failed-owner rollback.
    pub fn equilibrate_external(
        &mut self,
        solver: &mut dyn Equilibrator,
        vessel: &mut Vessel,
    ) -> Vec<Event> {
        if let Some(pending) = self.pending_aqueous_overlap {
            if pending.vessel != vessel.id
                || pending.owner != AqueousOverlapOwner::External(external_owner_identity(solver))
            {
                self.pending_aqueous_overlap = None;
                return vec![self.overlap_failure(
                    vessel,
                    OverlapRefusal::OwnerOrVesselChanged,
                    "borrowed aqueous owner differs from the selected adapter or vessel",
                )];
            }
            let checkpoint = vessel.clone();
            vessel.solution = None;
            vessel.resolved.invalidate();
            let events = run_solver_route(
                solver,
                vessel,
                self.required_conservation_tolerance,
                &mut self.last_routes,
            );
            return self.finish_selected_aqueous(vessel, checkpoint, events);
        }
        run_solver_route(
            solver,
            vessel,
            self.required_conservation_tolerance,
            &mut self.last_routes,
        )
    }

    /// Start a pass. No solid sublimes and no gas is given off at a
    /// temperature the ice beside them has not let the vessel reach.
    fn begin_on(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        self.begin_equilibration();
        let ice_can_form = self.solvers.iter().any(|solver| solver.settles_ice());
        if ice_can_form && crate::cold_brine::owns(vessel) {
            Ok(crate::cold_brine::settle(vessel))
        } else if overheated_ice(vessel) {
            settle_states_first(&mut StateEquilibrator, vessel)
        } else {
            Ok(Vec::new())
        }
    }

    /// The whole pass for a host that lends its aqueous solver, which runs
    /// before the solver at index `at`. What an installed one would do, in the
    /// same order.
    pub fn equilibrate_with_external_aqueous(
        &mut self,
        at: usize,
        aqueous: &mut dyn Equilibrator,
        vessel: &mut Vessel,
    ) -> Result<Vec<Event>, SolveError> {
        let mut events = self.begin_on(vessel)?;
        events.extend(self.equilibrate_range_with_external_aqueous(0..at, vessel, aqueous)?);
        if self.aqueous_overlap_refused() {
            return Ok(events);
        }
        events.extend(self.equilibrate_external(aqueous, vessel));
        if self.aqueous_overlap_refused() {
            return Ok(events);
        }
        events.extend(self.equilibrate_range(at..self.solvers.len(), vessel)?);
        Ok(events)
    }

    // Numeric acceptance is shared with complete cloned proposals. Element
    // balance and strict owner coverage are explicit route-policy contracts.
    fn validate_result(
        before: &Vessel,
        after: &Vessel,
        events: &[Event],
        required: Option<f64>,
        route: Option<f64>,
    ) -> Vec<crate::delta::DeltaError> {
        let mut errors = crate::delta::StateDelta::validate_state(after);
        errors.extend(crate::delta::StateDelta::validate_gas_events(after, events));
        if let Some(tolerance) = route {
            if !tolerance.is_finite() || !(0.0..1.0).contains(&tolerance) {
                errors.push(crate::delta::DeltaError::InvalidState {
                    field: "route conservation tolerance".into(),
                });
                return errors;
            }
        }
        let tolerance = match (required, route) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, None) | (None, a) => a,
        };
        if let Some(tolerance) = tolerance {
            if required.is_some() {
                errors.extend(
                    crate::required_conservation::validate_required_conservation(
                        before, after, events, tolerance,
                    ),
                );
            } else {
                errors.extend(crate::delta::StateDelta::validate_conservation(
                    before, after, events, tolerance,
                ));
            }
        }
        if before.id != after.id || before.label != after.label {
            errors.push(crate::delta::DeltaError::InvalidState {
                field: "solver target identity".into(),
            });
        }
        errors
    }
}

// One acceptance path for owned native routes and borrowed browser adapters.
// Only accepted proposals own state, narration and outgoing gas bookkeeping.
fn run_solver_route(
    solver: &mut dyn Equilibrator,
    vessel: &mut Vessel,
    required: Option<f64>,
    routes: &mut Vec<SolverRoute>,
) -> Vec<Event> {
    run_solver_route_with_aqueous_owner(solver, vessel, required, routes, false)
}

fn run_solver_route_with_aqueous_owner(
    solver: &mut dyn Equilibrator,
    vessel: &mut Vessel,
    required: Option<f64>,
    routes: &mut Vec<SolverRoute>,
    aqueous_owner: bool,
) -> Vec<Event> {
    let mut events = Vec::new();
    let solver_name = solver.name().to_string();
    let kind = solver.route_kind();
    let applies = solver.applies_with_aqueous_owner(vessel, aqueous_owner);
    let chemistry = applies && solver.chemistry_applies(vessel);
    if !applies {
        routes.push(SolverRoute {
            solver: solver_name,
            kind,
            chemistry,
            outcome: SolverRouteOutcome::NotApplicable,
            vessel: Some(vessel.id),
            reason: if aqueous_owner && solver.has_delegable_aqueous_overlap(vessel) {
                Some("typed curated overlap deferred to selected trusted aqueous route".into())
            } else {
                decline_reason(solver, vessel)
            },
        });
        return events;
    }
    let checkpoint = vessel.clone();
    let result = solver
        .equilibrate_with_aqueous_owner(vessel, aqueous_owner)
        .and_then(|more| {
            let mut errors = SolverStack::validate_result(
                &checkpoint,
                vessel,
                &more,
                required,
                solver.element_conservation_tolerance(),
            );
            if errors.is_empty() {
                // Gas this solver sent out of the vessel, booked on the
                // step's snapshot before the next solver runs: the
                // aqueous tail prices the whole step's heat, and the
                // carbon dioxide a curated row evolved ahead of it must
                // not cease to exist on the way. `GasContained` stays a
                // portion and is not an outward transfer.
                if let Some(start) = vessel.step_start.as_mut() {
                    for event in &more {
                        match event {
                            Event::GasEvolved { species, moles, .. } => {
                                start.note_gas_out(species, moles.0);
                            }
                            Event::GasAbsorbed { species, moles, .. } => {
                                start.note_gas_out(species, -moles.0);
                            }
                            _ => {}
                        }
                    }
                }

                if vessel
                    .step_start
                    .as_ref()
                    .is_some_and(|start| start.gas_out.iter().any(|(_, n)| !n.0.is_finite()))
                {
                    errors.push(crate::delta::DeltaError::InvalidState {
                        field: "accumulated gas boundary".into(),
                    });
                }
            }
            if errors.is_empty() {
                Ok(more)
            } else {
                Err(SolveError::NotConverged {
                    reason: Some(Box::new(crate::phrase::Phrase::bare("solver-reason.stack.invalid-result", "The solver proposal failed state, boundary-event or conservation validation."))),
                    solver: solver.name().into(),
                    detail: format!("invalid solver result: {errors:?}"),
                })
            }
        });
    match result {
        Ok(more) => {
            routes.push(SolverRoute {
                solver: solver_name,
                kind,
                chemistry,
                outcome: SolverRouteOutcome::Succeeded {
                    event_count: answer_event_count(&more),
                },
                vessel: Some(vessel.id),
                reason: None,
            });
            return more;
        }
        // One solver failing must not silence the rest. The stack is
        // a sequence of independent questions — what dissolves, what
        // burns, what state the solvent is in — and an aqueous
        // engine that cannot answer the first has nothing to say
        // about the third. Aborting here left water liquid at
        // −24 °C, because the freezing pass never ran once PHREEQC
        // had declined the solution.
        Err(e) => {
            *vessel = checkpoint;
            // Roll back the failed material proposal, but do not put
            // an earlier aqueous answer back on the instruments when
            // its owning adapter could not characterize this state.
            // Other model failures do not own these diagnostics.
            if solver.trusted_aqueous_readback().is_some() {
                vessel.invalidate_aqueous_diagnostics();
            }
            routes.push(SolverRoute {
                solver: solver_name.clone(),
                kind,
                chemistry,
                outcome: SolverRouteOutcome::Failed,
                vessel: Some(vessel.id),
                reason: Some(e.to_string()),
            });
            events.push(Event::SolverFailed {
                reason: e.owned_reason().cloned().map(Box::new),
                vessel: vessel.id,
                solver: solver_name,
                detail: e.to_string(),
            });
        }
    }
    events
}

impl Equilibrator for SolverStack {
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn crate::aqueous_continuation::TrustedAqueousReadback> {
        // This exposes an explicitly trusted aqueous adapter, not a stack
        // equilibrium or a receipt manufactured from a cached solution. An
        // ambiguous stack has no selected aqueous authority.
        let mut selected = None;
        for (index, solver) in self.solvers.iter_mut().enumerate() {
            if solver.trusted_aqueous_readback().is_some() && selected.replace(index).is_some() {
                return None;
            }
        }
        self.solvers[selected?].trusted_aqueous_readback()
    }

    fn record_route(&mut self, route: SolverRoute) {
        self.last_routes.push(route);
    }

    fn equilibrate_further(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut routes = std::mem::take(&mut self.last_routes);
        let answer = self.equilibrate(vessel);
        routes.append(&mut self.last_routes);
        self.last_routes = routes;
        answer
    }

    fn time_boundaries(&self, vessel: &Vessel) -> Vec<Event> {
        self.solvers
            .iter()
            .flat_map(|s| s.time_boundaries(vessel))
            .collect()
    }

    fn name(&self) -> &'static str {
        "solver-stack"
    }

    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        self.solvers.iter().any(|s| s.chemistry_applies(vessel))
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = self.begin_on(vessel)?;
        events.extend(self.equilibrate_range(0..self.solvers.len(), vessel)?);
        Ok(events)
    }

    fn mix(
        &mut self,
        vessel: &mut Vessel,
        soln_a: &Vessel,
        frac_a: f64,
        soln_b: &Vessel,
        frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        for solver in &mut self.solvers {
            let checkpoint = vessel.clone();
            match solver.mix(vessel, soln_a, frac_a, soln_b, frac_b) {
                Some(Ok(events)) => {
                    let errors = Self::validate_result(
                        &checkpoint,
                        vessel,
                        &events,
                        self.required_conservation_tolerance,
                        solver.element_conservation_tolerance(),
                    );
                    if errors.is_empty() {
                        return Some(Ok(events));
                    }
                    *vessel = checkpoint;
                    return Some(Err(SolveError::NotConverged {
                        reason: Some(Box::new(crate::phrase::Phrase::bare("solver-reason.stack.invalid-mix-result", "The mixed solver proposal failed state, boundary-event or conservation validation."))),
                        solver: solver.name().into(),
                        detail: format!("invalid MIX result: {errors:?}"),
                    }));
                }
                Some(Err(error)) => {
                    *vessel = checkpoint;
                    return Some(Err(error));
                }
                None => *vessel = checkpoint,
            }
        }
        None
    }
}

/// How dangerous the real-world version of this state is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Caution,
    Danger,
}

/// L0's judgment of a prospective state.
///
/// This is a *pedagogical* tool: known hazards **warn strongly and then
/// proceed** — being precise about what would happen is the lesson, and the
/// virtual lab is the one place it can be watched safely. `Veto` exists for
/// the product-safety boundary (states the product must not compute at all,
/// e.g. anything shading into synthesis-oracle territory — see PLAN.md,
/// "What this will not do"), not for curriculum hazards.
#[derive(Debug, Clone, PartialEq)]
pub enum SafetyVerdict {
    Allow,
    /// Proceed, but emit a strong warning first: what the hazard is, and what
    /// it would mean outside the simulation.
    Warn {
        severity: Severity,
        /// Stable machine identity of the hazard (e.g.
        /// `bleach-ammonia-chloramine`). The prose fields are localized on
        /// their way to the reader, so anything that needs to RECOGNISE a
        /// hazard — a mission contract, a test — must key on this, never
        /// on the wording. Empty when a producer has no curated rule.
        rule: String,
        hazard: String,
        real_world: String,
    },
    /// Refuse entirely. Reserved for the product-safety boundary.
    Veto {
        reason: String,
    },
}

/// L0. Runs before any chemistry, on the prospective state.
pub trait SafetyScreen {
    fn assess(&self, vessel: &Vessel) -> SafetyVerdict;

    /// Assess hazards introduced by a solve, separately from a user pour.
    /// The default preserves existing screens and does not enable a call site.
    fn assess_equilibrated(&self, _before: &Vessel, _after: &Vessel) -> SafetyVerdict {
        SafetyVerdict::Allow
    }

    /// Assess what only the solved liquid can show, once a step has settled:
    /// a hazard decided by the pH is not visible while the pour is screened.
    /// `warned` holds the rules this step has already announced.
    fn assess_settled(&self, _before: &Vessel, _after: &Vessel, _warned: &[&str]) -> SafetyVerdict {
        SafetyVerdict::Allow
    }

    /// KID-3: assess a *pour* rather than a state.
    ///
    /// The reactivity screen warns about mixing, and mixing is something a
    /// learner does. A reviewed material recipe that ships an oxidiser and
    /// a reducing agent in one bottle — Lugol's iodine is iodine and
    /// potassium iodide, and has been sold that way for two centuries — is
    /// not a mixture anyone made at the bench, and warning about it teaches
    /// the learner to ignore the banner that matters. Screening the fully
    /// expanded prospective mixture is still right for everything the pour
    /// meets *in the vessel*; what a screen implementation may drop here is
    /// a pair that arrived together in one bottle and was in neither the
    /// vessel nor another bottle beforehand.
    ///
    /// The default keeps the old behaviour exactly, so a screen that does
    /// not care is unaffected.
    fn assess_pour(&self, _before: &Vessel, after: &Vessel) -> SafetyVerdict {
        self.assess(after)
    }
}

/// v0 screen: permissive. The real screen lives in `kerotakis-safety`; this
/// type exists so the loop is wired for L0 from day one.
pub struct PermissiveScreen;

impl SafetyScreen for PermissiveScreen {
    fn assess(&self, _vessel: &Vessel) -> SafetyVerdict {
        SafetyVerdict::Allow
    }
}

mod honesty;
mod mixing;
mod phase;
mod saturation;
mod state;
#[cfg(test)]
mod tests;

pub use honesty::{
    liquid_medium_present, needs_solid_phase_label, solid_phase_reaction_label, solvent_state,
    stranded_solutes, HonestyEquilibrator, SolventState, AQUEOUS_MODEL_CEILING_K,
};
pub use mixing::{layered_pair, try_layered_pair, MixingEquilibrator};
pub use phase::{equilibrate_phase_coupled, PhaseEquilibrator, BRINE_RETAINED_AT_BOUNDARY};
use phase::{overheated_ice, settle_states_first};
pub(crate) use saturation::aqueous_room;
pub use saturation::{saturation_moves, undissolved_phase, SaturationMove};
pub(crate) use state::{
    book_open_steam, carried_by_steam, flash_after_burst, open_water_boils_at,
    superheated_open_water_boils_at, vessel_water_activity, water_saturation_kpa,
    water_vaporisation_j,
};
pub use state::{
    vessel_solvent_activity, vessel_transitions, StateEquilibrator,
    PHASE_COUPLED_TEMPERATURE_TOLERANCE_K,
};
/// The temperature at which every part of an adiabatic mix comes to rest:
/// the `T` where the heat they all absorb on the way to it sums to zero.
///
/// `total(t)` is that sum, each part measured from where it is now, so it is
/// negative below the answer and positive above it and the root is bracketed
/// by the coldest and warmest parts. This replaced a weighted mean of
/// temperatures, which is the same answer only while every heat capacity is
/// a constant. With curves it is not merely less accurate, it is not
/// CONSERVATIVE: pouring a millilitre of room-temperature water into a
/// beaker a kelvin warm changed the bench's total enthalpy, and
/// `conservation::energy_is_conserved` said so to eight figures.
///
/// Bisection rather than anything cleverer because the function is monotone
/// by construction - every heat capacity is positive - and the bracket is
/// exact. It stops at a nanokelvin or a microjoule, both far below what any
/// instrument on this bench reads.
pub fn adiabatic_rest_temperature(lo: f64, hi: f64, total: impl Fn(f64) -> f64) -> Kelvin {
    if hi - lo <= 1e-12 {
        return Kelvin(0.5 * (lo + hi));
    }
    if total(lo) >= 0.0 {
        // Nothing colder to warm: the answer is where the cold end already is.
        return Kelvin(lo);
    }
    if total(hi) <= 0.0 {
        return Kelvin(hi);
    }
    let (mut a, mut b) = (lo, hi);
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        // Run the bracket down to adjacent floats rather than to a chosen
        // tolerance. The ledger is solved numerically now, and a stopping
        // rule of a nanokelvin leaves a residual of Cp nanojoules per mix
        // that accumulates across a script; `conservation::
        // energy_is_conserved` measures exactly that sum.
        if m <= a || m >= b {
            break;
        }
        if total(m) > 0.0 {
            b = m;
        } else {
            a = m;
        }
    }
    Kelvin(0.5 * (a + b))
}

/// Mix incoming matter arriving at `t_in` into `vessel`, adiabatically.
///
/// `incoming(t)` is the heat that matter absorbs going from `t_in` to `t`,
/// J, signed: negative when the incoming matter is the warmer side.
/// Build it from a list of portions with [`portions_enthalpy`].
pub fn adiabatic_mix_into(vessel: &Vessel, t_in: Kelvin, incoming: impl Fn(f64) -> f64) -> Kelvin {
    let held = vessel.temperature.0;
    adiabatic_rest_temperature(held.min(t_in.0), held.max(t_in.0), |t| {
        vessel.energy_between(held, t) + incoming(t)
    })
}

/// The heat a set of incoming portions absorbs going from `t0` to `t1`, J.
///
/// Per phase and along each species' own curve, exactly as the vessel they
/// are poured into charges its own contents - which is the whole point: a
/// mix whose two sides read different tables cannot conserve energy, however
/// small the difference between the tables.
pub fn portions_enthalpy<'a, I>(portions: I, t0: f64, t1: f64) -> f64
where
    I: IntoIterator<Item = (&'a SpeciesId, f64, Phase)>,
{
    portions
        .into_iter()
        .filter_map(|(species, moles, phase)| {
            let data = crate::species::lookup(species)?;
            Some(moles * crate::states::enthalpy_between(data, phase, t0, t1))
        })
        .sum()
}
