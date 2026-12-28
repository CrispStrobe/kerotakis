//! Network integration, thermally coupled stepping, and heterogeneous rate models.

use super::*;

/// How far each reaction has run, in mol/L of "extent".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub steps: usize,
}

/// Advance this vessel's chemistry by `seconds` with adaptive implicit BDF.
///
/// The fallible API is intentional: non-convergence is a simulation error,
/// not evidence that no chemistry happened. The bench propagates it to CLI
/// and GUI clients instead of silently accepting a partial trajectory.
pub fn advance_network<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
) -> Result<Vec<(&'a KineticReaction<'a>, Moles)>, IntegrationError> {
    advance_network_with_options(vessel, seconds, network, IntegrationOptions::default())
        .map(|report| report.extents)
}

/// Commit all reaction extents as one state delta.
///
/// Rates are evaluated from one state, so their changes must be committed as
/// one state transition too. Applying reactions one by one lets an earlier
/// entry's product feed a later entry inside a nominally simultaneous step,
/// making results depend on registry order. Aggregation also gives one place
/// to scale an unexpectedly aggressive midpoint step before any reactant can
/// become negative.
/// Commit a vector of reaction extents to the vessel.
///
/// `intermediates` are the species the network both makes and consumes
/// (see `kinetics_integrator::intermediate_keys`). A REAGENT that the
/// extents would drive negative bounds the whole vector: the solver has
/// asked for more than the inventory holds, and every coupled extent is
/// scaled back together so conservation stays structural. An INTERMEDIATE
/// is different. Its net change is the small difference of two large
/// extents — a radical made and eaten a million times over — and a
/// reconstructed amount of −1e-8 mol at the end of an interval is the
/// solver's tolerance showing, not an over-draft. Letting it bound the
/// fraction rescaled a millimole hydrogen burn by a fifth to protect a
/// nanomole of atomic oxygen from going negative. Intermediates are
/// therefore clamped per species: what is there is withdrawn, the
/// tolerance-sized remainder is not, and the fuel burns as far as the
/// solver said it did.
pub(super) fn apply_coupled_extents<'a>(
    vessel: &mut Vessel,
    reactions: &[KineticReaction<'a>],
    extents: &[f64],
    deltas: &mut Vec<(&'a str, Phase, f64)>,
    intermediates: &std::collections::BTreeSet<(&'a str, Phase)>,
) -> f64 {
    let proton_before = phase_moles(vessel, PROTON, Phase::Aqueous);
    deltas.clear();
    // Oxygen drawn by rows the room supplies: booked gas goes first, the rest
    // comes through the open mouth and so never limits the step.
    let mut room_oxygen = 0.0;
    for (reaction, extent) in reactions.iter().zip(extents) {
        let from_room = room_supplies(vessel, reaction);
        for term in reaction.stoichiometry {
            let change = term.coefficient * extent;
            if from_room && change < 0.0 && is_oxygen_gas(term.species, term.phase) {
                room_oxygen -= change;
                continue;
            }
            if let Some((_, _, total)) = deltas
                .iter_mut()
                .find(|(species, phase, _)| *species == term.species && *phase == term.phase)
            {
                *total += change;
            } else {
                deltas.push((term.species, term.phase, change));
            }
        }
    }

    let accepted_fraction = deltas
        .iter()
        .filter(|(species, phase, change)| {
            *change < 0.0 && !intermediates.contains(&(*species, *phase))
        })
        .fold(1.0f64, |fraction, (species, phase, change)| {
            let available = phase_moles(vessel, species, *phase);
            fraction.min((available / -change).clamp(0.0, 1.0))
        });

    // Withdraw first, then deposit. Because changes have been aggregated by
    // species and phase, neither loop can observe an intermediate produced by
    // another reaction in this same substep.
    for &(species, phase, change) in deltas.iter() {
        let accepted = change * accepted_fraction;
        if accepted < 0.0 {
            withdraw_phase(vessel, species, phase, -accepted);
        }
    }
    if room_oxygen > 0.0 {
        withdraw_phase(vessel, "O2", Phase::Gas, room_oxygen * accepted_fraction);
    }
    for &(species, phase, change) in deltas.iter() {
        let accepted = change * accepted_fraction;
        if accepted > 0.0 {
            vessel.deposit(SpeciesId::new(species), Moles(accepted), phase);
        }
    }
    vessel.solute_charge = crate::displacement::solute_charge(vessel);
    let proton_after = phase_moles(vessel, PROTON, Phase::Aqueous);
    if proton_before > 0.0 && proton_before != proton_after {
        if proton_after <= 0.0 {
            // A completely spent analytical reservoir cannot retain its old
            // measured acid activity. Neither pH infinity nor an invented
            // neutral pH follows from that inventory boundary: water and
            // the products must be re-equilibrated by the aqueous owner.
            vessel.free_proton = 0.0;
            vessel.solution = None;
        } else {
            let fraction = proton_after / proton_before;
            vessel.free_proton *= fraction;
            if let Some(solution) = vessel.solution.as_mut() {
                // Preserve the local frozen-coefficient approximation between
                // successive kinetic intervals. The ordinary equilibrium owner
                // subsequently replaces this provisional acid state.
                solution.ph -= fraction.log10();
                for entry in &mut solution.species {
                    if entry.name == PROTON {
                        entry.activity *= fraction;
                        entry.molality *= fraction;
                    }
                }
            }
        }
    }
    vessel.refresh_pressure();
    accepted_fraction
}

pub(super) fn withdraw_phase(vessel: &mut Vessel, species: &str, phase: Phase, moles: f64) -> f64 {
    let mut remaining = moles;
    for portion in &mut vessel.contents {
        if portion.species.0 == species && portion.phase == phase && remaining > 0.0 {
            let take = portion.moles.0.min(remaining);
            portion.moles.0 -= take;
            remaining -= take;
        }
    }
    vessel.contents.retain(|portion| portion.moles.0 > 1e-15);
    moles - remaining
}

/// Advance the built-in curated network. This is the stable bench-facing API.
pub fn advance(
    vessel: &mut Vessel,
    seconds: f64,
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    advance_network(vessel, seconds, &NETWORK)
}

/// Advance the curated network while timed apparatus supplies mechanical
/// conditions such as a stirrer's computed bar-tip speed.
pub fn advance_with_context(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    advance_with_context_excluding(vessel, seconds, context, &[])
}

/// Advance curated kinetics while another engine has exclusive ownership of
/// named reactions. Exclusion happens before the coupled network is assembled,
/// so an electrochemical reaction cannot be integrated once here and once by
/// its electrode clock during the same interval.
pub fn advance_with_context_excluding(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
    excluded_reaction_ids: &[String],
) -> Result<Vec<(&'static KineticReaction<'static>, Moles)>, IntegrationError> {
    let override_reactions = overridden_reactions();
    if override_reactions.is_some() || !excluded_reaction_ids.is_empty() {
        let source = override_reactions.as_deref().unwrap_or(REGISTRY);
        let reactions: Vec<_> = source
            .iter()
            .filter(|reaction| {
                !excluded_reaction_ids
                    .iter()
                    .any(|excluded| excluded == reaction.id)
            })
            .copied()
            .collect();
        let network = ReactionNetwork {
            id: NETWORK.id,
            reactions: &reactions,
        };
        let report = advance_network_with_context_and_options(
            vessel,
            seconds,
            &network,
            IntegrationOptions::default(),
            context,
        )?;
        return Ok(report
            .extents
            .into_iter()
            .map(|(reaction, amount)| {
                (
                    lookup(reaction.id).expect("override resolved against registry"),
                    amount,
                )
            })
            .collect());
    }
    advance_network_with_context_and_options(
        vessel,
        seconds,
        &NETWORK,
        IntegrationOptions::default(),
        context,
    )
    .map(|report| report.extents)
}

/// Options for a thermally coupled batch-reactor integration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThermalIntegrationOptions {
    pub integration: IntegrationOptions,
    /// Reaction enthalpy, J per mole of reaction extent, signed products minus
    /// reactants (negative = exothermic). One entry per network reaction.
    pub reaction_enthalpies_j_per_mol: Vec<f64>,
    /// Mechanical context supplied to the kinetic interval.
    pub context: KineticContext,
    /// Heat conductance to the room, W/K; zero keeps all heat in the vessel.
    pub room_w_per_k: f64,
    /// Let open water boil on the way instead of warming past its boiling point.
    pub water_boils: bool,
    /// Hand the vessel back early, for a caller that settles it in between.
    pub stop: StopAt,
}

/// What each curated reaction advanced by.
pub type CuratedExtents = Vec<(&'static KineticReaction<'static>, Moles)>;

/// Heat exchange with the room that a kinetic solve has already booked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomHeat {
    /// How much of the interval it covers.
    pub seconds: f64,
    /// Heat the room took, J; negative when it gave.
    pub joules: f64,
    /// The temperature the contents were left at, K.
    pub left_at_k: f64,
    /// Where they began, K, if nothing boiled, melted or froze on the way.
    pub began_k: Option<f64>,
}

