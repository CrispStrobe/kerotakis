//! Adaptive implicit integration for compiled reaction networks.
//!
//! The state seen by the ODE solver is reaction extent, in moles. Species
//! amounts are reconstructed from the initial vessel and the stoichiometric
//! matrix for every rate evaluation. This keeps conservation structural: the
//! solver cannot independently drift two species that belong to one reaction.

use std::collections::BTreeSet;
use std::ops::{Index, IndexMut};

use diffsol::{
    DenseMatrix, MatrixCommon, NalgebraLU, NalgebraMat, OdeBuilder, OdeSolverMethod,
    OdeSolverStopReason,
};

use super::{
    acid_released_per_extent, apply_coupled_extents, dissolved_oxygen_molar, is_oxygen_gas, log_kw,
    ph_after_acid, phase_moles, protonation_share, reaction_volume_litres, room_supplies,
    waits_for_solid, withdraw_phase, KineticContext, KineticReaction, Moles, Phase, RateExpression,
    ReactionNetwork, Vessel, ACID_EQUIVALENTS, DEPLETED, DISSOLVED_OXYGEN, HYDROXIDE, PROTON,
};

const DEPLETION_EVENT: f64 = DEPLETED * 10.0;
/// A reagent this close to [`DEPLETION_EVENT`] has just run out: the solve that
/// stopped there leaves it a rounding error above or below. Watched again, it
/// would stop the next solve before that has moved.
const JUST_DEPLETED: f64 = DEPLETION_EVENT * (1.0 + 1e-6);
const MAX_EVENT_RESTARTS: usize = 128;
/// Absolute tolerance on the heat the room takes, J: a microkelvin or less in
/// a millilitre of water.
const ROOM_HEAT_TOLERANCE_J: f64 = 1e-6;
/// The solve stops this far above the boiling point and starts to boil, K.
const BOIL_REACHED_K: f64 = 1e-3;
/// Water boiled away before the solve restarts with the new volume, as a
/// share of the water there.
const STEAM_SHARE: f64 = 0.1;
/// Share of the water at which boiling dry begins. From there on the state
/// model owns the steam, with what crystallises and what is left stranded.
const NEARLY_DRY: f64 = 0.1;

/// Accuracy controls for the stiff reaction-network integrator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntegrationOptions {
    pub relative_tolerance: f64,
    /// Absolute tolerance on reaction extents, in moles.
    pub absolute_tolerance_moles: f64,
    pub initial_step_seconds: f64,
}

impl Default for IntegrationOptions {
    fn default() -> Self {
        Self {
            relative_tolerance: 1e-7,
            absolute_tolerance_moles: 1e-12,
            initial_step_seconds: 1e-3,
        }
    }
}

/// Where a solve hands the vessel back before its time is up, for a caller
/// that settles phases, or the glass, in between.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct StopAt {
    /// The contents have warmed or cooled by this much, K.
    pub change_k: Option<f64>,
    /// The gas in a closed vessel of fixed volume presses this hard, Pa.
    pub pressure_pa: Option<f64>,
}

/// Diagnostics from adaptive integration.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct IntegrationStatistics {
    pub accepted_steps: usize,
    pub rejected_steps: usize,
    pub nonlinear_iterations: usize,
    pub nonlinear_failures: usize,
    pub depletion_events: usize,
    pub constrained_commits: usize,
    /// Times the implicit solver gave up mid-interval and was restarted
    /// from its last accepted state with a fresh Jacobian and a fresh
    /// failure budget. Zero on every well-behaved network; a count here
    /// is a stiff front the solver crossed in pieces, not a failure.
    pub solver_restarts: usize,
}

/// A completed state transition and its numerical diagnostics.
#[derive(Debug)]
pub struct IntegrationReport<'a> {
    pub extents: Vec<(&'a KineticReaction<'a>, Moles)>,
    pub statistics: IntegrationStatistics,
    /// Lowest and highest temperature of the contents on the way, K.
    pub temperature_range_k: (f64, f64),
    /// Seconds for which heat exchange with the room is already booked.
    pub room_seconds: f64,
    /// Heat the room took in those seconds, J.
    pub room_joules: f64,
    /// Water that boiled away on the way, mol, and its boiling point, K.
    pub steam: Option<(f64, f64)>,
    /// Seconds solved; the rest had no reaction left, unless it stopped.
    pub elapsed: f64,
    /// It handed back at one of the [`StopAt`] marks.
    pub stopped: bool,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum IntegrationError {
    #[error("integration duration must be finite and non-negative, got {0}")]
    InvalidDuration(f64),
    #[error("integration option '{name}' must be finite and positive, got {value}")]
    InvalidOption { name: &'static str, value: f64 },
    #[error("implicit integration failed for network '{network}': {detail}")]
    Solver { network: String, detail: String },
    #[error("implicit integration for network '{network}' stopped without advancing time")]
    NoProgress { network: String },
    #[error("implicit integration for network '{network}' exceeded the depletion-event limit")]
    TooManyEvents { network: String },
}

#[derive(Clone, Copy)]
struct ExtentSystem<'a> {
    vessel: &'a Vessel,
    reactions: &'a [KineticReaction<'a>],
    context: KineticContext,
    /// Species the network both makes and consumes. See [`intermediate_keys`].
    intermediates: &'a BTreeSet<(&'a str, Phase)>,
    /// Signed enthalpy per extent, J/mol, for each reaction; empty when the
    /// temperature is held (a thermostat, or a caller that books heat itself).
    enthalpies: &'a [f64],
    /// Heat conductance to the room, W/K. When positive, one state follows
    /// the extents: the joules the room has taken so far.
    room_w_per_k: f64,
    /// Predicted cooling for rates only. The room and the surface book heat separately.
    rate_cooling_k: f64,
    /// The contents boil: the temperature stands here, and heat beyond what
    /// the room takes makes steam.
    held_at_k: Option<f64>,
    oxygen: Option<WaterOxygen>,
}

/// The species a network both produces and consumes in its forward
/// directions — its intermediates.
///
/// The depletion machinery exists for REAGENTS: a species that is only
/// ever consumed must not be driven negative, so its amount is watched by
/// a root and its reactions switch off when it is gone. An intermediate is
/// the opposite case. A radical in a chain is made and eaten a million
/// times over while its population sits at nanomoles or less, and the
/// threshold that protects a reagent (ten times the depletion floor) is a
/// wall in the middle of its range: every time the population crossed it
/// the consuming steps flipped from their full rate to exactly zero — a
/// discontinuity Newton cannot cross — the solver stopped, restarted, and
/// crossed it again on the way back. The hydrogen pack spent 128 restarts
/// and seven minutes that way and never reached ignition.
///
/// So an intermediate is neither gated nor watched. Its rate goes to zero
/// with its concentration, continuously, as the rate law says it should,
/// and the `.max(0.0)` in `amount` is the only floor it needs. Reversible
/// steps are classified by their forward direction alone: a reverse
/// expression makes everything nominally producible, and would make the
/// word mean nothing.
///
/// Acid is never one, though one reaction makes it and others use it: it is a
/// stock that can run out, and a rate must stop when it does.
fn intermediate_keys<'a>(reactions: &'a [KineticReaction<'a>]) -> BTreeSet<(&'a str, Phase)> {
    let mut produced = BTreeSet::new();
    let mut consumed = BTreeSet::new();
    for reaction in reactions {
        for term in reaction.stoichiometry {
            if term.coefficient > 0.0 {
                produced.insert((term.species, term.phase));
            } else if term.coefficient < 0.0 {
                consumed.insert((term.species, term.phase));
            }
        }
    }
    produced
        .intersection(&consumed)
        .copied()
        .filter(|(species, _)| *species != PROTON)
        .collect()
}

