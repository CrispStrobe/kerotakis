//! Canonical physical closure, thermal fixed-point convergence, and whole-step event reconciliation.

use super::*;

pub(super) struct SolveSetup {
    pub(super) problem: Problem,
    pub(super) db_tag: &'static str,
    /// Why this dataset, as a RECIPE rather than a finished sentence.
    ///
    /// It is composed here in three pieces — the base choice, an optional
    /// activity-model caveat, and two more clauses added in
    /// `finalize_solution_info` — and every one of them used to be welded
    /// on with `format!`/`push_str`. A reader who does not read English
    /// met all of it in English.
    pub(super) routing: Phrase,
    pub(super) freed_phases: Vec<(String, f64)>,
    pub(super) input: String,
    pub(super) key: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum HeatMode {
    Inactive,
    Priced,
    /// The whole-step state-function balance declined. No partial heat is
    /// charged and the step is characterised at its supplied temperature.
    Unpriced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ComponentCertificate {
    Uncertified,
    Represented,
    ClockWithOpaque,
    /// An open, reviewed gas-reservoir route beside exactly immutable opaque
    /// recipe matter and optical reporters. Actual gas crossings remain owned.
    ReservoirWithOpaque,
}

impl ComponentCertificate {
    pub(super) fn is_certified(self) -> bool {
        self != Self::Uncertified
    }
}

/// One native answer at exactly one original owner temperature/volume. It may
/// guide a private thermal guess, but earns no canonical acceptance until the
/// unchanged strict driver consumes it as its first counted pass.
pub(super) struct AqueousFirstPose {
    pub(super) owner_start: Vessel,
    pub(super) trial: Vessel,
    pub(super) pass: AqueousPass,
}

/// The typed refusal for a step whose whole-step heat ledger is incomplete.
/// The chemistry of the step stands; only its heat is withheld, and the
/// temperature is the one the step was supplied at.
pub(super) fn unpriced_heat_note(
    vessel: kerotakis_core::VesselId,
    unpriced: &enthalpy::Unpriced,
) -> Event {
    Event::not_modeled(
        vessel,
        kerotakis_core::ops::NotModelledCause::NoReviewedDatum,
        Phrase::new(
            "not-modeled.aqueous-heat-unpriced",
            "the reaction heat of this step is not modelled: {species} changed amount and has no reviewed enthalpy on this route. No partial heat is charged; the temperature stays where the step began, and the composition, pH and speciation are unaffected",
            vec![("species".to_string(), Slot::text(unpriced.species.clone()))],
        ),
    )
}

/// The refusal for a step in which an earlier owner (the displacement
/// solver's Hess sum, say) already charged its own heat and only the
/// remainder declines. The earlier heat stands, so the "temperature stays
/// where the step began" wording of [`unpriced_heat_note`] would contradict
/// the thermometer (G-D3).
pub(super) fn unpriced_remainder_heat_note(
    vessel: kerotakis_core::VesselId,
    unpriced: &enthalpy::Unpriced,
) -> Event {
    Event::not_modeled(
        vessel,
        kerotakis_core::ops::NotModelledCause::NoReviewedDatum,
        Phrase::new(
            "not-modeled.aqueous-heat-unpriced-remainder",
            "part of the reaction heat of this step is not modelled: {species} changed amount and has no reviewed enthalpy on this route. The heat of the reaction already priced in this step is charged; nothing more is added for the rest, and the composition, pH and speciation are unaffected",
            vec![("species".to_string(), Slot::text(unpriced.species.clone()))],
        ),
    )
}

/// The heat of a step in which the only thing that went into solution is a
/// molecule no database speciates (urea, glucose). Such a vessel is routed
/// to the solvent relation, which never ran the whole-step heat balance, so
/// the dissolution used to leave the thermometer where it was AND say
/// nothing about it. The same ledger term the full balance uses
/// ([`enthalpy::molecular_dissolution`]) prices it here, from the step's
/// snapshot; a molecule without a reviewed enthalpy gets the same typed
/// refusal the full balance gives, and the temperature is kept.
pub(super) fn molecular_dissolution_heat(start: &Vessel, vessel: &mut Vessel) -> Vec<Event> {
    if !matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
        || !kerotakis_core::aqueous_continuation::whole_step_heat_available(start)
    {
        return Vec::new();
    }
    let before = match &vessel.step_start {
        Some(snapshot) => snapshot.contents.clone(),
        None => start.contents.clone(),
    };
    let quote = enthalpy::molecular_dissolution(&before, &vessel.contents);
    if let Some(unpriced) = &quote.unpriced {
        // A trace that no thermometer would show is nothing to report.
        let readable = vessel.heat_capacity() * kerotakis_core::instrument::THERMOMETER_PRECISION_K;
        if quote.unpriced_bound_j > readable {
            return vec![unpriced_heat_note(vessel.id, unpriced)];
        }
    }
    if quote.priced.is_empty() || quote.released_j == 0.0 {
        return Vec::new();
    }
    let t0 = start.temperature;
    let kept = start.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
    let t_final = aqueous_temperature_target(start, vessel, quote.released_j * kept, true);
    vessel.temperature = Kelvin(t_final.max(0.0));
    book_excess_enthalpy(vessel);
    vessel.refresh_pressure();
    if (t_final - t0.0).abs() > 0.01 {
        vec![Event::TemperatureChanged {
            vessel: vessel.id,
            from: t0,
            to: vessel.temperature,
        }]
    } else {
        Vec::new()
    }
}

/// The settled temperature has accounted for the heat of dilution up to this
/// composition (or, where the step's heat is not priced at all, says so), so
/// the next step starts from here. Characterising a solution at a given
/// temperature owns no heat and leaves the ledger alone.
pub(super) fn book_excess_enthalpy(vessel: &mut Vessel) {
    if kerotakis_core::aqueous_continuation::whole_step_heat_available(vessel) {
        if let Some(now) = kerotakis_core::hmix::settled_heat(vessel) {
            vessel.set_solution_heat(now);
        }
    }
}

pub(super) fn aqueous_temperature_target(
    start: &Vessel,
    trial: &Vessel,
    q_joules: f64,
    heat_priced: bool,
) -> f64 {
    let t0 = start.temperature.0;
    let t_ref = Kelvin::STANDARD.0;
    // The ledger prices the ions as if each stood alone in endless water.
    // What they still hold at this strength is not given off yet, and what
    // the start held and has now been diluted out is.
    let before = start.solution_heat();
    let now = kerotakis_core::hmix::settled_heat(trial).unwrap_or(before);
    let mut settling = before.held_j - now.held_j;
    // During a wait the room makes good most of that, as of `q_joules`. The
    // share is one of the heat set free where the vessel stands: to the heat
    // at 25 °C comes what the change of heat capacity makes of it up to there.
    let kept = start.step_start.as_ref().map_or(1.0, |s| s.heat_kept);
    if kept < 1.0 {
        let capacity = now.capacity_j_per_k - trial.solution_heat().capacity_j_per_k;
        let warmed = trial.energy_between(t_ref, t0) + capacity * (t0 - t_ref);
        let more = start.energy_between(t_ref, t0) - warmed;
        settling = (settling + more) * kept - more;
    }
    let held = start.energy_between(t_ref, t0) + q_joules + settling;
    // An unpriced step keeps its supplied temperature. Re-reading the same
    // enthalpy through the trial's lower heat capacity (dissolved ions carry
    // Cp 0 here) would release the solid's sensible heat above 25 °C as if
    // it were reaction heat while the dissolution enthalpy itself stayed
    // unowned: hot potassium nitrate then WARMED its solution by 8.8 K.
    if !heat_priced
        || !matches!(start.thermal_mode, ThermalMode::Adiabatic)
        || !kerotakis_core::aqueous_continuation::whole_step_heat_available(start)
    {
        t0
    } else if trial.heat_capacity() > 0.0 {
        trial.temperature_holding(held, now)
    } else {
        t0
    }
}

pub(super) fn aqueous_thermal_pose_converged(
    start: &Vessel,
    guess: f64,
    next: f64,
    volume_guess: Option<kerotakis_core::Liters>,
    next_volume: Option<kerotakis_core::Liters>,
    previous_guess: Option<f64>,
) -> bool {
    let volume_converged = match (volume_guess, next_volume) {
        (Some(before), Some(after)) if start.owns_headspace_gas() => {
            (after.0 - before.0).abs() < (before.0.abs() * 1e-7).max(1e-9)
        }
        _ => true,
    };
    let residual = (next - guess).abs();
    let quantized_two_cycle = previous_guess.is_some_and(|previous| {
        (next - previous).abs() <= 1e-12 && residual < THERMAL_FIXED_POINT_QUANTIZATION_CYCLE_K
    });
    volume_converged && (residual < THERMAL_FIXED_POINT_TOLERANCE_K || quantized_two_cycle)
}

pub(super) fn secondary_routing(
    routing: Phrase,
    solvent_activity: Option<&kerotakis_core::vessel::SolventActivityProvenance>,
) -> Phrase {
    match solvent_activity {
        None => routing,
        Some(second) => Phrase::new(
            "routing.second-speciation-for-solvent",
            "{routing}; the solvent's activity is NOT from this dataset — it reports PHREEQC's hard-coded 1 - 0.017*Sum(m) placeholder rather than a model — but from a second speciation of the same solution on {dataset} ({model}), posed with no phases, gas or interfaces and asked for a_w alone",
            vec![
                ("routing".to_string(), Slot::phrase(routing)),
                // Neither of these is a bare name. A dataset is a FILE
                // NAME with clauses welded to it and a model is a
                // PERSON'S NAME with a reliability range welded to it,
                // so each travels as its RECIPE — the names inside it
                // still in text slots, which are the ones no catalogue
                // touches. They were `Slot::text` of the finished
                // English, which put two English clauses in the middle
                // of a German routing paragraph.
                ("dataset".to_string(), second.dataset_slot()),
                ("model".to_string(), second.model_slot()),
            ],
        ),
    }
}

pub(super) struct AqueousPass {
    pub(super) events: Vec<Event>,
    /// Priced mode is a whole-step state-function quote. Unpriced mode
    /// charges nothing: a partial per-event ledger is never applied.
    pub(super) heat_quote_j: f64,
    pub(super) heat_mode: HeatMode,
    pub(super) component_certificate: ComponentCertificate,
    pub(super) db_tag: &'static str,
    pub(super) reservoirs: Vec<String>,
    /// The actual clock parcel posed in this pass's analytical totals.
    /// Native reservoir events remain separate.
    pub(super) clock_co2_applied_mol: f64,
    pub(super) h2s_parcel_applied_mol: f64,
    /// Exact outward ammonia parcel (open-boundary film transfer) taken
    /// off `totals[N(-3)]` by this pose.
    pub(super) nh3_parcel_applied_mol: f64,
    pub(super) secondary_disposition: SecondaryDisposition,
    pub(super) pending_secondary: Option<Box<ExactAuxiliaryQuestion>>,
}

impl AqueousPass {
    pub(super) fn has_pending_secondary(&self) -> Result<bool, SolveError> {
        let pending = self.secondary_disposition == SecondaryDisposition::Pending;
        if pending != self.pending_secondary.is_some() {
            return Err(canonical_closure_error(
                AqueousReason::PendingAuthorityInconsistent,
                "inconsistent queued auxiliary authority",
            ));
        }
        Ok(pending)
    }
}

pub(super) enum AqueousWork<'a> {
    Pose {
        candidate: &'a mut Vessel,
        past: &'a [Event],
        owner: ComponentCertificate,
        hint: FirstPoseHint,
        auxiliary_policy: AuxiliaryPolicy,
    },
    Fulfil {
        candidate: &'a mut Vessel,
        pass: AqueousPass,
    },
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum PrimaryProgress {
    Moving,
    ReadyForAuxiliary,
}

/// Whether the carbon dioxide a wait has parked is booked into this solution
/// now. It has to be enough to matter, and the carbon has to be accounted for
/// afterwards. That is not possible beside a surface, a whole object or an
/// electrode: it then stays parked and the solution is solved without it.
/// Where recipe matter shares the water with something the databases do not
/// know, a trace stays parked, and more than that refuses the solve.
pub(super) fn clock_co2_bookable(vessel: &Vessel) -> bool {
    let floor = if vessel.unresolved_materials.is_empty()
        || opaque_clock_stock_known(vessel, |_| vessel.owns_headspace_gas())
    {
        kerotakis_core::clock::co2_spending_floor_mol(vessel)
    } else {
        kerotakis_core::clock::CO2_TRANSFER_FLOOR_MOL
    };
    vessel.pending_co2_transfer_mol.abs() > floor
        && vessel.material_objects.is_empty()
        && vessel.adsorbed.is_empty()
        && vessel.electrodes.is_empty()
        && vessel.surfaces.is_empty()
        && vessel.exchanges.is_empty()
        && vessel.solid_solutions.is_empty()
}

pub(super) fn validate_clock_boundary(
    vessel: &Vessel,
    problem: Option<&Problem>,
) -> Result<(), SolveError> {
    let pending = vessel.pending_co2_transfer_mol;
    if !pending.is_finite() {
        return Err(canonical_closure_error(
            AqueousReason::ClockParcelNonfinite,
            "nonfinite pending clock CO2 parcel",
        ));
    }
    let spendable = clock_co2_bookable(vessel);
    let applied = problem.map_or(0.0, |problem| problem.clock_co2_applied_mol);
    if !applied.is_finite()
        || (spendable && (problem.is_none() || applied != pending))
        || (!spendable && applied != 0.0)
    {
        return Err(canonical_closure_error(
            AqueousReason::ClockBoundaryInvalid,
            "pending clock CO2 parcel is unsupported or exceeds available carbon",
        ));
    }
    if applied != 0.0
        && problem.is_some_and(|problem| {
            problem
                .totals
                .iter()
                .filter(|(element, _)| element == "C" || element.starts_with("C("))
                .count()
                != 1
                || !problem.totals.iter().any(|(element, _)| element == "C")
        })
    {
        return Err(canonical_closure_error(
            AqueousReason::ClockCarbonAmbiguous,
            "clock CO2 cannot be assigned to an ambiguous carbon component",
        ));
    }
    // The hydrogen sulfide parcel is outward-only and must be posed whole
    // against a single S(-2) component, or the step refuses.
    let h2s = vessel.pending_h2s_transfer_mol;
    let h2s_applied = problem.map_or(0.0, |problem| problem.h2s_parcel_applied_mol);
    if !h2s.is_finite()
        || h2s > 0.0
        || !h2s_applied.is_finite()
        || h2s_applied != h2s
        || (h2s != 0.0
            && problem.is_none_or(|problem| {
                problem
                    .totals
                    .iter()
                    .filter(|(element, _)| element == "S(-2)")
                    .count()
                    != 1
            }))
    {
        return Err(canonical_closure_error(
            AqueousReason::ClockBoundaryInvalid,
            "pending hydrogen sulfide parcel is unsupported or exceeds available reduced sulfur",
        ));
    }
    let nh3 = vessel.pending_nh3_transfer_mol;
    let nh3_applied = problem.map_or(0.0, |problem| problem.nh3_parcel_applied_mol);
    let nh3_spendable = nh3.abs() > kerotakis_core::clock::CO2_TRANSFER_FLOOR_MOL;
    if !nh3.is_finite()
        || nh3 > 0.0
        || !nh3_applied.is_finite()
        || (nh3_spendable && nh3_applied != nh3)
        || (!nh3_spendable && nh3_applied != 0.0)
        || (nh3_spendable
            && problem.is_none_or(|problem| {
                problem
                    .totals
                    .iter()
                    .filter(|(element, _)| element == "N(-3)")
                    .count()
                    != 1
            }))
    {
        return Err(canonical_closure_error(
            AqueousReason::ClockBoundaryInvalid,
            "pending ammonia parcel is unsupported or exceeds available ammonia nitrogen",
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
pub(super) enum AqueousReason {
    QueuedInputBinding,
    QueuedPoseValidation,
    PendingSelectorAuthority,
    SecondarySkipUnverified,
    SecondaryProbeUnverified,
    SecondaryChangedAfterReplay,
    SecondaryChangedWithoutFloor,
    FirstPoseSeedValidation,
    PassCap,
    PendingPoseIneligible,
    ForcedRouteValidation,
    SecondarySkipMismatch,
    SecondaryProbeMismatch,
    CertifiedSolverFailure,
    CertifiedAnswerMissing,
    ClockBoundaryMissing,
    ClockParcelMismatch,
    ReentryCertificateBoundaryCheck,
    ReservoirSetChanged,
    ReentryAnswerIncomplete,
    PendingOwnerNotReservoir,
    ModelTransitionUnsupported,
    PairedAuxiliaryIncomplete,
    StrictClosureMissing,
    PendingAuthorityInconsistent,
    ClockParcelNonfinite,
    ClockBoundaryInvalid,
    ClockCarbonAmbiguous,
    PhysicalPortionInvalid,
    DiagnosticMissing,
    DiagnosticNonfinite,
    PendingAcceptanceBlocked,
    PrimaryProgressPrecondition,
    OwnershipDatasetHeatChanged,
    CompleteStateMissing,
    ProvenanceMissing,
    RouteChanged,
    RedoxCoordinateInvalid,
    CoordinateNonfinite,
    DiagnosticRequiredMissing,
    SolventProvenanceChangedOrMissing,
    SecondOpinionNonfinite,
    SecondOpinionProvenanceMissing,
    StockNonfinite,
    HeatNonfinite,
    GasWrongVessel,
    GasAmountInvalid,
    NestedSolverFailure,
    AcceptedProvenanceMissing,
    MineralTransferNonfinite,
    NeutralisationNonfinite,
    ClockProjectionMissing,
    ReservoirOwnerChanged,
    ReplayRepresentationUnsupported,
    QuestionMissing,
    AuxiliaryResultAuthority,
    PrimarySolutionMissing,
    PrimaryProvenanceMissing,
    PrimaryRoutingMissing,
    FingerprintUnavailable,
    ComponentNamespaceUnavailable,
    ComponentFingerprintUnavailable,
    #[cfg(feature = "engine")]
    PinnedInstanceLoadFailed,
    #[cfg(feature = "engine")]
    ReusedEngineResetFailed,
    #[cfg(not(feature = "engine"))]
    CacheMiss,
    RedoxBalanceOutsideWater,
    RedoxReadbackUnavailable,
    RedoxSearchDidNotConverge,
    RedoxTotalsMissing,
    WaterRelationUndefined,
    SurfaceCapacityInvalid,
    ExchangeCapacityInvalid,
    MixedCrystalUnsupported,
    SolidSolutionStateInvalid,
    ThermalPassCap,
    ActivityModelUnavailable,
    InterfaceLedgerUnsupported,
    DiluteExchangeDomain,
    DiluteCrystalDomain,
    SolidSolutionPhaseUnavailable,
    GasPhaseUnavailable,
    MetalLigandComplexesUndefined,
    MetalLigandRoutesConflict,
    ReadbackUnrepresented,
    ExchangeReadbackInvalid,
    ComponentReadbackInvalid,
    SelectedNumberInvalid,
    SolventMassInvalid,
    MeasuredCoordinateInvalid,
    Co2PressureInvalid,
    WaterActivityInvalid,
}

impl AqueousReason {
    pub(super) fn phrase(self) -> Phrase {
        let (key, en) = match self {
            Self::QueuedInputBinding => (
                "solver-reason.aqueous.aux-input-binding",
                "The queued auxiliary input no longer matches its exact database and input binding.",
            ),
            Self::QueuedPoseValidation => (
                "solver-reason.aqueous.aux-pose-validation",
                "The queued auxiliary answer failed exact primary-pose or component-owner validation.",
            ),
            Self::PendingSelectorAuthority => (
                "solver-reason.aqueous.aux-pending-selector",
                "Pending auxiliary work has no selector authority.",
            ),
            Self::SecondarySkipUnverified => (
                "solver-reason.aqueous.secondary-skip-unverified",
                "The ordinary selector did not verify the provisional secondary skip.",
            ),
            Self::SecondaryProbeUnverified => (
                "solver-reason.aqueous.secondary-probe-unverified",
                "The ordinary selector did not admit the provisional secondary probe.",
            ),
            Self::SecondaryChangedAfterReplay => (
                "solver-reason.aqueous.secondary-changed-after-replay",
                "The secondary selector changed after its owner replay.",
            ),
            Self::SecondaryChangedWithoutFloor => (
                "solver-reason.aqueous.secondary-changed-without-floor",
                "The secondary solvent selector changed without a witnessed input-floor replay.",
            ),
            Self::FirstPoseSeedValidation => (
                "solver-reason.aqueous.first-pose-seed-validation",
                "The first aqueous seed failed its witnessed pose and ownership contract.",
            ),
            Self::PassCap => (
                "solver-reason.aqueous.pass-cap",
                "The physical aqueous and gas answer did not close within the canonical pass limit.",
            ),
            Self::PendingPoseIneligible => (
                "solver-reason.aqueous.pending-pose-ineligible",
                "Only a complete private reservoir pose may retain pending auxiliary work.",
            ),
            Self::ForcedRouteValidation => (
                "solver-reason.aqueous.forced-route-validation",
                "The forced replay did not satisfy the requested route and complete model-domain checks.",
            ),
            Self::SecondarySkipMismatch => (
                "solver-reason.aqueous.secondary-skip-mismatch",
                "The secondary replay did not skip its first pose.",
            ),
            Self::SecondaryProbeMismatch => (
                "solver-reason.aqueous.secondary-probe-mismatch",
                "The secondary replay did not return a valid provisional auxiliary answer.",
            ),
            Self::CertifiedSolverFailure => (
                "solver-reason.aqueous.certified-solver-failure",
                "The first gas-aware aqueous answer reported a solver failure.",
            ),
            Self::CertifiedAnswerMissing => (
                "solver-reason.aqueous.certified-answer-missing",
                "Clock CO2 or model replay lacks a complete certified native answer.",
            ),
            Self::ClockBoundaryMissing => (
                "solver-reason.aqueous.clock-boundary-missing",
                "The opaque aqueous owner has no spent clock boundary.",
            ),
            Self::ClockParcelMismatch => (
                "solver-reason.aqueous.clock-parcel-mismatch",
                "The clock CO2 parcel does not match its typed input.",
            ),
            Self::ReentryCertificateBoundaryCheck => (
                "solver-reason.aqueous.reentry-certificate-boundary-check",
                "The aqueous reentry failed its certificate, clock-boundary, or nested-answer check.",
            ),
            Self::ReservoirSetChanged => (
                "solver-reason.aqueous.reservoir-set-changed",
                "The aqueous reservoir set changed unexpectedly during reentry.",
            ),
            Self::ReentryAnswerIncomplete => (
                "solver-reason.aqueous.reentry-answer-incomplete",
                "The route-changing aqueous reentry lacks a complete native answer.",
            ),
            Self::PendingOwnerNotReservoir => (
                "solver-reason.aqueous.pending-owner-not-reservoir",
                "A non-reservoir owner retained pending auxiliary work.",
            ),
            Self::ModelTransitionUnsupported => (
                "solver-reason.aqueous.model-transition-unsupported",
                "The aqueous model transition is unsupported.",
            ),
            Self::PairedAuxiliaryIncomplete => (
                "solver-reason.aqueous.paired-auxiliary-incomplete",
                "The paired auxiliary work was not fulfilled.",
            ),
            Self::StrictClosureMissing => (
                "solver-reason.aqueous.strict-closure-missing",
                "The deferred reservoir answer lacks strict physical closure.",
            ),
            Self::PendingAuthorityInconsistent => (
                "solver-reason.aqueous.pending-authority-inconsistent",
                "The queued auxiliary authority is inconsistent.",
            ),
            Self::ClockParcelNonfinite => (
                "solver-reason.aqueous.clock-parcel-nonfinite",
                "The pending clock CO2 parcel is non-finite.",
            ),
            Self::ClockBoundaryInvalid => (
                "solver-reason.aqueous.clock-boundary-invalid",
                "The pending clock CO2 parcel is unsupported or exceeds available carbon.",
            ),
            Self::ClockCarbonAmbiguous => (
                "solver-reason.aqueous.clock-carbon-ambiguous",
                "Clock CO2 cannot be assigned to one unambiguous carbon component.",
            ),
            Self::PhysicalPortionInvalid => (
                "solver-reason.aqueous.physical-portion-invalid",
                "A physical portion in aqueous reentry is invalid.",
            ),
            Self::DiagnosticMissing => (
                "solver-reason.aqueous.diagnostic-missing",
                "A required current aqueous diagnostic is missing.",
            ),
            Self::DiagnosticNonfinite => (
                "solver-reason.aqueous.diagnostic-nonfinite",
                "A current aqueous diagnostic is non-finite.",
            ),
            Self::PendingAcceptanceBlocked => (
                "solver-reason.aqueous.pending-acceptance-blocked",
                "Pending auxiliary authority cannot earn physical acceptance.",
            ),
            Self::PrimaryProgressPrecondition => (
                "solver-reason.aqueous.primary-progress-precondition",
                "Primary progress requires two pending reservoir poses.",
            ),
            Self::OwnershipDatasetHeatChanged => (
                "solver-reason.aqueous.ownership-dataset-heat-changed",
                "Aqueous ownership, dataset, or heat mode changed during canonical reentry.",
            ),
            Self::CompleteStateMissing => (
                "solver-reason.aqueous.complete-state-missing",
                "A complete aqueous state is missing during physical comparison.",
            ),
            Self::ProvenanceMissing => (
                "solver-reason.aqueous.provenance-missing",
                "Aqueous provenance is missing during physical comparison.",
            ),
            Self::RouteChanged => (
                "solver-reason.aqueous.route-changed",
                "The aqueous engine, dataset, or model changed during canonical reentry.",
            ),
            Self::RedoxCoordinateInvalid => (
                "solver-reason.aqueous.redox-coordinate-invalid",
                "A typed aqueous redox coordinate is invalid.",
            ),
            Self::CoordinateNonfinite => (
                "solver-reason.aqueous.coordinate-nonfinite",
                "A canonical aqueous coordinate is non-finite.",
            ),
            Self::DiagnosticRequiredMissing => (
                "solver-reason.aqueous.diagnostic-required-missing",
                "A required aqueous diagnostic is missing.",
            ),
            Self::SolventProvenanceChangedOrMissing => (
                "solver-reason.aqueous.solvent-provenance-changed-or-missing",
                "Solvent-activity provenance is missing or its dataset or model changed during canonical reentry.",
            ),
            Self::SecondOpinionNonfinite => (
                "solver-reason.aqueous.second-opinion-nonfinite",
                "A second-opinion aqueous diagnostic is non-finite.",
            ),
            Self::SecondOpinionProvenanceMissing => (
                "solver-reason.aqueous.second-opinion-provenance-missing",
                "Solvent activity provenance is missing.",
            ),
            Self::StockNonfinite => ("solver-reason.aqueous.stock-nonfinite", "Physical stock is non-finite."),
            Self::HeatNonfinite => ("solver-reason.aqueous.heat-nonfinite", "Whole-step aqueous heat is non-finite."),
            Self::GasWrongVessel => (
                "solver-reason.aqueous.gas-wrong-vessel",
                "A gas crossing belongs to a different vessel.",
            ),
            Self::GasAmountInvalid => (
                "solver-reason.aqueous.gas-amount-invalid",
                "A native gas crossing amount is invalid.",
            ),
            Self::NestedSolverFailure => (
                "solver-reason.aqueous.nested-solver-failure",
                "A nested aqueous solver reported failure.",
            ),
            Self::AcceptedProvenanceMissing => (
                "solver-reason.aqueous.accepted-provenance-missing",
                "The accepted aqueous state lacks provenance.",
            ),
            Self::MineralTransferNonfinite => (
                "solver-reason.aqueous.mineral-transfer-nonfinite",
                "Cumulative mineral transfer is non-finite.",
            ),
            Self::NeutralisationNonfinite => (
                "solver-reason.aqueous.neutralisation-nonfinite",
                "Whole-call neutralisation is non-finite.",
            ),
            Self::ClockProjectionMissing => (
                "solver-reason.aqueous.clock-projection-missing",
                "Clock CO2 lacks a certified native component projection.",
            ),
            Self::ReservoirOwnerChanged => (
                "solver-reason.aqueous.reservoir-owner-changed",
                "The reservoir opaque aqueous owner changed after native readback.",
            ),
            Self::ReplayRepresentationUnsupported => (
                "solver-reason.aqueous.replay-representation-unsupported",
                "The replay route cannot represent the original analytical and phase owners.",
            ),
            Self::QuestionMissing => (
                "solver-reason.aqueous.question-missing",
                "There is no queued auxiliary question to fulfil.",
            ),
            Self::AuxiliaryResultAuthority => (
                "solver-reason.aqueous.auxiliary-result-authority",
                "The native auxiliary result is still pending or its provenance does not match its status.",
            ),
            Self::PrimarySolutionMissing => (
                "solver-reason.aqueous.primary-solution-missing",
                "The queued auxiliary pose lacks its primary solution.",
            ),
            Self::PrimaryProvenanceMissing => (
                "solver-reason.aqueous.primary-provenance-missing",
                "The queued auxiliary pose lacks its primary provenance.",
            ),
            Self::PrimaryRoutingMissing => (
                "solver-reason.aqueous.primary-routing-missing",
                "The queued primary routing lacks its native recipe.",
            ),
            Self::FingerprintUnavailable => (
                "solver-reason.aqueous.fingerprint-unavailable",
                "The exact auxiliary database fingerprint is unavailable.",
            ),
            Self::ComponentNamespaceUnavailable => (
                "solver-reason.aqueous.component-namespace-unavailable",
                "The selected database namespace for component isolation could not be prepared.",
            ),
            Self::ComponentFingerprintUnavailable => (
                "solver-reason.aqueous.component-fingerprint-unavailable",
                "The selected database fingerprint for component isolation could not be prepared.",
            ),
            #[cfg(feature = "engine")]
            Self::PinnedInstanceLoadFailed => (
                "solver-reason.aqueous.pinned-instance-load-failed",
                "The requested pinned native database instance could not be loaded.",
            ),
            #[cfg(feature = "engine")]
            Self::ReusedEngineResetFailed => (
                "solver-reason.aqueous.reused-engine-reset-failed",
                "The reused native engine could not be reset before the next solve.",
            ),
            #[cfg(not(feature = "engine"))]
            Self::CacheMiss => (
                "solver-reason.aqueous.cache-only-miss",
                "This solver has no live engine for the requested state, and no cached result is available.",
            ),
            Self::RedoxBalanceOutsideWater => (
                "solver-reason.aqueous.redox-balance-outside-water",
                "No electron activity in the admitted water stability field balances the typed redox inventory.",
            ),
            Self::RedoxReadbackUnavailable => (
                "solver-reason.aqueous.redox-readback-unavailable",
                "The redox search did not obtain a valid oxidation-state balance readback.",
            ),
            Self::RedoxSearchDidNotConverge => (
                "solver-reason.aqueous.redox-search-did-not-converge",
                "The coupled electron-balance search did not converge.",
            ),
            Self::RedoxTotalsMissing => (
                "solver-reason.aqueous.redox-totals-missing",
                "The coupled aqueous run returned no oxidation-state totals.",
            ),
            Self::WaterRelationUndefined => (
                "solver-reason.aqueous.water-relation-undefined",
                "The water-dissociation relation is undefined at this temperature.",
            ),
            Self::SurfaceCapacityInvalid => (
                "solver-reason.aqueous.surface-capacity-invalid",
                "The typed surface geometry, capacity, or occupancy is invalid.",
            ),
            Self::ExchangeCapacityInvalid => (
                "solver-reason.aqueous.exchange-capacity-invalid",
                "The typed exchange support, capacity, or occupancy is invalid.",
            ),
            Self::MixedCrystalUnsupported => (
                "solver-reason.aqueous.mixed-crystal-unsupported",
                "This solver supports one mixed crystalline phase per vessel.",
            ),
            Self::SolidSolutionStateInvalid => (
                "solver-reason.aqueous.solid-solution-state-invalid",
                "The typed solid solution lacks a finite nonnegative amount for each reviewed end member.",
            ),
            Self::ThermalPassCap => (
                "solver-reason.aqueous.thermal-pass-cap",
                "The coupled aqueous temperature did not converge within the thermal pass limit.",
            ),
            Self::ActivityModelUnavailable => (
                "solver-reason.aqueous.activity-model-unavailable",
                "No approved dataset currently covers this activity model together with the typed interface owner.",
            ),
            Self::InterfaceLedgerUnsupported => (
                "solver-reason.aqueous.interface-ledger-unsupported",
                "The selected interface complexes cannot be retained on the typed ledger.",
            ),
            Self::DiluteExchangeDomain => (
                "solver-reason.aqueous.dilute-exchange-domain",
                "Typed cation exchange is supported only for dilute inorganic water through the reviewed dataset.",
            ),
            Self::DiluteCrystalDomain => (
                "solver-reason.aqueous.dilute-crystal-domain",
                "The typed solid-solution model is supported only for dilute inorganic water through the reviewed dataset.",
            ),
            Self::SolidSolutionPhaseUnavailable => (
                "solver-reason.aqueous.solid-solution-phase-unavailable",
                "The routed database does not define a reviewed solid-solution end member.",
            ),
            Self::GasPhaseUnavailable => (
                "solver-reason.aqueous.gas-phase-unavailable",
                "The routed database does not define a reviewed phase for a gas in this headspace.",
            ),
            Self::MetalLigandComplexesUndefined => (
                "solver-reason.aqueous.metal-ligand-complexes-undefined",
                "No routed aqueous database defines the metal-ligand complexes this solution needs, so its speciation would omit them.",
            ),
            Self::MetalLigandRoutesConflict => (
                "solver-reason.aqueous.metal-ligand-routes-conflict",
                "The metal-ligand complexes in this solution are not defined together on any single routed aqueous database.",
            ),
            Self::ReadbackUnrepresented => (
                "solver-reason.aqueous.readback-unrepresented",
                "The native readback contains elemental states that cannot be represented by the typed aqueous inventory.",
            ),
            Self::ExchangeReadbackInvalid => (
                "solver-reason.aqueous.exchange-readback-invalid",
                "The native exchange occupancy is inconsistent with its finite capacity.",
            ),
            Self::ComponentReadbackInvalid => (
                "solver-reason.aqueous.component-readback-invalid",
                "The native readback returned an invalid typed component amount.",
            ),
            Self::SelectedNumberInvalid => (
                "solver-reason.aqueous.selected-number-invalid",
                "A required selected-output number is missing, malformed, non-finite, or negative.",
            ),
            Self::SolventMassInvalid => (
                "solver-reason.aqueous.solvent-mass-invalid",
                "The numerical solvent mass is invalid.",
            ),
            Self::MeasuredCoordinateInvalid => (
                "solver-reason.aqueous.measured-coordinate-invalid",
                "A measured aqueous coordinate is invalid.",
            ),
            Self::Co2PressureInvalid => (
                "solver-reason.aqueous.co2-pressure-invalid",
                "The numerical CO2 pressure is invalid.",
            ),
            Self::WaterActivityInvalid => (
                "solver-reason.aqueous.water-activity-invalid",
                "The numerical water activity is missing or invalid.",
            ),
        };
        Phrase::bare(key, en)
    }
}

pub(super) fn canonical_closure_error(
    reason: AqueousReason,
    detail: impl Into<String>,
) -> SolveError {
    SolveError::NotConverged {
        reason: Some(Box::new(reason.phrase())),
        solver: "phreeqc-canonical".into(),
        detail: detail.into(),
    }
}

/// A CO2 owner can disappear only when the *native inorganic C component*
/// has reached the existing raw portion floor. Organic analytical keys such
/// as Acetate and Lactate contain carbon atoms but do not pose native C.
/// Positive mineral and retained-gas inventories are checked separately;
/// the later pass must still certify cumulative physical C/H/O/charge.
pub(super) fn reviewed_co2_exhaustion(
    previous: &BTreeSet<String>,
    current: &BTreeSet<String>,
    vessel: &Vessel,
) -> bool {
    if !previous.contains("CO2")
        || current.contains("CO2")
        || current.len() + 1 != previous.len()
        || !current.is_subset(previous)
    {
        return false;
    }
    let Some(problem) = partition(vessel) else {
        return false;
    };
    let is_native_carbon = |key: &str| key == "C" || key.starts_with("C(");
    let mut inorganic_carbon = 0.0;
    for (key, amount) in &problem.totals {
        if is_native_carbon(key) {
            if !amount.is_finite() || *amount < 0.0 {
                return false;
            }
            inorganic_carbon += amount;
        }
    }
    if !inorganic_carbon.is_finite() || !(0.0..=TRACE).contains(&inorganic_carbon) {
        return false;
    }
    for portion in &vessel.contents {
        if !portion.moles.0.is_finite() || portion.moles.0 < 0.0 {
            return false;
        }
        if portion.moles.0 <= TRACE {
            continue;
        }
        match portion.phase {
            Phase::Solid => match derived::role(&portion.species.0) {
                Some(DerivedRole::Mineral { phase, .. }) => {
                    let Some(mineral) = derived::phase_by_name(phase) else {
                        return false;
                    };
                    if mineral
                        .elements
                        .iter()
                        .any(|(key, amount)| is_native_carbon(key) && *amount > 0.0)
                    {
                        return false;
                    }
                }
                Some(DerivedRole::Dissolves(elements)) => {
                    if elements
                        .iter()
                        .any(|(key, amount)| is_native_carbon(key) && *amount > 0.0)
                    {
                        return false;
                    }
                }
                Some(DerivedRole::Solvent) => {}
                None => return false,
            },
            Phase::Gas => {
                let Some(formula) = species::lookup(&portion.species)
                    .and_then(|row| kerotakis_core::stoich::parse_formula(row.formula).ok())
                else {
                    return false;
                };
                if formula.counts.get("C").is_some_and(|count| *count > 0.0) {
                    return false;
                }
            }
            _ => {}
        }
    }
    true
}

pub(super) fn physical_stock(
    vessel: &Vessel,
) -> Result<BTreeMap<(SpeciesId, Phase), f64>, SolveError> {
    let mut stock = BTreeMap::new();
    for portion in &vessel.contents {
        if !portion.moles.0.is_finite() || portion.moles.0 < 0.0 {
            return Err(canonical_closure_error(
                AqueousReason::PhysicalPortionInvalid,
                "invalid physical portion in aqueous reentry",
            ));
        }
        *stock
            .entry((portion.species.clone(), portion.phase))
            .or_insert(0.0) += portion.moles.0;
    }
    Ok(stock)
}

pub(super) fn stable_optional_coordinate(
    before: Option<f64>,
    after: Option<f64>,
    tolerance: f64,
) -> Result<bool, SolveError> {
    match (before, after) {
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Ok((b - a).abs() <= tolerance),
        (None, None) => Ok(true),
        (Some(_), Some(_)) => Err(canonical_closure_error(
            AqueousReason::DiagnosticNonfinite,
            "missing or nonfinite current aqueous diagnostic",
        )),
        _ => Err(canonical_closure_error(
            AqueousReason::DiagnosticMissing,
            "missing or nonfinite current aqueous diagnostic",
        )),
    }
}

pub(super) fn canonical_physical_delta_closed(
    before: &Vessel,
    after: &Vessel,
    before_heat: &AqueousPass,
    after_heat: &AqueousPass,
    agreement: f64,
) -> Result<bool, SolveError> {
    if before_heat.has_pending_secondary()? || after_heat.has_pending_secondary()? {
        return Err(canonical_closure_error(
            AqueousReason::PendingAcceptanceBlocked,
            "pending auxiliary authority cannot earn physical acceptance",
        ));
    }
    canonical_physical_delta(before, after, before_heat, after_heat, true, agreement)
}

/// Scheduling evidence only. This never clears Pending or grants acceptance;
/// both exact auxiliary answers and the full predicate remain mandatory.
pub(super) fn canonical_primary_progress(
    before: &Vessel,
    after: &Vessel,
    before_heat: &AqueousPass,
    after_heat: &AqueousPass,
) -> Result<PrimaryProgress, SolveError> {
    if before_heat.component_certificate != ComponentCertificate::ReservoirWithOpaque
        || after_heat.component_certificate != ComponentCertificate::ReservoirWithOpaque
        || !before_heat.has_pending_secondary()?
        || !after_heat.has_pending_secondary()?
    {
        return Err(canonical_closure_error(
            AqueousReason::PrimaryProgressPrecondition,
            "primary progress requires two pending reservoir poses",
        ));
    }
    Ok(
        if canonical_physical_delta(before, after, before_heat, after_heat, false, 0.0)? {
            PrimaryProgress::ReadyForAuxiliary
        } else {
            PrimaryProgress::Moving
        },
    )
}

/// How closely two successive molalities can agree. The ledger books nothing
/// under [`TRACE`] moles, so a gas share smaller than that leaves the water on
/// every pass and is never seen in the headspace: in 5 mL that alone moves the
/// molality by up to 2e-10, and a fixed 1e-10 could not be met.
pub(super) fn molality_tolerance(solvent_kg: Option<f64>) -> f64 {
    match solvent_kg {
        Some(kg) if kg.is_finite() && kg > 0.0 => (TRACE / kg).max(1e-10),
        _ => 1e-10,
    }
}

/// Whether a solution reports a fast-redox element in two oxidation states,
/// each above what two passes can tell apart (compare `holds_a_couple`).
pub(super) fn reports_a_couple(info: &kerotakis_core::SolutionInfo) -> bool {
    let held = || {
        info.redox
            .iter()
            .filter(|state| state.molality > 1e-10)
            .map(|state| state.element.as_str())
            .filter(|element| FAST_REDOX.contains(element))
    };
    held().any(|element| held().filter(|other| *other == element).count() > 1)
}

pub(super) fn canonical_physical_delta(
    before: &Vessel,
    after: &Vessel,
    before_heat: &AqueousPass,
    after_heat: &AqueousPass,
    compare_auxiliary: bool,
    agreement: f64,
) -> Result<bool, SolveError> {
    if before.id != after.id
        || before.pending_co2_transfer_mol != after.pending_co2_transfer_mol
        || before.pending_h2s_transfer_mol != after.pending_h2s_transfer_mol
        || before.pending_nh3_transfer_mol != after.pending_nh3_transfer_mol
        || !before.surfaces.is_empty()
        || !after.surfaces.is_empty()
        || !before.exchanges.is_empty()
        || !after.exchanges.is_empty()
        || !before.solid_solutions.is_empty()
        || !after.solid_solutions.is_empty()
        || !before.material_objects.is_empty()
        || !after.material_objects.is_empty()
        || !before.adsorbed.is_empty()
        || !after.adsorbed.is_empty()
        || !before.electrodes.is_empty()
        || !after.electrodes.is_empty()
        || before_heat.db_tag != after_heat.db_tag
        || before_heat.heat_mode != after_heat.heat_mode
    {
        return Err(canonical_closure_error(
            AqueousReason::OwnershipDatasetHeatChanged,
            "aqueous ownership, dataset or heat mode changed during canonical reentry",
        ));
    }
    if before_heat.component_certificate == ComponentCertificate::ReservoirWithOpaque {
        crate::inventory::certify_opaque_reservoir_stock(before, after)?;
    } else if !before.unresolved_materials.is_empty() || !after.unresolved_materials.is_empty() {
        crate::inventory::certify_opaque_clock_stock(before, after)?;
    }
    let before_info = before
        .solution
        .as_ref()
        .filter(|info| info.scope == SolutionScope::Complete)
        .ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::CompleteStateMissing,
                "missing complete preceding aqueous state",
            )
        })?;
    let after_info = after
        .solution
        .as_ref()
        .filter(|info| info.scope == SolutionScope::Complete)
        .ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::CompleteStateMissing,
                "missing complete current aqueous state",
            )
        })?;
    let before_route = before_info.provenance.as_ref().ok_or_else(|| {
        canonical_closure_error(
            AqueousReason::ProvenanceMissing,
            "missing preceding aqueous provenance",
        )
    })?;
    let after_route = after_info.provenance.as_ref().ok_or_else(|| {
        canonical_closure_error(
            AqueousReason::ProvenanceMissing,
            "missing current aqueous provenance",
        )
    })?;
    if before_route.engine != after_route.engine
        || before_route.dataset != after_route.dataset
        || before_route.model != after_route.model
    {
        return Err(canonical_closure_error(
            AqueousReason::RouteChanged,
            "aqueous engine, dataset or model changed during canonical reentry",
        ));
    }
    let strength = agreement * after_info.particle_molality.unwrap_or(0.0);
    let kg = after_info.solvent_kg.unwrap_or(0.0);
    let molality = molality_tolerance(after_info.solvent_kg).max(strength);
    let amount = (strength * kg).max(1e-10);
    let activity = |info: &SolutionInfo| {
        info.species
            .iter()
            .find(|species| species.name == "H2O")
            .map(|species| species.activity)
    };
    let mut stable = true;
    // A pass that used up the last of a couple leaves no potential to compare
    // with the one before: not settled yet, and the next pass tells. Without
    // such a change a potential that comes or goes is an error.
    if before_info.pe.is_some() != after_info.pe.is_some()
        && reports_a_couple(before_info) != reports_a_couple(after_info)
    {
        return Ok(false);
    }
    stable &= stable_optional_coordinate(before_info.pe, after_info.pe, 1e-6)?;
    let redox_coordinates =
        |info: &SolutionInfo| -> Result<BTreeMap<(String, i32), f64>, SolveError> {
            let mut coordinates = BTreeMap::new();
            for state in &info.redox {
                if !state.molality.is_finite()
                    || state.molality < 0.0
                    || coordinates
                        .insert((state.element.clone(), state.oxidation), state.molality)
                        .is_some()
                {
                    return Err(canonical_closure_error(
                        AqueousReason::RedoxCoordinateInvalid,
                        "invalid typed aqueous redox coordinate",
                    ));
                }
            }
            Ok(coordinates)
        };
    let previous_redox = redox_coordinates(before_info)?;
    let current_redox = redox_coordinates(after_info)?;
    for key in previous_redox.keys().chain(current_redox.keys()) {
        let previous = previous_redox.get(key).copied().unwrap_or(0.0);
        let current = current_redox.get(key).copied().unwrap_or(0.0);
        stable &= (current - previous).abs() <= molality;
    }
    for (a, b, tolerance) in [
        (before.free_proton, after.free_proton, amount),
        (before.free_hydroxide, after.free_hydroxide, amount),
        (before.solute_charge, after.solute_charge, amount),
        (before_info.ph, after_info.ph, 1e-6),
        (
            before_info.ionic_strength,
            after_info.ionic_strength,
            molality,
        ),
    ] {
        if !a.is_finite() || !b.is_finite() {
            return Err(canonical_closure_error(
                AqueousReason::CoordinateNonfinite,
                "nonfinite canonical aqueous coordinate",
            ));
        }
        stable &= (b - a).abs() <= tolerance;
    }
    for (a, b, tolerance) in [
        (
            before_info.solvent_kg,
            after_info.solvent_kg,
            (agreement * kg).max(1e-10),
        ),
        (
            before_info.particle_molality,
            after_info.particle_molality,
            molality,
        ),
        (
            activity(before_info),
            activity(after_info),
            agreement.max(1e-10),
        ),
        (
            before.co2_partial_pressure_atm,
            after.co2_partial_pressure_atm,
            1e-10,
        ),
    ] {
        if a.is_none() || b.is_none() {
            return Err(canonical_closure_error(
                AqueousReason::DiagnosticRequiredMissing,
                "missing required aqueous diagnostic",
            ));
        }
        stable &= stable_optional_coordinate(a, b, tolerance)?;
    }
    if compare_auxiliary {
        if before_info
            .solvent_activity
            .as_ref()
            .map(|a| (&a.dataset, &a.model))
            != after_info
                .solvent_activity
                .as_ref()
                .map(|a| (&a.dataset, &a.model))
        {
            return Err(canonical_closure_error(
                AqueousReason::SolventProvenanceChangedOrMissing,
                "solvent activity model changed during canonical reentry",
            ));
        }
        match (&before_info.solvent_activity, &after_info.solvent_activity) {
            (Some(a), Some(b)) => {
                for (left, right, tolerance) in [
                    (a.water_activity, b.water_activity, agreement.max(1e-10)),
                    (a.particle_molality, b.particle_molality, molality),
                    (a.ionic_strength, b.ionic_strength, molality),
                ] {
                    if !left.is_finite() || !right.is_finite() {
                        return Err(canonical_closure_error(
                            AqueousReason::SecondOpinionNonfinite,
                            "nonfinite second-opinion aqueous diagnostic",
                        ));
                    }
                    stable &= (right - left).abs() <= tolerance;
                }
            }
            (None, None) => {}
            _ => {
                return Err(canonical_closure_error(
                    AqueousReason::SecondOpinionProvenanceMissing,
                    "missing solvent activity provenance",
                ));
            }
        }
    }
    let previous = physical_stock(before)?;
    let current = physical_stock(after)?;
    for key in previous.keys().chain(current.keys()) {
        let a = previous.get(key).copied().unwrap_or(0.0);
        let b = current.get(key).copied().unwrap_or(0.0);
        if !a.is_finite() || !b.is_finite() {
            return Err(canonical_closure_error(
                AqueousReason::StockNonfinite,
                "nonfinite physical stock",
            ));
        }
        stable &= (b - a).abs() <= amount;
    }
    for heat in [before_heat.heat_quote_j, after_heat.heat_quote_j] {
        if !heat.is_finite() {
            return Err(canonical_closure_error(
                AqueousReason::HeatNonfinite,
                "nonfinite whole-step aqueous heat",
            ));
        }
    }
    stable &= (after_heat.heat_quote_j - before_heat.heat_quote_j).abs() <= 0.001;
    Ok(stable)
}

