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
        if overheated_ice(vessel) {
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

/// Physics pass: thermostatted vessels relax to their bath temperature.
///
/// Thermal mixing itself happens in the bench loop when matter enters at a
/// different temperature; by the time this runs, the vessel already has a
/// single well-defined T.
pub struct MixingEquilibrator;

/// The curated liquid–liquid pairs and the computed verdict: which two
/// layers, if any, this vessel's liquids separate into. Two liquids in
/// one vessel are not automatically one solution — the computed activity
/// decides, and where mixing would raise the Gibbs energy the bench
/// shows what a beaker shows. One source of truth for the solver (which
/// reports the layers) and the bench (whose `drain` verb taps them).
/// Growing the table is data work: a pair enters when its UNIFAC groups
/// are curated and the split is oracle-checked.
pub fn layered_pair(vessel: &Vessel) -> Option<(&'static str, &'static str)> {
    // Read-only callers omit an uncomputed split; operational callers use
    // try_layered_pair to distinguish refusal from a computed single phase.
    try_layered_pair(vessel).ok().flatten()
}

/// Preserve model admission errors before assigning a phase split.
pub fn try_layered_pair(
    vessel: &Vessel,
) -> Result<Option<(&'static str, &'static str)>, kerotakis_thermo::unifac::UnifacError> {
    Ok(crate::layers::try_layers(vessel)?.map(|pair| (pair.upper(), pair.lower())))
}

impl Equilibrator for MixingEquilibrator {
    fn name(&self) -> &'static str {
        "mixing-v0"
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        let mut events = Vec::new();

        if let ThermalMode::Thermostatted(bath) = vessel.thermal_mode {
            if (vessel.temperature.0 - bath.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from: vessel.temperature,
                    to: bath,
                });
                vessel.temperature = bath;
            }
        }

        let pair = match try_layered_pair(vessel) {
            Ok(pair) => pair,
            Err(error) => {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    crate::bench::liquid_partition_refusal(
                        &SpeciesId::new("hexane"),
                        vessel.temperature.0,
                        error,
                    ),
                ));
                return Ok(events);
            }
        };
        let told = std::mem::replace(&mut vessel.layers_said, pair);
        let still_there = |key: &str| {
            vessel
                .contents
                .iter()
                .any(|p| p.phase == Phase::Liquid && p.species.0 == key && p.moles.0 > 1e-6)
        };
        if let (Some((upper, lower)), None) = (told, pair) {
            // A layer that was drained or boiled off has not mixed.
            if still_there(upper) && still_there(lower) {
                events.push(Event::LayersUnited {
                    vessel: vessel.id,
                    upper: SpeciesId::new(upper),
                    lower: SpeciesId::new(lower),
                });
            }
        }
        if let Some((upper, lower)) = pair.filter(|_| told != pair) {
            events.push(Event::LayersFormed {
                vessel: vessel.id,
                upper: SpeciesId::new(upper),
                lower: SpeciesId::new(lower),
            });
        }
        if vessel
            .contents
            .iter()
            .any(|portion| portion.species.0 == "water" && portion.phase == Phase::Liquid)
        {
            for layer in crate::material::immiscible_liquid_layers(vessel) {
                events.push(Event::MaterialLayersFormed {
                    vessel: vessel.id,
                    upper_material: layer.material,
                    lower: SpeciesId::new("water"),
                });
            }
        }

        // A homogeneous catalyst cannot simultaneously be the concentration
        // in a liquid rate law and a pile of sediment. Move declared
        // solution-catalyst inventory into the aqueous phase as soon as a
        // liquid medium exists. This is a phase bookkeeping statement, not a
        // claim that the reduced core engine resolves its individual ions.
        if vessel.liquid_volume().0 > 0.0 {
            let dissolved = vessel
                .contents
                .iter()
                .filter(|portion| {
                    portion.phase == Phase::Solid
                        && crate::kinetics::is_solution_catalyst(&portion.species)
                })
                .map(|portion| {
                    let moles = crate::crystallisation::certainly_dissolvable_moles(
                        vessel,
                        &portion.species.0,
                        portion.moles.0,
                    );
                    (portion.species.clone(), Moles(moles))
                })
                .filter(|(_, moles)| moles.0 > 0.0)
                .collect::<Vec<_>>();
            for (species, moles) in dissolved {
                vessel.withdraw_phase(&species, moles, Phase::Solid);
                vessel.deposit(species.clone(), moles, Phase::Aqueous);
                for lot in vessel
                    .lots
                    .iter_mut()
                    .filter(|lot| lot.species == species && lot.phase == Phase::Solid)
                {
                    lot.phase = Phase::Aqueous;
                    lot.suspended_fraction = None;
                }
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species,
                    moles,
                });
            }
            if !events.is_empty() {
                vessel.resolved.invalidate();
            }
        }

        let iodine = crate::starch_iodine::iodine_to_dissolve(vessel);
        if iodine.0 > 0.0 {
            let species = SpeciesId::new("I2");
            vessel.withdraw_phase(&species, iodine, Phase::Solid);
            vessel.deposit(species.clone(), iodine, Phase::Aqueous);
            rephase_lots(vessel, &species, iodine);
            events.push(Event::Dissolved {
                vessel: vessel.id,
                species,
                moles: iodine,
            });
            vessel.resolved.invalidate();
        }

        // Neutral molecular solids with an explicit reviewed room-temperature
        // limit dissolve only up to that finite capacity. This changes phase
        // bookkeeping but makes no pH, ionic-strength, or activity claim.
        //
        for move_ in saturation_moves(vessel) {
            match move_ {
                SaturationMove::Dissolve(solute, moles) => {
                    vessel.withdraw_phase(&solute, moles, undissolved_phase_of(&solute));
                    vessel.deposit(solute.clone(), moles, Phase::Aqueous);
                    rephase_lots(vessel, &solute, moles);
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: solute,
                        moles,
                    });
                    vessel.resolved.invalidate();
                }
                SaturationMove::Separate(solute, moles) => {
                    vessel.withdraw_phase(&solute, moles, Phase::Aqueous);
                    vessel.deposit(solute, moles, Phase::Liquid);
                    vessel.resolved.invalidate();
                }
                SaturationMove::Crystallise(solute, moles) => {
                    if let Some(curve) = crate::crystallisation::curve_for(&solute.0) {
                        let (plan, withdrawn) =
                            crate::crystallisation::withdrawal_plan(vessel, curve, moles.0);
                        for (species, phase, amount) in plan {
                            vessel.withdraw_phase(&species, Moles(amount), phase);
                        }
                        vessel.deposit(solute.clone(), Moles(withdrawn), Phase::Solid);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles: Moles(withdrawn),
                            dry: false,
                        });
                    } else {
                        vessel.withdraw_phase(&solute, moles, Phase::Aqueous);
                        vessel.deposit(solute.clone(), moles, Phase::Solid);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles,
                            // A solubility limit is a property of a solution,
                            // so this route is wet by construction.
                            dry: false,
                        });
                    }
                    vessel.resolved.invalidate();
                }
                SaturationMove::Supersaturated {
                    species,
                    dissolved,
                    capacity,
                } => events.push(Event::Supersaturated {
                    vessel: vessel.id,
                    species,
                    dissolved,
                    capacity,
                }),
            }
        }
        events.extend(crate::layers::announce(vessel, false));
        Ok(events)
    }

    /// ARCH-012: native delta — no clone needed for thermostat check.
    fn equilibrate_delta(
        &mut self,
        vessel: &Vessel,
    ) -> Result<(crate::delta::StateDelta, Vec<Event>), SolveError> {
        use crate::delta::{StateDelta, ThermalDelta};

        let mut delta = StateDelta::new("mixing-v0");
        let mut events = Vec::new();

        if let ThermalMode::Thermostatted(bath) = vessel.thermal_mode {
            if (vessel.temperature.0 - bath.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from: vessel.temperature,
                    to: bath,
                });
                delta = delta.with_thermal(ThermalDelta::SetTemperature(bath));
            }
        }

        if vessel.liquid_volume().0 > 0.0 {
            for portion in vessel.contents.iter().filter(|portion| {
                portion.phase == Phase::Solid
                    && crate::kinetics::is_solution_catalyst(&portion.species)
            }) {
                let moles = crate::crystallisation::certainly_dissolvable_moles(
                    vessel,
                    &portion.species.0,
                    portion.moles.0,
                );
                if moles <= 0.0 {
                    continue;
                }
                delta = delta
                    .with_moles(portion.species.clone(), Phase::Solid, -moles)
                    .with_moles(portion.species.clone(), Phase::Aqueous, moles);
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species: portion.species.clone(),
                    moles: Moles(moles),
                });
            }
        }
        let iodine = crate::starch_iodine::iodine_to_dissolve(vessel);
        if iodine.0 > 0.0 {
            let species = SpeciesId::new("I2");
            delta = delta
                .with_moles(species.clone(), Phase::Solid, -iodine.0)
                .with_moles(species.clone(), Phase::Aqueous, iodine.0);
            events.push(Event::Dissolved {
                vessel: vessel.id,
                species,
                moles: iodine,
            });
        }
        for move_ in saturation_moves(vessel) {
            match move_ {
                SaturationMove::Dissolve(solute, moles) => {
                    delta = delta
                        .with_moles(solute.clone(), undissolved_phase_of(&solute), -moles.0)
                        .with_moles(solute.clone(), Phase::Aqueous, moles.0);
                    events.push(Event::Dissolved {
                        vessel: vessel.id,
                        species: solute,
                        moles,
                    });
                }
                SaturationMove::Separate(solute, moles) => {
                    delta = delta
                        .with_moles(solute.clone(), Phase::Aqueous, -moles.0)
                        .with_moles(solute, Phase::Liquid, moles.0);
                }
                SaturationMove::Crystallise(solute, moles) => {
                    if let Some(curve) = crate::crystallisation::curve_for(&solute.0) {
                        let (plan, withdrawn) =
                            crate::crystallisation::withdrawal_plan(vessel, curve, moles.0);
                        for (species, phase, amount) in plan {
                            delta = delta.with_moles(species, phase, -amount);
                        }
                        delta = delta.with_moles(solute.clone(), Phase::Solid, withdrawn);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles: Moles(withdrawn),
                            dry: false,
                        });
                    } else {
                        delta = delta
                            .with_moles(solute.clone(), Phase::Aqueous, -moles.0)
                            .with_moles(solute.clone(), Phase::Solid, moles.0);
                        events.push(Event::Precipitated {
                            vessel: vessel.id,
                            species: solute,
                            moles,
                            // A solubility limit is a property of a solution,
                            // so this route is wet by construction.
                            dry: false,
                        });
                    }
                }
                SaturationMove::Supersaturated {
                    species,
                    dissolved,
                    capacity,
                } => events.push(Event::Supersaturated {
                    vessel: vessel.id,
                    species,
                    dissolved,
                    capacity,
                }),
            }
        }
        Ok((delta, events))
    }
}

/// Times saturation past which a solution crystallises in an ordinary
/// beaker without a seed. An editorial bound, not a nucleation rate: hot
/// sugar syrup cooled to room temperature stays below it (2.4) and waits
/// for its string, while borax or benzoic acid cooled from the boil is far
/// above it and comes out by itself, as it does in every kitchen and
/// school laboratory.
const UNSEEDED_LIMIT: f64 = 3.0;

/// KID-7: which way a saturated solute is moving, and whether it is stuck.
#[derive(Debug, Clone, PartialEq)]
pub enum SaturationMove {
    /// Solid going into solution: there is room for it.
    Dissolve(SpeciesId, Moles),
    /// Solution coming back out onto a seed: the water can no longer hold it
    /// and there is already a crystal of the same solute for it to grow on.
    Crystallise(SpeciesId, Moles),
    /// More in solution than the water can hold, and nothing to build on.
    ///
    /// This is not an error and not a rounding artefact: it is the state a
    /// cooled sugar syrup is actually in, and the reason rock candy needs a
    /// string. Reported rather than silently precipitated, because
    /// precipitating it would erase the experiment.
    Supersaturated {
        species: SpeciesId,
        dissolved: Moles,
        capacity: Moles,
    },
    /// A bounded LIQUID past its solubility: the excess is its own liquid
    /// layer again (bromine under bromine water). Liquids do not
    /// supersaturate, so this is bookkeeping, not an event.
    Separate(SpeciesId, Moles),
}

/// Reviewed solubility, mol/L, above which what a salt of a metal and an
/// oxyanion has already put into solution is counted against its capacity.
const OXYSALT_LEDGER_MOLAR: f64 = 0.25;

/// How much of a salt such as `K2Cr2O7` or `KMnO4` stands dissolved as its
/// ions: the scarcer of its cation and of the central element of its anion,
/// each per formula unit. The anion's element is counted in every dissolved
/// oxyanion that holds it in the salt's own oxidation state, because the
/// solution turns part of a dichromate into chromate and hydrogen chromate
/// and that part still came from the salt. `None` where the formula is not
/// one metal, one other element and oxygen, or where neither is dissolved.
fn dissolved_oxysalt_moles(vessel: &Vessel, salt: &crate::stoich::Formula) -> Option<f64> {
    if salt.charge != 0.0 || salt.counts.len() != 3 || !salt.counts.contains_key("O") {
        return None;
    }
    let dissolved: Vec<(crate::stoich::Formula, f64)> = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Aqueous && p.moles.0 > 0.0)
        .filter_map(|p| {
            let data = species::lookup(&p.species)?;
            let ion = crate::stoich::parse_formula(data.formula).ok()?;
            (ion.charge != 0.0).then_some((ion, p.moles.0))
        })
        .collect();
    let (cation, charge) = salt.counts.keys().filter(|el| *el != "O").find_map(|el| {
        dissolved
            .iter()
            .find(|(ion, _)| {
                ion.charge > 0.0 && ion.counts.len() == 1 && ion.counts.get(el) == Some(&1.0)
            })
            .map(|(ion, _)| (el.clone(), ion.charge))
    })?;
    let central = salt
        .counts
        .keys()
        .find(|el| *el != "O" && **el != cation)?
        .clone();
    let state = (2.0 * salt.counts["O"] - charge * salt.counts[&cation]) / salt.counts[&central];
    let of =
        |formula: &crate::stoich::Formula, el: &str| formula.counts.get(el).copied().unwrap_or(0.0);
    let metal: f64 = dissolved
        .iter()
        .filter(|(ion, _)| ion.counts.len() == 1)
        .map(|(ion, n)| of(ion, &cation) * n)
        .sum();
    let anion: f64 = dissolved
        .iter()
        .filter(|(ion, _)| {
            let n = of(ion, &central);
            n > 0.0
                && of(ion, "O") > 0.0
                && ((ion.charge + 2.0 * of(ion, "O") - of(ion, "H")) / n - state).abs() < 1e-9
        })
        .map(|(ion, n)| of(ion, &central) * n)
        .sum();
    (anion > 0.0).then(|| (metal / salt.counts[&cation]).min(anion / salt.counts[&central]))
}

