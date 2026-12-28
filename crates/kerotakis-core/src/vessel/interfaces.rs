//! Surface complexation sites, cation-exchange sites, and solid-solution phases.

use serde::{Deserialize, Serialize};

use crate::species::{self, SpeciesId};
use crate::units::{Grams, Moles};

/// The approved thermodynamic model for a finite population of surface sites.
///
/// The first slice deliberately names one model rather than accepting an
/// arbitrary PHREEQC keyword. That keeps the saved state engine-independent
/// and makes every supported surface chemistry an explicit reviewed claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceModel {
    HydrousFerricOxide,
}

/// The two site populations in the Dzombak–Morel hydrous-ferric-oxide model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceSiteKind {
    Strong,
    Weak,
}

/// Sorbates whose surface complexes Kerotakis can currently round-trip.
///
/// This is an enum rather than a free-form species string so a state cannot
/// claim that an unsupported complex was equilibrated. Later reviewed
/// surface reactions extend the enum and their readback mapping together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceSorbate {
    Zinc,
    Sulfate,
}

impl SurfaceSorbate {
    pub fn species(self) -> SpeciesId {
        match self {
            Self::Zinc => SpeciesId::new("Zn+2"),
            Self::Sulfate => SpeciesId::new("SO4-2"),
        }
    }
}

/// One amount of sorbate held on one surface-site population.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceOccupancy {
    pub site: SurfaceSiteKind,
    pub sorbate: SurfaceSorbate,
    pub moles: Moles,
}

/// BRD-032: dye held on the surface of a sorbent solid, in moles.
///
/// Deliberately NOT `SurfaceSites`. That structure is the PHREEQC
/// hydrous-ferric-oxide model: a closed `SurfaceSorbate` enum of two ions
/// that go into the aqueous element totals, a strong/weak site split, and
/// a water release the solver books against `kgw`. An organic dye on a
/// lump of charcoal is none of those things — no shipped database
/// speciates it, so putting it through that machinery would be borrowing
/// a thermodynamic claim nobody made. This is the smaller honest shape:
/// a bound amount, keyed by what is bound and what it is bound to.
///
/// It lives outside `contents` for a reason that is the whole point of
/// the model: `filter` rewrites `contents` and touches nothing else, so
/// what is bound to the retained solid is retained WITH it, and the
/// filtrate carries only what was still dissolved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdsorbedAmount {
    /// The solid the sorbate is held on.
    pub sorbent: SpeciesId,
    /// The species held.
    pub sorbate: SpeciesId,
    pub moles: Moles,
}

/// A finite, mass-owning oxide interface and its adsorption ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceSites {
    /// Stable user-facing identity when a vessel carries several interfaces.
    pub label: String,
    pub model: SurfaceModel,
    /// Physical oxide mass used by the electrostatic surface model, g.
    pub mass: Grams,
    /// Specific surface area, m²/g.
    pub specific_area_m2_per_g: f64,
    pub strong_capacity: Moles,
    pub weak_capacity: Moles,
    /// Computed bound inventory. Empty before the first equilibrium pass.
    #[serde(default)]
    pub occupancy: Vec<SurfaceOccupancy>,
    /// Net water transferred from the neutral `Hfo_*OH` site reference into
    /// the solution by the current ligand-exchange state. The aqueous engine
    /// includes it in solvent mass; subtracting the same amount from the
    /// interface ledger prevents that site material from being counted twice.
    #[serde(default = "zero_moles")]
    pub water_release: Moles,
}

fn zero_moles() -> Moles {
    Moles(0.0)
}

impl SurfaceSites {
    pub fn capacity(&self, site: SurfaceSiteKind) -> Moles {
        match site {
            SurfaceSiteKind::Strong => self.strong_capacity,
            SurfaceSiteKind::Weak => self.weak_capacity,
        }
    }

    pub fn occupied(&self, site: SurfaceSiteKind) -> Moles {
        Moles(
            self.occupancy
                .iter()
                .filter(|entry| entry.site == site)
                .map(|entry| entry.moles.0)
                .sum(),
        )
    }

    pub fn bound(&self, sorbate: SurfaceSorbate) -> Moles {
        Moles(
            self.occupancy
                .iter()
                .filter(|entry| entry.sorbate == sorbate)
                .map(|entry| entry.moles.0)
                .sum(),
        )
    }

    pub fn has_valid_capacity(&self) -> bool {
        self.mass.0.is_finite()
            && self.mass.0 > 0.0
            && self.specific_area_m2_per_g.is_finite()
            && self.specific_area_m2_per_g > 0.0
            && self.strong_capacity.0.is_finite()
            && self.strong_capacity.0 > 0.0
            && self.weak_capacity.0.is_finite()
            && self.weak_capacity.0 > 0.0
            && self.water_release.0.is_finite()
            && self.water_release.0 >= 0.0
            && self.water_release.0 <= self.bound(SurfaceSorbate::Sulfate).0 + 1e-12
            && self.occupancy.iter().all(|entry| {
                entry.moles.0.is_finite()
                    && entry.moles.0 >= 0.0
                    && self.occupied(entry.site).0 <= self.capacity(entry.site).0 + 1e-12
            })
    }
}

/// Cations whose exchanger inventory Kerotakis can currently round-trip.
///
/// Keeping this closed prevents a PHREEQC database from binding an ion that
/// the vessel ledger cannot retain. Extend the enum and the engine readback
/// together whenever another ion is reviewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExchangeIon {
    Hydrogen,
    Sodium,
    Calcium,
    Magnesium,
}

impl ExchangeIon {
    pub fn species(self) -> SpeciesId {
        match self {
            Self::Hydrogen => SpeciesId::new("H+"),
            Self::Sodium => SpeciesId::new("Na+"),
            Self::Calcium => SpeciesId::new("Ca+2"),
            Self::Magnesium => SpeciesId::new("Mg+2"),
        }
    }

