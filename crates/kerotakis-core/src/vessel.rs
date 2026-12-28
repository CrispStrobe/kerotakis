//! Vessel state: contents, temperature, pressure, thermal mode.

use kerotakis_data::PieceShape;
use serde::{Deserialize, Serialize};

use crate::enzyme::EnzymeFamily;
use crate::i18n::Locale;
use crate::material::MaterialBasis;
use crate::phrase::Phrase;
use crate::species::{self, Phase, SpeciesId};
use crate::units::{Grams, Joules, Kelvin, Liters, Moles, Pascal};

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

fn is_open_closure(closure: &MouthClosure) -> bool {
    matches!(closure, MouthClosure::Open)
}

fn is_false_flag(flag: &bool) -> bool {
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

/// The drawable glassware kinds `new` accepts, each with the light path
/// its geometry gives Beer–Lambert. This is why choosing a vessel is a
/// chemistry decision: the same permanganate is pale in a slim tube and
/// deep purple in a beaker, and the colour pipeline uses THIS number.
pub const VESSEL_KINDS: &[(&str, f64)] = &[
    ("beaker", 4.0),
    ("flask", 3.5),
    ("wide_flask", 3.5),
    ("tube", 1.2),
    ("cylinder", 2.2),
    ("crucible", 3.0),
    // corpus A kit devices: paper substrates (spots, strips, radial flow,
    // paper-towel cells), gas-collection glassware and air-pressure pieces.
    // Their observable behaviour is owned by the named device modules; the
    // optical path is the thin wet-paper layer rather than a beaker: filter
    // paper is 0.18 mm thick, and light scattered in it crosses it a few times.
    ("paper_sheet", 0.1),
    ("folded_paper", 0.1),
    ("perforated_paper", 0.1),
    ("filter_paper", 0.1),
    ("filter_paper_strip", 0.1),
    ("writing_paper_strip", 0.1),
    ("paper_towel", 0.1),
    ("collection_tube", 1.2),
    ("gas_jar", 3.0),
    ("inverted_tube", 1.2),
    ("angled_tube", 1.2),
    ("siphon", 1.5),
    ("liquid_column_thermometer", 1.2),
    ("candle_jar", 4.0),
    ("tea_light", 3.0),
];

/// Heat capacity of an empty porcelain crucible, J/K: a typical 30 mL
/// school crucible of about 25 g (estimated: catalogue mass, not a weighed
/// vessel) times technical porcelain's specific heat, 0.85 J/(g K)
/// (secondary: midpoint of the IEC 60672 class C110 range 0.75-0.9).
///
/// A crucible holds a gram or two of dry charge, about 1 J/K, beside about
/// 21 J/K of porcelain: the burner heats the crucible and the crucible the
/// charge. Billing the charge alone sent 0.005 mol of malachite past CuO to
/// molten Cu2O at the 1500 C flame ceiling on a 10 kJ dose (corpus n31-n34)
/// instead of a few hundred degrees. Glassware holding a liquid carries a
/// wall that is a small fraction of its contents and is not counted yet.
pub const CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K: f64 = 25.0 * 0.85;

/// Reject negative or overflowing capacities, including in imported logs.
/// The wall integral must remain finite across the entire thermal domain.
pub(crate) fn valid_wall_capacity(c: f64) -> bool {
    c >= 0.0 && (c * 1.0e6).is_finite()
}

/// The heat capacity of the vessel itself that warms and cools with its
/// contents, J/K: the crucible's porcelain, zero for other kinds. Counted
/// only while the vessel holds something, so an empty crucible carries no
/// temperature of its own.
pub fn wall_heat_capacity(label: &str) -> f64 {
    match label {
        "crucible" => CRUCIBLE_WALL_HEAT_CAPACITY_J_PER_K,
        _ => 0.0,
    }
}

/// Adjustable flasks use one canonical token in a command and its snapshot.
/// Dimensions are whole millimetres: inside bore, straight neck, shoulder.
/// The optional pair is rim capacity (mL) and inside height (mm).
/// Only offer sizes that fit the whole range of necks and shoulders.
pub(crate) fn flask_dimensions(kind: &str) -> Option<[f64; 5]> {
    let mut fields = kind.strip_prefix("flask_")?.split('_');
    let mut next = |range: std::ops::RangeInclusive<u8>| {
        let field = fields.next()?;
        if field.len() != 2 || !field.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let value = field.parse::<u8>().ok()?;
        range.contains(&value).then_some(f64::from(value))
    };
    let (mouth, neck, shoulder) = (next(12..=42)?, next(10..=45)?, next(10..=60)?);
    let (capacity, height) = match (fields.next(), fields.next()) {
        (None, None) => (250.0, 125.0),
        (Some("500"), Some("200")) => (500.0, 200.0),
        (Some("750"), Some("250")) => (750.0, 250.0),
        _ => return None,
    };
    fields
        .next()
        .is_none()
        .then_some([mouth, neck, shoulder, capacity, height])
}

/// Preserve the original label on the vessel for the scene and replay.
/// Family-level properties use the same defaults as a stock flask.
pub(crate) fn glassware_family(kind: &str) -> &str {
    if crate::foam::flask_summary(kind).is_some() {
        "flask"
    } else {
        kind
    }
}

/// Keep command and save-file identifiers out of the default English text.
pub(crate) fn glassware_name(kind: &str) -> &str {
    match glassware_family(kind) {
        "wide_flask" => "wide-neck flask",
        family => family,
    }
}

/// The Beer–Lambert path for a vessel label; unknown labels read as the
/// classic beaker rather than guessing.
pub fn path_cm_for(label: &str) -> f64 {
    let label = glassware_family(label);
    VESSEL_KINDS
        .iter()
        .find(|(k, _)| *k == label)
        .map(|(_, p)| *p)
        .unwrap_or(4.0)
}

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

/// One aqueous species in the true equilibrium distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpeciesDetail {
    /// PHREEQC species name (e.g. "Ag+", "AgCl", "CO3-2").
    pub name: String,
    /// mol/kgw.
    pub molality: f64,
    /// Thermodynamic activity; activity/molality is the activity
    /// coefficient γ.
    pub activity: f64,
}