/// Moles of a catalyst species carried in the solved aqueous speciation
/// (for example a dissolved copper-carbonate complex) rather than as a
/// separate bottle portion.
fn solution_species_moles(vessel: &Vessel, species: &str) -> f64 {
    let Some(solution) = &vessel.solution else {
        return 0.0;
    };
    let Some(kg) = solution.solvent_kg.filter(|kg| kg.is_finite() && *kg > 0.0) else {
        return 0.0;
    };
    solution
        .species
        .iter()
        .filter(|sp| sp.name == species)
        .map(|sp| sp.molality.max(0.0) * kg)
        .sum()
}

impl<'a> ExtentSystem<'a> {
    /// Number of states: the extents, the room's heat if it takes any, and the
    /// oxygen that came into the water if a reaction there uses it.
    fn states(&self) -> usize {
        self.reactions.len()
            + usize::from(self.room_w_per_k > 0.0)
            + usize::from(self.oxygen.is_some())
    }

    fn taken_by_room<X>(&self, states: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        if self.room_w_per_k > 0.0 {
            states[self.reactions.len()]
        } else {
            0.0
        }
    }

    /// Heat these extents released less what the room took, J.
    fn joules_kept<X>(&self, states: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        self.enthalpies
            .iter()
            .enumerate()
            .map(|(index, enthalpy)| -enthalpy * states[index])
            .sum::<f64>()
            - self.taken_by_room(states)
    }

    /// Pressure of the gas under a lid of fixed volume, Pa; zero elsewhere.
    fn pressure_pa<X>(&self, states: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let crate::vessel::Headspace::Sealed { volume } = self.vessel.headspace else {
            return 0.0;
        };
        if volume.0 <= 0.0 {
            return 0.0;
        }
        let made: f64 = self
            .reactions
            .iter()
            .enumerate()
            .map(|(index, reaction)| {
                let gas: f64 = reaction
                    .stoichiometry
                    .iter()
                    .filter(|term| term.phase == Phase::Gas)
                    .map(|term| term.coefficient)
                    .sum();
                gas * states[index]
            })
            .sum();
        let t = self.temperature(states);
        self.vessel.sealed_pressure_at(t)
            + made * 1000.0 * crate::constants::GAS_CONSTANT * t / volume.0
    }

    /// The rate of [`Self::joules_kept`], W.
    fn net_power<X>(&self, states: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let mut rates = vec![0.0; self.states()];
        self.rhs(states, &mut rates);
        self.joules_kept(&rates)
    }

    /// The temperature the contents reach once these extents have released
    /// their heat into them.
    fn temperature<X>(&self, extents: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        if let Some(held) = self.held_at_k {
            return held;
        }
        let start = self.vessel.temperature.0;
        let joules = self.joules_kept(extents);
        if joules == 0.0 {
            return start;
        }
        let capacity = self.vessel.heat_capacity_at(start);
        if capacity <= 0.0 {
            return start;
        }
        // One correction with the mean heat capacity over the interval. The
        // committed temperature comes from the exact inversion.
        let guess = (start + joules / capacity).max(1.0);
        let mean = self.vessel.energy_between(start, guess) / (guess - start);
        if mean.is_finite() && mean > 0.0 {
            (start + joules / mean).max(1.0)
        } else {
            guess
        }
    }

