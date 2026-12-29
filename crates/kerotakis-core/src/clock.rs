//! The slow clock: every engine that moves a vessel through time, in one
//! fixed order, each a named member — the `wait`-side twin of the solver
//! stack in `solve.rs`.
//!
//! `bench.rs` held this as one long function that called each engine by
//! hand: emulsion, gravity, decay, the curated kinetics, fermentation, the
//! enzymes, every one spliced in where its experiment was added. The
//! ORDER is physics and stays fixed here — operator splitting, the slow
//! processes first and the fast equilibria re-settled afterwards by the
//! solver stack, because equilibrium is the faster process — and a test
//! pins it. What changes is the cost of the next slow engine: one `Clock`
//! and one line in `standard_clocks`, not another paragraph in the bench.
//!
//! A refactor and nothing else: the events, their order and their numbers
//! are the ones the bench emitted before. The golden lessons are the proof.

use crate::kinetics::{IntegrationError, KineticContext};
use crate::ops::{CentrifugeSeparation, Event};
use crate::phrase::{Phrase, Slot};
use crate::solve::Equilibrator;
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Kelvin, Moles};
use crate::vessel::{ThermalMode, Vessel};

mod coalesce;
mod thermal;

pub(crate) use coalesce::{adds_up, coalesce_substep_events};
pub(crate) use thermal::surface_transfer_m3_per_s;
pub use thermal::{
    ambient_conductance_w_per_k, exchange_area_m2, free_surface_area_m2, glassware_thermal,
    wall_heat_capacity_j_per_k, GlasswareThermal, ATMOSPHERIC_CO2_ATM, GLASSWARE_THERMAL,
    NATURAL_CONVECTION_H_W_PER_M2K, ROOM_TEMPERATURE, STILL_SURFACE_K_L_M_PER_S,
    TEMPERATURE_EVENT_FLOOR_K, WALL_SPECIFIC_HEAT_J_PER_G_K,
};
/// What the caller knows about this passage of time.
#[derive(Debug, Clone, Default)]
pub struct ClockContext {
    /// Whether suspended solids may settle: `wait` says yes; a turning
    /// stir bar says no.
    pub settle_under_gravity: bool,
    pub kinetic: KineticContext,
    /// Reactions owned by a configured higher-fidelity engine for this same
    /// interval. Curated kinetics must never mutate them a second time.
    pub excluded_kinetic_reactions: Vec<String>,
    /// Set by the kinetics clock when it exchanged heat with the room itself.
    /// The ambient clock then owns only the rest of the interval.
    pub room_heat_booked: std::cell::Cell<Option<crate::kinetics::RoomHeat>>,
}

/// One slow engine. `advance` moves the vessel by `seconds` and appends
/// the events that describe what moved; it may not reorder or re-settle
/// anything another clock owns.
pub trait Clock {
    fn name(&self) -> &'static str;
    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError>;
}

/// The standard clocks, in the standard order.
pub fn standard_clocks() -> Vec<Box<dyn Clock>> {
    vec![
        Box::new(EmulsionClock),
        Box::new(GravityClock),
        Box::new(ElapsedClock),
        Box::new(DecayClock),
        Box::new(StandingClock),
        Box::new(CuratedKineticsClock),
        Box::new(GasMechanismClock),
        Box::new(FermentationClock),
        Box::new(EnzymeClock),
        Box::new(GasExchangeClock),
        Box::new(AmbientClock),
    ]
}

/// Run every standard clock over one vessel. `Bench` calls this for
/// `wait` on every vessel and for timed apparatus on the one operated.
pub fn advance(
    vessel: &mut Vessel,
    seconds: f64,
    ctx: ClockContext,
    events: &mut Vec<Event>,
) -> Result<(), IntegrationError> {
    let seconds = seconds.max(0.0);
    for clock in standard_clocks() {
        clock.advance(vessel, seconds, &ctx, events)?;
    }
    crate::thermal_chemistry::advance_time(vessel, seconds, events);
    Ok(())
}

/// Runtime configuration for one electrode network that replaces any legacy
/// rate laws with matching reaction ids during the same clock interval.
#[derive(Debug, Clone, Copy)]
pub struct ElectrochemicalClockConfig<'a> {
    pub electrode_label: &'a str,
    pub records: &'a [crate::electrochemistry::ExchangeCurrentRecord],
    pub definitions: &'a [crate::electrochemistry::ElectrochemicalReactionDefinition<'a>],
    pub hydrodynamics: crate::electrochemistry::HydrodynamicCondition,
    pub control: crate::electrochemistry::CellControl,
    pub transport: crate::electrochemistry::TransportLimits,
    pub solver: crate::electrochemistry::CurrentBalanceSolver,
    pub options: crate::electrochemistry::ElectrochemicalAdvanceOptions,
}

#[derive(Debug, thiserror::Error)]
pub enum ElectrochemicalClockError {
    #[error("ordinary clock failed: {0}")]
    Clock(#[from] IntegrationError),
    #[error("electrode clock failed: {0:?}")]
    Electrochemical(crate::electrochemistry::ElectrochemicalStepError),
}

/// Run the standard shared clock with a configured electrode network inserted
/// at the curated-kinetics position. Matching legacy reactions are excluded
/// first, and the supplied equilibrium stack runs after every committed
/// electrochemical segment, including depletion boundaries.
pub fn advance_with_electrochemistry(
    vessel: &mut Vessel,
    seconds: f64,
    mut ctx: ClockContext,
    events: &mut Vec<Event>,
    config: ElectrochemicalClockConfig<'_>,
    equilibrator: &mut dyn Equilibrator,
) -> Result<crate::electrochemistry::ElectrochemicalAdvanceReport, ElectrochemicalClockError> {
    for definition in config.definitions {
        if !ctx
            .excluded_kinetic_reactions
            .iter()
            .any(|id| id == definition.id)
        {
            ctx.excluded_kinetic_reactions
                .push(definition.id.to_owned());
        }
    }
    let seconds = seconds.max(0.0);
    let mut trial = vessel.clone();
    let mut trial_events = Vec::new();
    let mut report = None;
    for clock in standard_clocks() {
        clock.advance(&mut trial, seconds, &ctx, &mut trial_events)?;
        if clock.name() == "curated-kinetics" {
            let electrode_report = crate::electrochemistry::advance_electrochemical(
                &mut trial,
                config.electrode_label,
                config.records,
                config.definitions,
                seconds,
                config.hydrodynamics,
                config.control,
                config.transport,
                config.solver,
                config.options,
                &mut |state| {
                    let equilibrium_events = equilibrator.equilibrate(state).map_err(|error| {
                        crate::electrochemistry::ElectrochemicalStepError::Equilibration {
                            reason: error.to_string(),
                        }
                    })?;
                    trial_events.extend(equilibrium_events);
                    Ok(())
                },
            )
            .map_err(ElectrochemicalClockError::Electrochemical)?;
            report = Some(electrode_report);
        }
    }
    let report = report.expect("the standard clock always contains curated kinetics");
    if let Some(segment) = report.segments.last() {
        let electrode = trial
            .electrodes
            .iter_mut()
            .find(|electrode| electrode.label == config.electrode_label)
            .expect("the electrochemical advance validated the named electrode");
        electrode.diagnostics = Some(crate::compartment::ElectrodeDiagnostics {
            seconds: segment.seconds,
            balance: segment.balance.clone(),
            interfacial_conditions: segment.interfacial_conditions.clone(),
            applied_parameters: segment.applied_parameters.clone(),
            inventory_limited: segment.inventory_limited,
            boundary: report
                .boundary
                .as_ref()
                .map(|boundary| format!("{boundary:?}")),
        });
    }
    *vessel = trial;
    events.extend(trial_events);
    Ok(report)
}

/// An emulsion left standing separates on its half-life.
pub struct EmulsionClock;

impl Clock for EmulsionClock {
    fn name(&self) -> &'static str {
        "emulsion"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        let emulsion_before = crate::emulsion::observe(vessel);
        crate::emulsion::advance(vessel, seconds);
        if let Some(before) = emulsion_before {
            let after = crate::emulsion::observe(vessel);
            let after_fraction = after
                .as_ref()
                .map(|observation| observation.dispersed_fraction)
                .unwrap_or(0.0);
            if before.dispersed_fraction > after_fraction + 1e-9 {
                events.push(Event::EmulsionChanged {
                    vessel: vessel.id,
                    material: before.material,
                    from_dispersed_fraction: before.dispersed_fraction,
                    to_dispersed_fraction: after_fraction,
                    dispersed_volume_l: after
                        .map(|observation| observation.dispersed_volume_l)
                        .unwrap_or(0.0),
                    half_life_seconds: before.half_life_seconds,
                });
            }
        }
        Ok(())
    }
}

/// Suspended solids settle under gravity — unless a stir bar says not.
pub struct GravityClock;

