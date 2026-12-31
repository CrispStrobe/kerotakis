//! Vessel state: contents, temperature, pressure, thermal mode.

use serde::{Deserialize, Serialize};

use crate::species::{self, Phase, SpeciesId};
use crate::units::{Grams, Kelvin, Moles, Pascal};

mod glassware;
mod headspace;
mod interfaces;
mod provenance;
mod state;
mod thermal;

pub(crate) use glassware::{
    flask_dimensions, glassware_family, glassware_name, valid_wall_capacity,
};
pub use glassware::{
    path_cm_for, wall_heat_capacity, CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K, VESSEL_KINDS,
};
pub use interfaces::{
    AdsorbedAmount, ExchangeIon, ExchangeOccupancy, ExchangeSites, SolidSolution,
    SolidSolutionAmount, SolidSolutionComponent, SolidSolutionModel, SurfaceModel,
    SurfaceOccupancy, SurfaceSiteKind, SurfaceSites, SurfaceSorbate,
};
pub use provenance::{
    Claim, Provenance, RedoxState, SolutionInfo, SolutionScope, SolventActivityProvenance,
    SpeciesDetail,
};
pub(crate) use state::RetainedBrine;
use state::{is_false_flag, is_open_closure};
pub use state::{
    AqueousHeatOwnership, DenseGasLayer, EmulsionState, EnzymeHydrolysisState, FoamState,
    Headspace, HeatInput, LemonPaperMarkState, MaterialLot, MaterialObject, MaterialObjectState,
    MouthClosure, ObjectComponent, ResolvedState, SoapScumState, StepStart, SurfaceColourSpot,
    SurfaceParticleState, ThermalMode, UnresolvedMaterialPortion, VesselId,
    DRY_YEAST_RECIPE_SOURCE,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Portion {
    pub species: SpeciesId,
    pub moles: Moles,
    pub phase: Phase,
}

/// The liquid solvent that hosts the dissolved portions of a vessel with
/// NO liquid water (SP-011, 2026-11-11): the most abundant liquid-phase
/// portion. `None` when the vessel holds liquid water (dissolved portions
/// are then aqueous) or holds no liquid at all.
///
/// The engine keeps one "dissolved" phase tag ([`Phase::Aqueous`]) for a
/// solute whatever liquid it is in; extraction deposits I2 into a hexane
/// receiver that way. Labelling such a solute "aqueous" in the snapshot
/// was a false statement about a water-free vessel, so the snapshot and
/// every pool report ask this function which medium the solute is in.
pub fn nonaqueous_solvent(contents: &[Portion]) -> Option<&SpeciesId> {
    let live = |p: &&Portion| p.phase == Phase::Liquid && p.moles.0.is_finite() && p.moles.0 > 0.0;
    if contents.iter().filter(live).any(|p| p.species.0 == "water") {
        return None;
    }
    contents
        .iter()
        .filter(live)
        .max_by(|a, b| a.moles.0.total_cmp(&b.moles.0))
        .map(|p| &p.species)
}

/// The snapshot phase label of a dissolved portion: `aqueous` in water,
/// `nonaqueous_solution` in any other liquid solvent.
pub const NONAQUEOUS_SOLUTION: &str = "nonaqueous_solution";

#[derive(Serialize)]
#[serde(untagged)]
enum PhaseView {
    Phase(Phase),
    Label(&'static str),
}

#[derive(Serialize)]
struct PortionView<'a> {
    species: &'a SpeciesId,
    moles: &'a Moles,
    phase: PhaseView,
    #[serde(skip_serializing_if = "Option::is_none")]
    solvent: Option<&'a SpeciesId>,
}

#[allow(clippy::ptr_arg)]
fn serialize_contents<S: serde::Serializer>(
    contents: &Vec<Portion>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    // Binary formats keep the plain enum so they round-trip without the
    // alias; the label is for readable snapshots (JSON) only.
    let solvent = if serializer.is_human_readable() {
        nonaqueous_solvent(contents)
    } else {
        None
    };
    serializer.collect_seq(contents.iter().map(|p| match (p.phase, solvent) {
        (Phase::Aqueous, Some(solvent)) => PortionView {
            species: &p.species,
            moles: &p.moles,
            phase: PhaseView::Label(NONAQUEOUS_SOLUTION),
            solvent: Some(solvent),
        },
        _ => PortionView {
            species: &p.species,
            moles: &p.moles,
            phase: PhaseView::Phase(p.phase),
            solvent: None,
        },
    }))
}

impl Portion {
    /// Current physical solid inventory, independent of historical lot intent.
    /// This is material admission, so there is no display/detection cutoff.
    pub(crate) fn is_physical_solid(&self) -> bool {
        self.phase == Phase::Solid && self.moles.0.is_finite() && self.moles.0 > 0.0
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vessel {
    /// Seconds of bench time this vessel has experienced.
    ///
    /// Time is a state dimension the moment rates are modelled, and it is
    /// per-vessel only for bookkeeping: `wait` advances every vessel at
    /// once, because time is not a per-beaker quantity. That is what makes
    /// a fair test possible — two beakers, one variable, the same thirty
    /// seconds.
    #[serde(default)]
    pub elapsed_seconds: f64,
    /// EXP-49: tracer-scale radionuclide inventory, deliberately
    /// separate from the chemical contents (¹⁴C and ¹²C are one
    /// element to the chemistry and two nuclides here). Chemically
    /// inert at tracer scale — the stated v1 boundary.
    #[serde(default)]
    pub nuclides: crate::nuclide::NuclideLedger,
    /// EXP-44: the vessel's last-known total excess enthalpy (J), the
    /// state-function anchor for incremental heat-of-mixing.
    #[serde(default)]
    pub excess_enthalpy_j: f64,
    /// Effective thermal capacity of the empty apparatus, J/K. A calibration
    /// replaces the nominal wall and stays with the vessel during transfers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) calibrated_wall_j_per_k: Option<f64>,
    /// What dissolved ions add to the heat capacity of the water they are
    /// in, J/K, as last settled together with `excess_enthalpy_j`. It is held
    /// here and not read off the contents, because a solution that changes
    /// its strength away from 25 °C changes its enthalpy with it, and that
    /// has to be paid for.
    #[serde(default)]
    pub solution_heat_capacity_j_per_k: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) retained_brine: Option<RetainedBrine>,
    pub id: VesselId,
    pub label: String,
    #[serde(serialize_with = "serialize_contents")]
    pub contents: Vec<Portion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_materials: Vec<UnresolvedMaterialPortion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub material_objects: Vec<MaterialObject>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub soap_scum: Option<SoapScumState>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lemon_paper_mark: Option<LemonPaperMarkState>,
    /// Recipe-level water-extractable protein carried in the liquid phase
    /// after leaching from meat or other protein-bearing material.
    #[serde(default, skip_serializing_if = "is_zero_g")]
    pub dissolved_protein_g: f64,
    /// Qualitative heat-denaturation history of the dissolved protein pool.
    #[serde(default, skip_serializing_if = "is_zero_g")]
    pub dissolved_protein_denatured_fraction: f64,
    /// Mouth closure fitted to a vessel (stopper or moist cotton plug).
    #[serde(default, skip_serializing_if = "is_open_closure")]
    pub closure: MouthClosure,
    /// Dense gas poured into an open vessel and sitting as a lower layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dense_gas: Vec<DenseGasLayer>,
    /// A persistent small flame (tea-light/candle apparatus) that can be
    /// extinguished by a poured dense gas layer.
    #[serde(default, skip_serializing_if = "is_false_flag")]
    pub flame_burning: bool,
    #[serde(default)]
    pub foam: FoamState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface_particles: Option<SurfaceParticleState>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub surface_colours: Vec<SurfaceColourSpot>,
    /// Local electrode/anode/cathode zones and their own small product
    /// inventories (paper-wick spots, local alkaline films, deposited spots).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrode_zones: Vec<crate::electrochem::ElectrodeZone>,
    /// Bounded spatial regions/sites owned outside the bulk contents:
    /// drop plumes, density layers, cool-wall condensate/coating, mouth gas,
    /// mineral deposit zones, local reaction fronts and buoyant-rise records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub local_regions: Vec<crate::locality::LocalRegion>,
    /// Apparatus geometry state: orientation, basin submersion, porous cover,
    /// thermal gradient, flame/coating history, mould/fabric/oil state.
    #[serde(
        default,
        skip_serializing_if = "crate::apparatus_geometry::geometry_is_default"
    )]
    pub geometry: crate::apparatus_geometry::VesselGeometry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub emulsion: Option<EmulsionState>,
    /// BRD-023: named polymer objects that have been taken past their
    /// decomposition temperature, by recipe id.
    ///
    /// Every other observable in this struct is recomputed from the state
    /// the vessel is in now, and for softening that is right — cool a
    /// thermoplastic and it sets again. Charring is the one that does not
    /// undo, and nothing else here remembers a temperature the vessel has
    /// since left. So it is written down, once, and never cleared.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub charred_materials: Vec<String>,
    pub temperature: Kelvin,
    pub pressure: Pascal,
    pub thermal_mode: ThermalMode,
    /// Open atmosphere or a finite sealed gas volume. Defaulted so existing
    /// saves retain their historical open-beaker behavior.
    #[serde(default)]
    pub headspace: Headspace,
    /// Finite solid/liquid interfaces. Defaulted for old save compatibility.
    #[serde(default)]
    pub surfaces: Vec<SurfaceSites>,
    /// Explicit electrode surfaces. Empty for ordinary glassware; serialized
    /// as primary state so area, roughness and deposits survive replay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub electrodes: Vec<crate::compartment::ElectrodeState>,
    /// Finite cation-exchange interfaces. Defaulted for old save compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub exchanges: Vec<ExchangeSites>,
    /// BRD-032: what a sorbent solid is holding on its surface. Defaulted
    /// and omitted when empty, so no existing save changes shape.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub adsorbed: Vec<AdsorbedAmount>,
    /// Finite mixed crystalline phases. Defaulted for old save compatibility.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solid_solutions: Vec<SolidSolution>,
    /// Net charge carried by the dissolved solutes, Σ z·n, mol.
    ///
    /// Not a physical excess — the solution is electroneutral, and the
    /// balance is made up by H⁺ or OH⁻. That is exactly what makes this
    /// useful: a beaker holding 0.1 mol of chloride and nothing else is
    /// holding 0.1 mol of free acid, and one holding 0.1 mol of sodium is
    /// holding 0.1 mol of free base. The number is the vessel's *unspent
    /// acidity*, signed.
    ///
    /// Carried between steps because neutralisation is the amount of that
    /// acidity which cancels when the opposite arrives, and the engine sees
    /// only element totals — it cannot tell an acid that was just added
    /// from one that was always there.
    #[serde(default)]
    pub solute_charge: f64,
    /// The vessel as it stood when the current step's operator had been
    /// applied and no solver had yet run, plus the gas that has left it so
    /// far this step. `Some` only while the bench is inside `step_with`:
    /// set right after the operator, cleared once the solver stack
    /// returns.
    ///
    /// Why it exists: an enthalpy balance is a state function over the
    /// STEP, not over one solver's call. A curated row that runs before the
    /// aqueous tail consumes the bicarbonate and evolves the carbon dioxide
    /// itself; a balance that took its "before" from the tail's own
    /// call-start would price a step in which the bicarbonate had never
    /// been there and the carbon simply ceased to exist. The tail reads
    /// this and falls back to its call-start where a host never sets it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step_start: Option<StepStart>,
    /// Step-local thermal ownership survives internal snapshot recaptures
    /// (for example, multiple delivered heat chunks in one operator).
    /// Bench clears it at operator entry/exit; saved vessels never persist it.
    #[serde(skip)]
    pub aqueous_heat: AqueousHeatOwnership,
    /// Step-local operator energy, cleared after each solver pass and omitted
    /// from persistence so a later operation cannot spend the same joules.
    #[serde(skip)]
    pub heat_input: Option<HeatInput>,
    /// Solve-local: no salt hydrate with a known melting point may
    /// crystallise. Set by the aqueous solver when forming the hydrate would
    /// warm the vessel past that melting point and withholding it would not,
    /// so neither answer stands at the limit; cleared before it returns.
    #[serde(skip)]
    pub hydrates_withheld: bool,
    /// Solve-local: how far from the measured solubility a salt's crystals
    /// have to stop for the settled solution to end up on it. Set and cleared
    /// by the aqueous solver.
    #[serde(skip)]
    pub crystal_limits: crate::solubility::Limits,
    /// Step-local: this solve belongs to an operation with NO elapsed time
    /// (including additions, separation and native mixing). An open boundary then releases only gas
    /// whose partial pressure exceeds the vessel's total pressure — the
    /// effervescence threshold at which bubbles can nucleate — and does not
    /// relax a supersaturated solution to the room's partial pressure.
    /// Diffusive exchange with room air is a rate, owned by the gas-exchange
    /// clock when time actually passes. Without this, every 0.1 mL of acid
    /// vented the CO2 that carbonate alkalinity was still holding at pH 9-10,
    /// each vented mole spending a proton, so a Warder titration read the
    /// phenolphthalein endpoint at total alkalinity minus residual carbon
    /// rather than at OH- + CO3^2-. Instantaneous operations share this
    /// boundary. Separately admitted acid/carbonate doses can transfer a
    /// bounded newly formed CO2 parcel (`carbonate_endpoint`), never the
    /// whole preexisting supersaturation. Never persisted; cleared after
    /// the solve.
    #[serde(skip)]
    pub zero_time_dose: bool,
    /// Dissolved oxidant (mol) that can reach a metal in this step, as
    /// (oxidant, metal, moles), spent by the routes that use it
    /// (`metal_attack`). Empty for a step without
    /// duration. Never persisted; cleared after the solve.
    #[serde(skip)]
    pub metal_reach: Vec<(&'static str, &'static str, f64)>,
    /// Share of the heat of those attacks, or of lumps dissolving, that the room
    /// leaves in the vessel, with the amount (mol) it was found for (`wait_course`). Never persisted;
    /// cleared after the solve.
    #[serde(skip)]
    pub metal_heat_kept: Option<(f64, f64)>,
    /// How long this step lasts, s; 0 for one without duration. Routes with a
    /// measured rate compare it with the time they need. Never persisted;
    /// cleared after the solve.
    #[serde(skip)]
    pub step_seconds: f64,
    /// Seconds of this step that nitrous acid has already spent falling apart
    /// (`nitrogen_oxides`): the step is solved more than once. Never
    /// persisted; cleared after the solve.
    #[serde(skip)]
    pub nitrous_seconds: f64,
    /// Stretches of this step in which the open vessel stood in the room
    /// ([`crate::drying`]). Never persisted; its liquids dry for that long once
    /// the solve is done.
    #[serde(skip)]
    pub airings: Vec<crate::drying::Airing>,
    /// How far the water is short of the oxygen it would hold in equilibrium
    /// with the gas over it, as a share: 0 is saturated. The gas in the ledger
    /// includes what is dissolved.
    #[serde(default, skip_serializing_if = "crate::apparatus_geometry::is_zero")]
    pub oxygen_deficit: f64,
    /// Step-local ownership of open-vessel CO2 film transfer. The clock
    /// supplies a finite signed parcel; the aqueous pass may additionally
    /// release bubbles above total pressure, but cannot relax that same
    /// carbon to atmospheric equilibrium. Other gases retain their owners.
    #[serde(skip)]
    pub co2_film_boundary: bool,
    /// Step-local: this step is `ignite`. A liquid fuel at or above its
    /// autoignition temperature with oxygen to hand burns where it is
    /// instead of boiling off the open dish before any combustion solver
    /// sees it (the phase route runs before CEA and the curated fuels).
    /// Never persisted; cleared after the step's solves.
    #[serde(skip)]
    pub ignition: bool,
    /// Step-local, with [`Self::ignition`]: how warm the vessel was before
    /// the spark was held to it, for a reaction that keeps its heat inside.
    #[serde(skip)]
    pub lit_from: Option<Kelvin>,
    /// Free hydroxide the aqueous solver last MEASURED, in moles.
    ///
    /// Kept beside `solute_charge` and for the same reason — the heat
    /// balance needs to know what the beaker was holding at the start of a
    /// step — but it is not the same quantity and must not be derived from
    /// it. Net charge is free base only in a vessel of strong electrolytes:
    /// a bicarbonate solution carries its charge excess as carbonate
    /// alkalinity, and a beaker handed a bare cation carries it as nothing
    /// at all. Reading either as hydroxide invents a neutralisation that
    /// never happened, at 55.81 kJ for every mole of it.
    ///
    /// `solution` is cleared at the top of every step as stale, so the
    /// measurement cannot be recovered from there; this survives because
    /// the tail writes it on the way out.
    #[serde(default)]
    pub free_hydroxide: f64,
    /// Enthalpy, J, that the dissolved species hold beyond the names they are
    /// booked under. The ledger books copper tetraammine as copper ion and
    /// ammonia, and every form of oxalic acid as the acid; the heat of binding
    /// the ligand or losing the proton is this difference, measured from the
    /// solved species. `None` after a change no solve has
    /// measured yet; nothing is charged across that.
    #[serde(default = "nothing_bound", skip_serializing_if = "is_nothing_bound")]
    pub bound_heat_j: Option<f64>,
    /// Free protons the aqueous solver last MEASURED, in moles. The mirror
    /// of `free_hydroxide`, and persisted for the same reason: `solution`
    /// is cleared at the top of every step, so a solver ABOVE the aqueous
    /// tail — a reaction-family catalyst gate, say — cannot read the
    /// measurement any other way.
    ///
    /// **This is not `displacement::unspent_acidity`, and the difference is
    /// large.** Unspent acidity is the titratable total: every proton the
    /// vessel could eventually give up. This is how many are actually loose
    /// right now. For a strong acid they agree — 0.1 mol of HCl in 100 g of
    /// water measures 0.1 mol of free protons. For a weak one they do not
    /// come close: the same amount of acetic acid is 0.1 mol titratable and
    /// 4.5e-4 mol free, a factor of 220. A gate that asks "is this vessel
    /// acidic enough to catalyse" wants this one; a ledger that asks "how
    /// much acid is there to spend" wants the other. Reaching for whichever
    /// is to hand is how a quantity comes to be computed from something
    /// that merely correlates with it.
    #[serde(default)]
    pub free_proton: f64,
    /// The CO₂ partial pressure the aqueous solver last MEASURED for this
    /// solution, atm; `None` until one has.
    ///
    /// Persisted for exactly the reason [`Vessel::free_hydroxide`] is:
    /// `solution` is wiped at the top of every step, and the gas-exchange
    /// clock runs in the OPERATOR phase, before any solver has looked at
    /// the vessel this step. Without this the clock would have nothing to
    /// compute a driving force from and an open beaker would never
    /// exchange anything.
    ///
    /// It is derived from the measured CO₂(aq) molality through the same
    /// Sander (2015) coefficient the clock drives with, so the two agree
    /// by construction and the vessel settles exactly on the atmospheric
    /// value rather than near it.
    #[serde(default)]
    pub co2_partial_pressure_atm: Option<f64>,
    /// Moles of CO₂ the gas-exchange clock has decided crossed the surface
    /// and the aqueous solver has not applied yet. Positive is inward.
    ///
    /// The clock owns the RATE and the solver owns the CHEMISTRY, and this
    /// is the handoff between them. The clock cannot speciate the carbon
    /// it moves — dissolved inorganic carbon is booked as bicarbonate, so
    /// debiting a degassing vessel by hand would mean taking H and O out
    /// of a portion whose mass is only right because of where the carbon
    /// came from, which is the trap the C(4) split walked into. Instead
    /// the amount is parked here, and the aqueous tail spends it by adding
    /// it to the ELEMENT TOTALS it poses the solve with — symmetric in both
    /// directions, with the engine doing the speciation and the charge. A
    /// `REACTION` block was tried first and speciated correctly, but the
    /// readback walks input PORTIONS and dropped every atom of it;
    /// `partition` records that measurement.
    ///
    /// Cleared by whoever applies it. A vessel with no aqueous solver
    /// under it accumulates nothing, because nothing measured a pressure.
    ///
    /// **It arrives on the BALANCE 17 g/mol too heavy, and that is not new
    /// but it is now reachable from the open bench.** The readback books
    /// every dissolved inorganic carbon as HCO₃⁻ (61 g/mol) while PHREEQC's
    /// water mass does not drop for the H and O it lent, so a mole of CO₂
    /// (44 g/mol) delivered by the room weighs a water too much. From a
    /// bicarbonate SOLID that booking is exact, because the solid brought
    /// its own H and O; from a gas it is not, and at bench pH most of the
    /// carbon is really CO₂(aq) anyway, so the name is wrong as well as the
    /// mass. `kerotakis-phreeqc/tests/sealed_mass.rs` measures it on the
    /// sealed path and is `#[ignore]`d pending a C(4) protonation split
    /// with a water debit — the aqueous lane's, and untouched here.
    /// Currently 0.013 g for a beaker of water standing a month; the same
    /// defect, not a second one.
    #[serde(default)]
    pub pending_co2_transfer_mol: f64,
    /// Signed moles of hydrogen sulfide the aqueous tail must move across
    /// the surface this step: the reduced-sulfur sibling of
    /// [`Vessel::pending_co2_transfer_mol`]. Negative is outward. Written
    /// only by [`crate::clock::GasExchangeClock`]; the aqueous adapter
    /// spends it against the vessel's S(-2) total and announces it as a
    /// `hydrogen_sulfide` gas crossing. Omitted from saved state while zero.
    #[serde(default, skip_serializing_if = "is_zero_mol")]
    pub pending_h2s_transfer_mol: f64,
    /// Signed moles of ammonia the aqueous tail must move across the open
    /// surface this step; negative is outward. Written only by
    /// [`crate::clock::GasExchangeClock`] (film transfer of dissolved
    /// neutral NH3 to ammonia-free room air) and spent by the aqueous
    /// adapter against the N(-3) total, which announces it as an `NH3` gas
    /// crossing. Omitted from saved state while zero.
    #[serde(default, skip_serializing_if = "is_zero_mol")]
    pub pending_nh3_transfer_mol: f64,
    /// Gas that crossed the open boundary in the most recent step that
    /// made any (`Event::GasEvolved`), as `(species, moles, seconds)`.
    /// Written by the bench after each step; cleared by a time-advancing
    /// step that evolved nothing. It is an observation record, not an
    /// inventory: the moles have left the vessel. The appearance reads it
    /// as bubbling and the open-vessel gas tests as the gas at the mouth.
    /// Omitted from saved state while empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gas_evolution: Vec<crate::gas_boundary::EvolvedGas>,
    /// `Some` once an aqueous solver has characterised the solution; `None`
    /// means no solver has — and the honesty pass says so.
    #[serde(default)]
    pub solution: Option<SolutionInfo>,
    /// ARCH-004: Material lots tracking provenance of additions.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lots: Vec<MaterialLot>,
    /// ARCH-005: Solver-derived state, invalidated on mutation.
    #[serde(default)]
    pub resolved: ResolvedState,
    /// The source key ([`Provenance::source_key`]) of the aqueous routing
    /// this vessel has already been told about.
    ///
    /// `Event::SolutionRouted` fires on CHANGE, and this is what "change"
    /// is measured against. It has to live on the vessel rather than in
    /// the solver, because the thermal fixed point solves a CLONE of the
    /// vessel up to eight times per step and keeps only the last one's
    /// events: memory held in the solver would announce on the first pass
    /// and then be silent on the pass whose events actually survive.
    /// Cloned with the vessel, it is the same for every trial, so every
    /// trial reaches the same verdict and the surviving one carries it.
    ///
    /// It is deliberately NOT the provenance already on
    /// `solution.provenance`, which is a different question. That field is
    /// the CURRENT source, and a later solver in the stack may nest its
    /// own clause into it — the electrode pass in `displacement.rs` does
    /// exactly that, with a computed activity in the sentence that moves
    /// every step. Comparing against it would report a routing change on
    /// every step of every metal lesson, which is the noise this event
    /// exists to avoid. This field is what has been SAID.
    ///
    /// **Three paths write it, through one function.** The direct solve
    /// (`finalize_solution_info`) was the first; the owner's 2026-09-18
    /// ruling added MIX and solvent-only characterisation, which were both
    /// writing a `Provenance` into the vessel that no event ever carried.
    /// All three go through `aqueous.rs::announce_routing`, so there is one
    /// comparison and not three — and because they share this field, a
    /// beaker that leaves one path for another is told about the move
    /// rather than told the same thing twice.
    ///
    /// **`#[serde(skip)]` on purpose.** This is narration state, not
    /// chemistry: it records what a reader has been told, not anything
    /// about the beaker. Keeping it off the wire means no saved session
    /// and no vessel dump changes shape for it. The one visible cost is
    /// that resuming a saved session re-states the routing once, which is
    /// the right thing to say on resume anyway — the reader who just
    /// opened the file has not been told.
    #[serde(skip)]
    pub aqueous_routing_said: Option<String>,
    /// The shapes ([`crate::phrase::Phrase::shape`]) of the honesty pass's
    /// per-solid sentences as they stood when the reader was last told
    /// them.
    ///
    /// `Event::Inert` and the `NotYetModeled` twin beside it answer the
    /// same question every step — *is this solid doing anything?* — and
    /// answered it out loud every step. A transcript of one vessel carried
    /// the same forty-word sentence about chalk's solubility more than
    /// thirty times and "silver nitrate in contact with liquid" ten. The
    /// news is never *the honesty pass ran*; it is *this solid's standing
    /// changed*, and between those moments the sentence stands and says
    /// nothing.
    ///
    /// The same mechanism as [`Provenance::source_key`] and
    /// [`Vessel::aqueous_routing_said`] (#653), for the same reasons and
    /// deliberately not a second one. A SHAPE rather than a rendered
    /// sentence, so the suppression is locale-free by construction: a
    /// reader switching to German has not learned anything new about the
    /// chalk, and must not be told the same thirty sentences again to
    /// prove it.
    ///
    /// Held as what stands NOW rather than as everything ever said, so a
    /// solid that stops being inert — it dissolves, or a reaction
    /// consumes it — and later is inert again is announced again. An
    /// early return from the pass leaves it empty for the same reason:
    /// the sentence is no longer standing.
    ///
    /// **`#[serde(skip)]` on purpose**, exactly as its neighbour above:
    /// this is a record of what a reader has been told, not of anything
    /// in the beaker, and resuming a saved session should re-state it
    /// once.
    #[serde(skip)]
    pub honesty_said: Vec<String>,
    /// The share of each solute in the lower layer as last told, `None` for
    /// one whose coefficient does not reach this temperature. Narration, like
    /// its neighbours above; the share itself is computed ([`crate::layers`]).
    #[serde(skip)]
    pub layer_shares_said: Vec<(SpeciesId, Option<f64>)>,
    /// The two layers as last told, upper and lower. Narration as well.
    #[serde(skip)]
    pub layers_said: Option<(&'static str, &'static str)>,
    /// The activity model's stated range, when the last aqueous
    /// characterisation lay outside it (a binary electrolyte past the
    /// molality its Pitzer parameters were fitted to).
    ///
    /// Written by the aqueous solver beside `solution`, read by the
    /// honesty pass, which withdraws `solution` (pH, activities and
    /// saturation indices) and states this reason, and by the pH meter,
    /// which reports it instead of a number. The inventory is untouched:
    /// this is a statement about the model, not about the beaker.
    /// Persisted so a resumed session still refuses; omitted when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_range_refusal: Option<crate::phrase::Phrase>,
    /// Moles of the `amylase` ledger that heat has irreversibly inactivated
    /// (`starch_amylase`, first-order loss fitted by Miłek 2021). The
    /// active enzyme is the ledger total minus this, so fresh enzyme added
    /// later is active and cooling never restores activity. Omitted when
    /// zero so existing snapshots serialise unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amylase_inactive_moles: Option<f64>,
    /// Moles of the `starch` ledger (repeat units) that have been held in
    /// liquid water at or above the highest native gelatinisation onset
    /// (`starch_amylase::GELATINISED_AT_K`, 85 °C, Belitz et al.). Only
    /// this pool is digested at the soluble-starch unit rate; the rest is
    /// native granules and refused. Not carried by a pour (declared).
    /// Omitted when absent so existing snapshots serialise unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starch_gelatinised_moles: Option<f64>,
    /// Retrogradation, the table-route clock and per-source digested
    /// amounts (`starch_amylase::StarchDigestionState`). Not carried by a
    /// pour (declared). Omitted when absent so existing snapshots
    /// serialise unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub starch_digestion: Option<crate::starch_amylase::StarchDigestionState>,
    /// Bounded thermal/mechanical phase history (plaster/lime setting,
    /// protein charring, caramelisation, heat-bleached starch-iodine).
    #[serde(
        default,
        skip_serializing_if = "crate::thermal_chemistry::ThermalState::is_default"
    )]
    pub thermal_state: crate::thermal_chemistry::ThermalState,
    /// Bounded food/biopolymer history (leavened dough rise, luminescence
    /// activation clock, curd/whey separation state).
    #[serde(default, skip_serializing_if = "crate::food::FoodState::is_default")]
    pub food_state: crate::food::FoodState,
    /// Bounded paper substrate history: local reagent/drop sites and
    /// whether heat was actually applied (dryness alone is not heating).
    #[serde(default, skip_serializing_if = "crate::paper::PaperState::is_default")]
    pub paper_state: crate::paper::PaperState,
    /// Last finite pH a completed aqueous solve reported for this vessel.
    /// Used only to describe an indicator/reading during a brief open boil
    /// after the settled solution reading is withdrawn; never a claim that a
    /// boiling mixture has a settled pH.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_settled_ph: Option<f64>,
}

