//! Butler-Volmer kinetics, mixed-potential current balance, and connected-cell solvers.

use super::*;

/// Butler-Volmer current density at a given overpotential.
///
/// j = j₀ [exp(α_a·F·η/RT) − exp(−α_c·F·η/RT)]
///
/// Positive = anodic (oxidation).
pub fn butler_volmer(
    exchange_current_density: f64,
    alpha_a: f64,
    alpha_c: f64,
    overpotential_v: f64,
    temperature_k: f64,
) -> f64 {
    ButlerVolmerParams {
        j0: exchange_current_density,
        alpha_a,
        alpha_c,
        n: 1.0,
    }
    .current_density(overpotential_v, temperature_k)
}

/// Tafel approximation for high overpotentials (|η| >> RT/F).
pub fn tafel_overpotential(
    current_density: f64,
    exchange_current_density: f64,
    alpha: f64,
    temperature_k: f64,
) -> f64 {
    let b = 2.303 * GAS_CONSTANT * temperature_k / (alpha * FARADAY);
    b * (current_density.abs() / exchange_current_density)
        .max(1e-30)
        .log10()
}

/// Diffusion-limited current density (Levich boundary-layer model).
pub fn limiting_current_density(
    electrons: f64,
    diffusivity_cm2_per_s: f64,
    bulk_concentration_mol_per_cm3: f64,
    diffusion_layer_cm: f64,
) -> f64 {
    electrons * FARADAY * diffusivity_cm2_per_s * bulk_concentration_mol_per_cm3
        / diffusion_layer_cm
}

/// Diffusion-limited current density in canonical SI units.
pub fn limiting_current_density_si(
    electrons: f64,
    diffusivity_m2_per_s: f64,
    bulk_concentration_mol_per_m3: f64,
    diffusion_layer_m: f64,
) -> f64 {
    electrons * FARADAY * diffusivity_m2_per_s * bulk_concentration_mol_per_m3 / diffusion_layer_m
}

// ── Coupled partial-current solver ─────────────────────────────────

/// One independently parameterised redox couple available on a surface.
/// Its equilibrium potential is computed by the thermodynamic layer; this
/// type supplies kinetics and optional mass-transfer ceilings.
#[derive(Debug, Clone, Copy)]
pub struct PartialReaction<'a> {
    pub id: &'a str,
    /// Exact reviewed parameter record, distinct from reaction identity.
    pub parameter_record_id: Option<&'a str>,
    pub equilibrium_potential_v: f64,
    pub kinetics: ElectrodeKineticModel,
    /// Reactive area for this reaction divided by geometric electrode area.
    pub reactive_area_ratio: f64,
    /// Area-specific resistance of surface films, Ω·m².
    pub film_resistance_ohm_m2: f64,
    pub limiting_current_anodic_a_per_m2: Option<f64>,
    pub limiting_current_cathodic_a_per_m2: Option<f64>,
}

