//! Secondary solvent pose hints, reentry validation, and ionic-strength readback.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct FirstPoseHint {
    pub(super) primary_route: Option<&'static str>,
    pub(super) secondary: SecondaryFirstHint,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum SecondaryFirstHint {
    #[default]
    Auto,
    /// A provisional query already proved that the ordinary selector
    /// declines below its input floor. The next pose must verify this.
    Skip,
    /// Ask a provisional lean question while retaining every output and
    /// capability gate. The following ordinary pose must admit it.
    Probe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SecondaryDecline {
    AlreadyPrimary,
    Unsupported,
    MissingReadback,
    EngineFailure,
    InvalidResult,
    BelowOutputParticleFloor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SecondaryDisposition {
    /// Private work, never a measured answer or a selector-floor witness.
    Pending,
    Accepted,
    BelowInputFloor,
    SkippedForReplay,
    Declined(SecondaryDecline),
}

/// Authority created only after finite-dose inventory certification. The
/// secondary query reads the solved dissolved totals, never the original
/// pre-uptake totals. Bind that authority to this exact dose, clock and vessel.
#[derive(Clone, Copy)]
pub(super) struct CertifiedFiniteCo2Uptake {
    pub(super) vessel: kerotakis_core::VesselId,
    pub(super) initial_moles_bits: u64,
    pub(super) clock_applied_bits: u64,
}

impl CertifiedFiniteCo2Uptake {
    pub(super) fn matches(self, vessel: &Vessel, problem: &Problem) -> bool {
        let doses: Vec<_> = problem
            .external_gases
            .iter()
            .filter(|gas| gas.kind == ExternalGasKind::Dose)
            .collect();
        vessel.id == self.vessel
            && !vessel.owns_headspace_gas()
            && !vessel
                .contents
                .iter()
                .any(|p| p.phase == Phase::Gas && p.species.0 == "CO2")
            && problem.clock_co2_applied_mol.to_bits() == self.clock_applied_bits
            && doses.len() == 1
            && doses[0].phase == "CO2(g)"
            && doses[0].species == "CO2"
            && doses[0].initial_moles.to_bits() == self.initial_moles_bits
    }
}

pub(super) struct SecondaryResult {
    pub(super) provenance: Option<kerotakis_core::vessel::SolventActivityProvenance>,
    pub(super) disposition: SecondaryDisposition,
}

pub(super) enum PreparedSecondary {
    Resolved(Box<SecondaryResult>),
    Question(Box<ExactAuxiliaryQuestion>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum AuxiliaryPolicy {
    Eager,
    DeferReservoir,
}

/// The exact already-prepared native question, not a problem reconstructed
/// from later stock. The witness associates it with one private primary pose.
pub(super) struct ExactAuxiliaryQuestion {
    pub(super) pose: Vessel,
    pub(super) problem: Problem,
    pub(super) database: &'static str,
    pub(super) database_fingerprint: String,
    pub(super) input: String,
    pub(super) key: String,
    pub(super) witness: Option<AuxiliaryPoseWitness>,
}

#[derive(Clone, PartialEq)]
pub(super) struct AuxiliaryPoseWitness {
    pub(super) heat_quote_j: f64,
    pub(super) heat_mode: HeatMode,
    pub(super) primary_database: &'static str,
    pub(super) component_owner: ComponentCertificate,
    pub(super) id: kerotakis_core::VesselId,
    pub(super) temperature: Kelvin,
    pub(super) pressure: kerotakis_core::Pascal,
    pub(super) headspace: Headspace,
    pub(super) thermal_mode: ThermalMode,
    pub(super) contents: Vec<Portion>,
    pub(super) unresolved_materials: Vec<kerotakis_core::vessel::UnresolvedMaterialPortion>,
    pub(super) solution: Option<SolutionInfo>,
    pub(super) free_proton: f64,
    pub(super) free_hydroxide: f64,
    pub(super) bound_heat_j: Option<f64>,
    pub(super) solute_charge: f64,
    pub(super) co2_partial_pressure_atm: Option<f64>,
    pub(super) pending_co2_transfer_mol: f64,
    pub(super) pending_h2s_transfer_mol: f64,
    pub(super) pending_nh3_transfer_mol: f64,
    pub(super) zero_time_dose: bool,
    pub(super) co2_film_boundary: bool,
    pub(super) elapsed_seconds: f64,
    pub(super) solution_heat: kerotakis_core::hmix::SolutionHeat,
    pub(super) step_start: Option<kerotakis_core::vessel::StepStart>,
    pub(super) heat_input: Option<kerotakis_core::vessel::HeatInput>,
    pub(super) aqueous_heat: kerotakis_core::vessel::AqueousHeatOwnership,
    pub(super) aqueous_routing_said: Option<String>,
}

impl AuxiliaryPoseWitness {
    pub(super) fn capture(vessel: &Vessel, pass: &AqueousPass) -> Self {
        Self {
            heat_quote_j: pass.heat_quote_j,
            heat_mode: pass.heat_mode,
            primary_database: pass.db_tag,
            component_owner: pass.component_certificate,
            id: vessel.id,
            temperature: vessel.temperature,
            pressure: vessel.pressure,
            headspace: vessel.headspace,
            thermal_mode: vessel.thermal_mode,
            contents: vessel.contents.clone(),
            unresolved_materials: vessel.unresolved_materials.clone(),
            solution: vessel.solution.clone(),
            free_proton: vessel.free_proton,
            free_hydroxide: vessel.free_hydroxide,
            bound_heat_j: vessel.bound_heat_j,
            solute_charge: vessel.solute_charge,
            co2_partial_pressure_atm: vessel.co2_partial_pressure_atm,
            pending_co2_transfer_mol: vessel.pending_co2_transfer_mol,
            pending_h2s_transfer_mol: vessel.pending_h2s_transfer_mol,
            pending_nh3_transfer_mol: vessel.pending_nh3_transfer_mol,
            zero_time_dose: vessel.zero_time_dose,
            co2_film_boundary: vessel.co2_film_boundary,
            elapsed_seconds: vessel.elapsed_seconds,
            solution_heat: vessel.solution_heat(),
            step_start: vessel.step_start.clone(),
            heat_input: vessel.heat_input.clone(),
            aqueous_heat: vessel.aqueous_heat,
            aqueous_routing_said: vessel.aqueous_routing_said.clone(),
        }
    }
}

impl ExactAuxiliaryQuestion {
    pub(super) fn validate_input(&self) -> Result<(), SolveError> {
        let fingerprint =
            crate::native_namespace::fingerprint(self.database).map_err(|detail| {
                canonical_closure_error(AqueousReason::FingerprintUnavailable, detail)
            })?;
        if self.database != "pitzer"
            || fingerprint != self.database_fingerprint
            || self.input != build_input(&self.pose, &self.problem, self.database)
            || self.key
                != format!(
                    "#solvent-activity-v1:{}:{}\n{}",
                    self.database, fingerprint, self.input
                )
        {
            return Err(canonical_closure_error(
                AqueousReason::QueuedInputBinding,
                "queued auxiliary question lost its exact database/input binding",
            ));
        }
        Ok(())
    }

    pub(super) fn validate_pose(
        &self,
        vessel: &Vessel,
        pass: &AqueousPass,
    ) -> Result<(), SolveError> {
        self.validate_input()?;
        if self.witness.as_ref() != Some(&AuxiliaryPoseWitness::capture(vessel, pass))
            || !vessel.surfaces.is_empty()
            || !vessel.exchanges.is_empty()
            || !vessel.solid_solutions.is_empty()
            || !vessel.material_objects.is_empty()
            || !vessel.adsorbed.is_empty()
            || !vessel.electrodes.is_empty()
        {
            return Err(canonical_closure_error(
                AqueousReason::QueuedPoseValidation,
                "queued auxiliary answer belongs to another primary stock/heat/temperature pose",
            ));
        }
        Ok(())
    }
}

impl SecondaryResult {
    pub(super) fn declined(disposition: SecondaryDisposition) -> Self {
        Self {
            provenance: None,
            disposition,
        }
    }
}

/// Only a measured input-floor transition permits an owner replay. Other
/// missing/unsupported/native failures remain ordinary refusals.
pub(super) fn secondary_floor_replay(
    before: SecondaryDisposition,
    after: SecondaryDisposition,
) -> Option<SecondaryFirstHint> {
    match (before, after) {
        (SecondaryDisposition::Accepted, SecondaryDisposition::BelowInputFloor) => {
            Some(SecondaryFirstHint::Skip)
        }
        (SecondaryDisposition::BelowInputFloor, SecondaryDisposition::Accepted) => {
            Some(SecondaryFirstHint::Probe)
        }
        _ => None,
    }
}

pub(super) fn checked_secondary_reentry(
    previous: SecondaryDisposition,
    current: SecondaryDisposition,
    first_hint: SecondaryFirstHint,
    secondary_replayed: &mut bool,
) -> Result<Option<SecondaryFirstHint>, SolveError> {
    if matches!(previous, SecondaryDisposition::Pending)
        || matches!(current, SecondaryDisposition::Pending)
    {
        return Err(canonical_closure_error(
            AqueousReason::PendingSelectorAuthority,
            "pending auxiliary work has no selector authority",
        ));
    }
    if previous == SecondaryDisposition::SkippedForReplay
        && current != SecondaryDisposition::BelowInputFloor
    {
        return Err(canonical_closure_error(
            AqueousReason::SecondarySkipUnverified,
            "ordinary selector did not verify the provisional secondary skip",
        ));
    }
    if first_hint == SecondaryFirstHint::Probe && current != SecondaryDisposition::Accepted {
        return Err(canonical_closure_error(
            AqueousReason::SecondaryProbeUnverified,
            "ordinary selector did not admit the provisional secondary probe",
        ));
    }
    if let Some(next) = secondary_floor_replay(previous, current) {
        if *secondary_replayed {
            return Err(canonical_closure_error(
                AqueousReason::SecondaryChangedAfterReplay,
                "secondary selector changed after its owner replay",
            ));
        }
        *secondary_replayed = true;
        return Ok(Some(next));
    }
    if previous != current
        && !(previous == SecondaryDisposition::SkippedForReplay
            && current == SecondaryDisposition::BelowInputFloor)
    {
        return Err(canonical_closure_error(
            AqueousReason::SecondaryChangedWithoutFloor,
            "secondary solvent selector changed outside a witnessed input-floor replay",
        ));
    }
    Ok(None)
}

/// Parse the actual secondary selected-output column. A valid osmotic
/// coefficient does not by itself certify the reported ionic strength:
/// `from_speciation` uses an ideal fallback when mu is nonpositive.
pub(super) fn secondary_ionic_strength(rows: &[Vec<String>]) -> Result<f64, SecondaryDecline> {
    let cell = rows
        .first()
        .and_then(|head| head.iter().position(|h| h == "mu"))
        .and_then(|i| rows.last().and_then(|row| row.get(i)))
        .ok_or(SecondaryDecline::MissingReadback)?;
    let mu = cell
        .parse::<f64>()
        .map_err(|_| SecondaryDecline::InvalidResult)?;
    (mu.is_finite() && mu >= 0.0)
        .then_some(mu)
        .ok_or(SecondaryDecline::InvalidResult)
}