/// What a provenance was told about its dataset or its model: a NAME, or
/// a SENTENCE with a name inside it.
///
/// The two are genuinely different things and the old signature could not
/// tell them apart, which is how this defect lasted. `NASA CEA thermo.inp`
/// and `kerotakis:combustion:curated-fuels-v1` are names: nothing in them
/// is translated, and a catalogue row over one would be a row inviting a
/// translator to change it. *wateq4f.dat plus USBM IC 9429
/// reference-temperature complexes, with the reviewed Sander HBr
/// gas-uptake slice* is a name with two English clauses welded to it, and
/// a German reader met both in English.
///
/// So a composer passes whichever it has, and this decides what that
/// means. A `Phrase` fills the English field by rendering ITSELF in the
/// source language — the property the whole split rests on, because it
/// makes one sentence where there would otherwise be two, and
/// `dataset_in(Locale::EN)` byte-identical to `dataset` by construction.
#[derive(Debug, Clone, PartialEq)]
pub enum Claim {
    /// A name. Printed in every language exactly as written.
    Name(String),
    /// A sentence, with its names in slots the catalogue never touches.
    Said(Phrase),
}

impl Claim {
    fn split(self) -> (String, Option<Phrase>) {
        match self {
            Claim::Name(name) => (name, None),
            Claim::Said(phrase) => (phrase.render(Locale::EN), Some(phrase)),
        }
    }
}

impl From<&str> for Claim {
    fn from(name: &str) -> Claim {
        Claim::Name(name.to_string())
    }
}

impl From<String> for Claim {
    fn from(name: String) -> Claim {
        Claim::Name(name)
    }
}

impl From<Phrase> for Claim {
    fn from(said: Phrase) -> Claim {
        Claim::Said(said)
    }
}

/// Where an answer came from, so any number can be traced: which engine,
/// which dataset, which model — and, where the dataset records it, the
/// literature its numbers came from (PLAN.md: offer different paths and be
/// open about where each came from).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Provenance {
    /// The solver that produced the answer, e.g. "PHREEQC (IPhreeqc)".
    pub engine: String,
    /// The dataset it consulted, e.g. "wateq4f.dat", in English.
    ///
    /// Kept as a finished string for the same reason [`Provenance::routing`]
    /// is: it has consumers that are not readers. `tools/chemistry-audit`
    /// files it beside the numbers it checked, and the dataset tests in
    /// `kerotakis-phreeqc` assert on it with `assert_eq!`. When
    /// `dataset_phrase` is present this is that recipe rendered in
    /// English, so every one of them sees exactly what it saw before.
    pub dataset: String,
    /// The model that dataset applies, e.g. "Pitzer specific-ion-interaction".
    ///
    /// **This field is read as a DECISION, not only as prose.**
    /// `solve.rs::solvent_activity_of` asks whether it starts with
    /// [`crate::states::ION_INTERACTION_MODEL_PREFIX`] to choose between
    /// the ion-interaction and the ideal colligative route, and a freezing
    /// point moves by degrees on the answer. So it stays English and stays
    /// byte-identical: `model_phrase` renders back to exactly this string
    /// in `Locale::EN`, which is the property that makes the split
    /// invisible to that branch.
    pub model: String,
    /// How the dataset itself documents its sources (a sample of the
    /// literature citations carried in the data file).
    #[serde(default)]
    pub dataset_sources: Vec<String>,
    /// Why this path was chosen over the alternatives, in English.
    ///
    /// Kept as a finished string because it has consumers that are not
    /// readers: `tools/chemistry-audit/analyse.py` files it verbatim as a
    /// `routing_claim` beside the numbers it checked, and three tests
    /// assert on what it says. Those want the SOURCE language and would be
    /// wrong to get German. **`kero explain` was listed here and should not
    /// have been** — it is a user-facing command and answers in the
    /// reader's language via [`Provenance::routing_in`] (owner's decision,
    /// 2026-09-18). It reads this field only in an English session, where
    /// the two are identical. When
    /// `routing_phrase` is present this is that recipe rendered in
    /// English, so every one of them sees exactly what it saw before.
    pub routing: String,
    /// The same sentence as a RECIPE — key, English source, typed slots —
    /// for the reader who does not read English.
    ///
    /// The routing line was the third instance of the defect #626 and
    /// #632 fixed one event along: prose welded shut inside a solver with
    /// `format!`, on a field that reaches a reader. A finished sentence on
    /// the wire is not an untranslated string, it is an untranslatable
    /// one, and no catalogue can get back the fact that "concentrated
    /// (~16.0 mol/kgw)" had a NUMBER in it.
    ///
    /// Optional and omitted on the wire when absent: a session saved
    /// before this field existed carries only the English, and
    /// [`Provenance::routing_in`] answers with it rather than with
    /// nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub routing_phrase: Option<Phrase>,
    /// The dataset claim as a RECIPE — the file NAME in a slot, and the
    /// clauses welded around it as translatable text.
    ///
    /// The fifth instance of the defect `Inert.why` (#626),
    /// `NotYetModeled.what` (#632), `scene_vessel` (#628) and `routing`
    /// (#642) each were one field along. `dataset` was never one thing: it
    /// is a NAME — `wateq4f.dat`, and a name is never translated — with an
    /// English SENTENCE welded to it saying what this lab added to the
    /// vendored file and why. A German reader met that sentence in
    /// English in the middle of their own.
    ///
    /// The name travels in a [`crate::phrase::Slot::Text`], which is the
    /// slot that is never translated; the clauses are the template around
    /// it, which is.
    ///
    /// Absent where the dataset is a name and nothing else — `NASA CEA
    /// thermo.inp`, `kerotakis:combustion:curated-fuels-v1`. There is no
    /// sentence to translate there, and a catalogue row over a bare name
    /// would be a row inviting a translator to change one.
    ///
    /// Optional and omitted on the wire when absent, so a session saved
    /// before this field existed still loads and still answers in English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_phrase: Option<Phrase>,
    /// The model claim as a RECIPE — the model's NAME in a slot, its
    /// reliability range as a NUMBER in another, and the sentence between
    /// them as translatable text.
    ///
    /// The number is the half that could not survive as prose. *Davies
    /// equation (reliable to about I = 0.5 mol/kgw)* is a German *0,5*,
    /// and no catalogue over a finished string can know there was a
    /// decimal point in it to move.
    ///
    /// See [`Provenance::model`] for why the English field stays exactly
    /// where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_phrase: Option<Phrase>,
}

