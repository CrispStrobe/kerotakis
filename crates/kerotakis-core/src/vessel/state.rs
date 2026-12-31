//! Vessel auxiliary state, headspace, lot, and step-bookkeeping types.

use kerotakis_data::PieceShape;
use serde::{Deserialize, Serialize};

use crate::enzyme::EnzymeFamily;
use crate::material::MaterialBasis;
use crate::species::{Phase, SpeciesId};
use crate::units::{Kelvin, Liters, Moles, Pascal};

use super::{is_nothing_bound, nothing_bound, Portion, SolutionInfo, Vessel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VesselId(pub usize);

impl std::fmt::Display for VesselId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}", self.0 + 1)
    }
}

/// The explicitly unresolved balance of a named material addition.
///
/// This is matter the recipe admits it cannot yet map to canonical species.
/// Keeping it in vessel state prevents later UI and persistence layers from
/// silently pretending that the named material was completely characterized.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnresolvedMaterialPortion {
    pub material: String,
    pub recipe_id: String,
    pub recipe_version: u32,
    pub basis: MaterialBasis,
    pub amount: f64,
    /// Bounded progress within matter that deliberately remains unresolved.
    /// Hydrolysis changes its structure, not its conserved mass.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enzyme_hydrolysis: Option<EnzymeHydrolysisState>,
    /// Irreversible qualitative heat-history envelope, not calibrated kinetics.
    /// Stored per portion so mixing raw and cooked material preserves both.
    #[serde(default)]
    pub protein_denatured_fraction: f64,
    /// Fraction of this portion's protein already leached into the vessel's
    /// dissolved-protein pool by a liquid/solid separation step.
    #[serde(default)]
    pub protein_extracted_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnzymeHydrolysisState {
    /// The catalyst family whose progress this is — or, for a portion that
    /// is an enzyme SOURCE rather than a substrate, the family it carries.
    pub family: EnzymeFamily,
    pub converted_fraction: f64,
    /// Set once this portion has been held above the denaturation
    /// temperature of the enzyme it carries. It is never cleared: a cooked
    /// pineapple does not become raw again when the beaker cools, and that
    /// irreversibility is the entire difference the row asks about.
    #[serde(default)]
    pub carried_enzyme_denatured: bool,
}

/// A coherent prepared object whose resolved ingredients remain owned by the
/// object rather than joining the bulk vessel phases. This is the minimum
/// state needed for membranes and prepared food surfaces: chemistry can inspect
/// the object's inventory without losing its identity. Additive/defaulted for
/// backward-compatible snapshots.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialObject {
    pub material: String,
    pub recipe_id: String,
    pub recipe_version: u32,
    pub mass_g: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub components: Vec<ObjectComponent>,
    #[serde(default)]
    pub state: MaterialObjectState,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectComponent {
    pub species: SpeciesId,
    pub moles: Moles,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct MaterialObjectState {
    #[serde(default)]
    pub elapsed_seconds: f64,
    #[serde(default)]
    pub exchanged_water_moles: f64,
    #[serde(default)]
    pub browned_fraction: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SoapScumState {
    pub aggregate_mass_g: f64,
    pub divalent_ion_moles: f64,
    pub soap_equivalent_moles: f64,
}

/// Geometry/appearance state for the one reviewed invisible-ink system.
/// Matter remains in the ordinary paper and lemon-juice ledgers; this records
/// only whether that specific mark has dried and darkened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct LemonPaperMarkState {
    pub lemon_amount_g: f64,
    pub paper_amount_g: f64,
    pub dry: bool,
    pub browned_fraction: f64,
}

/// Persistent visual state for gas trapped by a declared foam stabilizer.
/// Chemistry still owns every gas mole; this only describes a temporary
/// bubble structure while it drains and coalesces.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FoamState {
    pub trapped_gas_liters: f64,
    pub volume_liters: f64,
    pub peak_volume_liters: f64,
    /// The last visible foam layer was skimmed off with a spoon; a new
    /// foam-forming gas parcel clears this marker.
    #[serde(default)]
    pub removed_with_spoon: bool,
}