    fn amount<X>(&self, extents: &X, species: &str, phase: Phase) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let delta = self
            .reactions
            .iter()
            .enumerate()
            .flat_map(|(index, reaction)| {
                reaction
                    .stoichiometry
                    .iter()
                    .filter(move |term| term.species == species && term.phase == phase)
                    .map(move |term| term.coefficient * extents[index])
            })
            .sum::<f64>();
        (phase_moles(self.vessel, species, phase) + delta).max(0.0)
    }

    fn total_amount<X>(&self, extents: &X, species: &str) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let initial = self
            .vessel
            .contents
            .iter()
            .filter(|portion| portion.species.0 == species)
            .map(|portion| portion.moles.0)
            .sum::<f64>();
        let delta = self
            .reactions
            .iter()
            .enumerate()
            .flat_map(|(index, reaction)| {
                reaction
                    .stoichiometry
                    .iter()
                    .filter(move |term| term.species == species)
                    .map(move |term| term.coefficient * extents[index])
            })
            .sum::<f64>();
        (initial + delta).max(0.0)
    }

    /// Kw/a(H+), with the acid released by hydroxide-ordered rows since the
    /// interval began taken into account. Zero for an unsolved solution.
    fn hydroxide_activity<X>(&self, extents: &X, temperature_k: f64, litres: f64) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let Some(solution) = self.vessel.solution.as_ref() else {
            return 0.0;
        };
        let acid: f64 = self
            .reactions
            .iter()
            .enumerate()
            .filter(|(_, reaction)| {
                reaction
                    .forward
                    .orders
                    .iter()
                    .any(|term| term.species == HYDROXIDE && term.phase.is_none())
            })
            .map(|(index, reaction)| acid_released_per_extent(reaction) * extents[index])
            .sum();
        let ph = ph_after_acid(self.vessel, temperature_k, solution.ph, acid, litres);
        10f64.powf(ph + log_kw(temperature_k))
    }

    fn direction_available<X>(
        &self,
        reaction: &KineticReaction<'a>,
        extents: &X,
        forward: bool,
    ) -> bool
    where
        X: Index<usize, Output = f64>,
    {
        reaction.stoichiometry.iter().all(|term| {
            let consumed = if forward {
                term.coefficient < 0.0
            } else {
                term.coefficient > 0.0
            };
            !consumed
                || self.intermediates.contains(&(term.species, term.phase))
                || self.amount(extents, term.species, term.phase) > DEPLETION_EVENT
                || (forward
                    && is_oxygen_gas(term.species, term.phase)
                    && room_supplies(self.vessel, reaction))
        })
    }

    /// Hydrogen ion activity. A catalytic dependency does not consume acid.
    /// When the network does consume represented H+ equivalents, however, a
    /// cached initial pH is not an infinite reservoir. The activity
    /// coefficient is frozen within this kinetic step, not the activity:
    /// depletion must slow the rate itself.
    fn proton_activity<X>(&self, extents: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let initial_activity = self
            .vessel
            .solution
            .as_ref()
            .map(|solution| 10f64.powf(-solution.ph))
            .unwrap_or(0.0);
        let consumes_protons = self.reactions.iter().any(|reaction| {
            reaction
                .stoichiometry
                .iter()
                .any(|entry| entry.species == PROTON && entry.coefficient < 0.0)
        });
        let initial = phase_moles(self.vessel, PROTON, Phase::Aqueous);
        if consumes_protons && initial > 0.0 {
            initial_activity * self.amount(extents, PROTON, Phase::Aqueous) / initial
        } else {
            initial_activity
        }
    }

    fn expression_rate<X>(
        &self,
        reaction: &KineticReaction<'a>,
        expression: RateExpression<'a>,
        extents: &X,
        temperature_k: f64,
        reverse: bool,
    ) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        // BRD-023: the galvanic gate. This is the rate the integrator
        // actually uses — `KineticReaction::expression_rate` is the
        // vessel-state twin of this function and the slow clock never
        // calls it — so a protected metal has to be stopped HERE or it
        // corrodes on every substep while the verdict says it is safe.
        // The check reads the vessel as the step began: protection lasts
        // until the anode is gone, and the next `wait` is where that is
        // noticed.
        if !crate::corrosion::allows_reaction(reaction.id, self.vessel) {
            return 0.0;
        }
        if waits_for_solid(reaction.id)
            .iter()
            .any(|solid| self.amount(extents, solid, Phase::Solid) > DEPLETION_EVENT)
        {
            return 0.0;
        }
        let litres = reaction_volume_litres(self.vessel, reaction.locality);
        if litres <= 0.0 {
            return 0.0;
        }
        let selected = reaction.effective_catalyst_with(
            self.vessel,
            temperature_k,
            litres,
            self.context,
            |species| {
                let base = self.total_amount(extents, species);
                if reaction.catalysts.iter().any(|c| c.species == species) {
                    base + solution_species_moles(self.vessel, species)
                } else {
                    base
                }
            },
        );
        let activation_energy =
            selected.map_or(expression.arrhenius.activation_energy, |(catalyst, _)| {
                catalyst
                    .activation_energy
                    .min(expression.arrhenius.activation_energy)
            });
        let law = super::RateLaw {
            pre_exponential: expression.arrhenius.pre_exponential,
            temperature_exponent: expression.arrhenius.temperature_exponent,
            activation_energy,
        };
        let mut rate = reaction.pressure_dependence.map_or_else(
            || law.rate_constant(temperature_k),
            |dependence| {
                let mut species = BTreeSet::new();
                species.extend(
                    self.vessel
                        .contents
                        .iter()
                        .filter(|portion| portion.phase == Phase::Gas)
                        .map(|portion| portion.species.0.as_str()),
                );
                for candidate in self.reactions {
                    species.extend(
                        candidate
                            .stoichiometry
                            .iter()
                            .filter(|term| term.phase == Phase::Gas)
                            .map(|term| term.species),
                    );
                }
                let gas_amounts = species
                    .into_iter()
                    .map(|name| (name, self.amount(extents, name, Phase::Gas)))
                    .collect::<Vec<_>>();
                let concentration = dependence.collider().map_or(0.0, |collider| {
                    gas_amounts
                        .iter()
                        .map(|(name, amount)| amount * collider.efficiency(name) / litres)
                        .sum()
                });
                let pressure_pa = gas_amounts.iter().map(|(_, amount)| amount).sum::<f64>()
                    * 8_314.462_618
                    * temperature_k
                    / litres;
                dependence.rate_constant(law, temperature_k, concentration, pressure_pa)
            },
        );
        if reverse {
            if let Some(equilibrium) = reaction.equilibrium {
                rate /= equilibrium.concentration_equilibrium_constant(temperature_k);
            }
        }

        // The amount of metal stands for its surface; larger pieces have less.
        if let Some(metal) = super::metal_in_acid(reaction) {
            let present = self.amount(extents, metal, Phase::Solid);
            rate *= crate::metal_attack::relative_surface(self.vessel, metal, present);
        }
        if let Some((metal, oxygen_per_metal)) = super::metal_in_air(reaction) {
            let gas = self.amount(extents, "O2", Phase::Gas);
            rate *= crate::metal_attack::oxygen_transfer(
                self.vessel,
                metal,
                self.amount(extents, metal, Phase::Solid),
                1000.0 * dissolved_oxygen_molar(self.vessel, temperature_k, gas),
                oxygen_per_metal,
                temperature_k,
                self.context.mixing_tip_speed_m_s,
            ) * super::litres_per_second_to_extent(reaction, litres);
        }

        for term in expression.orders {
            let concentration = if term.species == PROTON {
                self.proton_activity(extents)
            } else if term.species == ACID_EQUIVALENTS {
                self.amount(extents, PROTON, Phase::Aqueous) / litres
            } else if let Some((held, share)) =
                protonation_share(term.species, self.proton_activity(extents), temperature_k)
            {
                share * self.amount(extents, held, Phase::Aqueous) / litres
            } else if term.species == HYDROXIDE && term.phase.is_none() {
                self.hydroxide_activity(extents, temperature_k, litres)
            } else if term.species == DISSOLVED_OXYGEN {
                dissolved_oxygen_molar(
                    self.vessel,
                    temperature_k,
                    self.amount(extents, "O2", Phase::Gas),
                )
            } else if let Some(phase) = term.phase {
                self.amount(extents, term.species, phase) / litres
            } else {
                self.total_amount(extents, term.species) / litres
            };
            if concentration <= 0.0 || !concentration.is_finite() {
                return 0.0;
            }
            rate *= concentration.powf(term.order);
        }
        if let Some((_, activity)) = selected {
            rate *= activity;
        }
        if rate.is_finite() {
            rate
        } else {
            0.0
        }
    }

    fn rhs<X, Y>(&self, extents: &X, output: &mut Y)
    where
        X: Index<usize, Output = f64>,
        Y: IndexMut<usize, Output = f64>,
    {
        let temperature_k = self.temperature(extents);
        self.rhs_at(extents, temperature_k, output);
        if self.room_w_per_k > 0.0 {
            output[self.reactions.len()] =
                self.room_w_per_k * (temperature_k - crate::clock::ROOM_TEMPERATURE.0);
        }
    }

    /// The rates at a temperature given separately from the extents.
    fn rhs_at<X, Y>(&self, extents: &X, temperature_k: f64, output: &mut Y)
    where
        X: Index<usize, Output = f64>,
        Y: IndexMut<usize, Output = f64>,
    {
        let temperature_k = temperature_k - self.rate_cooling_k;
        for (index, reaction) in self.reactions.iter().enumerate() {
            if !reaction.in_validity_domain(self.vessel, temperature_k) {
                output[index] = 0.0;
                continue;
            }
            let forward = if self.direction_available(reaction, extents, true) {
                self.expression_rate(reaction, reaction.forward, extents, temperature_k, false)
            } else {
                0.0
            };
            let reverse = reaction
                .reverse
                .filter(|_| self.direction_available(reaction, extents, false))
                .map(|expression| {
                    self.expression_rate(reaction, expression, extents, temperature_k, true)
                })
                .unwrap_or(0.0);
            output[index] =
                (forward - reverse) * reaction_volume_litres(self.vessel, reaction.locality);
        }
        self.share_oxygen(extents, temperature_k, output);
    }

    /// Slow the reactions under water to the oxygen that is dissolved there, and
    /// let the air replace it. All of them are first order in oxygen and are
    /// written for air-saturated water, so one factor serves them all.
    fn share_oxygen<X, Y>(&self, states: &X, temperature_k: f64, output: &mut Y)
    where
        X: Index<usize, Output = f64>,
        Y: IndexMut<usize, Output = f64>,
    {
        let Some(water) = self.oxygen else {
            return;
        };
        let saturated = self.saturated_oxygen(states, temperature_k, water.litres);
        let dissolved = self.oxygen_in_water(states).max(0.0);
        let share = if saturated > 0.0 {
            dissolved / saturated
        } else {
            0.0
        };
        for (index, reaction) in self.reactions.iter().enumerate() {
            if oxygen_used_under_water(reaction) > 0.0 && output[index] > 0.0 {
                output[index] *= share;
            }
        }
        output[water.state] = water.exchange_per_s * (saturated - dissolved);
    }

    /// What the water would hold in equilibrium with the gas over it, mol.
    fn saturated_oxygen<X>(&self, states: &X, temperature_k: f64, litres: f64) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        let gas = self.amount(states, "O2", Phase::Gas);
        dissolved_oxygen_molar(self.vessel, temperature_k, gas) * litres
    }

    /// Dissolved at the start, plus what came through the surface, less what the
    /// reactions took, mol.
    fn oxygen_in_water<X>(&self, states: &X) -> f64
    where
        X: Index<usize, Output = f64>,
    {
        self.oxygen.map_or(0.0, |water| {
            let used: f64 = self
                .reactions
                .iter()
                .enumerate()
                .map(|(index, reaction)| oxygen_used_under_water(reaction) * states[index])
                .sum();
            water.start + states[water.state] - used
        })
    }

    fn rhs_values<X>(&self, extents: &X) -> Vec<f64>
    where
        X: Index<usize, Output = f64>,
    {
        let mut values = vec![0.0; self.states()];
        self.rhs(extents, &mut values);
        values.truncate(self.reactions.len());
        values
    }

    /// The finite-difference step along `vector`, sized by the SPECIES the
    /// probe moves rather than by the extents it moves them through.
    ///
    /// The state is reaction extent, and at the start of every interval
    /// every extent is zero — so a step sized from `(1 + ‖ξ‖∞)` is an
    /// absolute √ε mol, about 1.5e-8 mol, for every column alike. In a
    /// radical chain the species span nine orders of magnitude at once: a
    /// probe of that size is a rounding error to the fuel and a hundred
    /// times the whole population of a nanomole radical. The column for a
    /// step that consumes the radical is then a secant across its entire
    /// range, Newton is handed a Jacobian that is wrong where it matters
    /// most, and the hydrogen pack exhausted its failure budget 2.7 µs into
    /// ignition (BRD-041's report).
    ///
    /// Sized instead so that no species amount the probe touches moves by
    /// more than √ε of itself: the tightest-constrained species sets the
    /// step, which is the classical optimum for that species' derivative,
    /// and the entries the fuel contributes — smaller by the same ratio —
    /// carry noise of order √ε relative to the entries that govern the
    /// Newton iteration. A probe bounded this way also never crosses zero,
    /// so the `.max(0.0)` clamp in `amount` is never linearised across.
    /// Depleted species floor at the depletion threshold, where the rate
    /// gate has already zeroed their reactions.
    fn probe_step<X, V>(&self, extents: &X, vector: &V) -> Option<f64>
    where
        X: Index<usize, Output = f64>,
        V: Index<usize, Output = f64>,
    {
        let mut tightest = f64::INFINITY;
        for (index, reaction) in self.reactions.iter().enumerate() {
            let along = vector[index].abs();
            if along == 0.0 || !along.is_finite() {
                continue;
            }
            for term in reaction.stoichiometry {
                let coefficient = term.coefficient.abs();
                if coefficient == 0.0 {
                    continue;
                }
                let amount = self
                    .amount(extents, term.species, term.phase)
                    .max(DEPLETION_EVENT);
                tightest = tightest.min(amount / (along * coefficient));
            }
        }
        if let Some(water) = self.oxygen {
            let along = vector[water.state].abs();
            if along > 0.0 && along.is_finite() {
                let amount = self.oxygen_in_water(extents).max(DEPLETION_EVENT);
                tightest = tightest.min(amount / along);
            }
        }
        tightest.is_finite().then(|| tightest * f64::EPSILON.sqrt())
    }

    fn jacobian_vector<X, V, Y>(&self, extents: &X, vector: &V, output: &mut Y)
    where
        X: Index<usize, Output = f64>,
        V: Index<usize, Output = f64>,
        Y: IndexMut<usize, Output = f64>,
    {
        let n = self.reactions.len();
        let v_norm = (0..self.states())
            .map(|i| vector[i].abs())
            .fold(0.0, f64::max);
        if v_norm == 0.0 || !v_norm.is_finite() {
            for i in 0..self.states() {
                output[i] = 0.0;
            }
            return;
        }
        let states = self.states();
        let epsilon = self.probe_step(extents, vector).unwrap_or_else(|| {
            // A direction touching only reactions with no stoichiometry
            // has nothing to scale by; the old absolute step is as good
            // as anything there.
            let x_norm = (0..n).map(|i| extents[i].abs()).fold(0.0, f64::max);
            f64::EPSILON.sqrt() * (1.0 + x_norm) / v_norm
        });
        let perturbed = (0..states)
            .map(|i| extents[i] + epsilon * vector[i])
            .collect::<Vec<_>>();
        let temperature_k = self.temperature(extents);
        let rates_at = |x: &Vec<f64>, t: f64| {
            let mut values = vec![0.0; states];
            self.rhs_at(x, t, &mut values);
            values
        };
        let here: Vec<f64> = (0..states).map(|i| extents[i]).collect();
        let oxygen = self.oxygen.map(|water| water.state);
        let base = rates_at(&here, temperature_k);
        let shifted = rates_at(&perturbed, temperature_k);
        for i in (0..n).chain(oxygen) {
            output[i] = (shifted[i] - base[i]) / epsilon;
        }
        // Reaction heat, by the chain rule and with a probe of its own. The
        // extent probe can be 1e-19 mol, whose warming is lost in the
        // rounding of a temperature near 300 K; differencing through it gave
        // noise of any size, and neat peroxide on a catalyst could not take
        // its first step.
        // While the contents boil, heat does not move the temperature.
        let joules = if self.held_at_k.is_some() {
            0.0
        } else {
            self.joules_kept(vector)
        };
        let capacity = self.vessel.heat_capacity_at(temperature_k);
        if self.room_w_per_k > 0.0 {
            output[n] = if capacity > 0.0 {
                self.room_w_per_k * joules / capacity
            } else {
                0.0
            };
        }
        if joules != 0.0 && capacity > 0.0 {
            let probe_k = temperature_k * f64::EPSILON.sqrt();
            let warmer = rates_at(&here, temperature_k + probe_k);
            for i in (0..n).chain(oxygen) {
                output[i] += (warmer[i] - base[i]) / probe_k * joules / capacity;
            }
        }
    }
}