/// Result of a thermally coupled batch integration.
#[derive(Debug)]
pub struct ThermalIntegrationReport<'a> {
    pub extents: Vec<(&'a KineticReaction<'a>, Moles)>,
    pub statistics: IntegrationStatistics,
    pub final_temperature_k: f64,
    /// Lowest and highest temperature on the way, K.
    pub temperature_range_k: (f64, f64),
    /// Seconds for which heat exchange with the room is already booked.
    pub room_seconds: f64,
    /// Heat the room took in those seconds, J.
    pub room_joules: f64,
    /// Seconds solved; the rest had no reaction left, unless it stopped.
    pub elapsed: f64,
    /// It handed back at one of the [`StopAt`] marks.
    pub stopped: bool,
}

/// Integrate a reaction network whose own heat changes the temperature its
/// rates depend on.
///
/// The temperature follows from the reaction heat released so far and, with
/// `room_w_per_k`, the heat the room has taken by then. The implicit solver evaluates every rate at that
/// temperature, which makes this one simultaneous solve under the solver's
/// own error control. There is no thermal substep to choose.
///
/// Within one solve the heat capacity is that of the contents it started
/// with; it is refreshed whenever a reagent runs out and the solve restarts.
/// Phase changes on the way are not part of it: see
/// [`advance_with_context_thermally_coupled_excluding`].
pub fn advance_network_thermally_coupled<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    options: &ThermalIntegrationOptions,
    events: &mut Vec<crate::ops::Event>,
) -> Result<ThermalIntegrationReport<'a>, IntegrationError> {
    let enthalpies = &options.reaction_enthalpies_j_per_mol;
    if enthalpies.len() != network.reactions.len() {
        return Err(IntegrationError::InvalidOption {
            name: "reaction_enthalpies_j_per_mol length",
            value: enthalpies.len() as f64,
        });
    }
    if enthalpies.iter().any(|h| !h.is_finite()) {
        return Err(IntegrationError::InvalidOption {
            name: "reaction_enthalpies_j_per_mol",
            value: f64::NAN,
        });
    }
    let started_at = vessel.temperature;
    let report = integrator::advance_network_with_heats(
        vessel,
        seconds,
        network,
        options.integration,
        options.context,
        enthalpies,
        options.room_w_per_k,
        options.water_boils,
        options.stop,
    )?;
    tell_temperature(
        vessel,
        started_at,
        report.temperature_range_k,
        report.room_seconds > 0.0,
        events,
    );
    if let Some((moles, boiling_k)) = report.steam {
        let raised = boiling_k - crate::states::WATER_BOILING_K;
        crate::solve::book_open_steam(vessel, Moles(moles), boiling_k, raised, events);
    }
    Ok(ThermalIntegrationReport {
        extents: report.extents,
        statistics: report.statistics,
        final_temperature_k: vessel.temperature.0,
        temperature_range_k: report.temperature_range_k,
        room_seconds: report.room_seconds,
        room_joules: report.room_joules,
        elapsed: report.elapsed,
        stopped: report.stopped,
    })
}