impl Vessel {
    pub fn new(id: VesselId, label: impl Into<String>) -> Self {
        let label: String = label.into();
        let label_for_geometry = label.clone();
        Vessel {
            aqueous_routing_said: None,
            honesty_said: Vec::new(),
            layer_shares_said: Vec::new(),
            layers_said: None,
            activity_range_refusal: None,
            amylase_inactive_moles: None,
            starch_gelatinised_moles: None,
            starch_digestion: None,
            thermal_state: Default::default(),
            food_state: Default::default(),
            paper_state: Default::default(),
            last_settled_ph: None,
            elapsed_seconds: 0.0,
            nuclides: Default::default(),
            excess_enthalpy_j: 0.0,
            calibrated_wall_j_per_k: None,
            solution_heat_capacity_j_per_k: 0.0,
            retained_brine: None,
            id,
            label,
            contents: Vec::new(),
            unresolved_materials: Vec::new(),
            material_objects: Vec::new(),
            soap_scum: None,
            lemon_paper_mark: None,
            dissolved_protein_g: 0.0,
            dissolved_protein_denatured_fraction: 0.0,
            closure: MouthClosure::Open,
            dense_gas: Vec::new(),
            flame_burning: false,
            foam: FoamState::default(),
            surface_particles: None,
            surface_colours: Vec::new(),
            electrode_zones: Vec::new(),
            local_regions: Vec::new(),
            geometry: crate::apparatus_geometry::VesselGeometry::for_kind(&label_for_geometry),
            emulsion: None,
            charred_materials: Vec::new(),
            temperature: Kelvin::STANDARD,
            pressure: Pascal::ATMOSPHERIC,
            thermal_mode: ThermalMode::Adiabatic,
            headspace: Headspace::Open,
            surfaces: Vec::new(),
            electrodes: Vec::new(),
            exchanges: Vec::new(),
            adsorbed: Vec::new(),
            solid_solutions: Vec::new(),
            solute_charge: 0.0,
            step_start: None,
            aqueous_heat: AqueousHeatOwnership::WholeStep,
            heat_input: None,
            hydrates_withheld: false,
            crystal_limits: Default::default(),
            zero_time_dose: false,
            metal_reach: Vec::new(),
            metal_heat_kept: None,
            step_seconds: 0.0,
            nitrous_seconds: 0.0,
            airings: Vec::new(),
            oxygen_deficit: 0.0,
            co2_film_boundary: false,
            ignition: false,
            lit_from: None,
            free_hydroxide: 0.0,
            bound_heat_j: Some(0.0),
            free_proton: 0.0,
            co2_partial_pressure_atm: None,
            pending_co2_transfer_mol: 0.0,
            pending_h2s_transfer_mol: 0.0,
            pending_nh3_transfer_mol: 0.0,
            gas_evolution: Vec::new(),
            solution: None,
            lots: Vec::new(),
            resolved: ResolvedState::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.contents.is_empty()
            && self.dense_gas.is_empty()
            && self.unresolved_materials.is_empty()
            && self.material_objects.is_empty()
            && self.surfaces.is_empty()
            && self.electrodes.is_empty()
            && self.electrode_zones.is_empty()
            && !self
                .local_regions
                .iter()
                .any(|region| !region.products.is_empty())
            && self.exchanges.is_empty()
            && self.adsorbed.is_empty()
            && self.solid_solutions.is_empty()
    }

    /// Moles of `species` held on a sorbent surface in this vessel — the
    /// part of it that is present and is not in solution.
    pub fn adsorbed_moles(&self, species: &SpeciesId) -> Moles {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        Moles(
            self.adsorbed
                .iter()
                .filter(|entry| &entry.sorbate == species)
                .map(|entry| entry.moles.0)
                .sum(),
        )
    }

    pub fn moles_of(&self, species: &SpeciesId) -> Moles {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        Moles(
            self.contents
                .iter()
                .filter(|p| &p.species == species)
                .map(|p| p.moles.0)
                .sum(),
        )
    }

    /// Activity reported by the aqueous equilibrium solver for one registry
    /// species. No concentration fallback is made here: kinetic parameter
    /// domains that require activity must refuse unresolved vessels.
    pub fn resolved_aqueous_activity(&self, species_id: &SpeciesId) -> Option<f64> {
        let canonical = species_id.canonical();
        let species_id = canonical.as_ref();
        let solution = self.solution.as_ref()?;
        if species_id.0 == "H+" {
            let activity = 10f64.powf(-solution.ph);
            return (activity.is_finite() && activity > 0.0).then_some(activity);
        }
        let formula = species::lookup(species_id)
            .map(|data| data.formula)
            .unwrap_or(&species_id.0);
        solution
            .species
            .iter()
            .find(|detail| detail.name == formula || detail.name == species_id.0)
            .map(|detail| detail.activity)
            .filter(|activity| activity.is_finite() && *activity > 0.0)
    }

    /// Withdraw derived aqueous diagnostics without changing owned matter,
    /// phase state, analytical charge, or the operator's heat-ledger snapshot.
    /// A failed aqueous owner cannot restore an older successful reading as
    /// the answer for the current state.
    pub fn invalidate_aqueous_diagnostics(&mut self) {
        if self.solution.is_none() && self.resolved.solution.is_none() {
            // Without an assigned characterization, free-ion hints are
            // unclassified input. A failed proposal must not erase them.
            return;
        }
        self.solution = None;
        self.free_proton = 0.0;
        self.free_hydroxide = 0.0;
        self.bound_heat_j = None;
        self.resolved.invalidate();
    }

    /// Add matter, merging with an existing portion of the same species and
    /// phase.
    pub fn deposit(&mut self, species: SpeciesId, moles: Moles, phase: Phase) {
        let mut species = species;
        species.canonicalize();
        if moles.0 <= 0.0 {
            return;
        }
        if let Some(p) = self
            .contents
            .iter_mut()
            .find(|p| p.species == species && p.phase == phase)
        {
            p.moles = p.moles + moles;
        } else {
            self.contents.push(Portion {
                species,
                moles,
                phase,
            });
        }
    }

    /// Deposit with provenance tracking (ARCH-004).
    pub fn deposit_lot(
        &mut self,
        species: SpeciesId,
        moles: Moles,
        phase: Phase,
        source: Option<String>,
        particle_size_um: Option<f64>,
    ) {
        let mut species = species;
        species.canonicalize();
        let suspended_fraction = (phase == Phase::Solid).then(|| {
            if self.liquid_volume().0 > 0.0 && !crate::displacement::is_elemental_metal(&species.0)
            {
                1.0
            } else {
                0.0
            }
        });
        self.deposit(species.clone(), moles, phase);
        self.lots.push(MaterialLot {
            species,
            moles,
            phase,
            added_at: self.elapsed_seconds,
            hydrated_at: None,
            source,
            particle_size_um,
            piece: Default::default(),
            suspended_fraction,
            heat_denatured: false,
        });
        self.mark_liquid_contact();
        self.resolved.invalidate();
    }

    /// Record first liquid contact without erasing provenance or resetting a
    /// material that was already hydrated before later transfers.
    pub fn mark_liquid_contact(&mut self) {
        if self.liquid_volume().0 <= 0.0 {
            return;
        }
        for lot in &mut self.lots {
            if lot.source.as_deref() == Some(DRY_YEAST_RECIPE_SOURCE) && lot.hydrated_at.is_none() {
                lot.hydrated_at = Some(self.elapsed_seconds);
            }
        }
    }

    /// Mole-weighted suspended fraction for explicitly tracked solid lots.
    /// `None` means this is legacy/solver-created solid state with no split.
    pub fn suspended_fraction_of(&self, species: &SpeciesId) -> Option<f64> {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        let mut tracked_moles = 0.0;
        let mut suspended_moles = 0.0;
        for lot in self
            .lots
            .iter()
            .filter(|lot| lot.species == *species && lot.phase == Phase::Solid)
        {
            let Some(fraction) = lot.suspended_fraction else {
                continue;
            };
            tracked_moles += lot.moles.0;
            suspended_moles += lot.moles.0 * fraction.clamp(0.0, 1.0);
        }
        (tracked_moles > 0.0).then_some((suspended_moles / tracked_moles).clamp(0.0, 1.0))
    }

    /// Remove up to `moles` of a species across its portions (any phase).
    /// Returns the amount actually removed.
    pub fn withdraw(&mut self, species: &SpeciesId, moles: Moles) -> Moles {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        let mut remaining = moles.0;
        for p in self.contents.iter_mut() {
            if &p.species == species && remaining > 0.0 {
                let take = p.moles.0.min(remaining);
                p.moles = Moles(p.moles.0 - take);
                remaining -= take;
            }
        }
        // Positive trace portions remain owned matter, including species that
        // this withdrawal did not touch. Remove only exhausted portions.
        self.contents.retain(|p| p.moles.0 > 0.0);
        Moles(moles.0 - remaining)
    }

    /// KID-7: remove up to `moles` of a species from one phase only.
    ///
    /// `withdraw` takes from whichever portions it meets first, which is the
    /// right thing when a species is leaving the vessel. Crystallisation is
    /// not that: it moves a solute from the aqueous compartment into the
    /// solid one, and taking the shortfall out of the solid it is trying to
    /// grow would be exactly backwards.
    pub fn withdraw_phase(&mut self, species: &SpeciesId, moles: Moles, phase: Phase) -> Moles {
        let canonical = species.canonical();
        let species = canonical.as_ref();
        let mut remaining = moles.0;
        for p in self.contents.iter_mut() {
            if &p.species == species && p.phase == phase && remaining > 0.0 {
                let take = p.moles.0.min(remaining);
                p.moles = Moles(p.moles.0 - take);
                remaining -= take;
            }
        }
        for lot in self.lots.iter_mut() {
            if &lot.species == species && lot.phase == phase && remaining <= 0.0 {
                break;
            }
        }
        // A phase-specific debit must also preserve positive portions in all
        // other species and phases, however small their scalar amount is.
        self.contents.retain(|p| p.moles.0 > 0.0);
        Moles(moles.0 - remaining)
    }

    /// Remove up to `moles` of a species from the listed phases, in order
    /// (#846/#765 rule: a writer names the phases it may debit). Returns the
    /// amount actually removed.
    pub fn withdraw_phases(
        &mut self,
        species: &SpeciesId,
        moles: Moles,
        phases: &[Phase],
    ) -> Moles {
        let mut taken = 0.0;
        for phase in phases {
            let remaining = moles.0 - taken;
            if remaining <= 0.0 {
                break;
            }
            taken += self.withdraw_phase(species, Moles(remaining), *phase).0;
        }
        Moles(taken)
    }

    /// True when aqueous solutes are filed in this vessel but no liquid
    /// water is left to carry them — the state an evaporated or boiled-dry
    /// dish is in until (and where) `dryness` can book its salts.
    pub fn solvent_gone(&self) -> bool {
        let mut solute = false;
        for p in &self.contents {
            if p.species.0 == RESIDUE_SOLVENT {
                if matches!(p.phase, Phase::Liquid | Phase::Aqueous) && p.moles.0 > 0.0 {
                    return false;
                }
            } else if p.phase == Phase::Aqueous && p.moles.0 > 0.0 {
                solute = true;
            }
        }
        solute
    }

    /// Total mass, g.
    pub fn mass(&self) -> Grams {
        let contents: f64 = self
            .contents
            .iter()
            .filter_map(|p| species::lookup(&p.species).map(|d| p.moles.0 * d.molar_mass))
            .sum();
        let interfaces: f64 = self
            .surfaces
            .iter()
            .map(|surface| {
                surface.mass.0
                    - surface.water_release.0
                        * species::lookup_key("water")
                            .map(|water| water.molar_mass)
                            .unwrap_or(0.0)
                    + surface
                        .occupancy
                        .iter()
                        .filter_map(|entry| {
                            species::lookup(&entry.sorbate.species())
                                .map(|data| entry.moles.0 * data.molar_mass)
                        })
                        .sum::<f64>()
            })
            .sum();
        let electrode_inventory: f64 = self
            .electrodes
            .iter()
            .map(|electrode| {
                electrode
                    .substrate_moles
                    .and_then(|moles| {
                        species::lookup_key(&electrode.material).map(|data| moles * data.molar_mass)
                    })
                    .unwrap_or(0.0)
                    + electrode
                        .deposits
                        .iter()
                        .filter_map(|deposit| {
                            species::lookup_key(&deposit.species)
                                .map(|data| deposit.moles * data.molar_mass)
                        })
                        .sum::<f64>()
            })
            .sum();
        let exchangers: f64 = self
            .exchanges
            .iter()
            .map(|exchange| {
                exchange.dry_mass.0
                    + exchange
                        .occupancy
                        .iter()
                        .map(|entry| entry.moles.0 * entry.ion.molar_mass())
                        .sum::<f64>()
            })
            .sum();
        // What is bound to a sorbent left `contents` and has to be
        // weighed here, or every adsorption would look like matter
        // vanishing to the conservation checks.
        let bound: f64 = self
            .adsorbed
            .iter()
            .filter_map(|entry| {
                species::lookup(&entry.sorbate).map(|data| entry.moles.0 * data.molar_mass)
            })
            .sum();
        let solid_solutions: f64 = self
            .solid_solutions
            .iter()
            .map(|solid_solution| solid_solution.mass().0)
            .sum();
        let unresolved_materials = crate::material::unresolved_material_mass_g(self);
        let material_objects: f64 = self
            .material_objects
            .iter()
            .map(|object| object.mass_g)
            .sum();
        let local_zones: f64 = self
            .electrode_zones
            .iter()
            .flat_map(|zone| &zone.products)
            .chain(crate::locality::local_portions(self))
            .filter_map(|portion| {
                species::lookup(&portion.species).map(|data| portion.moles.0 * data.molar_mass)
            })
            .sum();
        Grams(
            contents
                + interfaces
                + electrode_inventory
                + local_zones
                + exchangers
                + bound
                + solid_solutions
                + unresolved_materials
                + material_objects
                + self.dissolved_protein_g
                + self
                    .dense_gas
                    .iter()
                    .filter_map(|layer| {
                        species::lookup(&layer.species).map(|data| layer.moles.0 * data.molar_mass)
                    })
                    .sum::<f64>()
                + self
                    .soap_scum
                    .as_ref()
                    .map_or(0.0, |scum| scum.aggregate_mass_g),
        )
    }
}

pub(crate) fn nothing_bound() -> Option<f64> {
    Some(0.0)
}

pub(crate) fn is_nothing_bound(heat: &Option<f64>) -> bool {
    *heat == Some(0.0)
}

fn is_zero_mol(value: &f64) -> bool {
    *value == 0.0
}

fn is_zero_g(value: &f64) -> bool {
    value.abs() <= 1e-15
}

/// The solvent whose absence makes a dissolved portion a dry residue.
const RESIDUE_SOLVENT: &str = "water";

/// Molar heat capacity of a solute stranded by its evaporated solvent,
/// J/(mol·K), when the registry gives it none.
///
/// Dissolved species carry no heat capacity of their own on this bench —
/// the solution's is its water's. With the water gone that convention left
/// real grams of residue thermally weightless, and the leftover of a heat
/// dose read as 1.65×10⁷ °C. Such a portion is charged as the
/// solid it is, by Kopp's rule ([`crate::heat_capacity::kopp_solid_heat_capacity`]);
/// a species whose registry figure is already positive keeps it.
pub fn residue_molar(data: &species::SpeciesData, phase: Phase, dry: bool) -> Option<f64> {
    if !dry || phase != Phase::Aqueous || data.heat_capacity > 0.0 {
        return None;
    }
    crate::heat_capacity::kopp_solid_heat_capacity(data.formula)
}

#[cfg(test)]
mod step_start_tests {
    use super::*;
    use crate::vessel::VesselId;

    fn portion(key: &str, moles: f64, phase: Phase) -> Portion {
        Portion {
            species: SpeciesId::new(key),
            moles: Moles(moles),
            phase,
        }
    }

    /// Copper won and frozen within one step: the freezing is paid, so the
    /// start has it as solid instead of as liquid, and no more copper.
    #[test]
    fn a_change_of_state_of_what_the_step_made_leaves_an_inventory() {
        let mut start = StepStart::capture(&Vessel::new(VesselId(0), "crucible"));
        start.rebase(
            &[portion("Cu", 0.1, Phase::Liquid)],
            &[portion("Cu", 0.1, Phase::Solid)],
        );
        assert_eq!(start.contents.len(), 2);
        assert!(start.is_an_inventory());
        // Less copper than none is still refused, and so is no number.
        start.rebase(&[portion("Cu", 0.01, Phase::Solid)], &[]);
        assert!(!start.is_an_inventory());
        start.contents = vec![portion("Zn", f64::NAN, Phase::Solid)];
        assert!(!start.is_an_inventory());
    }
}