impl Clock for GravityClock {
    fn name(&self) -> &'static str {
        "gravity"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        if ctx.settle_under_gravity {
            let settled = settle_vessel_under_gravity(vessel, seconds);
            if !settled.is_empty() {
                events.push(Event::GravitySettled {
                    vessel: vessel.id,
                    seconds,
                    separations: settled,
                });
            }
        }
        Ok(())
    }
}

/// The vessel's own clock hand. It sits here, between settling and decay,
/// because that is where the bench moved it; the clocks after it read
/// `elapsed_seconds` as already advanced.
pub struct ElapsedClock;

impl Clock for ElapsedClock {
    fn name(&self) -> &'static str {
        "elapsed"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        _events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        vessel.elapsed_seconds += seconds;
        Ok(())
    }
}

/// EXP-49: radioactive decay, the slowest clock on the bench.
pub struct DecayClock;

impl Clock for DecayClock {
    fn name(&self) -> &'static str {
        "decay"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        // EXP-49: decay is the slowest clock on the bench; it runs beside
        // kinetics on the same shared time.
        let mut energy_j = 0.0;
        for step in crate::nuclide::advance(&mut vessel.nuclides, seconds) {
            energy_j += step.energy_j;
            events.push(Event::Decayed {
                vessel: vessel.id,
                parent: step.parent.to_string(),
                daughter: step.daughter.to_string(),
                mode: format!("{:?}", step.mode),
                moles: Moles(step.moles),
                half_life_s: step.half_life_s,
                equation: step.equation,
            });
        }
        // th-122: a tracer is spiked into the nuclide ledger, but a block
        // of uranium is a chemical portion, and the two are deliberately
        // separate stores. A bulk radionuclide decays all the same, so its
        // heat is counted from the contents. The block is NOT transmuted:
        // a day turns four parts in ten trillion of it into thorium, and
        // ledgering that would be false precision dressed as conservation.
        for portion in &vessel.contents {
            if portion.phase != Phase::Solid {
                continue;
            }
            if let Some(heat) =
                crate::nuclide::bulk_decay_heat(&portion.species.0, portion.moles.0, seconds)
            {
                energy_j += heat.energy_j;
            }
        }
        // Decay heat is heat like any other: it raises an adiabatic
        // vessel's temperature through its own heat capacity, and a
        // thermostatted one not at all. The event is pushed either way,
        // because "the block released this much and the bath took it" is
        // an answer and a silent nothing is not.
        if energy_j > 0.0 {
            let from = vessel.temperature;
            if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0
            {
                vessel.temperature = Kelvin(vessel.temperature_after(energy_j));
            }
            events.push(Event::ReactionHeatReleased {
                vessel: vessel.id,
                reaction: "radioactive-decay".to_string(),
                energy_j,
            });
            if (vessel.temperature.0 - from.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from,
                    to: vessel.temperature,
                });
            }
        }
        Ok(())
    }
}

/// The curated rate laws (`kinetics.rs`), integrated over the interval,
/// with the peroxide decomposition's heat applied to an adiabatic vessel.
pub struct CuratedKineticsClock;

/// Reactions that finish within any wait but have no rate law here.
pub struct StandingClock;

impl Clock for StandingClock {
    fn name(&self) -> &'static str {
        "standing"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        if seconds > 0.0 {
            crate::thermal_chemistry::permanganate_peroxide_on_standing(vessel, events);
        }
        Ok(())
    }
}

impl Clock for CuratedKineticsClock {
    fn name(&self) -> &'static str {
        "curated-kinetics"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        for reaction in crate::kinetics::REGISTRY {
            if ctx
                .excluded_kinetic_reactions
                .iter()
                .any(|excluded| excluded == reaction.id)
            {
                continue;
            }
            let other_reactants_present = reaction
                .reactants()
                .filter(|term| term.species != crate::kinetics::PROTON)
                .all(|term| {
                    vessel.contents.iter().any(|p| {
                        p.species.0 == term.species && p.phase == term.phase && p.moles.0 > 0.0
                    })
                })
                && reaction.rate_species_present(vessel);
            if other_reactants_present {
                if let Some(reason) = reaction.proton_consumption_boundary(vessel) {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        reason,
                    ));
                }
            }
        }
        for reason in crate::permanganate::notices(vessel) {
            events.push(Event::not_modeled(
                vessel.id,
                crate::ops::NotModelledCause::ModelBoundary,
                reason,
            ));
        }
        // H6: every gas a rate law writes is collected here, before any
        // narration branch can `continue`, and resolved at the open
        // boundary after the reactions are told.
        let mut gas_made: Vec<(SpeciesId, f64)> = Vec::new();
        let oxygen = SpeciesId::new("O2");
        let oxygen_before = vessel.moles_of(&oxygen).0;
        let mut oxygen_drawn = 0.0;
        let mut oxygen_change = 0.0;
        // Preserve the starting conditions. The solve can consume the acid
        // and warm the vessel before its reaction events are emitted.
        let initial_k = vessel.temperature.0;
        let mut chromium_notice = false;
        let (advanced, room_heat) =
            crate::kinetics::advance_with_context_thermally_coupled_excluding(
                vessel,
                seconds,
                ctx.kinetic,
                &ctx.excluded_kinetic_reactions,
                events,
            )?;
        ctx.room_heat_booked.set(room_heat);
        for (reaction, moles) in advanced {
            let oxygen_term: f64 = reaction
                .stoichiometry
                .iter()
                .filter(|term| term.species == "O2")
                .map(|term| term.coefficient * moles.0)
                .sum();
            oxygen_change += oxygen_term;
            if crate::kinetics::room_supplies(vessel, reaction) {
                oxygen_drawn -= oxygen_term;
            }
            for gas in reaction
                .products()
                .filter(|term| term.phase == crate::species::Phase::Gas)
            {
                gas_made.push((SpeciesId::new(gas.species), gas.coefficient * moles.0));
            }
            // Reference heats are owned per declared basis by
            // `reaction_heat`, which derives the per-extent heat from the
            // coefficient this integrator advanced (PR #850, generalised).
            if let Some(energy_j) = crate::reaction_heat::kinetic_heat_released_j(reaction, moles.0)
            {
                if moles.0 >= crate::OBSERVABLE_MOLES {
                    push_gas_produced(events, vessel.id, reaction, moles, seconds);
                    events.push(Event::ReactionHeatReleased {
                        vessel: vessel.id,
                        reaction: reaction.id.to_string(),
                        energy_j,
                    });
                }
            }
            // A rate law whose heat is not priced still makes its gas: the
            // narration of the gas must not hang on the heat.
            if moles.0 >= crate::OBSERVABLE_MOLES
                && crate::reaction_heat::kinetic_heat_released_j(reaction, moles.0).is_none()
            {
                push_gas_produced(events, vessel.id, reaction, moles, seconds);
            }
            // KI-011: an extent below `OBSERVABLE_MOLES` still changes the
            // ledger (9.1e-7 mol of H2O2 left a 2 mmol pool and 8e-8 mol of
            // O2 appeared with no event). The narration notes below stay
            // behind the observable bar; the `reacted` event itself is
            // emitted whenever the change is visible in the ledger, so no
            // amount ever moves without a named reaction.
            let observable = moles.0 >= crate::OBSERVABLE_MOLES;
            if !observable && !ledger_visible_extent(vessel, reaction, moles.0) {
                continue;
            }
            if observable
                && reaction
                    .reactants()
                    .any(|term| term.species == crate::kinetics::PROTON)
            {
                let reason = Phrase::new(
                    "not-modeled.finite-acid-inventory",
                    "{reaction} consumes a finite acid inventory. Within this integration interval the activity coefficient is held at its starting value while proton concentration depletes; acid/base equilibrium is re-solved between intervals, not continuously coupled to this rate law.",
                    vec![("reaction".to_string(), Slot::text(reaction.id))],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
            }
            // Both chromium(VI) carriers use the same measured law.
            // Report its applicability once even if each extent is below
            // the narration threshold but visible in the material ledger.
            if !chromium_notice
                && reaction
                    .source_ids
                    .contains(&"kerotakis:kinetics:chromium-on-alcohols")
            {
                chromium_notice = true;
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    Phrase::bare(
                        "not-modeled.chromium-alcohol-rate",
                        "The alcohol oxidation rate was measured with excess alcohol in 2–4 mol/L sulfuric acid at 15–31 °C. The cubic acid dependence is an extrapolation in dilute acid. Further aldehyde oxidation is omitted.",
                    ),
                ));
            }
            if reaction.id == "aluminium-acid-dissolution"
                && !(303.15..=313.15).contains(&initial_k)
            {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    Phrase::bare(
                        "not-modeled.aluminium-acid-rate",
                        "The initial temperature is outside the 30–40 °C range of the aluminium rate measurements in 2–5 mol/L hydrochloric acid. The model omits the delay caused by the oxide film.",
                    ),
                ));
            }
            // The proton activity alone cannot establish that the anion
            // and exposed zinc area match the weight-loss experiment.
            if reaction.id == "zinc-acid-dissolution"
                && vessel.contents.iter().any(|p| {
                    p.phase == crate::species::Phase::Aqueous
                        && matches!(p.species.0.as_str(), "SO4-2" | "HSO4-" | "H2SO4")
                        && p.moles.0 >= crate::OBSERVABLE_MOLES
                })
            {
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    Phrase::bare(
                        "not-modeled.zinc-sulfate-rate",
                        "The hydrogen yield is an estimate. The zinc rate comes from coupons in 1 M hydrochloric acid. Sulfate is present here and the exposed zinc area is modelled.",
                    ),
                ));
            }
            if let Some((h, floor)) =
                crate::kinetics::pathway_owner_below_measured_acid(reaction.id, vessel)
                    .filter(|_| observable)
            {
                let reason = Phrase::new(
                    "not-modeled.pathway-owner-below-measured-acid",
                    "{reaction} books all of H2O2 + I- as iodine, as the measured acid-solution law does; that law was measured at (H+) of {floor} mol/L and above, and here (H+) is {proton} mol/L. How much of the intermediate HOI would instead react with a second peroxide to give oxygen at this acidity has no rate constant on this bench, so the iodine-only split is an extrapolation, not a measurement.",
                    vec![
                        ("reaction".to_string(), Slot::text(reaction.id)),
                        ("floor".to_string(), Slot::text(format!("{floor}"))),
                        ("proton".to_string(), Slot::text(format!("{h:.3e}"))),
                    ],
                );
                events.push(Event::not_modeled(
                    vessel.id,
                    crate::ops::NotModelledCause::ModelBoundary,
                    reason,
                ));
            }
            let (ea, catalyst) =
                reaction.effective_activation_energy_with_context(vessel, ctx.kinetic);
            if let Some(selected) = catalyst.filter(|_| observable) {
                if crate::kinetics::catalyst_branch_acid_unowned(
                    reaction.id,
                    selected.species,
                    vessel,
                ) {
                    let reason = Phrase::new(
                        "not-modeled.catalyst-branch-acid-unowned",
                        "{reaction} ran its {catalyst}-catalysed branch in a solution as acidic as the range where the measured law sends this step to iodine instead of oxygen, but the acidity is not held as an acid inventory the iodine-forming rows can consume. The oxygen booked here is therefore not what the measured law predicts, and the iodine it predicts is not formed.",
                        vec![
                            ("reaction".to_string(), Slot::text(reaction.id)),
                            ("catalyst".to_string(), Slot::text(selected.species)),
                        ],
                    );
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        reason,
                    ));
                }
            }
            events.push(Event::Reacted {
                vessel: vessel.id,
                reaction: reaction.id.to_string(),
                equation: reaction.equation.to_string(),
                moles,
                seconds,
                catalyst: catalyst.map(|c| {
                    species::lookup_key(c.species)
                        .map(|data| data.name.to_string())
                        .unwrap_or_else(|| c.species.to_string())
                }),
                activation_energy: ea,
            });
        }
        // Oxygen the ledger did not hold came in from the room.
        let from_room = (vessel.moles_of(&oxygen).0 - oxygen_before - oxygen_change)
            .clamp(0.0, oxygen_drawn.max(0.0));
        if from_room >= crate::OBSERVABLE_MOLES {
            events.push(Event::GasAbsorbed {
                vessel: vessel.id,
                species: oxygen,
                moles: Moles(from_room),
            });
        }
        events.extend(crate::volatility::settle_open_vessel_gas(vessel, &gas_made));
        Ok(())
    }
}