/// A beaker that warmed and cooled again within the interval says both.
pub(super) fn tell_temperature(
    vessel: &Vessel,
    started_at: crate::units::Kelvin,
    (low, high): (f64, f64),
    with_room: bool,
    events: &mut Vec<crate::ops::Event>,
) {
    let ends = (started_at.0, vessel.temperature.0);
    // The solver's temperature uses a mean heat capacity, the committed one the
    // exact integral; a smaller excursion than this may be that difference.
    const TURN_K: f64 = 0.1;
    let turn = if !with_room {
        None
    } else if high > ends.0.max(ends.1) + TURN_K {
        Some(high)
    } else if low < ends.0.min(ends.1) - TURN_K {
        Some(low)
    } else {
        None
    };
    let mut from = started_at;
    for to in turn
        .map(crate::units::Kelvin)
        .into_iter()
        .chain([vessel.temperature])
    {
        if (to.0 - from.0).abs() > 1e-9 {
            events.push(crate::ops::Event::TemperatureChanged {
                vessel: vessel.id,
                from,
                to,
            });
        }
        from = to;
    }
}

/// Thermally coupled variant of `advance_with_context_excluding`, used by
/// the clock `wait` path so reaction heat feeds back into rates during the
/// interval. Reactions without a `reaction_heat::KINETIC_HEATS` row carry
/// zero explicit heat here; their existing post-integration narration still
/// reports an unpriced heat boundary where applicable.
///
/// The room takes heat inside the same solve, and open water boils in it. If
/// the vessel passes any other melting or boiling point on the way, or could
/// break its glass, the interval is solved again in pieces, with the phases
/// settled after each ([`walk_through_transitions`]). A cold vessel that the room
/// itself brings to a transition (melting ice, dry ice) is the ambient clock's:
/// then the solve runs without the room. The second value returned is what the
/// room has already taken, if it took part.
pub fn advance_with_context_thermally_coupled_excluding(
    vessel: &mut Vessel,
    seconds: f64,
    context: KineticContext,
    excluded_reaction_ids: &[String],
    events: &mut Vec<crate::ops::Event>,
) -> Result<(CuratedExtents, Option<RoomHeat>), IntegrationError> {
    let override_reactions = overridden_reactions();
    let owned: Vec<KineticReaction<'static>>;
    let network = if override_reactions.is_some() || !excluded_reaction_ids.is_empty() {
        let source = override_reactions.as_deref().unwrap_or(REGISTRY);
        owned = source
            .iter()
            .filter(|r| !excluded_reaction_ids.iter().any(|id| id == r.id))
            .copied()
            .collect();
        ReactionNetwork {
            id: NETWORK.id,
            reactions: &owned,
        }
    } else {
        NETWORK
    };
    let adiabatic = matches!(vessel.thermal_mode, crate::vessel::ThermalMode::Adiabatic);
    let enthalpies: Vec<f64> = network
        .reactions
        .iter()
        .map(|r| {
            if adiabatic {
                -crate::reaction_heat::kinetic_heat_released_j(r, 1.0).unwrap_or(0.0)
            } else {
                0.0
            }
        })
        .collect();
    let room = crate::clock::ROOM_TEMPERATURE.0;
    let start = vessel.temperature.0;
    let passes = crate::clock::crosses_another_transition(vessel, start, room);
    let cold = start < room && passes;
    let room_w_per_k = if adiabatic && vessel.heat_capacity() > 0.0 && !cold {
        crate::clock::ambient_conductance_w_per_k(&vessel.label)
    } else {
        0.0
    };
    let mut options = ThermalIntegrationOptions {
        reaction_enthalpies_j_per_mol: enthalpies,
        context,
        integration: IntegrationOptions::default(),
        room_w_per_k,
        water_boils: adiabatic,
        stop: StopAt::default(),
    };
    let mut trial = vessel.clone();
    let mut told = Vec::new();
    let mut report =
        advance_network_thermally_coupled(&mut trial, seconds, &network, &options, &mut told)?;
    let (low, high) = report.temperature_range_k;
    let passed = crate::clock::crosses_another_transition(vessel, low, high)
        || crate::clock::crosses_another_transition(&trial, low, high);
    let over_pressure = trial.is_sealed()
        && trial.sealed_pressure_at(high).max(trial.pressure.0) > crate::senses::GLASS_BURST_PA;
    if adiabatic && !cold && (passes || passed || over_pressure) {
        return walk_through_transitions(vessel, seconds, &network, options, events);
    }
    if passed {
        options.room_w_per_k = 0.0;
        options.water_boils = false;
        trial = vessel.clone();
        told.clear();
        report =
            advance_network_thermally_coupled(&mut trial, seconds, &network, &options, &mut told)?;
    }
    *vessel = trial;
    events.append(&mut told);
    let booked = (report.room_seconds > 0.0).then_some(RoomHeat {
        seconds: report.room_seconds,
        joules: report.room_joules,
        left_at_k: vessel.temperature.0,
        began_k: (!passed && high < crate::states::WATER_BOILING_K).then_some(start),
    });
    let extents = report
        .extents
        .into_iter()
        .map(|(reaction, amount)| {
            (
                lookup(reaction.id).expect("kinetic reaction resolved against registry"),
                amount,
            )
        })
        .collect();
    Ok((extents, booked))
}

