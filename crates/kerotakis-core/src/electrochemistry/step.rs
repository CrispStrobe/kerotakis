//! Interfacial coupling, step proposal, and time-integrated electrochemical advance.

use super::*;

/// One species activity in a reduction half-reaction. Coefficients follow the
/// usual reaction quotient convention: products positive, reactants negative;
/// pure solids and liquids are omitted because their activity is one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EquilibriumActivity<'a> {
    pub species: &'a str,
    pub coefficient: f64,
    pub activity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivitySource {
    ResolvedAqueous,
    OwnedIdealGas,
    /// Unit fugacity used by a parameterisation explicitly referred to the
    /// standard gas state (for example a standard-state hydrogen-evolution
    /// polarization curve). This is a declared thermodynamic reference, not
    /// an estimate of absent headspace gas and not an arbitrary activity
    /// floor.
    StandardStateGas,
    PurePhase,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActivityRequirement<'a> {
    pub species: &'a str,
    pub coefficient: f64,
    pub source: ActivitySource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActivityResolutionError {
    pub species: String,
    pub source: ActivitySource,
}

/// Resolve a reaction quotient from authoritative vessel state. A missing gas
/// in an open boundary or an unsolved aqueous activity is a typed gap; only a
/// declared pure phase receives unit activity.
pub fn resolve_equilibrium_activities<'a>(
    vessel: &crate::Vessel,
    requirements: &[ActivityRequirement<'a>],
) -> Result<Vec<EquilibriumActivity<'a>>, ActivityResolutionError> {
    requirements
        .iter()
        .map(|requirement| {
            let species_id = crate::SpeciesId::new(requirement.species);
            let activity = match requirement.source {
                ActivitySource::ResolvedAqueous => vessel.resolved_aqueous_activity(&species_id),
                ActivitySource::OwnedIdealGas => vessel.ideal_gas_activity(&species_id),
                ActivitySource::StandardStateGas => crate::species::lookup(&species_id)
                    .filter(|species| species.standard_phase == crate::Phase::Gas)
                    .map(|_| 1.0),
                ActivitySource::PurePhase => crate::species::lookup(&species_id)
                    .filter(|species| {
                        matches!(
                            species.standard_phase,
                            crate::Phase::Solid | crate::Phase::Liquid
                        )
                    })
                    .map(|_| 1.0),
            }
            .ok_or_else(|| ActivityResolutionError {
                species: requirement.species.to_owned(),
                source: requirement.source,
            })?;
            Ok(EquilibriumActivity {
                species: requirement.species,
                coefficient: requirement.coefficient,
                activity,
            })
        })
        .collect()
}

/// Compute the equilibrium potential from a complete activity quotient.
pub fn equilibrium_potential_v(
    standard_reduction_potential_v: f64,
    electrons: f64,
    temperature_k: f64,
    activities: &[EquilibriumActivity<'_>],
) -> Result<f64, ElectrochemistryError> {
    if activities.iter().any(|term| {
        term.species.trim().is_empty()
            || !term.coefficient.is_finite()
            || !term.activity.is_finite()
            || term.activity <= 0.0
    }) {
        return Err(ElectrochemistryError::InvalidCondition(
            "reaction-quotient activities must be named, finite and positive",
        ));
    }
    let ln_q = activities
        .iter()
        .map(|term| term.coefficient * term.activity.ln())
        .sum();
    crate::relations::nernst_reaction_quotient(
        standard_reduction_potential_v,
        electrons,
        ln_q,
        crate::Kelvin(temperature_k),
    )
    .ok_or(ElectrochemistryError::InvalidCondition(
        "standard potential, electron count and temperature must be physical",
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub enum CandidateReactionError {
    Parameters(ParameterSelectionError),
    Scaling(&'static str),
    Equilibrium(ElectrochemistryError),
}

/// Join thermodynamic activities to exactly one valid kinetic record. This is
/// the generic adapter used by acid-metal, corrosion, plating and battery
/// routes; it contains no reaction-specific branching.
#[allow(clippy::too_many_arguments)]
pub fn parameterized_partial_reaction<'a>(
    records: &'a [ExchangeCurrentRecord],
    reaction: &'a str,
    electrode_material: &str,
    standard_reduction_potential_v: f64,
    temperature_k: f64,
    domain_activities: &[(String, f64)],
    surface_preparation: Option<&str>,
    hydrodynamics: HydrodynamicCondition,
    quotient_activities: &[EquilibriumActivity<'_>],
    reactive_area_ratio: f64,
    limiting_current_anodic_a_per_m2: Option<f64>,
    limiting_current_cathodic_a_per_m2: Option<f64>,
) -> Result<PartialReaction<'a>, CandidateReactionError> {
    let record = select_exchange_current(
        records,
        reaction,
        electrode_material,
        temperature_k,
        domain_activities,
        surface_preparation,
        hydrodynamics,
    )
    .map_err(CandidateReactionError::Parameters)?;
    let equilibrium_potential_v = equilibrium_potential_v(
        standard_reduction_potential_v,
        record.kinetics.electrons_per_extent(),
        temperature_k,
        quotient_activities,
    )
    .map_err(CandidateReactionError::Equilibrium)?;
    let kinetics = record
        .kinetics_at(temperature_k, domain_activities)
        .map_err(CandidateReactionError::Scaling)?;
    Ok(PartialReaction {
        id: reaction,
        parameter_record_id: Some(&record.id),
        equilibrium_potential_v,
        kinetics,
        reactive_area_ratio,
        limiting_current_anodic_a_per_m2,
        limiting_current_cathodic_a_per_m2,
        film_resistance_ohm_m2: 0.0,
    })
}

/// Matter reservoir changed by an electrochemical half-reaction written in
/// its anodic direction (electrons produced). Negative solved extent applies
/// the reverse, cathodic direction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FaradaicReservoir<'a> {
    Bulk {
        species: &'a str,
        phase: crate::Phase,
    },
    ElectrodeSubstrate {
        electrode: &'a str,
    },
    ElectrodeDeposit {
        electrode: &'a str,
        species: &'a str,
        growth: Option<crate::compartment::DepositGrowthModel>,
        effect: Option<PassivationEffect>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaradaicTerm<'a> {
    pub reservoir: FaradaicReservoir<'a>,
    /// Moles created per mole of anodic extent; negative consumes.
    pub coefficient: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaradaicHalfReaction<'a> {
    pub id: &'a str,
    pub electrons_produced: f64,
    pub terms: &'a [FaradaicTerm<'a>],
}

/// A complete, data-driven electrode reaction available to the runtime.
///
/// Quotient inputs determine the reversible potential. Kinetic-domain inputs
/// select a measured parameter record and are deliberately separate: surface
/// poisons, catalysts and supporting electrolyte can constrain a fit without
/// belonging in the balanced half-reaction quotient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectrochemicalReactionDefinition<'a> {
    pub id: &'a str,
    pub standard_reduction_potential_v: f64,
    pub quotient_requirements: &'a [ActivityRequirement<'a>],
    pub kinetic_domain_requirements: &'a [ActivityRequirement<'a>],
    /// How this reaction obtains the currently available area.
    pub surface_availability: SurfaceAvailabilityModel,
    /// Mass-transfer ceilings per real reactive area, before the surface-area
    /// multiplier is applied.
    pub anodic_transport: Option<CurrentLimitModel>,
    pub cathodic_transport: Option<CurrentLimitModel>,
    pub anodic_transported_species: Option<TransportedSpecies<'a>>,
    pub cathodic_transported_species: Option<TransportedSpecies<'a>>,
    /// Species whose steady interfacial activities are coupled through their
    /// stoichiometric fluxes. The coefficient uses the same anodic-direction
    /// sign convention as `anodic_terms`: positive is produced and negative
    /// is consumed. This supports any number of reactants and products; the
    /// legacy directional pair above remains available for one-species data.
    pub interfacial_transport: &'a [InterfacialTransportTerm<'a>],
    /// Optional fast homogeneous chemistry in the same lumped diffusion
    /// layer. The adapter validates its evidence and transport timescales;
    /// it never silently treats an arbitrary reaction as instantaneous.
    pub local_equilibrium: Option<InterfacialLocalEquilibrium<'a>>,
    pub film_resistance: FilmResistanceModel,
    /// Atom-balanced matter bookkeeping in the anodic direction.
    pub anodic_terms: &'a [FaradaicTerm<'a>],
    pub electrons_produced: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterfacialLocalEquilibrium<'a> {
    pub network: crate::local_equilibrium::LocalEquilibriumNetwork<'a>,
    pub validity: crate::local_equilibrium::LocalEquilibriumValidity,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportedSpecies<'a> {
    pub species: &'a str,
    /// Positive reactant moles consumed per mole of reaction extent.
    pub moles_per_extent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterfacialTransportTerm<'a> {
    pub species: &'a str,
    /// Moles produced per mole of anodic reaction extent. Negative consumes.
    /// Zero is allowed only for a species participating in the attached
    /// homogeneous local-equilibrium network.
    pub coefficient: f64,
    pub transport: CurrentLimitModel,
    /// Optional molar activity coefficient for a species absent from the bulk.
    /// For a nonzero bulk concentration the solver preserves the resolved
    /// bulk activity-to-concentration ratio instead.
    pub zero_bulk_activity_coefficient: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InterfacialCondition {
    pub reaction_id: String,
    pub species: String,
    pub bulk_concentration_mol_per_m3: f64,
    pub surface_concentration_mol_per_m3: f64,
    pub bulk_activity: f64,
    pub surface_activity: f64,
    pub bulk_equilibrium_potential_v: f64,
    pub surface_equilibrium_potential_v: f64,
    pub depleted_at_surface: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub transient: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_ph: Option<f64>,
    /// The migration potential across the diffusion layer, surface minus bulk,
    /// in volts. Present only where the coupled Nernst-Planck boundary solved
    /// this species' surface composition. Absent means no migration model ran,
    /// never that the potential drop was zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration_potential_v: Option<f64>,
}

