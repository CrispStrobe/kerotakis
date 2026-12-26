//! Gas/phase component projection and unspeciated solute diagnostics.

use super::input::*;
use super::*;

#[derive(Clone, Copy)]
pub(super) enum ProjectionReason {
    GasColumnInvalid,
    TotalInvalid,
    ProtonationSplitMissing,
    ProtonationSplitInvalid,
    ComponentInvalid,
    GasReadbackInvalid,
    PhaseReadbackInvalid,
    PhaseReadbackMissing,
    PhaseAmountInvalid,
    MineralAmountNegative,
    GasReadbackMissing,
    GasAmountInvalid,
    InitialGasInvalid,
    ReservoirEndpointResidual,
    ComponentTargetInvalid,
    ComponentBoundExceeded,
}

impl ProjectionReason {
    pub(super) fn phrase(self) -> Phrase {
        let (key, en) = match self {
            Self::GasColumnInvalid => (
                "solver-reason.aqueous.projection-gas-column-invalid",
                "A native gas column contains an invalid amount.",
            ),
            Self::TotalInvalid => (
                "solver-reason.aqueous.projection-total-invalid",
                "A native analytical component contains an invalid amount.",
            ),
            Self::ProtonationSplitMissing => (
                "solver-reason.aqueous.projection-protonation-split-missing",
                "A required native protonation split is missing.",
            ),
            Self::ProtonationSplitInvalid => (
                "solver-reason.aqueous.projection-protonation-split-invalid",
                "The native protonation split is incomplete or invalid.",
            ),
            Self::ComponentInvalid => (
                "solver-reason.aqueous.projection-component-invalid",
                "An aqueous component amount is invalid.",
            ),
            Self::GasReadbackInvalid => (
                "solver-reason.aqueous.projection-gas-readback-invalid",
                "A finite gas readback is invalid.",
            ),
            Self::PhaseReadbackInvalid => (
                "solver-reason.aqueous.projection-phase-readback-invalid",
                "A phase readback is invalid.",
            ),
            Self::PhaseReadbackMissing => (
                "solver-reason.aqueous.projection-phase-readback-missing",
                "A required phase readback is missing.",
            ),
            Self::PhaseAmountInvalid => (
                "solver-reason.aqueous.projection-phase-amount-invalid",
                "An initial or returned phase amount is invalid.",
            ),
            Self::MineralAmountNegative => (
                "solver-reason.aqueous.projection-mineral-amount-negative",
                "A returned mineral amount is negative.",
            ),
            Self::GasReadbackMissing => (
                "solver-reason.aqueous.projection-gas-readback-missing",
                "A required finite gas readback is missing.",
            ),
            Self::GasAmountInvalid => (
                "solver-reason.aqueous.projection-gas-amount-invalid",
                "A returned finite gas amount is invalid.",
            ),
            Self::InitialGasInvalid => (
                "solver-reason.aqueous.projection-initial-gas-invalid",
                "An initial gas amount is invalid.",
            ),
            Self::ReservoirEndpointResidual => (
                "solver-reason.aqueous.projection-reservoir-endpoint-invalid",
                "An exhausted reservoir endpoint has a non-finite or out-of-bound residual.",
            ),
            Self::ComponentTargetInvalid => (
                "solver-reason.aqueous.projection-component-target-invalid",
                "A component target or readback amount is invalid.",
            ),
            Self::ComponentBoundExceeded => (
                "solver-reason.aqueous.projection-component-readback-rejected",
                "The component readback failed the existing acceptance checks.",
            ),
        };
        Phrase::bare(key, en)
    }
}

pub(super) fn component_projection_error(
    reason: ProjectionReason,
    detail: impl Into<String>,
) -> SolveError {
    SolveError::NotConverged {
        reason: Some(Box::new(reason.phrase())),
        solver: "phreeqc-inventory".into(),
        detail: format!("gas-aware analytical component balance: {}", detail.into()),
    }
}

/// Atoms of `state`'s element in one unit of registry species `key` (1 when
/// the formula does not carry it, e.g. a named master like `Acetate`).
pub(super) fn split_atoms(key: &str, state: &str) -> f64 {
    let base = state.split('(').next().unwrap_or(state);
    species::lookup_key(key)
        .and_then(|d| kerotakis_core::stoich::parse_formula(d.formula).ok())
        .and_then(|f| f.counts.get(base).copied())
        .filter(|n| *n > 0.0)
        .unwrap_or(1.0)
}

pub(super) fn checked_component_readback(column: &str, raw: f64) -> Result<f64, SolveError> {
    if !raw.is_finite() || raw < 0.0 {
        return Err(component_projection_error(
            ProjectionReason::TotalInvalid,
            format!("invalid raw analytical component {column}: {raw}"),
        ));
    }
    Ok(raw)
}