impl Provenance {
    /// A provenance whose sentences are recipes.
    ///
    /// Each of `routing`, `dataset` and `model` is filled by rendering its
    /// recipe in the SOURCE language, which is the property that makes
    /// this change invisible to every consumer that reads the string: the
    /// English is generated from the same template it used to be written
    /// as, so there is one sentence and not two.
    ///
    /// `dataset` and `model` take a [`Claim`], because unlike the routing
    /// they are sometimes a NAME and nothing else — `NASA CEA thermo.inp`
    /// — and a name is not a sentence to be translated. A `&str` call site
    /// says "this is a name" by passing one; a composer that has built a
    /// recipe passes the [`Phrase`].
    #[must_use]
    pub fn new(
        engine: impl Into<String>,
        dataset: impl Into<Claim>,
        model: impl Into<Claim>,
        dataset_sources: Vec<String>,
        routing: Phrase,
    ) -> Provenance {
        let (dataset, dataset_phrase) = dataset.into().split();
        let (model, model_phrase) = model.into().split();
        Provenance {
            engine: engine.into(),
            dataset,
            model,
            dataset_sources,
            routing: routing.render(Locale::EN),
            routing_phrase: Some(routing),
            dataset_phrase,
            model_phrase,
        }
    }

    /// Which dataset answered, in the reader's language.
    #[must_use]
    pub fn dataset_in(&self, locale: Locale) -> String {
        self.dataset_phrase
            .as_ref()
            .map_or_else(|| self.dataset.clone(), |phrase| phrase.render(locale))
    }

    /// Which model it applies, in the reader's language.
    #[must_use]
    pub fn model_in(&self, locale: Locale) -> String {
        self.model_phrase
            .as_ref()
            .map_or_else(|| self.model.clone(), |phrase| phrase.render(locale))
    }

    /// Replace the routing with a recipe, keeping the English in step.
    ///
    /// For the solvers that ADD to a routing another solver wrote — the
    /// electrode pass in `displacement.rs` nests the aqueous one inside
    /// its own clause rather than pushing a string onto it.
    pub fn say_routing(&mut self, routing: Phrase) {
        self.routing = routing.render(Locale::EN);
        self.routing_phrase = Some(routing);
    }