/// Persistent view of unresolved grains floating at a liquid surface. The
/// values are recipe-declared classroom observables; no grain-scale flow field
/// or molecular surface tension is implied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SurfaceParticleState {
    pub material: String,
    pub coverage_fraction: f64,
    pub cleared_fraction: f64,
}

/// The mouth closure of a vessel when it is not simply open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MouthClosure {
    #[default]
    Open,
    Stopper,
    CottonPlug,
}

pub(super) fn is_open_closure(closure: &MouthClosure) -> bool {
    matches!(closure, MouthClosure::Open)
}

pub(super) fn is_false_flag(flag: &bool) -> bool {
    !*flag
}

/// A dense gas layer that sits in the lower part of an open vessel like a
/// poured invisible liquid (the carbon-dioxide teaching demonstration).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DenseGasLayer {
    pub species: SpeciesId,
    pub moles: Moles,
}

/// Resolved dye temporarily localized at an opaque liquid surface. The dye
/// moles remain in `contents`; this state records only their geometry and is
/// therefore also the exact inventory excluded from the homogeneous optical
/// calculation until the surface is disturbed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SurfaceColourSpot {
    pub material: String,
    pub species: SpeciesId,
    pub moles: Moles,
    pub srgb: [u8; 3],
    pub spread_fraction: f64,
}

/// Persistent amount of an unresolved oil layer dispersed as droplets in an
/// aqueous phase. The bulk oil remains in `unresolved_materials`; this state
/// only records its temporary geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct EmulsionState {
    pub oil_recipe_id: String,
    pub dispersed_volume_l: f64,
    pub half_life_seconds: f64,
}

/// How the vessel exchanges heat with the surroundings between operators.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalMode {
    /// No heat exchange: mixing enthalpy and reaction heat change T.
    Adiabatic,
    /// Held at the given temperature (water bath / thermostat).
    Thermostatted(Kelvin),
}

/// The gas boundary above a vessel's contents.
///
/// Reservoir and swept boundaries exchange gas with the surroundings. Sealed
/// and pressure-controlled boundaries own their gas portions, which therefore
/// contribute to vessel mass; the latter lets volume move to hold a set
/// pressure.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(tag = "boundary", rename_all = "snake_case")]
pub enum Headspace {
    #[default]
    Open,
    Sealed {
        volume: Liters,
    },
    PressureControlled {
        pressure: Pascal,
        volume: Liters,
    },
    /// An inert nitrogen purge carries volatile products away at the stated
    /// total pressure. No carrier-gas inventory is booked into the vessel.
    Swept {
        pressure: Pascal,
    },
}

// ── ARCH-004: MaterialLot ──────────────────────────────────────────

pub const DRY_YEAST_RECIPE_SOURCE: &str = "material recipe household/dry-yeast-catalase-surrogate";

/// A batch of material with its addition provenance (ARCH-004).
///
/// Lots track what was added, when, and from where, independently of
/// how solvers resolve species. Two lots can merge physically without
/// losing provenance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MaterialLot {
    /// What was added (the user-facing name, e.g. "NaCl", "water").
    pub species: SpeciesId,
    /// How much was added, in moles.
    pub moles: Moles,
    /// Which phase was intended.
    pub phase: Phase,
    /// When this lot was added (elapsed seconds at time of addition).
    pub added_at: f64,
    /// First contact with a liquid phase, when known. Enzyme-bearing dry
    /// materials use this to distinguish dry storage from hydration time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hydrated_at: Option<f64>,
    /// Where this came from (e.g. "reagent bottle", "transfer from v2").
    #[serde(default)]
    pub source: Option<String>,
    /// Particle-size metadata for solids, if relevant (mean diameter in µm).
    #[serde(default)]
    pub particle_size_um: Option<f64>,
    /// How its pieces shrink. `particle_size_um` is then the sphere of the same
    /// surface per volume.
    #[serde(default, skip_serializing_if = "PieceShape::is_grain")]
    pub piece: PieceShape,
    /// Fraction of this solid lot currently suspended in its liquid medium.
    /// `None` preserves legacy state whose suspension was never tracked.
    #[serde(default)]
    pub suspended_fraction: Option<f64>,
    /// An enzyme lot that has been heated past its profile's
    /// `denatures_above_k` ([`crate::enzyme::FAMILIES`]). Irreversible:
    /// cooling it again does not restore the catalyst.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub heat_denatured: bool,
}