pub(super) fn certify_projected_protonation(
    ions: &[(String, f64)],
    protonation: &BTreeMap<String, Vec<(&'static str, f64)>>,
) -> Result<(), SolveError> {
    for (key, amount) in ions {
        let Some(split) = derived::protonation_split(key) else {
            continue;
        };
        if *amount == 0.0 {
            continue;
        }
        let fractions = protonation.get(key).ok_or_else(|| {
            component_projection_error(
                ProjectionReason::ProtonationSplitMissing,
                format!("missing native protonation split for {key}"),
            )
        })?;
        // Several native species can book to the same registry species:
        // CO2 and H2CO3 both retain their separate shares under CO2(aq).
        // Certify the declared multiplicity, not a one-to-one name mapping.
        let mut expected_keys = BTreeMap::<&str, usize>::new();
        for (_, species) in split {
            *expected_keys.entry(species).or_default() += 1;
        }
        let mut actual_keys = BTreeMap::<&str, usize>::new();
        for (species, _) in fractions {
            *actual_keys.entry(species).or_default() += 1;
        }
        if fractions.len() != split.len()
            || actual_keys != expected_keys
            || fractions
                .iter()
                .any(|(_, fraction)| !fraction.is_finite() || *fraction < 0.0)
            || (fractions.iter().map(|(_, fraction)| fraction).sum::<f64>() - 1.0).abs() > 1e-12
        {
            return Err(component_projection_error(
                ProjectionReason::ProtonationSplitInvalid,
                format!("incomplete native protonation split for {key}"),
            ));
        }
    }
    Ok(())
}

/// Add an actual gas transfer to the dissolved analytical components. The
/// native element key is selected by a unique base, never by replacing a
/// tagged oxidation state with its untagged neighbour.
pub(super) fn add_gas_component_transfer(
    targets: &mut BTreeMap<String, f64>,
    unique_keys: &BTreeMap<String, String>,
    phase: &str,
    dissolved_delta: f64,
) -> bool {
    // H/O are owned by the basis and gas-boundary certificate; SO2(g)
    // moves the `Sulfite` component, not bare S. A gas that names its
    // valence (`S(-2)`) means that component and no other.
    let Some(formula) = derived::gas_component_elements(phase) else {
        return false;
    };
    for (element, count) in formula {
        let Some(key) = unique_keys
            .get(redox_base(&element))
            .filter(|key| !element.contains('(') || **key == element)
        else {
            return false;
        };
        *targets.entry(key.clone()).or_default() += dissolved_delta * count;
    }
    true
}

/// A reservoir phase can certify an exhausted aqueous endpoint when its
/// independently bounded amount closes the tiny analytical residual. The
/// correction belongs to the gas transfer, never to an invented aqueous ion.
pub(super) fn exhausted_reservoir_endpoint_correction(
    vessel: &Vessel,
    problem: &Problem,
    new_ions: &[(String, f64)],
    new_phases: &[(String, f64)],
) -> Option<(usize, String, f64)> {
    if problem.external_gases.len() != 1
        || !problem.gases.is_empty()
        || problem.phases.len() != 1
        || new_phases.len() != 1
        || problem.clock_co2_applied_mol != 0.0
        || problem.h2s_parcel_applied_mol != 0.0
        || problem.nh3_parcel_applied_mol != 0.0
        || vessel.owns_headspace_gas()
        || vessel
            .contents
            .iter()
            .any(|portion| portion.phase == Phase::Gas)
        || !problem.surfaces.is_empty()
        || !problem.exchanges.is_empty()
        || !problem.solid_solutions.is_empty()
        || !vessel.unresolved_materials.is_empty()
        || !vessel.material_objects.is_empty()
        || !vessel.adsorbed.is_empty()
        || !vessel.electrodes.is_empty()
    {
        return None;
    }
    let gas = &problem.external_gases[0];
    if gas.kind != ExternalGasKind::Reservoir
        || !ATMOSPHERIC
            .iter()
            .any(|(phase, species, _)| *phase == gas.phase && *species == gas.species)
        || gas.phase != format!("{}(g)", gas.species)
        || problem.phases[0].0 != gas.phase
        || new_phases[0].0 != gas.phase
    {
        return None;
    }
    let registry = species::lookup_key(&gas.species)?;
    let formula = kerotakis_core::stoich::parse_formula(registry.formula).ok()?;
    let phase_formula = crate::dbindex::parse_formula(gas.phase.trim_end_matches("(g)"))?;
    if formula.charge != 0.0 || formula.counts != phase_formula {
        return None;
    }
    let mut physical_elements = formula.counts.iter().filter(|(element, count)| {
        element.as_str() != "H" && element.as_str() != "O" && **count > 0.0
    });
    let (element, coefficient) = physical_elements.next()?;
    if physical_elements.next().is_some() || !coefficient.is_finite() || *coefficient <= 0.0 {
        return None;
    }
    let totals: Vec<_> = problem
        .totals
        .iter()
        .filter(|(key, _)| key != "H" && key != "O")
        .collect();
    if totals.len() != 1 || totals[0].0.as_str() != element.as_str() {
        return None;
    }
    // Tagged or duplicate native rows would make the endpoint's component
    // owner ambiguous even if they happen to share the same base element.
    if new_ions
        .iter()
        .any(|(key, _)| key.split('(').next().unwrap_or(key) == element && key != element)
    {
        return None;
    }
    let current: f64 = new_ions
        .iter()
        .filter(|(key, _)| key == element)
        .map(|(_, amount)| *amount)
        .sum();
    let input_total = totals[0].1;
    let coefficient = *coefficient;
    let target_before = input_total + (gas.initial_moles - new_phases[0].1) * coefficient;
    let initial = gas.initial_moles;
    let final_amount = new_phases[0].1;
    if !initial.is_finite()
        || initial < 0.0
        || !final_amount.is_finite()
        || final_amount <= initial
        || !current.is_finite()
        || current != 0.0
        || !target_before.is_finite()
        || target_before <= 0.0
    {
        return None;
    }
    let correction = target_before / coefficient;
    let gas_readback_bound = 1e-14_f64.max(initial.abs().max(final_amount.abs()) * 1e-7);
    if !correction.is_finite() || correction <= 0.0 || correction > gas_readback_bound {
        return None;
    }
    for count in formula.counts.values() {
        let moved = correction * count;
        if !moved.is_finite() || moved.abs() > 1e-10 {
            return None;
        }
    }
    let moved_charge = correction * formula.charge;
    if !moved_charge.is_finite() || moved_charge.abs() > 1e-10 {
        return None;
    }
    let corrected_amount = final_amount + correction;
    let residual = input_total + (initial - corrected_amount) * coefficient;
    if !corrected_amount.is_finite()
        || corrected_amount < initial
        || !residual.is_finite()
        || residual.abs() > 1e-14
    {
        return None;
    }
    Some((0, element.clone(), corrected_amount))
}

/// An open vessel may pose a known aqueous subproblem beside conserved opaque
/// recipe matter. Only the reviewed atmospheric reservoir may exchange gas;
/// the existing signed gas ledger owns each crossing. Pigment and unresolved
/// recipe matter remain exact immutable spectators, not acid/base chemistry.
pub(super) fn reservoir_opaque_component_owner(
    vessel: &Vessel,
    problem: &Problem,
    owner: ComponentCertificate,
) -> bool {
    matches!(
        owner,
        ComponentCertificate::Uncertified | ComponentCertificate::ReservoirWithOpaque
    ) && problem.clock_co2_applied_mol == 0.0
        && problem.h2s_parcel_applied_mol == 0.0
        && problem.nh3_parcel_applied_mol == 0.0
        && !problem.solvent_only
        && !vessel.unresolved_materials.is_empty()
        && vessel.pending_co2_transfer_mol == 0.0
        && vessel.pending_h2s_transfer_mol == 0.0
        && vessel.pending_nh3_transfer_mol == 0.0
        && matches!(&vessel.headspace, Headspace::Open)
        && !vessel.owns_headspace_gas()
        && !vessel
            .contents
            .iter()
            .any(|portion| portion.phase == Phase::Gas)
        && problem.gases.is_empty()
        && !problem.external_gases.is_empty()
        && problem.external_gases.iter().all(|gas| {
            gas.kind == ExternalGasKind::Reservoir
                && gas.initial_moles.is_finite()
                && gas.initial_moles == 0.0
                && ATMOSPHERIC.iter().any(|(phase, species, target)| {
                    gas.phase == *phase
                        && gas.species == *species
                        && problem
                            .phases
                            .iter()
                            .any(|(candidate, initial, actual_target)| {
                                candidate.as_str() == *phase
                                    && *initial == 0.0
                                    && actual_target.is_finite()
                                    && *actual_target == *target
                            })
                })
        })
        && problem.surfaces.is_empty()
        && problem.exchanges.is_empty()
        && problem.solid_solutions.is_empty()
        && vessel.surfaces.is_empty()
        && vessel.exchanges.is_empty()
        && vessel.solid_solutions.is_empty()
        && vessel.material_objects.is_empty()
        && vessel.adsorbed.is_empty()
        && vessel.electrodes.is_empty()
        && problem.kgw.is_finite()
        && problem.kgw > 0.0
        && !problem.totals.is_empty()
        && problem
            .totals
            .iter()
            .all(|(_, amount)| amount.is_finite() && *amount >= 0.0)
        && problem
            .phases
            .iter()
            .all(|(_, amount, target)| amount.is_finite() && *amount >= 0.0 && target.is_finite())
        && crate::inventory::valid_opaque_clock_stock(vessel)
        && crate::inventory::valid_reservoir_immutable_spectators(vessel)
        && !holds_unspeciated_acid(vessel)
        && !holds_unspeciated_solute(vessel)
}

/// The first reservoir-owned answer must already be a complete *native* represented
/// answer. A missing selected-output column cannot become a certificate just
/// because a solver hook returned `Some(solution)`.
pub(super) fn complete_reservoir_diagnostics(vessel: &Vessel) -> bool {
    let Some(info) = vessel
        .solution
        .as_ref()
        .filter(|info| info.scope == SolutionScope::Complete)
    else {
        return false;
    };
    info.provenance.as_ref().is_some_and(|route| {
        !route.engine.is_empty() && !route.dataset.is_empty() && !route.model.is_empty()
    }) && info.ph.is_finite()
        && info.ionic_strength.is_finite()
        && info.ionic_strength >= 0.0
        && info
            .solvent_kg
            .is_some_and(|water| water.is_finite() && water > 0.0)
        && info
            .particle_molality
            .is_some_and(|particles| particles.is_finite() && particles >= 0.0)
        && info
            .species
            .iter()
            .find(|species| species.name == "H2O")
            .is_some_and(|water| water.activity.is_finite() && water.activity > 0.0)
        && vessel.free_proton.is_finite()
        && vessel.free_proton >= 0.0
        && vessel.free_hydroxide.is_finite()
        && vessel.free_hydroxide >= 0.0
        && vessel.solute_charge.is_finite()
        && vessel
            .co2_partial_pressure_atm
            .is_some_and(|pressure| pressure.is_finite() && pressure >= 0.0)
}

/// A finite CO2 parcel and a signed clock parcel have separate owners. The
/// finite parcel is already present in the physical source ledger; the clock
/// parcel is included only in the analytical aqueous totals.
pub(super) fn finite_clock_co2_dose(
    vessel: &Vessel,
    problem: &Problem,
    owner: ComponentCertificate,
) -> bool {
    let doses: Vec<_> = problem
        .external_gases
        .iter()
        .filter(|gas| gas.kind == ExternalGasKind::Dose)
        .collect();
    if doses.len() != 1
        || (problem.clock_co2_applied_mol == 0.0 && owner != ComponentCertificate::ClockWithOpaque)
        || vessel.owns_headspace_gas()
        || !problem.gases.is_empty()
        || !vessel.unresolved_materials.iter().all(|stock| {
            kerotakis_core::material::lookup_versioned(&stock.recipe_id, stock.recipe_version)
                .is_some()
        })
    {
        return false;
    }
    let dose = doses[0];
    let initial: f64 = vessel
        .contents
        .iter()
        .filter(|portion| portion.phase == Phase::Gas && portion.species.0 == "CO2")
        .map(|portion| portion.moles.0)
        .sum();
    dose.phase == "CO2(g)"
        && dose.species == "CO2"
        && dose.initial_moles.is_finite()
        && dose.initial_moles > 0.0
        && initial.to_bits() == dose.initial_moles.to_bits()
        && problem
            .external_gases
            .iter()
            .all(|gas| gas.species != "CO2" || gas.kind == ExternalGasKind::Dose)
}

pub(super) fn opaque_clock_component_owner(
    vessel: &Vessel,
    problem: &Problem,
    owner: ComponentCertificate,
) -> bool {
    !vessel.unresolved_materials.is_empty()
        && (problem.clock_co2_applied_mol != 0.0
            || problem.h2s_parcel_applied_mol != 0.0
            || problem.nh3_parcel_applied_mol != 0.0
            || owner == ComponentCertificate::ClockWithOpaque)
        && opaque_clock_stock_known(vessel, |gas| {
            problem.gases.iter().any(|(_, species, _)| species == gas)
                || (gas == "CO2" && finite_clock_co2_dose(vessel, problem, owner))
        })
}

/// Whether every substance of a vessel with recipe matter is known well enough
/// for a wait's gas to be booked into its solution. `solved` says which gases
/// of the headspace the solution is solved with.
pub(super) fn opaque_clock_stock_known(vessel: &Vessel, solved: impl Fn(&str) -> bool) -> bool {
    crate::inventory::valid_opaque_clock_stock(vessel)
        && crate::inventory::valid_clock_immutable_spectators(vessel)
        && !holds_unspeciated_acid(vessel)
        && !holds_unspeciated_solute(vessel)
        && vessel.contents.iter().all(|portion| {
            let amount = portion.moles.0;
            if !amount.is_finite() || amount < 0.0 {
                return false;
            }
            if amount == 0.0 {
                return true;
            }
            if portion.phase == Phase::Gas {
                return solved(&portion.species.0)
                    || matches!(portion.species.0.as_str(), "N2" | "O2");
            }
            // The generic solute crosswalk accepts molecular CO2. A clock
            // certificate still needs an aqueous carbon owner or an admitted
            // gas parcel, never a liquid portion labelled as CO2.
            if matches!(portion.species.0.as_str(), "CO2" | "CO2(aq)") {
                return portion.phase == Phase::Aqueous;
            }
            derived::role(&portion.species.0).is_some()
                || (portion.phase == Phase::Aqueous
                    && species::is_acid_base_basis(&portion.species.0))
                || crate::inventory::clock_spectator(portion)
        })
}

/// Project only numerical native readback residue onto exact, independently
/// owned analytical components. This narrow class has no typed interface or
/// unowned finite external dose; a gas may cross an admitted reservoir or redistribute
/// into a finite headspace. Candidate minerals use their derived component
/// vector. An element held in several valences is closed per valence key;
/// only a gas transfer that would move such an element declines.
pub(super) fn project_gas_aware_components(
    vessel: &Vessel,
    problem: &Problem,
    new_ions: &mut Vec<(String, f64)>,
    new_phases: &mut [(String, f64)],
    new_gases: &[(String, String, f64)],
    owner: ComponentCertificate,
    reservoir_requested: bool,
) -> Result<bool, SolveError> {
    if problem.external_gases.is_empty()
        && problem.gases.is_empty()
        && problem.clock_co2_applied_mol == 0.0
        && problem.h2s_parcel_applied_mol == 0.0
        && problem.nh3_parcel_applied_mol == 0.0
        && !owner.is_certified()
    {
        return Ok(false);
    }
    if owner == ComponentCertificate::ReservoirWithOpaque
        && !reservoir_opaque_component_owner(vessel, problem, owner)
    {
        return Ok(false);
    }
    if !problem.surfaces.is_empty()
        || !problem.exchanges.is_empty()
        || !problem.solid_solutions.is_empty()
        || (!vessel.unresolved_materials.is_empty()
            && !opaque_clock_component_owner(vessel, problem, owner)
            && !(reservoir_requested && reservoir_opaque_component_owner(vessel, problem, owner)))
        || !vessel.material_objects.is_empty()
        || !vessel.adsorbed.is_empty()
        || !vessel.electrodes.is_empty()
        || (problem
            .external_gases
            .iter()
            .any(|gas| gas.kind == ExternalGasKind::Dose)
            && !finite_clock_co2_dose(vessel, problem, owner))
    {
        return Ok(false);
    }
    if new_ions
        .iter()
        .any(|(_, amount)| !amount.is_finite() || *amount < 0.0)
    {
        return Err(component_projection_error(
            ProjectionReason::ComponentInvalid,
            "invalid individual aqueous component",
        ));
    }
    if new_gases
        .iter()
        .any(|(_, _, amount)| !amount.is_finite() || *amount < 0.0)
    {
        return Err(component_projection_error(
            ProjectionReason::GasReadbackInvalid,
            "invalid finite gas readback",
        ));
    }
    for (phase, amount) in new_phases.iter() {
        if !amount.is_finite()
            || (*amount < 0.0
                && !problem.external_gases.iter().any(|gas| {
                    gas.phase.as_str() == phase.as_str() && gas.kind == ExternalGasKind::Reservoir
                }))
        {
            return Err(component_projection_error(
                ProjectionReason::PhaseReadbackInvalid,
                format!("invalid phase readback {phase}"),
            ));
        }
    }
    let exhausted_endpoint =
        exhausted_reservoir_endpoint_correction(vessel, problem, new_ions, new_phases);
    let mut keys = BTreeSet::<String>::new();
    keys.extend(problem.totals.iter().map(|(key, _)| key.clone()));
    keys.extend(new_ions.iter().map(|(key, _)| key.clone()));
    // `elements` is a readback request and can name the untagged base of a
    // tagged total. Use it only when no exact analytical/output key exists.
    for element in &problem.elements {
        let base = element.split('(').next().unwrap_or(element);
        if !keys
            .iter()
            .any(|key| key.split('(').next().unwrap_or(key) == base)
        {
            keys.insert(element.clone());
        }
    }
    // Each analytical key (valence-tagged where the problem holds a redox
    // split, e.g. N(-3) beside N(5)) is closed against its own exact
    // readback below, so two oxidation states of one element are two
    // independent owners. Only a gas transfer, which names an element and
    // not a valence, needs the base to resolve to exactly one key: an
    // ambiguous base is left out of `unique_keys`, and
    // `add_gas_component_transfer` declines any phase that would move it.
    let mut unique_keys = BTreeMap::<String, String>::new();
    let mut ambiguous = BTreeSet::<String>::new();
    for key in &keys {
        let base = key.split('(').next().unwrap_or(key);
        if unique_keys.insert(base.into(), key.clone()).is_some() {
            ambiguous.insert(base.into());
        }
    }
    for base in &ambiguous {
        unique_keys.remove(base);
    }
    let mut targets = BTreeMap::<String, f64>::new();
    for (key, amount) in &problem.totals {
        *targets.entry(key.clone()).or_default() += amount;
    }
    for (phase_index, (phase, initial, _)) in problem.phases.iter().enumerate() {
        let Some((_, raw_final_amount)) = new_phases
            .iter()
            .find(|(candidate, _)| candidate.as_str() == phase.as_str())
        else {
            return Err(component_projection_error(
                ProjectionReason::PhaseReadbackMissing,
                format!("missing phase readback {phase}"),
            ));
        };
        if !initial.is_finite() || *initial < 0.0 || !raw_final_amount.is_finite() {
            return Err(component_projection_error(
                ProjectionReason::PhaseAmountInvalid,
                format!("invalid phase amount {phase}"),
            ));
        }
        let final_amount = exhausted_endpoint
            .as_ref()
            .filter(|(endpoint_index, _, _)| *endpoint_index == phase_index)
            .map_or(*raw_final_amount, |(_, _, corrected)| *corrected);
        if let Some(gas) = problem
            .external_gases
            .iter()
            .find(|gas| gas.phase.as_str() == phase.as_str())
        {
            if !add_gas_component_transfer(
                &mut targets,
                &unique_keys,
                phase,
                gas.initial_moles - final_amount,
            ) {
                return Ok(false);
            }
        } else if let Some(mineral) = derived::phase_by_name(phase) {
            if final_amount < 0.0 {
                return Err(component_projection_error(
                    ProjectionReason::MineralAmountNegative,
                    format!("negative mineral amount {phase}"),
                ));
            }
            for (key, coefficient) in &mineral.elements {
                // sit.dat has cobalt as `Co`, the phase of another database
                // holds `Co(2)` (`activity_routes::apply_aliases`).
                let plain = unique_keys
                    .get(redox_base(key))
                    .filter(|routed| !keys.contains(key) && !routed.contains('('));
                *targets.entry(plain.unwrap_or(key).clone()).or_default() +=
                    (*initial - final_amount) * *coefficient;
            }
        } else {
            // Even a trace with no identified owner is outside this
            // projection's phase/component map.
            return Ok(false);
        }
    }
    for (phase, species, _) in &problem.gases {
        let Some((_, _, final_amount)) = new_gases.iter().find(|(name, key, _)| {
            name.as_str() == phase.as_str() && key.as_str() == species.as_str()
        }) else {
            return Err(component_projection_error(
                ProjectionReason::GasReadbackMissing,
                format!("missing finite gas readback {phase}"),
            ));
        };
        if !final_amount.is_finite() || *final_amount < 0.0 {
            return Err(component_projection_error(
                ProjectionReason::GasAmountInvalid,
                format!("invalid finite gas amount {phase}"),
            ));
        }
        let initial: f64 = vessel
            .contents
            .iter()
            .filter(|portion| {
                portion.phase == Phase::Gas && portion.species.0.as_str() == species.as_str()
            })
            .map(|portion| portion.moles.0)
            .sum();
        if !initial.is_finite() || initial < 0.0 {
            return Err(component_projection_error(
                ProjectionReason::InitialGasInvalid,
                format!("invalid initial gas amount {phase}"),
            ));
        }
        if !add_gas_component_transfer(&mut targets, &unique_keys, phase, initial - *final_amount) {
            return Ok(false);
        }
    }
    // Fast-redox elements admitted in more than one oxidation state (either
    // coupled to another fast couple or in equilibrium with a phase holding
    // another state) exchange electrons inside the solve. Their conserved
    // analytical owner is the element total across valence keys; the native
    // readback still chooses the valence distribution that is booked.
    let mut fast_states: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut note_fast_state = |key: &str| {
        let base = redox_base(key);
        if !FAST_REDOX.contains(&base) {
            return;
        }
        let state = oxidation_state(key)
            .map(|state| state.to_string())
            .unwrap_or_default();
        fast_states
            .entry(base.to_string())
            .or_default()
            .insert(state);
    };
    for key in targets.keys() {
        note_fast_state(key);
    }
    for (key, amount) in new_ions.iter() {
        if *amount > 0.0 {
            note_fast_state(key);
        }
    }
    let grouped_bases: BTreeSet<String> = fast_states
        .into_iter()
        .filter(|(_, states)| states.len() > 1)
        .map(|(base, _)| base)
        .collect();
    // A new state key absent from both input and a physical phase transfer is
    // a new valence/component problem, not a rounding residual to erase.
    if new_ions.iter().any(|(key, amount)| {
        *amount > 0.0 && !targets.contains_key(key) && !grouped_bases.contains(redox_base(key))
    }) {
        return Ok(false);
    }
    for (key, mut target) in targets.iter().map(|(key, amount)| (key.clone(), *amount)) {
        if grouped_bases.contains(redox_base(&key)) {
            continue;
        }
        if exhausted_endpoint
            .as_ref()
            .is_some_and(|(_, endpoint_key, _)| endpoint_key == &key)
        {
            if !target.is_finite() || target.abs() > 1e-14 {
                return Err(component_projection_error(
                    ProjectionReason::ReservoirEndpointResidual,
                    format!("exhausted reservoir endpoint did not close {key}: residual={target}"),
                ));
            }
            // Exact zero is assigned only after the registered gas-phase
            // witness has been corrected and the constrained total recomputed.
            target = 0.0;
        }
        if target.is_finite() && target < 0.0 && target > -1e-9 {
            target = 0.0;
        }
        let current: f64 = new_ions
            .iter()
            .filter(|(candidate, _)| candidate.as_str() == key.as_str())
            .map(|(_, amount)| *amount)
            .sum();
        if !target.is_finite() || target < 0.0 || !current.is_finite() || current < 0.0 {
            return Err(component_projection_error(
                ProjectionReason::ComponentTargetInvalid,
                format!("invalid component amount {key}: target={target}, readback={current}"),
            ));
        }
        let tolerance = 1e-12_f64.max(target.abs() * 1e-7);
        // A target inside the absolute bound with an empty readback is the
        // floating-point residue of a component the solve exhausted into a
        // phase (all of a sulfide precipitated as PbS left 1.7e-16 mol of
        // S(-2) to subtract to); a target above the bound with nothing read
        // back is still a lost component.
        if (current - target).abs() > tolerance || (target > tolerance && current == 0.0) {
            return Err(component_projection_error(
                ProjectionReason::ComponentBoundExceeded,
                format!(
                    "component {key} exceeds readback bound: target={target}, readback={current}, bound={tolerance}"
                ),
            ));
        }
        if current > 0.0 {
            let scale = target / current;
            for (candidate, amount) in new_ions.iter_mut() {
                if candidate.as_str() == key.as_str() {
                    *amount *= scale;
                }
            }
        }
    }
    for base in &grouped_bases {
        let mut target_total = 0.0;
        for (key, amount) in targets
            .iter()
            .filter(|(key, _)| redox_base(key) == base.as_str())
        {
            if !amount.is_finite() {
                return Err(component_projection_error(
                    ProjectionReason::ComponentTargetInvalid,
                    format!("invalid component target {key}: {amount}"),
                ));
            }
            target_total += amount;
        }
        if target_total.is_finite() && target_total < 0.0 && target_total > -1e-9 {
            target_total = 0.0;
        }
        let current: f64 = new_ions
            .iter()
            .filter(|(key, _)| redox_base(key) == base.as_str())
            .map(|(_, amount)| *amount)
            .sum();
        if !target_total.is_finite() || target_total < 0.0 || !current.is_finite() || current < 0.0
        {
            return Err(component_projection_error(
                ProjectionReason::ComponentTargetInvalid,
                format!(
                    "invalid fast-redox component amount {base}: target={target_total}, readback={current}"
                ),
            ));
        }
        let tolerance = 1e-12_f64.max(target_total.abs() * 1e-7);
        if (current - target_total).abs() > tolerance
            || (target_total > tolerance && current == 0.0)
        {
            return Err(component_projection_error(
                ProjectionReason::ComponentBoundExceeded,
                format!(
                    "fast-redox component {base} exceeds readback bound: target={target_total}, readback={current}, bound={tolerance}"
                ),
            ));
        }
        if current > 0.0 {
            let scale = target_total / current;
            for (key, amount) in new_ions.iter_mut() {
                if redox_base(key) == base.as_str() {
                    *amount *= scale;
                }
            }
        }
    }
    let oxygen_moves = problem
        .external_gases
        .iter()
        .map(|gas| gas.species.as_str())
        .chain(problem.gases.iter().map(|(_, species, _)| species.as_str()))
        .any(|species| matches!(species, "O2" | "H2"));
    if !oxygen_moves {
        return_electrons_from_water(&targets, &grouped_bases, new_ions, new_phases, problem.kgw);
    }
    if let Some((phase_index, _, corrected_amount)) = exhausted_endpoint {
        new_phases[phase_index].1 = corrected_amount;
    }
    Ok(true)
}

/// Oxidation state a component key stands for: its tag, or for a bare element
/// the charge of the ion it is booked as.
pub(super) fn oxidation_state(key: &str) -> Option<i32> {
    tagged_state(key).or_else(|| {
        derived::booking_ion(redox_base(key))
            .and_then(|ion| kerotakis_core::stoich::parse_formula(ion).ok())
            .map(|formula| formula.charge as i32)
    })
}

/// Share of the electron budget of the dissolved fast-redox elements a
/// balance may miss and still count as struck. The search is judged by it, and
/// what an accepted answer misses is settled by it: with two limits the ledger
/// refused what the search had accepted.
pub(super) const ELECTRON_BALANCE_SHARE: f64 = 1e-4;

/// The share it may miss and count as met exactly, so that no other
/// potential can do better.
pub(super) const ELECTRON_BALANCE_MET: f64 = 1e-8;

/// Electrons water may have given or taken, mol per kg of water, before that
/// counts as a reaction and not as a trace. Iron(II) hydroxide beside
/// iron(III) hydroxide holds some nanomoles of dissolved hydrogen per litre.
/// It is dissolved in the water, so it does not depend on how much of the
/// metal is dissolved: nearly all of it can be hydroxide.
pub(super) const WATER_REDOX_TRACE: f64 = 1e-7;

/// Fast couples keep their electrons as they keep their atoms.
///
/// At the potential iron(II) sets over its hydroxide the solve also holds a
/// trace of hydrogen (about 1e-10 mol in a beaker), made from water by
/// oxidising as much metal. That hydrogen is not booked, so its electrons go
/// back to the couple they came from, and so do those an accepted balance of
/// several couples still misses. A larger difference is left as it is:
/// the charge ledger then refuses the solve.
pub(super) fn return_electrons_from_water(
    targets: &BTreeMap<String, f64>,
    bases: &BTreeSet<String>,
    ions: &mut Vec<(String, f64)>,
    solids: &mut [(String, f64)],
    water_kg: f64,
) {
    let held = |key: &str, amount: f64| {
        (bases.contains(redox_base(key)))
            .then(|| oxidation_state(key).map(|state| f64::from(state) * amount))
            .flatten()
            .unwrap_or(0.0)
    };
    let before: f64 = targets.iter().map(|(key, n)| held(key, *n)).sum();
    let after: f64 = ions.iter().map(|(key, n)| held(key, *n)).sum();
    let lost = after - before;
    // Every fast element, not only those in two states: they share one budget.
    let budget: f64 = ions
        .iter()
        .filter(|(key, _)| FAST_REDOX.contains(&redox_base(key)))
        .filter_map(|(key, n)| Some(f64::from(oxidation_state(key)?).abs() * n))
        .sum();
    let trace = (ELECTRON_BALANCE_SHARE * budget).max(WATER_REDOX_TRACE * water_kg);
    if !lost.is_finite() || lost == 0.0 || lost.abs() > trace {
        return;
    }
    // A state whose last trace the solve used up is not read back, and can
    // still get its electrons.
    let read = ions.len();
    for key in targets.keys().filter(|key| bases.contains(redox_base(key))) {
        if !ions[..read].iter().any(|(held, _)| held == key) {
            ions.push((key.clone(), 0.0));
        }
    }
    // Into the dissolved state that lost most, from the state that gained:
    // its hydroxide first, so that the dissolved trace stays at saturation.
    let gained_from = |from: &str, to: &str| -> Option<f64> {
        if redox_base(from) != redox_base(to) || !bases.contains(redox_base(from)) {
            return None;
        }
        let step = oxidation_state(from)? - oxidation_state(to)?;
        (step != 0 && lost / f64::from(step) > 0.0).then(|| lost / f64::from(step))
    };
    let hydroxide = |phase: &str| match derived::phase_by_name(phase)?.elements.as_slice() {
        [(key, coefficient)] if *coefficient > 0.0 => Some((key.clone(), *coefficient)),
        _ => None,
    };
    let mut best: Option<(usize, f64)> = None;
    for (index, (to, amount)) in ions.iter().enumerate() {
        let moved = ions
            .iter()
            .map(|(key, _)| key.clone())
            .chain(
                solids
                    .iter()
                    .filter_map(|(p, _)| hydroxide(p))
                    .map(|(key, _)| key),
            )
            .find_map(|from| gained_from(&from, to));
        if let Some(moved) = moved {
            if best.is_none_or(|(held, _)| *amount > ions[held].1) {
                best = Some((index, moved));
            }
        }
    }
    let Some((to, moved)) = best else {
        ions.truncate(read);
        return;
    };
    let target = ions[to].0.clone();
    let mut left = moved;
    for (phase, amount) in solids.iter_mut() {
        let Some((key, coefficient)) = hydroxide(phase) else {
            continue;
        };
        if left > 0.0 && gained_from(&key, &target).is_some_and(|m| m == moved) {
            let taken = left.min((*amount * coefficient).max(0.0));
            *amount -= taken / coefficient;
            left -= taken;
        }
    }
    for (from, amount) in ions.iter_mut() {
        if left > 0.0 && gained_from(from, &target).is_some_and(|m| m == moved) {
            let taken = left.min(*amount);
            *amount -= taken;
            left -= taken;
        }
    }
    ions[to].1 += moved - left;
    let mut index = 0;
    ions.retain(|(_, amount)| {
        index += 1;
        index <= read || *amount > 0.0
    });
}

/// An acid in the glass that is not in the pH.
///
/// A sugar dissolving unspeciated is harmless: glucose really does just go
/// into solution, and nothing about the answer is changed by our not
/// having a species for it. An *acid* doing the same thing is not
/// harmless, because whatever pH is published then looks exactly like a pH
/// that accounted for it. A beaker of malic acid reading 7.00 is not a
/// missing feature; it is a wrong answer delivered with a straight face,
/// and the reader most likely to be misled is the one who does not know
/// to go and check which database was routed to.
///
/// This runs outside the solve rather than inside it, because the case
/// that matters most is the one where no solve happens at all: malic acid
/// and water alone give `partition` no speciating solute, so it declines,
/// and a caveat living in the solution-reporting path would never be
/// reached — silence exactly where the claim is most misleading.
///
/// The note fires wherever the acid is present in whatever phase: solid on
/// the bottom of the beaker is still an acid that is going to dissolve.
/// Is there an acid in this vessel that no shipped database can speciate,
/// in water for it to be an acid in? Malic acid in a dry jar has nothing
/// to be wrong about.
pub(super) fn holds_unspeciated_acid(vessel: &Vessel) -> bool {
    let has_water = vessel.contents.iter().any(|portion| {
        portion.species.0 == "water" && portion.phase == Phase::Liquid && portion.moles.0 > TRACE
    });
    has_water
        && derived::UNSPECIATED_ACIDS.iter().any(|(key, _)| {
            vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == *key && portion.moles.0 > TRACE)
        })
}