pub(super) fn signed_external_gas(
    vessel: &Vessel,
    events: &[Event],
    gas_out: &mut BTreeMap<SpeciesId, f64>,
) -> Result<(), SolveError> {
    for event in events {
        let (id, moles, sign) = match event {
            Event::GasEvolved {
                vessel: owner,
                species,
                moles,
            } if *owner == vessel.id => (species, moles.0, 1.0),
            Event::GasAbsorbed {
                vessel: owner,
                species,
                moles,
            } if *owner == vessel.id => (species, moles.0, -1.0),
            Event::GasEvolved { .. } | Event::GasAbsorbed { .. } => {
                return Err(canonical_closure_error(
                    AqueousReason::GasWrongVessel,
                    "gas crossing has wrong vessel owner",
                ));
            }
            _ => continue,
        };
        if !moles.is_finite() || moles < 0.0 {
            return Err(canonical_closure_error(
                AqueousReason::GasAmountInvalid,
                "invalid native gas crossing",
            ));
        }
        *gas_out.entry(id.clone()).or_insert(0.0) += sign * moles;
    }
    Ok(())
}

pub(super) fn net_gas_events(vessel: &Vessel, gas_out: &BTreeMap<SpeciesId, f64>) -> Vec<Event> {
    gas_out
        .iter()
        .filter_map(|(species, signed)| {
            if *signed > TRACE {
                Some(Event::GasEvolved {
                    vessel: vessel.id,
                    species: species.clone(),
                    moles: Moles(*signed),
                })
            } else if *signed < -TRACE {
                Some(Event::GasAbsorbed {
                    vessel: vessel.id,
                    species: species.clone(),
                    moles: Moles(-signed),
                })
            } else {
                None
            }
        })
        .collect()
}