// ── ARCH-005: ResolvedState ───────────────────────────────────────

/// Derived state that is invalidated when primary state changes (ARCH-005).
///
/// Contains everything that solvers compute from the primary contents:
/// aqueous characterization, phase equilibrium, saturation indices.
/// Setting `valid = false` marks the state as stale; solvers must
/// recompute before the next observation.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ResolvedState {
    /// Whether the resolved state is current (false after any mutation).
    #[serde(default)]
    pub valid: bool,
    /// Aqueous solver output, if any.
    #[serde(default)]
    pub solution: Option<SolutionInfo>,
}

impl ResolvedState {
    pub fn invalidate(&mut self) {
        self.valid = false;
        self.solution = None;
    }
}

/// Ownership of the remaining aqueous thermal balance within one operator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AqueousHeatOwnership {
    /// The ordinary whole-step enthalpy balance remains available.
    #[default]
    WholeStep,
    /// A committed post-speciation transformation has no reviewed heat.
    /// Subsequent aqueous passes cannot price the whole operator again.
    UnmodeledContinuation,
}

/// What a step started from — see [`Vessel::step_start`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepStart {
    /// The ledger with the operator applied, before any solver.
    pub contents: Vec<Portion>,
    pub solute_charge: f64,
    pub temperature: Kelvin,
    /// Gas that has LEFT the vessel so far this step — `GasEvolved` minus
    /// `GasAbsorbed`, by species — accumulated by `SolverStack` between
    /// solvers, so a solver that runs late sees what an earlier one gave
    /// off. Gas kept in a headspace is not here: it is a `Phase::Gas`
    /// portion in `contents` already, and would be counted twice.
    pub gas_out: Vec<(SpeciesId, Moles)>,
    /// Free hydroxide and free protons as the aqueous solver last measured
    /// them, carried so the heat balance can price a step from its start.
    #[serde(default)]
    pub free_hydroxide: f64,
    #[serde(default)]
    pub free_proton: f64,
    /// [`Vessel::bound_heat_j`] at the start of the step.
    #[serde(default = "nothing_bound", skip_serializing_if = "is_nothing_bound")]
    pub bound_heat_j: Option<f64>,
    /// Signed inventory changes (`after - before`, gas that left counted
    /// as `Phase::Gas` out) whose reaction heat an earlier solver in this
    /// step has ALREADY charged to the vessel — e.g. the displacement
    /// solver's metal + acid swap. The aqueous tail's whole-step balance
    /// uses this only to decide whether a decline is a real gap or a change
    /// someone else already paid for; it never charges these again.
    #[serde(default)]
    pub heat_paid: Vec<(SpeciesId, Phase, Moles)>,
    /// A dry reduction of this step left metal: a lump under its slag, or a
    /// powder still bathed in the gas that made it. Air has not reached it.
    pub metal_made: bool,
    /// Share of the heat a solver releases or takes up in this step that is
    /// still in the vessel at its end: 1 for a step without a duration, less
    /// for a wait, during which the room evens it out
    /// ([`crate::clock::heat_share_kept`]).
    #[serde(default = "whole", skip_serializing_if = "is_whole")]
    pub heat_kept: f64,
}

fn whole() -> f64 {
    1.0
}

fn is_whole(share: &f64) -> bool {
    *share == 1.0
}