    /// The routing this provenance carries, ready to nest inside another
    /// solver's clause.
    ///
    /// A provenance built before the recipe existed, or read back from an
    /// older save, has only the English, and it travels in a TEXT slot —
    /// which is honest: the engine cannot translate a sentence it did not
    /// compose, and a made-up key over a string it cannot parse would be
    /// a row no translator could ever fill.
    #[must_use]
    pub fn routing_slot(&self) -> crate::phrase::Slot {
        self.routing_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.routing.clone()),
            crate::phrase::Slot::phrase,
        )
    }

    /// Why this path was chosen, in the reader's language.
    #[must_use]
    pub fn routing_in(&self, locale: Locale) -> String {
        self.routing_phrase
            .as_ref()
            .map_or_else(|| self.routing.clone(), |phrase| phrase.render(locale))
    }

    /// The name of the slot a dataset recipe puts its FILE in.
    ///
    /// One name, shared by the composer and by [`Provenance::dataset_file`],
    /// so the reader and the writer cannot drift apart silently.
    pub const DATASET_FILE_SLOT: &'static str = "file";

    /// The dataset's FILE, without the prose welded to it.
    ///
    /// **This now ASKS the recipe rather than cutting up the sentence.**
    /// It was a whitespace scan when `dataset` was a finished string and
    /// the first token was the best guess available (#653). The recipe
    /// carries the file in a named [`crate::phrase::Slot::Text`], so the
    /// name comes back because it was put there, not because English
    /// happens to put the noun first — and the composer can now say
    /// *vendored USGS phreeqc.dat* without LV1 announcing "vendored".
    ///
    /// The scan stays as the fallback, and has two real callers: a
    /// provenance whose dataset is a bare NAME and carries no recipe at
    /// all (`kerotakis:combustion:curated-fuels-v1` comes back whole), and
    /// a session saved before the recipe existed, which is owed the answer
    /// it had.
    ///
    /// Used where the rest of the sentence would be actively wrong: the
    /// LV1 register, which is the one a nine-year-old reads, and which
    /// would otherwise meet an English clause in the middle of a German
    /// line.
    #[must_use]
    pub fn dataset_file(&self) -> &str {
        if let Some(file) = self
            .dataset_phrase
            .as_ref()
            .and_then(|phrase| phrase.text_slot(Provenance::DATASET_FILE_SLOT))
        {
            return file;
        }
        self.dataset
            .split_whitespace()
            .next()
            .unwrap_or(self.dataset.as_str())
            .trim_end_matches(',')
    }

    /// What makes this the SAME answer as another provenance, for a caller
    /// that has to decide whether the source of a vessel's numbers has
    /// moved.
    ///
    /// Which engine, which dataset, which model, and which REASONS the
    /// router gave — see [`Provenance::source_key`] for what the last of
    /// those means and why it is not the rendered sentence.
    ///
    /// Deliberately not `PartialEq` on the whole record:
    /// `dataset_sources` is a citation list that travels with the dataset
    /// and cannot move without `dataset` moving.
    #[must_use]
    pub fn same_source_as(&self, other: &Provenance) -> bool {
        self.source_key() == other.source_key()
    }

    /// The same comparison as [`Provenance::same_source_as`], as a value a
    /// caller can hold on to after the provenance itself has gone.
    ///
    /// The routing enters as its SHAPE ([`crate::phrase::Phrase::shape`]),
    /// not as a rendered sentence — the recipe's keys, its nesting, and
    /// every name in it, with the measurements taken out. Two reasons to
    /// do it that way, and the first is the one that matters:
    ///
    /// * **A number moving inside a reason is not a new reason.** The
    ///   concentrated-brine route says *chosen because the solution is
    ///   concentrated (~16.0 mol/kgw)*, and that number moves with every
    ///   spoonful of salt. Comparing rendered text would report a routing
    ///   change on every step of the lesson that adds salt, which is the
    ///   noise `Event::SolutionRouted` exists to avoid.
    /// * It is locale-free by construction. A reader switching to German
    ///   has not changed which dataset answers their beaker.
    ///
    /// A provenance old enough to have no recipe falls back to its
    /// English, which is all it has, and compares honestly against
    /// another of its own kind.
    ///
    /// `\u{1f}` — ASCII unit separator — because it is the one byte that
    /// cannot occur in a dataset name, a model name or a phrase key, so
    /// two different provenances cannot collide by having their fields
    /// land on the same concatenation.
    #[must_use]
    pub fn source_key(&self) -> String {
        let routing = self
            .routing_phrase
            .as_ref()
            .map_or_else(|| self.routing.clone(), crate::phrase::Phrase::shape);
        [
            self.engine.as_str(),
            self.dataset.as_str(),
            self.model.as_str(),
            routing.as_str(),
        ]
        .join("\u{1f}")
    }
}

/// How much of a vessel's liquid composition a [`SolutionInfo`] describes.
///
/// Most engines speciate the represented solution as a whole. A
/// solvent-only record is deliberately narrower: it provides water's own
/// autoionisation state for instruments while leaving neutral or insoluble
/// spectators outside that calculation. Consumers that decide whether an
/// unmodelled-material diagnostic is still owed must be able to tell those
/// cases apart without parsing provenance prose.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SolutionScope {
    #[default]
    Complete,
    SolventOnly,
}

impl SolutionScope {
    fn is_complete(scope: &Self) -> bool {
        matches!(scope, Self::Complete)
    }
}

/// What an aqueous solver last computed about this vessel's solution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolutionInfo {
    /// Whether the numbers cover the represented solution or only the
    /// solvent. Omitted on the wire for the historical complete case.
    #[serde(default, skip_serializing_if = "SolutionScope::is_complete")]
    pub scope: SolutionScope,
    /// Solvent mass used by the native species distribution, in kg.
    /// Distinct from the solvent in the reconstructed analytical inventory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solvent_kg: Option<f64>,
    /// Native total molality of aqueous species other than water, before the
    /// species rows are rounded for presentation. None on historical records;
    /// consumers then sum the reported rows exactly as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub particle_molality: Option<f64>,
    /// Electron activity, −log a(e⁻): the redox axis.
    ///
    /// pe is to electrons what pH is to protons, and the symmetry is worth
    /// making visible rather than describing. A solution has an acidity and
    /// an oxidising power, and school chemistry teaches the first at length
    /// while leaving the second as a table of standard potentials to
    /// memorise. This is computed on every solve; it was simply being
    /// thrown away.
    #[serde(default)]
    pub pe: Option<f64>,
    /// How each redox-active element is split between its oxidation
    /// states. Empty when nothing in the beaker has a redox chemistry.
    ///
    /// This is the observable a redox experiment is *for*: not "there is
    /// iron", but "half of it is iron(II) and half is iron(III)". School
    /// chemistry teaches acidity at length and leaves oxidation state as a
    /// table of standard potentials to memorise, largely because the split
    /// is invisible without an engine to compute it.
    #[serde(default)]
    pub redox: Vec<RedoxState>,
    pub ph: f64,
    /// Ionic strength, mol/kgw.
    pub ionic_strength: f64,
    /// Full species distribution (molality > 1e-9), descending. The expert
    /// register's raw material; empty when the solver did not report it.
    #[serde(default)]
    pub species: Vec<SpeciesDetail>,
    /// Where this answer came from.
    #[serde(default)]
    pub provenance: Option<Provenance>,
    /// A SECOND speciation, run on an ion-interaction dataset for one
    /// number the first one could not supply: the solvent's activity.
    ///
    /// `None` is the ordinary case and means exactly one solve produced
    /// this record — either the dataset in `provenance` was already an
    /// ion-interaction model, in which case its own `H2O` row IS the
    /// activity and nothing further was asked, or the solution was outside
    /// the band where a second opinion is worth an engine call. `Some` is
    /// the only way to tell from outside that this vessel cost two solves,
    /// and it names the dataset the activity came from, which is not the
    /// dataset the pH and the speciation came from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub solvent_activity: Option<SolventActivityProvenance>,
}