/// The contents change by this much between two settlings of their phases, K, or
/// by [`PIECE_SHARE`] of their distance from the room where that is more.
pub(super) const PIECE_K: f64 = 4.0;
pub(super) const PIECE_SHARE: f64 = 0.02;
pub(super) const MAX_PIECES: usize = 20_000;

/// Solve an interval in which the contents boil, melt or strain their glass.
///
/// The rate solver knows no latent heat but that of open water. It hands the
/// vessel back after each small change of temperature; the phase engines take
/// what boils, melts or condenses, the glass breaks if the pressure is over its
/// rating, and the solve goes on from there. Heat, steam and pressure are then
/// those of the moment, not of the end of the wait.
pub(super) fn walk_through_transitions(
    vessel: &mut Vessel,
    seconds: f64,
    network: &ReactionNetwork<'_>,
    mut options: ThermalIntegrationOptions,
    events: &mut Vec<crate::ops::Event>,
) -> Result<(CuratedExtents, Option<RoomHeat>), IntegrationError> {
    let room = crate::clock::ROOM_TEMPERATURE.0;
    let started_at = vessel.temperature;
    let mut range = (started_at.0, started_at.0);
    let mut totals = vec![0.0; network.reactions.len()];
    let mut told = Vec::new();
    let mut left = seconds;
    let mut joules = 0.0;
    for _ in 0..MAX_PIECES {
        options.stop = StopAt {
            change_k: Some(PIECE_K.max(PIECE_SHARE * (vessel.temperature.0 - room).abs())),
            pressure_pa: vessel.is_sealed().then_some(crate::senses::GLASS_BURST_PA),
        };
        let report = advance_network_thermally_coupled(vessel, left, network, &options, &mut told)?;
        for (reaction, extent) in &report.extents {
            if let Some(index) = network
                .reactions
                .iter()
                .position(|own| std::ptr::eq(own, *reaction))
            {
                totals[index] += extent.0;
            }
        }
        left -= report.elapsed;
        joules += report.room_joules;
        vessel.refresh_pressure();
        crate::clock::settle_phases(vessel, &mut told);
        vessel.refresh_pressure();
        range = (
            range.0.min(vessel.temperature.0),
            range.1.max(vessel.temperature.0),
        );
        if crate::gas_boundary::vent_if_burst(vessel, &mut told) {
            told.extend(crate::solve::flash_after_burst(vessel));
            vessel.refresh_pressure();
        }
        if !report.stopped || left <= seconds * f64::EPSILON {
            break;
        }
    }
    tell_temperature(vessel, started_at, range, true, events);
    crate::clock::coalesce_substep_events(told, events);
    let extents = network
        .reactions
        .iter()
        .zip(totals)
        .filter(|(_, extent)| extent.abs() > 0.0)
        .map(|(reaction, extent)| {
            (
                lookup(reaction.id).expect("kinetic reaction resolved against registry"),
                Moles(extent),
            )
        })
        .collect();
    let booked = (options.room_w_per_k > 0.0 && left < seconds).then_some(RoomHeat {
        seconds: seconds - left,
        joules,
        left_at_k: vessel.temperature.0,
        began_k: None,
    });
    Ok((extents, booked))
}