/// Relative ledger change (one part per million) at which a sub-observable
/// kinetic extent is still reported. The ledger prints six significant
/// digits, so a change this large is visible in the reported amounts.
pub const LEDGER_VISIBLE_RELATIVE: f64 = 1e-6;

/// Whether advancing `reaction` by `extent` mol moved any participant's
/// ledger amount by at least [`LEDGER_VISIBLE_RELATIVE`] of what it holds
/// (a product made from nothing always counts). Read after the advance:
/// a reactant's pre-step amount is its current amount plus what it lost.
pub fn ledger_visible_extent(
    vessel: &Vessel,
    reaction: &crate::kinetics::KineticReaction<'_>,
    extent: f64,
) -> bool {
    if extent.is_nan() || extent <= 1e-15 {
        return false;
    }
    reaction.stoichiometry.iter().any(|term| {
        let change = extent * term.coefficient.abs();
        let now = vessel.moles_of(&SpeciesId::new(term.species)).0.max(0.0);
        let reference = if term.coefficient < 0.0 {
            now + change
        } else {
            now.max(change)
        };
        reference > 0.0 && change / reference >= LEDGER_VISIBLE_RELATIVE
    })
}

/// BRD-041: the shipped gas-phase mechanism packs, run on any vessel that
/// holds two or more of a pack's species as gas, with the heat of what
/// burned applied to an adiabatic vessel.
///
/// The integrator is isothermal inside the interval and the heat lands at
/// its end, as the standard formation-enthalpy difference over what
/// reacted: no dissociation, no temperature-dependent heat capacity. That
/// is the same approximation the peroxide step above makes, stated here
/// because a burn is a bigger number. Where CEA sits in the solver stack
/// it re-equilibrates the hot products afterwards and owns the flame
/// temperature; the packs own the time.
///
/// Where the rate laws are zero — a cold mixture, a mixture with no
/// radical to carry a chain, a global step outside its fitted window —
/// the integrator returns in a handful of evaluations and nothing is
/// said, which is also what happens on a real bench.
pub struct GasMechanismClock;

/// Tolerances for a stiff chain: extents in nanomoles and a first step
/// short enough to see the induction period.
const GAS_MECHANISM_OPTIONS: crate::kinetics::IntegrationOptions =
    crate::kinetics::IntegrationOptions {
        relative_tolerance: 1e-8,
        absolute_tolerance_moles: 1e-16,
        initial_step_seconds: 1e-9,
    };

impl Clock for GasMechanismClock {
    fn name(&self) -> &'static str {
        "gas-mechanisms"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        if seconds <= 0.0 {
            return Ok(());
        }
        // One pack per vessel per interval — see `packs::pack_for`.
        if let Some(pack) = crate::kinetics::packs::pack_for(vessel) {
            let report = crate::kinetics::advance_network_with_options(
                vessel,
                seconds,
                &pack.network,
                GAS_MECHANISM_OPTIONS,
            )?;
            let mut released_j = 0.0;
            for (reaction, moles) in &report.extents {
                if let Some(enthalpy) = pack.reaction_enthalpy_j_per_mol(reaction) {
                    released_j -= enthalpy * moles.0;
                }
                if moles.0.abs() < crate::OBSERVABLE_MOLES {
                    continue;
                }
                events.push(Event::Reacted {
                    vessel: vessel.id,
                    reaction: reaction.id.to_string(),
                    equation: reaction.equation.to_string(),
                    moles: *moles,
                    seconds,
                    catalyst: None,
                    activation_energy: reaction.forward.arrhenius.activation_energy,
                });
            }
            if released_j.abs() < 1e-9 {
                return Ok(());
            }
            let from = vessel.temperature;
            if matches!(vessel.thermal_mode, ThermalMode::Adiabatic) && vessel.heat_capacity() > 0.0
            {
                vessel.temperature = Kelvin(vessel.temperature_after(released_j));
                vessel.refresh_pressure();
            }
            events.push(Event::ReactionHeatReleased {
                vessel: vessel.id,
                reaction: pack.id.to_string(),
                energy_j: released_j,
            });
            if (vessel.temperature.0 - from.0).abs() > 1e-9 {
                events.push(Event::TemperatureChanged {
                    vessel: vessel.id,
                    from,
                    to: vessel.temperature,
                });
            }
        }
        Ok(())
    }
}

/// Yeast on the fermentable-sugar table.
pub struct FermentationClock;