/// The solvent activity a second, ion-interaction speciation reported, with
/// enough of the state it solved at to turn it back into an osmotic
/// coefficient.
///
/// φ is `−ln a_w / (M_w·Σm)` at the molality that speciation itself solved
/// at, so the molality and the ionic strength travel WITH the activity
/// rather than being re-derived from the other dataset's answer by whoever
/// reads it — the two datasets do not agree about either, and pairing one's
/// a_w with the other's Σm is the mistake this field exists to make
/// impossible. See `states::SolventActivity::from_speciation`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolventActivityProvenance {
    /// The dataset asked for the activity, e.g. "vendored USGS pitzer.dat",
    /// in English. See [`Provenance::dataset`] for why the English stays.
    pub dataset: String,
    /// The model that dataset applies. English, and
    /// [`SolventActivityProvenance::model_phrase`] renders back to it.
    pub model: String,
    /// The dataset claim as a recipe — see [`Provenance::dataset_phrase`].
    ///
    /// This half of the second speciation reaches a reader twice: on
    /// `kero explain`'s solvent-activity line, and NESTED inside the
    /// aqueous routing sentence, which says *the solvent's activity is …
    /// from a second speciation … on {dataset} ({model})*. Both were
    /// English inside a German paragraph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset_phrase: Option<Phrase>,
    /// The model claim as a recipe — see [`Provenance::model_phrase`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_phrase: Option<Phrase>,
    /// a_w: the `H2O` row of that dataset's species distribution.
    pub water_activity: f64,
    /// Dissolved particle molality in THAT solve, mol/kgw.
    pub particle_molality: f64,
    /// Ionic strength in THAT solve, mol/kgw.
    pub ionic_strength: f64,
}

impl SolventActivityProvenance {
    /// Which dataset answered for the solvent, in the reader's language.
    #[must_use]
    pub fn dataset_in(&self, locale: Locale) -> String {
        self.dataset_phrase
            .as_ref()
            .map_or_else(|| self.dataset.clone(), |phrase| phrase.render(locale))
    }

    /// Which model it applies, in the reader's language.
    #[must_use]
    pub fn model_in(&self, locale: Locale) -> String {
        self.model_phrase
            .as_ref()
            .map_or_else(|| self.model.clone(), |phrase| phrase.render(locale))
    }

    /// The dataset claim ready to NEST inside another solver's clause.
    ///
    /// The aqueous routing sentence names the second dataset inside
    /// itself. It travelled as [`crate::phrase::Slot::Text`] — correct
    /// while the value was a name, wrong the moment it was a name with a
    /// sentence on it — and travels as the recipe now, falling back to
    /// text for a provenance built before the recipe existed.
    #[must_use]
    pub fn dataset_slot(&self) -> crate::phrase::Slot {
        self.dataset_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.dataset.clone()),
            crate::phrase::Slot::phrase,
        )
    }

    /// The model claim ready to nest — see
    /// [`SolventActivityProvenance::dataset_slot`].
    #[must_use]
    pub fn model_slot(&self) -> crate::phrase::Slot {
        self.model_phrase.clone().map_or_else(
            || crate::phrase::Slot::text(self.model.clone()),
            crate::phrase::Slot::phrase,
        )
    }
}

/// One oxidation state of one element, and how much of it there is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RedoxState {
    /// "Fe", "Mn".
    pub element: String,
    /// The oxidation number: +2, +3, +7, −3.
    pub oxidation: i32,
    /// mol/kgw.
    pub molality: f64,
}

impl RedoxState {
    /// The state in the notation chemists read: `Fe(III)`.
    pub fn label(&self) -> String {
        format!("{}({})", self.element, roman(self.oxidation))
    }
}