/// The oxygen dissolved in the water, when a reaction there can use it. One
/// state follows what has come in through the surface.
#[derive(Clone, Copy)]
struct WaterOxygen {
    state: usize,
    litres: f64,
    /// Dissolved at the start, mol.
    start: f64,
    /// Share of the shortfall that the surface makes good, 1/s.
    exchange_per_s: f64,
}

/// Oxygen a reaction in the water takes per extent, mol.
fn oxygen_used_under_water(reaction: &KineticReaction<'_>) -> f64 {
    if reaction.locality != super::Locality::Bulk(Phase::Aqueous) {
        return 0.0;
    }
    reaction
        .stoichiometry
        .iter()
        .filter(|term| is_oxygen_gas(term.species, term.phase))
        .map(|term| (-term.coefficient).max(0.0))
        .sum()
}

/// What the water would hold in equilibrium with the gas over it, mol.
fn dissolved_oxygen_in(vessel: &Vessel) -> f64 {
    dissolved_oxygen_molar(
        vessel,
        vessel.temperature.0,
        phase_moles(vessel, "O2", Phase::Gas),
    ) * vessel.liquid_volume().0
}

/// The oxygen state a solve starts from; none if nothing here can use it.
fn water_oxygen(
    vessel: &Vessel,
    reactions: &[KineticReaction<'_>],
    context: KineticContext,
) -> Option<WaterOxygen> {
    let full = dissolved_oxygen_in(vessel);
    let used = || {
        reactions
            .iter()
            .zip(reachable_reactions(vessel, reactions))
            .any(|(reaction, reachable)| reachable && oxygen_used_under_water(reaction) > 0.0)
    };
    (full > 0.0 && used()).then(|| WaterOxygen {
        state: 0,
        litres: vessel.liquid_volume().0,
        // Never quite empty, or the solve would see no reaction to run.
        start: full * (1.0 - vessel.oxygen_deficit).clamp(1e-6, 1.0),
        exchange_per_s: oxygen_exchange_per_s(vessel, context),
    })
}

fn oxygen_exchange_per_s(vessel: &Vessel, context: KineticContext) -> f64 {
    let litres = vessel.liquid_volume().0;
    if litres <= 0.0 {
        return 0.0;
    }
    let through_surface = crate::clock::surface_transfer_m3_per_s(
        vessel,
        super::OXYGEN_DIFFUSIVITY_M2_PER_S,
        context.mixing_tip_speed_m_s,
    );
    let over_metal =
        crate::metal_attack::transfer_over_wet_metal(vessel, super::OXYGEN_DIFFUSIVITY_M2_PER_S);
    (through_surface + over_metal) * 1000.0 / litres
}

/// Spend `joules` on steam, as far as the liquid water goes, and add it to
/// what has boiled so far.
fn boil_off(vessel: &mut Vessel, joules: &mut f64, steam: &mut Option<(f64, f64)>, boiling_k: f64) {
    let water = phase_moles(vessel, "water", Phase::Liquid);
    let gone = (*joules / crate::states::WATER_H_VAP).clamp(0.0, water);
    *joules -= gone * crate::states::WATER_H_VAP;
    withdraw_phase(vessel, "water", Phase::Liquid, gone);
    *steam = Some((steam.map_or(0.0, |(before, _)| before) + gone, boiling_k));
}

/// Clear extents that are the linear solver's rounding, not chemistry: below
/// the absolute tolerance, on a reaction whose reagents were not there or
/// which stood still although they were (iron beside the zinc that guards it).
///
/// The commit bounds the whole step by its most overdrawn reagent. Noise of
/// 1e-27 mol on peroxide decomposition, in a vessel with no peroxide, is an
/// overdraft of an empty shelf: the bound was zero, and three days of rusting
/// computed correctly beside it were thrown away. Whether that happened hung
/// on the sign of the noise.
///
/// A reaction whose reagents are neither here nor made by another reaction
/// here has no extent of any size. The solve's rounding can exceed the
/// tolerance, and committing it put 4e-11 mol of iron(III) into a beaker that
/// never held iron.
fn drop_noise_extents(system: &ExtentSystem<'_>, tolerance: f64, extents: &mut [f64]) {
    let start = vec![0.0; extents.len()];
    let reachable = reachable_reactions(system.vessel, system.reactions);
    let rates = system.rhs_values(&vec![0.0; system.states()]);
    for (((reaction, extent), reachable), rate) in system
        .reactions
        .iter()
        .zip(extents)
        .zip(reachable)
        .zip(rates)
    {
        if !reachable {
            *extent = 0.0;
            continue;
        }
        let could_run = if *extent > 0.0 {
            system.direction_available(reaction, &start, true)
        } else {
            reaction.reverse.is_some() && system.direction_available(reaction, &start, false)
        };
        if extent.abs() <= tolerance && (!could_run || rate == 0.0) {
            *extent = 0.0;
        }
    }
}

/// Which reactions could run at all from what the vessel holds, alone or fed
/// by the products of the others.
fn reachable_reactions(vessel: &Vessel, reactions: &[KineticReaction<'_>]) -> Vec<bool> {
    let mut made: BTreeSet<(&str, Phase)> = BTreeSet::new();
    let mut reachable = vec![false; reactions.len()];
    loop {
        let mut grew = false;
        for (reaction, reachable) in reactions.iter().zip(reachable.iter_mut()) {
            for sign in [-1.0, 1.0] {
                if sign > 0.0 && reaction.reverse.is_none() && reaction.equilibrium.is_none() {
                    continue;
                }
                let supplied = |term: &super::StoichiometricTerm| {
                    term.coefficient * sign <= 0.0
                        || made.contains(&(term.species, term.phase))
                        || phase_moles(vessel, term.species, term.phase) > 0.0
                        || is_oxygen_gas(term.species, term.phase)
                };
                if !reaction.stoichiometry.iter().all(supplied) {
                    continue;
                }
                *reachable = true;
                for term in reaction.stoichiometry {
                    if term.coefficient * sign < 0.0 {
                        grew |= made.insert((term.species, term.phase));
                    }
                }
            }
        }
        if !grew {
            return reachable;
        }
    }
}

fn consumed_keys<'a>(
    vessel: &Vessel,
    reactions: &'a [KineticReaction<'a>],
    intermediates: &BTreeSet<(&'a str, Phase)>,
) -> Vec<(&'a str, Phase)> {
    let mut keys = Vec::new();
    for reaction in reactions {
        for term in reaction.stoichiometry {
            let can_be_consumed =
                term.coefficient < 0.0 || (term.coefficient > 0.0 && reaction.reverse.is_some());
            if can_be_consumed
                && !intermediates.contains(&(term.species, term.phase))
                && phase_moles(vessel, term.species, term.phase) > JUST_DEPLETED
                && !keys.contains(&(term.species, term.phase))
            {
                keys.push((term.species, term.phase));
            }
        }
    }
    keys
}

fn validate_options(options: IntegrationOptions) -> Result<(), IntegrationError> {
    for (name, value) in [
        ("relative_tolerance", options.relative_tolerance),
        ("absolute_tolerance_moles", options.absolute_tolerance_moles),
        ("initial_step_seconds", options.initial_step_seconds),
    ] {
        if !value.is_finite() || value <= 0.0 {
            return Err(IntegrationError::InvalidOption { name, value });
        }
    }
    Ok(())
}

/// Advance a network with adaptive, variable-order BDF integration.
pub fn advance_network_with_options<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    options: IntegrationOptions,
) -> Result<IntegrationReport<'a>, IntegrationError> {
    advance_network_with_context_and_options(
        vessel,
        seconds,
        network,
        options,
        KineticContext::default(),
    )
}

