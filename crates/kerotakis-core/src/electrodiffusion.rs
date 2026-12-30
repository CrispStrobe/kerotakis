//! One-dimensional Nernst--Planck transport across a finite layer.
//!
//! Flux is positive from the bulk/left boundary toward the surface/right
//! boundary. Potential is `phi_right - phi_left`. The constant-field
//! Scharfetter--Gummel flux keeps diffusion and migration in one expression
//! and approaches Fick's law continuously at zero potential difference.
//!
//! The bounded solver converges once its residual falls inside the authored
//! residual tolerance. Reaching that costs a bracket of roughly
//! `residual_tolerance / |d residual / d phi|` volts, and the slope of the
//! ionic current grows with `(D / L) * c`, so the fastest ion, the thinnest
//! layer and the strongest solution set the resolution a case needs. The
//! bracket is therefore floored by the spacing of `f64` near the root and not
//! by a constant, which keeps the working range attached to the physics.

use std::collections::BTreeSet;

use crate::constants::{FARADAY, GAS_CONSTANT};
use crate::local_equilibrium::{solve_square, LocalEquilibriumError, LocalEquilibriumNetwork};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectrodiffusionSpecies<'a> {
    pub id: &'a str,
    pub charge: i32,
    pub diffusivity_m2_per_s: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NernstPlanckDomain {
    pub temperature_k: f64,
    pub layer_thickness_m: f64,
    pub minimum_potential_difference_v: f64,
    pub maximum_potential_difference_v: f64,
    /// Optional bracket floor for the bisection, in volts. Convergence needs
    /// a bracket of about `current_tolerance_a_per_m2 / |dI/dphi|`, and
    /// `dI/dphi` grows with `(D / L) * c`, so a constant floor silently caps
    /// the working range at whichever concentration, diffusivity and layer
    /// thickness the constant was chosen for. `None` lets bisection run down
    /// to the spacing of `f64` near the root, so the range follows the case.
    /// `Some(volts)` pins a coarser floor for a caller who would rather be
    /// refused early than iterate.
    pub potential_tolerance_v: Option<f64>,
    pub current_tolerance_a_per_m2: f64,
    pub charge_tolerance_mol_per_m3: f64,
    pub maximum_iterations: usize,
}