impl PartialReaction<'_> {
    pub fn current_density(
        &self,
        electrode_potential_v: f64,
        temperature_k: f64,
    ) -> Result<f64, ElectrochemistryError> {
        self.kinetics
            .validate()
            .map_err(ElectrochemistryError::InvalidKinetics)?;
        if !self.equilibrium_potential_v.is_finite()
            || !electrode_potential_v.is_finite()
            || !temperature_k.is_finite()
            || temperature_k <= 0.0
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "potentials and positive temperature must be finite",
            ));
        }
        if !self.reactive_area_ratio.is_finite() || self.reactive_area_ratio < 0.0 {
            return Err(ElectrochemistryError::InvalidSurface(
                "reactive-area ratio must be finite and non-negative",
            ));
        }
        if !self.film_resistance_ohm_m2.is_finite() || self.film_resistance_ohm_m2 < 0.0 {
            return Err(ElectrochemistryError::InvalidSurface(
                "film resistance must be finite and non-negative",
            ));
        }
        let unconstrained = self.kinetics.current_density_at(
            electrode_potential_v,
            self.equilibrium_potential_v,
            temperature_k,
        );
        let limit = if unconstrained >= 0.0 {
            self.limiting_current_anodic_a_per_m2
        } else {
            self.limiting_current_cathodic_a_per_m2
        };
        let current_without_film = transport_limited_flux(unconstrained, limit);
        let current = if self.film_resistance_ohm_m2 == 0.0 || current_without_film == 0.0 {
            current_without_film
        } else {
            let current_at = |trial: f64| {
                let kinetic = self.kinetics.current_density_at(
                    electrode_potential_v - trial * self.film_resistance_ohm_m2,
                    self.equilibrium_potential_v,
                    temperature_k,
                );
                trial - transport_limited_flux(kinetic, limit)
            };
            let (mut lower, mut upper) = if current_without_film > 0.0 {
                (0.0, current_without_film)
            } else {
                (current_without_film, 0.0)
            };
            let mut f_lower = current_at(lower);
            for _ in 0..160 {
                let middle = 0.5 * (lower + upper);
                let f_middle = current_at(middle);
                if f_middle.abs() <= 1e-12 * (1.0 + middle.abs()) {
                    lower = middle;
                    upper = middle;
                    break;
                }
                if f_middle.signum() == f_lower.signum() {
                    lower = middle;
                    f_lower = f_middle;
                } else {
                    upper = middle;
                }
            }
            0.5 * (lower + upper)
        } * self.reactive_area_ratio;
        if !current.is_finite() {
            return Err(ElectrochemistryError::InvalidCondition(
                "current or transport limit is outside its physical domain",
            ));
        }
        Ok(current)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartialCurrent {
    pub reaction_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_record_id: Option<String>,
    /// Signed A/m² referred to geometric electrode area.
    pub current_density_a_per_m2: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CurrentBalance {
    /// Potential at the reacting interface after solution-resistance loss.
    pub electrode_potential_v: f64,
    /// Potential imposed or measured outside the solution resistance.
    pub terminal_potential_v: f64,
    pub partial_currents: Vec<PartialCurrent>,
    pub net_current_density_a_per_m2: f64,
    /// Non-Faradaic charging current. Zero in a steady-state solve.
    #[serde(default)]
    pub capacitive_current_density_a_per_m2: f64,
    /// Current seen at the terminal: Faradaic plus capacitive.
    #[serde(default)]
    pub total_current_density_a_per_m2: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FaradaicExtent {
    pub reaction_id: String,
    pub current_amps: f64,
    /// Signed extent: positive selects the anodic direction declared by the
    /// half-reaction; negative selects its cathodic direction.
    pub extent_moles: f64,
}

impl CurrentBalance {
    pub fn extents(
        &self,
        reactions: &[PartialReaction<'_>],
        geometric_area_m2: f64,
        seconds: f64,
    ) -> Result<Vec<FaradaicExtent>, ElectrochemistryError> {
        if reactions.len() != self.partial_currents.len()
            || !geometric_area_m2.is_finite()
            || geometric_area_m2 <= 0.0
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "current balance and reaction list must match on a positive electrode area",
            ));
        }
        self.partial_currents
            .iter()
            .zip(reactions)
            .map(|(partial, reaction)| {
                if partial.reaction_id != reaction.id {
                    return Err(ElectrochemistryError::InvalidCondition(
                        "current balance and reaction order do not match",
                    ));
                }
                let current_amps = partial.current_density_a_per_m2 * geometric_area_m2;
                Ok(FaradaicExtent {
                    reaction_id: partial.reaction_id.clone(),
                    current_amps,
                    extent_moles: faradaic_extent_moles(
                        current_amps,
                        seconds,
                        reaction.kinetics.electrons_per_extent(),
                    )?,
                })
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElectrochemistryError {
    InvalidKinetics(&'static str),
    InvalidSurface(&'static str),
    InvalidCondition(&'static str),
    NoPartialReactions,
    NoActivePartialReactions,
    CurrentNotBracketed {
        lower_current_density: f64,
        upper_current_density: f64,
        target_current_density: f64,
    },
    ControlNotBracketed {
        lower_residual_v: f64,
        upper_residual_v: f64,
    },
    DidNotConverge {
        residual: f64,
    },
}

/// Bounded deterministic solver for a mixed potential or imposed current.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurrentBalanceSolver {
    pub minimum_potential_v: f64,
    pub maximum_potential_v: f64,
    pub potential_tolerance_v: f64,
    pub current_tolerance_a_per_m2: f64,
    /// Relative cancellation tolerance against the sum of absolute partial
    /// currents. Needed when two large physical currents balance near zero.
    pub relative_current_tolerance: f64,
    pub maximum_iterations: usize,
}

impl Default for CurrentBalanceSolver {
    fn default() -> Self {
        Self {
            minimum_potential_v: -3.0,
            maximum_potential_v: 3.0,
            potential_tolerance_v: 1e-9,
            current_tolerance_a_per_m2: 1e-9,
            relative_current_tolerance: 1e-14,
            maximum_iterations: 160,
        }
    }
}

impl CurrentBalanceSolver {
    fn current_converged(&self, balance: &CurrentBalance, target: f64) -> bool {
        let scale = balance
            .partial_currents
            .iter()
            .map(|partial| partial.current_density_a_per_m2.abs())
            .sum::<f64>()
            .max(target.abs());
        (balance.net_current_density_a_per_m2 - target).abs()
            <= self.current_tolerance_a_per_m2 + self.relative_current_tolerance * scale
    }

    pub(super) fn currents_at(
        &self,
        reactions: &[PartialReaction<'_>],
        potential_v: f64,
        temperature_k: f64,
    ) -> Result<CurrentBalance, ElectrochemistryError> {
        let mut partial_currents = Vec::with_capacity(reactions.len());
        let mut net = 0.0;
        for reaction in reactions {
            let current = reaction.current_density(potential_v, temperature_k)?;
            net += current;
            partial_currents.push(PartialCurrent {
                reaction_id: reaction.id.to_owned(),
                parameter_record_id: reaction.parameter_record_id.map(str::to_owned),
                current_density_a_per_m2: current,
            });
        }
        Ok(CurrentBalance {
            electrode_potential_v: potential_v,
            terminal_potential_v: potential_v,
            partial_currents,
            net_current_density_a_per_m2: net,
            capacitive_current_density_a_per_m2: 0.0,
            total_current_density_a_per_m2: net,
        })
    }

    /// Solve Σjᵢ(E) = target. A target of zero is a freely corroding mixed
    /// potential: individual anodic and cathodic currents may remain large.
    pub fn solve_for_current_density(
        &self,
        reactions: &[PartialReaction<'_>],
        temperature_k: f64,
        target_current_density: f64,
    ) -> Result<CurrentBalance, ElectrochemistryError> {
        if reactions.is_empty() {
            return Err(ElectrochemistryError::NoPartialReactions);
        }
        if !reactions
            .iter()
            .any(|reaction| reaction.reactive_area_ratio > 0.0)
        {
            return Err(ElectrochemistryError::NoActivePartialReactions);
        }
        if !target_current_density.is_finite()
            || !self.minimum_potential_v.is_finite()
            || !self.maximum_potential_v.is_finite()
            || self.minimum_potential_v >= self.maximum_potential_v
            || !self.current_tolerance_a_per_m2.is_finite()
            || self.current_tolerance_a_per_m2 <= 0.0
            || !self.relative_current_tolerance.is_finite()
            || self.relative_current_tolerance < 0.0
            || self.maximum_iterations == 0
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "current target and ordered potential bounds must be finite",
            ));
        }

        let mut lower = self.minimum_potential_v;
        let mut upper = self.maximum_potential_v;
        let lower_balance = self.currents_at(reactions, lower, temperature_k)?;
        let upper_balance = self.currents_at(reactions, upper, temperature_k)?;
        let mut f_lower = lower_balance.net_current_density_a_per_m2 - target_current_density;
        let f_upper = upper_balance.net_current_density_a_per_m2 - target_current_density;

        if self.current_converged(&lower_balance, target_current_density) {
            return Ok(lower_balance);
        }
        if self.current_converged(&upper_balance, target_current_density) {
            return Ok(upper_balance);
        }
        if f_lower.signum() == f_upper.signum() {
            return Err(ElectrochemistryError::CurrentNotBracketed {
                lower_current_density: lower_balance.net_current_density_a_per_m2,
                upper_current_density: upper_balance.net_current_density_a_per_m2,
                target_current_density,
            });
        }

        for _ in 0..self.maximum_iterations {
            let middle = 0.5 * (lower + upper);
            let balance = self.currents_at(reactions, middle, temperature_k)?;
            let f_middle = balance.net_current_density_a_per_m2 - target_current_density;
            if self.current_converged(&balance, target_current_density) {
                return Ok(balance);
            }
            if middle <= lower || middle >= upper {
                return Err(ElectrochemistryError::DidNotConverge { residual: f_middle });
            }
            if f_middle.signum() == f_lower.signum() {
                lower = middle;
                f_lower = f_middle;
            } else {
                upper = middle;
            }
        }
        let balance = self.currents_at(reactions, 0.5 * (lower + upper), temperature_k)?;
        if self.current_converged(&balance, target_current_density) {
            Ok(balance)
        } else {
            Err(ElectrochemistryError::DidNotConverge {
                residual: balance.net_current_density_a_per_m2 - target_current_density,
            })
        }
    }

    pub fn solve_mixed_potential(
        &self,
        reactions: &[PartialReaction<'_>],
        temperature_k: f64,
    ) -> Result<CurrentBalance, ElectrochemistryError> {
        self.solve_for_current_density(reactions, temperature_k, 0.0)
    }

    /// Backward-Euler double-layer transient for one control interval.
    /// Faradaic partial currents remain separate, so capacitance never creates
    /// reaction extent.
    #[allow(clippy::too_many_arguments)]
    pub fn solve_transient_control(
        &self,
        reactions: &[PartialReaction<'_>],
        temperature_k: f64,
        geometric_area_m2: f64,
        control: CellControl,
        transport: TransportLimits,
        previous_potential_v: f64,
        capacitance_f_per_m2: f64,
        seconds: f64,
    ) -> Result<CurrentBalance, ElectrochemistryError> {
        if reactions.is_empty() {
            return Err(ElectrochemistryError::NoPartialReactions);
        }
        if !previous_potential_v.is_finite()
            || !capacitance_f_per_m2.is_finite()
            || capacitance_f_per_m2 <= 0.0
            || !seconds.is_finite()
            || seconds <= 0.0
            || !geometric_area_m2.is_finite()
            || geometric_area_m2 <= 0.0
            || !transport.solution_resistance_ohm.is_finite()
            || transport.solution_resistance_ohm < 0.0
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "transient capacitance, time, area and resistance must be physical",
            ));
        }
        let target_density = match control {
            CellControl::Galvanostatic { current_amps } if current_amps.is_finite() => {
                Some(current_amps / geometric_area_m2)
            }
            CellControl::Galvanostatic { .. } => {
                return Err(ElectrochemistryError::InvalidCondition(
                    "applied current must be finite",
                ));
            }
            CellControl::OpenCircuit | CellControl::Potentiostatic { .. } => None,
        };
        let residual = |potential: f64| -> Result<(f64, CurrentBalance), ElectrochemistryError> {
            let mut balance = self.currents_at(reactions, potential, temperature_k)?;
            let capacitive = capacitance_f_per_m2 * (potential - previous_potential_v) / seconds;
            let total = balance.net_current_density_a_per_m2 + capacitive;
            balance.capacitive_current_density_a_per_m2 = capacitive;
            balance.total_current_density_a_per_m2 = total;
            let value = match control {
                CellControl::OpenCircuit => total,
                CellControl::Galvanostatic { .. } => total - target_density.unwrap_or(0.0),
                CellControl::Potentiostatic { voltage } if voltage.is_finite() => {
                    potential + total * geometric_area_m2 * transport.solution_resistance_ohm
                        - voltage
                }
                CellControl::Potentiostatic { .. } => {
                    return Err(ElectrochemistryError::InvalidCondition(
                        "applied potential must be finite",
                    ));
                }
            };
            Ok((value, balance))
        };
        let mut lower = self.minimum_potential_v;
        let mut upper = self.maximum_potential_v;
        let (mut f_lower, _) = residual(lower)?;
        let (f_upper, _) = residual(upper)?;
        if f_lower.signum() == f_upper.signum() {
            return Err(ElectrochemistryError::ControlNotBracketed {
                lower_residual_v: f_lower,
                upper_residual_v: f_upper,
            });
        }
        for _ in 0..self.maximum_iterations {
            let middle = 0.5 * (lower + upper);
            let (f_middle, mut balance) = residual(middle)?;
            let converged = match control {
                CellControl::Potentiostatic { .. } => f_middle.abs() <= self.potential_tolerance_v,
                _ => {
                    let scale = balance
                        .partial_currents
                        .iter()
                        .map(|partial| partial.current_density_a_per_m2.abs())
                        .sum::<f64>()
                        + balance.capacitive_current_density_a_per_m2.abs();
                    f_middle.abs()
                        <= self.current_tolerance_a_per_m2 + self.relative_current_tolerance * scale
                }
            };
            if converged {
                let total_current = balance.total_current_density_a_per_m2 * geometric_area_m2;
                balance.terminal_potential_v = match control {
                    CellControl::Potentiostatic { voltage } => voltage,
                    _ => balance.electrode_potential_v + transport.signed_ir_drop(total_current),
                };
                return Ok(balance);
            }
            if f_middle.signum() == f_lower.signum() {
                lower = middle;
                f_lower = f_middle;
            } else {
                upper = middle;
            }
        }
        let (final_residual, _) = residual(0.5 * (lower + upper))?;
        Err(ElectrochemistryError::DidNotConverge {
            residual: final_residual,
        })
    }

    /// Evaluate potentiostatic, galvanostatic or freely corroding operation
    /// using the same partial-current model. Solution resistance is solved
    /// implicitly for potentiostatic control rather than subtracted once.
    pub fn solve_control(
        &self,
        reactions: &[PartialReaction<'_>],
        temperature_k: f64,
        geometric_area_m2: f64,
        control: CellControl,
        transport: TransportLimits,
    ) -> Result<CurrentBalance, ElectrochemistryError> {
        if !geometric_area_m2.is_finite()
            || geometric_area_m2 <= 0.0
            || !transport.solution_resistance_ohm.is_finite()
            || transport.solution_resistance_ohm < 0.0
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "electrode area must be positive and solution resistance non-negative",
            ));
        }
        match control {
            CellControl::OpenCircuit => self.solve_mixed_potential(reactions, temperature_k),
            CellControl::Galvanostatic { current_amps } => {
                let mut balance = self.solve_for_current_density(
                    reactions,
                    temperature_k,
                    current_amps / geometric_area_m2,
                )?;
                balance.terminal_potential_v =
                    balance.electrode_potential_v + transport.signed_ir_drop(current_amps);
                Ok(balance)
            }
            CellControl::Potentiostatic { voltage } => {
                if !voltage.is_finite() {
                    return Err(ElectrochemistryError::InvalidCondition(
                        "applied potential must be finite",
                    ));
                }
                if !self.potential_tolerance_v.is_finite()
                    || self.potential_tolerance_v <= 0.0
                    || self.maximum_iterations == 0
                {
                    return Err(ElectrochemistryError::InvalidCondition(
                        "potential tolerance and iteration count must be positive",
                    ));
                }
                if transport.solution_resistance_ohm == 0.0 {
                    let mut balance = self.currents_at(reactions, voltage, temperature_k)?;
                    balance.terminal_potential_v = voltage;
                    return Ok(balance);
                }
                let residual =
                    |potential: f64| -> Result<(f64, CurrentBalance), ElectrochemistryError> {
                        let balance = self.currents_at(reactions, potential, temperature_k)?;
                        let current_amps = balance.net_current_density_a_per_m2 * geometric_area_m2;
                        Ok((
                            potential + transport.signed_ir_drop(current_amps) - voltage,
                            balance,
                        ))
                    };
                let (mut f_lower, _) = residual(self.minimum_potential_v)?;
                let (f_upper, _) = residual(self.maximum_potential_v)?;
                if f_lower.signum() == f_upper.signum() {
                    return Err(ElectrochemistryError::ControlNotBracketed {
                        lower_residual_v: f_lower,
                        upper_residual_v: f_upper,
                    });
                }
                let mut lower = self.minimum_potential_v;
                let mut upper = self.maximum_potential_v;
                for _ in 0..self.maximum_iterations {
                    let middle = 0.5 * (lower + upper);
                    let (f_middle, mut balance) = residual(middle)?;
                    if f_middle.abs() <= self.potential_tolerance_v
                        || upper - lower <= self.potential_tolerance_v
                    {
                        balance.terminal_potential_v = voltage;
                        return Ok(balance);
                    }
                    if f_middle.signum() == f_lower.signum() {
                        lower = middle;
                        f_lower = f_middle;
                    } else {
                        upper = middle;
                    }
                }
                let (_, mut balance) = residual(0.5 * (lower + upper))?;
                let current_amps = balance.net_current_density_a_per_m2 * geometric_area_m2;
                let final_residual = balance.electrode_potential_v
                    + transport.signed_ir_drop(current_amps)
                    - voltage;
                balance.terminal_potential_v = voltage;
                if final_residual.abs() <= self.potential_tolerance_v {
                    Ok(balance)
                } else {
                    Err(ElectrochemistryError::DidNotConverge {
                        residual: final_residual,
                    })
                }
            }
        }
    }
}

/// Two finite electrodes joined by one external circuit. Positive current is
/// anodic at `left` and cathodic at `right`; unequal areas therefore receive
/// equal and opposite total currents, not equal current densities.
#[derive(Debug, Clone, Copy)]
pub struct ConnectedElectrode<'a> {
    pub reactions: &'a [PartialReaction<'a>],
    pub temperature_k: f64,
    pub geometric_area_m2: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConnectedCellBalance {
    pub current_amps: f64,
    pub left: CurrentBalance,
    pub right: CurrentBalance,
    /// Right metal potential minus left metal potential after solution iR.
    pub terminal_voltage_v: f64,
    pub solution_resistance_ohm: f64,
}

impl ConnectedCellBalance {
    pub fn irreversible_solution_heat_j(&self, seconds: f64) -> Result<f64, ElectrochemistryError> {
        if !seconds.is_finite() || seconds < 0.0 {
            return Err(ElectrochemistryError::InvalidCondition(
                "connected-cell duration must be finite and non-negative",
            ));
        }
        Ok(self.current_amps.powi(2) * self.solution_resistance_ohm * seconds)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConnectedCommitError {
    SameVessel,
    Left(Vec<crate::delta::DeltaError>),
    Right(Vec<crate::delta::DeltaError>),
}

/// Convert both sides of a connected circuit over the same interval. The
/// circuit solver has already enforced equal electron current; each side's
/// balanced half-reactions now produce a local conserved matter delta.
#[allow(clippy::too_many_arguments)]
pub fn connected_faradaic_deltas(
    balance: &ConnectedCellBalance,
    left_reactions: &[PartialReaction<'_>],
    left_half_reactions: &[FaradaicHalfReaction<'_>],
    left_area_m2: f64,
    right_reactions: &[PartialReaction<'_>],
    right_half_reactions: &[FaradaicHalfReaction<'_>],
    right_area_m2: f64,
    seconds: f64,
) -> Result<(crate::delta::StateDelta, crate::delta::StateDelta), ElectrochemistryError> {
    Ok((
        faradaic_state_delta(
            &balance.left,
            left_reactions,
            left_half_reactions,
            left_area_m2,
            seconds,
        )?,
        faradaic_state_delta(
            &balance.right,
            right_reactions,
            right_half_reactions,
            right_area_m2,
            seconds,
        )?,
    ))
}

/// Validate and commit a two-compartment electrical step atomically. Both
/// deltas are tried on clones before either caller-owned vessel changes.
pub fn commit_connected_deltas(
    left: &mut crate::Vessel,
    left_delta: &crate::delta::StateDelta,
    right: &mut crate::Vessel,
    right_delta: &crate::delta::StateDelta,
    conservation_tolerance: f64,
) -> Result<(), ConnectedCommitError> {
    if left.id == right.id {
        return Err(ConnectedCommitError::SameVessel);
    }
    let mut left_trial = left.clone();
    left_delta
        .commit_conserved(&mut left_trial, conservation_tolerance)
        .map_err(ConnectedCommitError::Left)?;
    let mut right_trial = right.clone();
    right_delta
        .commit_conserved(&mut right_trial, conservation_tolerance)
        .map_err(ConnectedCommitError::Right)?;
    *left = left_trial;
    *right = right_trial;
    Ok(())
}

/// Deterministic circuit solver around the same per-electrode current solver.
/// Explicit current bounds are part of the numerical contract: a caller must
/// not silently extrapolate polarization data to manufacture a bracket.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ConnectedCellSolver {
    pub electrode_solver: CurrentBalanceSolver,
    pub minimum_current_amps: f64,
    pub maximum_current_amps: f64,
    pub current_tolerance_amps: f64,
    pub voltage_tolerance_v: f64,
    pub maximum_iterations: usize,
}

impl Default for ConnectedCellSolver {
    fn default() -> Self {
        Self {
            electrode_solver: CurrentBalanceSolver::default(),
            minimum_current_amps: -100.0,
            maximum_current_amps: 100.0,
            current_tolerance_amps: 1e-9,
            voltage_tolerance_v: 1e-9,
            maximum_iterations: 160,
        }
    }
}

impl ConnectedCellSolver {
    fn at_current(
        &self,
        left: ConnectedElectrode<'_>,
        right: ConnectedElectrode<'_>,
        current_amps: f64,
        solution_resistance_ohm: f64,
    ) -> Result<ConnectedCellBalance, ElectrochemistryError> {
        if !left.geometric_area_m2.is_finite()
            || left.geometric_area_m2 <= 0.0
            || !right.geometric_area_m2.is_finite()
            || right.geometric_area_m2 <= 0.0
            || !solution_resistance_ohm.is_finite()
            || solution_resistance_ohm < 0.0
            || !current_amps.is_finite()
        {
            return Err(ElectrochemistryError::InvalidCondition(
                "connected electrodes require physical area, current and resistance",
            ));
        }
        let left_balance = self.electrode_solver.solve_for_current_density(
            left.reactions,
            left.temperature_k,
            current_amps / left.geometric_area_m2,
        )?;
        let right_balance = self.electrode_solver.solve_for_current_density(
            right.reactions,
            right.temperature_k,
            -current_amps / right.geometric_area_m2,
        )?;
        let terminal_voltage = right_balance.electrode_potential_v
            - left_balance.electrode_potential_v
            - current_amps * solution_resistance_ohm;
        Ok(ConnectedCellBalance {
            current_amps,
            left: left_balance,
            right: right_balance,
            terminal_voltage_v: terminal_voltage,
            solution_resistance_ohm,
        })
    }

    pub fn solve(
        &self,
        left: ConnectedElectrode<'_>,
        right: ConnectedElectrode<'_>,
        control: CellControl,
        solution_resistance_ohm: f64,
    ) -> Result<ConnectedCellBalance, ElectrochemistryError> {
        match control {
            CellControl::OpenCircuit => self.at_current(left, right, 0.0, solution_resistance_ohm),
            CellControl::Galvanostatic { current_amps } => {
                self.at_current(left, right, current_amps, solution_resistance_ohm)
            }
            CellControl::Potentiostatic { voltage } => {
                if !voltage.is_finite()
                    || !self.minimum_current_amps.is_finite()
                    || !self.maximum_current_amps.is_finite()
                    || self.minimum_current_amps >= self.maximum_current_amps
                    || !self.current_tolerance_amps.is_finite()
                    || self.current_tolerance_amps <= 0.0
                    || !self.voltage_tolerance_v.is_finite()
                    || self.voltage_tolerance_v <= 0.0
                    || self.maximum_iterations == 0
                {
                    return Err(ElectrochemistryError::InvalidCondition(
                        "connected-cell voltage solve requires physical bounds and tolerances",
                    ));
                }
                let mut lower = self.minimum_current_amps;
                let mut upper = self.maximum_current_amps;
                let lower_balance = self.at_current(left, right, lower, solution_resistance_ohm)?;
                let upper_balance = self.at_current(left, right, upper, solution_resistance_ohm)?;
                let mut f_lower = lower_balance.terminal_voltage_v - voltage;
                let f_upper = upper_balance.terminal_voltage_v - voltage;
                if f_lower.abs() <= self.voltage_tolerance_v {
                    return Ok(lower_balance);
                }
                if f_upper.abs() <= self.voltage_tolerance_v {
                    return Ok(upper_balance);
                }
                if f_lower.signum() == f_upper.signum() {
                    return Err(ElectrochemistryError::ControlNotBracketed {
                        lower_residual_v: f_lower,
                        upper_residual_v: f_upper,
                    });
                }
                for _ in 0..self.maximum_iterations {
                    let middle = 0.5 * (lower + upper);
                    let balance = self.at_current(left, right, middle, solution_resistance_ohm)?;
                    let residual = balance.terminal_voltage_v - voltage;
                    if residual.abs() <= self.voltage_tolerance_v
                        || upper - lower <= self.current_tolerance_amps
                    {
                        return Ok(balance);
                    }
                    if residual.signum() == f_lower.signum() {
                        lower = middle;
                        f_lower = residual;
                    } else {
                        upper = middle;
                    }
                }
                Err(ElectrochemistryError::DidNotConverge {
                    residual: upper - lower,
                })
            }
        }
    }
}

/// Convert a signed partial current into signed reaction extent by Faraday's
/// law. Stoichiometric inventory limiting is deliberately a later, separate
/// operation so every consumer uses the normal conservation ledger.
pub fn faradaic_extent_moles(
    current_amps: f64,
    seconds: f64,
    electrons_per_extent: f64,
) -> Result<f64, ElectrochemistryError> {
    if !current_amps.is_finite()
        || !seconds.is_finite()
        || seconds < 0.0
        || !electrons_per_extent.is_finite()
        || electrons_per_extent <= 0.0
    {
        return Err(ElectrochemistryError::InvalidCondition(
            "current, non-negative time and positive electron count must be finite",
        ));
    }
    Ok(current_amps * seconds / (electrons_per_extent * FARADAY))
}

/// Irreversible Joule heat in solution and characterised surface films.
/// Reversible electrical/chemical work is deliberately not called heat.
pub fn irreversible_ohmic_heat_j(
    balance: &CurrentBalance,
    reactions: &[PartialReaction<'_>],
    geometric_area_m2: f64,
    solution_resistance_ohm: f64,
    seconds: f64,
) -> Result<f64, ElectrochemistryError> {
    if reactions.len() != balance.partial_currents.len()
        || !geometric_area_m2.is_finite()
        || geometric_area_m2 <= 0.0
        || !solution_resistance_ohm.is_finite()
        || solution_resistance_ohm < 0.0
        || !seconds.is_finite()
        || seconds < 0.0
    {
        return Err(ElectrochemistryError::InvalidCondition(
            "ohmic heat requires matching currents and physical area, resistance and time",
        ));
    }
    let terminal_current_a = balance.total_current_density_a_per_m2 * geometric_area_m2;
    let solution_power_w = terminal_current_a * terminal_current_a * solution_resistance_ohm;
    let film_power_w = balance
        .partial_currents
        .iter()
        .zip(reactions)
        .map(|(current, reaction)| {
            if reaction.reactive_area_ratio <= 0.0 {
                0.0
            } else {
                current.current_density_a_per_m2.powi(2) * geometric_area_m2
                    / reaction.reactive_area_ratio
                    * reaction.film_resistance_ohm_m2
            }
        })
        .sum::<f64>();
    let heat = (solution_power_w + film_power_w) * seconds;
    if heat.is_finite() && heat >= 0.0 {
        Ok(heat)
    } else {
        Err(ElectrochemistryError::InvalidCondition(
            "computed ohmic heat is not finite",
        ))
    }
}