    /// Charge equivalents consumed by one mole of exchanger complex.
    pub fn equivalents(self) -> f64 {
        match self {
            Self::Hydrogen | Self::Sodium => 1.0,
            Self::Calcium | Self::Magnesium => 2.0,
        }
    }

    pub fn molar_mass(self) -> f64 {
        match self {
            // The registry represents acidity through analytical reagents,
            // so the bare proton is not a depositable species of its own.
            Self::Hydrogen => 1.007_94,
            _ => species::lookup(&self.species())
                .map(|data| data.molar_mass)
                .expect("reviewed exchange ion is in the species registry"),
        }
    }
}

/// One cation inventory held on a finite exchanger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeOccupancy {
    pub ion: ExchangeIon,
    /// Moles of cation, not charge equivalents.
    pub moles: Moles,
}

/// A finite, mass-owning cation exchanger such as sodium-form softener resin.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExchangeSites {
    /// Stable user-facing identity when a vessel carries several exchangers.
    pub label: String,
    /// Dry support mass excluding the exchangeable cations, g.
    pub dry_mass: Grams,
    /// Total negative-site capacity, mol charge equivalents.
    pub capacity: Moles,
    /// Bound cation inventory. A valid exchanger is fully counter-balanced.
    pub occupancy: Vec<ExchangeOccupancy>,
}

impl ExchangeSites {
    pub fn bound(&self, ion: ExchangeIon) -> Moles {
        Moles(
            self.occupancy
                .iter()
                .filter(|entry| entry.ion == ion)
                .map(|entry| entry.moles.0)
                .sum(),
        )
    }

    pub fn occupied_equivalents(&self) -> Moles {
        Moles(
            self.occupancy
                .iter()
                .map(|entry| entry.moles.0 * entry.ion.equivalents())
                .sum(),
        )
    }

    pub fn has_valid_capacity(&self) -> bool {
        if !self.dry_mass.0.is_finite()
            || self.dry_mass.0 <= 0.0
            || !self.capacity.0.is_finite()
            || self.capacity.0 <= 0.0
            || self
                .occupancy
                .iter()
                .any(|entry| !entry.moles.0.is_finite() || entry.moles.0 < 0.0)
        {
            return false;
        }
        let tolerance = (self.capacity.0 * 1e-9).max(1e-12);
        (self.occupied_equivalents().0 - self.capacity.0).abs() <= tolerance
    }
}

/// Reviewed thermodynamic models for a mixed crystalline phase.
///
/// A closed enum prevents a save from claiming that an arbitrary pair and
/// arbitrary interaction parameters were validated. New pairs extend the
/// model, component mapping, and live-engine checks together.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolidSolutionModel {
    /// The non-ideal CaCO3-SrCO3 pair from PHREEQC example 10.
    AragoniteStrontianite,
}

/// One end member whose inventory Kerotakis can round-trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolidSolutionComponent {
    CalciumCarbonate,
    StrontiumCarbonate,
}

impl SolidSolutionComponent {
    pub const ALL: [Self; 2] = [Self::CalciumCarbonate, Self::StrontiumCarbonate];

    pub fn species(self) -> SpeciesId {
        match self {
            Self::CalciumCarbonate => SpeciesId::new("CaCO3"),
            Self::StrontiumCarbonate => SpeciesId::new("SrCO3"),
        }
    }

    pub fn molar_mass(self) -> f64 {
        match self {
            Self::CalciumCarbonate => 100.087,
            Self::StrontiumCarbonate => 147.628,
        }
    }
}

/// The amount of one end member in a mixed crystal, in formula-unit moles.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolidSolutionAmount {
    pub component: SolidSolutionComponent,
    pub moles: Moles,
}

/// A finite, mass-owning mixed crystalline phase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolidSolution {
    pub label: String,
    pub model: SolidSolutionModel,
    pub components: Vec<SolidSolutionAmount>,
}

impl SolidSolution {
    pub fn aragonite_strontianite(
        label: impl Into<String>,
        calcium_carbonate: Moles,
        strontium_carbonate: Moles,
    ) -> Self {
        Self {
            label: label.into(),
            model: SolidSolutionModel::AragoniteStrontianite,
            components: vec![
                SolidSolutionAmount {
                    component: SolidSolutionComponent::CalciumCarbonate,
                    moles: calcium_carbonate,
                },
                SolidSolutionAmount {
                    component: SolidSolutionComponent::StrontiumCarbonate,
                    moles: strontium_carbonate,
                },
            ],
        }
    }

    pub fn moles_of(&self, component: SolidSolutionComponent) -> Moles {
        Moles(
            self.components
                .iter()
                .filter(|entry| entry.component == component)
                .map(|entry| entry.moles.0)
                .sum(),
        )
    }

    pub fn total_moles(&self) -> Moles {
        Moles(self.components.iter().map(|entry| entry.moles.0).sum())
    }

    pub fn mass(&self) -> Grams {
        Grams(
            self.components
                .iter()
                .map(|entry| entry.moles.0 * entry.component.molar_mass())
                .sum(),
        )
    }

    pub fn has_valid_state(&self) -> bool {
        !self.label.trim().is_empty()
            && self.components.len() == SolidSolutionComponent::ALL.len()
            && SolidSolutionComponent::ALL.iter().all(|component| {
                self.components
                    .iter()
                    .filter(|entry| entry.component == *component)
                    .count()
                    == 1
            })
            && self
                .components
                .iter()
                .all(|entry| entry.moles.0.is_finite() && entry.moles.0 >= 0.0)
            && self.total_moles().0.is_finite()
            && self.mass().0.is_finite()
    }
}