impl Clock for FermentationClock {
    fn name(&self) -> &'static str {
        "fermentation"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        if let Some(step) = crate::fermentation::advance_by_sugar(vessel, seconds) {
            if step.sucrose_moles >= crate::OBSERVABLE_MOLES {
                events.push(Event::GasProduced {
                    vessel: vessel.id,
                    reaction: "yeast-sucrose-fermentation".to_string(),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(step.carbon_dioxide_moles),
                    rate_moles_per_second: step.carbon_dioxide_moles / seconds.max(f64::EPSILON),
                });
                events.push(Event::Fermented {
                    vessel: vessel.id,
                    sucrose_moles: Moles(step.sucrose_moles),
                    ethanol_moles: Moles(step.ethanol_moles),
                    carbon_dioxide_moles: Moles(step.carbon_dioxide_moles),
                    active_yeast_grams: step.active_yeast_grams,
                    seconds,
                });
            }
            for done in &step.other_sugars {
                if done.moles < crate::OBSERVABLE_MOLES {
                    continue;
                }
                let reaction = format!("yeast-{}-fermentation", done.sugar.key);
                events.push(Event::GasProduced {
                    vessel: vessel.id,
                    reaction: reaction.clone(),
                    species: SpeciesId::new("CO2"),
                    moles: Moles(done.carbon_dioxide_moles),
                    rate_moles_per_second: done.carbon_dioxide_moles / seconds.max(f64::EPSILON),
                });
                let units = 2.0 * done.sugar.hexose_units;
                let equation = if done.sugar.hydrolysis_water > 0.0 {
                    format!(
                        "{} + H2O -> {units} C2H5OH + {units} CO2",
                        done.sugar.formula
                    )
                } else {
                    format!("{} -> {units} C2H5OH + {units} CO2", done.sugar.formula)
                };
                events.push(Event::OrgReacted {
                    vessel: vessel.id,
                    name: reaction,
                    equation,
                    extent: Moles(done.moles),
                    boundary: "yeast fermentable-sugar table (crate::fermentation::FERMENTABLE_SUGARS): the rate fitted on sucrose is applied per sugar; no per-sugar rate or glucose repression is modelled".to_string(),
                });
            }
            for carbohydrate in &step.unfermented {
                let reason = Phrase::new(
                    "not-modeled.yeast-unfermented-sugar",
                    "baker's yeast does not ferment {sugar}: it is not in the fermentable-sugar table (glucose, fructose, sucrose, maltose), so nothing is made from it",
                    vec![("sugar".to_string(), Slot::text(*carbohydrate))],
                );
                let already = events.iter().any(|event| {
                    matches!(event, Event::NotYetModeled { vessel: v, reason: Some(r), .. }
                        if *v == vessel.id && *r == reason)
                });
                if !already {
                    events.push(Event::not_modeled(
                        vessel.id,
                        crate::ops::NotModelledCause::ModelBoundary,
                        reason,
                    ));
                }
            }
        }
        Ok(())
    }
}

/// The bounded enzyme families over their substrates.
pub struct EnzymeClock;

impl Clock for EnzymeClock {
    fn name(&self) -> &'static str {
        "enzymes"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        // Starch digestion by amylase at the cited unit-definition rate.
        events.extend(crate::starch_amylase::advance(vessel, seconds));
        for step in crate::enzyme_activity::advance(vessel, seconds) {
            events.push(Event::EnzymeHydrolysed {
                vessel: vessel.id,
                family: step.family,
                material: step.material,
                substrate: step.substrate.to_string(),
                hydrolysed_mass_g: step.hydrolysed_mass_g,
                converted_fraction: step.converted_fraction,
                seconds,
            });
        }
        Ok(())
    }
}

/// The heat capacity the ambient exchange charges the vessel with, J/K.
///
/// The contents', whenever there are any: that is the same
/// `Vessel::heat_capacity` the `heat` and `cool` operators divide by and
/// the same one `phase_route`'s ledger spends, and the ambient exchange
/// has to use it or the energy it delivers would not be the energy a
/// phase change is allowed to spend. It is per-PHASE — ice is spent at
/// 37.7 J/(mol·K) and steam at 33.6, not at liquid water's 75.3 — so the
/// room melts a beaker of ice on exactly the arithmetic a burner melts it
/// on, and there is no second table anywhere that could disagree.
///
/// The following fallback applies to uncalibrated vessels. A calibrated
/// wall already contributes to the integral, even in an empty vessel.
///
/// The nominal estimate for the glass wall stands in ONLY for a vessel with nothing in it. The
/// wall is a real thermal mass — a 250 mL beaker holds as much heat as
/// 20 g of water — but the bench's heat ledger does not carry it, and
/// adding it to `Vessel::heat_capacity` would change the answer to every
/// adiabatic mix, every reaction heat and every `heat` on the bench. So
/// it is used where there is nothing else to hold the heat and nowhere
/// else, and the seam is stated rather than hidden: an empty beaker cools
/// on the wall's clock, a beaker with a millilitre in it on the
/// millilitre's, and the second is faster than a real one.
fn ambient_thermal_mass(vessel: &Vessel) -> f64 {
    let contents = vessel.heat_capacity();
    if contents > 0.0 {
        contents
    } else {
        wall_heat_capacity_j_per_k(&vessel.label)
    }
}

/// The same thermal mass, averaged over the interval the vessel is about to
/// traverse rather than read where it currently stands, J/K.
///
/// Newton's law of cooling has a closed form only for a constant heat
/// capacity, and the bench's heat capacities are no longer constant. Rather
/// than abandon the closed form for a sub-stepped one everywhere, the
/// capacity it is given is the MEAN over the span — the integral of Cp
/// across the interval divided by the interval — which is exact in the
/// energy the exchange moves and approximate only in the shape of the
/// approach. For a species with no curve it is identical to the old value,
/// and for water over a room-temperature drift it differs in the fourth
/// figure; it is the crucible cooling from 1500 K where it matters.
fn ambient_thermal_mass_between(vessel: &Vessel, to: f64) -> f64 {
    let from = vessel.temperature.0;
    if (to - from).abs() < 1e-9 {
        return ambient_thermal_mass(vessel);
    }
    let contents = vessel.energy_between(from, to) / (to - from);
    if contents > 0.0 {
        contents
    } else {
        wall_heat_capacity_j_per_k(&vessel.label)
    }
}

/// Does the drift toward the room cross a transition this bench pays
/// latent heat for?
///
/// If not, the vessel is a lumped capacitance and one closed-form
/// exponential is the exact answer for the whole interval. If so, the
/// interval has to be walked, because a substance sitting ON its
/// transition temperature takes every joule as latent heat and does not
/// move the thermometer at all — which is the whole reason dry ice in a
/// beaker is not simply a beaker that warms up.
pub(crate) fn crosses_a_paid_transition(vessel: &Vessel, from: f64, room: f64) -> bool {
    crosses_transition(vessel, from, room, true)
}

/// The same, leaving out the boiling of open water, which the kinetic solve
/// pays for itself.
pub(crate) fn crosses_another_transition(vessel: &Vessel, from: f64, to: f64) -> bool {
    let sealed = crate::solve::open_water_boils_at(vessel).is_none();
    crosses_transition(vessel, from, to, sealed)
}

fn crosses_transition(vessel: &Vessel, from: f64, room: f64, count_steam: bool) -> bool {
    let (lo, hi) = if from <= room {
        (from, room)
    } else {
        (room, from)
    };
    // A vessel that rests on a transition stands on it to within rounding, and
    // is not past it.
    const ON_IT_K: f64 = 1e-6;
    let within = |k: f64| k >= lo - ON_IT_K && k <= hi + ON_IT_K;
    if crate::own_water::changes_between(vessel, from, room)
        || crate::phase_route::takes_water_back_between(vessel, from, room)
    {
        return true;
    }
    vessel.contents.iter().any(|portion| {
        if portion.moles.0 <= 1e-12 {
            return false;
        }
        let key = portion.species.0.as_str();
        // Water's freezing and boiling belong to the solvent model, not
        // to `phase_route`; both are driven below.
        if key == "water" {
            return within(273.15) || (count_steam && within(373.15));
        }
        let Some(data) = species::lookup(&portion.species) else {
            return false;
        };
        let Some(t) = data.transitions else {
            return false;
        };
        let paid = crate::phase_route::sublimation_enthalpy(key).is_some()
            || crate::phase_route::fusion_enthalpy(key).is_some()
            || crate::phase_route::vaporisation_enthalpy(key).is_some();
        let thresholds = [
            paid.then_some(t.melting_k).flatten(),
            paid.then_some(t.boiling_k).flatten(),
            t.sublimation_k,
            t.dehydration_k,
        ];
        thresholds.into_iter().flatten().any(within)
    })
}

/// Whether a closed vessel holds the vapour of something liquid in the room:
/// it condenses all the way down, not at one temperature.
fn holds_vapour(vessel: &Vessel) -> bool {
    !matches!(vessel.headspace, crate::vessel::Headspace::Open)
        && vessel.contents.iter().any(|portion| {
            portion.phase == Phase::Gas
                && portion.moles.0 > 1e-12
                && (portion.species.0 == "water"
                    || species::lookup(&portion.species)
                        .and_then(|data| data.transitions?.boiling_k)
                        .is_some_and(|boils| boils > ROOM_TEMPERATURE.0))
        })
}

/// Let the phase engines see the temperature the room just moved.
///
/// The clock does not reimplement melting, boiling, subliming or
/// dehydrating: it hands the vessel to the two engines that already own
/// them and that the solver stack will run again afterwards anyway. That
/// is the point of doing it here rather than there — the stack runs ONCE
/// per operator, and a block of dry ice needs the heat delivered and spent
/// over and over across half an hour, not once at the end of it.
pub(crate) fn settle_phases(vessel: &mut Vessel, events: &mut Vec<Event>) {
    let id = vessel.id;
    // The solvent model is asked only where there IS solvent: it is the
    // engine that owns ice and steam, and running it over a beaker of dry
    // ice would be several hundred no-ops per wait.
    let water = SpeciesId::new("water");
    if vessel
        .contents
        .iter()
        .any(|portion| portion.species == water && portion.moles.0 > 1e-12)
    {
        let mut states = crate::solve::StateEquilibrator;
        match states.equilibrate(vessel) {
            Ok(mut more) => events.append(&mut more),
            Err(error) => events.push(Event::SolverFailed {
                reason: error.owned_reason().cloned().map(Box::new),
                vessel: id,
                solver: states.name().to_string(),
                detail: error.to_string(),
            }),
        }
    }
    let mut routes = crate::phase_route::PhaseRouteEquilibrator;
    match routes.equilibrate(vessel) {
        Ok(mut more) => events.append(&mut more),
        Err(error) => events.push(Event::SolverFailed {
            reason: error.owned_reason().cloned().map(Box::new),
            vessel: id,
            solver: routes.name().to_string(),
            detail: error.to_string(),
        }),
    }
}