/// The same argument as `holds_unspeciated_acid`, for the substances that
/// get no aqueous role at all rather than a partial one.
pub(super) fn holds_unspeciated_solute(vessel: &Vessel) -> bool {
    let has_water = vessel.contents.iter().any(|portion| {
        portion.species.0 == "water" && portion.phase == Phase::Liquid && portion.moles.0 > TRACE
    });
    has_water
        && (derived::UNSPECIATED_SOLUTES.iter().any(|(key, _)| {
            vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == *key && portion.moles.0 > TRACE)
        }) || !unmapped_ionic_solutes(vessel).is_empty())
}

/// A soluble ionic feed cannot inherit pure water's pH merely because no
/// database contribution was derived for it. Neutral sugars/alcohols and
/// insoluble objects do not trip this boundary.
pub(super) fn unmapped_ionic_solutes(vessel: &Vessel) -> Vec<&str> {
    vessel
        .contents
        .iter()
        .filter_map(|portion| {
            // H/O analytical coordinates are handled by the aqueous balance,
            // not by element contributions. They are not unsupported solutes.
            if portion.moles.0 <= TRACE
                || species::is_acid_base_basis(&portion.species.0)
                || derived::role(&portion.species.0).is_some()
                || kerotakis_core::displacement::is_elemental_metal(&portion.species.0)
            {
                return None;
            }
            let data = species::lookup(&portion.species)?;
            if portion.phase != Phase::Aqueous && !data.dissolves_without_speciation {
                return None;
            }
            let formula = kerotakis_core::stoich::parse_formula(data.formula).ok()?;
            let ionic = formula.charge != 0.0
                || formula.counts.keys().any(|el| {
                    matches!(
                        el.as_str(),
                        "Li" | "Na"
                            | "K"
                            | "Rb"
                            | "Cs"
                            | "Mg"
                            | "Ca"
                            | "Sr"
                            | "Ba"
                            | "Al"
                            | "Fe"
                            | "Cu"
                            | "Zn"
                            | "Ag"
                            | "Cd"
                            | "Pb"
                            | "Co"
                            | "Ni"
                            | "Mn"
                            | "Cr"
                    )
                });
            ionic.then_some(portion.species.0.as_str())
        })
        .collect()
}

