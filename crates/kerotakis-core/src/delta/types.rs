//! Transactional StateDelta change structs and DeltaError definitions.

use super::*;

/// A proposed change to one species amount in a vessel.
#[derive(Debug, Clone, PartialEq)]
pub struct MoleDelta {
    pub species: SpeciesId,
    pub phase: Phase,
    /// Positive = deposit, negative = withdraw.
    pub moles: f64,
}

/// Which conserved inventory on a named electrode changes.
#[derive(Debug, Clone, PartialEq)]
pub enum ElectrodeInventory {
    Substrate,
    Deposit {
        species: SpeciesId,
        growth: Option<crate::compartment::DepositGrowthModel>,
        effect: Option<crate::electrochemistry::PassivationEffect>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElectrodeMoleDelta {
    pub electrode: String,
    pub inventory: ElectrodeInventory,
    /// Positive adds material; negative consumes it.
    pub moles: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElectrodePotentialDelta {
    pub electrode: String,
    pub potential_v: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElectrodeInterfacialSpeciesDelta {
    pub electrode: String,
    pub reaction_id: String,
    pub species: String,
    pub surface_concentration_mol_per_m3: f64,
}

/// A proposed change to a vessel's thermal state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ThermalDelta {
    /// Set the vessel temperature to an absolute value.
    SetTemperature(Kelvin),
    /// Add or remove energy (positive = heat in).
    AddEnergy(Joules),
}

/// A complete proposed state transition from a solver or model.
///
/// A delta is the unit of atomic commit: either the entire delta is
/// applied, or none of it is. The orchestrator validates the delta
/// against the current vessel state before committing.
#[derive(Debug, Clone, Default)]
pub struct StateDelta {
    /// Species amount changes (positive = deposit, negative = withdraw).
    pub mole_changes: Vec<MoleDelta>,
    /// Matter transferred to or from explicit electrode inventories.
    pub electrode_changes: Vec<ElectrodeMoleDelta>,
    /// Persistent interfacial electrical state after a transient solve.
    pub electrode_potential_changes: Vec<ElectrodePotentialDelta>,
    /// Persistent near-surface concentration changes after a transient slice.
    pub electrode_interfacial_species_changes: Vec<ElectrodeInterfacialSpeciesDelta>,
    /// Signed changes to material bound on sorbents.
    pub adsorbed_changes: Vec<AdsorbedDelta>,
    /// Thermal state change.
    pub thermal: Option<ThermalDelta>,
    /// Which model produced this delta.
    pub source: &'static str,
    pub(super) snapshot: Option<SolverSnapshot>,
}

/// Private immutable replacement prepared by a solver working on a clone.
#[derive(Debug, Clone)]
pub(super) struct SolverSnapshot {
    pub(super) base: String,
    pub(super) terms: String,
    pub(super) candidate: Box<crate::vessel::Vessel>,
}

/// Signed transfer to a (sorbent, sorbate) inventory; bulk changes are separate.
#[derive(Debug, Clone, PartialEq)]
pub struct AdsorbedDelta {
    pub sorbent: SpeciesId,
    pub sorbate: SpeciesId,
    pub moles: f64,
}

/// One coupled state proposal after a single, uniform inventory limit.
///
/// The fraction applies to every material and relative-energy term in the
/// original proposal. Keeping it explicit lets callers report depletion and
/// choose a smaller clock step without reconstructing the limit from rounded
/// mole changes.
#[derive(Debug, Clone)]
pub struct InventoryLimitedDelta {
    pub delta: StateDelta,
    pub accepted_fraction: f64,
}

/// Reasons a delta cannot be committed.
#[derive(Debug, Clone, PartialEq)]
pub enum DeltaError {
    /// The target changed after a cloned proposal was prepared.
    StaleProposal,
    /// Complete solver state has no uniform inventory scaling rule.
    UnscalableSnapshot,
    /// A proposed state field is outside its finite physical schema.
    InvalidState {
        field: String,
    },
    /// Withdrawing more than available.
    Negativity {
        species: String,
        phase: Phase,
        available: f64,
        requested: f64,
    },
    /// Element totals don't balance (for reaction deltas).
    ElementImbalance {
        element: String,
        net: f64,
    },
    UnknownElectrode {
        electrode: String,
    },
    InvalidElectrodeDelta {
        electrode: String,
        reason: String,
    },
    ElectrodeNegativity {
        electrode: String,
        species: String,
        available: f64,
        requested: f64,
    },
    UnscalableThermalDelta,
    UnscalableElectricalDelta,
}

impl std::fmt::Display for DeltaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeltaError::StaleProposal => write!(f, "vessel changed after this proposal was prepared"),
            DeltaError::UnscalableSnapshot => write!(f, "complete solver state cannot be inventory-scaled"),
            DeltaError::InvalidState { field } => write!(f, "invalid transactional {field}"),
            DeltaError::Negativity {
                species,
                phase,
                available,
                requested,
            } => write!(
                f,
                "cannot withdraw {requested:.6e} mol of {species} ({phase:?}); only {available:.6e} available"
            ),
            DeltaError::ElementImbalance { element, net } => {
                write!(f, "element {element} has net change {net:.6e} mol")
            }
            DeltaError::UnknownElectrode { electrode } => {
                write!(f, "electrode {electrode} does not exist")
            }
            DeltaError::InvalidElectrodeDelta { electrode, reason } => {
                write!(f, "cannot change electrode {electrode}: {reason}")
            }
            DeltaError::ElectrodeNegativity {
                electrode,
                species,
                available,
                requested,
            } => write!(
                f,
                "cannot withdraw {requested:.6e} mol of {species} from electrode {electrode}; only {available:.6e} available"
            ),
            DeltaError::UnscalableThermalDelta => {
                write!(f, "an absolute-temperature delta cannot be inventory-scaled")
            }
            DeltaError::UnscalableElectricalDelta => {
                write!(f, "an electrode-potential delta cannot be inventory-scaled")
            }
        }
    }
}