impl StepStart {
    pub fn capture(vessel: &Vessel) -> Self {
        StepStart {
            contents: vessel.contents.clone(),
            solute_charge: vessel.solute_charge,
            temperature: vessel.temperature,
            gas_out: Vec::new(),
            free_hydroxide: vessel.free_hydroxide,
            free_proton: vessel.free_proton,
            bound_heat_j: vessel.bound_heat_j,
            heat_paid: Vec::new(),
            metal_made: false,
            heat_kept: 1.0,
        }
    }

    /// Book a change whose heat an earlier owner in this step has charged.
    pub fn note_heat_paid(&mut self, species: &SpeciesId, phase: Phase, moles: f64) {
        match self
            .heat_paid
            .iter_mut()
            .find(|(s, p, _)| s == species && *p == phase)
        {
            Some((_, _, total)) => total.0 += moles,
            None => self.heat_paid.push((species.clone(), phase, Moles(moles))),
        }
    }

    /// Move the snapshot past a change whose heat is fully charged, from
    /// `before` to `after`, so that the step is priced only from there on.
    pub fn rebase(&mut self, before: &[Portion], after: &[Portion]) {
        for (portions, sign) in [(after, 1.0), (before, -1.0)] {
            for portion in portions {
                let moles = sign * portion.moles.0;
                match self
                    .contents
                    .iter_mut()
                    .find(|p| p.species == portion.species && p.phase == portion.phase)
                {
                    Some(held) => held.moles.0 += moles,
                    None => self.contents.push(Portion {
                        moles: Moles(moles),
                        ..portion.clone()
                    }),
                }
            }
        }
        self.contents.retain(|p| p.moles.0.abs() > 1e-15);
    }

    /// Whether the contents are finite and hold no less than nothing of any
    /// substance. One phase of it may stand below zero after [`Self::rebase`]:
    /// liquid that a reaction of this step made and that boiled or froze was
    /// not there at the start, and the other phase holds as much more.
    pub fn is_an_inventory(&self) -> bool {
        /// What adding and taking away the same moles may leave.
        const ROUNDING: f64 = 1e-12;
        self.contents.iter().all(|portion| {
            let all: f64 = self
                .contents
                .iter()
                .filter(|other| other.species == portion.species)
                .map(|other| other.moles.0)
                .sum();
            portion.moles.0.is_finite() && all >= -ROUNDING
        })
    }

    /// The snapshot's ledger with every already-paid change applied: the
    /// state from which the REMAINING, unpaid part of the step begins.
    pub fn contents_after_paid(&self) -> Vec<Portion> {
        let mut contents = self.contents.clone();
        for (species, phase, moles) in &self.heat_paid {
            contents.push(Portion {
                species: species.clone(),
                moles: *moles,
                phase: *phase,
            });
        }
        contents
    }

    /// Book an outward gas transfer (negative moles for gas taken back in).
    pub fn note_gas_out(&mut self, species: &SpeciesId, moles: f64) {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        match self.gas_out.iter_mut().find(|(s, _)| s == species) {
            Some((_, total)) => total.0 += moles,
            None => self.gas_out.push((species.clone(), Moles(moles))),
        }
    }
}

/// Exact operator input for one heat-delivery pass. The provisional bulk
/// thermometer is not a formation/latent-heat budget. Native thermochemistry
/// may price this pre-pass inventory plus the joules actually delivered.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatInput {
    pub contents: Vec<Portion>,
    pub temperature: Kelvin,
    pub delivered_j: f64,
}

/// The ice/brine inventory at the model's admitted cooling limit.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RetainedBrine {
    pub(crate) cap: Kelvin,
    pub(crate) pressure: Pascal,
    pub(crate) condensed: Vec<Portion>,
    pub(crate) unresolved: Vec<UnresolvedMaterialPortion>,
    pub(crate) solute_charge: f64,
    pub(crate) reason: crate::phrase::Phrase,
}