/// Roman numerals, as oxidation states are written. Negative states are
/// written with a sign — nitrogen(−III) — because the Romans had no use
/// for them and chemists do.
fn roman(n: i32) -> String {
    let sign = if n < 0 { "−" } else { "" };
    let mut v = n.unsigned_abs();
    if v == 0 {
        return "0".to_string();
    }
    let table = [(10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")];
    let mut out = String::new();
    for (value, sym) in table {
        while v >= value {
            out.push_str(sym);
            v -= value;
        }
    }
    format!("{sign}{out}")
}

impl SolutionInfo {
    /// Redox potential in volts, from pe.
    ///
    /// Eh = pe · 2.303·R·T/F — the same quantity in the units a voltmeter
    /// reads, which is how electrochemistry is taught and measured. The
    /// factor is temperature-dependent (0.05916 V at 25 °C), so it takes
    /// the temperature rather than assuming room conditions.
    pub fn eh_volts(&self, temperature_k: f64) -> Option<f64> {
        self.pe
            .map(|pe| pe * crate::relations::nernst_slope(crate::units::Kelvin(temperature_k)))
    }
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

    /// Effective heat capacity of the contents under this vessel's current
    /// mechanical boundary, J/K. Zero for an empty vessel.
    ///
    /// Condensed phases use their tabulated constant-pressure capacity. Gas
    /// does too when a pressure controller may move the boundary. A rigid,
    /// sealed headspace cannot spend heat on `P dV` work, so its ideal-gas
    /// contribution is `Cv = Cp - R`. Open and swept vessels own no ambient
    /// gas inventory; an explicit gas portion there is a finite dose and
    /// carries sensible heat until the chemistry pass absorbs or vents it.
    pub fn heat_capacity(&self) -> f64 {
        self.heat_capacity_at(self.temperature.0)
    }

    /// The same quantity at a stated temperature, J/K.
    ///
    /// Heat capacity is not a constant, and on a bench that fires a
    /// crucible the difference is not small: calcite costs 82 J/(mol.K) to
    /// warm at room temperature and about 139 at 1500 K. Where the registry
    /// carries a curve for a species it is evaluated here; where it does
    /// not, the room-temperature constant comes back exactly as it did.
    pub fn heat_capacity_at(&self, t_k: f64) -> f64 {
        let dry = self.solvent_gone();
        let resolved: f64 = self
            .contents
            .iter()
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                // The registry figure is for the phase the species is
                // normally added as. A portion that has since frozen or
                // boiled has its own heat capacity, and spending the wrong
                // one is how a beaker chilled with 60 kJ came back at
                // −39 °C instead of −78 °C.
                let phase_molar = match residue_molar(data, portion.phase, dry) {
                    Some(estimate) => estimate,
                    None => crate::states::heat_capacity_at(data, portion.phase, t_k),
                };
                let molar = if portion.phase == Phase::Gas && self.is_sealed() {
                    (phase_molar - crate::constants::GAS_CONSTANT).max(0.0)
                } else {
                    phase_molar
                };
                Some(portion.moles.0 * molar)
            })
            .sum();
        resolved + self.flat_heat_capacity()
    }

    /// The part of the heat capacity that has no curve over temperature:
    /// unresolved matter, the wall, and what dissolved ions make of the water
    /// they are in.
    fn flat_heat_capacity(&self) -> f64 {
        crate::plastics::unresolved_heat_capacity(self)
            + self.wall_heat_capacity()
            + self.solution_heat_capacity_j_per_k
    }

    /// What the solution in here holds beyond its parts taken apart, as last
    /// settled.
    pub fn solution_heat(&self) -> crate::hmix::SolutionHeat {
        crate::hmix::SolutionHeat {
            held_j: self.excess_enthalpy_j,
            capacity_j_per_k: self.solution_heat_capacity_j_per_k,
        }
    }

    pub fn set_solution_heat(&mut self, heat: crate::hmix::SolutionHeat) {
        self.excess_enthalpy_j = heat.held_j;
        self.solution_heat_capacity_j_per_k = heat.capacity_j_per_k;
    }

    /// Count the heat the solution holds as so many joules, whatever its
    /// strength: for a solution that is about to come apart.
    pub(crate) fn fold_solution_heat(&mut self) {
        self.set_solution_heat(crate::hmix::SolutionHeat {
            held_j: self.solution_heat().at(self.temperature.0),
            capacity_j_per_k: 0.0,
        });
    }

    /// A calibrated wall stores energy even before the first addition.
    /// Legacy vessels keep the original contents-only convention.
    pub fn wall_heat_capacity(&self) -> f64 {
        if let Some(c) = self
            .calibrated_wall_j_per_k
            .filter(|c| valid_wall_capacity(*c))
        {
            c
        } else if self.contents.is_empty() && self.unresolved_materials.is_empty() {
            0.0
        } else {
            wall_heat_capacity(&self.label)
        }
    }

    /// The heat these contents absorb going from `t0` to `t1`, J - the
    /// integral of Cp over the interval, not Cp times the span.
    ///
    /// Signed: cooling returns a negative number. This is what every ledger
    /// on the bench should spend, because over a wide interval the two are
    /// different quantities. 0.1 mol of quicklime taken from 25 C to 1500 C
    /// costs 7.5 kJ on its curve and 6.2 kJ at its constant, and the 1.3 kJ
    /// between them is energy a burner delivered that the ledger never
    /// booked.
    ///
    /// A rigid sealed headspace still spends `Cv = Cp - R` on its gas, which
    /// integrates to the same subtraction of `R` times the span; the
    /// unresolved-material term is a specific heat with no curve behind it
    /// and stays a rectangle.
    pub fn energy_between(&self, t0: f64, t1: f64) -> f64 {
        self.energy_between_with(self.flat_heat_capacity(), t0, t1)
    }

    /// [`Self::energy_between`] with the flat part already worked out.
    fn energy_between_with(&self, flat: f64, t0: f64, t1: f64) -> f64 {
        let sealed = self.is_sealed();
        let dry = self.solvent_gone();
        let resolved: f64 = self
            .contents
            .iter()
            .filter_map(|portion| {
                let data = species::lookup(&portion.species)?;
                let mut molar = match residue_molar(data, portion.phase, dry) {
                    Some(estimate) => estimate * (t1 - t0),
                    None => crate::states::enthalpy_between(data, portion.phase, t0, t1),
                };
                if portion.phase == Phase::Gas && sealed {
                    molar -= crate::constants::GAS_CONSTANT * (t1 - t0);
                }
                Some(portion.moles.0 * molar)
            })
            .sum();
        resolved + flat * (t1 - t0)
    }

    /// The temperature this vessel reaches when `joules` are put into it -
    /// the inverse of `energy_between` starting from where it stands now.
    ///
    /// With a constant heat capacity this was `T + j/Cp`. With curves it has
    /// no closed form, so it is bracketed outward from that same guess and
    /// bisected. Monotone, because every heat capacity on the bench is
    /// positive. An empty vessel has nothing to warm and stays where it is.
    pub fn temperature_after(&self, joules: f64) -> f64 {
        self.temperature_after_from(self.temperature.0, joules)
    }

    /// The same inversion starting from a stated temperature rather than
    /// from where the vessel currently is.
    ///
    /// The phase routes need this: a vessel that has just spent its budget
    /// reaching a melting point is AT the threshold by construction, and
    /// what is left over has to be spent from there over the contents it
    /// has now, not over the ones it started with.
    pub fn temperature_after_from(&self, from: f64, joules: f64) -> f64 {
        self.temperature_after_from_with(self.flat_heat_capacity(), from, joules)
    }

    /// The temperature at which these contents hold `joules` more than at
    /// 25 °C, had their solution the heat capacity of `heat`.
    pub fn temperature_holding(&self, joules: f64, heat: crate::hmix::SolutionHeat) -> f64 {
        let flat =
            self.flat_heat_capacity() - self.solution_heat_capacity_j_per_k + heat.capacity_j_per_k;
        self.temperature_after_from_with(flat, Kelvin::STANDARD.0, joules)
    }

    fn temperature_after_from_with(&self, flat: f64, from: f64, joules: f64) -> f64 {
        if joules == 0.0 {
            return from;
        }
        let guess = self.heat_capacity_at(from) - self.flat_heat_capacity() + flat;
        if guess <= 0.0 {
            return from;
        }
        let mut span = (joules / guess).abs().max(1.0);
        let (mut lo, mut hi) = (from, from);
        for _ in 0..60 {
            if joules > 0.0 {
                hi = from + span;
                if self.energy_between_with(flat, from, hi) >= joules {
                    break;
                }
                lo = hi;
            } else {
                lo = (from - span).max(0.0);
                if self.energy_between_with(flat, from, lo) <= joules || lo <= 0.0 {
                    break;
                }
                hi = lo;
            }
            span *= 2.0;
        }
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            // Adjacent floats, not a chosen tolerance: see the note in
            // `solve::adiabatic_rest_temperature`.
            if mid <= lo || mid >= hi {
                return mid;
            }
            let delta = self.energy_between_with(flat, from, mid) - joules;
            if delta == 0.0 {
                return mid;
            }
            if delta > 0.0 {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        0.5 * (lo + hi)
    }

    /// Sensible energy of the contents relative to 298.15 K, J.
    ///
    /// This is enthalpy for constant-pressure and condensed portions, and
    /// internal energy for gas in a rigid sealed headspace. It integrates
    /// the heat capacity over the interval, so a crucible at 1500 C is
    /// charged what it actually cost rather than its room-temperature price
    /// times the span. The historical method name remains the public ledger
    /// API.
    pub fn enthalpy(&self) -> Joules {
        Joules(self.energy_between(Kelvin::STANDARD.0, self.temperature.0))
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

    /// The room the liquid takes with what is dissolved in it: what a
    /// measuring cylinder reads, and the litres of a mol/L.
    pub fn liquid_volume(&self) -> Liters {
        match crate::buoyancy::liquid_mass_and_volume(self) {
            Some((_, ml)) => Liters(ml / 1000.0),
            None => Liters(0.0),
        }
    }

    /// The room the liquids alone would take at the vessel's own temperature,
    /// with the shrinkage of those that dissolve in one another
    /// ([`crate::volumetrics`]). Solids, gases and dissolved species are
    /// excluded. It is what gases dissolve into: Henry's constants count per
    /// amount of water.
    pub fn solvent_volume(&self) -> Liters {
        crate::volumetrics::liquid_volume(
            self.contents
                .iter()
                .filter(|p| p.phase == Phase::Liquid)
                .filter_map(|p| species::lookup(&p.species).map(|d| (d, p.moles.0))),
            self.temperature.0,
        )
    }

    /// The same liquids measured out at 25 °C, each on its own. This adds up
    /// exactly when portions move from cell to cell, which a real volume does
    /// not, so it is what the plug-flow transport counts in.
    pub fn reference_liquid_volume(&self) -> Liters {
        crate::volumetrics::reference_volume(&self.contents)
    }

    /// How much larger the liquid is than its components at 25 °C.
    pub fn liquid_expansion(&self) -> f64 {
        let reference = self.reference_liquid_volume().0;
        if reference > 0.0 {
            self.solvent_volume().0 / reference
        } else {
            1.0
        }
    }

    pub fn is_sealed(&self) -> bool {
        matches!(self.headspace, Headspace::Sealed { .. })
    }

    /// Whether gas belongs to the vessel rather than an external reservoir.
    pub fn owns_headspace_gas(&self) -> bool {
        matches!(
            self.headspace,
            Headspace::Sealed { .. } | Headspace::PressureControlled { .. }
        )
    }

    pub fn uses_atmospheric_reservoir(&self) -> bool {
        matches!(self.headspace, Headspace::Open)
    }

    pub fn headspace_volume(&self) -> Option<Liters> {
        match self.headspace {
            Headspace::Open | Headspace::Swept { .. } => None,
            Headspace::Sealed { volume } => Some(volume),
            Headspace::PressureControlled { volume, .. } => Some(volume),
        }
    }

    pub fn gas_moles(&self) -> Moles {
        Moles(
            self.contents
                .iter()
                .filter(|portion| portion.phase == Phase::Gas)
                .map(|portion| portion.moles.0)
                .sum(),
        )
    }

    /// Ideal-gas fugacity relative to the 1 atm standard state for a gas in
    /// an owned headspace. Open and swept boundaries have no finite stored
    /// composition and therefore return `None` rather than assuming room air.
    pub fn ideal_gas_activity(&self, species_id: &SpeciesId) -> Option<f64> {
        let canonical = species_id.canonical();
        let species_id = canonical.as_ref();
        let volume_m3 = self.headspace_volume()?.0 * 1e-3;
        let moles = self
            .contents
            .iter()
            .filter(|portion| portion.phase == Phase::Gas && portion.species == *species_id)
            .map(|portion| portion.moles.0)
            .sum::<f64>();
        if !volume_m3.is_finite()
            || volume_m3 <= 0.0
            || !moles.is_finite()
            || moles <= 0.0
            || !self.temperature.0.is_finite()
            || self.temperature.0 <= 0.0
        {
            return None;
        }
        let partial_pressure_pa =
            moles * crate::constants::GAS_CONSTANT * self.temperature.0 / volume_m3;
        let activity = partial_pressure_pa / crate::constants::STANDARD_ATMOSPHERE;
        (activity.is_finite() && activity > 0.0).then_some(activity)
    }

    /// Gas molecules held in `litres` at `t_k`: the pool count less one
    /// per dimer of an associating gas (`2 NO₂ ⇌ N₂O₄`), so an ideal-gas
    /// pressure does not count a dimerised pool twice.
    pub fn gas_molecules_in(&self, t_k: f64, litres: f64) -> f64 {
        let pool = self.gas_moles().0;
        let deficit = crate::nitrogen_oxides::association_deficit(self, t_k, litres);
        if deficit == 0.0 {
            pool
        } else {
            pool - deficit
        }
    }

    /// Volume at which the owned gas exerts `pressure_pa` at `t_k`. The
    /// molecule count rises with the volume (dimers dissociate), so this
    /// bisects `V = n(V)·R·T/P` between the all-dimer and all-monomer
    /// bounds.
    fn gas_volume_at(&self, t_k: f64, pressure_pa: f64) -> Liters {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        let scale = R_LITRE_PASCAL * t_k / pressure_pa;
        // Same arithmetic as the plain ideal-gas volume, so a jar with no
        // associating gas reads bit-identically to the monomer-only law.
        let mut hi = self.gas_moles().0 * R_LITRE_PASCAL * t_k / pressure_pa;
        if !(hi > 0.0 && hi.is_finite())
            || crate::nitrogen_oxides::association_deficit(self, t_k, hi) == 0.0
        {
            return Liters(hi.max(0.0));
        }
        let f = |v: f64| self.gas_molecules_in(t_k, v) * scale - v;
        if f(hi) >= 0.0 {
            return Liters(hi.max(0.0));
        }
        let mut lo = 0.0_f64;
        for (key, _) in crate::nitrogen_oxides::ASSOCIATING_GASES {
            let pool: f64 = self
                .contents
                .iter()
                .filter(|p| p.phase == Phase::Gas && p.species.0 == *key)
                .map(|p| p.moles.0)
                .sum();
            lo += pool;
        }
        lo = (self.gas_moles().0 - 0.5 * lo).max(0.0) * scale;
        for _ in 0..100 {
            let mid = 0.5 * (lo + hi);
            if f(mid) >= 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Liters(0.5 * (lo + hi))
    }

    /// Recompute pressure from the owned gas inventory. The first model is
    /// deliberately the ideal-gas law; PHREEQC owns gas/liquid partitioning,
    /// while this method keeps pressure correct after generic operations.
    pub fn refresh_pressure(&mut self) {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        match self.headspace {
            Headspace::Open => self.pressure = Pascal::ATMOSPHERIC,
            Headspace::Sealed { volume } if volume.0 > 0.0 => {
                self.pressure = Pascal(
                    self.gas_molecules_in(self.temperature.0, volume.0)
                        * R_LITRE_PASCAL
                        * self.temperature.0
                        / volume.0,
                );
            }
            Headspace::Sealed { .. } => self.pressure = Pascal(0.0),
            Headspace::PressureControlled { pressure, .. } if pressure.0 > 0.0 => {
                let volume = self.gas_volume_at(self.temperature.0, pressure.0);
                self.headspace = Headspace::PressureControlled { pressure, volume };
                self.pressure = pressure;
            }
            Headspace::PressureControlled { .. } => self.pressure = Pascal(0.0),
            Headspace::Swept { pressure } => self.pressure = pressure,
        }
    }

    /// The pressure this vessel's present gas inventory would exert in its
    /// sealed headspace at temperature `t_k`, Pa; the current pressure for
    /// any other boundary. Gases are counted as gases even where cooling
    /// would condense them (steam), so for a sealed vessel this is an
    /// upper bound on the cooled pressure.
    pub fn sealed_pressure_at(&self, t_k: f64) -> f64 {
        const R_LITRE_PASCAL: f64 = 8_314.462_618;
        match self.headspace {
            Headspace::Sealed { volume } if volume.0 > 0.0 => {
                self.gas_molecules_in(t_k, volume.0) * R_LITRE_PASCAL * t_k / volume.0
            }
            _ => self.pressure.0,
        }
    }

    /// Put a gas product in an owned headspace. Returns `false` for reservoir
    /// and swept boundaries, whose caller should report the amount as escaped.
    pub fn retain_gas(&mut self, species: SpeciesId, moles: Moles) -> bool {
        if !self.owns_headspace_gas() {
            return false;
        }
        self.deposit(species, moles, Phase::Gas);
        self.refresh_pressure();
        true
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