/// Advance a network with explicit mechanical conditions for the interval.
pub fn advance_network_with_context_and_options<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    options: IntegrationOptions,
    context: KineticContext,
) -> Result<IntegrationReport<'a>, IntegrationError> {
    advance_network_with_heats(
        vessel,
        seconds,
        network,
        options,
        context,
        &[],
        0.0,
        false,
        StopAt::default(),
    )
}

/// As [`advance_network_with_context_and_options`], with each reaction's
/// enthalpy changing the temperature inside the solve and in the vessel, and
/// the room exchanging heat with it at `room_w_per_k` (zero for none).
///
/// The exchange stops with the last reaction; `room_seconds` says when, and
/// the rest of the interval is the caller's.
///
/// With `water_boils`, open water stops warming at its boiling point and the
/// further heat turns it into steam, which leaves the vessel.
#[allow(clippy::too_many_arguments)]
pub(super) fn advance_network_with_heats<'a>(
    vessel: &mut Vessel,
    seconds: f64,
    network: &'a ReactionNetwork<'a>,
    options: IntegrationOptions,
    context: KineticContext,
    enthalpies: &[f64],
    room_w_per_k: f64,
    water_boils: bool,
    stop: StopAt,
) -> Result<IntegrationReport<'a>, IntegrationError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(IntegrationError::InvalidDuration(seconds));
    }
    validate_options(options)?;
    if seconds == 0.0 || network.reactions.is_empty() {
        return Ok(IntegrationReport {
            extents: Vec::new(),
            statistics: IntegrationStatistics::default(),
            temperature_range_k: (vessel.temperature.0, vessel.temperature.0),
            room_seconds: 0.0,
            room_joules: 0.0,
            steam: None,
            elapsed: 0.0,
            stopped: false,
        });
    }

    // The solver's error norm is a mean over all its states. A row that cannot
    // run here would loosen the tolerance of those that can.
    let awake: Vec<usize> = reachable_reactions(vessel, network.reactions)
        .into_iter()
        .enumerate()
        .filter_map(|(index, reachable)| reachable.then_some(index))
        .collect();
    if awake.len() < network.reactions.len() {
        let reactions: Vec<_> = awake.iter().map(|i| network.reactions[*i]).collect();
        let heats: Vec<f64> = awake
            .iter()
            .filter_map(|i| enthalpies.get(*i).copied())
            .collect();
        let part = ReactionNetwork {
            id: network.id,
            reactions: &reactions,
        };
        let report = advance_network_with_heats(
            vessel,
            seconds,
            &part,
            options,
            context,
            &heats,
            room_w_per_k,
            water_boils,
            stop,
        )?;
        let extents = report
            .extents
            .iter()
            .filter_map(|(reaction, extent)| {
                let index = reactions.iter().position(|r| std::ptr::eq(r, *reaction))?;
                Some((&network.reactions[awake[index]], *extent))
            })
            .collect();
        return Ok(IntegrationReport {
            extents,
            statistics: report.statistics,
            temperature_range_k: report.temperature_range_k,
            room_seconds: report.room_seconds,
            room_joules: report.room_joules,
            steam: report.steam,
            elapsed: report.elapsed,
            stopped: report.stopped,
        });
    }

    let came_in_at = vessel.temperature.0;
    let mut stopped = false;
    let mut room_joules = 0.0;
    let boils_at = |vessel: &Vessel, dry_mol: f64| {
        (water_boils && phase_moles(vessel, "water", Phase::Liquid) > dry_mol)
            .then(|| crate::solve::open_water_boils_at(vessel))
            .flatten()
    };
    let mut dry_mol = NEARLY_DRY * phase_moles(vessel, "water", Phase::Liquid);
    let mut steam: Option<(f64, f64)> = None;
    // Heat for steam that is not yet spent; slightly negative when the
    // boiling point was reached by rounding.
    let mut steam_joules = 0.0;
    let mut stopped_boiling = false;
    let mut range = (vessel.temperature.0, vessel.temperature.0);
    let mut elapsed = 0.0;
    let mut totals = vec![0.0; network.reactions.len()];
    let mut statistics = IntegrationStatistics::default();
    let intermediates = intermediate_keys(network.reactions);
    // OPT-5: hoist allocations outside the event-restart loop
    let mut deltas_buf: Vec<(&str, Phase, f64)> = Vec::new();
    let mut proposed_buf = vec![0.0; network.reactions.len()];

    let cooling = &crate::drying::SurfaceCooling::predict(vessel, room_w_per_k, seconds);
    for _ in 0..MAX_EVENT_RESTARTS {
        let remaining = seconds - elapsed;
        if remaining <= seconds.max(1.0) * f64::EPSILON {
            break;
        }
        if network
            .reactions
            .iter()
            .all(|reaction| reaction_volume_litres(vessel, reaction.locality) <= 0.0)
        {
            break;
        }
        // A reaction can make most of the water.
        let water_now = phase_moles(vessel, "water", Phase::Liquid);
        dry_mol = dry_mol.max(0.1 * NEARLY_DRY * water_now);
        let boiling_k = boils_at(vessel, dry_mol);
        if let Some(k) = boiling_k.filter(|k| vessel.temperature.0 > *k) {
            // It came in superheated, or less is dissolved than before and the
            // boiling point fell.
            steam_joules += vessel.energy_between(k, vessel.temperature.0);
            vessel.temperature = crate::units::Kelvin(k);
            boil_off(vessel, &mut steam_joules, &mut steam, k);
        }
        let mut system = ExtentSystem {
            vessel,
            reactions: network.reactions,
            context,
            intermediates: &intermediates,
            enthalpies,
            room_w_per_k,
            rate_cooling_k: 0.0,
            held_at_k: None,
            oxygen: None,
        };
        system.oxygen =
            water_oxygen(system.vessel, network.reactions, context).map(|water| WaterOxygen {
                state: system.states(),
                ..water
            });
        let states = system.states();
        let zero = vec![0.0; states];
        if let Some(k) = boiling_k {
            let there = (vessel.temperature.0 - k).abs() <= 2.0 * BOIL_REACHED_K;
            if there && !stopped_boiling && system.net_power(&zero) > 0.0 {
                system.held_at_k = Some(k);
            }
        }
        let boiling = system.held_at_k.is_some();
        if system
            .rhs_values(&zero)
            .iter()
            .all(|rate| rate.abs() <= 1e-18)
        {
            break;
        }
        let monitored = consumed_keys(system.vessel, network.reactions, &intermediates);

        // The independent variable starts again at zero on every restart.
        // Rates and their Jacobian must see the same point in the wait.
        let rate_system = move |time| ExtentSystem {
            rate_cooling_k: if boiling {
                0.0
            } else {
                cooling.at(elapsed + time)
            },
            ..system
        };
        let root_system = system;
        // A network of nothing but intermediates has no reagent to watch;
        // diffsol still wants a root function, so it gets one that never
        // fires.
        let watched = monitored.len().max(1);
        // Free: the boiling point. Boiling: the end of the surplus of heat,
        // and enough steam gone to change the volume.
        let marks = watched
            + match boiling_k {
                Some(_) if boiling => 2,
                Some(_) => 1,
                None => 0,
            };
        let pressure_limit = stop
            .pressure_pa
            .filter(|limit| system.pressure_pa(&zero) < *limit);
        let root_count =
            marks + usize::from(stop.change_k.is_some()) + usize::from(pressure_limit.is_some());
        let batch_joules = STEAM_SHARE * water_now * crate::states::WATER_H_VAP - steam_joules;
        let initial_step = options.initial_step_seconds.min(remaining);
        let problem = OdeBuilder::<NalgebraMat<f64>>::new()
            .h0(initial_step)
            .rtol(options.relative_tolerance)
            .atol(
                (0..states)
                    .map(|index| {
                        if index == network.reactions.len() && room_w_per_k > 0.0 {
                            ROOM_HEAT_TOLERANCE_J
                        } else {
                            options.absolute_tolerance_moles
                        }
                    })
                    .collect::<Vec<_>>(),
            )
            .rhs_implicit(
                move |x, _parameters, time, output| rate_system(time).rhs(x, output),
                move |x, _parameters, time, vector, output| {
                    rate_system(time).jacobian_vector(x, vector, output);
                },
            )
            .root(
                move |x, _parameters, _time, output| {
                    if monitored.is_empty() {
                        output[0] = 1.0;
                    }
                    for (index, (species, phase)) in monitored.iter().enumerate() {
                        output[index] = root_system.amount(x, species, *phase) - DEPLETION_EVENT;
                    }
                    if boiling {
                        output[watched] = root_system.net_power(x);
                        output[watched + 1] = batch_joules - root_system.joules_kept(x);
                    } else if let Some(k) = boiling_k {
                        output[watched] = k + BOIL_REACHED_K - root_system.temperature(x);
                    }
                    let mut mark = marks;
                    if let Some(change) = stop.change_k {
                        output[mark] = change - (root_system.temperature(x) - came_in_at).abs();
                        mark += 1;
                    }
                    if let Some(limit) = pressure_limit {
                        output[mark] = 1.0 - root_system.pressure_pa(x) / limit;
                    }
                },
                root_count,
            )
            .init(
                |_parameters, _time, output| {
                    for index in 0..states {
                        output[index] = 0.0;
                    }
                },
                states,
            )
            .build()
            .map_err(|error| IntegrationError::Solver {
                network: network.id.to_string(),
                detail: error.to_string(),
            })?;
        // diffsol counts nonlinear-solver failures CUMULATIVELY over one
        // solve and aborts at fifty by default. A step-size cut after a
        // Newton failure is the ordinary way an implicit solver walks an
        // ignition front — hundreds of them across a chain-branching
        // explosion is a solver working, not a solver failing — so the
        // hydrogen pack died at 6 µs with every step converging. The
        // budget is raised to a bound that only a genuinely stuck solve
        // reaches; a stuck solve still ends, in the restart path below.
        let mut problem = problem;
        problem.ode_options.max_nonlinear_solver_failures = 100_000;
        // An enzyme in neat peroxide starts at 5e6 mol/s. A first step that
        // meets the tolerance is then about 1e-14 s, under diffsol's default
        // floor of 1e-13 s, and self-heating leaves no slack above it.
        problem.ode_options.min_timestep = 1e-20;
        let mut solver =
            problem
                .bdf::<NalgebraLU<f64>>()
                .map_err(|error| IntegrationError::Solver {
                    network: network.id.to_string(),
                    detail: error.to_string(),
                })?;
        // A solve that dies mid-interval still holds its last ACCEPTED
        // state. Committing that state and starting a fresh solver from
        // it — new Jacobian, new failure budget, new step size — is the
        // same move the depletion events already make, and it turns a
        // stiff front the solver could not cross in one breath into one
        // it crosses in several. Only a solve that made no progress at all
        // is a real failure, and it is reported as one.
        let (stop_reason, failure) = match solver.solve(remaining) {
            Ok((path, _, reason)) => {
                for column in 0..path.ncols() {
                    let state = path.column(column);
                    let k = system.temperature(&state);
                    range = (range.0.min(k), range.1.max(k));
                }
                (reason, None)
            }
            Err(error) => (OdeSolverStopReason::InternalTimestep, Some(error)),
        };
        let solver_statistics = solver.get_statistics();
        statistics.accepted_steps += solver_statistics.number_of_steps;
        statistics.rejected_steps += solver_statistics.number_of_error_test_failures;
        statistics.nonlinear_iterations += solver_statistics.number_of_nonlinear_solver_iterations;
        statistics.nonlinear_failures += solver_statistics.number_of_nonlinear_solver_fails;

        for (slot, index) in proposed_buf.iter_mut().zip(0..) {
            *slot = solver.state().y[index];
        }
        let water = system.oxygen;
        let came_in = water.map_or(0.0, |water| solver.state().y[water.state]);
        let taken_by_room = if room_w_per_k > 0.0 {
            solver.state().y[network.reactions.len()]
        } else {
            0.0
        };
        if !taken_by_room.is_finite() || proposed_buf.iter().any(|extent| !extent.is_finite()) {
            return Err(IntegrationError::Solver {
                network: network.id.to_string(),
                detail: "solver returned a non-finite reaction extent".to_string(),
            });
        }
        drop_noise_extents(&system, options.absolute_tolerance_moles, &mut proposed_buf);
        let advanced = match stop_reason {
            OdeSolverStopReason::RootFound(time, _) => time,
            OdeSolverStopReason::TstopReached => remaining,
            OdeSolverStopReason::InternalTimestep => solver.state().t,
        };
        // Both values own closures borrowing the vessel snapshot. End those
        // borrows before committing the calculated transition.
        drop(solver);
        drop(problem);

        let accepted_fraction = apply_coupled_extents(
            vessel,
            network.reactions,
            &proposed_buf,
            &mut deltas_buf,
            &intermediates,
        );
        if accepted_fraction < 1.0 {
            statistics.constrained_commits += 1;
        }
        for (total, extent) in totals.iter_mut().zip(proposed_buf.iter()) {
            *total += extent * accepted_fraction;
        }
        let joules: f64 = enthalpies
            .iter()
            .zip(proposed_buf.iter())
            .map(|(enthalpy, extent)| -enthalpy * extent * accepted_fraction)
            .sum::<f64>()
            - taken_by_room;
        room_joules += taken_by_room;
        let root = match stop_reason {
            OdeSolverStopReason::RootFound(_, index) if index >= watched => Some(index - watched),
            _ => None,
        };
        stopped_boiling = boiling && root == Some(0);
        stopped = root.is_some_and(|index| index + watched >= marks);
        if let (true, Some(k)) = (boiling, boiling_k) {
            steam_joules += joules;
            boil_off(vessel, &mut steam_joules, &mut steam, k);
        } else if joules != 0.0 {
            let next = vessel.temperature_after(joules);
            if next.is_finite() && next > 0.0 {
                vessel.temperature = crate::units::Kelvin(next);
                if let (Some(0), Some(k)) = (root, boiling_k) {
                    steam_joules += vessel.energy_between(k, next);
                    vessel.temperature = crate::units::Kelvin(k);
                }
                let reached = vessel.temperature.0;
                range = (range.0.min(reached), range.1.max(reached));
            }
        }

        if let Some(water) = water {
            let used: f64 = network
                .reactions
                .iter()
                .zip(proposed_buf.iter())
                .map(|(reaction, extent)| oxygen_used_under_water(reaction) * extent)
                .sum();
            let left = water.start + came_in - used * accepted_fraction;
            let full = dissolved_oxygen_in(vessel);
            vessel.oxygen_deficit = if full > 0.0 {
                (1.0 - left / full).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }

        if matches!(stop_reason, OdeSolverStopReason::RootFound(_, _)) {
            statistics.depletion_events += 1;
        }
        if let Some(error) = failure {
            if advanced <= remaining.max(1.0) * f64::EPSILON {
                return Err(IntegrationError::Solver {
                    network: network.id.to_string(),
                    detail: error.to_string(),
                });
            }
            statistics.solver_restarts += 1;
        }
        if advanced <= remaining.max(1.0) * f64::EPSILON {
            return Err(IntegrationError::NoProgress {
                network: network.id.to_string(),
            });
        }
        elapsed += advanced;
        if stopped || matches!(stop_reason, OdeSolverStopReason::TstopReached) {
            break;
        }
    }

    if elapsed < seconds
        && statistics.depletion_events + statistics.solver_restarts >= MAX_EVENT_RESTARTS
    {
        return Err(IntegrationError::TooManyEvents {
            network: network.id.to_string(),
        });
    }

    // With nothing left that uses it, the water fills up with oxygen again.
    if vessel.oxygen_deficit > 0.0 && !stopped {
        let left = vessel.oxygen_deficit
            * (-oxygen_exchange_per_s(vessel, context) * (seconds - elapsed).max(0.0)).exp();
        vessel.oxygen_deficit = if left > 1e-6 { left } else { 0.0 };
    }

    // Heat the last of the water did not need, or the rounding above.
    if steam_joules != 0.0 {
        let next = vessel.temperature_after(steam_joules);
        if next.is_finite() && next > 0.0 {
            vessel.temperature = crate::units::Kelvin(next);
            range.1 = range.1.max(next);
        }
    }

    let extents = network
        .reactions
        .iter()
        .zip(totals)
        .filter(|(_, extent)| extent.abs() > 0.0)
        .map(|(reaction, extent)| (reaction, Moles(extent)))
        .collect();
    Ok(IntegrationReport {
        extents,
        statistics,
        temperature_range_k: range,
        room_seconds: if room_w_per_k > 0.0 { elapsed } else { 0.0 },
        room_joules,
        steam,
        elapsed,
        stopped,
    })
}