pub(super) fn is_false(value: &bool) -> bool {
    !*value
}

/// Exact kinetic evidence used by a solved proposal. Bounds remain bounds:
/// clients can display or deliberately sweep them without the engine
/// inventing an independence assumption or probability distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AppliedKineticParameters {
    pub reaction_id: String,
    pub record_id: String,
    pub evidence: KineticEvidenceKind,
    /// Condition-adjusted parameters actually supplied to the solver.
    pub nominal: ElectrodeKineticModel,
    /// Parameters at the source's declared reference condition.
    pub reference: ElectrodeKineticModel,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scaling: Option<KineticConditionScaling>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter_envelope: Option<KineticParameterEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directional_tafel_envelope: Option<DirectionalTafelEnvelope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relative_uncertainty: Option<f64>,
    pub uncertainty_note: String,
    pub source: String,
    pub license: PermissiveDataLicense,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum FilmResistanceModel {
    None,
    Measured { ohm_m2: f64 },
    FromDeposits,
}

impl FilmResistanceModel {
    fn resolve(self, electrode: &crate::ElectrodeState) -> Result<f64, &'static str> {
        match self {
            Self::None => Ok(0.0),
            Self::Measured { ohm_m2 } if ohm_m2.is_finite() && ohm_m2 >= 0.0 => Ok(ohm_m2),
            Self::Measured { .. } => {
                Err("measured film resistance must be finite and non-negative")
            }
            Self::FromDeposits => electrode.deposit_film_resistance_ohm_m2(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum SurfaceAvailabilityModel {
    /// Reaction-specific measured or modelled availability.
    Explicit { fraction: f64 },
    /// Conservative availability computed from characterised deposit layers.
    FromDeposits,
}

impl SurfaceAvailabilityModel {
    fn resolve(self, electrode: &crate::ElectrodeState) -> Result<f64, &'static str> {
        match self {
            Self::Explicit { fraction }
                if fraction.is_finite() && (0.0..=1.0).contains(&fraction) =>
            {
                Ok(fraction)
            }
            Self::Explicit { .. } => {
                Err("explicit surface availability must be within zero and one")
            }
            Self::FromDeposits => electrode.deposit_available_fraction(),
        }
    }
}

/// How a partial reaction obtains its transport ceiling. A directly measured
/// ceiling remains representable, while common geometries compute it from
/// physical inputs instead of scripting a result.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "model", rename_all = "snake_case")]
pub enum CurrentLimitModel {
    MeasuredCurrentDensity {
        amperes_per_m2: f64,
    },
    DiffusionLayer(crate::heterogeneous::DiffusionLayerTransport),
    /// Persist the lumped Nernst-layer concentration across clock slices.
    TransientDiffusionLayer(crate::heterogeneous::DiffusionLayerTransport),
    RotatingDisk(crate::heterogeneous::RotatingDiskTransport),
}

impl CurrentLimitModel {
    pub fn current_density_limit(
        self,
        electrons_per_extent: f64,
        transported_moles_per_extent: f64,
    ) -> Result<f64, crate::heterogeneous::SurfaceRateError> {
        if !transported_moles_per_extent.is_finite() || transported_moles_per_extent <= 0.0 {
            return Err(crate::heterogeneous::SurfaceRateError::InvalidTransport);
        }
        match self {
            Self::MeasuredCurrentDensity { amperes_per_m2 }
                if amperes_per_m2.is_finite() && amperes_per_m2 > 0.0 =>
            {
                Ok(amperes_per_m2)
            }
            Self::MeasuredCurrentDensity { .. } => {
                Err(crate::heterogeneous::SurfaceRateError::InvalidTransport)
            }
            Self::DiffusionLayer(model) | Self::TransientDiffusionLayer(model) => {
                model.current_density_limit(electrons_per_extent / transported_moles_per_extent)
            }
            Self::RotatingDisk(model) => {
                model.current_density_limit(electrons_per_extent / transported_moles_per_extent)
            }
        }
    }

    fn surface_concentration(
        self,
        current_density_per_real_area: f64,
        electrons_per_extent: f64,
        moles_per_extent: f64,
    ) -> Result<(f64, f64), crate::heterogeneous::SurfaceRateError> {
        if !current_density_per_real_area.is_finite()
            || !electrons_per_extent.is_finite()
            || electrons_per_extent <= 0.0
            || !moles_per_extent.is_finite()
            || moles_per_extent <= 0.0
        {
            return Err(crate::heterogeneous::SurfaceRateError::InvalidTransport);
        }
        let consumed_flux = current_density_per_real_area.abs() / (electrons_per_extent * FARADAY)
            * moles_per_extent;
        match self {
            Self::DiffusionLayer(model) => Ok((
                model.bulk_concentration_mol_per_m3,
                model.surface_concentration(consumed_flux)?,
            )),
            Self::RotatingDisk(model) => {
                let limit = model.current_density_limit(electrons_per_extent / moles_per_extent)?;
                let fraction = (1.0 - current_density_per_real_area.abs() / limit).clamp(0.0, 1.0);
                Ok((
                    model.bulk_concentration_mol_per_m3,
                    model.bulk_concentration_mol_per_m3 * fraction,
                ))
            }
            Self::MeasuredCurrentDensity { .. } | Self::TransientDiffusionLayer(_) => {
                Err(crate::heterogeneous::SurfaceRateError::InvalidTransport)
            }
        }
    }

    pub(super) fn surface_concentration_from_net_production(
        self,
        net_production_mol_per_m2_s: f64,
    ) -> Result<(f64, f64), crate::heterogeneous::SurfaceRateError> {
        use crate::heterogeneous::SurfaceRateError;

        if !net_production_mol_per_m2_s.is_finite() {
            return Err(SurfaceRateError::InvalidTransport);
        }
        let (bulk, coefficient_m_per_s) = match self {
            Self::DiffusionLayer(model) => {
                if !model.diffusivity_m2_per_s.is_finite()
                    || model.diffusivity_m2_per_s <= 0.0
                    || !model.bulk_concentration_mol_per_m3.is_finite()
                    || model.bulk_concentration_mol_per_m3 < 0.0
                    || !model.diffusion_layer_m.is_finite()
                    || model.diffusion_layer_m <= 0.0
                {
                    return Err(SurfaceRateError::InvalidTransport);
                }
                (
                    model.bulk_concentration_mol_per_m3,
                    model.diffusivity_m2_per_s / model.diffusion_layer_m,
                )
            }
            Self::RotatingDisk(model) => {
                // Levich's current limit is n F k_m c_bulk. Computing k_m
                // directly also remains defined for a zero bulk concentration.
                if !model.diffusivity_m2_per_s.is_finite()
                    || model.diffusivity_m2_per_s <= 0.0
                    || !model.bulk_concentration_mol_per_m3.is_finite()
                    || model.bulk_concentration_mol_per_m3 < 0.0
                    || !model.kinematic_viscosity_m2_per_s.is_finite()
                    || model.kinematic_viscosity_m2_per_s <= 0.0
                    || !model.rotation_rate_rpm.is_finite()
                    || model.rotation_rate_rpm < 0.0
                {
                    return Err(SurfaceRateError::InvalidTransport);
                }
                let omega = model.rotation_rate_rpm * std::f64::consts::TAU / 60.0;
                (
                    model.bulk_concentration_mol_per_m3,
                    0.620
                        * model.diffusivity_m2_per_s.powf(2.0 / 3.0)
                        * model.kinematic_viscosity_m2_per_s.powf(-1.0 / 6.0)
                        * omega.sqrt(),
                )
            }
            Self::MeasuredCurrentDensity { .. } | Self::TransientDiffusionLayer(_) => {
                return Err(SurfaceRateError::InvalidTransport);
            }
        };
        if coefficient_m_per_s <= 0.0 {
            return if net_production_mol_per_m2_s.abs() <= f64::EPSILON {
                Ok((bulk, bulk))
            } else {
                Err(SurfaceRateError::InvalidTransport)
            };
        }
        Ok((
            bulk,
            (bulk + net_production_mol_per_m2_s / coefficient_m_per_s).max(0.0),
        ))
    }
}

pub(super) fn nearly_equal(left: f64, right: f64, relative_tolerance: f64) -> bool {
    (left - right).abs() <= relative_tolerance * left.abs().max(right.abs()).max(1.0)
}

/// A charged interfacial local-equilibrium network, validated for the steady
/// constant-field Nernst--Planck boundary in [`crate::electrodiffusion`].
///
/// The diffusion-only adapter transports every network species at its own
/// mass-transfer coefficient and then corrects the composition by homogeneous
/// equilibrium, which closes only when those coefficients agree. The boundary
/// solve needs the opposite thing: one shared layer geometry, with the
/// migration potential — not an equal coefficient — carrying the countercharge.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct MigrationCoupling {
    /// The one physical diffusion layer, in metres, that every network species
    /// crosses.
    pub(super) layer_thickness_m: f64,
    /// Per-species diffusivity in m^2/s, in network order. These may differ.
    pub(super) diffusivities_m2_per_s: Vec<f64>,
    /// Per-species bulk concentration in mol/m^3, in network order.
    pub(super) bulk_mol_per_m3: Vec<f64>,
}

#[derive(Debug, Clone)]
pub(super) struct ValidatedLocalEquilibrium {
    pub(super) bulk: crate::local_equilibrium::LocalEquilibriumState,
    /// `Some` exactly when the authored Faradaic stoichiometry drives net
    /// charge across the layer. No per-species Fick balance can hold such a
    /// surface electroneutral, so migration is a member of the model rather
    /// than a correction applied to its answer.
    pub(super) migration: Option<MigrationCoupling>,
}

pub(super) fn validate_local_equilibrium_coupling(
    definition: &ElectrochemicalReactionDefinition<'_>,
    temperature_k: f64,
    seconds: f64,
) -> Result<Option<ValidatedLocalEquilibrium>, String> {
    let Some(coupling) = definition.local_equilibrium else {
        return Ok(None);
    };
    let count = coupling.network.species.len();
    let mut bulk = Vec::with_capacity(count);
    let mut diffusivities_m2_per_s = Vec::with_capacity(count);
    let mut layers_m = Vec::with_capacity(count);
    let mut compatibility = Vec::with_capacity(count);
    let mut first_mode = None;
    let mut slower_process_time_s = f64::INFINITY;
    let mut faradaic_charge = 0.0;
    for species in coupling.network.species {
        let transported = definition
            .interfacial_transport
            .iter()
            .find(|term| term.species == species.id)
            .ok_or_else(|| {
                format!(
                    "local-equilibrium species {} needs one interfacial transport term",
                    species.id
                )
            })?;
        faradaic_charge += f64::from(species.charge) * transported.coefficient;
        let (mode, compatibility_value, relaxation_time_s, model) = match transported.transport {
            CurrentLimitModel::DiffusionLayer(model) => (
                false,
                model.diffusivity_m2_per_s / model.diffusion_layer_m,
                model
                    .relaxation_time_seconds()
                    .map_err(|reason| format!("invalid local-equilibrium transport: {reason:?}"))?,
                model,
            ),
            CurrentLimitModel::TransientDiffusionLayer(model) => {
                let relaxation = model
                    .relaxation_time_seconds()
                    .map_err(|reason| format!("invalid local-equilibrium transport: {reason:?}"))?;
                (true, relaxation, relaxation, model)
            }
            _ => {
                return Err(
                        "local equilibrium currently requires diffusion-layer transport for every network species"
                            .into(),
                    );
            }
        };
        if first_mode.is_some_and(|first| first != mode) {
            return Err(
                "local-equilibrium species cannot mix steady and transient transport modes".into(),
            );
        }
        first_mode = Some(mode);
        compatibility.push(compatibility_value);
        slower_process_time_s = slower_process_time_s.min(relaxation_time_s);
        bulk.push(model.bulk_concentration_mol_per_m3);
        diffusivities_m2_per_s.push(model.diffusivity_m2_per_s);
        layers_m.push(model.diffusion_layer_m);
    }

    // Which model the network needs is decided by the charge its own authored
    // stoichiometry drives across the layer, not by a caller's preference.
    let migration = if faradaic_charge.abs() > 1e-10 {
        if first_mode == Some(true) {
            return Err(
                "charged interfacial flux needs the steady Nernst-Planck boundary; the transient diffusion layer carries no migration model"
                    .into(),
            );
        }
        let layer_thickness_m = layers_m[0];
        if layers_m
            .iter()
            .any(|layer| !nearly_equal(*layer, layer_thickness_m, 1e-9))
        {
            return Err(
                "charged local-equilibrium species need one common diffusion-layer thickness in metres; the Nernst-Planck boundary is one layer, not one per species"
                    .into(),
            );
        }
        Some(MigrationCoupling {
            layer_thickness_m,
            diffusivities_m2_per_s,
            bulk_mol_per_m3: bulk.clone(),
        })
    } else {
        // Uncharged net flux: the diffusion-only adapter still applies, and it
        // closes only on one common coefficient.
        if let Some((first, rest)) = compatibility.split_first() {
            if rest.iter().any(|value| !nearly_equal(*first, *value, 1e-9)) {
                return Err(if first_mode == Some(true) {
                    "transient local-equilibrium species need one common diffusion relaxation time"
                        .into()
                } else {
                    "steady local-equilibrium species need one common mass-transfer coefficient"
                        .into()
                });
            }
        }
        None
    };

    if first_mode == Some(true) {
        slower_process_time_s = slower_process_time_s.min(seconds);
    }
    coupling
        .validity
        .validate(temperature_k, slower_process_time_s)
        .map_err(|error| error.to_string())?;
    let equilibrated = coupling
        .network
        .equilibrate(&bulk)
        .map_err(|error| error.to_string())?;
    if bulk
        .iter()
        .zip(&equilibrated.concentrations_mol_per_m3)
        .any(|(authored, solved)| !nearly_equal(*authored, *solved, 1e-8))
    {
        return Err(
            "local-equilibrium transport bulk concentrations are not mutually equilibrated".into(),
        );
    }
    let bulk_charge = coupling
        .network
        .species
        .iter()
        .zip(&equilibrated.concentrations_mol_per_m3)
        .map(|(species, concentration)| f64::from(species.charge) * concentration)
        .sum::<f64>();
    if bulk_charge.abs() > 1e-8 {
        // Migration does not rescue this one. The Nernst--Planck boundary
        // requires electroneutral endpoints exactly as the diffusion-only
        // adapter does, so a charged bulk is a network missing its counterion,
        // not a network missing a model.
        return Err(format!(
            "local-equilibrium bulk carries {bulk_charge} mol/m3 of net charge; both the diffusion-only and Nernst-Planck boundaries need an electroneutral bulk, so the network is missing a counterion"
        ));
    }
    Ok(Some(ValidatedLocalEquilibrium {
        bulk: equilibrated,
        migration,
    }))
}

#[derive(Debug, Clone)]
pub struct ElectrochemicalStepProposal {
    pub balance: CurrentBalance,
    pub interfacial_conditions: Vec<InterfacialCondition>,
    pub applied_parameters: Vec<AppliedKineticParameters>,
    /// Unbounded Faraday-law proposal, retained for diagnostics.
    pub requested_delta: crate::delta::StateDelta,
    /// Uniformly inventory-limited proposal safe to conservation-check and
    /// commit atomically.
    pub accepted_delta: crate::delta::StateDelta,
    pub accepted_fraction: f64,
}

#[derive(Debug, Clone)]
pub struct ElectrochemicalAdvanceSegment {
    pub seconds: f64,
    pub balance: CurrentBalance,
    pub interfacial_conditions: Vec<InterfacialCondition>,
    pub applied_parameters: Vec<AppliedKineticParameters>,
    pub delta: crate::delta::StateDelta,
    pub inventory_limited: bool,
}

#[derive(Debug, Clone)]
pub struct ElectrochemicalAdvanceReport {
    pub requested_seconds: f64,
    pub elapsed_seconds: f64,
    pub segments: Vec<ElectrochemicalAdvanceSegment>,
    /// A boundary after at least one committed segment. The caller receives
    /// the physically valid prefix and an exact reason the remainder cannot be
    /// quantified. An error before any segment is still returned as `Err`.
    pub boundary: Option<ElectrochemicalStepError>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElectrochemicalAdvanceOptions {
    pub conservation_tolerance: f64,
    pub maximum_substeps: usize,
    pub minimum_substep_seconds: f64,
    /// Maximum clock slice as a fraction of the fastest transient diffusion
    /// relaxation time. Smaller values tighten nonlinear current/state coupling.
    pub maximum_transient_step_fraction: f64,
}

impl Default for ElectrochemicalAdvanceOptions {
    fn default() -> Self {
        Self {
            conservation_tolerance: 1e-10,
            maximum_substeps: 8192,
            minimum_substep_seconds: 1e-12,
            maximum_transient_step_fraction: 0.02,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElectrochemicalStepError {
    InvalidCondition {
        reason: String,
    },
    InvalidDefinition {
        reaction: String,
        reason: String,
    },
    ElectrodeNotFound {
        electrode: String,
    },
    AmbiguousElectrode {
        electrode: String,
    },
    InvalidElectrode {
        electrode: String,
        reason: String,
    },
    Activity {
        reaction: String,
        error: ActivityResolutionError,
    },
    Candidate {
        reaction: String,
        error: CandidateReactionError,
    },
    Balance(ElectrochemistryError),
    InterfacialDidNotConverge {
        maximum_potential_change_v: f64,
    },
    VanishedInterfacialActivity {
        reaction: String,
        species: String,
    },
    Equilibration {
        reason: String,
    },
    Inventory(Vec<crate::delta::DeltaError>),
    Commit(Vec<crate::delta::DeltaError>),
    DepletionDidNotAdvance,
    TooManyDepletionSubsteps,
    TooManyAdvanceSubsteps,
}

/// Assemble and solve any set of competing electrode reactions against one
/// vessel snapshot. The function is intentionally non-mutating: a clock owner
/// may inspect depletion, shorten the interval, re-equilibrate, and then commit
/// `accepted_delta` exactly once.
#[allow(clippy::too_many_arguments)]
pub fn propose_electrochemical_step<'a>(
    vessel: &crate::Vessel,
    electrode_label: &str,
    records: &'a [ExchangeCurrentRecord],
    definitions: &'a [ElectrochemicalReactionDefinition<'a>],
    seconds: f64,
    hydrodynamics: HydrodynamicCondition,
    control: CellControl,
    transport: TransportLimits,
    solver: CurrentBalanceSolver,
) -> Result<ElectrochemicalStepProposal, ElectrochemicalStepError> {
    if !seconds.is_finite() || seconds < 0.0 {
        return Err(ElectrochemicalStepError::InvalidCondition {
            reason: "duration must be finite and non-negative".into(),
        });
    }
    let temperature_k = vessel.temperature.0;
    if !temperature_k.is_finite() || temperature_k <= 0.0 {
        return Err(ElectrochemicalStepError::InvalidCondition {
            reason: "vessel temperature must be finite and positive".into(),
        });
    }
    let matching: Vec<_> = vessel
        .electrodes
        .iter()
        .filter(|electrode| electrode.label == electrode_label)
        .collect();
    let electrode = match matching.as_slice() {
        [electrode] => *electrode,
        [] => {
            return Err(ElectrochemicalStepError::ElectrodeNotFound {
                electrode: electrode_label.to_owned(),
            });
        }
        _ => {
            return Err(ElectrochemicalStepError::AmbiguousElectrode {
                electrode: electrode_label.to_owned(),
            });
        }
    };
    electrode
        .validate()
        .map_err(|reason| ElectrochemicalStepError::InvalidElectrode {
            electrode: electrode_label.to_owned(),
            reason: reason.to_owned(),
        })?;

    let mut partial_reactions = Vec::with_capacity(definitions.len());
    let mut half_reactions = Vec::with_capacity(definitions.len());
    let mut resolved_quotients = Vec::with_capacity(definitions.len());
    let mut local_couplings: Vec<Option<ValidatedLocalEquilibrium>> =
        Vec::with_capacity(definitions.len());
    let mut reaction_ids = std::collections::BTreeSet::new();
    for definition in definitions {
        if definition.id.trim().is_empty()
            || !reaction_ids.insert(definition.id)
            || !definition.electrons_produced.is_finite()
            || definition.electrons_produced <= 0.0
            || definition.anodic_terms.is_empty()
            || definition.anodic_transported_species.is_some_and(|term| {
                term.species.trim().is_empty()
                    || !term.moles_per_extent.is_finite()
                    || term.moles_per_extent <= 0.0
            })
            || definition.cathodic_transported_species.is_some_and(|term| {
                term.species.trim().is_empty()
                    || !term.moles_per_extent.is_finite()
                    || term.moles_per_extent <= 0.0
            })
            || definition.anodic_transport.is_some()
                != definition.anodic_transported_species.is_some()
            || definition.cathodic_transport.is_some()
                != definition.cathodic_transported_species.is_some()
            || definition
                .anodic_transport
                .is_some_and(|model| matches!(model, CurrentLimitModel::TransientDiffusionLayer(_)))
            || definition
                .cathodic_transport
                .is_some_and(|model| matches!(model, CurrentLimitModel::TransientDiffusionLayer(_)))
            || (!definition.interfacial_transport.is_empty()
                && (definition.anodic_transport.is_some()
                    || definition.cathodic_transport.is_some()))
            || definition.interfacial_transport.iter().any(|term| {
                term.species.trim().is_empty()
                    || !term.coefficient.is_finite()
                    || (term.coefficient == 0.0
                        && !definition.local_equilibrium.is_some_and(|coupling| {
                            coupling
                                .network
                                .species
                                .iter()
                                .any(|species| species.id == term.species)
                        }))
                    || matches!(
                        term.transport,
                        CurrentLimitModel::MeasuredCurrentDensity { .. }
                    )
                    || term
                        .zero_bulk_activity_coefficient
                        .is_some_and(|coefficient| !coefficient.is_finite() || coefficient <= 0.0)
            })
            || definition
                .interfacial_transport
                .iter()
                .enumerate()
                .any(|(index, term)| {
                    definition.interfacial_transport[index + 1..]
                        .iter()
                        .any(|other| other.species == term.species)
                })
        {
            return Err(ElectrochemicalStepError::InvalidDefinition {
                reaction: definition.id.to_owned(),
                reason: "reaction ids must be unique and named; electron counts, terms and optional transport limits must be physical".into(),
            });
        }
        let quotient = resolve_equilibrium_activities(vessel, definition.quotient_requirements)
            .map_err(|error| ElectrochemicalStepError::Activity {
                reaction: definition.id.to_owned(),
                error,
            })?;
        let domain = resolve_equilibrium_activities(vessel, definition.kinetic_domain_requirements)
            .map_err(|error| ElectrochemicalStepError::Activity {
                reaction: definition.id.to_owned(),
                error,
            })?;
        let domain: Vec<_> = domain
            .iter()
            .map(|term| (term.species.to_owned(), term.activity))
            .collect();
        let local_coupling =
            validate_local_equilibrium_coupling(definition, temperature_k, seconds).map_err(
                |reason| ElectrochemicalStepError::InvalidDefinition {
                    reaction: definition.id.to_owned(),
                    reason,
                },
            )?;
        if let Some(term) = definition.interfacial_transport.iter().find(|term| {
            !quotient
                .iter()
                .any(|requirement| requirement.species == term.species)
                && !definition.local_equilibrium.is_some_and(|coupling| {
                    coupling
                        .network
                        .species
                        .iter()
                        .any(|species| species.id == term.species)
                })
        }) {
            return Err(ElectrochemicalStepError::InvalidDefinition {
                reaction: definition.id.to_owned(),
                reason: format!(
                    "transported species {} is absent from the equilibrium quotient",
                    term.species
                ),
            });
        }
        if let (Some(coupling), Some(validated)) =
            (definition.local_equilibrium, local_coupling.as_ref())
        {
            for (species, activity) in coupling
                .network
                .species
                .iter()
                .zip(&validated.bulk.activities)
            {
                if let Some(term) = quotient.iter().find(|term| term.species == species.id) {
                    if !nearly_equal(term.activity, *activity, 1e-8) {
                        return Err(ElectrochemicalStepError::InvalidDefinition {
                            reaction: definition.id.to_owned(),
                            reason: format!(
                                "bulk activity for local-equilibrium species {} disagrees with the electrochemical quotient",
                                species.id
                            ),
                        });
                    }
                }
            }
        }
        let available_fraction =
            definition
                .surface_availability
                .resolve(electrode)
                .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                    reaction: definition.id.to_owned(),
                    reason: reason.to_owned(),
                })?;
        let surface = electrode.reactive_surface(available_fraction);
        surface
            .validate()
            .map_err(|reason| ElectrochemicalStepError::InvalidElectrode {
                electrode: electrode_label.to_owned(),
                reason: format!("{reason:?}"),
            })?;
        let reactive_area_m2 = surface.reactive_area_m2().map_err(|reason| {
            ElectrochemicalStepError::InvalidElectrode {
                electrode: electrode_label.to_owned(),
                reason: format!("{reason:?}"),
            }
        })?;
        let mut anodic_limit = definition
            .anodic_transport
            .zip(definition.anodic_transported_species)
            .map(|(model, transported)| {
                model.current_density_limit(
                    definition.electrons_produced,
                    transported.moles_per_extent,
                )
            })
            .transpose()
            .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                reaction: definition.id.to_owned(),
                reason: format!("invalid anodic transport model: {reason:?}"),
            })?;
        let mut cathodic_limit = definition
            .cathodic_transport
            .zip(definition.cathodic_transported_species)
            .map(|(model, transported)| {
                model.current_density_limit(
                    definition.electrons_produced,
                    transported.moles_per_extent,
                )
            })
            .transpose()
            .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                reaction: definition.id.to_owned(),
                reason: format!("invalid cathodic transport model: {reason:?}"),
            })?;
        for term in definition.interfacial_transport {
            if term.coefficient == 0.0 {
                continue;
            }
            let limit = term
                .transport
                .current_density_limit(definition.electrons_produced, term.coefficient.abs())
                .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                    reaction: definition.id.to_owned(),
                    reason: format!("invalid interfacial transport model: {reason:?}"),
                })?;
            let directional = if term.coefficient < 0.0 {
                &mut anodic_limit
            } else {
                &mut cathodic_limit
            };
            *directional = Some(directional.map_or(limit, |existing| existing.min(limit)));
        }
        let film_resistance = definition
            .film_resistance
            .resolve(electrode)
            .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                reaction: definition.id.to_owned(),
                reason: reason.to_owned(),
            })?;
        let mut partial = parameterized_partial_reaction(
            records,
            definition.id,
            &electrode.material,
            definition.standard_reduction_potential_v,
            temperature_k,
            &domain,
            electrode.surface_preparation.as_deref(),
            hydrodynamics,
            &quotient,
            reactive_area_m2 / surface.geometric_area_m2,
            anodic_limit,
            cathodic_limit,
        )
        .map_err(|error| ElectrochemicalStepError::Candidate {
            reaction: definition.id.to_owned(),
            error,
        })?;
        partial.film_resistance_ohm_m2 = film_resistance;
        partial_reactions.push(partial);
        resolved_quotients.push(quotient);
        local_couplings.push(local_coupling);
        half_reactions.push(FaradaicHalfReaction {
            id: definition.id,
            electrons_produced: definition.electrons_produced,
            terms: definition.anodic_terms,
        });
    }
    let applied_parameters = partial_reactions
        .iter()
        .map(|partial| {
            let record_id = partial
                .parameter_record_id
                .expect("the runtime pipeline only constructs parameterized reactions");
            let record = records
                .iter()
                .find(|record| record.id == record_id)
                .expect("selected record remains in the caller-owned registry");
            AppliedKineticParameters {
                reaction_id: partial.id.to_owned(),
                record_id: record.id.clone(),
                evidence: record.evidence,
                nominal: partial.kinetics,
                reference: record.kinetics,
                scaling: record.scaling.clone(),
                parameter_envelope: record.parameter_envelope,
                directional_tafel_envelope: record.directional_tafel_envelope,
                relative_uncertainty: record.relative_uncertainty,
                uncertainty_note: record.uncertainty_note.clone(),
                source: record.source.clone(),
                license: record.license,
            }
        })
        .collect::<Vec<_>>();

    let transient = electrode
        .double_layer_capacitance_f_per_m2
        .zip(electrode.interfacial_potential_v);
    let interfacial_conditions = |balance: &CurrentBalance,
                                  reactions: &[PartialReaction<'_>],
                                  duration: f64| {
        let mut resolved = Vec::new();
        for (index, ((current, partial), definition)) in balance
            .partial_currents
            .iter()
            .zip(reactions)
            .zip(definitions)
            .enumerate()
        {
            if partial.reactive_area_ratio <= 0.0 {
                continue;
            }
            let current_per_real_area =
                current.current_density_a_per_m2 / partial.reactive_area_ratio;
            let mut local_quotient = resolved_quotients[index].clone();
            let mut species_conditions = Vec::new();
            // Set only when the coupled Nernst-Planck boundary actually ran.
            let mut migration_potential_v: Option<f64> = None;

            if definition.interfacial_transport.is_empty() {
                let directional = if current.current_density_a_per_m2 >= 0.0 {
                    definition
                        .anodic_transport
                        .zip(definition.anodic_transported_species)
                } else {
                    definition
                        .cathodic_transport
                        .zip(definition.cathodic_transported_species)
                };
                if let Some((model, transported)) = directional {
                    let (bulk_concentration, surface_concentration) = model
                        .surface_concentration(
                            current_per_real_area,
                            partial.kinetics.electrons_per_extent(),
                            transported.moles_per_extent,
                        )
                        .map_err(|reason| ElectrochemicalStepError::InvalidDefinition {
                            reaction: partial.id.to_owned(),
                            reason: format!("cannot resolve interfacial transport: {reason:?}"),
                        })?;
                    let quotient_term = local_quotient
                        .iter_mut()
                        .find(|term| term.species == transported.species)
                        .ok_or_else(|| ElectrochemicalStepError::InvalidDefinition {
                            reaction: partial.id.to_owned(),
                            reason: format!(
                                "transported species {} is absent from the equilibrium quotient",
                                transported.species
                            ),
                        })?;
                    let bulk_activity = quotient_term.activity;
                    let surface_activity = if bulk_concentration > 0.0 {
                        bulk_activity * surface_concentration / bulk_concentration
                    } else {
                        0.0
                    };
                    quotient_term.activity = surface_activity;
                    species_conditions.push((
                        transported.species,
                        bulk_concentration,
                        surface_concentration,
                        bulk_activity,
                        surface_activity,
                        false,
                    ));
                }
            } else {
                let extent_flux =
                    current_per_real_area / (partial.kinetics.electrons_per_extent() * FARADAY);
                for transported in definition.interfacial_transport {
                    let net_production = extent_flux * transported.coefficient;
                    let (bulk_concentration, surface_concentration, is_transient) =
                        match transported.transport {
                            CurrentLimitModel::TransientDiffusionLayer(model) => {
                                let initial = electrode
                                    .interfacial_species
                                    .iter()
                                    .find(|state| {
                                        state.reaction_id == partial.id
                                            && state.species == transported.species
                                    })
                                    .map_or(model.bulk_concentration_mol_per_m3, |state| {
                                        state.surface_concentration_mol_per_m3
                                    });
                                let advanced = model
                                    .advance_constant_flux(initial, net_production, duration)
                                    .map_err(|reason| {
                                        ElectrochemicalStepError::InvalidDefinition {
                                            reaction: partial.id.to_owned(),
                                            reason: format!(
                                                "cannot resolve transient interfacial transport: {reason:?}"
                                            ),
                                        }
                                    })?;
                                (
                                    model.bulk_concentration_mol_per_m3,
                                    advanced.surface_concentration_mol_per_m3,
                                    true,
                                )
                            }
                            model => {
                                let (bulk, surface) = model
                                    .surface_concentration_from_net_production(net_production)
                                    .map_err(|reason| {
                                        ElectrochemicalStepError::InvalidDefinition {
                                            reaction: partial.id.to_owned(),
                                            reason: format!(
                                                "cannot resolve interfacial transport: {reason:?}"
                                            ),
                                        }
                                    })?;
                                (bulk, surface, false)
                            }
                        };
                    let quotient_term = local_quotient
                        .iter_mut()
                        .find(|term| term.species == transported.species);
                    let local_species = definition.local_equilibrium.and_then(|coupling| {
                        coupling
                            .network
                            .species
                            .iter()
                            .find(|species| species.id == transported.species)
                    });
                    let bulk_activity = quotient_term.as_ref().map_or_else(
                        || {
                            local_species
                                .expect("transported species was validated against a quotient or local network")
                                .activity_coefficient
                                * bulk_concentration
                                / 1000.0
                        },
                        |term| term.activity,
                    );
                    let surface_activity = if bulk_concentration > 0.0 {
                        bulk_activity * surface_concentration / bulk_concentration
                    } else {
                        transported.zero_bulk_activity_coefficient.or_else(|| {
                            local_species.map(|species| species.activity_coefficient)
                        })
                            .map(|coefficient| coefficient * surface_concentration / 1000.0)
                            .ok_or_else(|| ElectrochemicalStepError::InvalidDefinition {
                                reaction: partial.id.to_owned(),
                                reason: format!(
                                    "transported species {} has zero bulk concentration and needs an explicit activity coefficient",
                                    transported.species
                                ),
                            })?
                    };
                    if let Some(term) = quotient_term {
                        term.activity = surface_activity;
                    }
                    species_conditions.push((
                        transported.species,
                        bulk_concentration,
                        surface_concentration,
                        bulk_activity,
                        surface_activity,
                        is_transient,
                    ));
                }
                if let Some(coupling) = definition.local_equilibrium {
                    let migration = local_couplings[index]
                        .as_ref()
                        .and_then(|validated| validated.migration.as_ref());
                    let (concentrations, activities) = match migration {
                        // A charged Faradaic flux. Transport, migration and the
                        // homogeneous network are one nonlinear problem, so
                        // they are solved together: the surface composition
                        // comes out electroneutral by construction rather than
                        // being inspected for charge afterwards.
                        Some(migration) => {
                            let boundary_species = coupling
                                .network
                                .species
                                .iter()
                                .zip(&migration.diffusivities_m2_per_s)
                                .map(|(species, diffusivity)| {
                                    crate::electrodiffusion::ElectrodiffusionSpecies {
                                        id: species.id,
                                        charge: species.charge,
                                        diffusivity_m2_per_s: *diffusivity,
                                    }
                                })
                                .collect::<Vec<_>>();
                            // `interfacial_transport` counts production at the
                            // surface positive; the boundary counts surface
                            // consumption positive.
                            let consumed_mol_per_m2_s = coupling
                                .network
                                .species
                                .iter()
                                .map(|species| {
                                    -extent_flux
                                        * definition
                                            .interfacial_transport
                                            .iter()
                                            .find(|term| term.species == species.id)
                                            .expect(
                                                "every local-equilibrium species has validated transport",
                                            )
                                            .coefficient
                                })
                                .collect::<Vec<_>>();
                            let domain = crate::electrodiffusion::NernstPlanckDomain {
                                temperature_k,
                                layer_thickness_m: migration.layer_thickness_m,
                                ..Default::default()
                            };
                            let solved = domain
                                .reactive_electroneutral_surface(
                                    &boundary_species,
                                    &coupling.network,
                                    &migration.bulk_mol_per_m3,
                                    &consumed_mol_per_m2_s,
                                    crate::electrodiffusion::ReactiveNernstPlanckOptions::default(),
                                )
                                .map_err(|error| ElectrochemicalStepError::InvalidDefinition {
                                    reaction: partial.id.to_owned(),
                                    reason: format!(
                                        "coupled Nernst-Planck interfacial solve refused: {error}"
                                    ),
                                })?;
                            let activities = coupling
                                .network
                                .species
                                .iter()
                                .zip(&solved.transport.right_concentrations_mol_per_m3)
                                .map(|(species, concentration)| {
                                    species.activity_coefficient * concentration
                                        / crate::local_equilibrium::STANDARD_CONCENTRATION_MOL_PER_M3
                                })
                                .collect::<Vec<_>>();
                            migration_potential_v = Some(solved.transport.potential_difference_v);
                            (solved.transport.right_concentrations_mol_per_m3, activities)
                        }
                        // No net charge crosses the layer, so each species'
                        // own Fick balance already reaches the surface and the
                        // homogeneous network only has to close there.
                        None => {
                            let initial = coupling
                                .network
                                .species
                                .iter()
                                .map(|species| {
                                    species_conditions
                                        .iter()
                                        .find(|condition| condition.0 == species.id)
                                        .expect(
                                            "every local-equilibrium species has validated transport",
                                        )
                                        .2
                                })
                                .collect::<Vec<_>>();
                            let equilibrated =
                                coupling.network.equilibrate(&initial).map_err(|error| {
                                    ElectrochemicalStepError::InvalidDefinition {
                                        reaction: partial.id.to_owned(),
                                        reason: format!(
                                            "cannot resolve local interfacial equilibrium: {error}"
                                        ),
                                    }
                                })?;
                            let charge = coupling
                                .network
                                .species
                                .iter()
                                .zip(&equilibrated.concentrations_mol_per_m3)
                                .map(|(species, concentration)| {
                                    f64::from(species.charge) * concentration
                                })
                                .sum::<f64>();
                            if charge.abs() > 1e-8 {
                                return Err(ElectrochemicalStepError::InvalidDefinition {
                                    reaction: partial.id.to_owned(),
                                    reason: format!(
                                        "uncharged Faradaic flux left {charge} mol/m3 of net charge at the surface; the diffusion-only boundary cannot carry it and the Nernst-Planck boundary is selected by a charged flux, not by a charged surface"
                                    ),
                                });
                            }
                            (
                                equilibrated.concentrations_mol_per_m3,
                                equilibrated.activities,
                            )
                        }
                    };
                    for ((species, concentration), activity) in coupling
                        .network
                        .species
                        .iter()
                        .zip(&concentrations)
                        .zip(&activities)
                    {
                        let condition = species_conditions
                            .iter_mut()
                            .find(|condition| condition.0 == species.id)
                            .expect("every local-equilibrium species has validated transport");
                        condition.2 = *concentration;
                        condition.4 = *activity;
                        if let Some(term) = local_quotient
                            .iter_mut()
                            .find(|term| term.species == species.id)
                        {
                            term.activity = *activity;
                        }
                    }
                }
            }

            let surface_equilibrium_potential_v =
                if species_conditions.iter().all(|condition| condition.4 > 0.0) {
                    equilibrium_potential_v(
                        definition.standard_reduction_potential_v,
                        partial.kinetics.electrons_per_extent(),
                        temperature_k,
                        &local_quotient,
                    )
                    .map_err(ElectrochemicalStepError::Balance)?
                } else {
                    partial.equilibrium_potential_v
                };
            for (
                species,
                bulk_concentration,
                surface_concentration,
                bulk_activity,
                surface_activity,
                transient,
            ) in species_conditions
            {
                resolved.push(InterfacialCondition {
                    reaction_id: partial.id.to_owned(),
                    species: species.to_owned(),
                    bulk_concentration_mol_per_m3: bulk_concentration,
                    surface_concentration_mol_per_m3: surface_concentration,
                    bulk_activity,
                    surface_activity,
                    bulk_equilibrium_potential_v: partial_reactions[index].equilibrium_potential_v,
                    surface_equilibrium_potential_v,
                    depleted_at_surface: surface_concentration
                        <= f64::EPSILON * bulk_concentration.max(1.0),
                    transient,
                    // Only the network the boundary solved. A species outside
                    // it crossed the layer by Fick's law and has no migration
                    // potential to report.
                    migration_potential_v: migration_potential_v.filter(|_| {
                        definition.local_equilibrium.is_some_and(|coupling| {
                            coupling
                                .network
                                .species
                                .iter()
                                .any(|entry| entry.id == species)
                        })
                    }),
                    surface_ph: (species == "H+" && surface_activity > 0.0)
                        .then(|| -surface_activity.log10()),
                });
            }
        }
        Ok(resolved)
    };
    let solve_balance_once = |duration: f64, reactions: &[PartialReaction<'_>]| {
        match transient {
            Some((capacitance, previous_potential)) if duration > 0.0 => solver
                .solve_transient_control(
                    reactions,
                    temperature_k,
                    electrode.area_m2,
                    control,
                    transport,
                    previous_potential,
                    capacitance,
                    duration,
                ),
            Some(_) => Err(ElectrochemistryError::InvalidCondition(
                "a capacitive electrode requires positive elapsed time",
            )),
            None => solver.solve_control(
                reactions,
                temperature_k,
                electrode.area_m2,
                control,
                transport,
            ),
        }
        .map_err(ElectrochemicalStepError::Balance)
    };
    // Couple mass transfer back into the reversible potential.  The bulk
    // quotient seeds the iteration; each solved current gives a surface
    // concentration, which updates that reaction's quotient and hence its
    // Nernst potential. Under-relaxation makes strongly transport-limited
    // multi-reaction systems converge without reaction-specific tuning.
    let solve_interfacial = |duration: f64| {
        let mut reactions = partial_reactions.clone();
        let mut last_change = f64::INFINITY;
        for _ in 0..128 {
            let balance = solve_balance_once(duration, &reactions)?;
            let conditions = interfacial_conditions(&balance, &reactions, duration)?;
            let mut targets = reactions.clone();
            last_change = 0.0_f64;
            for (index, definition) in definitions.iter().enumerate() {
                let reaction_conditions = conditions
                    .iter()
                    .filter(|condition| condition.reaction_id == definition.id)
                    .collect::<Vec<_>>();
                if reaction_conditions.is_empty() {
                    continue;
                }
                let mut local_quotient = resolved_quotients[index].clone();
                for condition in reaction_conditions {
                    let Some(local_term) = local_quotient
                        .iter_mut()
                        .find(|term| term.species == condition.species)
                    else {
                        continue;
                    };
                    if condition.surface_activity <= 0.0 {
                        return Err(ElectrochemicalStepError::VanishedInterfacialActivity {
                            reaction: condition.reaction_id.clone(),
                            species: condition.species.clone(),
                        });
                    }
                    local_term.activity = condition.surface_activity;
                }
                let target = equilibrium_potential_v(
                    definition.standard_reduction_potential_v,
                    reactions[index].kinetics.electrons_per_extent(),
                    temperature_k,
                    &local_quotient,
                )
                .map_err(ElectrochemicalStepError::Balance)?;
                let relaxed = 0.5 * (reactions[index].equilibrium_potential_v + target);
                last_change =
                    last_change.max((relaxed - reactions[index].equilibrium_potential_v).abs());
                targets[index].equilibrium_potential_v = relaxed;
            }
            if last_change <= solver.potential_tolerance_v.max(1e-10) {
                return Ok((balance, conditions, reactions));
            }
            reactions = targets;
        }
        Err(ElectrochemicalStepError::InterfacialDidNotConverge {
            maximum_potential_change_v: last_change,
        })
    };
    let (initial_balance, initial_interfaces, initial_partials) = solve_interfacial(seconds)?;
    let mut initial_matter_delta = faradaic_state_delta(
        &initial_balance,
        &initial_partials,
        &half_reactions,
        electrode.area_m2,
        seconds,
    )
    .map_err(ElectrochemicalStepError::Balance)?;
    let initial_heat = irreversible_ohmic_heat_j(
        &initial_balance,
        &initial_partials,
        electrode.area_m2,
        transport.solution_resistance_ohm,
        seconds,
    )
    .map_err(ElectrochemicalStepError::Balance)?;
    if initial_heat > 0.0 {
        initial_matter_delta = initial_matter_delta.with_thermal(
            crate::delta::ThermalDelta::AddEnergy(crate::Joules(initial_heat)),
        );
    }
    let persist_interfacial_state =
        |mut delta: crate::delta::StateDelta, interfaces: &[InterfacialCondition]| {
            for condition in interfaces.iter().filter(|condition| condition.transient) {
                delta = delta.with_electrode_interfacial_species(
                    electrode_label,
                    &condition.reaction_id,
                    &condition.species,
                    condition.surface_concentration_mol_per_m3,
                );
            }
            delta
        };
    let requested_delta =
        persist_interfacial_state(initial_matter_delta.clone(), &initial_interfaces);
    let requested_delta = if transient.is_some() {
        requested_delta
            .with_electrode_potential(electrode_label, initial_balance.electrode_potential_v)
    } else {
        requested_delta
    };
    let has_transient_transport = definitions.iter().any(|definition| {
        definition.interfacial_transport.iter().any(|term| {
            matches!(
                term.transport,
                CurrentLimitModel::TransientDiffusionLayer(_)
            )
        })
    });

    if transient.is_none() && !has_transient_transport {
        let limited = initial_matter_delta
            .inventory_limited(vessel)
            .map_err(ElectrochemicalStepError::Inventory)?;
        return Ok(ElectrochemicalStepProposal {
            balance: initial_balance,
            interfacial_conditions: initial_interfaces,
            applied_parameters,
            requested_delta,
            accepted_delta: limited.delta,
            accepted_fraction: limited.accepted_fraction,
        });
    }

    // A capacitive current depends on the interval, so a depleted proposal
    // cannot be linearly scaled. Shorten the interval and solve it again until
    // the transient and inventory boundary agree.
    let mut accepted_seconds = seconds;
    let mut balance = initial_balance;
    let mut interfaces = initial_interfaces;
    let mut solved_partials = initial_partials;
    for _ in 0..32 {
        let mut matter_delta = faradaic_state_delta(
            &balance,
            &solved_partials,
            &half_reactions,
            electrode.area_m2,
            accepted_seconds,
        )
        .map_err(ElectrochemicalStepError::Balance)?;
        let heat = irreversible_ohmic_heat_j(
            &balance,
            &solved_partials,
            electrode.area_m2,
            transport.solution_resistance_ohm,
            accepted_seconds,
        )
        .map_err(ElectrochemicalStepError::Balance)?;
        if heat > 0.0 {
            matter_delta = matter_delta
                .with_thermal(crate::delta::ThermalDelta::AddEnergy(crate::Joules(heat)));
        }
        let limited = matter_delta
            .inventory_limited(vessel)
            .map_err(ElectrochemicalStepError::Inventory)?;
        if limited.accepted_fraction >= 1.0 - 1e-12 {
            let accepted_delta = persist_interfacial_state(limited.delta, &interfaces);
            let accepted_delta = if transient.is_some() {
                accepted_delta
                    .with_electrode_potential(electrode_label, balance.electrode_potential_v)
            } else {
                accepted_delta
            };
            return Ok(ElectrochemicalStepProposal {
                interfacial_conditions: interfaces,
                applied_parameters,
                balance: balance.clone(),
                requested_delta,
                accepted_delta,
                accepted_fraction: accepted_seconds / seconds,
            });
        }
        accepted_seconds *= limited.accepted_fraction;
        if accepted_seconds <= seconds.max(1.0) * f64::EPSILON {
            return Err(ElectrochemicalStepError::DepletionDidNotAdvance);
        }
        (balance, interfaces, solved_partials) = solve_interfacial(accepted_seconds)?;
    }
    Err(ElectrochemicalStepError::TooManyDepletionSubsteps)
}