/// The pure-water saturation point, re-read as a solubility product and
/// answered in the solution the beaker actually holds.
///
/// **#699's finding, and the sharper half of it.**
/// `aqueous_solubility_g_per_100_ml` is a saturation point somebody
/// measured **in pure water**. [`saturation_moves`] read it as a fixed
/// capacity and knew nothing else about the beaker, so a solid dissolved
/// the same amount whatever was already in solution. Magnitude was never
/// the problem: `AgCl` at 1.05e-5 mol/L is barely above chalk, and it
/// still broke `codex lint` — *"common-ion-effect: claims 'dissolved:AgCl'
/// does NOT happen, but it did"*. The entry teaches that silver chloride
/// in 0.01 mol/L salt water dissolves nothing a bench could weigh, and the
/// cap dissolved it anyway, because it could not see the chloride.
///
/// For a salt of two monatomic ions the pure-water number IS a solubility
/// product in disguise. `Ksp = Π (ν_i · s0)^ν_i` from the measurement
/// itself, and the amount that can still dissolve into a solution already
/// holding those ions is the `s` that satisfies
/// `Π (c_i + ν_i · s)^ν_i = Ksp`. Nothing is curated and no constant is
/// introduced: the same reviewed figure answers both questions.
///
/// **Deliberately narrow.** Only `MₐXᵦ` where both elements appear in the
/// vessel's own solution as monatomic ions — silver chloride, halite,
/// sylvite. A polyatomic anion (carbonate, sulfate, hydroxide) cannot have
/// its product reconstructed from one mass figure without assuming which
/// species carries it, and guessing that is how a beaker of vinegar would
/// have suppressed chalk on the carbon in the acetate. Those keep the
/// pure-water cap they have always had, which is where nothing is
/// reported broken. Under-suppressing is today's behaviour; over-
/// suppressing would be a new invention.
///
/// `None` where the rule does not apply, and the caller keeps the
/// pure-water capacity.
fn common_ion_capacity(
    vessel: &Vessel,
    formula: &str,
    pure_water_moles: f64,
    litres: f64,
) -> Option<f64> {
    if litres <= 0.0 || pure_water_moles <= 0.0 {
        return None;
    }
    let parsed = crate::stoich::parse_formula(formula).ok()?;
    if let Some(dissolved) = dissolved_oxysalt_moles(vessel, &parsed) {
        // Only for a concentrated solution, where the salt's own ions are
        // the bulk of what is dissolved. The sparingly soluble oxysalts are
        // the aqueous engine's, by their solubility products.
        if pure_water_moles / litres > OXYSALT_LEDGER_MOLAR {
            return Some((pure_water_moles - dissolved).max(0.0));
        }
    }
    if parsed.charge != 0.0 || parsed.counts.len() != 2 {
        return None;
    }
    let stoichiometry: Vec<(String, f64)> = parsed
        .counts
        .iter()
        .map(|(el, n)| (el.clone(), *n))
        .collect();
    if stoichiometry
        .iter()
        .any(|(el, n)| el == "H" || el == "O" || *n <= 0.0)
    {
        return None;
    }
    // What the vessel already holds of each of those elements, counted
    // only where a MONATOMIC ion carries it. Acetate carries carbon and is
    // not carbonate; ammonium carries nitrogen and is not nitrate. An ion
    // that is one atom cannot be mistaken for another salt's anion.
    let present = |element: &str| -> f64 {
        vessel
            .contents
            .iter()
            .filter(|portion| portion.phase == Phase::Aqueous)
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                let ion = crate::stoich::parse_formula(data.formula).ok()?;
                (ion.charge != 0.0 && ion.counts.len() == 1 && ion.counts.contains_key(element))
                    .then(|| portion.moles.0 * ion.counts.get(element).copied().unwrap_or(0.0))
            })
            .sum()
    };
    let concentrations: Vec<f64> = stoichiometry
        .iter()
        .map(|(el, _)| present(el) / litres)
        .collect();
    if concentrations.iter().all(|c| *c <= 0.0) {
        return None;
    }
    let s0 = pure_water_moles / litres;
    let product = |s: f64| -> f64 {
        stoichiometry
            .iter()
            .zip(concentrations.iter())
            .map(|((_, nu), c)| (c + nu * s).powf(*nu))
            .product::<f64>()
    };
    let ksp = stoichiometry
        .iter()
        .map(|(_, nu)| (nu * s0).powf(*nu))
        .product::<f64>();
    if product(0.0) >= ksp {
        return Some(0.0);
    }
    if product(s0) <= ksp {
        return None;
    }
    // Monotone in `s`, so bisection converges and cannot pick a root that
    // is not there.
    let (mut lo, mut hi) = (0.0f64, s0);
    for _ in 0..80 {
        let mid = 0.5 * (lo + hi);
        if product(mid) < ksp {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(0.5 * (lo + hi) * litres)
}

/// The phase a bounded solute's undissolved part sits in: its own liquid
/// for a species whose standard phase is liquid (bromine), else solid.
pub fn undissolved_phase(data: &species::SpeciesData) -> Phase {
    if data.standard_phase == Phase::Liquid {
        Phase::Liquid
    } else {
        Phase::Solid
    }
}

fn undissolved_phase_of(solute: &SpeciesId) -> Phase {
    species::lookup(solute)
        .map(undissolved_phase)
        .unwrap_or(Phase::Solid)
}

/// What the saturation limit says about every solute with a reviewed one.
///
/// Before KID-7 this answered one question — how much more will dissolve —
/// against a single room-temperature number. That made hot water hold no
/// more sugar than cold water, so the one thing every crystal experiment is
/// run to show could not happen. It now reads the limit at the vessel's own
/// temperature and answers in both directions.
pub fn saturation_moves(vessel: &Vessel) -> Vec<SaturationMove> {
    let water_moles = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    if water_moles <= 0.0 {
        return Vec::new();
    }
    let water_ml = species::lookup_key(SOLVENT)
        .map(|water| water.liters_from_moles(Moles(water_moles)).0 * 1000.0)
        .unwrap_or(0.0);
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for portion in &vessel.contents {
        if !matches!(portion.phase, Phase::Solid | Phase::Liquid | Phase::Aqueous) {
            continue;
        }
        let Some(data) = species::lookup(&portion.species) else {
            continue;
        };
        // The undissolved phase is the species' own condensed phase: a
        // bounded LIQUID (bromine) dissolves from its liquid layer up to
        // its reviewed solubility exactly as a bounded solid does.
        let undissolved = undissolved_phase(data);
        if portion.phase == Phase::Liquid && undissolved != Phase::Liquid {
            continue;
        }
        if !seen.insert(portion.species.clone()) {
            continue;
        }
        // A salt with a measured curve is booked by its ions, and the engine
        // that takes it apart asks that curve itself.
        if crate::solubility::held_by_the_engine(&portion.species.0) {
            continue;
        }
        let Some(limit) = data.aqueous_solubility_at(vessel.temperature.0) else {
            continue;
        };
        if limit <= 0.0 {
            // A zero-solubility polymer or solid has no saturation claim to
            // make about a dispersed aqueous portion (gelatinised starch);
            // reporting it as supersaturated against 0 mol is false precision.
            continue;
        }
        let amount = |phase: Phase| {
            vessel
                .contents
                .iter()
                .filter(|p| p.species == portion.species && p.phase == phase)
                .map(|p| p.moles.0)
                .sum::<f64>()
        };
        // Lumps dissolve over time and take no part in an instant move.
        let solid =
            amount(undissolved) - crate::mineral_rate::held_moles(vessel, &portion.species.0);
        let curve = crate::crystallisation::curve_for(&portion.species.0)
            .filter(|curve| curve.runtime_admitted);
        let aqueous = match curve {
            Some(curve) => crate::crystallisation::dissolved_moles(vessel, curve),
            None => amount(Phase::Aqueous),
        };
        let pure_water_capacity = if curve.is_some()
            && crate::thermal_chemistry::teaching_solubility_g_per_100_ml(
                &portion.species.0,
                vessel.temperature.0,
            )
            .is_some()
        {
            // The teaching curve is stated per 100 g water like every
            // solubility curve in `crystallisation`; use the same water mass
            // so the saturation ledger and the cooling solver agree.
            let water_g = water_moles * crate::constants::WATER_MOLAR_MASS_G_PER_MOL;
            limit * water_g / 100.0 / data.molar_mass
        } else {
            limit * water_ml / 100.0 / data.molar_mass
        };
        // The same reviewed figure, answered in THIS solution rather than
        // in the pure water it was measured in.
        let capacity =
            match common_ion_capacity(vessel, data.formula, pure_water_capacity, water_ml / 1000.0)
            {
                // Suppressed below what a beaker could show. The bench has
                // nothing to claim and says nothing: a `Dissolved` event for
                // eleven nanomoles is the false precision `codex lint` caught,
                // and the honesty pass already has the sentence for a solid
                // that is sitting there. Note that this floor is only ever
                // reached by SUPPRESSION — in pure water `None` comes back and
                // the pure-water capacity stands however small it is, so the
                // traces #699 shipped (magnesium hydroxide, cupric oxide) are
                // untouched.
                Some(suppressed) if suppressed < crate::OBSERVABLE_MOLES => continue,
                Some(suppressed) => suppressed,
                None => pure_water_capacity,
            };
        // Iodine in iodide solution: the triiodide-enhanced capacity, the
        // same figure `starch_iodine::iodine_to_dissolve` dissolves to. A
        // liquid layer above the water holds its share of any solute it has a
        // coefficient for beside water that is saturated with it.
        let capacity = if portion.species.0 == "I2" {
            crate::iodine_chemistry::enhanced_capacity(vessel, capacity, water_ml / 1000.0)
        } else {
            capacity * (1.0 + crate::layers::capacity_ratio(vessel, &portion.species))
        };
        if aqueous > capacity + 1e-12 && undissolved == Phase::Liquid {
            // A liquid does not supersaturate: the excess is its own layer.
            out.push(SaturationMove::Separate(
                portion.species.clone(),
                Moles(aqueous - capacity),
            ));
            continue;
        }
        if aqueous > capacity + 1e-12 {
            // A seed is a crystal of the same solute already in the vessel.
            // Without one the solution stays where it is and says so; with
            // one it grows, which is the whole of rock candy. Far enough
            // past its limit it needs no crystal: dust and glass will do.
            if solid > 1e-12 || aqueous > UNSEEDED_LIMIT * capacity {
                out.push(SaturationMove::Crystallise(
                    portion.species.clone(),
                    Moles(aqueous - capacity),
                ));
            } else {
                out.push(SaturationMove::Supersaturated {
                    species: portion.species.clone(),
                    dissolved: Moles(aqueous),
                    capacity: Moles(capacity),
                });
            }
            continue;
        }
        let mut dissolves = solid.min((capacity - aqueous).max(0.0));
        // What its own chill would push out again never goes in.
        if let Some(curve) = curve {
            if let Some(room) =
                crate::crystallisation::dissolvable_moles_chilled(vessel, curve.salt, solid)
            {
                dissolves = dissolves.min(room);
            }
        } else if dissolves > 1e-15 {
            dissolves = crate::crystallisation::dissolving_until_chilled(
                vessel,
                data.key,
                dissolves,
                |kelvin, moles| {
                    data.aqueous_solubility_at(kelvin)
                        .is_some_and(|then| aqueous + moles <= capacity * then / limit)
                },
            );
        }
        if dissolves > 1e-15 {
            out.push(SaturationMove::Dissolve(
                portion.species.clone(),
                Moles(dissolves),
            ));
        }
    }
    out
}

/// Moles of `species` the vessel's liquid water could still dissolve, up to
/// the species' reviewed aqueous solubility (pure-water capacity; iodine
/// takes its triiodide-enhanced capacity, as in [`saturation_moves`]).
/// Zero without liquid water or without a reviewed solubility row, so a
/// product with no row keeps its own phase exactly as before.
///
/// A reaction that MAKES a bounded condensed product in water uses this to
/// book what dissolves as dissolved at birth: 1 mmol of bromine displaced
/// into 50 mL of water (capacity 33.6 g/L, HSDB) is bromine water, not a
/// separate liquid layer (2026-12-01 sweep, D7).
pub(crate) fn aqueous_room(vessel: &Vessel, species: &SpeciesId) -> f64 {
    let water_moles = vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    if water_moles <= 0.0 {
        return 0.0;
    }
    let Some(data) = species::lookup(species) else {
        return 0.0;
    };
    let Some(limit) = data.aqueous_solubility_at(vessel.temperature.0) else {
        return 0.0;
    };
    let water_ml = species::lookup_key(SOLVENT)
        .map(|water| water.liters_from_moles(Moles(water_moles)).0 * 1000.0)
        .unwrap_or(0.0);
    let pure = limit * water_ml / 100.0 / data.molar_mass;
    let capacity = if species.0 == "I2" {
        crate::iodine_chemistry::enhanced_capacity(vessel, pure, water_ml / 1000.0)
    } else {
        pure * (1.0 + crate::layers::capacity_ratio(vessel, species))
    };
    let dissolved = vessel
        .contents
        .iter()
        .filter(|portion| &portion.species == species && portion.phase == Phase::Aqueous)
        .map(|portion| portion.moles.0)
        .sum::<f64>();
    (capacity - dissolved).max(0.0)
}

fn rephase_lots(vessel: &mut Vessel, species: &SpeciesId, moles: Moles) {
    let mut remaining = moles.0;
    let mut split = Vec::new();
    for lot in vessel.lots.iter_mut().filter(|lot| {
        // A lump gives up solid only through `mineral_rate`, which has
        // already charged its lot for it.
        lot.species == *species && lot.phase == Phase::Solid && !crate::mineral_rate::is_lump(lot)
    }) {
        if remaining <= 1e-15 {
            break;
        }
        let moved = remaining.min(lot.moles.0);
        remaining -= moved;
        if moved >= lot.moles.0 - 1e-15 {
            lot.phase = Phase::Aqueous;
            lot.suspended_fraction = None;
        } else {
            lot.moles.0 -= moved;
            let mut aqueous = lot.clone();
            aqueous.moles = Moles(moved);
            aqueous.phase = Phase::Aqueous;
            aqueous.suspended_fraction = None;
            split.push(aqueous);
        }
    }
    vessel.lots.extend(split);
}

/// Freezing and boiling: the solvent is allowed to stop being a liquid.
///
/// Runs *after* the aqueous engine, because where a solution freezes
/// depends on what is dissolved in it, and only the speciation knows how
/// many particles that is. If the vessel turns out to be outside its
/// liquid range, the aqueous answer is **invalidated**. A block of ice does
/// not have a pH; when liquid remains, [`PhaseEquilibrator`] re-runs the
/// chemistry solver against that smaller solvent compartment before the
/// state is exposed. Pure ice removal stops at the explicit low-temperature
/// boundary where salt crystallisation and a solute-specific phase diagram
/// would be required.
pub struct StateEquilibrator;

/// The solvent. Every transition here is water's; a non-aqueous solvent is
/// a separate problem and says so rather than borrowing water's constants.
const SOLVENT: &str = "water";
/// Diagnostic tolerance for labeling a settled aqueous/ice boundary, K.
///
/// This matches the aqueous temperature iteration's resolution. It does not
/// authorize a temperature projection or skip a real water-phase transfer:
/// the phase pass must spend that energy, and chemistry must characterize
/// the resulting inventory before the coupled loop can finish.
pub const PHASE_COUPLED_TEMPERATURE_TOLERANCE_K: f64 = 0.05;

/// Physical transfer resolution, matching the retained-portion numerical floor.
/// OBSERVABLE_MOLES is a display threshold; using it here suppresses real
/// microtransfers and can leave coexistence several microkelvin off its root.
const PHASE_TRANSFER_RESOLUTION_MOLES: f64 = 1e-12;
/// The smallest transfer a pass proposes. The heat balance passes over changes
/// of 1e-12 mol, and the heat of a salt freezes a few times as much water, so
/// anything finer is that residue.
const PHASE_PROPOSAL_MOLES: f64 = 1e-11;

/// Where the vessel lands once a phase change has finished and there is
/// energy left over, K.
///
/// Spent AFTER the transfer, so it is spent over the phase the vessel is now
/// in. `before` is the fallback for a vessel that has nothing left to warm —
/// an open flask boiled dry — where dividing by what remains would turn a
/// rounding error into thousands of kelvin.
fn settle_from(vessel: &Vessel, threshold: f64, joules: f64, before: f64) -> f64 {
    if vessel.heat_capacity() > 1e-9 {
        // Integrated over the contents the vessel has now: the leftover is
        // spent against the real curve rather than divided by one value of
        // it.
        vessel.temperature_after_from(threshold, joules)
    } else {
        threshold + joules / before
    }
}

/// The liquidus a brine reaches once `freezing` moles of its solvent have
/// left as pure ice: the same solvent activity, re-evaluated at the molality
/// the smaller liquid compartment then has.
///
/// Pure ice is what leaves, so the particles all stay behind and their
/// molality rises by exactly the ratio of the water. φ is what carries
/// across that, which is why [`crate::states::SolventActivity`] is held as
/// an osmotic coefficient rather than as a water activity.
fn liquidus_after_freezing(
    freezing: f64,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    pressure_kpa: f64,
) -> f64 {
    // A pure solvent's liquidus remains defined when its last liquid freezes.
    if particle_moles <= 0.0 {
        return crate::states::transitions_with(activity, 0.0, pressure_kpa)
            .0
            .freezing_k;
    }
    let liquid_kg = (liquid_moles - freezing) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
    if liquid_kg <= 0.0 {
        return f64::NEG_INFINITY;
    }
    crate::states::transitions_with(activity, particle_moles / liquid_kg, pressure_kpa)
        .0
        .freezing_k
}

/// Ice melts into any solution above the lowest point of its salt, also into
/// one too strong for the activity model.
fn melting_floor(vessel: &Vessel, freezing: bool) -> f64 {
    crate::cryohydrate::floor_k(vessel)
        .filter(|_| !freezing)
        .unwrap_or(f64::NEG_INFINITY)
}

/// All admitted phase transfers use the same fusion authority as the liquidus,
/// down to where the solution's freezing curve ends.
fn water_fusion_enthalpy_at(temperature: f64, activity: crate::states::SolventActivity) -> f64 {
    crate::water_fusion::enthalpy_down_to(temperature, activity.coldest_k()).unwrap_or(f64::NAN)
}

/// Arithmetic uncertainty of the capped energy comparison, not permission to
/// discard heat. NASA9's large alternating terms require an absolute coefficient
/// scale; net sensible/latent heat alone would understate their cancellation.
fn cap_energy_roundoff_j(
    vessel: &Vessel,
    freezing: f64,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    temperature: f64,
) -> f64 {
    let absolute_cp = |data: &species::SpeciesData, phase, t0, t1| {
        crate::states::heat_capacity_curve(data, phase)
            .and_then(|curve| curve.absolute_cp_bound(t0, t1))
            .unwrap_or_else(|| {
                crate::states::constant_heat_capacity_in(data.key, phase, data.heat_capacity).abs()
            })
    };
    let now = vessel.temperature.0;
    let reference = crate::states::WATER_FREEZING_K;
    let water = species::lookup(&SpeciesId::new(SOLVENT)).expect("registered water solvent");
    let phase_cp = absolute_cp(water, Phase::Liquid, temperature, reference)
        + absolute_cp(water, Phase::Solid, temperature, reference);
    let latent_scale =
        crate::states::WATER_H_FUS.abs() + (temperature - reference).abs() * phase_cp;
    let mut sensible_cp = crate::plastics::unresolved_heat_capacity(vessel).abs();
    let mut segments = 0;
    for portion in &vessel.contents {
        if let Some(data) = species::lookup(&portion.species) {
            let cv = if portion.phase == Phase::Gas && vessel.is_sealed() {
                crate::constants::GAS_CONSTANT
            } else {
                0.0
            };
            sensible_cp += portion.moles.0.abs()
                * (absolute_cp(
                    data,
                    portion.phase,
                    now.min(temperature),
                    now.max(reference),
                ) + cv);
            segments += crate::states::heat_capacity_curve(data, portion.phase)
                .map_or(1, |curve| curve.intervals.len());
        }
    }
    // Includes each primitive's <64 arithmetic operations, endpoint clamps,
    // fusion subtraction and actual inventory/interval summations. ln1p's
    // integrated absolute scale is bounded by |span|/min(T), as in the Cp
    // envelope. This is a conservative floating-point guard, not calibration.
    let operations = (256 + 16 * segments) as f64;
    let gamma = operations * f64::EPSILON / (1.0 - operations * f64::EPSILON);
    let scale = (temperature - now).abs() * sensible_cp + freezing.abs() * latent_scale;
    let remaining = liquid_moles - freezing;
    if remaining <= 0.0 {
        return f64::INFINITY;
    }
    // The subtraction forming the cap is conditioned by INITIAL water, not
    // merely by the small transferred amount. Propagate it through molality
    // and the liquidus: |dT/d ln L| <= T² R/Hfus * phi*particles/L.
    // For Raoult, particles/(L+particles) <= particles/L.
    let input_gamma = 64.0 * f64::EPSILON;
    let amount_error = input_gamma * (liquid_moles.abs() + remaining.abs());
    let log_activity_scale =
        activity.osmotic_coefficient.unwrap_or(1.0).abs() * particle_moles.abs() / remaining;
    let temperature_error = input_gamma * temperature.abs()
        + crate::water_fusion::temperature_sensitivity_down_to(temperature, activity.coldest_k())
            .unwrap_or(f64::INFINITY)
            * log_activity_scale
            * (input_gamma + amount_error / remaining);
    gamma * scale
        + amount_error * latent_scale
        + temperature_error * (sensible_cp + freezing.abs() * phase_cp)
}

/// Solve coexistence and energy together in the amount of pure water moved.
/// `freezing` selects liquid -> ice; melting uses the same residual with
/// the sign reversed. Solute particles stay in the liquid compartment.
///
/// At a candidate liquidus T, the initial inventory costs its full integrated
/// sensible heat to reach T. Moving x moles then changes phase enthalpy by
/// -x*ΔH_fus(T) for freezing, or +x*ΔH_fus(T) for melting. Their sum must be
/// zero. No trial material mutation, synthetic heat or constant-Cp temperature
/// approximation enters the crossing. The bracket is the available phase,
/// limited only by the declared brine model boundary.
fn self_consistent_phase_transfer(
    vessel: &Vessel,
    allowed: f64,
    freezing: bool,
    liquid_moles: f64,
    particle_moles: f64,
    activity: crate::states::SolventActivity,
    pressure_kpa: f64,
) -> f64 {
    if allowed.is_nan() || allowed <= 0.0 {
        return allowed.max(0.0);
    }
    let direction = if freezing { 1.0 } else { -1.0 };
    let floor = melting_floor(vessel, freezing);
    let gap = |amount: f64| {
        let transfer = direction * amount;
        let temperature = liquidus_after_freezing(
            transfer,
            liquid_moles,
            particle_moles,
            activity,
            pressure_kpa,
        )
        .max(floor);
        direction
            * (vessel.energy_between(vessel.temperature.0, temperature)
                - transfer * water_fusion_enthalpy_at(temperature, activity))
    };
    if gap(allowed) >= 0.0 {
        return allowed;
    }
    if gap(0.0) <= 0.0 {
        return 0.0;
    }
    let (mut lo, mut hi) = (0.0, allowed);
    for _ in 0..50 {
        let mid = 0.5 * (lo + hi);
        if gap(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Where this vessel's water freezes and boils, and which model set the
/// boiling point.
///
/// Exactly what [`StateEquilibrator`] asks itself before it decides whether
/// anything has changed state, and therefore exactly the plateau that
/// arrives in `state_changed.at` when something does. Public because the
/// scene has to carry the same number as a STANDING value: a vessel sitting
/// at 350 K under a partial vacuum is boiling, and a renderer that only
/// hears about it at the moment of transition has to fall back on pure
/// water at one atmosphere in between.
pub fn vessel_transitions(
    vessel: &Vessel,
) -> (crate::states::Transitions, crate::states::BoilingRoute) {
    let (speciated, unspeciated) = dissolved_particles(vessel);
    let activity = solvent_activity_of(vessel, speciated, unspeciated);
    let particles = speciated + unspeciated;
    let pressure_kpa = vessel.pressure.0 / 1000.0;
    let (cold, measured) = crate::cryohydrate::guide(vessel, activity, particles);
    if vessel.temperature.0 <= crate::states::WATER_FREEZING_K {
        let (mut t, route) = crate::states::transitions_with(cold, measured, pressure_kpa);
        BoilingCurve::of(vessel, &t).apply(&mut t);
        return (t, route);
    }
    let (mut t, route) = crate::states::transitions_with(activity, particles, pressure_kpa);
    BoilingCurve::of(vessel, &t).apply(&mut t);
    t.freezing_k = cold.freezing_k(measured);
    (t, route)
}

/// Where the bench hands the boiling point over from the solvent-activity
/// model to boiling points measured on the dissolved ions.
///
/// Raoult's law is kept while the solution is dilute, an ion-interaction
/// answer while its ionic strength is one its fit was made for. Between the
/// two ends the answer moves over smoothly, so that boiling a solution down
/// crosses no step.
const MEASURED_BOILING_FROM: (f64, f64) = (0.5, 1.0);
const MEASURED_BOILING_FROM_PITZER: (f64, f64) = (6.0, 9.0);

/// How the boiling point of this vessel's water depends on how much of the
/// water is left.
struct BoilingCurve {
    solvent: crate::states::SolventActivity,
    /// Dissolved particles, mol.
    particles: f64,
    solutes: Option<crate::electrolyte::Solutes>,
    pressure_shift: f64,
    water: f64,
    /// What leaves with the steam, and the course that takes.
    leaving: Option<crate::steam::Solution>,
    course: std::cell::OnceCell<crate::steam::Course>,
    /// The vessel, where something in it can reach the end of its solubility.
    salts: Option<Vessel>,
}

/// Rounds in which the boiling point and what is dissolved there settle.
const SATURATION_ROUNDS: usize = 4;

/// The solution once some of its water has boiled away.
struct Held<'a> {
    solutes: Option<std::borrow::Cow<'a, crate::electrolyte::Solutes>>,
    /// Dissolved particles, mol.
    particles: f64,
    /// Liquid water, less what went into crystals, mol.
    water: f64,
    crystals: Vec<crate::solubility::Crystals>,
}

impl Held<'_> {
    fn less(&mut self, key: &str, moles: f64) {
        if moles > 0.0 {
            self.particles = (self.particles - moles).max(0.0);
            if let Some(solutes) = &mut self.solutes {
                solutes.to_mut().less(key, moles);
            }
        }
    }
}

fn liquid_solvent_moles(vessel: &Vessel) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid)
        .map(|p| p.moles.0)
        .sum()
}

/// One reading of a [`BoilingCurve`].
#[derive(Clone, Copy)]
struct Boil {
    k: f64,
    elevation: f64,
    /// Read from boiling points measured at this concentration.
    measured: bool,
    /// Inside the range of whichever model answered.
    within: bool,
}

impl BoilingCurve {
    fn of(vessel: &Vessel, t: &crate::states::Transitions) -> Self {
        let water = liquid_solvent_moles(vessel);
        let dissolves = |row: &crate::solubility::Row| row.dissolved_moles(vessel) > 1e-9;
        let salts = crate::solubility::rows().iter().any(dissolves);
        Self {
            solvent: t.solvent,
            particles: t.solute_molality * water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL,
            solutes: crate::electrolyte::Solutes::of(vessel),
            pressure_shift: t.pressure_shift_k,
            water,
            leaving: crate::steam::Solution::of(vessel),
            course: std::cell::OnceCell::new(),
            salts: salts.then(|| vessel.clone()),
        }
    }

    fn pure(&self) -> bool {
        self.particles <= 0.0 && self.solutes.is_none()
    }

    /// The boiling point with `water` moles left.
    fn at(&self, water: f64) -> Boil {
        let Some(on_the_way) = self.on_the_way(water) else {
            return self.of_water(water, &[]);
        };
        let mut boil = self.of_water(water, &on_the_way.gone);
        boil.k -= on_the_way.lowered;
        boil.elevation -= on_the_way.lowered;
        boil
    }

    /// Where the solution has got to with `water` moles left, if anything
    /// leaves it but water.
    fn on_the_way(&self, water: f64) -> Option<crate::steam::Point> {
        let leaving = self.leaving.as_ref()?;
        let course = self
            .course
            .get_or_init(|| leaving.course(&|water, gone| self.raised(water, gone)));
        Some(course.at(water))
    }

    fn raised(&self, water: f64, gone: &[f64]) -> crate::steam::Raised {
        let boil = self.of_water(water, gone);
        let held = self.held(water, gone, boil.k);
        crate::steam::Raised {
            dissolved: boil.elevation,
            pressure: self.pressure_shift,
            crystallised: held
                .crystals
                .iter()
                .filter_map(|out| Some((out, crate::solubility::row_for(&out.solid.0)?)))
                .flat_map(|(out, row)| {
                    row.ions
                        .iter()
                        .map(|(ion, count)| (ion.clone(), out.moles.0 * count))
                })
                .collect(),
        }
    }

    /// What `steam` moles of the water take with them.
    fn carried(&self, steam: f64) -> crate::steam::Carried {
        self.leaving
            .as_ref()
            .map_or_else(Default::default, |leaving| {
                leaving.carried(steam, &|water, gone| self.raised(water, gone))
            })
    }