/// How far above (or below) the room a sub-step may drive the thermometer
/// so that the phase ledger can be paid, K.
///
/// It is a carrier, not a claim: the vessel is put back where the physics
/// says within the same sub-step. Its integrated sensible-energy capacity
/// must clear the latent heat a transition asks for, so the LAST of a
/// substance can change phase instead of leaving an ever-smaller tail.
/// With constant Cp this reduces to the familiar `ΔH / Cp` estimate:
///
/// The `Cp` is the one `Vessel::heat_capacity` will actually spend, which
/// since the heat-source ceiling landed is the CONDENSED PHASE's rather
/// than the registry's — ice is 37.7 J/(mol·K), not water's 75.3:
///
/// ```text
/// salt, fusion           28 160 / 50.5  = 558 K   (the largest)
/// iron, fusion           13 810 / 25.1  = 550 K
/// water, vaporisation    40 650 / 75.3  = 540 K
/// dry ice, sublimation   25 200 / 47.0  = 536 K
/// methanol, vaporisation 35 210 / 81.1  = 434 K
/// water, fusion (ice)     6 010 / 37.7  = 159 K
/// water, fusion (liquid)  6 010 / 75.3  =  80 K
/// nitrogen, vaporisation  5 570 / 57.2  =  97 K
/// ethanol, fusion         4 930 / 112.3 =  44 K
/// ```
///
/// The two at the top arrived with the tranche that made the phase route
/// general over the registry (PLAN P3s), and they moved the maximum by
/// eighteen kelvin out of a thousand. `phase_routes.rs` now walks both
/// tables against the integrated phase Cp(T) over this unchanged carrier
/// bound, so a row added later cannot quietly exceed it. Cu2O illustrates
/// why the integral matters: its hot solid Cp is much larger than its
/// room-temperature scalar, so scalar ΔH/Cp overstates the excursion.
///
/// 1000 K clears all of them with room to spare. The excursion only
/// approaches it when the vessel's contents have almost no heat capacity
/// left — which is to say when there is almost nothing in the vessel, an
/// unresolved plastic object included, since `Vessel::heat_capacity`
/// counts those too and a vessel holding one never gets near this.
const LEDGER_EXCURSION_K: f64 = 1000.0;

/// So many sub-intervals of a `wait` are walked at the vessel's own pace. What
/// is still changing after them is walked in as many again at most.
const MAX_AMBIENT_SUBSTEPS: usize = 512;

/// How finely to walk an interval in which a phase change is being paid
/// for, s: a quarter of the vessel's own relaxation time `C/(h·A)`, never
/// finer than a second.
fn ambient_substep_s(seconds: f64, thermal_mass: f64, conductance: f64) -> f64 {
    if thermal_mass <= 0.0 || conductance <= 0.0 {
        return seconds;
    }
    let step = (0.25 * thermal_mass / conductance).max(1.0);
    let count = (seconds / step).ceil();
    if !count.is_finite() || count < 1.0 {
        return seconds;
    }
    seconds / count
}

/// Below this, a transfer is not worth POSING A SOLVE for.
///
/// It is [`crate::OBSERVABLE_MOLES`] and not some smaller number of its
/// own, because spending this parcel is not quiet: the aqueous tail
/// announces every one as a `GasAbsorbed`, and the carbon it delivers is
/// booked as bicarbonate, which the reaction-family screen can then see.
/// A first cut set the floor a thousand times lower and a jar of
/// vinaigrette left to stand printed
/// `HCO₃⁻ + CH₃COOH → CH₃COO⁻ + H₂O + CO₂↑` at a sixth of a micromole —
/// a school equation, in front of a child, for carbon that is not really
/// bicarbonate and in an amount the bench says outright it cannot see
/// (`bio-017`). An engine that will not report a nanomole of chlorine as a
/// gas cloud must not narrate one as a reaction either.
///
/// It is a floor on SPENDING and deliberately not on earning. The clock
/// always books what crossed the surface; the aqueous tail declines to
/// apply it until there is enough to be worth applying, and it stays
/// parked on the vessel until then. Dropping it instead would have made a
/// `wait` of one second transfer nothing at all — and a thousand of them
/// still nothing, while a single `wait 1000s` moved the lot. A bench is
/// entitled to type the same interval either way.
pub const CO2_TRANSFER_FLOOR_MOL: f64 = crate::OBSERVABLE_MOLES;

/// The spending floor for this vessel, mol. A small beaker of water never
/// holds [`CO2_TRANSFER_FLOOR_MOL`] of room carbon dioxide (50 mL take up
/// 0.66 µmol), yet that little moves its pH from 7 to 5.7. So the floor is at
/// most a hundredth of what the liquid holds in contact with the room.
pub fn co2_spending_floor_mol(vessel: &Vessel) -> f64 {
    const SHARE: f64 = 0.01;
    let held = crate::properties::henry_lookup("CO2").map_or(f64::INFINITY, |coeff| {
        crate::properties::henry_at_t(coeff, crate::units::Kelvin::STANDARD.0).value
            * ATMOSPHERIC_CO2_ATM
            * vessel.solvent_volume().0
    });
    CO2_TRANSFER_FLOOR_MOL.min(SHARE * held)
}

/// EXP-57: an open vessel trades CO₂ with the room, and it takes hours.
///
/// Before this, room air could only ever take carbon AWAY. The aqueous
/// adapter offered an open vessel a CO2(g) phase holding zero moles, and a
/// phase with nothing in it can be precipitated into but never dissolved
/// from — so a supersaturated beaker degassed, and an undersaturated one
/// sat there. Worse, the offer was gated on carbon ALREADY being dissolved,
/// so a beaker of distilled water or of sodium hydroxide was not offered
/// the room at all. A bottle of caustic soda going off in the air is one of
/// the first things a bench teaches, and it could not happen here.
///
/// Both directions use the same sourced still-surface film coefficient.
/// The outward parcel is bounded by measured neutral dissolved CO2, with
/// buffer replenishment resolved between intervals. This is a finite-step
/// film model, not a calibrated acid-front nucleation or bubble-rise model.
/// Bench-owned solves retain a total-pressure bubble boundary so the
/// aqueous engine cannot also spend this carbon against room air.
///
/// The flux across a still surface is
///
/// ```text
/// dn/dt = k_L * A * ([CO2]_eq - [CO2]_aq)
///       = k_L * A * K_H * (p_air - p_solution)
/// ```
///
/// with `k_L` from [`STILL_SURFACE_K_L_M_PER_S`], `A` the vessel's mouth
/// from [`free_surface_area_m2`], `K_H` the Sander (2015) coefficient
/// `properties.rs` already carries — temperature-corrected, so a warm
/// beaker holds less — and `p_solution` whatever the aqueous solver last
/// measured, read off the vessel because `solution` is wiped every step.
///
/// For the default 250 mL beaker holding 200 mL, `A` is 3.85e-3 m², so
/// `k_L*A/V` is 1.1e-4 s⁻¹ and the time constant is about 2.5 hours. That
/// is the number that matters: a glass left over a lunch break has moved
/// perceptibly, and one left overnight has arrived. The same beaker
/// holding 100 mL arrives twice as fast, because the surface is the mouth
/// and does not shrink with what is poured into it.
///
/// A wait is integrated in CLOSED FORM rather than as one Euler step —
/// linearly while a chemical sink holds the driving force open, then
/// exponentially once nothing is consuming the gas. `advance` derives
/// both. The distinction is not cosmetic: a straight line over an hour
/// puts 100 mL of water 80 % of the way to the room when the answer is
/// 55 %, and clamping that at the capacity then reads as arrival.
///
/// Limewater is the demonstration this clock is most likely to be reached
/// for, so here is what it actually does. 200 mL of it, 4 mmol of
/// Ca(OH)₂ at pH 12.46, left open:
///
/// ```text
/// wait 24h    25 µmol CO2 in,   24 µmol chalk down,  pH 12.46
/// + 7 days   178 µmol CO2 in,  202 µmol chalk down,  pH 12.44, hazy
/// + 30 days  762 µmol CO2 in,  788 µmol chalk down,  pH 12.36
/// ```
///
/// Chalk on the FIRST day, a visible haze in about a week, and roughly
/// five months to spend the whole 4 mmol — the hydroxide holds the
/// driving force wide open the entire time, so it runs dead straight at
/// 25 µmol a day. It is NOT the afternoon a real beaker takes, and the
/// gap is the chemical enhancement stated on
/// [`STILL_SURFACE_K_L_M_PER_S`]: this clock carries the physical film
/// transfer alone. A bench sees the right thing happen on a `wait`
/// measured in days rather than hours.
///
/// This clock computes the amount and parks it in
/// [`Vessel::pending_co2_transfer_mol`]; the aqueous tail spends it. It
/// deliberately emits no gas event of its own — the solver that applies
/// the carbon announces it, and KID-11 is explicit that one parcel
/// described by two engines is how an observable comes to be counted
/// twice.
pub struct GasExchangeClock;