// ──────────────────────────────────────────────────────────────────────
// Public API for external integrators (e.g. kerotakis-sundials)
// ──────────────────────────────────────────────────────────────────────

/// Evaluate the extent-space RHS for a reaction network at the given extents.
///
/// `extents` and `output` must both have length `network.reactions.len()`.
/// Each `output[i]` receives d(extent_i)/dt in mol/s.
///
/// This is the same RHS used by the built-in diffsol integrator, exposed so
/// alternative backends can produce identical trajectories.
pub fn extent_rhs(
    vessel: &Vessel,
    network: &ReactionNetwork<'_>,
    extents: &[f64],
    output: &mut [f64],
) {
    let intermediates = intermediate_keys(network.reactions);
    let system = ExtentSystem {
        vessel,
        reactions: network.reactions,
        context: KineticContext::default(),
        intermediates: &intermediates,
        enthalpies: &[],
        room_w_per_k: 0.0,
        rate_cooling_k: 0.0,
        held_at_k: None,
        oxygen: None,
    };
    let ext_vec: Vec<f64> = extents.to_vec();
    let mut out_vec = output.to_vec();
    system.rhs(&ext_vec, &mut out_vec);
    output.copy_from_slice(&out_vec);
}

/// Return the (species, phase) keys that can be consumed by the network from
/// the current vessel state. External integrators use these for root-finding
/// (depletion detection).
pub fn consumable_keys<'a>(
    vessel: &'a Vessel,
    network: &'a ReactionNetwork<'a>,
) -> Vec<(&'a str, Phase)> {
    let intermediates = intermediate_keys(network.reactions);
    consumed_keys(vessel, network.reactions, &intermediates)
}