    /// What is dissolved in `water` moles of the water, boiling at `k`, once
    /// so much of each thing that leaves is gone and what the rest cannot
    /// hold has crystallised.
    fn held(&self, water: f64, gone: &[f64], k: f64) -> Held<'_> {
        use std::borrow::Cow;
        let mut held = Held {
            solutes: self.solutes.as_ref().map(Cow::Borrowed),
            particles: self.particles,
            water,
            crystals: Vec::new(),
        };
        let mut left = self.salts.clone();
        let leaving = self
            .leaving
            .as_ref()
            .filter(|_| gone.iter().any(|n| *n > 0.0));
        for ((key, hydrogen), moles) in leaving.iter().flat_map(|l| l.leaving()).zip(gone) {
            held.less(key, *moles);
            held.less("H+", hydrogen * moles);
            if let Some(vessel) = &mut left {
                vessel.withdraw_phase(&SpeciesId::new(key), Moles(*moles), Phase::Aqueous);
                let hydrogen = Moles(hydrogen * moles);
                vessel.withdraw_phase(&SpeciesId::new("H+"), hydrogen, Phase::Aqueous);
            }
        }
        let Some(mut vessel) = left else { return held };
        vessel.temperature = Kelvin(k);
        for portion in &mut vessel.contents {
            if portion.species.0 == SOLVENT && portion.phase == Phase::Liquid {
                portion.moles.0 *= water / self.water;
            }
        }
        held.crystals = crate::solubility::crystallise(&mut vessel);
        if !held.crystals.is_empty() {
            held.water = liquid_solvent_moles(&vessel);
            let row = |out: &crate::solubility::Crystals| crate::solubility::row_for(&out.solid.0);
            for (out, row) in held
                .crystals
                .clone()
                .iter()
                .filter_map(|c| Some((c, row(c)?)))
            {
                for (ion, count) in &row.ions {
                    held.less(ion, out.moles.0 * count);
                }
            }
        }
        held
    }

    /// Where the dissolved matter puts the water's own boiling point, with
    /// `water` moles of it left and so much gone of each thing that leaves.
    /// A solution that is saturated boils no hotter for losing more water.
    fn of_water(&self, water: f64, gone: &[f64]) -> Boil {
        let mut k = crate::states::WATER_BOILING_K + self.pressure_shift;
        for _ in 0..SATURATION_ROUNDS {
            let held = self.held(water, gone, k);
            let boil = self.of_solution(&held);
            if held.crystals.is_empty() || (boil.k - k).abs() < 0.01 {
                return boil;
            }
            k = boil.k;
        }
        self.of_solution(&self.held(water, gone, k))
    }

    /// The crystals there are with `water` moles left at `k`, and the heat
    /// they gave back, J.
    fn crystal_heat_j(&self, water: f64, k: f64) -> f64 {
        if self.salts.is_none() {
            return 0.0;
        }
        let gone = self
            .on_the_way(water)
            .map_or(Vec::new(), |point| point.gone);
        let price = |out: &crate::solubility::Crystals| {
            let kj = crate::crystallisation::dissolution_enthalpy_kj(&out.solid.0);
            out.moles.0 * kj.unwrap_or(0.0) * 1000.0
        };
        self.held(water, &gone, k).crystals.iter().map(price).sum()
    }

    fn of_solution(&self, held: &Held<'_>) -> Boil {
        let water = held.water;
        let solutes = held.solutes.as_deref();
        let kg = water.max(1e-12) * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let molality = held.particles / kg;
        // Past its range the activity model is held at the range's edge:
        // a real solution goes on boiling there, only a little hotter.
        let modelled = crate::states::boiling_point_from_activity(
            self.solvent
                .water_activity(molality.min(self.solvent.ceiling_molality)),
        ) - crate::states::WATER_BOILING_K;
        let modelled_within = self.solvent.covers(molality);
        let measured = solutes.and_then(|solutes| {
            let ((from, to), strength) = match self.solvent.route() {
                crate::states::ActivityRoute::IonInteraction => {
                    (MEASURED_BOILING_FROM_PITZER, solutes.ionic_strength(water))
                }
                crate::states::ActivityRoute::IdealSolution => (
                    MEASURED_BOILING_FROM,
                    solutes.equivalents_per_kg(water) + solutes.molecules_per_kg(water),
                ),
            };
            let share = ((strength - from) / (to - from)).clamp(0.0, 1.0);
            (share > 0.0).then_some(())?;
            let reading = solutes.boiling_activity(water)?;
            let rise = crate::states::boiling_point_from_activity(reading.ln_water_activity.exp())
                - crate::states::WATER_BOILING_K;
            Some((share, rise, reading.measured))
        });
        let (elevation, measured, within) = match measured {
            Some((share, rise, inside)) => (
                modelled + share * (rise - modelled),
                share >= 1.0 && inside,
                if share >= 1.0 {
                    inside
                } else {
                    modelled_within
                },
            ),
            None => (modelled, false, modelled_within),
        };
        Boil {
            k: crate::states::WATER_BOILING_K + elevation + self.pressure_shift,
            elevation,
            measured,
            within,
        }
    }

    /// Put the reading at the vessel's own concentration into `t`.
    fn apply(&self, t: &mut crate::states::Transitions) {
        if self.pure() || self.water <= 0.0 {
            return;
        }
        let now = self.of_water(self.water, &[]);
        let lowered = self.leaving.as_ref().map_or(0.0, |leaving| {
            leaving.lowered(&self.raised(self.water, &[]))
        });
        t.boiling_k = now.k - lowered;
        t.boiling_measured = now.measured;
    }

    /// Why the boiling point with `water` moles left is not a measured one.
    fn out_of_range_reason(&self, water: f64) -> Phrase {
        let kg = water * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        match self
            .solutes
            .as_ref()
            .filter(|solutes| solutes.has_ions() && solutes.boiling_activity(water).is_some())
        {
            Some(solutes) => Phrase::new(
                "not-modeled.boiling-beyond-measurements",
                "how high the boiling point of this solution goes. It holds {strength} mol of dissolved charge per kilogram of water, more than the measured boiling points reach, so the bench keeps the last value it can stand for and the real liquid may boil hotter",
                vec![(
                    "strength".to_string(),
                    Slot::number(format!("{:.0}", solutes.equivalents_per_kg(water))),
                )],
            ),
            None => self.solvent.out_of_range_reason(self.particles / kg),
        }
    }

    /// What the solution holds beyond its parts with `water` moles left, on
    /// top of what `booked` had for it with all of them.
    fn heat_with(
        &self,
        water: f64,
        k: f64,
        booked: crate::hmix::SolutionHeat,
    ) -> crate::hmix::SolutionHeat {
        let Some(solutes) = &self.solutes else {
            return booked;
        };
        let gone = self
            .on_the_way(water)
            .map_or(Vec::new(), |point| point.gone);
        let left = self.held(water, &gone, k);
        let now = left
            .solutes
            .as_deref()
            .unwrap_or(solutes)
            .heat_with(left.water);
        let then = solutes.heat_with(self.water);
        crate::hmix::SolutionHeat {
            held_j: booked.held_j + now.held_j - then.held_j,
            capacity_j_per_k: booked.capacity_j_per_k + now.capacity_j_per_k
                - then.capacity_j_per_k,
        }
    }

    /// How much of the water boils away for the energy above the boiling
    /// point to be spent, and the reading of what is left. The rest is
    /// stronger and boils hotter, and drawing water out of a strong solution
    /// costs its heat of dilution again, so the three are found together.
    fn boil_off(&self, vessel: &Vessel, now: f64) -> f64 {
        if self.pure() {
            let k = self.at(self.water).k;
            return (vessel.energy_between(k, now) / water_vaporisation_j(k, false))
                .min(self.water);
        }
        let booked = vessel.solution_heat();
        let spare = |gone: f64| {
            let left = self.water - gone;
            let k = self.at(left).k;
            vessel.energy_between(k, now)
                - gone * water_vaporisation_j(k, false)
                - (self.heat_with(left, k, booked).at(k) - booked.at(k))
                + self.crystal_heat_j(left, k)
                - self.on_the_way(left).map_or(0.0, |point| point.heat_j)
        };
        if spare(0.0) <= 0.0 {
            return 0.0;
        }
        let (mut low, mut high) = (0.0, self.water);
        if spare(self.water * (1.0 - 1e-9)) >= 0.0 {
            return self.water;
        }
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if spare(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        0.5 * (low + high)
    }
}

/// Heat to vaporise a mole of water at `t_k`, J: the value at the normal
/// boiling point carried along the two phases' own heat capacities, so that
/// boiling a flask and condensing it again returns every joule. Gas in a
/// rigid flask is warmed at constant volume, as the vessel's ledger does.
fn water_vaporisation_j(t_k: f64, rigid: bool) -> f64 {
    let reference = crate::states::WATER_BOILING_K;
    let Some(water) = species::lookup(&SpeciesId::new(SOLVENT)) else {
        return crate::states::WATER_H_VAP;
    };
    let warmed = |phase| crate::states::enthalpy_between(water, phase, reference, t_k);
    let expansion = if rigid {
        crate::constants::GAS_CONSTANT * (t_k - reference)
    } else {
        0.0
    };
    (crate::states::WATER_H_VAP + warmed(Phase::Gas) - expansion - warmed(Phase::Liquid)).max(1.0)
}

/// What `steam` moles of a vessel's water take with them, boiled off by a
/// hotplate.
pub(crate) fn carried_by_steam(vessel: &Vessel, steam: f64) -> crate::steam::Carried {
    let (t, _) = vessel_transitions(vessel);
    BoilingCurve::of(vessel, &t).carried(steam)
}

/// The boiling point of water in a vessel open to the room, K. `None` when it
/// is closed, holds no liquid water, or lies outside the solvent model.
pub(crate) fn open_water_boils_at(vessel: &Vessel) -> Option<f64> {
    let open = matches!(vessel.headspace, crate::vessel::Headspace::Open);
    let wet = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid && p.moles.0 > 1e-12);
    if !(open && wet) {
        return None;
    }
    let (t, _) = vessel_transitions(vessel);
    (t.within_model_range() && t.boiling_k.is_finite()).then_some(t.boiling_k)
}

/// Say that `moles` of water have boiled out of an open vessel, `raised` K above the boiling point of pure water for
/// what is dissolved in it. The water and its latent heat are already booked.
pub(crate) fn book_open_steam(
    vessel: &mut Vessel,
    moles: Moles,
    boiling_k: f64,
    raised: f64,
    events: &mut Vec<Event>,
) {
    if moles.0 <= crate::OBSERVABLE_MOLES {
        return;
    }
    let solvent = SpeciesId::new(SOLVENT);
    events.push(Event::GasEvolved {
        vessel: vessel.id,
        species: solvent.clone(),
        moles,
    });
    events.push(Event::state_changed(
        vessel.id,
        solvent,
        Phase::Liquid,
        Phase::Gas,
        Kelvin(boiling_k),
        raised,
        moles,
    ));
    if let Some(ph) = vessel.solution.as_ref().map(|s| s.ph) {
        if ph.is_finite() {
            vessel.last_settled_ph = Some(ph);
        }
    }
    vessel.solution = None;
}

/// The solvent's activity as the speciation that answered reports it.
///
/// **P3s, 2026-09-11.** The colligative relation used to be ΔT = K·m, and
/// the particle count was never the part that was wrong: at one molal the
/// dilute law read −3.72 °C against a measured −3.4 while counting exactly
/// the two particles a mole of sodium chloride really makes. What was
/// missing is this — the solvent's own activity — and PLAN's P3s item said
/// so from the beginning ("PHREEQC gives us the osmotic coefficient
/// already").
///
/// It is taken **only from an ion-interaction speciation**, and the reason
/// is written out in [`crate::states::SolventActivity`]: `pitzer.dat`
/// computes a solvent activity from fitted virial coefficients, while the
/// Debye–Hückel datasets report PHREEQC's hard-coded `1 − 0.017·Σm`
/// placeholder, which contains no information about what is dissolved. So
/// the activity is believed when the model that produced it is one, and
/// Raoult's law stands in otherwise — declared as ideal rather than dressed
/// up as measured.
///
/// The water activity arrives in the ordinary species distribution, as the
/// `H2O` row's activity: it has been on the wire and in the replay cache
/// all along, so native and wasm read one number and no new plumbing was
/// needed to reach it.
pub fn vessel_solvent_activity(vessel: &Vessel) -> crate::states::SolventActivity {
    let (speciated, unspeciated) = dissolved_particles(vessel);
    solvent_activity_of(vessel, speciated, unspeciated)
}

/// [`vessel_solvent_activity`] for a caller that has already counted the
/// particles — the whole of the hot path has, and counting them twice per
/// step to ask two questions about the same solution is the kind of waste
/// `OPT-5` exists to keep out.
fn solvent_activity_of(
    vessel: &Vessel,
    speciated: f64,
    unspeciated: f64,
) -> crate::states::SolventActivity {
    let ideal = crate::states::SolventActivity::ideal();
    let Some(info) = vessel.solution.as_ref() else {
        return ideal;
    };
    // A second speciation, made on an ion-interaction dataset for this one
    // number because the dataset that answered the chemistry could not
    // supply it, is believed on exactly the same terms as a first one — and
    // it carries its OWN molality and ionic strength, because those are the
    // state its a_w belongs to. Reading it first is what makes a tenth-molal
    // brine a modelled solution rather than an ideal one; see
    // `crate::states::SolventActivity` for when it is asked for.
    //
    // φ is then applied at the bench's OWN particle count, which is the
    // census `dissolved_particles` takes from the dataset that answered the
    // chemistry, not from the one that answered the activity. That is
    // deliberate and it is the same thing `with_unspeciated` does for a
    // sugar: φ is a ratio between a real solvent and an ideal one, and it
    // is far less sensitive to which speciation counted the ions than a_w
    // itself is. For the case this exists for the two counts agree anyway —
    // neither dataset pairs Na+ with Cl-. A solution where they disagreed
    // materially would be one with substantial complexation, and those are
    // concentrated enough to route to `pitzer` for the chemistry in the
    // first place, where no second solve happens at all.
    if let Some(second) = info.solvent_activity.as_ref() {
        return crate::states::SolventActivity::from_speciation(
            second.water_activity,
            second.particle_molality,
            second.ionic_strength,
        )
        .with_unspeciated(speciated, unspeciated);
    }
    let ion_interaction = info.provenance.as_ref().is_some_and(|provenance| {
        provenance
            .model
            .starts_with(crate::states::ION_INTERACTION_MODEL_PREFIX)
    });
    if !ion_interaction {
        return ideal;
    }
    let Some(water) = info.species.iter().find(|species| species.name == "H2O") else {
        return ideal;
    };
    // φ belongs to the molality the speciation itself solved at, which is
    // the speciated particles alone — a sucrose no database carries was
    // never in the solve that produced this activity and must not be
    // divided into it.
    crate::states::SolventActivity::from_speciation(water.activity, speciated, info.ionic_strength)
        .with_unspeciated(speciated, unspeciated)
}

/// Dissolved particles, split by whether an aqueous engine counted them:
/// `(speciated, unspeciated)`, both mol per kg of the vessel's liquid water.
fn dissolved_particles(vessel: &Vessel) -> (f64, f64) {
    let speciated: f64 = vessel.solution.as_ref().map_or(0.0, |info| {
        info.particle_molality.unwrap_or_else(|| {
            info.species
                .iter()
                .filter(|species| species.name != "H2O")
                .map(|species| species.molality)
                .sum()
        })
    });
    // A colligative property counts particles, and the commonest particle
    // a kitchen dissolves is one no aqueous engine lists: sucrose is a
    // non-electrolyte, so there is no PHREEQC species for it and the
    // speciation that reports the ionic strength cannot report it either.
    // Reading that silence as "no solute" made 20 g of sugar in 100 mL boil
    // at exactly 100.0 °C — the one temperature a sugar solution does not
    // boil at — while the engine already held every constant needed to say
    // 100.3 °C.
    //
    // Only species the registry itself marks as dissolving without
    // speciation are added, which is the registry's own statement that no
    // engine has already counted them; a flag left set after an engine
    // gains the species would double-count it, and belongs fixed in the
    // data rather than guessed at here.
    let solvent = SpeciesId::new(SOLVENT);
    let water_kg = vessel
        .contents
        .iter()
        .filter(|p| p.species == solvent && p.phase == Phase::Liquid)
        .map(|p| p.moles.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL)
        .sum::<f64>();
    if water_kg <= 0.0 {
        return (speciated, 0.0);
    }
    let water_ml = species::lookup(&solvent)
        .map(|water| {
            water
                .liters_from_moles(Moles(
                    water_kg / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL,
                ))
                .0
                * 1000.0
        })
        .unwrap_or(0.0);
    let unspeciated: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.species != solvent)
        .filter_map(|p| {
            let data = species::lookup(&p.species)?;
            if !data.dissolves_without_speciation {
                return None;
            }
            // Only what actually went into solution counts. Sugar past its
            // solubility is sitting on the bottom of the beaker, and a
            // crystal on the bottom raises nothing.
            let dissolved = match data.aqueous_solubility_at(vessel.temperature.0) {
                Some(limit) => p.moles.0.min(limit * water_ml / 100.0 / data.molar_mass),
                None => p.moles.0,
            };
            Some(dissolved / water_kg)
        })
        .sum();
    // No engine answers for a liquid far above its boiling point, where a
    // burner's heat has put it before the steam takes that off again. What is
    // dissolved there is still in the inventory, ion by ion, or as a whole
    // salt that no engine has split yet.
    let too_hot = vessel.temperature.0 > crate::states::WATER_BOILING_K;
    let speciated = if vessel.solution.is_some() || !too_hot {
        speciated
    } else {
        let booked = |p: &&crate::vessel::Portion| {
            p.phase == Phase::Aqueous
                && p.species != solvent
                && species::lookup(&p.species).is_none_or(|d| !d.dissolves_without_speciation)
        };
        let moles: f64 = vessel
            .contents
            .iter()
            .filter(booked)
            .map(|p| {
                let ions = crate::solubility::row_for(&p.species.0)
                    .map_or(1.0, |row| row.ions.iter().map(|(_, n)| n).sum());
                p.moles.0 * ions
            })
            .sum();
        moles / water_kg
    };
    (speciated, unspeciated)
}

fn water_saturation_kpa(t_k: f64) -> Option<f64> {
    crate::states::solvent_row()?
        .saturation_pressure_kpa(Kelvin(t_k).to_celsius())
        .ok()
}

/// Where water heated in a rigid closed vessel comes to rest, K.
///
/// The steam cannot leave, so heat above the resting temperature makes just
/// enough of it that its own pressure is the saturation pressure there:
/// `(n + q(T)/ΔHvap(T))·R·T/V = p_sat(T)`. Trapped air adds to the gauge and
/// changes nothing here. `now` comes back when the steam already holds the
/// water. `None` when the vessel is not rigid and closed, is not above water's
/// one-atmosphere boiling point, or would settle above the saturation fits.
/// The same balance on the way down is [`condense`].
fn closed_boil_k(
    vessel: &Vessel,
    solvent: &SpeciesId,
    liquid_moles: f64,
    now: f64,
    elevation_k: f64,
) -> Option<f64> {
    let crate::vessel::Headspace::Sealed { volume } = vessel.headspace else {
        return None;
    };
    let normal = crate::states::WATER_BOILING_K + elevation_k;
    let steam = steam_moles(vessel, solvent);
    if !(volume.0 > 0.0 && now > normal) {
        return None;
    }
    // kPa of steam beyond what holds the water, falling with temperature.
    let excess = |t: f64| {
        let made =
            (vessel.energy_between(t, now) / water_vaporisation_j(t, true)).min(liquid_moles);
        let pressure = (steam + made) * crate::constants::GAS_CONSTANT * t / volume.0;
        water_saturation_kpa(t - elevation_k).map(|held| pressure - held)
    };
    let mut high = now;
    match excess(high) {
        Some(over) if over >= 0.0 => return Some(now),
        Some(_) => {}
        None => {
            let (_, limit_c) = crate::states::solvent_row()?
                .vapour_pressure
                .as_ref()?
                .correlation
                .valid_range()?;
            high = Kelvin::from_celsius(limit_c).0 + elevation_k - 1e-6;
            if high >= now || excess(high)? >= 0.0 {
                return None;
            }
        }
    }
    let mut low = normal;
    if excess(low)? <= 0.0 {
        return Some(low);
    }
    for _ in 0..60 {
        let mid = 0.5 * (low + high);
        if excess(mid)? > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    Some(0.5 * (low + high))
}

fn steam_moles(vessel: &Vessel, solvent: &SpeciesId) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| p.species == *solvent && p.phase == Phase::Gas)
        .map(|p| p.moles.0)
        .sum()
}

/// Steam a closed vessel's water takes back at `t_k`, mol, or `None` when
/// there is none to take or the vessel keeps no headspace.
///
/// In a flask of fixed volume the water vapour may stand at its saturation
/// pressure; under a piston it may hold that share of the total pressure,
/// which is no limit at all above the boiling point.
fn condensing_moles(
    vessel: &Vessel,
    solvent: &SpeciesId,
    t_k: f64,
    elevation_k: f64,
) -> Option<f64> {
    let steam = steam_moles(vessel, solvent);
    if steam <= 0.0 {
        return None;
    }
    let held = water_saturation_kpa((t_k - elevation_k).max(crate::states::WATER_FREEZING_K))?;
    let allowed = match vessel.headspace {
        crate::vessel::Headspace::Sealed { volume } if volume.0 > 0.0 => {
            held * volume.0 / (crate::constants::GAS_CONSTANT * t_k)
        }
        crate::vessel::Headspace::PressureControlled { pressure, .. } => {
            let total = pressure.0 / 1000.0;
            if held >= total {
                return None;
            }
            (vessel.gas_moles().0 - steam).max(0.0) * held / (total - held)
        }
        _ => return None,
    };
    (steam > allowed).then_some(steam - allowed)
}

/// Steam under a lid that its water no longer holds up turns back to liquid.
///
/// The heat of vaporisation it returns warms the vessel, so the amount and
/// the temperature are one balance: `q(T) = n(T)·ΔHvap(T)`, with `n(T)` the
/// steam above saturation at `T`. A vessel held by a bath stays where the bath
/// is and gives that heat away.
fn condense(vessel: &mut Vessel) -> Option<Event> {
    let solvent = SpeciesId::new(SOLVENT);
    let now = vessel.temperature.0;
    if steam_moles(vessel, &solvent) <= 0.0 {
        return None;
    }
    let wet = vessel
        .contents
        .iter()
        .any(|p| p.species == solvent && p.phase == Phase::Liquid);
    let elevation = if wet {
        vessel_transitions(vessel).0.boiling_elevation()
    } else {
        0.0
    };
    let rigid = matches!(vessel.headspace, crate::vessel::Headspace::Sealed { .. });
    let amount = |t: f64| condensing_moles(vessel, &solvent, t, elevation).unwrap_or(0.0);
    let settled = if matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic) {
        // Heat the condensing steam gives beyond what warming to `t` takes.
        let spare =
            |t: f64| amount(t) * water_vaporisation_j(t, rigid) - vessel.energy_between(now, t);
        if spare(now) <= 0.0 {
            return None;
        }
        let (mut low, mut step) = (now, 1.0);
        let mut high = loop {
            let trial = low + step;
            if spare(trial) <= 0.0 {
                break trial;
            }
            (low, step) = (trial, step * 2.0);
        };
        for _ in 0..60 {
            let mid = 0.5 * (low + high);
            if spare(mid) > 0.0 {
                low = mid;
            } else {
                high = mid;
            }
        }
        0.5 * (low + high)
    } else {
        now
    };
    let condensed = amount(settled);
    if condensed <= crate::OBSERVABLE_MOLES {
        return None;
    }
    vessel.withdraw_phase(&solvent, Moles(condensed), Phase::Gas);
    vessel.deposit(solvent.clone(), Moles(condensed), Phase::Liquid);
    vessel.temperature = Kelvin(settled);
    vessel.refresh_pressure();
    // The water grew, so whatever was solved for described less of it.
    vessel.solution = None;
    Some(Event::state_changed(
        vessel.id,
        solvent,
        Phase::Gas,
        Phase::Liquid,
        Kelvin(settled),
        0.0,
        Moles(condensed),
    ))
}

/// Let water that has just lost its lid boil down to the boiling point.
pub(crate) fn flash_after_burst(vessel: &mut Vessel) -> Vec<Event> {
    StateEquilibrator.equilibrate(vessel).unwrap_or_default()
}

fn condensed_inventory(vessel: &Vessel) -> impl Iterator<Item = &crate::vessel::Portion> {
    vessel
        .contents
        .iter()
        .filter(|portion| portion.phase != Phase::Gas)
}

fn retained_brine_notice(vessel: &mut Vessel) -> Option<Event> {
    let retained = vessel.retained_brine.as_ref()?;
    if vessel.temperature <= retained.cap
        && vessel.pressure == retained.pressure
        && vessel.solute_charge == retained.solute_charge
        && vessel.unresolved_materials == retained.unresolved
        && condensed_inventory(vessel).eq(&retained.condensed)
    {
        return Some(Event::not_modeled(
            vessel.id,
            crate::ops::NotModelledCause::ModelBoundary,
            retained.reason.clone(),
        ));
    }
    vessel.retained_brine = None;
    None
}

fn retain_brine(vessel: &mut Vessel, cap: Kelvin, boundary: Phrase) -> Event {
    vessel.invalidate_aqueous_diagnostics();
    let reason = Phrase::new(
        BRINE_RETAINED_AT_BOUNDARY,
        "pure ice was removed and the residual brine retained, but further cooling meets {boundary}",
        vec![("boundary".to_string(), Slot::phrase(boundary))],
    );
    vessel.retained_brine = Some(crate::vessel::RetainedBrine {
        cap,
        pressure: vessel.pressure,
        condensed: condensed_inventory(vessel).cloned().collect(),
        unresolved: vessel.unresolved_materials.clone(),
        solute_charge: vessel.solute_charge,
        reason: reason.clone(),
    });
    Event::not_modeled(
        vessel.id,
        crate::ops::NotModelledCause::ModelBoundary,
        reason,
    )
}

impl Equilibrator for StateEquilibrator {
    fn name(&self) -> &'static str {
        "states"
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        if let Some(notice) = retained_brine_notice(vessel) {
            return Ok(vec![notice]);
        }
        if crate::cryohydrate::settled(vessel) {
            return Ok(Vec::new());
        }
        let mut events = Vec::new();
        let solvent = SpeciesId::new(SOLVENT);
        if let Some(condensed) = condense(vessel) {
            events.push(condensed);
        }