impl Clock for GasExchangeClock {
    fn name(&self) -> &'static str {
        "gas-exchange"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        _ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        if seconds <= 0.0 {
            return Ok(());
        }
        // Only a vessel open to the room exchanges with the room. A sealed
        // or swept headspace is a boundary the aqueous adapter already
        // owns, and a second engine moving the same CO₂ would double it.
        if !matches!(vessel.headspace, crate::vessel::Headspace::Open) {
            return Ok(());
        }
        ammonia_film_outflux(vessel, seconds);
        hydrogen_sulfide_film_outflux(vessel, seconds);
        crate::gas_boundary::chlorine_film_outflux(vessel, seconds, events);
        // Nothing has characterised this solution, so there is no measured
        // pressure to drive anything. A vessel nobody has solved is not
        // yet carbonating: the first solve measures it, and the next wait
        // moves it.
        let Some(p_solution) = vessel.co2_partial_pressure_atm else {
            return Ok(());
        };
        let volume_l = vessel.solvent_volume().0;
        if volume_l <= 0.0 {
            return Ok(());
        }
        let Some(coeff) = crate::properties::henry_lookup("CO2") else {
            return Ok(());
        };
        let k_h = crate::properties::henry_at_t(coeff, vessel.temperature.0).value;
        // What earlier intervals took up and the solver has not booked yet is
        // in the liquid already: first with the free base, then as pressure.
        let parked = vessel.pending_co2_transfer_mol.max(0.0);
        let free_base = vessel.free_hydroxide.max(0.0);
        let p_solution = p_solution + (parked - free_base).max(0.0) / (k_h * volume_l);
        let driving = ATMOSPHERIC_CO2_ATM - p_solution;
        if !driving.is_finite() || driving == 0.0 {
            return Ok(());
        }
        if driving < 0.0 {
            // Only measured neutral dissolved CO2 is immediately available
            // to the liquid film. Buffer replenishment is re-solved by the
            // aqueous owner between intervals, not invented as extra gas.
            // Sub-floor parcels remain parked, so reserve their matter too.
            let available = vessel
                .contents
                .iter()
                .filter(|p| p.species.0 == "CO2(aq)" && p.phase == Phase::Aqueous)
                .map(|p| p.moles.0)
                .sum::<f64>()
                + vessel.pending_co2_transfer_mol.min(0.0);
            let area = free_surface_area_m2(&vessel.label);
            let tau_s = volume_l / (STILL_SURFACE_K_L_M_PER_S * area * 1000.0);
            let excess = k_h * (-driving) * volume_l;
            if available > 0.0
                && excess > 0.0
                && tau_s > 0.0
                && available.is_finite()
                && excess.is_finite()
                && tau_s.is_finite()
            {
                let transfer = (excess * (-(-seconds / tau_s).exp_m1())).min(available);
                vessel.pending_co2_transfer_mol -= transfer;
            }
            return Ok(());
        }

        // A mixture that gives off its own carbon dioxide stands under that,
        // not under room air.
        if vessel
            .contents
            .iter()
            .any(|p| p.species.0 == "CO2" && p.phase == Phase::Gas && p.moles.0 > 0.0)
        {
            return Ok(());
        }

        // `k_L*A` is m³/s and the concentration is mol/L, so the litre has
        // to be spelled out: a cubic metre is a thousand of them. It is
        // the one unit on this bench that is not SI, and the one that
        // quietly loses a factor of a thousand.
        const LITRES_PER_M3: f64 = 1000.0;
        let area = free_surface_area_m2(&vessel.label);

        // What is left to cross before the difference is gone — and it is
        // NOT Henry's law alone, which is the whole difficulty.
        //
        // Henry says what a litre of water holds as DISSOLVED GAS, and for
        // plain water that is the answer. It is not the answer for
        // anything that CONSUMES the gas: 0.02 mol of sodium hydroxide in
        // 200 mL takes up seven and a half THOUSAND times the Henry
        // capacity, because every CO₂ that arrives becomes bicarbonate and
        // stops exerting a pressure. Stopping at the Henry figure would
        // have admitted one 7500th of the right amount per wait, and the
        // beaker of hydroxide this clock exists to un-break would have sat
        // in the room looking inert — a capacity computed from something
        // that merely correlates with it, holding only while nothing
        // reacts.
        //
        // So the chemical sink is counted too: the free hydroxide the
        // aqueous solver measured, a CO₂ apiece. It is carried on the
        // vessel for exactly this class of reason. Both terms are bounds
        // rather than predictions — the solver re-measures the pressure
        // next step and the rate picks up from there.
        let henry_capacity = k_h * driving * volume_l;
        let base_sink = (free_base - parked).max(0.0);

        // The two capacities are spent in DIFFERENT SHAPES, and taking
        // them both as one clamped straight line is what a first cut got
        // wrong. `AmbientClock` meets the same problem and subdivides;
        // here the integral is elementary, so it is written down exactly
        // instead.
        //
        //   * The chemical sink is spent LINEARLY. While free hydroxide
        //     remains it eats the arriving CO₂, the solution's own partial
        //     pressure does not rise, and the driving force therefore does
        //     not fall. Full rate until the base is gone.
        //   * The Henry capacity is spent EXPONENTIALLY. Once nothing is
        //     consuming it, every CO₂ that dissolves raises `p_solution`
        //     and closes the gap that drives the next one:
        //     `dn/dt = (n_eq - n)/tau` with `tau = V / (k_L * A)`.
        //
        // Straight-lining the second half over a whole `wait` is a real
        // error and always in the same direction — too fast. 100 mL of
        // water over one hour is 80 % of the way to equilibrium as a
        // straight line and 55 % as the exponential, and it is the sort of
        // discrepancy that then gets clamped and looks like arrival.
        let tau_s = volume_l / (STILL_SURFACE_K_L_M_PER_S * area * LITRES_PER_M3);
        let max_rate_mol_per_s = STILL_SURFACE_K_L_M_PER_S * area * k_h * driving * LITRES_PER_M3;
        if tau_s <= 0.0
            || max_rate_mol_per_s <= 0.0
            || !tau_s.is_finite()
            || !max_rate_mol_per_s.is_finite()
        {
            return Ok(());
        }
        // How long the base holds the driving force wide open.
        let base_seconds = base_sink / max_rate_mol_per_s;
        let transfer = if seconds <= base_seconds {
            max_rate_mol_per_s * seconds
        } else {
            base_sink + henry_capacity * (1.0 - (-(seconds - base_seconds) / tau_s).exp())
        };
        // `henry_capacity / max_rate == tau_s` identically, so the two
        // branches meet with the same slope at `base_seconds` and the
        // whole curve is continuous; and `1 - exp(-x) < 1` for every
        // finite x, so no wait however long can overshoot the room.
        //
        // Booked whatever its size — see [`CO2_TRANSFER_FLOOR_MOL`] for
        // why the smallness test belongs to whoever SPENDS this and not
        // to whoever earns it.
        vessel.pending_co2_transfer_mol += transfer;
        Ok(())
    }
}

/// Dissolved neutral ammonia leaving an open beaker for room air.
///
/// Room air holds no ammonia to speak of, so the equilibrium dissolved
/// concentration at the surface is zero and every mole of NH3(aq) the
/// aqueous solver measured is driving force. Spent in the same closed form
/// as the CO2 outgassing branch above — `n(t) = n0 (1 - exp(-t/tau))`,
/// `tau = V / (k_L A)` — using the same Cole & Caraco still-surface
/// [`STILL_SURFACE_K_L_M_PER_S`] and mouth area. Only the measured
/// NH3(aq) pool is offered; the ammonium buffer re-equilibrates through the
/// aqueous owner between intervals and is not invented as extra gas. Warmth
/// acts through that speciation: a warmer solution holds more of its
/// ammonia as neutral NH3, and Sander's Henry constant (`henry_lookup`)
/// gates the whole clock on the gas being a reviewed volatile.
///
/// **This is a liquid-film upper bound, not a calibrated rate.** Ammonia is
/// so soluble that real transfer is gas-film limited, and the gas-side
/// coefficient is not a reviewed number on this bench; nor is the extra
/// speed of a heated surface. The aqueous adapter that spends the parcel
/// says so with [`ammonia_film_notice`]. Parked in
/// [`Vessel::pending_nh3_transfer_mol`]; no event is emitted here.
fn ammonia_film_outflux(vessel: &mut Vessel, seconds: f64) {
    if crate::properties::henry_lookup("NH3").is_some() {
        let parked = vessel.pending_nh3_transfer_mol;
        vessel.pending_nh3_transfer_mol -= film_outflux(vessel, "NH3", parked, seconds);
    }
}