/// Compute the amount of a species in a given phase after applying reaction
/// extents to the vessel snapshot.
pub fn amount_at_extents(
    vessel: &Vessel,
    network: &ReactionNetwork<'_>,
    extents: &[f64],
    species: &str,
    phase: Phase,
) -> f64 {
    let intermediates = intermediate_keys(network.reactions);
    let system = ExtentSystem {
        vessel,
        reactions: network.reactions,
        context: KineticContext::default(),
        intermediates: &intermediates,
        enthalpies: &[],
        room_w_per_k: 0.0,
        rate_cooling_k: 0.0,
        held_at_k: None,
        oxygen: None,
    };
    let ext_vec: Vec<f64> = extents.to_vec();
    system.amount(&ext_vec, species, phase)
}

/// Commit extents to a vessel, returning the fraction actually applied
/// (may be < 1.0 if a reactant would go negative).
pub fn commit_extents(vessel: &mut Vessel, network: &ReactionNetwork<'_>, extents: &[f64]) -> f64 {
    let mut deltas = Vec::new();
    let intermediates = intermediate_keys(network.reactions);
    apply_coupled_extents(
        vessel,
        network.reactions,
        extents,
        &mut deltas,
        &intermediates,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::species::SpeciesId;

    /// The product water is absent at the start, so the extent probe is tiny.
    #[test]
    fn an_unreachable_reaction_has_no_extent_of_any_size() {
        let network = crate::kinetics::NETWORK;
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        for (species, moles, phase) in [
            ("water", 0.28, Phase::Liquid),
            ("H2O2", 0.005, Phase::Liquid),
            ("Cu+2", 1e-4, Phase::Aqueous),
        ] {
            vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
        }
        let reachable = |vessel: &Vessel, id: &str| {
            let index = network.reactions.iter().position(|r| r.id == id).unwrap();
            reachable_reactions(vessel, network.reactions)[index]
        };
        assert!(!reachable(&vessel, "iron-two-air-oxidation"));
        vessel.deposit(SpeciesId::new("Fe+2"), Moles(1e-4), Phase::Aqueous);
        assert!(reachable(&vessel, "iron-two-air-oxidation"));
    }

    /// The solve that ends when a reagent runs out can leave it a rounding error
    /// above the mark. The next one has to get past that.
    #[test]
    fn a_reagent_that_just_ran_out_does_not_stop_the_next_solve() {
        for over in [0.0, 3.8e-25, 1e-20, 9e-18] {
            let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
            for (species, moles, phase) in [
                ("water", 5.5, Phase::Liquid),
                ("H2O2", DEPLETION_EVENT + over, Phase::Liquid),
                ("MnO2", 0.01, Phase::Solid),
            ] {
                vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
            }
            let done = advance_network_with_options(
                &mut vessel,
                3600.0,
                &crate::kinetics::NETWORK,
                IntegrationOptions::default(),
            );
            assert!(done.is_ok(), "{over:e}: {done:?}");
        }
    }

    fn zinc_under_air(water_mol: f64) -> Vessel {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        vessel.headspace = crate::vessel::Headspace::Sealed {
            volume: crate::units::Liters(1.0),
        };
        for (species, moles, phase) in [
            ("water", water_mol, Phase::Liquid),
            ("O2", 8.56e-3, Phase::Gas),
            ("Zn", 0.5, Phase::Solid),
        ] {
            vessel.deposit(SpeciesId::new(species), Moles(moles), phase);
        }
        vessel
    }

    fn oxygen_used(vessel: &Vessel, seconds: f64, tip_speed: f64) -> (f64, Vessel) {
        let mut after = vessel.clone();
        let context = KineticContext {
            mixing_tip_speed_m_s: tip_speed,
        };
        advance_network_with_context_and_options(
            &mut after,
            seconds,
            &crate::kinetics::NETWORK,
            IntegrationOptions::default(),
            context,
        )
        .unwrap();
        let gas = |v: &Vessel| phase_moles(v, "O2", Phase::Gas);
        (gas(vessel) - gas(&after), after)
    }

    /// Plenty of metal takes what is dissolved and then what the surface lets
    /// in: k·A·c, with the water nearly empty of oxygen.
    #[test]
    fn metal_under_water_gets_the_oxygen_that_crosses_the_surface() {
        let start = zinc_under_air(5.55);
        let full = dissolved_oxygen_in(&start);
        let (first, after) = oxygen_used(&start, 6.0 * 3600.0, 0.0);
        assert!(after.oxygen_deficit > 0.5, "{}", after.oxygen_deficit);
        let (second, _) = oxygen_used(&after, 6.0 * 3600.0, 0.0);
        let film = oxygen_exchange_per_s(&start, KineticContext::default()) * full * 6.0 * 3600.0;
        assert!(second < film && second > 0.5 * film, "{second:e} {film:e}");
        assert!(first > second && first < film + full, "{first:e}");
        // Two waits are one wait.
        let (whole, _) = oxygen_used(&start, 12.0 * 3600.0, 0.0);
        assert!((whole / (first + second) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn stirring_and_a_thin_film_of_water_let_more_oxygen_in() {
        let still = oxygen_used(&zinc_under_air(5.55), 3600.0, 0.0).0;
        let stirred = oxygen_used(&zinc_under_air(5.55), 3600.0, 0.3).0;
        assert!(stirred > 3.0 * still, "{stirred:e} {still:e}");
        let rate = |water: f64| {
            let vessel = zinc_under_air(water);
            oxygen_exchange_per_s(&vessel, KineticContext::default()) * dissolved_oxygen_in(&vessel)
        };
        assert!(rate(0.01) > 5.0 * rate(5.55));
    }

    #[test]
    fn heat_enters_the_jacobian_without_rounding_noise() {
        let mut vessel = Vessel::new(crate::VesselId(0), "flask");
        for (key, moles) in [("H2O2", 0.1), ("catalase", 1.0e-6)] {
            vessel.deposit(SpeciesId::new(key), Moles(moles), Phase::Liquid);
        }
        let network = crate::kinetics::NETWORK;
        let n = network.reactions.len();
        let index = network
            .reactions
            .iter()
            .position(|r| r.id == "peroxide-decomposition")
            .unwrap();
        let mut enthalpies = vec![0.0; n];
        enthalpies[index] = -196_000.0;
        let intermediates = intermediate_keys(network.reactions);
        let system = ExtentSystem {
            vessel: &vessel,
            reactions: network.reactions,
            context: KineticContext::default(),
            intermediates: &intermediates,
            enthalpies: &enthalpies,
            room_w_per_k: 0.0,
            rate_cooling_k: 0.0,
            held_at_k: None,
            oxygen: None,
        };
        let rate = |x: f64| {
            let mut extents = vec![0.0; n];
            extents[index] = x;
            system.rhs_values(&extents)[index]
        };
        let secant = (rate(1.0e-7) - rate(0.0)) / 1.0e-7;
        let mut direction = vec![0.0; n];
        direction[index] = 1.0;
        let mut product = vec![0.0; n];
        system.jacobian_vector(&vec![0.0; n], &direction, &mut product);
        assert!(secant > 0.0, "heat outruns the reagent it uses: {secant}");
        assert!(
            // The extent probe is too small to see 0.1 mol of peroxide
            // shrink, a 3 % term here.
            (product[index] / secant - 1.0).abs() < 0.05,
            "{} against {secant}",
            product[index]
        );
    }

    #[test]
    fn rounding_on_an_absent_reagent_does_not_cancel_the_step() {
        let mut vessel = Vessel::new(crate::VesselId(0), "beaker");
        for (key, moles, phase) in [
            ("Fe", 0.1755, Phase::Solid),
            ("water", 0.2767, Phase::Liquid),
            ("O2", 5.0e-4, Phase::Gas),
        ] {
            vessel.deposit(SpeciesId::new(key), Moles(moles), phase);
        }
        let network = crate::kinetics::NETWORK;
        let index = |id: &str| network.reactions.iter().position(|r| r.id == id).unwrap();
        let (absent, rusting) = (index("peroxide-decomposition"), index("iron-corrosion"));
        let intermediates = intermediate_keys(network.reactions);
        for noise in [4.8e-27, -4.8e-27] {
            let mut extents = vec![0.0; network.reactions.len()];
            extents[absent] = noise;
            extents[rusting] = 1.0e-4;
            let system = ExtentSystem {
                vessel: &vessel,
                reactions: network.reactions,
                context: KineticContext::default(),
                intermediates: &intermediates,
                enthalpies: &[],
                room_w_per_k: 0.0,
                rate_cooling_k: 0.0,
                held_at_k: None,
                oxygen: None,
            };
            drop_noise_extents(&system, 1e-12, &mut extents);
            assert_eq!(extents[absent], 0.0);
            assert_eq!(extents[rusting], 1.0e-4);
            let mut after = vessel.clone();
            assert_eq!(commit_extents(&mut after, &network, &extents), 1.0);
            assert!((phase_moles(&after, "O2", Phase::Gas) - 2.0e-4).abs() < 1e-12);
        }
    }
}