pub(super) fn unspeciated_solute_notes(vessel: &Vessel) -> Vec<Event> {
    if !vessel
        .contents
        .iter()
        .any(|p| p.species.0 == "water" && p.phase == Phase::Liquid && p.moles.0 > TRACE)
    {
        return Vec::new();
    }
    let mut notes: Vec<(&str, &str)> = derived::UNSPECIATED_SOLUTES
        .iter()
        .filter(|(key, _)| {
            vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == *key && portion.moles.0 > TRACE)
        })
        .map(|(key, why)| (*key, *why))
        .collect();
    notes.sort_unstable();
    notes.dedup();
    let mut events: Vec<_> = notes
        .into_iter()
        .map(|(key, why)| {
            let name = kerotakis_core::species::lookup_key(key)
                .map(|d| d.name)
                .unwrap_or(key);
            Event::not_modeled(
                vessel.id,
                // Not in our gift, and not in anybody's — which is the
                // distinction this cause exists to carry.
                kerotakis_core::ops::NotModelledCause::NotInAnyDatabase,
                Phrase::new(
                    "not-modeled.dissolved-and-unspeciated",
                    "{name} is dissolved and unspeciated: {why}",
                    vec![
                        ("name".to_string(), Slot::term("species", name)),
                        (
                            // Keyed by the ROW of `UNSPECIATED_SOLUTES`,
                            // not by its English: the reason is curated
                            // prose with no holes, and a key built out of
                            // its text orphans every translation of it the
                            // moment somebody rewords the row.
                            "why".to_string(),
                            Slot::phrase(Phrase::bare(&format!("unspeciated-solute.{key}"), why)),
                        ),
                    ],
                ),
            )
        })
        .collect();
    let mut unknown = unmapped_ionic_solutes(vessel);
    unknown.sort_unstable();
    unknown.dedup();
    for key in unknown {
        if derived::UNSPECIATED_SOLUTES
            .iter()
            .any(|(known, _)| *known == key)
        {
            continue;
        }
        // An acid-base indicator dye (methyl orange's sulfonate, bromothymol
        // blue's, phenolphthalein's carboxylate) has no aqueous component in
        // any shipped database: PHREEQC has no species for an organic dye
        // anion, and booking its sulfonate as sulfite or sulfate would be
        // formula arithmetic dressed as speciation (see `extract_sulfite`).
        // Its observable — the colour — is carried by the indicator table
        // (`kerotakis_core::indicator`), which reads the acid/base split from
        // the solved pH of the represented components. What is left out is
        // the dye's own ions in the charge balance, ionic strength and
        // conductivity. That is a scoped model limitation, said as one; the
        // dye still counts as unrepresented for every completeness
        // certificate (`holds_unspeciated_solute`), so nothing is claimed
        // complete that is not. Any dye with an indicator row follows this
        // rule; a new indicator is one row there, no code here.
        if kerotakis_core::indicator::lookup(key).is_some() {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.indicator-dye-ions",
                    "{name} is an acid-base indicator: its colour follows the indicator table from this solution's pH, but its own ions are not part of the charge balance, ionic strength or conductivity, which describe the other components",
                    vec![("name".to_string(), Slot::term("species", key))],
                ),
            ));
            continue;
        }
        if kerotakis_core::instrument::curated_partition_k(key).is_some() {
            events.push(Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::ModelBoundary,
                Phrase::new(
                    "not-modeled.colorant-dye-ions",
                    "{name} is a colourant/dye: its colour and paper or column separation follow the curated optical and partition tables, but its own ions are not part of the charge balance, ionic strength or conductivity, which describe the other components",
                    vec![("name".to_string(), Slot::term("species", key))],
                ),
            ));
            continue;
        }
        events.push(Event::not_modeled(
            vessel.id,
            kerotakis_core::ops::NotModelledCause::NotSpeciated,
            Phrase::new(
                "not-modeled.no-component-mapping",
                "{name} is an ionic solute without an aqueous component mapping in this lab. Its ion distribution, acidity, conductivity, and reactions are not included; any solution reading describes only the represented components, not the complete mixture.",
                vec![("name".to_string(), Slot::term("species", key))],
            ),
        ));
    }
    events
}