/// Dissolved hydrogen sulfide leaving an open beaker for room air.
///
/// The same film as ammonia's, and here the liquid side is the right one: the
/// gas is as sparingly soluble as carbon dioxide (0.10 against 0.034
/// mol/(L atm)), so the water's film holds it back and not the air's. Only the
/// neutral share leaves; what is over saturation bubbles off in the solve.
/// Parked in [`Vessel::pending_h2s_transfer_mol`].
fn hydrogen_sulfide_film_outflux(vessel: &mut Vessel, seconds: f64) {
    if crate::properties::henry_lookup("H2S").is_some() {
        let parked = vessel.pending_h2s_transfer_mol;
        vessel.pending_h2s_transfer_mol -= film_outflux(vessel, "H2S(aq)", parked, seconds);
    }
}

/// Moles of a dissolved gas that room air holds none of, leaving through the
/// still surface in `seconds`. `parked` is what already waits to leave (≤ 0).
///
/// Unlike CO2, a sub-floor parcel is not parked: a parked parcel holds every
/// other boundary owner (MIX, the acid/gas endpoint) shut, and the trace of
/// free base over a neutral ammonium salt would keep one parked for ever.
/// Below the floor nothing observable left.
fn film_outflux(vessel: &Vessel, dissolved: &str, parked: f64, seconds: f64) -> f64 {
    let available = vessel
        .contents
        .iter()
        .filter(|p| p.species.0 == dissolved && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum::<f64>()
        + parked.min(0.0);
    let tau_s = film_time_s(vessel.solvent_volume().0, &vessel.label);
    if !(available > 0.0 && available.is_finite() && tau_s > 0.0 && tau_s.is_finite()) {
        return 0.0;
    }
    let transfer = available * (-(-seconds / tau_s).exp_m1());
    if transfer.is_finite() && transfer - parked > CO2_TRANSFER_FLOOR_MOL {
        transfer
    } else {
        0.0
    }
}

/// Time constant of a dissolved gas leaving through the still surface, s.
fn film_time_s(volume_l: f64, label: &str) -> f64 {
    volume_l / (STILL_SURFACE_K_L_M_PER_S * free_surface_area_m2(label) * 1000.0)
}

/// Share of a wait's reaction heat still in the vessel when the wait ends.
///
/// The solver books what happened in the whole interval after the clocks have
/// run, so its heat never met the room: ammonia leaving an open beaker over a
/// day used to freeze it. The room takes a temperature difference away with
/// the time constant `C/(h·A)` of [`AmbientClock`]. Heat that came at a steady
/// rate leaves `(1 - e^-x)/x` of itself, `x = t·h·A/C`. Ammonia comes off
/// quickly at first, with the time constant of its film, and that rate is used
/// when a parcel of it is waiting to be booked.
pub fn heat_share_kept(vessel: &Vessel, seconds: f64) -> f64 {
    let capacity = ambient_thermal_mass(vessel);
    if !(seconds > 0.0 && seconds.is_finite() && capacity > 0.0)
        || !matches!(vessel.thermal_mode, ThermalMode::Adiabatic)
    {
        return 1.0;
    }
    let x = seconds * ambient_conductance_w_per_k(&vessel.label) / capacity;
    // Below this the exchange is nothing the bench could show.
    if !x.is_finite() || x < 1e-9 {
        return 1.0;
    }
    let y = if vessel.pending_nh3_transfer_mol < 0.0 {
        seconds / film_time_s(vessel.solvent_volume().0, &vessel.label)
    } else {
        0.0
    };
    share_left(x, y)
}

/// `∫₀¹ e^(-y s) e^(-x (1-s)) ds / ∫₀¹ e^(-y s) ds`: what is left of heat
/// released at a rate falling as `e^(-y s)` and lost at rate `x`.
fn share_left(x: f64, y: f64) -> f64 {
    // (1 - e^-z)/z, with its limit at 0.
    let mean = |z: f64| {
        if z.abs() < 1e-9 {
            1.0
        } else {
            -(-z).exp_m1() / z
        }
    };
    let share = if y > x {
        (-x).exp() * mean(y - x) / mean(y)
    } else {
        (-y).exp() * mean(x - y) / mean(y)
    };
    if share.is_finite() {
        share.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The typed boundary on an ammonia film parcel, emitted by the aqueous
/// owner that spends it.
pub fn ammonia_film_notice(vessel: crate::VesselId) -> Event {
    Event::not_modeled(
        vessel,
        crate::ops::NotModelledCause::ModelBoundary,
        crate::phrase::Phrase::bare(
            "not-modeled.ammonia-open-film",
            "this ammonia leaving the open beaker is a liquid-film upper bound from dissolved neutral NH3; the gas-side resistance and the faster escape from a hot surface are not modelled, so this is not a calibrated escape rate",
        ),
    )
}

/// The room, at last.
///
/// Every clock above this one is something happening INSIDE the vessel.
/// This one is the vessel sitting in a room, and it runs last because it
/// is the only one whose driving force is a temperature the others may
/// have just changed: a peroxide decomposition warms the beaker in the
/// same wait that the room then starts taking that warmth back.
///
/// Newton's law of cooling, `Q̇ = h·A·(T_room − T)`, with `h·A` from
/// [`ambient_conductance_w_per_k`] and the vessel's own heat capacity as
/// the thermal mass. It is a lumped-capacitance model: one temperature for
/// the whole vessel, no gradient through the glass and none through the
/// contents, which is the standard approximation for a small well-mixed
/// object and is stated on [`NATURAL_CONVECTION_H_W_PER_M2K`] along with
/// the radiation it leaves out.
///
/// **A sealed vessel exchanges heat too.** The seal keeps matter in; it is
/// not a vacuum flask, and the glass conducts either way. What it changes
/// is where the gas goes: cooling a sealed flask drops its pressure and
/// may condense its vapour, and the contents stay in the flask.
///
/// **A thermostatted vessel does not drift at all**, because the bath IS
/// its surroundings, and modelling a water bath as a beaker in a room
/// would be modelling it twice.
///
/// **This is not a second heat-delivery path.** `Bench::deliver_remaining_heat`
/// is what a BURNER does — a dose bounded by the apparatus's own ceiling,
/// offered in passes with the solver stack in scope. This is what a ROOM
/// does over an interval, and it exists here because `wait` has no solver
/// in scope and the room's driving force is a temperature the clocks above
/// have just changed. What the two share is everything that could
/// disagree: `Vessel::heat_capacity` for the thermal mass, and
/// `phase_route`/`solve::StateEquilibrator` for what a phase change costs.
/// Neither owns a joule the other cannot see.
pub struct AmbientClock;

impl Clock for AmbientClock {
    fn name(&self) -> &'static str {
        "ambient"
    }

    fn advance(
        &self,
        vessel: &mut Vessel,
        seconds: f64,
        ctx: &ClockContext,
        events: &mut Vec<Event>,
    ) -> Result<(), IntegrationError> {
        // Another clock may have heated the vessel since (a flame, a decay);
        // then the whole interval is the room's again.
        let conductance = ambient_conductance_w_per_k(&vessel.label);
        // The liquids dry in that time too, but after the reactions of the
        // step have had them: the stretches are only noted here.
        vessel.airings.clear();
        let airing = |vessel: &mut Vessel, seconds: f64, room: Option<(f64, f64)>| {
            if seconds > 0.0 {
                let from_k = vessel.temperature.0;
                vessel.airings.push(crate::drying::Airing {
                    seconds,
                    from_k,
                    room,
                });
            }
        };
        if !matches!(vessel.thermal_mode, ThermalMode::Adiabatic) {
            // The bath pays for what dries.
            airing(vessel, seconds, None);
            return Ok(());
        }
        let seconds = match ctx.room_heat_booked.get() {
            Some(booked) if vessel.temperature.0 == booked.left_at_k => {
                // From where it began to where the reaction and the room had it;
                // over a boil or a melt only the end is known.
                let end = booked.left_at_k;
                let lasted = booked.seconds.min(seconds);
                let evened = -(-conductance * lasted / ambient_thermal_mass(vessel)).exp_m1();
                let (from_k, towards) = match booked.began_k {
                    // Hardly any time for the glass: the reaction did it all.
                    Some(began) if evened < 0.01 => (0.5 * (began + end), 0.5 * (began + end)),
                    // What the glass draws it to so that it ends there.
                    Some(began) => (began, began + (end - began) / evened),
                    None => (end, end),
                };
                if lasted > 0.0 {
                    vessel.airings.push(crate::drying::Airing {
                        seconds: lasted,
                        from_k,
                        room: Some((conductance, towards)),
                    });
                }
                seconds - booked.seconds
            }
            _ => seconds,
        };
        if seconds <= 0.0 {
            return Ok(());
        }
        if conductance <= 0.0 {
            return Ok(());
        }
        let room = ROOM_TEMPERATURE.0;
        let from = vessel.temperature;
        let crossing = crosses_a_paid_transition(vessel, from.0, room);
        // Already the room's own temperature, to within the resolution
        // this bench narrates: nothing to exchange and nothing to say. The
        // floor is deliberately the SAME 0.01 K, so the room does not
        // silently undo a rise the bench has decided is too small to
        // mention — a gram of uranium warming itself by 6 mK in a day
        // keeps those 6 mK, and its steady state against the room is five
        // orders of magnitude below them anyway.
        if !crossing && (from.0 - room).abs() <= TEMPERATURE_EVENT_FLOOR_K {
            airing(vessel, seconds, Some((conductance, room)));
            return Ok(());
        }

        let mut scratch = Vec::new();
        let mut left = seconds;
        if crossing {
            // The steps stay as short as the vessel is quick, however long
            // the wait: a longer one would heat or chill it, for as long as
            // the phases are asked, to where a strong solution boils dry.
            let step = ambient_substep_s(seconds, ambient_thermal_mass(vessel), conductance);
            let mut walked = 0;
            while left > 1e-9 * seconds {
                let now = vessel.temperature.0;
                // With the last transition behind it the rest is plain.
                if (now - room).abs() <= TEMPERATURE_EVENT_FLOOR_K
                    || !(crosses_a_paid_transition(vessel, now, room) || holds_vapour(vessel))
                {
                    break;
                }
                let dt = if walked < MAX_AMBIENT_SUBSTEPS {
                    step
                } else {
                    step.max(seconds / MAX_AMBIENT_SUBSTEPS as f64)
                }
                .min(left);
                walked += 1;
                let capacity = ambient_thermal_mass(vessel);
                if capacity <= 0.0 {
                    break;
                }
                left -= dt;
                let heading_up = room >= now;
                // The heat the room delivers over this sub-interval does
                // not depend on the vessel's heat capacity at all —
                // `h·A·(T_room − T)·dt` is joules. What the capacity sets
                // is the TEMPERATURE that carries those joules, and the
                // temperature is how `phase_route`'s ledger is paid:
                // its budget integrates phase Cp(T) from the threshold. So the
                // excursion is deliberately not clamped at the room's own
                // temperature. Clamping it there was a bug with a tell —
                // the last tenth of a gram of dry ice went geometrically
                // rather than linearly and NEVER finished, so the beaker
                // stayed pinned at −78.5 °C for ever holding a
                // hundred-billionth of a mole.
                let excursion = now + conductance * (room - now) * dt / capacity;
                let ceiling = room.max(now) + LEDGER_EXCURSION_K;
                let floor = (room.min(now) - LEDGER_EXCURSION_K).max(0.0);
                vessel.temperature = Kelvin(excursion.clamp(floor, ceiling));
                vessel.refresh_pressure();
                settle_phases(vessel, &mut scratch);
                // Whatever no phase change absorbed was never delivered:
                // the room cannot carry a vessel past its own temperature.
                // Redo the sub-step as the plain lumped exchange it then
                // was, over whatever mass the phase change left behind —
                // which is how the beaker the last of the dry ice just
                // left starts warming on its glass rather than jumping to
                // room temperature.
                let settled = vessel.temperature.0;
                // With no transition in this sub-interval the plain exchange
                // is exact, where the straight line above is coarse.
                let untouched = settled == excursion;
                if untouched || (heading_up && settled > room) || (!heading_up && settled < room) {
                    let left = ambient_thermal_mass(vessel).max(1e-12);
                    let to = room + (now - room) * (-conductance * dt / left).exp();
                    vessel.temperature = Kelvin(to.max(0.0));
                    vessel.refresh_pressure();
                }
            }
        }
        if left > 1e-9 * seconds {
            airing(vessel, left, Some((conductance, room)));
            let from = vessel.temperature;
            // No transition in the way: the lumped capacitance has a
            // closed-form answer and a sub-stepped one would only be a
            // worse version of it.
            let capacity = ambient_thermal_mass(vessel);
            if capacity > 0.0 {
                let relax = |c: f64| room + (from.0 - room) * (-conductance * left / c).exp();
                // One Picard pass: solve with the capacity where the vessel
                // stands, then redo with the mean over the span that answer
                // implies. With a constant heat capacity the two agree
                // exactly and this is the same closed form it always was.
                let provisional = relax(capacity);
                let mean = ambient_thermal_mass_between(vessel, provisional).max(1e-12);
                let to = relax(mean);
                vessel.temperature = Kelvin(to.max(0.0));
                vessel.refresh_pressure();
            }
        }

        coalesce_substep_events(scratch, events);
        let to = vessel.temperature;
        if (to.0 - from.0).abs() > TEMPERATURE_EVENT_FLOOR_K {
            events.push(Event::TemperatureChanged {
                vessel: vessel.id,
                from,
                to,
            });
        }
        Ok(())
    }
}

pub(crate) fn settle_vessel_under_gravity(
    vessel: &mut Vessel,
    seconds: f64,
) -> Vec<CentrifugeSeparation> {
    if seconds <= 0.0 || vessel.solvent_volume().0 <= 0.0 {
        return Vec::new();
    }
    let fluid_density_kg_m3 =
        1000.0 * crate::buoyancy::liquid_density_g_per_ml(vessel).unwrap_or(1.0);
    let Ok(viscosity) = crate::properties::water_viscosity_cp(vessel.temperature.0) else {
        return Vec::new();
    };
    let dynamic_viscosity_pa_s = viscosity.value / 1000.0;
    let mut separations = Vec::new();
    // Lots retain what was added even after dissolution, reaction or transfer.
    // Only current same-species solid inventory can support particle motion.
    let physical_solids: std::collections::HashSet<_> = vessel
        .contents
        .iter()
        .filter(|portion| portion.is_physical_solid())
        .map(|portion| portion.species.clone())
        .collect();

    for lot in &mut vessel.lots {
        if lot.phase != Phase::Solid
            || !lot.moles.0.is_finite()
            || lot.moles.0 <= 0.0
            || !physical_solids.contains(&lot.species)
            || lot.suspended_fraction.unwrap_or(0.0) <= 0.0
        {
            continue;
        }
        let Some(data) = species::lookup(&lot.species) else {
            continue;
        };
        let particle_density_kg_m3 = data.density * 1000.0;
        if particle_density_kg_m3 <= fluid_density_kg_m3 {
            // Creaming needs a top-layer state; do not paint it as sediment.
            continue;
        }
        let particle_size_assumed = lot.particle_size_um.is_none();
        // Slaked-lime particles are a fine sparingly-soluble suspension, not
        // the 100 um default coarse powder: a 100 um default settles every
        // particle out of lime milk in an hour, while the manual's lime milk
        // keeps a slightly cloudy supernatant after settling. Four microns
        // leaves a small suspended fraction and a visible deposit.
        let particle_diameter_um = lot.particle_size_um.unwrap_or_else(|| {
            if lot.species.0 == "Ca(OH)2" {
                3.8
            } else {
                100.0
            }
        });
        let Ok(result) = crate::centrifuge::sediment(crate::centrifuge::SedimentationInput {
            seconds,
            path_m: 0.04,
            acceleration_m_s2: 9.806_65,
            particle_diameter_m: particle_diameter_um * 1e-6,
            particle_density_kg_m3,
            fluid_density_kg_m3,
            dynamic_viscosity_pa_s,
        }) else {
            continue;
        };
        if result.separated_fraction <= 1e-12 {
            continue;
        }
        lot.suspended_fraction =
            Some(lot.suspended_fraction.unwrap_or(1.0) * (1.0 - result.separated_fraction));
        separations.push(CentrifugeSeparation {
            species: lot.species.clone(),
            particle_diameter_um,
            particle_size_assumed,
            particle_density_kg_m3,
            terminal_speed_m_s: result.terminal_speed_m_s,
            distance_m: result.distance_m,
            separated_fraction: result.separated_fraction,
            direction: result.direction,
        });
    }
    if !separations.is_empty() {
        vessel.resolved.invalidate();
    }
    separations
}

/// One `GasProduced` per gaseous product of a rate law that advanced.
/// `extent` counts turns of the written equation, so each gas is its own
/// coefficient times that: sixty CO2 per turn is sixty times the extent.
fn push_gas_produced(
    events: &mut Vec<Event>,
    vessel: crate::VesselId,
    reaction: &crate::kinetics::KineticReaction<'_>,
    extent: crate::Moles,
    seconds: f64,
) {
    for gas in reaction
        .products()
        .filter(|term| term.phase == crate::species::Phase::Gas)
    {
        let made = crate::Moles(gas.coefficient * extent.0);
        events.push(Event::GasProduced {
            vessel,
            reaction: reaction.id.to_string(),
            species: SpeciesId::new(gas.species),
            moles: made,
            rate_moles_per_second: if seconds > 0.0 { made.0 / seconds } else { 0.0 },
        });
    }
}

#[cfg(test)]
mod tests;