/// Advance a data-driven electrode network through depletion boundaries.
///
/// `equilibrate` owns fast speciation between Faradaic segments. This function
/// owns only electrode kinetics and commits every competing half-reaction as
/// one conserved delta. It is therefore suitable for a clock adapter that
/// excludes legacy displacement/corrosion ownership for the same vessel.
#[allow(clippy::too_many_arguments)]
pub fn advance_electrochemical<'a>(
    vessel: &mut crate::Vessel,
    electrode_label: &str,
    records: &'a [ExchangeCurrentRecord],
    definitions: &'a [ElectrochemicalReactionDefinition<'a>],
    seconds: f64,
    hydrodynamics: HydrodynamicCondition,
    control: CellControl,
    transport: TransportLimits,
    solver: CurrentBalanceSolver,
    options: ElectrochemicalAdvanceOptions,
    equilibrate: &mut dyn FnMut(&mut crate::Vessel) -> Result<(), ElectrochemicalStepError>,
) -> Result<ElectrochemicalAdvanceReport, ElectrochemicalStepError> {
    if !options.conservation_tolerance.is_finite()
        || options.conservation_tolerance < 0.0
        || !options.minimum_substep_seconds.is_finite()
        || options.minimum_substep_seconds <= 0.0
        || !options.maximum_transient_step_fraction.is_finite()
        || options.maximum_transient_step_fraction <= 0.0
        || options.maximum_transient_step_fraction > 1.0
        || options.maximum_substeps == 0
    {
        return Err(ElectrochemicalStepError::InvalidCondition {
            reason: "advance tolerances and substep count must be physical".into(),
        });
    }
    if seconds == 0.0 {
        return Ok(ElectrochemicalAdvanceReport {
            requested_seconds: seconds,
            elapsed_seconds: 0.0,
            segments: Vec::new(),
            boundary: None,
        });
    }

    let mut elapsed = 0.0;
    let mut segments = Vec::new();
    for _ in 0..options.maximum_substeps {
        let remaining = seconds - elapsed;
        if remaining <= seconds.max(1.0) * f64::EPSILON {
            return Ok(ElectrochemicalAdvanceReport {
                requested_seconds: seconds,
                elapsed_seconds: elapsed.min(seconds),
                segments,
                boundary: None,
            });
        }
        let maximum_transient_seconds = definitions
            .iter()
            .flat_map(|definition| definition.interfacial_transport)
            .filter_map(|term| match term.transport {
                CurrentLimitModel::TransientDiffusionLayer(model) => model
                    .relaxation_time_seconds()
                    .ok()
                    .map(|relaxation| relaxation * options.maximum_transient_step_fraction),
                _ => None,
            })
            .fold(f64::INFINITY, f64::min);
        let requested_segment_seconds = remaining.min(maximum_transient_seconds);
        let proposal = match propose_electrochemical_step(
            vessel,
            electrode_label,
            records,
            definitions,
            requested_segment_seconds,
            hydrodynamics,
            control,
            transport,
            solver,
        ) {
            Ok(proposal) => proposal,
            Err(error) if !segments.is_empty() => {
                return Ok(ElectrochemicalAdvanceReport {
                    requested_seconds: seconds,
                    elapsed_seconds: elapsed,
                    segments,
                    boundary: Some(error),
                });
            }
            Err(error) => return Err(error),
        };
        let segment_seconds = requested_segment_seconds * proposal.accepted_fraction;
        if !segment_seconds.is_finite() || segment_seconds < options.minimum_substep_seconds {
            let error = ElectrochemicalStepError::DepletionDidNotAdvance;
            if segments.is_empty() {
                return Err(error);
            }
            return Ok(ElectrochemicalAdvanceReport {
                requested_seconds: seconds,
                elapsed_seconds: elapsed,
                segments,
                boundary: Some(error),
            });
        }
        proposal
            .accepted_delta
            .commit_conserved(vessel, options.conservation_tolerance)
            .map_err(ElectrochemicalStepError::Commit)?;
        let inventory_limited = proposal.accepted_fraction < 1.0;
        segments.push(ElectrochemicalAdvanceSegment {
            seconds: segment_seconds,
            balance: proposal.balance,
            interfacial_conditions: proposal.interfacial_conditions,
            applied_parameters: proposal.applied_parameters,
            delta: proposal.accepted_delta,
            inventory_limited,
        });
        elapsed += segment_seconds;
        equilibrate(vessel)?;
        if !inventory_limited
            && requested_segment_seconds >= remaining - seconds.max(1.0) * f64::EPSILON
        {
            return Ok(ElectrochemicalAdvanceReport {
                requested_seconds: seconds,
                elapsed_seconds: elapsed.min(seconds),
                segments,
                boundary: None,
            });
        }
    }
    Ok(ElectrochemicalAdvanceReport {
        requested_seconds: seconds,
        elapsed_seconds: elapsed,
        segments,
        boundary: Some(ElectrochemicalStepError::TooManyAdvanceSubsteps),
    })
}