// ──────────────────────────────────────────────────────────────────────
// KIN-006: Operator-split kinetics-equilibrium coupling
// ──────────────────────────────────────────────────────────────────────

/// Statistics from a coupled kinetics-equilibrium integration.
#[derive(Debug, Clone, Default)]
pub struct CoupledStatistics {
    pub kinetics: IntegrationStatistics,
    pub sub_steps: usize,
    pub equilibrations: usize,
    pub step_reductions: usize,
}

/// Result of a coupled kinetics-equilibrium integration.
#[derive(Debug)]
pub struct CoupledReport<'a> {
    pub extents: Vec<(&'a KineticReaction<'a>, Moles)>,
    pub statistics: CoupledStatistics,
}

/// Advance a reaction network with operator-split kinetics-equilibrium coupling.
///
/// Instead of integrating the full duration and equilibrating once, this
/// function sub-steps: advance kinetics for a bounded interval, re-equilibrate
/// fast processes, measure the splitting error, and adaptively reduce the
/// sub-step if the error is too large.
///
/// The splitting error is estimated by comparing the state after one full
/// sub-step to the state after two half-steps (Richardson extrapolation).
/// When the error exceeds `splitting_tolerance`, the sub-step is halved.
///
/// `equilibrate` is called after each kinetic sub-step to re-settle fast
/// equilibria (speciation, acid-base, phase changes).
pub fn advance_coupled<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    equilibrate: &mut dyn FnMut(&mut Vessel),
    options: IntegrationOptions,
    splitting_tolerance: f64,
) -> Result<CoupledReport<'a>, IntegrationError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(IntegrationError::InvalidDuration(seconds));
    }
    if seconds == 0.0 || network.reactions.is_empty() {
        return Ok(CoupledReport {
            extents: Vec::new(),
            statistics: CoupledStatistics::default(),
        });
    }

    let n = network.reactions.len();
    let mut elapsed = 0.0;
    let mut totals = vec![0.0; n];
    let mut statistics = CoupledStatistics::default();

    // Initial sub-step size: start with the full remaining time, capped
    // at a maximum that prevents runaway for very long waits.
    let mut dt = seconds.min(1.0); // Start with at most 1 second

    const MIN_DT: f64 = 1e-12;
    const MAX_HALVINGS: usize = 40;

    while elapsed < seconds - seconds.max(1.0) * f64::EPSILON {
        let remaining = seconds - elapsed;
        dt = dt.min(remaining);
        if dt < MIN_DT {
            break;
        }

        // ── Richardson error estimate ───────────────────────────────
        // Compare one full step of dt to two half-steps of dt/2.
        // The difference estimates the leading-order splitting error.
        let snapshot = vessel.clone();

        // Path A: one full step
        let report_full = advance_network_with_options(vessel, dt, network, options)?;
        equilibrate(vessel);
        let state_full: Vec<f64> = vessel.contents.iter().map(|p| p.moles.0).collect();

        // Path B: two half-steps (from the snapshot)
        let mut vessel_half = snapshot.clone();
        let report_h1 = advance_network_with_options(&mut vessel_half, dt / 2.0, network, options)?;
        equilibrate(&mut vessel_half);
        let report_h2 = advance_network_with_options(&mut vessel_half, dt / 2.0, network, options)?;
        equilibrate(&mut vessel_half);
        let state_half: Vec<f64> = vessel_half.contents.iter().map(|p| p.moles.0).collect();

        // Measure splitting error (max absolute difference in moles)
        let error = state_full
            .iter()
            .zip(state_half.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);

        // Accumulate statistics from the full step
        statistics.kinetics.accepted_steps += report_full.statistics.accepted_steps;
        statistics.kinetics.rejected_steps += report_full.statistics.rejected_steps;
        statistics.kinetics.depletion_events += report_full.statistics.depletion_events;

        if error > splitting_tolerance && dt > MIN_DT {
            // Error too large — roll back to snapshot, halve step
            *vessel = snapshot;
            dt /= 2.0;
            statistics.step_reductions += 1;
            if statistics.step_reductions > MAX_HALVINGS {
                // Give up reducing — accept the current step size
                dt = dt.max(MIN_DT);
            }
            continue;
        }

        // Accept the more accurate half-step result
        *vessel = vessel_half;
        statistics.sub_steps += 1;
        statistics.equilibrations += 2; // two half-step equilibrations

        // Accumulate half-step kinetics statistics
        statistics.kinetics.accepted_steps +=
            report_h1.statistics.accepted_steps + report_h2.statistics.accepted_steps;

        // Accumulate extents from the half-step reports
        for (reaction, moles) in report_h1.extents.iter().chain(report_h2.extents.iter()) {
            if let Some(idx) = network
                .reactions
                .iter()
                .position(|r| std::ptr::eq(r, *reaction))
            {
                totals[idx] += moles.0;
            }
        }

        elapsed += dt;

        // If error is very small, try growing the step
        if error < splitting_tolerance * 0.1 && dt < remaining {
            dt = (dt * 2.0).min(remaining - elapsed).min(seconds);
        }
    }

    let extents = network
        .reactions
        .iter()
        .zip(totals)
        .filter(|(_, extent)| extent.abs() > 0.0)
        .map(|(reaction, extent)| (reaction, Moles(extent)))
        .collect();

    Ok(CoupledReport {
        extents,
        statistics,
    })
}