        // Particle count, not solute identity: colligative properties do
        // not care what is dissolved. Taken from the solved speciation
        // where there is one, so ion pairs are counted as the single
        // particles they are rather than as the ions they came from.
        let (speciated, unspeciated) = dissolved_particles(vessel);
        let counted = speciated + unspeciated;
        // …and the count is no longer the whole of it. The relation the
        // temperatures come out of runs on the SOLVENT's activity, which
        // the same speciation reports (P3s, 2026-09-11); the count is what
        // that activity is evaluated at.
        let warm = solvent_activity_of(vessel, speciated, unspeciated);
        // Ice goes by what was measured on the cold solution, where something
        // was; steam by the activity.
        let icy = vessel.temperature.0 <= crate::states::WATER_FREEZING_K
            || vessel
                .contents
                .iter()
                .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Solid);
        let (activity, solute_molality) = if icy {
            crate::cryohydrate::guide(vessel, warm, counted)
        } else {
            (warm, counted)
        };
        // BRD-032: the vessel's own pressure, routed through the BRD-031
        // pack by the solvent's InChIKey rather than by its name. An open
        // beaker reports exactly one atmosphere, takes the curated normal
        // boiling point, and is bit-for-bit what it was before this line.
        let pressure_kpa = vessel.pressure.0 / 1000.0;
        let (mut t, boiling_route) =
            crate::states::transitions_with(activity, solute_molality, pressure_kpa);
        let curve = BoilingCurve::of(vessel, &t);
        curve.apply(&mut t);
        let now = vessel.temperature.0;
        // No solution of one salt freezes below the point where that salt
        // crystallises with the ice, whatever the activity model says of it.
        if let Some(floor) = crate::cryohydrate::floor_k(vessel) {
            t.freezing_k = t.freezing_k.max(floor);
        }

        let liquid_water = vessel
            .contents
            .iter()
            .any(|p| p.species == solvent && p.phase == Phase::Liquid);
        let frozen_water = vessel
            .contents
            .iter()
            .any(|p| p.species == solvent && p.phase == Phase::Solid);

        // Latent heat. A phase change absorbs or releases energy at a
        // constant temperature, which is why a glass of ice water sits at
        // 0 °C until the last ice has gone. Without this the bench simply
        // kept subtracting sensible heat: taking 40 kJ out of 100 mL of
        // water reported −71 °C, when in reality the water reaches 0 °C and
        // then *stays there*, converting the rest of that energy into ice.
        // The plateau is the observation the heating curve is built on.
        //
        // The energy crossing uses each retained phase's integrated Cp.
        // The initial total Cp is only a fallback for an empty final vessel.
        let liquid_moles: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == solvent && p.phase == Phase::Liquid)
            .map(|p| p.moles.0)
            .sum();
        let frozen_moles: f64 = vessel
            .contents
            .iter()
            .filter(|p| p.species == solvent && p.phase == Phase::Solid)
            .map(|p| p.moles.0)
            .sum();
        let cp = vessel.heat_capacity().max(1e-9);

        // Ice, salt and solution stand together at one temperature: below it
        // ice and salt crystallise, above it they dissolve into each other.
        let particles =
            solute_molality * liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let freezes_at = |ice: f64| {
            liquidus_after_freezing(ice, liquid_moles, particles, activity, pressure_kpa)
        };
        if let Some(settled) = crate::cryohydrate::settle(vessel, freezes_at) {
            if settled.salt_mol > crate::OBSERVABLE_MOLES {
                events.push(Event::Precipitated {
                    vessel: vessel.id,
                    species: SpeciesId::new(settled.salt),
                    moles: Moles(settled.salt_mol),
                    dry: false,
                });
            } else if settled.salt_mol < -crate::OBSERVABLE_MOLES {
                events.push(Event::Dissolved {
                    vessel: vessel.id,
                    species: SpeciesId::new(settled.salt),
                    moles: Moles(-settled.salt_mol),
                });
            }
            let (from, to) = if settled.ice_mol < 0.0 {
                (Phase::Solid, Phase::Liquid)
            } else {
                (Phase::Liquid, Phase::Solid)
            };
            if settled.ice_mol != 0.0 {
                events.push(Event::state_changed(
                    vessel.id,
                    solvent.clone(),
                    from,
                    to,
                    Kelvin(settled.floor_k),
                    settled.floor_k - crate::states::WATER_FREEZING_K,
                    Moles(settled.ice_mol.abs()),
                ));
            }
            vessel.solution = None;
            return Ok(events);
        }

        // Past the stated range of the model that supplied the activity,
        // no transition is claimed at all. A solution this concentrated
        // still HAS a freezing point and a boiling point; what it does not
        // have is one this bench can compute, and an extrapolated
        // ion-interaction fit reads as authoritatively as a fitted one,
        // which is what makes the silence worth more than the number.
        //
        // Only where a transition would otherwise fire, so a syrup standing
        // at room temperature is not lectured about a boundary it is
        // nowhere near.
        //
        // MELTING is deliberately not gated. Refusing to freeze leaves
        // liquid water below an uncertain freezing point, which is a
        // supercooled state and at least a physical one; refusing to melt
        // would leave ice sitting at room temperature, which is not. The
        // liquidus it melts at is the same uncertain number either way, so
        // the asymmetry is about which wrong answer is recoverable.
        // NaN denotes an unadmitted root, not a pure-water fallback. Do
        // not allow IEEE comparisons to silently skip its model refusal.
        if !t.freezing_k.is_finite()
            && (frozen_water || (liquid_water && now <= crate::states::BRINE_MODEL_MIN_K))
        {
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.partial-freezing-cap",
                    "the partial-freezing model boundary at {temperature} °C: further cooling needs salt crystallisation and a solute-specific eutectic phase diagram",
                    vec![("temperature".to_string(), Slot::number(format!(
                        "{:.1}", Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
                    )))],
                ),
            ));
            return Ok(events);
        }
        let closed_boil = if liquid_water {
            closed_boil_k(vessel, &solvent, liquid_moles, now, t.boiling_elevation())
        } else {
            None
        };
        // Ice in the vessel melts before anything boils.
        let melts = frozen_water && now > t.freezing_k;
        // A solution whose chemistry has just been settled at the boil may
        // stand a hair above it.
        let settled = vessel.solution.is_some() && !curve.pure();
        let boils_from = t.boiling_k + if settled { AT_THE_BOIL_K } else { 0.0 };
        let boils = liquid_water
            && !melts
            && closed_boil.map_or(now >= boils_from, |settled| settled < now);
        // Boiling is not refused past the range. Liquid water above its
        // boiling point is energy delivered and never spent, so it boils at
        // the last temperature the model stands for, and the boundary is
        // named beside it.
        if liquid_water && now < t.freezing_k && !t.within_model_range() {
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                t.solvent.out_of_range_reason(solute_molality),
            ));
            return Ok(events);
        }

        if liquid_water && now < t.freezing_k {
            if solute_molality > 0.0
                && t.freezing_k <= activity.coldest_k()
                && activity.lowest.is_none()
                && activity.measured.is_none()
                && now <= crate::states::BRINE_MODEL_MIN_K
            {
                let reason = Phrase::new(
                    "not-modeled.partial-freezing-boundary",
                    "the partial-freezing model boundary at {temperature} °C: below this point salt crystallisation and a solute-specific eutectic phase diagram are required, so the bench will not extrapolate a colligative relation whose solvent activity it can no longer place",
                    vec![(
                        "temperature".to_string(),
                        Slot::number(format!(
                            "{:.1}",
                            Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
                        )),
                    )],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                return Ok(events);
            }
            // Energy that would have to leave to get this cold, spent on
            // freezing instead.
            let excess_j = vessel.energy_between(now, t.freezing_k);
            // Keep enough liquid water to stay inside the explicit brine
            // boundary. Solutes remain in the liquid compartment, so their
            // particle amount is current molality times current solvent kg.
            let liquid_kg = liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let particle_moles = solute_molality * liquid_kg;
            // Two caps, and which one bites decides which sentence the
            // refusal carries. The eutectic one is about the PHASE DIAGRAM
            // below 252 K; the activity one is about the solvent model
            // running out of fitted range. Telling a freeze-concentrated
            // syrup about salt crystallisation would be the wrong reason
            // confidently given.
            let coldest = activity.end_k();
            let eutectic_cap = t.solvent.particle_molality_freezing_at(coldest);
            let activity_cap = t.solvent.ceiling_molality;
            let ceiling = eutectic_cap.min(activity_cap);
            let boundary_reason = if activity_cap < eutectic_cap || activity.measured.is_some() {
                t.solvent.out_of_range_reason(activity_cap)
            } else {
                Phrase::new(
                    "not-modeled.partial-freezing-cap",
                    "the partial-freezing model boundary at {temperature} °C: further cooling needs salt crystallisation and a solute-specific eutectic phase diagram",
                    vec![(
                        "temperature".to_string(),
                        Slot::number(format!(
                            "{:.1}",
                            Kelvin(crate::states::BRINE_MODEL_MIN_K).to_celsius()
                        )),
                    )],
                )
            };
            let minimum_liquid_moles = if particle_moles > 0.0 {
                particle_moles / ceiling / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL
            } else {
                0.0
            };
            let maximum_freezing = (liquid_moles - minimum_liquid_moles).max(0.0);
            // Where the curve ends at a measured point, what lies beyond it has
            // been settled above.
            let bounded = particle_moles > 0.0 && activity.lowest.is_none();
            if bounded && maximum_freezing < liquid_moles {
                // The thermodynamic cap is DEFINED at 252 K; re-forming
                // a_w from subtracted water could round it below that
                // domain. This endpoint is not an inverted/clamped root.
                let cap_temperature = if eutectic_cap <= activity_cap {
                    coldest
                } else {
                    crate::states::transitions_with(activity, ceiling, pressure_kpa)
                        .0
                        .freezing_k
                };
                let residual = vessel.energy_between(now, cap_temperature)
                    - maximum_freezing * water_fusion_enthalpy_at(cap_temperature, activity);
                let uncertainty = cap_energy_roundoff_j(
                    vessel,
                    maximum_freezing,
                    liquid_moles,
                    particle_moles,
                    activity,
                    cap_temperature,
                );
                // An unresolvable comparison is still refused before any
                // mutation: never turn arithmetic noise into an energy sink.
                if !residual.is_finite() || !uncertainty.is_finite() {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        boundary_reason.clone(),
                    ));
                    return Ok(events);
                }
                // A positive endpoint residual: the delivered cooling is more
                // than freezing down to the boundary can absorb. Refusing it
                // used to leave the WHOLE liquid supercooled — 1 mol/kg
                // sucrose reached −81.6 °C with no ice at all, which no real
                // solution does. Ice forms as far as the boundary allows
                // (that is the computed part: liquidus, latent heat, energy
                // all close there), and only the remainder is spent as
                // sensible cooling of the ice and the retained brine below
                // the boundary, with the boundary named. Energy is
                // conserved exactly; the uncertain part is said to be
                // uncertain rather than replaced by an impossible state.
                if residual > 0.0 {
                    if maximum_freezing <= PHASE_PROPOSAL_MOLES {
                        events.push(Event::not_modeled(
                            vessel.id,
                            crate::ops::NotModelledCause::ModelBoundary,
                            boundary_reason.clone(),
                        ));
                        return Ok(events);
                    }
                    for p in vessel.contents.iter_mut() {
                        if p.species == solvent && p.phase == Phase::Liquid {
                            p.moles = Moles((p.moles.0 - maximum_freezing).max(0.0));
                        }
                    }
                    vessel.contents.retain(|p| {
                        p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12
                    });
                    vessel.deposit(solvent.clone(), Moles(maximum_freezing), Phase::Solid);
                    let below = settle_from(vessel, cap_temperature, -residual, cp).max(0.0);
                    vessel.temperature = Kelvin(below);
                    events.push(Event::state_changed(
                        vessel.id,
                        solvent.clone(),
                        Phase::Liquid,
                        Phase::Solid,
                        Kelvin(t.freezing_k),
                        -t.freezing_depression(),
                        Moles(maximum_freezing),
                    ));
                    vessel.solution = None;
                    events.push(retain_brine(
                        vessel,
                        Kelvin(cap_temperature),
                        boundary_reason,
                    ));
                    return Ok(events);
                }
            }
            let freezing = self_consistent_phase_transfer(
                vessel,
                maximum_freezing,
                true,
                liquid_moles,
                particle_moles,
                activity,
                pressure_kpa,
            );
            let reached_boundary = bounded
                && maximum_freezing < liquid_moles - 1e-12
                && freezing >= maximum_freezing - 1e-12;

            if freezing <= PHASE_PROPOSAL_MOLES {
                if reached_boundary {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        boundary_reason.clone(),
                    ));
                }
                return Ok(events);
            }

            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Liquid {
                    p.moles = Moles((p.moles.0 - freezing).max(0.0));
                }
            }
            // Prune only the source water phase this transfer depleted.
            // All other phases and reagent stock retain their owned amounts.
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12);
            vessel.deposit(solvent.clone(), Moles(freezing), Phase::Solid);

            let settled = if reached_boundary {
                // The liquidus of the brine the cap stopped at, not the
                // declared temperature itself: the two are the same number
                // when the eutectic cap is what bit (it is defined by
                // inverting this relation at 252 K), and they are not when
                // the solvent model's own range ran out first, which is a
                // warmer place to stop.
                Kelvin(if eutectic_cap <= activity_cap {
                    coldest
                } else {
                    crate::states::transitions_with(activity, ceiling, pressure_kpa)
                        .0
                        .freezing_k
                })
            } else if freezing < liquid_moles - 1e-12 {
                // Coexistence defines the temperature, and the bisection
                // above chose `freezing` so that this is also where the
                // energy balance puts it. Under the dilute law this was
                // `t.freezing_k`, the plateau the pass started from; it is
                // now the plateau the pass arrives at, which is the same
                // number whenever the liquidus did not move.
                Kelvin(liquidus_after_freezing(
                    freezing,
                    liquid_moles,
                    particle_moles,
                    activity,
                    pressure_kpa,
                ))
            } else {
                // All of it froze; what is left over chills the ICE, at
                // ice's own heat capacity. The deposit above has already
                // happened, so re-reading the vessel is re-reading the
                // phase: 37.7 J/(mol·K) rather than liquid water's 75.3,
                // which is the difference between −39 °C and −78 °C for a
                // beaker cooled with 60 kJ.
                let leftover =
                    excess_j - freezing * water_fusion_enthalpy_at(t.freezing_k, activity);
                // Absolute zero is still the floor. `cool` clamps there and
                // says how much it could not remove; re-deriving the deficit
                // from the clamped temperature can ask for more than the
                // ice has, and a negative kelvin is not an answer.
                Kelvin(settle_from(vessel, t.freezing_k, -leftover, cp).max(0.0))
            };
            vessel.temperature = settled;

            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Liquid,
                Phase::Solid,
                Kelvin(t.freezing_k),
                -t.freezing_depression(),
                Moles(freezing),
            ));
            // Ice has no pH. Withdraw the aqueous answer rather than
            // leave a stale one beside a frozen vessel.
            vessel.solution = None;
            if reached_boundary {
                events.push(retain_brine(vessel, settled, boundary_reason));
            }
        } else if frozen_water && now > t.freezing_k {
            // Melting, with the same plateau in reverse — and the same
            // solve, for the same reason and with the same asymmetry if it
            // is left out.
            //
            // Melting DILUTES: the liquidus rises as the ice returns, while
            // the vessel cools as latent heat is absorbed. Sized against the
            // plateau it started from, a melt overshoots past the plateau it
            // creates, and the next pass freezes the water back — which is
            // the freezing branch's failure wearing the other sign. Nothing
            // in the corpus rang this way, because the coupled loop reaches
            // coexistence from the freezing side; leaving one direction
            // solved and the other stepped would be a bug waiting for the
            // first vessel that arrives from above.
            let available_j = vessel.energy_between(t.freezing_k, now);
            let liquid_kg = liquid_moles * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
            let particle_moles = solute_molality * liquid_kg;
            let floor = melting_floor(vessel, false);
            let melting = self_consistent_phase_transfer(
                vessel,
                frozen_moles,
                false,
                liquid_moles,
                particle_moles,
                activity,
                pressure_kpa,
            );

            if melting <= PHASE_PROPOSAL_MOLES {
                return Ok(events);
            }
            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Solid {
                    p.moles = Moles((p.moles.0 - melting).max(0.0));
                }
            }
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Solid || p.moles.0 > 1e-12);
            vessel.deposit(solvent.clone(), Moles(melting), Phase::Liquid);

            let settled = if melting < frozen_moles - 1e-12 {
                // Coexistence again, and again the solve above chose
                // `melting` so that the energy balance agrees with it.
                Kelvin(
                    liquidus_after_freezing(
                        -melting,
                        liquid_moles,
                        particle_moles,
                        activity,
                        pressure_kpa,
                    )
                    .max(floor),
                )
            } else {
                // The same correction as the freezing branch: what is left
                // once the last of the ice has gone warms LIQUID water.
                Kelvin(settle_from(
                    vessel,
                    t.freezing_k,
                    available_j - melting * water_fusion_enthalpy_at(t.freezing_k, activity),
                    cp,
                ))
            };
            vessel.temperature = settled;

            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Solid,
                Phase::Liquid,
                Kelvin(t.freezing_k),
                -t.freezing_depression(),
                Moles(melting),
            ));
            // The solvent mass changed; molalities and activities describe
            // the old brine until the phase-coupled solver re-runs chemistry.
            vessel.solution = None;
        } else if boils {
            // Open or held at one pressure, water boils at that pressure's
            // boiling point. Shut in a fixed space, it boils until its own
            // steam holds it, at the temperature `closed_boil_k` solves for.
            let mut open_boiling = 0.0;
            let mut carried = crate::steam::Carried::default();
            if closed_boil.is_none() {
                open_boiling = curve.boil_off(vessel, now);
                carried = curve.carried(open_boiling);
            }
            let rest = curve.at((liquid_moles - open_boiling).max(liquid_moles * 1e-9));
            let boiling_k = closed_boil.unwrap_or(rest.k);
            let latent_per_mole = water_vaporisation_j(boiling_k, closed_boil.is_some());
            // KID-6: the plateau at the top of the heating curve.
            //
            // Freezing and melting above have paid latent heat since they
            // were written; boiling announced the transition, left the water
            // liquid, and let the temperature run wherever the energy put
            // it. Heating juice on paper reached **670 °C with liquid water
            // still in the ledger** — a state the lv3 register named
            // honestly and the lv1 register reported as "the water is
            // boiling — look at the steam!" beside a mass that had not
            // moved. Pure water escaped this because it routes to the CEA
            // minimiser above 250 °C and gets vaporised there; anything with
            // a solute in it stayed on the aqueous path and simply cooked.
            //
            // Same arithmetic as the melting branch, in the other direction:
            // the energy above the boiling point buys vapour, and the
            // temperature holds at the boiling point until it has bought all
            // of it.
            let available_j = vessel.energy_between(boiling_k, now);
            let boiling = if closed_boil.is_some() {
                (available_j / latent_per_mole).min(liquid_moles)
            } else {
                open_boiling
            };
            let latent_total = liquid_moles * latent_per_mole;
            let crystals_j = curve.crystal_heat_j(liquid_moles * 1e-9, boiling_k);
            let boiled_dry = boiling >= liquid_moles;

            if boiling <= crate::OBSERVABLE_MOLES {
                return Ok(events);
            }
            events.extend(carried.leave(vessel));
            if !boiled_dry {
                // What concentrating the solution cost was part of the
                // balance above, so the ledger moves with it.
                let left =
                    curve.heat_with(liquid_moles - boiling, boiling_k, vessel.solution_heat());
                vessel.set_solution_heat(left);
                vessel.temperature = Kelvin(boiling_k);
            } else {
                vessel.temperature = Kelvin(boiling_k);
                vessel.fold_solution_heat();
            }
            for p in vessel.contents.iter_mut() {
                if p.species == solvent && p.phase == Phase::Liquid {
                    let left = if boiled_dry { 0.0 } else { p.moles.0 - boiling };
                    p.moles = Moles(left.max(0.0));
                }
            }
            vessel
                .contents
                .retain(|p| p.species != solvent || p.phase != Phase::Liquid || p.moles.0 > 1e-12);
            // What the water that is left cannot hold has come out of it.
            if !boiled_dry && curve.salts.is_some() {
                for out in crate::solubility::crystallise(vessel) {
                    events.push(out.event(vessel.id));
                }
            }
            // Sealed, the steam is headspace and the pressure says so; open,
            // it leaves the room and the balance notices. Either way the
            // matter is accounted for rather than left behind as a liquid
            // that is somehow above its boiling point.
            if vessel.retain_gas(solvent.clone(), Moles(boiling)) {
                events.push(Event::GasContained {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    moles: Moles(boiling),
                });
            } else {
                events.push(Event::GasEvolved {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    moles: Moles(boiling),
                });
            }

            // What is left once the last of the water has gone is spread
            // over whatever the vessel still holds — the steam, if the
            // flask is sealed, or the solute left behind. A vessel boiled
            // dry and open holds nothing, and `settle_from` then falls back
            // to the pre-transition figure: that under-reports the final
            // temperature, and never the plateau itself, which is the
            // observation the curve is for.
            //
            // Heat from a reaction reaches the steam as well: it leaves as
            // hot as what stays behind. A burner boils the water off first
            // and only then heats the residue.
            let settled = if !boiled_dry {
                Kelvin(boiling_k)
            } else {
                let steam_left = matches!(vessel.headspace, crate::vessel::Headspace::Open);
                let shares = steam_left && vessel.heat_input.is_none();
                if shares {
                    vessel.deposit(solvent.clone(), Moles(boiling), Phase::Gas);
                }
                let k = settle_from(
                    vessel,
                    boiling_k,
                    available_j - latent_total - carried.heat_j + crystals_j,
                    cp,
                );
                if shares {
                    vessel.withdraw_phase(&solvent, Moles(boiling), Phase::Gas);
                }
                Kelvin(k)
            };
            vessel.temperature = settled;

            // The steam that holds a closed vessel's water sets its boiling
            // point; the trapped air does not.
            let (pressure_kpa, shifted_by, boiling_route) = match closed_boil {
                Some(settled) => (
                    water_saturation_kpa(settled - t.boiling_elevation()).unwrap_or(pressure_kpa),
                    settled - t.boiling_elevation() - crate::states::WATER_BOILING_K,
                    crate::states::BoilingRoute::ClearedCorrelation,
                ),
                None => (pressure_kpa, t.boiling_pressure_shift(), boiling_route),
            };
            if boiling_route != crate::states::BoilingRoute::NormalBoilingPoint {
                events.push(Event::BoilingPointRouted {
                    vessel: vessel.id,
                    species: solvent.clone(),
                    pressure_kpa,
                    boiling: Kelvin(boiling_k),
                    shifted_by,
                    route: boiling_route,
                    model: crate::states::solvent_row()
                        .and_then(|row| row.saturation_model())
                        .unwrap_or("no cleared correlation")
                        .to_owned(),
                });
            }
            events.push(Event::state_changed(
                vessel.id,
                solvent.clone(),
                Phase::Liquid,
                Phase::Gas,
                Kelvin(boiling_k),
                if closed_boil.is_some() {
                    t.boiling_elevation()
                } else {
                    rest.elevation
                },
                Moles(boiling),
            ));
            // Boiled dry, there is no solution left to wonder about.
            if !rest.within && !boiled_dry {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    curve.out_of_range_reason((liquid_moles - boiling).max(liquid_moles * 1e-9)),
                ));
            }
            // The solvent mass changed, so every molality and activity the
            // aqueous engine solved for describes water that has left.
            if let Some(solution) = &vessel.solution {
                if solution.ph.is_finite() {
                    vessel.last_settled_ph = Some(solution.ph);
                }
            }
            vessel.solution = None;

            // Boiled DRY, not merely boiling. Said here and not in the
            // honesty pass because here there is evidence: this branch
            // just removed the water, so "no water, and something is
            // still filed as dissolved" cannot be confused with a vessel
            // that never had any. `evaporate` says the same sentence for
            // the same reason, and they share it (`stranded_solutes`)
            // rather than each composing their own.
            let dry = !vessel
                .contents
                .iter()
                .any(|p| p.species == solvent && p.phase == Phase::Liquid)
                && !vessel.contents.iter().any(|p| p.phase == Phase::Liquid);
            if dry {
                // The decidable residue is booked first (`dryness`); only
                // what remains is named stranded.
                let residue = crate::dryness::crystallise_to_dryness(vessel);
                events.extend(residue.events);
                events.extend(crate::dryness::residue_heat_capacity_event(vessel));
                let stranded = residue.stranded;
                if !stranded.is_empty() {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::NoSolver,
                        stranded_solutes(&stranded),
                    ));
                }
            }
        }

        Ok(events)
    }
}