/// Convert a solved current balance into one atomic state proposal. No vessel
/// is mutated here; inventory limits and element conservation are enforced by
/// `StateDelta::commit_conserved` after all coupled half-reactions are present.
pub fn faradaic_state_delta(
    balance: &CurrentBalance,
    partial_reactions: &[PartialReaction<'_>],
    half_reactions: &[FaradaicHalfReaction<'_>],
    geometric_area_m2: f64,
    seconds: f64,
) -> Result<crate::delta::StateDelta, ElectrochemistryError> {
    if partial_reactions.len() != half_reactions.len()
        || partial_reactions
            .iter()
            .zip(half_reactions)
            .any(|(partial, half)| {
                partial.id != half.id
                    || !half.electrons_produced.is_finite()
                    || half.electrons_produced <= 0.0
                    || (partial.kinetics.electrons_per_extent() - half.electrons_produced).abs()
                        > 1e-12
                    || half.terms.iter().any(|term| !term.coefficient.is_finite())
            })
    {
        return Err(ElectrochemistryError::InvalidCondition(
            "partial currents and balanced anodic half-reactions must match",
        ));
    }
    let extents = balance.extents(partial_reactions, geometric_area_m2, seconds)?;
    let mut delta = crate::delta::StateDelta::new("electrochemical current balance");
    for (extent, half) in extents.iter().zip(half_reactions) {
        for term in half.terms {
            let moles = term.coefficient * extent.extent_moles;
            delta = match term.reservoir {
                FaradaicReservoir::Bulk { species, phase } => {
                    delta.with_moles(crate::SpeciesId::new(species), phase, moles)
                }
                FaradaicReservoir::ElectrodeSubstrate { electrode } => delta.with_electrode_moles(
                    electrode,
                    crate::delta::ElectrodeInventory::Substrate,
                    moles,
                ),
                FaradaicReservoir::ElectrodeDeposit {
                    electrode,
                    species,
                    growth,
                    effect,
                } => delta.with_electrode_moles(
                    electrode,
                    crate::delta::ElectrodeInventory::Deposit {
                        species: crate::SpeciesId::new(species),
                        growth,
                        effect,
                    },
                    moles,
                ),
            };
        }
    }
    Ok(delta)
}

// ── ELEC-007: Competing reactions ─────────────────────────────────

/// Outcome of thermodynamic/kinetic competition at an electrode.
#[derive(Debug, Clone, PartialEq)]
pub enum ReactionOutcome {
    /// The reaction proceeds with a quantitative efficiency.
    Proceeds { efficiency: f64 },
    /// Gas evolution competes.
    GasEvolution { gas: &'static str, fraction: f64 },
    /// Insufficient kinetic data to make a quantitative claim.
    Unquantifiable { reason: String },
}