/// Advance the curated network with kinetics-equilibrium coupling.
pub fn advance_coupled_default(
    vessel: &mut Vessel,
    seconds: f64,
    equilibrate: &mut dyn FnMut(&mut Vessel),
) -> Result<CoupledReport<'static>, IntegrationError> {
    advance_coupled(
        vessel,
        seconds,
        &NETWORK,
        equilibrate,
        IntegrationOptions::default(),
        1e-8, // default splitting tolerance in moles
    )
}

// ── KIN-011: Heterogeneous-rate inputs ─────────────────────────────

/// Surface-area model for heterogeneous kinetics. The rate of a
/// solid-liquid or solid-gas reaction scales with available surface,
/// not just with the amount of solid present.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum SurfaceAreaModel {
    /// Constant surface area (e.g. a polished electrode or a packed bed).
    Constant { area_m2: f64 },
    /// Shrinking sphere: area decreases as the solid dissolves.
    /// `initial_area_m2` is the area at the initial amount; it scales
    /// with (m/m0)^(2/3).
    ShrinkingSphere { initial_area_m2: f64 },
    /// BET or measured area per gram of solid.
    SpecificArea { m2_per_g: f64 },
}

impl SurfaceAreaModel {
    /// Resolve the current geometric area from explicit mass state. Constant
    /// areas ignore both masses; shrinking spheres require the initial mass;
    /// specific-area records use the current mass directly.
    pub fn area_m2(
        &self,
        current_mass_g: f64,
        initial_mass_g: Option<f64>,
    ) -> Result<f64, crate::heterogeneous::SurfaceRateError> {
        use crate::heterogeneous::SurfaceRateError;
        if !current_mass_g.is_finite() || current_mass_g < 0.0 {
            return Err(SurfaceRateError::InvalidMass);
        }
        let area = match *self {
            SurfaceAreaModel::Constant { area_m2 } => area_m2,
            SurfaceAreaModel::ShrinkingSphere { initial_area_m2 } => {
                let initial_mass_g = initial_mass_g
                    .filter(|mass| mass.is_finite() && *mass > 0.0)
                    .ok_or(SurfaceRateError::InvalidMass)?;
                initial_area_m2
                    * (current_mass_g / initial_mass_g)
                        .clamp(0.0, 1.0)
                        .powf(2.0 / 3.0)
            }
            SurfaceAreaModel::SpecificArea { m2_per_g } => m2_per_g * current_mass_g,
        };
        if !area.is_finite() || area < 0.0 {
            return Err(SurfaceRateError::InvalidArea);
        }
        Ok(area)
    }
}