pub(super) fn closed_aqueous_events(
    before: &Vessel,
    after: &Vessel,
    passes: &[Event],
    gas_out: &BTreeMap<SpeciesId, f64>,
) -> Result<Vec<Event>, SolveError> {
    let mut final_events = Vec::new();
    let mut dissolved = BTreeMap::<SpeciesId, f64>::new();
    let mut characterised = None;
    let mut headspace = None;
    for event in passes {
        match event {
            Event::SolverFailed { .. } => {
                return Err(canonical_closure_error(
                    AqueousReason::NestedSolverFailure,
                    "nested aqueous solver failure",
                ));
            }
            Event::GasEvolved { .. }
            | Event::GasAbsorbed { .. }
            | Event::GasContained { .. }
            | Event::Neutralised { .. } => {}
            Event::Dissolved { species, moles, .. } => {
                *dissolved.entry(species.clone()).or_insert(0.0) += moles.0;
            }
            Event::Precipitated { species, moles, .. } => {
                *dissolved.entry(species.clone()).or_insert(0.0) -= moles.0;
            }
            Event::SolutionRouted { .. } => {}
            Event::SolutionCharacterized { .. } => characterised = Some(event.clone()),
            Event::HeadspaceEquilibrated { .. } => headspace = Some(event.clone()),
            _ => {
                if !final_events.contains(event) {
                    final_events.push(event.clone());
                }
            }
        }
    }
    // Inner routing explanations are provisional. The accepted physical
    // state owns the one explanation a reader can receive for this call.
    let final_provenance = after
        .solution
        .as_ref()
        .filter(|info| info.scope == SolutionScope::Complete)
        .and_then(|info| info.provenance.as_ref())
        .ok_or_else(|| {
            canonical_closure_error(
                AqueousReason::AcceptedProvenanceMissing,
                "accepted aqueous state lacks provenance",
            )
        })?;
    let final_source_key = final_provenance.source_key();
    if before.aqueous_routing_said.as_deref() != Some(final_source_key.as_str()) {
        final_events.push(Event::SolutionRouted {
            vessel: after.id,
            provenance: final_provenance.clone(),
        });
    }
    for (species, signed) in dissolved {
        if !signed.is_finite() {
            return Err(canonical_closure_error(
                AqueousReason::MineralTransferNonfinite,
                "nonfinite cumulative mineral transfer",
            ));
        }
        if signed > TRACE {
            final_events.push(Event::Dissolved {
                vessel: after.id,
                species,
                moles: Moles(signed),
            });
        } else if signed < -TRACE {
            final_events.push(Event::Precipitated {
                vessel: after.id,
                species,
                moles: Moles(-signed),
                dry: false,
            });
        }
    }
    final_events.extend(net_gas_events(after, gas_out));
    let original = physical_stock(before)?;
    let current = physical_stock(after)?;
    for ((species, phase), amount) in &current {
        if *phase != Phase::Gas {
            continue;
        }
        let added = amount
            - original
                .get(&(species.clone(), Phase::Gas))
                .copied()
                .unwrap_or(0.0);
        if added > TRACE {
            final_events.push(Event::GasContained {
                vessel: after.id,
                species: species.clone(),
                moles: Moles(added),
            });
        }
    }
    // The native inference is a whole-call charge cancellation, discounted
    // by actual CO2 that left or entered the retained headspace. Recompute
    // it once instead of summing iteration-specific guesses.
    let a_before = before.solute_charge;
    let a_after = after.solute_charge;
    let mut neutralised =
        0.5 * (a_before.abs() + (a_after - a_before).abs() - a_after.abs()).max(0.0);
    let escaped_co2 = gas_out
        .iter()
        .filter(|(species, _)| species.0 == "CO2")
        .map(|(_, signed)| (*signed).max(0.0))
        .sum::<f64>();
    let contained_co2 = final_events
        .iter()
        .filter_map(|event| match event {
            Event::GasContained { species, moles, .. } if species.0 == "CO2" => Some(moles.0),
            _ => None,
        })
        .sum::<f64>();
    neutralised -= neutralised.min(escaped_co2 + contained_co2);
    let supplied_base: f64 = before
        .contents
        .iter()
        .map(|portion| {
            enthalpy::DISSOCIATION
                .iter()
                .find(|(key, _)| *key == portion.species.0)
                .map(|(_, products)| {
                    products
                        .iter()
                        .filter(|(key, _)| *key == "OH-")
                        .map(|(_, coefficient)| coefficient * portion.moles.0)
                        .sum::<f64>()
                })
                .unwrap_or(0.0)
        })
        .sum();
    neutralised = neutralised
        .min((before.free_hydroxide.max(0.0) + supplied_base - after.free_hydroxide).max(0.0));
    if !neutralised.is_finite() {
        return Err(canonical_closure_error(
            AqueousReason::NeutralisationNonfinite,
            "nonfinite whole-call neutralisation",
        ));
    }
    if neutralised > 0.0 {
        final_events.push(Event::Neutralised {
            vessel: after.id,
            moles: Moles(neutralised),
        });
    }
    if let Some(mut event) = characterised {
        if let (
            Event::SolutionCharacterized {
                ph, ionic_strength, ..
            },
            Some(info),
        ) = (&mut event, &after.solution)
        {
            *ph = info.ph;
            *ionic_strength = info.ionic_strength;
        }
        final_events.push(event);
    }
    if let Some(mut event) = headspace {
        if let Event::HeadspaceEquilibrated {
            pressure,
            total_moles,
            ..
        } = &mut event
        {
            *pressure = after.pressure;
            *total_moles = after.gas_moles();
        }
        final_events.push(event);
    }
    Ok(final_events)
}