pub(super) fn unspeciated_acid_notes(vessel: &Vessel) -> Vec<Event> {
    if !holds_unspeciated_acid(vessel) {
        return Vec::new();
    }
    // The KEY is carried through now, not dropped: the curated half of
    // the sentence is keyed by the ROW of `UNSPECIATED_ACIDS` it came
    // from, and the row is the only thing that names it.
    let mut notes: Vec<(&str, &str)> = derived::UNSPECIATED_ACIDS
        .iter()
        .filter(|(key, _)| {
            vessel
                .contents
                .iter()
                .any(|portion| portion.species.0 == *key && portion.moles.0 > TRACE)
        })
        .map(|(key, why)| (*key, *why))
        .collect();
    notes.sort_unstable();
    notes.dedup();
    notes
        .into_iter()
        .map(|(key, why)| {
            Event::not_modeled(
                vessel.id,
                kerotakis_core::ops::NotModelledCause::NotSpeciated,
                Phrase::new(
                    "not-modeled.unspeciated-acidity",
                    "this solution holds an acid whose acidity is not modelled: {why}. \
                     Whatever pH is shown is the pH of everything else in the glass, and \
                     the real solution is more acidic than it says",
                    vec![(
                        "why".to_string(),
                        Slot::phrase(Phrase::bare(&format!("unspeciated-acid.{key}"), why)),
                    )],
                ),
            )
        })
        .collect()
}