// Sum represented material by species and phase. A phase-coupling certificate
// must count redistribution, not merely the net elemental balance.
fn phase_inventory_delta(a: &Vessel, b: &Vessel, exclude_water: bool) -> Option<f64> {
    let mut amounts = std::collections::BTreeMap::<(String, Phase), f64>::new();
    for (sign, vessel) in [(1.0, a), (-1.0, b)] {
        for portion in &vessel.contents {
            if !portion.moles.0.is_finite() || portion.moles.0 < 0.0 {
                return None;
            }
            if exclude_water && portion.species.0 == SOLVENT {
                continue;
            }
            *amounts
                .entry((portion.species.0.clone(), portion.phase))
                .or_default() += sign * portion.moles.0;
        }
    }
    let total: f64 = amounts.values().map(|amount| amount.abs()).sum();
    total.is_finite().then_some(total)
}

// ConservedLedger covers every element and formal charge. Its general
// observer deliberately skips unknown formulas; a stopping certificate may
// not, so validate the entire simple-vessel inventory before using it.
fn phase_ledger_delta(a: &Vessel, b: &Vessel) -> Option<f64> {
    for vessel in [a, b] {
        for portion in &vessel.contents {
            let data = species::lookup(&portion.species)?;
            crate::stoich::parse_formula(data.formula).ok()?;
        }
    }
    let before = crate::ledger::ConservedLedger::from_vessel(a);
    let after = crate::ledger::ConservedLedger::from_vessel(b);
    let mut delta = (before.charge - after.charge).abs();
    let elements: std::collections::BTreeSet<_> = before
        .elements
        .keys()
        .chain(after.elements.keys())
        .collect();
    for element in elements {
        delta += (before.elements.get(element).copied().unwrap_or(0.0)
            - after.elements.get(element).copied().unwrap_or(0.0))
        .abs();
    }
    delta.is_finite().then_some(delta)
}

fn phase_water_moles(vessel: &Vessel, phase: Phase) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|portion| portion.species.0 == SOLVENT && portion.phase == phase)
        .map(|portion| portion.moles.0)
        .sum()
}

fn phase_certificate_domain(vessel: &Vessel) -> bool {
    let Some(info) = vessel.solution.as_ref() else {
        return false;
    };
    let valid_number = |number: f64| number.is_finite() && number >= 0.0;
    info.scope == crate::vessel::SolutionScope::Complete
        && info.provenance.is_some()
        && info.solvent_kg.is_some_and(|kg| kg.is_finite() && kg > 0.0)
        && info.particle_molality.is_some_and(valid_number)
        && info.ph.is_finite()
        && valid_number(info.ionic_strength)
        && info
            .species
            .iter()
            .all(|species| valid_number(species.molality) && valid_number(species.activity))
        && vessel.temperature.0.is_finite()
        && vessel.pressure.0.is_finite()
        && vessel.pressure.0 > 0.0
        && vessel.excess_enthalpy_j.is_finite()
        && vessel.solution_heat_capacity_j_per_k.is_finite()
        && [
            vessel.free_proton,
            vessel.free_hydroxide,
            vessel.solute_charge,
        ]
        .into_iter()
        .all(f64::is_finite)
        && phase_water_moles(vessel, Phase::Liquid) > 0.0
        && phase_water_moles(vessel, Phase::Solid) > 0.0
        && matches!(vessel.headspace, crate::vessel::Headspace::Open)
        && matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
        && vessel.unresolved_materials.is_empty()
        && vessel.material_objects.is_empty()
        && vessel.soap_scum.is_none()
        && vessel.lemon_paper_mark.is_none()
        && vessel.surface_particles.is_none()
        && vessel.surface_colours.is_empty()
        && vessel.emulsion.is_none()
        && vessel.charred_materials.is_empty()
        && vessel.foam.trapped_gas_liters == 0.0
        && vessel.foam.volume_liters == 0.0
        && vessel.surfaces.is_empty()
        && vessel.electrodes.is_empty()
        && vessel.electrode_zones.is_empty()
        && vessel.local_regions.is_empty()
        && vessel.geometry.is_default()
        && vessel.exchanges.is_empty()
        && vessel.adsorbed.is_empty()
        && vessel.solid_solutions.is_empty()
        && vessel.nuclides.inventory.is_empty()
        && vessel.contents.iter().all(|portion| {
            if portion.species.0 == SOLVENT {
                matches!(portion.phase, Phase::Liquid | Phase::Solid)
            } else {
                matches!(portion.phase, Phase::Aqueous | Phase::Solid)
            }
        })
}

/// A strict numerical fixed-point certificate. The proposed phase pass is
/// inspected but never committed: its solution is stale after moving water.
/// The caller retains the exact fresh chemistry vessel on success.
fn certified_phase_residual(
    previous: &Vessel,
    fresh: &Vessel,
    trial: &Vessel,
    trial_events: &[Event],
    prior_events: &[Event],
    trusted_aqueous: bool,
) -> Option<f64> {
    const TEMPERATURE_K: f64 = 1e-6;
    const MATERIAL_MOLES: f64 = 1e-10;
    const ENERGY_J: f64 = 0.001;
    if !trusted_aqueous
        || !phase_certificate_domain(previous)
        || !phase_certificate_domain(fresh)
        || previous.id != fresh.id
        || fresh.id != trial.id
        || previous.label != fresh.label
        || fresh.label != trial.label
        || previous.pressure != fresh.pressure
        || fresh.pressure != trial.pressure
        || previous.headspace != fresh.headspace
        || fresh.headspace != trial.headspace
        || previous.thermal_mode != fresh.thermal_mode
        || fresh.thermal_mode != trial.thermal_mode
        || prior_events.iter().any(|event| {
            matches!(
                event,
                Event::SolverFailed { .. } | Event::NotYetModeled { .. }
            )
        })
    {
        return None;
    }
    let earlier = vessel_transitions(previous).0;
    let current = vessel_transitions(fresh).0;
    let temperatures = [
        previous.temperature.0,
        fresh.temperature.0,
        earlier.freezing_k,
        current.freezing_k,
    ];
    if !temperatures.iter().all(|t| t.is_finite())
        || !(earlier.solvent.coldest_k()..=crate::states::WATER_FREEZING_K)
            .contains(&earlier.freezing_k)
        || !(current.solvent.coldest_k()..=crate::states::WATER_FREEZING_K)
            .contains(&current.freezing_k)
        || !earlier.within_model_range()
        || !current.within_model_range()
        || temperatures
            .iter()
            .copied()
            .fold(f64::NEG_INFINITY, f64::max)
            - temperatures.iter().copied().fold(f64::INFINITY, f64::min)
            > TEMPERATURE_K
    {
        return None;
    }
    let before_solution = previous.solution.as_ref()?;
    let after_solution = fresh.solution.as_ref()?;
    let before_source = before_solution.provenance.as_ref()?;
    let after_source = after_solution.provenance.as_ref()?;
    if before_source.engine != after_source.engine
        || before_source.dataset != after_source.dataset
        || before_source.model != after_source.model
        || vessel_solvent_activity(previous).route() != vessel_solvent_activity(fresh).route()
    {
        return None;
    }
    let kg = before_solution.solvent_kg?.max(after_solution.solvent_kg?);
    if (before_solution.ph - after_solution.ph).abs() > TEMPERATURE_K
        || (before_solution.ionic_strength - after_solution.ionic_strength).abs() > MATERIAL_MOLES
        || (before_solution.ionic_strength - after_solution.ionic_strength).abs() * kg
            > MATERIAL_MOLES
        || (before_solution.particle_molality? - after_solution.particle_molality?).abs() * kg
            > MATERIAL_MOLES
    {
        return None;
    }
    let represented_change = phase_inventory_delta(previous, fresh, false)?
        + (previous.free_proton - fresh.free_proton).abs()
        + (previous.free_hydroxide - fresh.free_hydroxide).abs()
        + (previous.solute_charge - fresh.solute_charge).abs();
    let conserved_change = phase_ledger_delta(previous, fresh)?;
    // Bound thermal drift between the two fresh states. This does not price
    // chemical reaction heat; the certificate is only a phase residual.
    let sensible_drift = previous
        .energy_between(previous.temperature.0, fresh.temperature.0)
        .abs()
        + (previous.solution_heat().at(fresh.temperature.0)
            - fresh.solution_heat().at(fresh.temperature.0))
        .abs();
    if !represented_change.is_finite()
        || represented_change > MATERIAL_MOLES
        || conserved_change > MATERIAL_MOLES
        || !sensible_drift.is_finite()
        || sensible_drift > ENERGY_J
        || phase_inventory_delta(fresh, trial, true)? != 0.0
        || phase_ledger_delta(fresh, trial)? > MATERIAL_MOLES
        || phase_water_moles(fresh, Phase::Aqueous) != phase_water_moles(trial, Phase::Aqueous)
        || phase_water_moles(fresh, Phase::Gas) != phase_water_moles(trial, Phase::Gas)
        || fresh.free_proton != trial.free_proton
        || fresh.free_hydroxide != trial.free_hydroxide
        || fresh.solute_charge != trial.solute_charge
        || fresh.solution_heat() != trial.solution_heat()
    {
        return None;
    }
    let liquid_change =
        phase_water_moles(fresh, Phase::Liquid) - phase_water_moles(trial, Phase::Liquid);
    let ice_change =
        phase_water_moles(trial, Phase::Solid) - phase_water_moles(fresh, Phase::Solid);
    if !liquid_change.is_finite()
        || !ice_change.is_finite()
        || liquid_change.abs() <= PHASE_TRANSFER_RESOLUTION_MOLES
        || liquid_change.abs() > MATERIAL_MOLES
        || (liquid_change - ice_change).abs() > PHASE_TRANSFER_RESOLUTION_MOLES
        || trial_events.len() != 1
    {
        return None;
    }
    let Event::StateChanged {
        vessel: owner,
        species,
        from,
        to,
        at,
        kind: Some(kind),
        moles: Some(amount),
        ..
    } = &trial_events[0]
    else {
        return None;
    };
    if *owner != fresh.id
        || species.0 != SOLVENT
        || !at.0.is_finite()
        || (at.0 - current.freezing_k).abs() > TEMPERATURE_K
        || !matches!(
            (*from, *to),
            (Phase::Liquid, Phase::Solid) | (Phase::Solid, Phase::Liquid)
        )
        || amount.0 <= 0.0
        || !amount.0.is_finite()
        || *kind != crate::ops::PhaseTransition::between(*from, *to)?
        || (amount.0 - liquid_change.abs()).abs() > PHASE_TRANSFER_RESOLUTION_MOLES
        || (liquid_change > 0.0) != (*from == Phase::Liquid)
    {
        return None;
    }
    let latent = crate::water_fusion::enthalpy_down_to(at.0, current.solvent.coldest_k())?;
    let sensible = fresh
        .energy_between(fresh.temperature.0, trial.temperature.0)
        .abs();
    let zero_transfer = fresh
        .energy_between(fresh.temperature.0, current.freezing_k)
        .abs();
    if !sensible.is_finite()
        || !zero_transfer.is_finite()
        || sensible + amount.0 * latent > ENERGY_J
        || zero_transfer > ENERGY_J
    {
        return None;
    }
    Some(current.freezing_k)
}

fn annotate_last_water_boundary(events: &mut [Event], liquidus: f64) {
    if let Some(Event::StateChanged { at, shifted_by, .. }) =
        events.iter_mut().rev().find(|event| {
            matches!(
                event,
                Event::StateChanged {
                    species,
                    from: Phase::Liquid,
                    to: Phase::Solid,
                    ..
                } | Event::StateChanged {
                    species,
                    from: Phase::Solid,
                    to: Phase::Liquid,
                    ..
                } if species.0 == SOLVENT
            )
        })
    {
        *at = Kelvin(liquidus);
        *shifted_by = liquidus - crate::states::WATER_FREEZING_K;
    }
}

/// Notice key for ice formed to the freezing model's boundary with the
/// residual brine retained below it (a terminal state for one step).
#[doc(hidden)]
pub const BRINE_RETAINED_AT_BOUNDARY: &str = "not-modeled.brine-retained-at-boundary";

/// Couples an aqueous/speciation solver to the solvent phase pass until the
/// liquid composition and ice fraction describe the same state.
///
/// Freezing removes pure solvent while leaving solutes in the liquid phase.
/// That invalidates molality and therefore the freezing point, so a one-pass
/// stack cannot be self-consistent. This bounded loop is intentionally narrow:
/// it revisits only chemistry and solvent phase state, not every solver in the
/// application stack.
pub fn equilibrate_phase_coupled(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    // The passes count their heat from where the last one left off; what runs
    // after them sees the start of the step again.
    let start = vessel.step_start.clone();
    let result = couple_phases(chemistry, vessel);
    vessel.step_start = start;
    let mut events = result?;
    events.extend(crate::layers::announce(vessel, true));
    Ok(events)
}

/// Ice leaves a stronger mixture, which holds another heat of mixing. That of
/// ions alone is settled by the chemistry of the next pass.
fn remix_beside_ice(vessel: &mut Vessel, passed: &[Event]) -> Vec<Event> {
    let froze = passed
        .iter()
        .any(|event| matches!(event, Event::StateChanged { species, .. } if species.0 == SOLVENT));
    if froze && !crate::hmix::is_only_ions(vessel) {
        crate::hmix::settle(vessel)
    } else {
        Vec::new()
    }
}

/// Let water, and salt with it, change state before the chemistry is asked.
/// The change has paid its own heat, so the step's heat balance starts with it
/// already made.
fn settle_states_first(
    states: &mut StateEquilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    let before = vessel.contents.clone();
    let mut events = states.equilibrate(vessel)?;
    events.extend(remix_beside_ice(vessel, &events));
    if let Some(start) = vessel.step_start.as_mut() {
        let mut contents = start.contents.clone();
        contents.extend(vessel.contents.iter().cloned());
        let mut merged: Vec<crate::vessel::Portion> = Vec::new();
        for portion in contents {
            match merged
                .iter_mut()
                .find(|p| p.species == portion.species && p.phase == portion.phase)
            {
                Some(there) => there.moles.0 += portion.moles.0,
                None => merged.push(portion),
            }
        }
        for gone in before {
            if let Some(there) = merged
                .iter_mut()
                .find(|p| p.species == gone.species && p.phase == gone.phase)
            {
                there.moles.0 -= gone.moles.0;
            }
        }
        merged.retain(|p| p.moles.0 > 0.0);
        start.contents = merged;
    }
    Ok(events)
}

/// Ice in contents above its melting point: it melts before anything
/// dissolves, evaporates or is speciated at that temperature.
fn overheated_ice(vessel: &Vessel) -> bool {
    vessel.temperature.0 > crate::states::WATER_FREEZING_K
        && vessel.contents.iter().any(|p| {
            p.species.0 == SOLVENT && p.phase == Phase::Solid && p.moles.0 > crate::OBSERVABLE_MOLES
        })
}

/// A solution colder than its lowest freezing point, or than the model of
/// partial freezing goes, whose freezing point is known all the same.
fn overcooled_solution(vessel: &Vessel) -> bool {
    let now = vessel.temperature.0;
    if let Some(floor) = crate::cryohydrate::floor_k(vessel) {
        return now < floor;
    }
    now < crate::states::BRINE_MODEL_MIN_K
        && phase_water_moles(vessel, Phase::Liquid) > 0.0
        && (vessel.solution.is_some() || crate::freezing_curve::of(vessel).is_some())
        && now < vessel_transitions(vessel).0.freezing_k
}

/// Solution and ice are brought together in passes, each moving less than the
/// one before. That is how it is computed and not what is seen: water freezes
/// once, a salt comes down once, neither goes back on the way, and the pH is
/// the one it ends at.
fn fold_passes(events: Vec<Event>) -> Vec<Event> {
    let mut out: Vec<Event> = Vec::with_capacity(events.len());
    for event in events {
        let folded = out.iter_mut().any(|seen| match (seen, &event) {
            (
                Event::StateChanged {
                    vessel: v,
                    species: s,
                    from: f,
                    to: t,
                    at: a,
                    shifted_by: by,
                    moles: Some(sum),
                    ..
                },
                Event::StateChanged {
                    vessel,
                    species,
                    from,
                    to,
                    at,
                    shifted_by,
                    moles: Some(moles),
                    ..
                },
            ) if (&*v, &*s, &*f, &*t) == (vessel, species, from, to) => {
                sum.0 += moles.0;
                (*a, *by) = (*at, *shifted_by);
                true
            }
            // A pass that froze too much is put right by the next.
            (
                Event::StateChanged {
                    vessel: v,
                    species: s,
                    from: f,
                    to: t,
                    at: a,
                    shifted_by: by,
                    moles: Some(sum),
                    ..
                },
                Event::StateChanged {
                    vessel,
                    species,
                    from,
                    to,
                    at,
                    shifted_by,
                    moles: Some(moles),
                    ..
                },
            ) if species.0 == SOLVENT
                && (&*v, &*s, &*f, &*t) == (vessel, species, to, from)
                && moles.0 < sum.0 =>
            {
                sum.0 -= moles.0;
                (*a, *by) = (*at, *shifted_by);
                true
            }
            (
                Event::Precipitated {
                    vessel: v,
                    species: s,
                    moles: sum,
                    dry: false,
                },
                Event::Dissolved {
                    vessel,
                    species,
                    moles,
                },
            ) if (&*v, &*s) == (vessel, species) && moles.0 < sum.0 => {
                sum.0 -= moles.0;
                true
            }
            (
                Event::Precipitated {
                    vessel: v,
                    species: s,
                    moles: sum,
                    dry: d,
                },
                Event::Precipitated {
                    vessel,
                    species,
                    moles,
                    dry,
                },
            ) if (&*v, &*s, &*d) == (vessel, species, dry) => {
                sum.0 += moles.0;
                true
            }
            (
                Event::HeatOfMixing {
                    vessel: v,
                    joules: sum,
                },
                Event::HeatOfMixing { vessel, joules },
            ) if v == vessel => {
                *sum += joules;
                true
            }
            (
                Event::Dissolved {
                    vessel: v,
                    species: s,
                    moles: sum,
                },
                Event::Dissolved {
                    vessel,
                    species,
                    moles,
                },
            )
            | (
                Event::GasEvolved {
                    vessel: v,
                    species: s,
                    moles: sum,
                },
                Event::GasEvolved {
                    vessel,
                    species,
                    moles,
                },
            ) if (&*v, &*s) == (vessel, species) => {
                sum.0 += moles.0;
                true
            }
            _ => false,
        });
        if folded {
            continue;
        }
        // One warming, not one for every pass.
        let characterized = |seen: &Event| matches!(seen, Event::SolutionCharacterized { .. });
        if let (
            Some(Event::TemperatureChanged {
                vessel: v, to: t, ..
            }),
            Event::TemperatureChanged { vessel, from, to },
        ) = (out.iter_mut().rev().find(|e| !characterized(e)), &event)
        {
            if v == vessel && t == from {
                *t = *to;
                continue;
            }
        }
        if characterized(&event) {
            out.retain(|seen| !characterized(seen));
        }
        out.push(event);
    }
    out
}

fn couple_phases(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    couple_phases_in_passes(chemistry, vessel).map(fold_passes)
}