/// Effective diffusion coefficient for porous or stagnant-layer limited
/// reactions. Units: m²/s.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct EffectiveDiffusion {
    /// Diffusion coefficient through the boundary layer or pore, m²/s.
    pub d_eff_m2_per_s: f64,
    /// Boundary-layer thickness, m (Nernst film model).
    pub layer_thickness_m: f64,
}

/// Complete heterogeneous-rate specification for a reaction at an interface.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct HeterogeneousRate {
    /// How surface area is modeled.
    pub surface: SurfaceAreaModel,
    /// Optional mass-transport limitation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub diffusion: Option<EffectiveDiffusion>,
    /// Mean particle diameter in metres (for shrinking-sphere models).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particle_diameter_m: Option<f64>,
}

impl HeterogeneousRate {
    pub fn reactive_surface(
        &self,
        current_mass_g: f64,
        initial_mass_g: Option<f64>,
        roughness_factor: f64,
        available_fraction: f64,
    ) -> Result<crate::heterogeneous::ReactiveSurface, crate::heterogeneous::SurfaceRateError> {
        let surface = crate::heterogeneous::ReactiveSurface {
            geometric_area_m2: self.surface.area_m2(current_mass_g, initial_mass_g)?,
            roughness_factor,
            available_fraction,
        };
        surface.validate()?;
        Ok(surface)
    }