impl Default for NernstPlanckDomain {
    fn default() -> Self {
        Self {
            temperature_k: 298.15,
            layer_thickness_m: 1.0e-4,
            minimum_potential_difference_v: -1.0,
            maximum_potential_difference_v: 1.0,
            potential_tolerance_v: None,
            current_tolerance_a_per_m2: 1.0e-8,
            charge_tolerance_mol_per_m3: 1.0e-8,
            maximum_iterations: 192,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NernstPlanckState {
    pub potential_difference_v: f64,
    pub fluxes_mol_per_m2_s: Vec<f64>,
    pub right_concentrations_mol_per_m3: Vec<f64>,
    pub ionic_current_density_a_per_m2: f64,
    pub charge_residual_mol_per_m3: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ReactiveNernstPlanckOptions {
    pub mass_action_tolerance: f64,
    pub maximum_newton_iterations: usize,
    pub minimum_continuation_step: f64,
}

impl Default for ReactiveNernstPlanckOptions {
    fn default() -> Self {
        Self {
            mass_action_tolerance: 1.0e-8,
            maximum_newton_iterations: 64,
            minimum_continuation_step: 1.0e-6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReactiveNernstPlanckState {
    pub transport: NernstPlanckState,
    /// Positive values advance the corresponding authored homogeneous reaction.
    pub homogeneous_reaction_flux_extents_mol_per_m2_s: Vec<f64>,
    pub maximum_mass_action_residual: f64,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ReactiveElectrodiffusionError {
    #[error(transparent)]
    Transport(#[from] ElectrodiffusionError),
    #[error(transparent)]
    Equilibrium(#[from] LocalEquilibriumError),
    #[error("reactive electrodiffusion species do not match: {0}")]
    SpeciesMismatch(String),
    #[error("reactive electrodiffusion bulk is not at the authored local equilibrium")]
    BulkNotEquilibrated,
    #[error("reactive electrodiffusion options are invalid")]
    InvalidOptions,
    #[error("coupled reactive electrodiffusion did not converge")]
    DidNotConverge,
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ElectrodiffusionError {
    #[error("Nernst-Planck domain is invalid")]
    InvalidDomain,
    #[error("electrodiffusion species '{0}' is duplicated or invalid")]
    InvalidSpecies(String),
    #[error("electrodiffusion concentration or flux for '{0}' is invalid")]
    InvalidInput(String),
    #[error("electrodiffusion boundary '{0}' is not electroneutral")]
    NonElectroneutralBoundary(&'static str),
    #[error("electrodiffusion requires at least one cation and one anion")]
    MissingCountercharge,
    #[error("no physical Nernst-Planck state lies inside the authored potential bounds")]
    NotBracketed,
    #[error("Nernst-Planck solve did not converge")]
    DidNotConverge,
}

impl NernstPlanckDomain {
    /// Fluxes between two authored, electroneutral boundary compositions at
    /// the diffusion potential that carries zero net ionic current.
    pub fn zero_current_junction(
        self,
        species: &[ElectrodiffusionSpecies<'_>],
        left_concentrations_mol_per_m3: &[f64],
        right_concentrations_mol_per_m3: &[f64],
    ) -> Result<NernstPlanckState, ElectrodiffusionError> {
        self.validate_species_and_inputs(
            species,
            left_concentrations_mol_per_m3,
            Some(right_concentrations_mol_per_m3),
        )?;
        require_electroneutral(species, left_concentrations_mol_per_m3, "left")?;
        require_electroneutral(species, right_concentrations_mol_per_m3, "right")?;
        let residual = |potential| {
            let fluxes = fluxes_at_potential(
                self,
                species,
                left_concentrations_mol_per_m3,
                right_concentrations_mol_per_m3,
                potential,
            );
            Some(ionic_current_density(species, &fluxes))
        };
        let potential = bounded_root(self, self.current_tolerance_a_per_m2, residual)?;
        let fluxes = fluxes_at_potential(
            self,
            species,
            left_concentrations_mol_per_m3,
            right_concentrations_mol_per_m3,
            potential,
        );
        Ok(NernstPlanckState {
            potential_difference_v: potential,
            ionic_current_density_a_per_m2: ionic_current_density(species, &fluxes),
            fluxes_mol_per_m2_s: fluxes,
            right_concentrations_mol_per_m3: right_concentrations_mol_per_m3.to_vec(),
            charge_residual_mol_per_m3: charge_concentration(
                species,
                right_concentrations_mol_per_m3,
            ),
        })
    }

    /// Surface composition for prescribed interfacial species fluxes. Positive
    /// flux consumes a species at the right-hand surface. The migration
    /// potential is solved so the surface remains electroneutral.
    pub fn electroneutral_surface(
        self,
        species: &[ElectrodiffusionSpecies<'_>],
        bulk_concentrations_mol_per_m3: &[f64],
        consumed_fluxes_mol_per_m2_s: &[f64],
    ) -> Result<NernstPlanckState, ElectrodiffusionError> {
        self.validate_species_and_inputs(species, bulk_concentrations_mol_per_m3, None)?;
        if consumed_fluxes_mol_per_m2_s.len() != species.len() {
            return Err(ElectrodiffusionError::InvalidInput(
                "wrong number of fluxes".into(),
            ));
        }
        for (entry, flux) in species.iter().zip(consumed_fluxes_mol_per_m2_s) {
            if !flux.is_finite() {
                return Err(ElectrodiffusionError::InvalidInput(entry.id.into()));
            }
        }
        require_electroneutral(species, bulk_concentrations_mol_per_m3, "bulk")?;
        let surface_at = |potential| {
            concentrations_for_fluxes(
                self,
                species,
                bulk_concentrations_mol_per_m3,
                consumed_fluxes_mol_per_m2_s,
                potential,
            )
        };
        let residual = |potential| {
            surface_at(potential).map(|surface| charge_concentration(species, &surface))
        };
        let potential = bounded_root(self, self.charge_tolerance_mol_per_m3, residual)?;
        let surface = surface_at(potential).ok_or(ElectrodiffusionError::NotBracketed)?;
        let charge_residual = charge_concentration(species, &surface);
        Ok(NernstPlanckState {
            potential_difference_v: potential,
            fluxes_mol_per_m2_s: consumed_fluxes_mol_per_m2_s.to_vec(),
            right_concentrations_mol_per_m3: surface,
            ionic_current_density_a_per_m2: ionic_current_density(
                species,
                consumed_fluxes_mol_per_m2_s,
            ),
            charge_residual_mol_per_m3: charge_residual,
        })
    }

    /// Couples steady electrodiffusion to arbitrary fast homogeneous reactions.
    ///
    /// The supplied Faradaic flux is positive for surface consumption. Forward
    /// homogeneous reaction extent produces species with positive authored
    /// stoichiometric coefficients, reducing the transport flux needed from
    /// the bulk. Continuation from the equilibrated zero-flux state avoids
    /// imposing a reaction-specific initial guess.
    pub fn reactive_electroneutral_surface(
        self,
        species: &[ElectrodiffusionSpecies<'_>],
        network: &LocalEquilibriumNetwork<'_>,
        bulk_concentrations_mol_per_m3: &[f64],
        faradaic_consumed_fluxes_mol_per_m2_s: &[f64],
        options: ReactiveNernstPlanckOptions,
    ) -> Result<ReactiveNernstPlanckState, ReactiveElectrodiffusionError> {
        if !options.mass_action_tolerance.is_finite()
            || options.mass_action_tolerance <= 0.0
            || options.maximum_newton_iterations == 0
            || !options.minimum_continuation_step.is_finite()
            || !(0.0..=1.0).contains(&options.minimum_continuation_step)
            || options.minimum_continuation_step == 0.0
        {
            return Err(ReactiveElectrodiffusionError::InvalidOptions);
        }
        self.validate_species_and_inputs(species, bulk_concentrations_mol_per_m3, None)?;
        if faradaic_consumed_fluxes_mol_per_m2_s.len() != species.len() {
            return Err(
                ElectrodiffusionError::InvalidInput("wrong number of fluxes".into()).into(),
            );
        }
        for ((transport, equilibrium), flux) in species
            .iter()
            .zip(network.species)
            .zip(faradaic_consumed_fluxes_mol_per_m2_s)
        {
            if transport.id != equilibrium.id || transport.charge != equilibrium.charge {
                return Err(ReactiveElectrodiffusionError::SpeciesMismatch(
                    equilibrium.id.into(),
                ));
            }
            if !flux.is_finite() {
                return Err(ElectrodiffusionError::InvalidInput(transport.id.into()).into());
            }
        }
        if species.len() != network.species.len() {
            return Err(ReactiveElectrodiffusionError::SpeciesMismatch(
                "different species counts".into(),
            ));
        }
        let stoichiometry = network.validate()?;
        let bulk_equilibrium = network.equilibrate(bulk_concentrations_mol_per_m3)?;
        if bulk_equilibrium
            .concentrations_mol_per_m3
            .iter()
            .zip(bulk_concentrations_mol_per_m3)
            .any(|(solved, authored)| !relative_close(*solved, *authored, 1.0e-8))
        {
            return Err(ReactiveElectrodiffusionError::BulkNotEquilibrated);
        }

        let flux_scale = species
            .iter()
            .zip(bulk_concentrations_mol_per_m3)
            .map(|(entry, concentration)| {
                entry.diffusivity_m2_per_s / self.layer_thickness_m * concentration.max(1.0)
            })
            .chain(
                faradaic_consumed_fluxes_mol_per_m2_s
                    .iter()
                    .map(|value| value.abs()),
            )
            .fold(1.0e-12, f64::max);
        let mut extents = vec![0.0; network.reactions.len()];
        let mut lambda = 0.0_f64;
        let mut continuation_step = 0.125_f64;
        let mut final_state = None;
        while lambda < 1.0 {
            let target = (lambda + continuation_step).min(1.0);
            let mut guess = extents.clone();
            if lambda > 0.0 {
                for value in &mut guess {
                    *value *= target / lambda;
                }
            }
            match solve_reactive_stage(
                self,
                species,
                network,
                &stoichiometry,
                bulk_concentrations_mol_per_m3,
                faradaic_consumed_fluxes_mol_per_m2_s,
                target,
                guess,
                flux_scale,
                options,
            ) {
                Ok(state) => {
                    extents.clone_from(&state.homogeneous_reaction_flux_extents_mol_per_m2_s);
                    final_state = Some(state);
                    lambda = target;
                    continuation_step = (continuation_step * 1.5).min(1.0 - lambda);
                }
                Err(ReactiveElectrodiffusionError::DidNotConverge)
                | Err(ReactiveElectrodiffusionError::Transport(
                    ElectrodiffusionError::NotBracketed | ElectrodiffusionError::DidNotConverge,
                )) => {
                    continuation_step *= 0.5;
                    if continuation_step < options.minimum_continuation_step {
                        return Err(ReactiveElectrodiffusionError::DidNotConverge);
                    }
                }
                Err(error) => return Err(error),
            }
        }
        final_state.ok_or(ReactiveElectrodiffusionError::DidNotConverge)
    }

    fn validate_species_and_inputs(
        self,
        species: &[ElectrodiffusionSpecies<'_>],
        left: &[f64],
        right: Option<&[f64]>,
    ) -> Result<(), ElectrodiffusionError> {
        if !self.temperature_k.is_finite()
            || self.temperature_k <= 0.0
            || !self.layer_thickness_m.is_finite()
            || self.layer_thickness_m <= 0.0
            || !self.minimum_potential_difference_v.is_finite()
            || !self.maximum_potential_difference_v.is_finite()
            || self.maximum_potential_difference_v <= self.minimum_potential_difference_v
            || self
                .potential_tolerance_v
                .is_some_and(|floor| !floor.is_finite() || floor <= 0.0)
            || !self.current_tolerance_a_per_m2.is_finite()
            || self.current_tolerance_a_per_m2 <= 0.0
            || !self.charge_tolerance_mol_per_m3.is_finite()
            || self.charge_tolerance_mol_per_m3 <= 0.0
            || self.maximum_iterations == 0
            || species.is_empty()
            || left.len() != species.len()
            || right.is_some_and(|values| values.len() != species.len())
        {
            return Err(ElectrodiffusionError::InvalidDomain);
        }
        let mut ids = BTreeSet::new();
        let mut has_positive = false;
        let mut has_negative = false;
        for (index, entry) in species.iter().enumerate() {
            if entry.id.trim().is_empty()
                || !ids.insert(entry.id)
                || !entry.diffusivity_m2_per_s.is_finite()
                || entry.diffusivity_m2_per_s <= 0.0
            {
                return Err(ElectrodiffusionError::InvalidSpecies(entry.id.into()));
            }
            has_positive |= entry.charge > 0;
            has_negative |= entry.charge < 0;
            if !valid_concentration(left[index])
                || right.is_some_and(|values| !valid_concentration(values[index]))
            {
                return Err(ElectrodiffusionError::InvalidInput(entry.id.into()));
            }
        }
        if !has_positive || !has_negative {
            return Err(ElectrodiffusionError::MissingCountercharge);
        }
        Ok(())
    }
}

fn relative_close(left: f64, right: f64, tolerance: f64) -> bool {
    (left - right).abs() <= tolerance * left.abs().max(right.abs()).max(1.0)
}

#[allow(clippy::too_many_arguments)]
fn solve_reactive_stage(
    domain: NernstPlanckDomain,
    species: &[ElectrodiffusionSpecies<'_>],
    network: &LocalEquilibriumNetwork<'_>,
    stoichiometry: &[Vec<f64>],
    bulk: &[f64],
    faradaic_fluxes: &[f64],
    continuation: f64,
    mut extents: Vec<f64>,
    flux_scale: f64,
    options: ReactiveNernstPlanckOptions,
) -> Result<ReactiveNernstPlanckState, ReactiveElectrodiffusionError> {
    for _ in 0..options.maximum_newton_iterations {
        let (transport, residual) = reactive_residual(
            domain,
            species,
            network,
            stoichiometry,
            bulk,
            faradaic_fluxes,
            continuation,
            &extents,
        )?;
        let maximum_residual = residual.iter().map(|value| value.abs()).fold(0.0, f64::max);
        if maximum_residual <= options.mass_action_tolerance {
            return Ok(ReactiveNernstPlanckState {
                transport,
                homogeneous_reaction_flux_extents_mol_per_m2_s: extents,
                maximum_mass_action_residual: maximum_residual,
            });
        }
        let mut jacobian = vec![vec![0.0; extents.len()]; extents.len()];
        for column in 0..extents.len() {
            let step = 1.0e-6 * extents[column].abs().max(flux_scale);
            let mut shifted = extents.clone();
            shifted[column] += step;
            let plus = reactive_residual(
                domain,
                species,
                network,
                stoichiometry,
                bulk,
                faradaic_fluxes,
                continuation,
                &shifted,
            )
            .ok()
            .map(|(_, value)| value);
            shifted[column] = extents[column] - step;
            let minus = reactive_residual(
                domain,
                species,
                network,
                stoichiometry,
                bulk,
                faradaic_fluxes,
                continuation,
                &shifted,
            )
            .ok()
            .map(|(_, value)| value);
            for row in 0..extents.len() {
                jacobian[row][column] = match (&plus, &minus) {
                    (Some(plus), Some(minus)) => (plus[row] - minus[row]) / (2.0 * step),
                    (Some(plus), None) => (plus[row] - residual[row]) / step,
                    (None, Some(minus)) => (residual[row] - minus[row]) / step,
                    (None, None) => return Err(ReactiveElectrodiffusionError::DidNotConverge),
                };
            }
        }
        let direction = solve_square(jacobian, residual.iter().map(|value| -*value).collect())
            .ok_or(ReactiveElectrodiffusionError::DidNotConverge)?;
        let mut line_scale = 1.0;
        let mut accepted = None;
        for _ in 0..40 {
            let trial = extents
                .iter()
                .zip(&direction)
                .map(|(value, change)| value + line_scale * change)
                .collect::<Vec<_>>();
            if let Ok((_, trial_residual)) = reactive_residual(
                domain,
                species,
                network,
                stoichiometry,
                bulk,
                faradaic_fluxes,
                continuation,
                &trial,
            ) {
                let trial_merit = trial_residual
                    .iter()
                    .map(|value| value.abs())
                    .fold(0.0, f64::max);
                if trial_merit < maximum_residual {
                    accepted = Some(trial);
                    break;
                }
            }
            line_scale *= 0.5;
        }
        extents = accepted.ok_or(ReactiveElectrodiffusionError::DidNotConverge)?;
    }
    Err(ReactiveElectrodiffusionError::DidNotConverge)
}

#[allow(clippy::too_many_arguments)]
fn reactive_residual(
    domain: NernstPlanckDomain,
    species: &[ElectrodiffusionSpecies<'_>],
    network: &LocalEquilibriumNetwork<'_>,
    stoichiometry: &[Vec<f64>],
    bulk: &[f64],
    faradaic_fluxes: &[f64],
    continuation: f64,
    reaction_flux_extents: &[f64],
) -> Result<(NernstPlanckState, Vec<f64>), ReactiveElectrodiffusionError> {
    let fluxes = faradaic_fluxes
        .iter()
        .enumerate()
        .map(|(index, faradaic)| {
            continuation * faradaic
                - stoichiometry
                    .iter()
                    .zip(reaction_flux_extents)
                    .map(|(reaction, extent)| reaction[index] * extent)
                    .sum::<f64>()
        })
        .collect::<Vec<_>>();
    let transport = domain.electroneutral_surface(species, bulk, &fluxes)?;
    let residual =
        network.mass_action_residuals(&transport.right_concentrations_mol_per_m3, stoichiometry);
    Ok((transport, residual))
}

fn valid_concentration(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn charge_concentration(species: &[ElectrodiffusionSpecies<'_>], concentrations: &[f64]) -> f64 {
    species
        .iter()
        .zip(concentrations)
        .map(|(entry, concentration)| f64::from(entry.charge) * concentration)
        .sum()
}

fn require_electroneutral(
    species: &[ElectrodiffusionSpecies<'_>],
    concentrations: &[f64],
    boundary: &'static str,
) -> Result<(), ElectrodiffusionError> {
    let charge = charge_concentration(species, concentrations);
    let scale = species
        .iter()
        .zip(concentrations)
        .map(|(entry, concentration)| f64::from(entry.charge).abs() * concentration)
        .sum::<f64>()
        .max(1.0);
    if charge.abs() <= 1e-10 * scale {
        Ok(())
    } else {
        Err(ElectrodiffusionError::NonElectroneutralBoundary(boundary))
    }
}

fn bernoulli(value: f64) -> f64 {
    if value.abs() < 1e-5 {
        let squared = value * value;
        1.0 - value / 2.0 + squared / 12.0 - squared * squared / 720.0
    } else {
        value / value.exp_m1()
    }
}

fn dimensionless_potential(
    domain: NernstPlanckDomain,
    charge: i32,
    potential_difference_v: f64,
) -> f64 {
    f64::from(charge) * FARADAY * potential_difference_v / (GAS_CONSTANT * domain.temperature_k)
}

fn fluxes_at_potential(
    domain: NernstPlanckDomain,
    species: &[ElectrodiffusionSpecies<'_>],
    left: &[f64],
    right: &[f64],
    potential_difference_v: f64,
) -> Vec<f64> {
    species
        .iter()
        .zip(left)
        .zip(right)
        .map(|((entry, left), right)| {
            let psi = dimensionless_potential(domain, entry.charge, potential_difference_v);
            entry.diffusivity_m2_per_s / domain.layer_thickness_m
                * (left * bernoulli(psi) - right * bernoulli(-psi))
        })
        .collect()
}

fn concentrations_for_fluxes(
    domain: NernstPlanckDomain,
    species: &[ElectrodiffusionSpecies<'_>],
    bulk: &[f64],
    fluxes: &[f64],
    potential_difference_v: f64,
) -> Option<Vec<f64>> {
    species
        .iter()
        .zip(bulk)
        .zip(fluxes)
        .map(|((entry, bulk), flux)| {
            let psi = dimensionless_potential(domain, entry.charge, potential_difference_v);
            let right = (bulk * bernoulli(psi)
                - flux * domain.layer_thickness_m / entry.diffusivity_m2_per_s)
                / bernoulli(-psi);
            (right.is_finite() && right >= 0.0).then_some(right)
        })
        .collect()
}

fn ionic_current_density(species: &[ElectrodiffusionSpecies<'_>], fluxes: &[f64]) -> f64 {
    FARADAY
        * species
            .iter()
            .zip(fluxes)
            .map(|(entry, flux)| f64::from(entry.charge) * flux)
            .sum::<f64>()
}

fn bounded_root(
    domain: NernstPlanckDomain,
    residual_tolerance: f64,
    residual: impl Fn(f64) -> Option<f64>,
) -> Result<f64, ElectrodiffusionError> {
    const SCAN_INTERVALS: usize = 512;
    let width = domain.maximum_potential_difference_v - domain.minimum_potential_difference_v;
    let mut previous: Option<(f64, f64)> = None;
    for index in 0..=SCAN_INTERVALS {
        let potential =
            domain.minimum_potential_difference_v + width * index as f64 / SCAN_INTERVALS as f64;
        let Some(value) = residual(potential).filter(|value| value.is_finite()) else {
            continue;
        };
        if value.abs() <= residual_tolerance {
            return Ok(potential);
        }
        if let Some((mut lower, mut lower_value)) = previous {
            if value.signum() != lower_value.signum() {
                let mut upper = potential;
                for _ in 0..domain.maximum_iterations {
                    let middle = 0.5 * (lower + upper);
                    if middle <= lower || middle >= upper {
                        // The bracket is one `f64` wide: no further halving
                        // can move the residual, so the caller has asked for a
                        // residual finer than the root can be resolved to.
                        return Err(ElectrodiffusionError::DidNotConverge);
                    }
                    let Some(middle_value) = residual(middle) else {
                        upper = middle;
                        continue;
                    };
                    if middle_value.abs() <= residual_tolerance {
                        return Ok(middle);
                    }
                    if domain
                        .potential_tolerance_v
                        .is_some_and(|floor| upper - lower <= floor)
                    {
                        return Err(ElectrodiffusionError::DidNotConverge);
                    }
                    if middle_value.signum() == lower_value.signum() {
                        lower = middle;
                        lower_value = middle_value;
                    } else {
                        upper = middle;
                    }
                }
                return Err(ElectrodiffusionError::DidNotConverge);
            }
        }
        previous = Some((potential, value));
    }
    Err(ElectrodiffusionError::NotBracketed)
}

#[cfg(test)]
mod tests;