fn couple_phases_in_passes(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    // Re-reading activity after an admitted cap does not admit a second
    // phase transfer. Heating past the cap or changing the feed reopens it.
    if let Some(notice) = retained_brine_notice(vessel) {
        return Ok(vec![notice]);
    }
    const MAX_PASSES: usize = 32;
    /// Water that still changes sides when ice, crystals and solution stand at
    /// their common temperature, mol.
    const AT_REST_MOLES: f64 = 1e-8;
    /// The same for the last pass, as a share of the liquid: about a
    /// thousandth of a degree.
    const CREEPING: f64 = 2e-5;
    let mut events = Vec::new();
    let mut states = StateEquilibrator;
    let trusted_aqueous = chemistry.trusted_aqueous_readback().is_some();
    let mut previous_fresh: Option<Vessel> = None;

    // A phase transition of independent pure water is a solvent-state
    // question, not an aqueous-speciation question. Probe that transition on
    // a clone before asking chemistry. This keeps ordinary room-temperature
    // water eligible for characterization, while water that is freezing,
    // melting, or boiling never reaches a solver whose solution model is
    // undefined at the phase boundary. Mixtures remain on the coupled path:
    // their activities move the boundary and cannot be replaced by pure-water
    // physics.
    if independent_water_phase_inventory(vessel) {
        let mut phase_trial = vessel.clone();
        phase_trial.solution = None;
        phase_trial.resolved.invalidate();
        phase_trial.free_proton = 0.0;
        phase_trial.free_hydroxide = 0.0;
        phase_trial.bound_heat_j = None;
        let phase_events = states.equilibrate(&mut phase_trial)?;
        if phase_events.iter().any(|event| {
            matches!(
                event,
                Event::StateChanged { species, .. } if species.0 == SOLVENT
            )
        }) {
            *vessel = phase_trial;
            return Ok(phase_events);
        }
    }

    // A liquid that a heat step has carried past its own boiling point is
    // not a state any speciation describes: the energy above the boiling
    // point belongs to vaporisation, at the plateau, before chemistry is
    // asked about what remains. Solving it the other way round (speciating a
    // superheated liquid first) is how a baking-soda mixture was left as
    // liquid water at 394 K when the native solve refused that state.
    // Only when the boiling point can be read: from a current speciation,
    // or because nothing but water is dissolved. An uncharacterised brine
    // would boil at pure water's 100 C here, which is the wrong plateau;
    // chemistry answers first for it, and the failure path below still
    // pays the plateau if that answer is refused.
    if superheated_liquid_water(vessel)
        && (vessel.solution.is_some()
            || vessel
                .contents
                .iter()
                .all(|p| p.species.0 == SOLVENT || p.phase != Phase::Aqueous))
    {
        events.extend(states.equilibrate(vessel)?);
    }

    // The same for a solution cooled below any temperature at which it is
    // liquid: ice and salt pay before the speciation is asked, whose
    // constants say nothing of water at -170 C.
    if overheated_ice(vessel) || overcooled_solution(vessel) {
        events.extend(settle_states_first(&mut states, vessel)?);
    }

    // What stays liquid beyond the end of a measured freezing curve is kept as
    // it is: no speciation speaks for battery acid at -130 C. It is asked
    // again when the vessel warms.
    if crate::freezing_curve::beyond_its_end(vessel) {
        vessel.invalidate_aqueous_diagnostics();
        // The heat of mixing can still move the ice.
        for _ in 0..MAX_PASSES {
            events.extend(crate::hmix::settle(vessel));
            let moved = states.equilibrate(vessel)?;
            let froze = |e: &Event| matches!(e, Event::StateChanged { .. });
            if !moved.iter().any(froze) {
                break;
            }
            events.extend(moved);
        }
        return Ok(events);
    }

    for pass in 0..MAX_PASSES {
        let mut made_room = false;
        if chemistry.applies(vessel) {
            let checkpoint = vessel.clone();
            match chemistry.equilibrate(vessel) {
                Ok(mut more) => {
                    made_room = more.iter().any(|event| {
                        matches!(event, Event::Dissolved { species, .. }
                            if crate::solubility::has_room_for_more(vessel, &species.0))
                    });
                    events.append(&mut more);
                    activity_at_liquidus(chemistry, vessel);
                }
                Err(error) => {
                    // As in SolverStack, an error must not commit a partial
                    // proposal or resurrect this owner's stale diagnostics.
                    *vessel = checkpoint;
                    if chemistry.trusted_aqueous_readback().is_some() {
                        vessel.invalidate_aqueous_diagnostics();
                    }
                    events.push(Event::SolverFailed {
                        reason: error.owned_reason().cloned().map(Box::new),
                        vessel: vessel.id,
                        solver: chemistry.name().to_string(),
                        detail: error.to_string(),
                    });
                    // Pure solvent phase physics does not require an aqueous
                    // engine or a pre-warmed speciation result. A failed
                    // chemistry calculation must not leave pure liquid water
                    // below freezing solely because that engine is absent.
                    // Mixtures and unresolved material are deliberately NOT
                    // eligible: their unknown activities can move the phase
                    // boundary, so a pure-water answer would be fabricated.
                    if independent_water_phase_inventory(vessel) {
                        vessel.solution = None;
                        vessel.resolved.invalidate();
                        vessel.free_proton = 0.0;
                        vessel.free_hydroxide = 0.0;
                        vessel.bound_heat_j = None;
                        events.extend(states.equilibrate(vessel)?);
                    } else if superheated_liquid_water(vessel) {
                        // Boiling is the one boundary a failed speciation
                        // cannot leave unpaid: liquid water above its
                        // boiling point is not a supercooled-style
                        // metastable state but energy the step delivered
                        // and nothing spent. The boiling point is read from
                        // the last characterised activity (or Raoult for
                        // unspeciated solutes), which moves it by tenths of
                        // a kelvin, not by the tens a missing plateau does.
                        events.extend(states.equilibrate(vessel)?);
                    }
                    return Ok(events);
                }
            }
        }

        let fresh = trusted_aqueous.then(|| vessel.clone());
        let liquid_before: f64 = vessel
            .contents
            .iter()
            .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
            .map(|portion| portion.moles.0)
            .sum();
        let mut phase_events = states.equilibrate(vessel)?;
        phase_events.extend(remix_beside_ice(vessel, &phase_events));
        let liquid_after: f64 = vessel
            .contents
            .iter()
            .filter(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid)
            .map(|portion| portion.moles.0)
            .sum();
        let last_transfer_moles = (liquid_after - liquid_before).abs();
        let transferred_water = phase_events.iter().any(|event| {
            matches!(
                event,
                Event::StateChanged {
                    species,
                    from: Phase::Liquid,
                    to: Phase::Solid,
                    ..
                } | Event::StateChanged {
                    species,
                    from: Phase::Solid | Phase::Gas,
                    to: Phase::Liquid,
                    ..
                } if species.0 == SOLVENT
            ) || matches!(event, Event::Precipitated { .. } | Event::Dissolved { .. })
        });
        // Ice formed down to the freezing model's boundary and the rest of
        // the delivered cooling was spent sensibly below it. That state is
        // terminal for this step: the brine below the boundary has no
        // liquidus this model can read, so another chemistry + phase pass
        // only re-freezes the same water against a re-read activity (e21:
        // 1 mol/kg sucrose chased 5e-3 mol per pass for 32 passes, then the
        // whole step was rolled back to an ice-free liquid at -81.6 C).
        if phase_events.iter().any(|event| {
            matches!(
                event,
                Event::NotYetModeled { reason: Some(reason), .. }
                    if reason.key == BRINE_RETAINED_AT_BOUNDARY
            )
        }) {
            events.append(&mut phase_events);
            return Ok(events);
        }
        if transferred_water {
            if let (Some(previous), Some(current)) = (previous_fresh.as_ref(), fresh.as_ref()) {
                if let Some(liquidus) = certified_phase_residual(
                    previous,
                    current,
                    vessel,
                    &phase_events,
                    &events,
                    trusted_aqueous,
                ) {
                    *vessel = current.clone();
                    annotate_last_water_boundary(&mut events, liquidus);
                    return Ok(events);
                }
            }
            // At the lowest freezing point, or where the passes only creep on,
            // what still moves is no more than rounding.
            let hardly_moves = if crate::cryohydrate::settled(vessel) {
                last_transfer_moles <= AT_REST_MOLES
            } else {
                pass + 1 == MAX_PASSES && last_transfer_moles <= CREEPING * liquid_after
            };
            if hardly_moves {
                if let Some(answered) = fresh {
                    *vessel = answered;
                }
                return Ok(events);
            }
            previous_fresh = fresh;
        }
        let boiled = phase_events.iter().any(boils_away);
        if boiled {
            settle_after_boiling(chemistry, vessel, phase_events, &mut events)?;
            return Ok(events);
        }
        events.append(&mut phase_events);
        if !transferred_water {
            // A real chemistry answer remains current only when this phase
            // pass did not change its solvent inventory. Near-liquidus
            // thermal residue is spent by the same enthalpy root as every
            // other transfer, never by a temperature-only snap.
            let has_liquid_water = vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Liquid);
            let has_ice = vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == SOLVENT && portion.phase == Phase::Solid);
            if has_liquid_water && has_ice {
                // The vessel's OWN liquidus, activity and all — the same call
                // `StateEquilibrator` makes. Recomputing it from the molality
                // alone would compare the coupled solve's answer against a
                // different model's and call the difference numerical residue.
                let liquidus = vessel_transitions(vessel).0.freezing_k;
                if (vessel.temperature.0 - liquidus).abs() <= PHASE_COUPLED_TEMPERATURE_TOLERANCE_K
                {
                    // Only event presentation follows the recomputed boundary.
                    // Never change temperature without a priced phase transfer.
                    // Earlier passes report the provisional liquidus that
                    // triggered their water transfer.  Once the coupled solve
                    // settles, make the last phase event describe the final
                    // coexistence boundary rather than leaking an obsolete
                    // intermediate value to renderers and invariant checks.
                    annotate_last_water_boundary(&mut events, liquidus);
                }
            }
            // An acid or another salt can take away what has dissolved; then
            // more goes in, until the solid is gone or the solution full.
            if !made_room || pass + 1 == MAX_PASSES {
                return Ok(events);
            }
        }
        // This pass has charged its heat and the ice has paid its own.
        heat_is_charged(vessel);
        if pass + 1 == MAX_PASSES {
            return Err(SolveError::NotConverged {
                reason: Some(Box::new(crate::phrase::Phrase::new(
                    "solver-reason.stack.phase-pass-limit",
                    "The coupled solution and solvent phases did not settle within {passes} bounded passes.",
                    vec![("passes".into(), crate::phrase::Slot::number(MAX_PASSES.to_string()))],
                ))),
                solver: "phase-coupled".to_string(),
                detail: format!(
                    "aqueous/ice state did not settle within {MAX_PASSES} bounded passes (last water transfer {last_transfer_moles:.3e} mol at {:.6} K)",
                    vessel.temperature.0
                ),
            });
        }
    }
    Ok(events)
}

/// Water leaving the vessel's liquid as steam.
fn boils_away(event: &Event) -> bool {
    matches!(
        event,
        Event::StateChanged { species, from: Phase::Liquid, to: Phase::Gas, .. }
            if species.0 == SOLVENT
    )
}

/// How far above its boiling point a solution counts as at it, K.
const AT_THE_BOIL_K: f64 = 0.05;

/// Rounds in which what has boiled down settles.
const BOILING_ROUNDS: usize = 8;

/// What is left once water has boiled away is another solution: stronger,
/// without its gases, and perhaps with more salt than it can hold. Its
/// chemistry is asked again, crystals come out by whichever route owns them,
/// and as a solution that has lost its salt boils lower, some more water goes.
///
/// A solution no engine answers for at the boil stays as the steam left it,
/// and the honesty pass says so. `steam` is what the boil said.
fn settle_after_boiling(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
    steam: Vec<Event>,
    events: &mut Vec<Event>,
) -> Result<(), SolveError> {
    let is_doubt = |event: &Event| matches!(event, Event::NotYetModeled { .. });
    let mut doubts: Vec<Event> = steam.iter().filter(|e| is_doubt(e)).cloned().collect();
    events.extend(steam);
    for round in 1..=BOILING_ROUNDS {
        if !(liquid_solvent_moles(vessel) > crate::OBSERVABLE_MOLES && chemistry.applies(vessel)) {
            break;
        }
        let as_boiled = vessel.clone();
        heat_is_charged(vessel);
        let Ok(more) = chemistry.equilibrate(vessel) else {
            *vessel = as_boiled;
            break;
        };
        for event in more {
            // The bench announces the temperature the step ends at.
            let passing = matches!(event, Event::TemperatureChanged { .. });
            let said = matches!(event, Event::NotYetModeled { .. }) && events.contains(&event);
            if !(passing || said) {
                events.push(event);
            }
        }
        let above = vessel.temperature.0 - vessel_transitions(vessel).0.boiling_k;
        if above.is_nan() || above <= AT_THE_BOIL_K || round == BOILING_ROUNDS {
            break;
        }
        let steam = StateEquilibrator.equilibrate(vessel)?;
        if !steam.iter().any(boils_away) {
            break;
        }
        doubts.extend(steam.iter().filter(|e| is_doubt(e)).cloned());
        events.extend(steam);
    }
    // A doubt about how hot it boils is no doubt any more once the crystals
    // are out and what is left was measured.
    if vessel.solution.is_some() && vessel_transitions(vessel).0.boiling_within_range() {
        events.retain(|event| !doubts.contains(event));
    }
    Ok(())
}

/// A pass has charged its heat; the next one counts from here.
fn heat_is_charged(vessel: &mut Vessel) {
    if let Some((charged, metal_made)) = vessel
        .step_start
        .as_ref()
        .map(|start| (start.heat_kept, start.metal_made))
    {
        let mut start = crate::vessel::StepStart::capture(vessel);
        start.heat_kept = charged;
        start.metal_made = metal_made;
        vessel.step_start = Some(start);
    }
}

/// Liquid water standing at or above the boiling point this vessel's own
/// activity and pressure give it.
fn superheated_liquid_water(vessel: &Vessel) -> bool {
    let liquid = vessel
        .contents
        .iter()
        .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid && p.moles.0 > 0.0);
    if !liquid {
        return false;
    }
    let boiling = vessel_transitions(vessel).0.boiling_k;
    boiling.is_finite() && vessel.temperature.0 >= boiling
}

/// The solvent activity a speciation reported, packaged with the molality
/// and ionic strength it belongs to, or `None` where the activity is ideal
/// (Raoult carries no temperature dependence worth re-reading).
fn solvent_activity_reading(vessel: &Vessel) -> Option<crate::vessel::SolventActivityProvenance> {
    let info = vessel.solution.as_ref()?;
    if let Some(second) = info.solvent_activity.as_ref() {
        return Some(second.clone());
    }
    let provenance = info.provenance.as_ref()?;
    if !provenance
        .model
        .starts_with(crate::states::ION_INTERACTION_MODEL_PREFIX)
    {
        return None;
    }
    let water = info.species.iter().find(|species| species.name == "H2O")?;
    let (speciated, _) = dissolved_particles(vessel);
    (water.activity.is_finite() && water.activity > 0.0 && speciated > 0.0).then(|| {
        crate::vessel::SolventActivityProvenance {
            dataset: provenance.dataset.clone(),
            model: provenance.model.clone(),
            dataset_phrase: provenance.dataset_phrase.clone(),
            model_phrase: provenance.model_phrase.clone(),
            water_activity: water.activity,
            particle_molality: speciated,
            ionic_strength: info.ionic_strength,
        }
    })
}

/// Reads the solvent activity AT the liquidus, not at the trial temperature.
///
/// A cooling step delivers its energy first, so the speciation that answers
/// next solves a liquid at the trial temperature — tens of kelvin below
/// any place a solution actually exists as a liquid, where an ion-interaction
/// fit is extrapolated far outside its data. Freezing then started at the
/// liquidus that extrapolation implied: 1 mol/kg NaCl "began to freeze" at
/// −2.24 °C after 40 kJ and at −3.4 °C after 12 kJ, the same solution.
///
/// The liquidus is a fixed point of T = T_f(a_w(T)): re-solve the chemistry
/// on a clone at the current liquidus estimate until the estimate stops
/// moving, then hand the activity found there to the phase pass. Only the
/// activity is carried back. The vessel's contents, temperature and energy
/// are untouched, and the record it is written into is withdrawn by the
/// freezing it triggers. Nothing is written when the corrected liquidus
/// says no freezing happens, so a probe can never invent a phase change.
fn activity_at_liquidus(chemistry: &mut dyn Equilibrator, vessel: &mut Vessel) {
    const PROBES: usize = 8;
    const SETTLED_K: f64 = 1e-4;
    let has = |v: &Vessel, phase: Phase| {
        v.contents
            .iter()
            .any(|p| p.species.0 == SOLVENT && p.phase == phase && p.moles.0 > 0.0)
    };
    if !has(vessel, Phase::Liquid) || has(vessel, Phase::Solid) || vessel.solution.is_none() {
        return;
    }
    let mut liquidus = vessel_transitions(vessel).0.freezing_k;
    if !liquidus.is_finite()
        || vessel.temperature.0 >= liquidus - PHASE_COUPLED_TEMPERATURE_TOLERANCE_K
    {
        return;
    }
    let mut reading = None;
    for _ in 0..PROBES {
        let mut probe = vessel.clone();
        probe.temperature = Kelvin(liquidus);
        if chemistry.equilibrate(&mut probe).is_err() {
            return;
        }
        let Some(found) = solvent_activity_reading(&probe) else {
            return;
        };
        let mut candidate = vessel.clone();
        if let Some(info) = candidate.solution.as_mut() {
            info.solvent_activity = Some(found.clone());
        }
        let next = vessel_transitions(&candidate).0.freezing_k;
        if !next.is_finite() {
            return;
        }
        reading = Some(found);
        let settled = (next - liquidus).abs() < SETTLED_K;
        liquidus = next;
        if settled {
            break;
        }
    }
    if vessel.temperature.0 >= liquidus - PHASE_COUPLED_TEMPERATURE_TOLERANCE_K {
        return;
    }
    if let (Some(found), Some(info)) = (reading, vessel.solution.as_mut()) {
        info.solvent_activity = Some(found);
    }
}

fn independent_water_phase_inventory(vessel: &Vessel) -> bool {
    vessel.solute_charge == 0.0
        && vessel.unresolved_materials.is_empty()
        && vessel.material_objects.is_empty()
        && vessel.surfaces.is_empty()
        && vessel.exchanges.is_empty()
        && vessel.adsorbed.is_empty()
        && vessel.solid_solutions.is_empty()
        && vessel
            .contents
            .iter()
            .any(|p| p.species.0 == SOLVENT && p.moles.0 > 0.0)
        && vessel.contents.iter().all(|p| {
            p.moles.0.is_finite()
                && p.moles.0 >= 0.0
                && (p.moles.0 == 0.0 || p.species.0 == SOLVENT)
        })
}

/// An application-stack adapter for one chemistry solver coupled to solvent
/// freezing/melting.
pub struct PhaseEquilibrator {
    chemistry: Box<dyn Equilibrator>,
}

impl PhaseEquilibrator {
    pub fn wrapping(chemistry: Box<dyn Equilibrator>) -> Self {
        Self { chemistry }
    }
}

impl Equilibrator for PhaseEquilibrator {
    fn trusted_aqueous_readback(
        &mut self,
    ) -> Option<&mut dyn crate::aqueous_continuation::TrustedAqueousReadback> {
        // Characterization-only bridge: solvent phase settlement still belongs
        // to equilibrate(), and is not implied by a current aqueous receipt.
        self.chemistry.trusted_aqueous_readback()
    }

    fn name(&self) -> &'static str {
        "phase-coupled"
    }

    fn chemistry_applies(&self, vessel: &Vessel) -> bool {
        self.chemistry.chemistry_applies(vessel)
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        equilibrate_phase_coupled(self.chemistry.as_mut(), vessel)
    }

    fn mix(
        &mut self,
        vessel: &mut Vessel,
        soln_a: &Vessel,
        frac_a: f64,
        soln_b: &Vessel,
        frac_b: f64,
    ) -> Option<Result<Vec<Event>, SolveError>> {
        self.chemistry.mix(vessel, soln_a, frac_a, soln_b, frac_b)
    }
}

fn curated_solid_product(species: &SpeciesId) -> bool {
    crate::curated::REACTIONS.iter().any(|r| {
        r.products
            .iter()
            .any(|(key, _, phase)| *key == species.0 && *phase == Phase::Solid)
    })
}

/// The honesty pass, last in every stack: any state no chemistry solver has
/// characterised is said out loud rather than silently ignored or faked.
///
/// A vessel whose `solution` is set was handled by an aqueous solver, so a
/// solid coexisting with liquid there is a real computed state (a
/// precipitate), not a gap.
/// Pairing requirement (CAP-23): this pass stands aside for solids the
/// non-aqueous rung has a curated verdict for, so any stack that
/// carries it must carry `nonaqueous::NonAqueousEquilibrator` earlier —
/// otherwise a covered pair gets neither the verdict nor the apology.
/// All three production stacks and the engine test stack do.
/// The temperature above which the aqueous model is not asked at all.
///
/// The shipped USGS databases express their equilibrium constants as
/// analytic functions of temperature whose fitted ranges end, at the
/// most generous, around 300 °C (PHREEQC v3 manual, description of the
/// -analytic ranges; phreeqc.dat and wateq4f.dat are mostly fitted to
/// 100 °C and extended by those expressions). Invoking the engine
/// beyond that produced raw convergence errors on superheated water
/// (curiosity th-022) — an absence of a model surfacing as a crash.
/// Above this ceiling the aqueous engine stands aside and the honesty
/// pass names the boundary instead.
pub const AQUEOUS_MODEL_CEILING_K: f64 = 573.15;

/// What the SOLVENT'S OWN STATE says about whether this vessel has an
/// aqueous solution to characterise at all.
///
/// PLAN P3s, the last of the four: *"a frozen or boiling vessel is a state
/// the aqueous solver does not model, and must say so rather than keep
/// answering."* The first three items of that cluster gave the bench a
/// state model; this one makes the state model's verdict reach the
/// readouts. Without it the withdrawal is silent, and silence is what the
/// −7.95 °C bug was made of: `StateEquilibrator` clears `vessel.solution`
/// on every transition, `partition` counts only liquid water toward `kgw`,
/// and between them a frozen beaker simply stops having a pH — with no
/// sentence anywhere saying that ice is why.
///
/// Boiling is the case that survived all of that, and it needs the
/// argument spelled out because a boiling solution plainly *has* a pH.
/// What it does not have is a **settled** one. Solvent is leaving the
/// vessel while the reading is taken, so every molality the engine solved
/// for is the molality of a solution that is concentrating as you look at
/// it; PHREEQC was handed a composition that had already changed by the
/// time it answered. The honest report is the transition — the plateau,
/// the elevation, the steam — and not a pH quoted to two decimals off a
/// composition with a stopwatch running on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolventState {
    /// Liquid water below its boiling point, or at rest there with its
    /// chemistry answered: the aqueous engines' home ground, and the only
    /// state that reports a solution.
    Settled,
    /// The solvent is in a state that has no solution to report — ice, or
    /// on the boil — but nothing is dissolved in it anyway, so there is
    /// nothing being withheld and nothing to apologise for.
    ///
    /// This variant is the difference between an honesty pass and a
    /// nagging one. A kettle of pure water at 100 °C is in exactly the
    /// state [`SolventState::Boiling`] describes, and telling its user
    /// that no settled pH is reported for the nothing dissolved in it
    /// would be the "noise dressed as honesty" this module keeps warning
    /// itself about. The `StateChanged` event the boil already emits is
    /// the whole story there.
    Pure,
    /// Every drop of the solvent this vessel holds is ice.
    Frozen,
    /// Liquid solvent standing at or above its own (colligatively shifted,
    /// pressure-shifted) boiling point.
    Boiling,
    /// No solvent here.
    ///
    /// Deliberately **not** "the solvent boiled away and left its ions
    /// stranded", though that state exists and is worth naming. A vessel
    /// holding aqueous-filed matter and no water looks identical to one
    /// whose solvent left, and is not always the same thing: a kneaded
    /// dough holds its water in the flour matrix and pours none into the
    /// beaker, so a fermentation product filed aqueous beside it would
    /// trip that test with nothing wrong. Naming it safely needs the one
    /// fact a snapshot cannot carry — that the water *left* — so the
    /// claim is made by the two passes that removed it (`evaporate`, and
    /// the boiling branch of [`StateEquilibrator`]) and the sentence they
    /// share is [`stranded_solutes`].
    Absent,
}

impl SolventState {
    /// The sentence the bench owes a reader, and the cause to file it
    /// under. `None` where there is nothing to apologise for.
    ///
    pub fn boundary(self) -> Option<(Phrase, crate::ops::NotModelledCause)> {
        match self {
            Self::Settled | Self::Pure | Self::Absent => None,
            Self::Frozen => Some((
                Phrase::bare(
                    "not-modeled.ice-is-not-a-solution",
                    "the water in this vessel is ice, and ice is not a solution: pH, ionic strength and speciation all describe particles dissolved in a liquid, so none of them is reported while the solvent is frozen",
                ),
                crate::ops::NotModelledCause::NoSolution,
            )),
            Self::Boiling => Some((
                Phrase::bare(
                    "not-modeled.boiling-is-not-settled",
                    "the water is at the boil and leaving as steam, so what is dissolved in the rest is concentrating while you look at it: this bench reports the transition rather than a settled pH for a composition that is still changing",
                ),
                crate::ops::NotModelledCause::ModelBoundary,
            )),
        }
    }
}

/// Read the solvent's state off a vessel.
///
/// The boiling test uses the vessel's OWN transition — [`vessel_transitions`],
/// the same call `StateEquilibrator` makes — rather than 373.15 K, so a
/// pressure cooker and a salted pan are judged on their own plateau and a
/// flask under vacuum is called boiling at 60 °C when it really is.
pub fn solvent_state(vessel: &Vessel) -> SolventState {
    let solvent = SpeciesId::new(SOLVENT);
    let mut liquid = 0.0;
    let mut ice = 0.0;
    let mut dissolved = false;
    for p in &vessel.contents {
        if p.species == solvent {
            match p.phase {
                Phase::Liquid | Phase::Aqueous => liquid += p.moles.0,
                Phase::Solid => ice += p.moles.0,
                Phase::Gas => {}
            }
        } else if p.phase == Phase::Aqueous {
            dissolved = true;
        }
    }
    // Is there anything here whose pH, ionic strength or speciation a
    // reader could be waiting for? A standing `solution` counts even when
    // no portion is filed aqueous, because that is the answer being
    // withheld.
    // Nor is it another matter that the salt came out with the ice.
    let characterisable =
        dissolved || vessel.solution.is_some() || crate::cryohydrate::is_frozen_solid(vessel);
    if liquid > crate::OBSERVABLE_MOLES {
        // At or above the plateau. The settle in `StateEquilibrator` puts
        // a boiling vessel EXACTLY on `boiling_k`, so this has to admit
        // equality or the state it just computed would not be readable.
        let (t, _) = vessel_transitions(vessel);
        // A SEALED vessel at its own raised boiling point is not this
        // case, and the distinction is the whole argument rather than a
        // detail. What disqualifies an open beaker on the boil is that it
        // is losing mass to the room while the reading is taken, so the
        // aqueous engine — which solves a closed system — was handed a
        // composition that had already changed. Under a lid the steam
        // stays, the pressure it raises lifts the boiling point until the
        // two agree, and liquid and vapour at coexistence in a closed
        // vessel is an equilibrium the engine is entitled to solve. It
        // keeps its pH.
        //
        // Nor is an open one whose heat is spent: what the steam left was
        // asked again (`settle_after_boiling`), the boil withdrew the answer
        // before it, and an answer that stands belongs to what is there.
        let answered =
            vessel.solution.is_some() && vessel.temperature.0 <= t.boiling_k + 2.0 * AT_THE_BOIL_K;
        if answered {
            return SolventState::Settled;
        }
        if vessel.temperature.0 >= t.boiling_k - 1e-9 && !vessel.owns_headspace_gas() {
            return if characterisable {
                SolventState::Boiling
            } else {
                SolventState::Pure
            };
        }
        return SolventState::Settled;
    }
    if ice > crate::OBSERVABLE_MOLES {
        return if characterisable {
            SolventState::Frozen
        } else {
            SolventState::Pure
        };
    }
    SolventState::Absent
}