    /// Apply the optional Nernst-film transport ceiling to an intrinsic molar
    /// flux. Concentration is mol/m³, making the resulting flux mol/(m²·s).
    pub fn effective_flux(
        &self,
        intrinsic_mol_per_m2_s: f64,
        bulk_concentration_mol_per_m3: f64,
    ) -> Result<f64, crate::heterogeneous::SurfaceRateError> {
        use crate::heterogeneous::SurfaceRateError;
        if !intrinsic_mol_per_m2_s.is_finite()
            || !bulk_concentration_mol_per_m3.is_finite()
            || bulk_concentration_mol_per_m3 < 0.0
        {
            return Err(SurfaceRateError::InvalidTransport);
        }
        let limit = self
            .diffusion
            .map(|film| {
                if !film.d_eff_m2_per_s.is_finite()
                    || film.d_eff_m2_per_s <= 0.0
                    || !film.layer_thickness_m.is_finite()
                    || film.layer_thickness_m <= 0.0
                {
                    return Err(SurfaceRateError::InvalidTransport);
                }
                Ok(film.d_eff_m2_per_s * bulk_concentration_mol_per_m3 / film.layer_thickness_m)
            })
            .transpose()?;
        let flux = crate::heterogeneous::transport_limited_flux(intrinsic_mol_per_m2_s, limit);
        if flux.is_finite() {
            Ok(flux)
        } else {
            Err(SurfaceRateError::InvalidTransport)
        }
    }
}
