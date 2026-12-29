//! Coupled phase-transition and aqueous-chemistry equilibration loop.

use super::state::*;
use super::*;

// Sum represented material by species and phase. A phase-coupling certificate
// must count redistribution, not merely the net elemental balance.
pub(super) fn phase_inventory_delta(a: &Vessel, b: &Vessel, exclude_water: bool) -> Option<f64> {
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
pub(super) fn phase_ledger_delta(a: &Vessel, b: &Vessel) -> Option<f64> {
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
pub(super) fn certified_phase_residual(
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
pub(super) fn settle_states_first(
    states: &mut StateEquilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    let before = vessel.contents.clone();
    let read = (
        vessel.free_hydroxide,
        vessel.free_proton,
        vessel.bound_heat_j,
    );
    let mut events = states.equilibrate(vessel)?;
    events.extend(remix_beside_ice(vessel, &events));
    if let Some(start) = vessel.step_start.as_mut() {
        start.rebase(&before, &vessel.contents);
        // The hydroxide and acid that crystals took along are not neutralised.
        start.free_hydroxide += vessel.free_hydroxide - read.0;
        start.free_proton += vessel.free_proton - read.1;
        if let (Some(there), Some(was), Some(is)) =
            (start.bound_heat_j.as_mut(), read.2, vessel.bound_heat_j)
        {
            *there += is - was;
        }
    }
    Ok(events)
}

/// Ice in contents above its melting point: it melts before anything
/// dissolves, evaporates or is speciated at that temperature.
pub(super) fn overheated_ice(vessel: &Vessel) -> bool {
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

/// In a concentrated brine a fresh activity can put the liquidus on
/// the other side of the current temperature. Remember how much liquid
/// needed more ice, and how much needed less. Once both are known, keep
/// the next pure ice transfer within half the interval between them.
#[derive(Default)]
struct IceBracket {
    melting: Option<f64>,
    freezing: Option<f64>,
}

impl IceBracket {
    fn limit(&mut self, liquid: f64, trial: &mut Vessel, events: &mut [Event]) {
        let [Event::StateChanged {
            species,
            from,
            to,
            moles: Some(moles),
            ..
        }] = events
        else {
            *self = Self::default();
            return;
        };
        let k = trial.temperature.0;
        if species.0 != SOLVENT
            || k >= crate::states::BRINE_MODEL_MIN_K
            || phase_water_moles(trial, Phase::Solid) <= 0.0
            || !crate::hmix::is_only_ions(trial)
        {
            *self = Self::default();
            return;
        }
        let Some(fusion) = crate::cryohydrate::floor_k(trial)
            .and_then(|floor| crate::water_fusion::enthalpy_down_to(k, floor))
        else {
            *self = Self::default();
            return;
        };
        let freeze = match (*from, *to) {
            (Phase::Liquid, Phase::Solid) => true,
            (Phase::Solid, Phase::Liquid) => false,
            _ => {
                *self = Self::default();
                return;
            }
        };
        if freeze {
            self.freezing = Some(liquid);
        } else {
            self.melting = Some(liquid);
        }
        let (Some(lo), Some(hi)) = (self.melting, self.freezing) else {
            return;
        };
        let half = 0.5 * (hi - lo);
        if half <= 0.0 || moles.0 <= half {
            return;
        }
        // Undo the overshoot at the trial temperature, including its
        // latent heat. The next pass speciates the actual liquid left.
        let back = trial.withdraw_phase(species, Moles(moles.0 - half), *to);
        trial.deposit(species.clone(), back, *from);
        moles.0 -= back.0;
        let heat = back.0 * fusion;
        trial.temperature = Kelvin(trial.temperature_after(if freeze { -heat } else { heat }));
    }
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
    let mut ice = IceBracket::default();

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

    // A brine whose ice and crystals are settled together, by one model that
    // holds in the cold.
    if crate::cold_brine::owns(vessel) {
        events.extend(crate::cold_brine::settle(vessel));
        if crate::cold_brine::owns(vessel) {
            return Ok(events);
        }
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
        // The passes can lead into the cold, and out of it.
        if crate::cold_brine::owns(vessel) {
            events.extend(crate::cold_brine::settle(vessel));
            if crate::cold_brine::owns(vessel) {
                return Ok(events);
            }
        }
        let mut made_room = false;
        if chemistry.applies(vessel) {
            let checkpoint = vessel.clone();
            match without_what_cannot_stay_dissolved(chemistry, vessel) {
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
                    if boiled_and_answered(chemistry, vessel, &mut events)? {
                        return Ok(events);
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
        let hot = superheated_open_water_boils_at(vessel).map(|_| vessel.clone());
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
            // Check the full proposal above. Only shorten a transfer
            // that will be followed by a fresh chemistry pass.
            if trusted_aqueous && pass + 1 < MAX_PASSES {
                ice.limit(liquid_before, vessel, &mut phase_events);
            }
            previous_fresh = fresh;
        }
        let boiled = phase_events.iter().any(boils_away);
        if boiled {
            let mut boiled_down = Vec::new();
            settle_after_boiling(chemistry, vessel, phase_events, &events, &mut boiled_down)?;
            if let Some(hot) = hot {
                boil_less(chemistry, &hot, vessel, &events, &mut boiled_down)?;
            }
            events.append(&mut boiled_down);
            return Ok(events);
        }
        events.append(&mut phase_events);
        if !transferred_water {
            ice = IceBracket::default();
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
pub(super) const AT_THE_BOIL_K: f64 = 0.05;

/// Rounds in which what has boiled down settles.
const BOILING_ROUNDS: usize = 8;

/// What is left once water has boiled away is another solution: stronger,
/// without its gases, and perhaps with more salt than it can hold. Its
/// chemistry is asked again, crystals come out by whichever route owns them,
/// and as a solution that has lost its salt boils lower, some more water goes.
/// The steam has the last word, so that nothing is left above its boiling point.
///
/// A solution no engine answers for at the boil stays as the steam left it,
/// and the honesty pass says so. `steam` is what the boil said, `earlier` what
/// was said before it.
fn settle_after_boiling(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
    steam: Vec<Event>,
    earlier: &[Event],
    events: &mut Vec<Event>,
) -> Result<(), SolveError> {
    let is_doubt = |event: &Event| matches!(event, Event::NotYetModeled { .. });
    let mut doubts: Vec<Event> = steam.iter().filter(|e| is_doubt(e)).cloned().collect();
    events.extend(steam);
    for _ in 0..BOILING_ROUNDS {
        if !(liquid_solvent_moles(vessel) > crate::OBSERVABLE_MOLES && chemistry.applies(vessel)) {
            break;
        }
        let as_boiled = vessel.clone();
        heat_is_charged(vessel);
        let Ok(more) = without_what_cannot_stay_dissolved(chemistry, vessel) else {
            *vessel = as_boiled;
            break;
        };
        for event in more {
            // The bench announces the temperature the step ends at.
            let passing = matches!(event, Event::TemperatureChanged { .. });
            let said = matches!(event, Event::NotYetModeled { .. })
                && (events.contains(&event) || earlier.contains(&event));
            if !(passing || said) {
                events.push(event);
            }
        }
        let above = vessel.temperature.0 - vessel_transitions(vessel).0.boiling_k;
        if above.is_nan() || above <= AT_THE_BOIL_K {
            break;
        }
        let steam = StateEquilibrator.equilibrate(vessel)?;
        if !steam.iter().any(boils_away) {
            break;
        }
        // Each boil doubts the solution it leaves, and the last one stands.
        events.retain(|event| !doubts.contains(event));
        doubts = steam.iter().filter(|e| is_doubt(e)).cloned().collect();
        events.extend(steam);
    }
    // A doubt about how hot it boils is no doubt any more once the crystals
    // are out and what is left was measured.
    if vessel.solution.is_some() && vessel_transitions(vessel).0.boiling_within_range() {
        events.retain(|event| !doubts.contains(event));
    }
    Ok(())
}

/// A solution far above its boiling point is a question no engine need answer:
/// the boil comes first, and what it leaves is asked for. Whether that found an
/// answer; without one the vessel is as it was.
fn boiled_and_answered(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
    events: &mut Vec<Event>,
) -> Result<bool, SolveError> {
    if independent_water_phase_inventory(vessel) || !superheated_liquid_water(vessel) {
        return Ok(false);
    }
    let hot = vessel.clone();
    let steam = StateEquilibrator.equilibrate(vessel)?;
    let mut said = Vec::new();
    if steam.iter().any(boils_away) {
        settle_after_boiling(chemistry, vessel, steam, events, &mut said)?;
        // With the water gone there is nothing left to ask.
        if vessel.solution.is_some() || liquid_solvent_moles(vessel) <= crate::OBSERVABLE_MOLES {
            boil_less(chemistry, &hot, vessel, events, &mut said)?;
            events.append(&mut said);
            return Ok(true);
        }
    }
    *vessel = hot;
    Ok(false)
}

/// Ask the chemistry, and where it has no answer, ask it again for what is
/// left once the salt that the water cannot hold is out.
///
/// The last heat of a boil can take nearly all the water at once and leave a
/// solution many times as strong as there can be. The measured curves say what
/// of it is crystal by then. The crystals give back their heat of solution.
fn without_what_cannot_stay_dissolved(
    chemistry: &mut dyn Equilibrator,
    vessel: &mut Vessel,
) -> Result<Vec<Event>, SolveError> {
    let asked = vessel.clone();
    let refused = match chemistry.equilibrate(vessel) {
        Ok(events) => return Ok(events),
        Err(refused) => refused,
    };
    *vessel = asked;
    let crystals = crate::solubility::crystallise_by_the_curves(vessel);
    if crystals.is_empty() {
        return Err(refused);
    }
    let joules: f64 = crystals
        .iter()
        .map(|out| {
            let kj = crate::crystallisation::dissolution_enthalpy_kj(&out.solid.0);
            out.moles.0 * kj.unwrap_or(0.0) * 1000.0
        })
        .sum();
    vessel.temperature = Kelvin(vessel.temperature_after(joules));
    heat_is_charged(vessel);
    let mut events: Vec<Event> = crystals
        .into_iter()
        .map(|out| out.event(vessel.id))
        .collect();
    events.extend(chemistry.equilibrate(vessel).map_err(|_| refused)?);
    Ok(events)
}

/// How far below its boiling point a solution stands that has just boiled, J.
/// Where the last of the water has gone, into the crystals perhaps, it is the
/// one it `began` to boil at.
fn short_of_the_boil_j(vessel: &Vessel, began: f64) -> f64 {
    let boiling = if liquid_solvent_moles(vessel) <= crate::OBSERVABLE_MOLES {
        began
    } else {
        vessel_transitions(vessel).0.boiling_k
    };
    if !boiling.is_finite() || vessel.temperature.0 >= boiling - AT_THE_BOIL_K {
        return 0.0;
    }
    vessel.energy_between(vessel.temperature.0, boiling)
}

/// The boil spends the heat above the boiling point on steam. What then comes
/// out of the solution, or leaves it, can want heat as well, and the vessel
/// ends colder than it boils: too much of the heat went into the steam. So a
/// part of it is held back from the boil, just as much as the rest of the step
/// goes on to need, and both are paid. `hot` is the vessel before the boil.
/// A closed vessel keeps its steam and the heat in it.
fn boil_less(
    chemistry: &mut dyn Equilibrator,
    hot: &Vessel,
    vessel: &mut Vessel,
    earlier: &[Event],
    events: &mut Vec<Event>,
) -> Result<(), SolveError> {
    const ROUNDS: usize = 8;
    /// As near to the boiling point as this it is not looked for, K: every
    /// round asks the chemistry again.
    const NEAR_K: f64 = 0.5;
    let boiling = vessel_transitions(hot).0.boiling_k;
    let short = short_of_the_boil_j(vessel, boiling);
    if short <= NEAR_K * vessel.heat_capacity() {
        return Ok(());
    }
    let most = hot.energy_between(boiling, hot.temperature.0);
    if !(most.is_finite() && most > 0.0) {
        return Ok(());
    }
    // With nothing held back `short` is missing; with all of it there is no
    // steam, and what is held back is over.
    let (mut low, mut high) = ((0.0, short), (most, -most));
    for _ in 0..ROUNDS {
        // A secant step, kept off the ends.
        let share = (low.1 / (low.1 - high.1)).clamp(0.1, 0.9);
        let held_back = low.0 + share * (high.0 - low.0);
        let mut trial = hot.clone();
        trial.temperature = Kelvin(hot.temperature_after(-held_back));
        let mut said = Vec::new();
        let steam = StateEquilibrator.equilibrate(&mut trial)?;
        settle_after_boiling(chemistry, &mut trial, steam, earlier, &mut said)?;
        let missing = short_of_the_boil_j(&trial, boiling) - held_back;
        let close = missing.abs() <= NEAR_K * trial.heat_capacity();
        if missing > 0.0 {
            low = (held_back, missing);
        } else {
            high = (held_back, missing);
        }
        if close || missing <= 0.0 {
            trial.temperature = Kelvin(trial.temperature_after(held_back));
            *vessel = trial;
            *events = said;
        }
        if close {
            break;
        }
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
    fn settles_ice(&self) -> bool {
        true
    }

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