/// The buffer a milk vessel is missing, in the recipe's own words.
///
/// Milk's serum minerals are in the recipe — citrate, phosphate, and the
/// diffusible K/Na/Ca/Cl — and they do real work: an unbuffered lactic
/// fermentation of this size would sit near pH 2.6 and with them it reads
/// 3.8. But casein is conserved as unresolved solids, and the recipe is
/// explicit that its buffering is "the larger part of milk's buffer
/// capacity between pH 6.6 and pH 5.0, which is exactly the interval a
/// yoghurt fermentation crosses". So an acidified milk reads LOW, by a
/// knowable amount, and the beaker says so.
///
/// The sentence is QUOTED from the recipe's own `lot_assumptions` rather
/// than written again here. Two copies of a caveat drift, and the one in
/// the recipe is the one a reader can check against its sources.
pub(super) fn milk_buffer_notes(vessel: &Vessel, ph: Option<f64>) -> Vec<Event> {
    // Only where the missing buffer actually bites, and BELOW the pH this
    // recipe's own fresh milk sits at. The recipe names 6.6 to 5.0 as the
    // interval casein's buffering dominates, but its fresh milk reads 6.56
    // — so a 6.6 threshold fires on a glass of ordinary milk that nobody
    // has acidified and that is not being under-read. 6.0 is clear of it
    // and still well inside the interval that matters.
    let Some(ph) = ph.filter(|p| *p < 6.0) else {
        return Vec::new();
    };
    let holds_milk = vessel
        .unresolved_materials
        .iter()
        .any(|portion| portion.recipe_id == "household/whole-milk-surrogate");
    if !holds_milk {
        return Vec::new();
    }
    let Some(recipe) = kerotakis_core::material::lookup("whole_milk", None) else {
        return Vec::new();
    };
    // The first SENTENCE of the assumption, not the paragraph. The whole
    // of it is four hundred words of sourcing that belongs where a reader
    // can go and check it — `explain material` prints it in full — and
    // repeating it on every solve of every milk vessel would bury the
    // number it is a caveat about.
    let Some(sentence) = recipe
        .lot_assumptions
        .iter()
        .find(|a| a.contains("CASEIN'S OWN ACID-BASE BUFFERING IS STILL ABSENT"))
        .and_then(|a| a.split_once(", which").map(|(head, _)| head.to_string()))
    else {
        return Vec::new();
    };
    // HALF a buffer, said as half.
    //
    // The colloidal calcium phosphate landed on 2026-09-18 and casein did
    // not, and this note is the owner's condition on shipping one without
    // the other: a half-corrected buffer that reads as a fully-corrected
    // one is worse than the uncorrected one, because nobody re-checks a
    // number that looks right. It looks right now — with the acid a cited
    // yoghurt carries this beaker reads 4.60 against that yoghurt's
    // measured 4.6, where it read 3.94 before — and the agreement is a
    // coincidence of where the modelled colloid runs out rather than
    // evidence that the buffer is complete. So the sentence says which
    // half is here, which half is not, what the missing half is worth, and
    // where the two swap over.
    vec![Event::not_modeled(
        vessel.id,
        kerotakis_core::ops::NotModelledCause::NoReviewedDatum,
        Phrase::new(
            "not-modeled.milk-casein-buffer-residual",
            "this milk has been acidified to pH {ph}, and only half of its \
             buffer is modelled. Its colloidal calcium phosphate is here and \
             dissolves as the acid arrives; casein's own buffering is not here \
             at all, and that is about a third of milk's buffer capacity. \
             Above pH 5 what is missing costs little; below it the colloid is \
             spent and this beaker has nothing left to resist with, where a \
             real one still has casein — so the number is a lower bound again, \
             and by more than it was. {assumption} (the recipe's full \
             assumption is in `explain material whole_milk`)",
            vec![
                ("ph".to_string(), Slot::number(format!("{ph:.2}"))),
                (
                    // The recipe's own words, keyed by the PLACE they are
                    // quoted from. The sentence lives in the material
                    // registry rather than in this source, so a catalogue
                    // has to be able to reach it by a name that survives
                    // the recipe being reworded — which is what a key
                    // built out of its English would not do.
                    "assumption".to_string(),
                    Slot::phrase(Phrase::bare(
                        "material-assumption.whole_milk-casein",
                        &sentence,
                    )),
                ),
            ],
        ),
    )]
}