/// The sentence for dissolved matter whose solvent has left, by name.
///
/// Shared by the two passes entitled to say it — `evaporate`, and the
/// boiling branch of [`StateEquilibrator`] — so that a beaker taken to
/// dryness by a burner gets the same words as one dried on a hotplate.
/// Which verb reached the state is not the reader's problem; that it is a
/// state no beaker can be in is.
pub fn stranded_solutes(names: &[&str]) -> Phrase {
    Phrase::new(
        "not-modeled.stranded-solutes",
        "the last of the water is gone and {names} are still shown as dissolved, \
         which is not a state a beaker can be in. What they crystallise into \
         is not decidable from the ions alone, so the bench will not guess at \
         the solids",
        vec![(
            // The reader's list grammar, not an English comma: these are
            // registry display names, so each one is a TERM the catalogue
            // can answer and the join between them is two catalogue rows
            // rather than a `", "` in the Rust.
            "names".to_string(),
            Slot::terms("species", names.iter().copied()),
        )],
    )
}

/// A solid portion of a substance that is a liquid at standard conditions,
/// standing below its curated melting point: frozen, not unreacted.
fn frozen_liquid(vessel: &Vessel, species: &SpeciesId) -> bool {
    species::lookup(species).is_some_and(|data| {
        data.standard_phase == Phase::Liquid
            && data
                .transitions
                .and_then(|t| t.melting_reading())
                .is_some_and(|(melting_k, _)| vessel.temperature.0 < melting_k)
    })
}

/// Is the only liquid in this vessel the solid's own melt?
///
/// Copper(I) oxide half-melted at 1517 K is one substance in two states,
/// and "copper(I) oxide in contact with liquid: no wired solver models
/// this dissolution" read it as a solid sitting in a solvent (sweep D,
/// G-D2, 2026-12-02). A melt of the same species is not a medium the
/// solid could dissolve in; the melting route already placed both.
fn only_own_melt(vessel: &Vessel, species: &SpeciesId) -> bool {
    let mut any = false;
    for p in &vessel.contents {
        let liquid =
            p.phase == Phase::Liquid || (p.phase == Phase::Aqueous && p.species.0 == SOLVENT);
        if !liquid || p.moles.0 <= crate::OBSERVABLE_MOLES {
            continue;
        }
        if &p.species != species {
            return false;
        }
        any = true;
    }
    any
}

/// Is there a liquid here for a solid to be in contact with?
///
/// Not `any(Phase::Liquid | Phase::Aqueous)`, which is what the honesty
/// pass asked until 2026-09-18 and which stays true after the last of the
/// water has left. An AQUEOUS portion is a solute's filing, not a liquid:
/// when a vessel is taken to dryness the solvent portion goes and the
/// solutes keep the phase they were in — [`stranded_solutes`] is the
/// sentence the bench says about exactly that state, *the last of the
/// water is gone and X is still shown as dissolved* — so `any(…)` was
/// reading "there is a liquid here" off matter dissolved in a solvent that
/// had already left. The transcript printed *"Silbernitrat ist mit einer
/// Flüssigkeit in Kontakt"* after it had printed *"das letzte Wasser ist
/// fort"*, about the same vessel, in the same run.
///
/// The medium is therefore measured as a LIQUID — portions filed
/// `Phase::Liquid`, which is water, ethanol, and anything else poured in,
/// plus the solvent itself where a route has filed it aqueous — and
/// measured against [`crate::OBSERVABLE_MOLES`] rather than against zero,
/// so that this pass and [`solvent_state`] read the same beaker. They did
/// not: `solvent_state` has always used that threshold, so a vessel it
/// called `Absent` was one this predicate called wet.
///
/// It gates all three of the pass's per-solid sentences — the insoluble
/// verdict and both unmodelled-dissolution apologies — because all three
/// are claims about a solid meeting a liquid and none of them is true
/// without one.
pub fn liquid_medium_present(vessel: &Vessel) -> bool {
    let solvent = SpeciesId::new(SOLVENT);
    let liquid: f64 = vessel
        .contents
        .iter()
        .filter(|p| p.phase == Phase::Liquid || (p.phase == Phase::Aqueous && p.species == solvent))
        .map(|p| p.moles.0)
        .sum();
    liquid > crate::OBSERVABLE_MOLES
}

/// How much of `species` is standing in this vessel in any phase but solid.
///
/// The evidence behind the words *it is still all there*, which until
/// 2026-09-18 were not evidence-based at all: they were the tail of a
/// sentence read out of the solubility table, and a table cannot know what
/// the solve that just ran did with the lump. The transcript that found it
/// printed *0.000001 mol chalk dissolved* and *chalk … is still all there*
/// one line apart, about the same chalk, because [`saturation_moves`] had
/// moved a micromole of it into the aqueous compartment on the reviewed
/// limit — the very limit the sentence beside it was quoting.
///
/// Any phase but solid, rather than the aqueous one alone: what the clause
/// claims is that the SOLID is undiminished, and a portion that has melted
/// or sublimed is as absent from it as one that has dissolved.
fn outside_the_solid(vessel: &Vessel, species: &SpeciesId) -> f64 {
    vessel
        .contents
        .iter()
        .filter(|p| &p.species == species && p.phase != Phase::Solid)
        .map(|p| p.moles.0)
        .sum()
}

/// The verdict on a solid whose reviewed solubility is below what a beaker
/// could show — in the words the vessel supports, not the table's.
///
/// Both facts in the transcript were true and both are worth saying: chalk
/// really is practically insoluble, AND a measurable trace of it really did
/// go into solution. Only the clause claiming the lump was untouched was
/// false, and it was false because it was asserted rather than checked. So
/// the check is made here and it picks the sentence.
///
/// **Two keys and not one interpolated clause**, which matters to #667's
/// repetition suppression rather than to the reader: that mechanism holds
/// what STANDS and compares [`Phrase::shape`], and a shape carries the key
/// and the slot kinds. Two keys are two shapes, so the step on which a
/// trace first goes into solution is a change in what is standing and is
/// announced, and the steps after it are an echo and are not.
///
/// **And no amount in the sentence**, deliberately, for the other half of
/// the same mechanism: `Slot::Number` is `#` in a shape, so a sentence
/// carrying a moving measurement would stand while its number went stale.
/// How MUCH went is `Event::Dissolved`'s sentence, which fires on the step
/// it happens; this one is about the standing state of the solid.
/// A reviewed solubility, printed so it is still a number.
///
/// This said `{limit:.4}`, and four decimals is enough for chalk's 0.0013
/// and for nothing sparingly soluble. Every value the 2026-09-21 sourcing
/// pass added lands under it: silver chloride's 0.00015049, barium
/// sulfate's 0.00024739, copper(II) oxide's 0.0000199 and iron(III)
/// hydroxide's 0.0000151 all rendered as **"0.0000 g per 100 mL"** — a
/// sentence citing a measurement and then printing zero, which reads as
/// the engine having no figure rather than having a very small one.
/// Thirteen golden lines said it before any of those arrived, because
/// sulfur already did.
///
/// Two significant figures instead, with the decimals that takes. Two
/// because that is what the underlying measurements carry — Almkvist
/// published 0.155 and 0.146 mg/L and took their mean — and printing more
/// would claim precision nobody measured.
///
/// **Never fewer than four decimals**, though, which the first draft of
/// this got wrong: two significant figures alone turns slaked lime's
/// 0.15633 into "0.16" and gypsum's 0.25395 into "0.25", so a fix for
/// values that printed as nothing would have coarsened every value that
/// printed correctly. The floor keeps those at 0.1563 and 0.2540, exactly
/// as before. Anything at or above a gram keeps the plain two-decimal
/// form a reader expects.
fn significant_grams(limit: f64) -> String {
    if !limit.is_finite() || limit <= 0.0 {
        return "0".to_string();
    }
    if limit >= 1.0 {
        return format!("{limit:.2}");
    }
    // The first significant digit sits at this decimal place; keep two of
    // them. Never fewer than the four decimals this printed before, so no
    // value that already read correctly loses a digit: 0.1563 stays
    // 0.1563 rather than becoming 0.16.
    let places = ((-limit.log10().floor()) as usize + 1).max(4);
    format!("{limit:.places$}", places = places.min(12))
}

fn insoluble_verdict(vessel: &Vessel, species: &SpeciesId, name: &str, limit: f64) -> Phrase {
    let slots = || {
        vec![
            ("name".to_string(), Slot::term("species", name)),
            ("limit".to_string(), Slot::number(significant_grams(limit))),
        ]
    };
    if outside_the_solid(vessel, species) > 0.0 {
        Phrase::new(
            "inert.insoluble-in-water-trace-in-solution",
            "{name} hardly dissolves in water: its reviewed solubility is {limit} g per 100 mL, which is below anything a beaker would show. A trace of it is in solution; the rest is still there",
            slots(),
        )
    } else {
        Phrase::new(
            "inert.insoluble-in-water",
            "{name} does not dissolve in water: its reviewed solubility is {limit} g per 100 mL, which is below anything a beaker would show. It is still all there",
            slots(),
        )
    }
}

pub struct HonestyEquilibrator;

impl Equilibrator for HonestyEquilibrator {
    fn name(&self) -> &'static str {
        "honesty"
    }

    fn route_kind(&self) -> SolverRouteKind {
        SolverRouteKind::Qualitative
    }

    fn chemistry_applies(&self, _vessel: &Vessel) -> bool {
        false
    }

    fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
        // Oxidant/reductant pairs no writer prices are said first, before
        // any early return below: a silent unreacted pair reads as
        // "nothing happens" (halogen_redox::unpriced_notes owns the table).
        let mut events = crate::halogen_redox::unpriced_notes(vessel);
        // A dry solid past its decomposition point that no route took
        // apart (sweep D, G-D1): said here, after every route has run.
        events.extend(crate::salt_decomposition::unsourced_decompositions(vessel));
        events.extend(crate::solubility::waiting_for_a_seed(vessel));
        // What the reader was last told about each solid here, and what
        // will be standing when this pass ends. See `Vessel::honesty_said`:
        // these sentences answer the same question every step and used to
        // answer it out loud every step.
        //
        // Taking it leaves the field EMPTY, which is what every early
        // return below wants: a pass that stopped at the solvent's own
        // boundary is not standing over any solid, so the next pass that
        // does reach the loop says its sentences again.
        let previously_said = std::mem::take(&mut vessel.honesty_said);
        // A sentence another pass owns (the displacement wrapper's
        // `metal-outside-series`) is not this pass's to forget: carry it
        // through every return below, or it is news again every step.
        let carried: Vec<String> = previously_said
            .iter()
            .filter(|shape| crate::displacement::owns_sentence(shape))
            .cloned()
            .collect();
        vessel.honesty_said.clone_from(&carried);
        let mut standing: Vec<String> = carried;
        // The solvent's own state is asked FIRST, before the "a solution
        // was characterised, so there is no gap" early return below.
        //
        // That order is the whole point. `StateEquilibrator` withdraws
        // `vessel.solution` the moment it freezes or boils anything, but
        // the phase-coupled loop then runs the chemistry again over
        // whatever liquid is left. For ice that answer means nothing, and an
        // early return would let it stand; for a boil whose heat is spent it
        // is the answer (`solvent_state`).
        if let Some(boundary) = crate::nonaqueous::non_water_matrix_boundary(vessel) {
            events.push(boundary);
            return Ok(events);
        }
        if let Some(solution) = &vessel.solution {
            if solution.ph.is_finite() {
                vessel.last_settled_ph = Some(solution.ph);
            }
        }
        let state = solvent_state(vessel);
        if let Some((reason, cause)) = state.boundary() {
            events.push(Event::not_modeled(vessel.id, cause, reason));
            // And withdraw the reading itself, so `PhMeter::applies` is
            // false and the conductivity meter and the pH badge go with
            // it. Reporting the boundary in prose while the instrument
            // still answers would be the honesty pass contradicting the
            // bench in the same breath.
            vessel.solution = None;
            return Ok(events);
        }
        // The aqueous solver answered on a dataset whose activity model is
        // fitted only to a stated molality, and this solution lies past it
        // (`kerotakis_phreeqc::activity_range`). Same shape as the boundary
        // above: state the reason and withdraw the activity-derived answer,
        // so the pH meter and badge refuse instead of reporting an
        // extrapolated number. Contents are not touched. The provenance
        // check keeps a stale record from another route from withdrawing a
        // valid answer.
        if let Some(reason) = vessel.activity_range_refusal.clone() {
            let routed_here = vessel
                .solution
                .as_ref()
                .and_then(|solution| solution.provenance.as_ref())
                .is_some_and(|provenance| provenance.dataset.contains("pitzer.dat"));
            if routed_here {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                vessel.solution = None;
                return Ok(events);
            }
        }
        if vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.scope == crate::vessel::SolutionScope::Complete)
        {
            return Ok(events);
        }
        let has_liquid = liquid_medium_present(vessel);
        // Water above the aqueous model's temperature ceiling: the engine
        // stood aside on purpose, and the reason has to be spoken —
        // a silent stand-aside reads as "nothing dissolved here".
        if vessel.temperature.0 > AQUEOUS_MODEL_CEILING_K
            && vessel
                .contents
                .iter()
                .any(|p| p.species == SpeciesId::new(SOLVENT) && p.phase != Phase::Solid)
        {
            let reason = Phrase::new(
                "not-modeled.aqueous-temperature-ceiling",
                "the aqueous model's temperature ceiling at {temperature} °C: the shipped thermodynamic databases' temperature expressions end there, so this solution is reported uncharacterised rather than extrapolated",
                vec![(
                    "temperature".to_string(),
                    Slot::number(format!(
                        "{:.0}",
                        Kelvin(AQUEOUS_MODEL_CEILING_K).to_celsius()
                    )),
                )],
            );
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                reason,
            ));
            return Ok(events);
        }
        // Water in the minority beside an organic solvent: the aqueous
        // engine stood aside (CAP-23 rung 3) and the reason is the
        // dielectric environment, which is worth a sentence of its own —
        // but only when something is actually dissolved there. A clean
        // water–ethanol distillate has no ions to speciate, and an
        // apology about ionic speciation over pure solvents is noise
        // dressed as honesty.
        let has_solute = vessel.contents.iter().any(|p| {
            p.species.0 != SOLVENT
                && (p.species.0 == "CH3COOH"
                    || !crate::nonaqueous::KNOWN_SOLVENTS.contains(&p.species.0.as_str()))
                && p.phase != Phase::Gas
        });
        // ...and not when the curated chemistry already answered in this
        // medium: permanganate meeting ethanol reacts by the curated
        // route, whose own water byproduct would otherwise trip this
        // apology right after the answer. The curated product in the
        // vessel is the evidence the medium was handled.
        let curated_answered = vessel
            .contents
            .iter()
            .any(|p| curated_solid_product(&p.species));
        if let Some(x) = crate::nonaqueous::water_fraction_among_solvents(vessel) {
            if has_solute
                && !curated_answered
                && x < crate::nonaqueous::AQUEOUS_WATER_FRACTION_FLOOR
            {
                let reason = Phrase::new(
                    "not-modeled.mostly-organic-solvent",
                    "a mixed solvent that is mostly organic (water is {percent}% of the liquid): the shipped activity models assume water as the solvent, and in this dielectric environment their equilibrium constants do not apply, so ionic speciation here is reported uncharacterised",
                    vec![(
                        "percent".to_string(),
                        Slot::number(format!("{:.0}", x * 100.0)),
                    )],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
                return Ok(events);
            }
        }
        for p in &vessel.contents {
            // Frozen solvent is not an unmodelled dissolution — the state
            // pass just explained it, and saying "ice in contact with
            // liquid: no solver models this" would be noise dressed as
            // honesty.
            if p.species == SpeciesId::new(SOLVENT) {
                continue;
            }
            if p.phase == Phase::Solid && has_liquid && !only_own_melt(vessel, &p.species) {
                // A pair the non-aqueous rung has a computed verdict for
                // was already answered; an apology after an answer is
                // noise dressed as honesty.
                if let Some(solvent) = crate::nonaqueous::single_organic_solvent(vessel) {
                    if crate::nonaqueous::verdict_exists(&p.species, solvent) {
                        continue;
                    }
                }
                // A solid that a curated reaction produces is not an
                // unmodelled mystery — the reaction just put it there.
                // The water byproduct of the reaction can break
                // single_organic_solvent, so this check is independent.
                if curated_solid_product(&p.species) {
                    continue;
                }
                // A liquid the cold has frozen is not an unmodelled reagent
                // either: a phase route just put it in that state, on a
                // curated melting point, and the apology would read as
                // "nobody has modelled frozen ethanol" in the same breath
                // as the route that froze it.
                if frozen_liquid(vessel, &p.species) {
                    continue;
                }
                if crate::starch_iodine::covers_solid(vessel, &p.species) {
                    continue;
                }
                // Salts melting into one another are `melts`'.
                if crate::melts::melts_with_others(vessel, &p.species.0) {
                    continue;
                }
                // Lumps wait for time to pass (`mineral_rate`).
                if crate::mineral_rate::held_moles(vessel, &p.species.0) >= p.moles.0 {
                    continue;
                }
                if crate::biuret::covers_solid(vessel, &p.species) {
                    continue;
                }
                if crate::reducing_sugar::produced_solid(vessel, &p.species) {
                    continue;
                }
                if crate::haloform::produced_solid(vessel, &p.species) {
                    continue;
                }
                // Starch that amylase is digesting over bench time
                // (`starch_amylase`, 2026-11-11) is wired, not unmodelled.
                if crate::starch_amylase::consumes(vessel, &p.species) {
                    continue;
                }
                // A declared kinetic catalyst is already wired even when
                // this equilibrium rung cannot speciate the salt. The slow
                // clock consumes its catalytic effect and deliberately leaves
                // its inventory unchanged, so an "unmodelled reaction"
                // apology here would contradict the computed result.
                if crate::kinetics::applicable(vessel).iter().any(|reaction| {
                    reaction
                        .catalysts
                        .iter()
                        .any(|catalyst| catalyst.species == p.species.0)
                }) {
                    continue;
                }
                let name = species::lookup(&p.species)
                    .map(|d| d.name)
                    .unwrap_or(p.species.0.as_str());
                // A registry flag describes speciation coverage, not phase
                // transfer. Missing reviewed solubility takes precedence;
                // otherwise describe the remaining solid without claiming
                // it dissolved. The phase owner alone books that transfer.
                // A reviewed solubility of essentially zero is not a gap,
                // it is the answer. "Does sand dissolve overnight?" was
                // reaching `not yet modelled` — the bench declining to say
                // what the registry already knew — and a learner cannot
                // tell that from "nobody has modelled this yet". Where a
                // solubility has been reviewed and is below what a beaker
                // could show, the bench says so and stops refusing.
                // ...but only where nothing else in the bench is about to
                // consume it. Starch is insoluble in cold water AND is what
                // amylase digests, and the first draft of this branch had
                // the bench print "starch does not react" in the same run
                // as `2 (C6H10O5) + H2O ->[amylase] C12H22O11`. A true
                // sentence about dissolution, said where it reads as a
                // claim about reactivity, is a false one.
                if !crate::curated::consumes(vessel, &p.species)
                    && !crate::kinetics::consumes(vessel, &p.species)
                    && !crate::starch_amylase::consumes(vessel, &p.species)
                {
                    if let Some(limit) = species::lookup(&p.species)
                        .and_then(|d| d.aqueous_solubility_at(vessel.temperature.0))
                        .filter(|limit| *limit < 0.01)
                    {
                        let reason = insoluble_verdict(vessel, &p.species, name, limit);
                        // Once, not once per step. The only measurement
                        // in it is a reviewed solubility read out of the
                        // registry, so it cannot move while the sentence
                        // stands — see `Vessel::honesty_said`.
                        let shape = reason.shape();
                        if !previously_said.contains(&shape) {
                            events.push(Event::Inert {
                                vessel: vessel.id,
                                species: p.species.clone(),
                                why: reason.render(Locale::EN),
                                computed: false,
                                spent: None,
                                reason: Some(reason),
                            });
                        }
                        standing.push(shape);
                        continue;
                    }
                }
                if saturated_with(vessel, &p.species) {
                    continue;
                }
                let named = vec![("name".to_string(), Slot::term("species", name))];
                // The sentence is about water; a melt or a spirit is not it.
                let in_water = vessel
                    .contents
                    .iter()
                    .any(|q| q.species.0 == "water" && q.phase == Phase::Liquid);
                let (reason, cause) = if let Some(reason) =
                    organic_solid_without_solubility(&p.species, name)
                {
                    (reason, crate::ops::NotModelledCause::NoReviewedDatum)
                } else if in_water
                    && species::lookup(&p.species).is_some_and(|d| d.dissolves_without_speciation)
                {
                    (
                        Phrase::new(
                            "not-modeled.residual-solid-unspeciated",
                            "Some {name} remains solid here: further dissolution or speciation of this solid is not resolved by a wired engine, so no additional contribution to pH or ionic strength is claimed",
                            named,
                        ),
                        crate::ops::NotModelledCause::NotSpeciated,
                    )
                } else {
                    (
                        Phrase::new(
                            "not-modeled.no-dissolution-solver",
                            "{name} in contact with liquid: no wired solver models this dissolution/reaction",
                            named,
                        ),
                        crate::ops::NotModelledCause::NoSolver,
                    )
                };
                // Same treatment, and it needs it for the same reason:
                // neither of these two recipes carries a measurement at
                // all, so a repeat of one is a repeat of the whole
                // sentence. "Silver nitrate in contact with liquid" was
                // said ten times in one transcript.
                let shape = reason.shape();
                if !previously_said.contains(&shape) {
                    events.push(Event::not_modeled(vessel.id, cause, reason));
                }
                standing.push(shape);
            }
        }
        // What stands now, so the next step can tell news from an echo.
        vessel.honesty_said = standing;
        Ok(events)
    }

    /// ARCH-012: native delta — no mutations, only diagnostic events.
    fn equilibrate_delta(
        &mut self,
        vessel: &Vessel,
    ) -> Result<(crate::delta::StateDelta, Vec<Event>), SolveError> {
        let delta = crate::delta::StateDelta::new("honesty");
        let mut events = crate::halogen_redox::unpriced_notes(vessel);
        // A dry solid past its decomposition point that no route took
        // apart (sweep D, G-D1): said here, after every route has run.
        events.extend(crate::salt_decomposition::unsourced_decompositions(vessel));
        events.extend(crate::solubility::waiting_for_a_seed(vessel));

        // Same order and same reason as `equilibrate` above: the solvent's
        // state is asked before a standing answer can short-circuit it.
        // The preview cannot withdraw the reading (it holds the vessel by
        // reference), so it says the sentence and leaves the withdrawal to
        // the pass that owns the mutation.
        if let Some((reason, cause)) = solvent_state(vessel).boundary() {
            events.push(Event::not_modeled(vessel.id, cause, reason));
            return Ok((delta, events));
        }
        if vessel
            .solution
            .as_ref()
            .is_some_and(|solution| solution.scope == crate::vessel::SolutionScope::Complete)
        {
            return Ok((delta, events));
        }

        let has_liquid = liquid_medium_present(vessel);

        for p in &vessel.contents {
            if p.species == SpeciesId::new(SOLVENT) {
                continue;
            }
            if p.phase == Phase::Solid && has_liquid && !only_own_melt(vessel, &p.species) {
                if let Some(solvent) = crate::nonaqueous::single_organic_solvent(vessel) {
                    if crate::nonaqueous::verdict_exists(&p.species, solvent) {
                        continue;
                    }
                }
                if curated_solid_product(&p.species) {
                    continue;
                }
                // A liquid the cold has frozen is not an unmodelled reagent
                // either: a phase route just put it in that state, on a
                // curated melting point, and the apology would read as
                // "nobody has modelled frozen ethanol" in the same breath
                // as the route that froze it.
                if frozen_liquid(vessel, &p.species) {
                    continue;
                }
                if crate::starch_iodine::covers_solid(vessel, &p.species) {
                    continue;
                }
                // Salts melting into one another are `melts`'.
                if crate::melts::melts_with_others(vessel, &p.species.0) {
                    continue;
                }
                // Lumps wait for time to pass (`mineral_rate`).
                if crate::mineral_rate::held_moles(vessel, &p.species.0) >= p.moles.0 {
                    continue;
                }
                if crate::biuret::covers_solid(vessel, &p.species) {
                    continue;
                }
                if crate::reducing_sugar::produced_solid(vessel, &p.species) {
                    continue;
                }
                if crate::haloform::produced_solid(vessel, &p.species) {
                    continue;
                }
                // Starch that amylase is digesting over bench time
                // (`starch_amylase`, 2026-11-11) is wired, not unmodelled.
                if crate::starch_amylase::consumes(vessel, &p.species) {
                    continue;
                }
                if crate::kinetics::applicable(vessel).iter().any(|reaction| {
                    reaction
                        .catalysts
                        .iter()
                        .any(|catalyst| catalyst.species == p.species.0)
                }) {
                    continue;
                }
                let name = species::lookup(&p.species)
                    .map(|d| d.name)
                    .unwrap_or(p.species.0.as_str());
                // A registry flag describes speciation coverage, not phase
                // transfer. Missing reviewed solubility takes precedence;
                // otherwise describe the remaining solid without claiming
                // it dissolved. The phase owner alone books that transfer.
                // A reviewed solubility of essentially zero is not a gap,
                // it is the answer. "Does sand dissolve overnight?" was
                // reaching `not yet modelled` — the bench declining to say
                // what the registry already knew — and a learner cannot
                // tell that from "nobody has modelled this yet". Where a
                // solubility has been reviewed and is below what a beaker
                // could show, the bench says so and stops refusing.
                // ...but only where nothing else in the bench is about to
                // consume it. Starch is insoluble in cold water AND is what
                // amylase digests, and the first draft of this branch had
                // the bench print "starch does not react" in the same run
                // as `2 (C6H10O5) + H2O ->[amylase] C12H22O11`. A true
                // sentence about dissolution, said where it reads as a
                // claim about reactivity, is a false one.
                if !crate::curated::consumes(vessel, &p.species)
                    && !crate::kinetics::consumes(vessel, &p.species)
                    && !crate::starch_amylase::consumes(vessel, &p.species)
                {
                    if let Some(limit) = species::lookup(&p.species)
                        .and_then(|d| d.aqueous_solubility_at(vessel.temperature.0))
                        .filter(|limit| *limit < 0.01)
                    {
                        let reason = insoluble_verdict(vessel, &p.species, name, limit);
                        // The preview holds the vessel by reference, so
                        // it reads what has been said and cannot record
                        // anything: it shows what the pass that owns the
                        // mutation would say, which is the point of a
                        // preview. A caller that ONLY ever previews —
                        // `Orchestrator`, the ARCH-012 path — therefore
                        // still repeats; the live `SolverStack` calls
                        // `equilibrate`, which records.
                        if !vessel.honesty_said.contains(&reason.shape()) {
                            events.push(Event::Inert {
                                vessel: vessel.id,
                                species: p.species.clone(),
                                why: reason.render(Locale::EN),
                                computed: false,
                                spent: None,
                                reason: Some(reason),
                            });
                        }
                        continue;
                    }
                }
                if saturated_with(vessel, &p.species) {
                    continue;
                }
                let named = vec![("name".to_string(), Slot::term("species", name))];
                // The sentence is about water; a melt or a spirit is not it.
                let in_water = vessel
                    .contents
                    .iter()
                    .any(|q| q.species.0 == "water" && q.phase == Phase::Liquid);
                let (reason, cause) = if let Some(reason) =
                    organic_solid_without_solubility(&p.species, name)
                {
                    (reason, crate::ops::NotModelledCause::NoReviewedDatum)
                } else if in_water
                    && species::lookup(&p.species).is_some_and(|d| d.dissolves_without_speciation)
                {
                    (
                        Phrase::new(
                            "not-modeled.residual-solid-unspeciated",
                            "Some {name} remains solid here: further dissolution or speciation of this solid is not resolved by a wired engine, so no additional contribution to pH or ionic strength is claimed",
                            named,
                        ),
                        crate::ops::NotModelledCause::NotSpeciated,
                    )
                } else {
                    (
                        Phrase::new(
                            "not-modeled.no-dissolution-solver",
                            "{name} in contact with liquid: no wired solver models this dissolution/reaction",
                            named,
                        ),
                        crate::ops::NotModelledCause::NoSolver,
                    )
                };
                if !vessel.honesty_said.contains(&reason.shape()) {
                    events.push(Event::not_modeled(vessel.id, cause, reason));
                }
            }
        }

        Ok((delta, events))
    }
}

/// Whether a solid lies under as much of itself as its measured solubility
/// lets into the water: that dissolution is modelled, and finished.
fn saturated_with(vessel: &Vessel, species: &SpeciesId) -> bool {
    let Some(data) = species::lookup(species) else {
        return false;
    };
    crate::solubility::is_molecule(data.key)
        && !data.dissolves_without_speciation
        && vessel
            .contents
            .iter()
            .any(|p| p.species == *species && p.phase == Phase::Aqueous && p.moles.0 > 0.0)
}

/// D3-AN-004: an organic molecular solid the bench has no reviewed aqueous
/// solubility for is not "unmodelled by any solver" — the dissolution
/// route exists and is the same one every other solid takes; what is
/// missing is the one number it needs. Said as that, typed, so a database
/// row is visibly what would fix it (`organic_solid_solubility`).
fn organic_solid_without_solubility(species: &SpeciesId, name: &str) -> Option<Phrase> {
    let data = species::lookup(species)?;
    if !crate::organic_solid_solubility::is_organic_molecular(data)
        || data
            .aqueous_solubility_at(crate::units::Kelvin::STANDARD.0)
            .is_some()
    {
        return None;
    }
    Some(Phrase::new(
        "not-modeled.organic-solid-no-solubility",
        "{name} stays an undissolved solid: the dissolution route has no reviewed aqueous solubility for it, so none of it is counted as dissolved",
        vec![("name".to_string(), Slot::term("species", name))],
    ))
}

/// D3-AN-004: a curated reaction drew `species` straight from its
/// undissolved solid while liquid water was present and no reviewed
/// solubility could have dissolved it first. The reaction is still booked —
/// the stoichiometry is the row's — but it is labelled as a solid-phase
/// step, so it cannot read as a solution reaction the dissolution route
/// had declined to set up.
pub fn solid_phase_reaction_label(species: &SpeciesId, equation: &str) -> Phrase {
    let name = species::lookup(species)
        .map(|d| d.name)
        .unwrap_or(species.0.as_str());
    Phrase::new(
        "not-modeled.solid-phase-reaction",
        "{name} reacted directly from the undissolved solid in {equation}: no reviewed aqueous solubility dissolves it first, so this is booked as a solid-phase step and no dissolution or rate is claimed",
        vec![
            ("name".to_string(), Slot::term("species", name)),
            ("equation".to_string(), Slot::text(equation.to_string())),
        ],
    )
}

/// Whether a curated reactant drawn from solid inventory needs that label:
/// an organic molecular solid, liquid water present, and no reviewed
/// aqueous solubility at the vessel's temperature.
pub fn needs_solid_phase_label(vessel: &Vessel, species: &SpeciesId) -> bool {
    species::lookup(species).is_some_and(|data| {
        crate::organic_solid_solubility::is_organic_molecular(data)
            && data.aqueous_solubility_at(vessel.temperature.0).is_none()
    }) && vessel
        .contents
        .iter()
        .any(|p| p.species.0 == SOLVENT && p.phase == Phase::Liquid && p.moles.0 > 0.0)
}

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

#[cfg(test)]
mod solubility_printing_tests {
    use super::significant_grams;

    /// The defect: a sentence that cites a reviewed measurement and then
    /// prints zero. Every one of these is a value somebody measured and
    /// somebody else sourced.
    #[test]
    fn a_reviewed_measurement_never_prints_as_zero() {
        for (grams, why) in [
            (0.000_015_1_f64, "Fe(OH)3, Almkvist 1918"),
            (0.000_019_9, "CuO, Pechet 1940"),
            (0.000_150_49, "AgCl, Melcher 1910"),
            (0.000_247_39, "BaSO4, Melcher 1910"),
            (0.001_3, "chalk, which already printed"),
        ] {
            let printed = significant_grams(grams);
            assert!(
                printed.chars().any(|c| ('1'..='9').contains(&c)),
                "{why}: {grams} printed as {printed}, which says the engine has no figure"
            );
        }
    }

    /// The first draft of the fix coarsened these, which would have traded
    /// one wrong sentence for a dozen.
    #[test]
    fn values_that_already_printed_correctly_are_untouched() {
        assert_eq!(significant_grams(0.001_3), "0.0013");
        assert_eq!(significant_grams(0.156_33), "0.1563");
        assert_eq!(significant_grams(0.253_95), "0.2540");
        assert_eq!(significant_grams(0.200_8), "0.2008");
    }

    /// `{limit:.4}` gave silver chloride and barium sulfate the same
    /// "0.0002", and they differ by two thirds.
    #[test]
    fn two_different_solids_no_longer_read_the_same() {
        assert_ne!(
            significant_grams(0.000_150_49),
            significant_grams(0.000_247_39)
        );
    }

    #[test]
    fn a_soluble_salt_does_not_carry_four_meaningless_decimals() {
        assert_eq!(significant_grams(35.84), "35.84");
    }

    #[test]
    fn nothing_and_nonsense_do_not_panic() {
        assert_eq!(significant_grams(0.0), "0");
        assert_eq!(significant_grams(-1.0), "0");
        assert_eq!(significant_grams(f64::NAN), "0");
        // Absurdly small still terminates, at the 12-decimal ceiling.
        assert!(significant_grams(1e-30).len() < 20);
    }
}

#[cfg(test)]
mod route_trace_tests {
    use super::*;

    struct TestRoute {
        name: &'static str,
        applies: bool,
        kind: SolverRouteKind,
    }

    /// A solver that gives off one gas, for the step ledger below.
    struct GasRoute(&'static str, f64);

    impl Equilibrator for GasRoute {
        fn name(&self) -> &'static str {
            "gas-route"
        }

        fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            Ok(vec![Event::GasEvolved {
                vessel: vessel.id,
                species: SpeciesId::new(self.0),
                moles: Moles(self.1),
            }])
        }
    }

    #[test]
    fn the_stack_books_each_solvers_gas_on_the_step_before_the_next_runs() {
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "v1");
        vessel.step_start = Some(crate::vessel::StepStart::capture(&vessel));
        let mut stack = SolverStack::new(vec![
            Box::new(GasRoute("CO2", 0.01)),
            Box::new(GasRoute("CO2", 0.02)),
            Box::new(GasRoute("O2", 0.005)),
        ]);
        let events = stack.equilibrate(&mut vessel).expect("equilibrates");
        assert_eq!(events.len(), 3);
        let start = vessel
            .step_start
            .as_ref()
            .expect("the stack does not clear the snapshot");
        assert_eq!(start.gas_out.len(), 2);
        let co2 = start
            .gas_out
            .iter()
            .find(|(s, _)| s.0 == "CO2")
            .unwrap()
            .1
             .0;
        assert!((co2 - 0.03).abs() < 1e-12, "{co2}");
        // Without a snapshot nothing is booked and nothing breaks.
        let mut bare = Vessel::new(crate::vessel::VesselId(1), "v2");
        stack.equilibrate(&mut bare).expect("equilibrates");
        assert!(bare.step_start.is_none());
    }

    /// A solver whose gas stays in a sealed headspace.
    struct ContainedRoute;

    impl Equilibrator for ContainedRoute {
        fn name(&self) -> &'static str {
            "contained-route"
        }

        fn equilibrate(&mut self, vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            let species = SpeciesId::new("CO2");
            let kept = vessel.retain_gas(species.clone(), Moles(0.01));
            assert!(kept, "a sealed headspace keeps its gas");
            Ok(vec![Event::GasContained {
                vessel: vessel.id,
                species,
                moles: Moles(0.01),
            }])
        }
    }

    #[test]
    fn gas_kept_in_a_headspace_is_not_booked_as_gas_that_left() {
        // Booking it would count it twice: once as the `Phase::Gas` portion
        // the headspace holds, once as an outward transfer.
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "sealed");
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        vessel.step_start = Some(crate::vessel::StepStart::capture(&vessel));
        let mut stack = SolverStack::new(vec![Box::new(ContainedRoute)]);
        stack.equilibrate(&mut vessel).expect("equilibrates");
        assert!(vessel.step_start.as_ref().unwrap().gas_out.is_empty());
        assert!((vessel.moles_of(&SpeciesId::new("CO2")).0 - 0.01).abs() < 1e-12);
    }

    impl Equilibrator for TestRoute {
        fn name(&self) -> &'static str {
            self.name
        }

        fn route_kind(&self) -> SolverRouteKind {
            self.kind
        }

        fn applies(&self, _vessel: &Vessel) -> bool {
            self.applies
        }

        fn equilibrate(&mut self, _vessel: &mut Vessel) -> Result<Vec<Event>, SolveError> {
            Ok(Vec::new())
        }
    }

    /// A routing announcement is narration, and the route record says so.
    ///
    /// `kero coverage curiosity` reads a Computed route with events as
    /// "this solver produced an answer". The aqueous pass announces its
    /// routing on vessels it computes no chemistry for — a beaker of plain
    /// water — so counting the announcement would file routine water setup
    /// as a computed result and move rows that have nothing to do with
    /// provenance.
    #[test]
    fn a_routing_announcement_is_not_counted_as_an_answer() {
        let vessel = crate::vessel::VesselId(0);
        let provenance = crate::vessel::Provenance::new(
            "test engine",
            "test.dat",
            "test model",
            Vec::new(),
            // The REAL sentence for this key, not a placeholder. The
            // engine locale lint scans this file as a composer and does
            // not know a `#[cfg(test)]` block from the rest of it, so a
            // fixture that reuses a live key with stand-in prose reads to
            // the lint as one key meaning two different things — which is
            // precisely the defect the lint exists to catch, and it was
            // right to say so. The test does not care what the sentence
            // is; the catalogue does.
            Phrase::bare(
                "routing.default-inorganic",
                "the default inorganic aqueous dataset",
            ),
        );
        let announcement = Event::SolutionRouted { vessel, provenance };
        let characterised = Event::SolutionCharacterized {
            vessel,
            ph: 7.0,
            ionic_strength: 0.0,
        };
        assert_eq!(answer_event_count(&[]), 0);
        assert_eq!(answer_event_count(std::slice::from_ref(&announcement)), 0);
        assert_eq!(answer_event_count(std::slice::from_ref(&characterised)), 1);
        assert_eq!(
            answer_event_count(&[announcement, characterised]),
            1,
            "the answer counts and the sentence about it does not"
        );
    }

    #[test]
    fn an_explicit_model_boundary_is_not_a_successful_route_answer() {
        let mut vessel = Vessel::new(crate::vessel::VesselId(0), "peroxide domain boundary");
        vessel.deposit(SpeciesId::new("H2O2"), Moles(0.1), Phase::Liquid);
        let before = serde_json::to_value(&vessel.contents).unwrap();
        let mut stack = SolverStack::new(vec![Box::new(HonestyEquilibrator)]);
        let events = stack.equilibrate(&mut vessel).unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], Event::NotYetModeled { .. }));
        assert_eq!(serde_json::to_value(&vessel.contents).unwrap(), before);
        assert_eq!(answer_event_count(&events), 0);
        assert_eq!(stack.last_routes.len(), 1);
        assert!(matches!(
            stack.last_routes[0].outcome,
            SolverRouteOutcome::Succeeded { event_count: 0 }
        ));
    }

    #[test]
    fn stack_records_typed_routes_without_changing_events() {
        let mut stack = SolverStack::new(vec![
            Box::new(TestRoute {
                name: "computed-test",
                applies: false,
                kind: SolverRouteKind::Computed,
            }),
            Box::new(TestRoute {
                name: "curated-test",
                applies: true,
                kind: SolverRouteKind::Curated,
            }),
        ]);
        let events = stack.equilibrate(&mut Vessel::new(crate::vessel::VesselId(0), "beaker"));
        assert!(events.expect("stack succeeds").is_empty());
        assert_eq!(stack.last_routes.len(), 2);
        assert_eq!(
            stack.last_routes[0].outcome,
            SolverRouteOutcome::NotApplicable
        );
        assert_eq!(stack.last_routes[1].kind, SolverRouteKind::Curated);
        assert_eq!(
            stack.last_routes[1].outcome,
            SolverRouteOutcome::Succeeded { event_count: 0 }
        );
    }

    /// GUI-052: a declining solver says which vessel it looked at and, if
    /// it overrides `capability()`, why it declined. The default adapter
    /// still gives a sentence, so a reader is never left with a bare "no".
    #[test]
    fn declined_routes_name_the_vessel_and_the_reason() {
        let mut stack = SolverStack::new(vec![Box::new(TestRoute {
            name: "computed-test",
            applies: false,
            kind: SolverRouteKind::Computed,
        })]);
        let mut vessel = Vessel::new(crate::vessel::VesselId(3), "beaker");
        stack.equilibrate(&mut vessel).expect("stack succeeds");
        assert_eq!(
            stack.last_routes[0].vessel,
            Some(crate::vessel::VesselId(3))
        );
        let reason = stack.last_routes[0]
            .reason
            .as_deref()
            .expect("a decline carries the solver's own sentence");
        assert!(reason.contains("computed-test"), "{reason}");
    }

    /// A route that answered has nothing to explain, and the wire says so
    /// by omission rather than by a null.
    #[test]
    fn answered_routes_carry_no_reason() {
        let mut stack = SolverStack::new(vec![Box::new(TestRoute {
            name: "curated-test",
            applies: true,
            kind: SolverRouteKind::Curated,
        })]);
        stack
            .equilibrate(&mut Vessel::new(crate::vessel::VesselId(0), "beaker"))
            .expect("stack succeeds");
        assert_eq!(stack.last_routes[0].reason, None);
        let wire = serde_json::to_value(&stack.last_routes[0]).expect("route serialises");
        assert!(wire.get("reason").is_none(), "{wire}");
        assert_eq!(wire["vessel"], serde_json::json!(0));
    }
}

#[cfg(test)]
mod phase_residual_certificate_tests {
    use super::*;
    use crate::vessel::{Provenance, SolutionInfo, SpeciesDetail, VesselId};

    // Frozen independent Decimal/Simpson references in
    // audits/water-fusion-authority-20261023/references.json, T=270 K.
    const ACTIVITY_270: f64 = 0.969_899_189_624_049_9;
    const FUSION_270_J_MOL: f64 = 5_889.397_339_398_314;

    fn fresh_brine() -> Vessel {
        let kg = 5.0 * crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let particles = (1.0 / ACTIVITY_270 - 1.0) / crate::constants::WATER_MOLAR_MASS_KG_PER_MOL;
        let mut vessel = Vessel::new(VesselId(0), "frozen-reference brine");
        vessel.temperature = Kelvin(270.0);
        vessel.deposit(SpeciesId::new(SOLVENT), Moles(5.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new(SOLVENT), Moles(1.0), Phase::Solid);
        for name in ["Na+", "Cl-"] {
            vessel.deposit(
                SpeciesId::new(name),
                Moles(particles * kg / 2.0),
                Phase::Aqueous,
            );
        }
        vessel.solution = Some(SolutionInfo {
            scope: crate::vessel::SolutionScope::Complete,
            solvent_kg: Some(kg),
            particle_molality: Some(particles),
            pe: None,
            redox: vec![],
            ph: 7.0,
            ionic_strength: particles / 2.0,
            species: ["Na+", "Cl-"]
                .into_iter()
                .map(|name| SpeciesDetail {
                    name: name.into(),
                    molality: particles / 2.0,
                    activity: particles / 2.0,
                })
                .collect(),
            provenance: Some(Provenance {
                engine: "synthetic certified-residual test".into(),
                dataset: "frozen independent reference".into(),
                model: "declared ideal activity".into(),
                dataset_sources: vec![],
                routing: "unit control".into(),
                routing_phrase: None,
                dataset_phrase: None,
                model_phrase: None,
            }),
            solvent_activity: None,
        });
        assert!((vessel_transitions(&vessel).0.freezing_k - 270.0).abs() < 1e-9);
        assert!((crate::water_fusion::enthalpy_at(270.0).unwrap() - FUSION_270_J_MOL).abs() < 2e-6);
        vessel
    }

    fn tiny_trial(fresh: &Vessel) -> (Vessel, Vec<Event>) {
        // A predeclared 10 nJ latent proposal, priced with the independent
        // reference above. It is not taken from a failed native trace.
        let transfer = 1e-8 / FUSION_270_J_MOL;
        let mut trial = fresh.clone();
        for portion in &mut trial.contents {
            if portion.species.0 == SOLVENT && portion.phase == Phase::Liquid {
                portion.moles = Moles(portion.moles.0 - transfer);
            }
        }
        trial.deposit(SpeciesId::new(SOLVENT), Moles(transfer), Phase::Solid);
        trial.temperature = Kelvin(fresh.temperature_after(1e-8));
        trial.solution = None;
        let event = Event::state_changed(
            fresh.id,
            SpeciesId::new(SOLVENT),
            Phase::Liquid,
            Phase::Solid,
            Kelvin(270.0),
            -3.15,
            Moles(transfer),
        );
        (trial, vec![event])
    }

    #[test]
    fn frozen_reference_microproposal_has_a_joint_material_and_energy_certificate() {
        let fresh = fresh_brine();
        let (trial, events) = tiny_trial(&fresh);
        let liquidus = certified_phase_residual(&fresh, &fresh, &trial, &events, &[], true)
            .expect("frozen-reference residual is within every budget");
        assert!((liquidus - 270.0).abs() < 1e-9);
        assert!(certified_phase_residual(&fresh, &fresh, &trial, &events, &[], false).is_none());
    }

    #[test]
    fn small_water_proposal_cannot_hide_chemical_drift_or_invalid_native_state() {
        let fresh = fresh_brine();
        let (trial, events) = tiny_trial(&fresh);
        let mut changed = fresh.clone();
        changed.deposit(SpeciesId::new("Na+"), Moles(1e-5), Phase::Aqueous);
        assert!(certified_phase_residual(&changed, &fresh, &trial, &events, &[], true).is_none());

        // Moving a represented ion between phases conserves every element
        // and formal charge, but is still a real chemistry-state change.
        let mut redistributed = fresh.clone();
        redistributed
            .contents
            .iter_mut()
            .find(|portion| portion.species.0 == "Na+")
            .unwrap()
            .phase = Phase::Solid;
        assert!(phase_ledger_delta(&redistributed, &fresh).unwrap() <= 1e-10);
        assert!(phase_inventory_delta(&redistributed, &fresh, false).unwrap() > 1e-10);
        assert!(
            certified_phase_residual(&redistributed, &fresh, &trial, &events, &[], true).is_none()
        );

        let mut diagnostic_drift = fresh.clone();
        diagnostic_drift.solution.as_mut().unwrap().ph += 0.1;
        assert!(
            certified_phase_residual(&diagnostic_drift, &fresh, &trial, &events, &[], true)
                .is_none()
        );

        let mut missing = fresh.clone();
        missing.solution.as_mut().unwrap().particle_molality = None;
        assert!(certified_phase_residual(&fresh, &missing, &trial, &events, &[], true).is_none());
        missing.solution.as_mut().unwrap().particle_molality = Some(f64::NAN);
        assert!(certified_phase_residual(&fresh, &missing, &trial, &events, &[], true).is_none());

        let mut outside_liquidus = fresh.clone();
        outside_liquidus
            .solution
            .as_mut()
            .unwrap()
            .particle_molality = Some(50.0);
        assert!(!vessel_transitions(&outside_liquidus)
            .0
            .freezing_k
            .is_finite());
        assert!(
            certified_phase_residual(&fresh, &outside_liquidus, &trial, &events, &[], true)
                .is_none()
        );

        let mut outside = fresh.clone();
        outside.temperature = Kelvin(251.0);
        assert!(certified_phase_residual(&fresh, &outside, &trial, &events, &[], true).is_none());
    }
}
