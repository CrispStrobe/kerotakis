use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

mod materials;
mod numeric;

pub use materials::{
    normalize_material_name, CultureMetabolism, ExpandedMaterialComponent, FractionRange,
    MaterialBasis, MaterialComponent, MaterialConfidence, MaterialExpansion,
    MaterialExpansionPolicy, MaterialGeometry, MaterialPhysicalForm, MaterialRecipe, MaterialRole,
    MaterialSubstitution, PieceShape,
};
pub use numeric::{
    Applicability, Dimension, Evidence, Interval, Method, NumericRecord, Uncertainty, Unit,
};

/// Version of the source-record contract, independent of future runtime-pack
/// versions.
pub const REGISTRY_SCHEMA_VERSION: u32 = 1;

/// A complete reviewable source registry.
///
/// The record families are separate arrays on purpose: identity corrections,
/// thermodynamic models, safety classifications, and visual observations have
/// different sources and review cycles. They meet only through stable species
/// identifiers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RegistryDocument {
    pub schema: u32,
    #[serde(default)]
    pub sources: Vec<SourceRecord>,
    #[serde(default)]
    pub identities: Vec<IdentityRecord>,
    #[serde(default)]
    pub compositions: Vec<CompositionRecord>,
    #[serde(default)]
    pub phase_thermodynamics: Vec<PhaseThermodynamicRecord>,
    /// The temperature dependence of the heat capacities above, where a
    /// published curve exists. A species with no record here is modelled at
    /// its 298 K constant, and the bench says so rather than extrapolating.
    #[serde(default)]
    pub heat_capacity_polynomials: Vec<HeatCapacityPolynomialRecord>,
    #[serde(default)]
    pub transport: Vec<TransportRecord>,
    #[serde(default)]
    pub optical: Vec<OpticalRecord>,
    #[serde(default)]
    pub safety: Vec<SafetyRecord>,
    #[serde(default)]
    pub microstates: Vec<MicrostateRecord>,
    #[serde(default)]
    pub model_parameters: Vec<ModelParameterRecord>,
    /// Familiar named mixtures and objects. Recipes remain distinct from
    /// canonical species identities and expand into those identities only
    /// when material is dispensed.
    #[serde(default)]
    pub material_recipes: Vec<MaterialRecipe>,
}

impl RegistryDocument {
    pub fn empty() -> Self {
        Self {
            schema: REGISTRY_SCHEMA_VERSION,
            ..Self::default()
        }
    }
}

/// Where a source may participate in the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceLane {
    /// Cleared material that may be compiled into distributed app data.
    Runtime,
    /// A build/test dependency whose raw records never enter an app pack.
    BuildOracle,
    /// A remote comparison service; only reviewed derived facts may cross it.
    ExternalOracle,
    /// Species added for a specific EXP task; eligible for the runtime pack.
    ExperimentData,
}

impl SourceLane {
    /// Whether records from this source are eligible to enter a distributed
    /// runtime pack. Licence review assigns the lane; the pack compiler does
    /// not reinterpret licence strings or copy oracle material.
    pub const fn may_enter_runtime_pack(self) -> bool {
        matches!(self, Self::Runtime | Self::ExperimentData)
    }
}

/// Bibliographic and distribution identity for one source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceRecord {
    pub id: String,
    pub citation: String,
    /// SPDX expression or a project-local `LicenseRef-*` identifier.
    pub licence: String,
    pub lane: SourceLane,
    #[serde(default)]
    pub origin: Option<String>,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub retrieved: Option<String>,
}

/// Stable names and non-numeric identifiers only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityRecord {
    pub id: String,
    pub canonical_key: String,
    pub name: String,
    #[serde(default)]
    pub identifiers: BTreeMap<String, String>,
    #[serde(default)]
    pub synonyms: Vec<String>,
    pub evidence: Evidence,
}

/// Formula, elemental makeup, and net charge.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionRecord {
    pub id: String,
    pub species_id: String,
    pub formula: String,
    pub elements: Vec<ElementAmount>,
    pub net_charge: NumericRecord,
    /// Evidence for the formula itself; elemental counts and charge retain
    /// their own numeric evidence.
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementAmount {
    pub element: String,
    /// Dimensionless stoichiometric count. Isotopologues may use a non-integer
    /// reviewed value; validation therefore requires non-negative, not integer.
    pub count: NumericRecord,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Solid,
    Liquid,
    Aqueous,
    Gas,
    Plasma,
    Supercritical,
}

/// The temperature dependence of one molar heat capacity: the published
/// polynomial rather than the single number a `MolarHeatCapacity` record
/// carries.
///
/// A constant heat capacity is an honest answer only near the temperature it
/// was measured at. Calcite is about 82 J/(mol.K) on a bench and about 130
/// in a kiln; a burner billed at the first while driving a crucible to the
/// second hands the charge more energy than its own ledger books, and the
/// gap is not small. This record closes that, and it is kept BESIDE the
/// constant rather than replacing it: the constant stays the 298 K value and
/// stays the fallback, so a species with no curve is modelled exactly as it
/// was and the difference between "we have a curve" and "we do not" is
/// visible in the data rather than hidden in an extrapolation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeatCapacityPolynomialRecord {
    pub id: String,
    pub species_id: String,
    /// Which phase of the species the curve describes. Ice, liquid water and
    /// steam are three records, not one.
    pub phase: Phase,
    pub form: HeatCapacityForm,
    pub unit: Unit,
    /// Contiguous intervals in ascending temperature order. Real tabulations
    /// are piecewise, and a polynomial evaluated outside its own interval is
    /// not an approximation but a different number entirely.
    pub intervals: Vec<HeatCapacityInterval>,
    /// What the curve does NOT claim.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boundary: Option<String>,
    pub evidence: Evidence,
}

/// Which published polynomial a set of coefficients belongs to.
///
/// Both forms are kept rather than one being converted into the other,
/// because a conversion that is not exact is a new number and would need its
/// own provenance. Shomate's basis is in fact a strict subset of NASA-9's, so
/// a Shomate row could be rewritten exactly; a NASA-9 row generally could
/// NOT, because its `a2/T` and `a7*T^4` terms have no Shomate counterpart and
/// dropping them would be a refit rather than a transcription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeatCapacityForm {
    /// `Cp/R = a1/T^2 + a2/T + a3 + a4*T + a5*T^2 + a6*T^3 + a7*T^4`, T in
    /// kelvin (NASA TP-2002-211556). Seven coefficients, a1 first.
    Nasa9,
    /// `Cp = A + B*t + C*t^2 + D*t^3 + E/t^2` with `t = T/1000`, directly in
    /// J/(mol.K) (NIST WebBook). Five coefficients, A first.
    Shomate,
}

impl HeatCapacityForm {
    /// How many coefficients one interval of this form must carry.
    pub fn coefficient_count(self) -> usize {
        match self {
            Self::Nasa9 => 7,
            Self::Shomate => 5,
        }
    }
}

/// One temperature interval of a heat-capacity curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeatCapacityInterval {
    pub t_min_k: f64,
    pub t_max_k: f64,
    pub coefficients: Vec<f64>,
    /// The literature line the source file prints against this interval,
    /// verbatim, so a reader lands on the table rather than on the envelope
    /// the table was shipped in.
    pub reference: String,
}

/// A single phase-specific thermodynamic fact. One property per record keeps
/// its conditions, uncertainty, source, and method indivisible.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseThermodynamicRecord {
    pub id: String,
    pub species_id: String,
    pub phase: Phase,
    pub property: PhaseProperty,
    pub quantity: NumericRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhaseProperty {
    MolarMass,
    MassDensity,
    MolarHeatCapacity,
    StandardEnthalpyOfFormation,
    StandardGibbsEnergyOfFormation,
    StandardMolarEntropy,
    MeltingTemperature,
    BoilingTemperature,
    VapourPressure,
    EnthalpyOfFusion,
    EnthalpyOfVaporisation,
    EnthalpyOfDissolution,
    Other(String),
}

impl PhaseProperty {
    /// The three constant fields consumed by runtime species construction.
    /// Other thermodynamic records retain their own signed-value semantics.
    pub fn runtime_scalar_property(&self) -> Option<crate::RuntimeScalarProperty> {
        use crate::RuntimeScalarProperty;
        match self {
            Self::MolarMass => Some(RuntimeScalarProperty::MolarMass),
            Self::MassDensity => Some(RuntimeScalarProperty::MassDensity),
            Self::MolarHeatCapacity => Some(RuntimeScalarProperty::MolarHeatCapacity),
            _ => None,
        }
    }

    pub fn expected_dimension(&self) -> Option<Dimension> {
        use Dimension::*;
        match self {
            Self::MolarMass => Some(MolarMass),
            Self::MassDensity => Some(MassDensity),
            Self::MolarHeatCapacity => Some(MolarHeatCapacity),
            Self::StandardEnthalpyOfFormation
            | Self::StandardGibbsEnergyOfFormation
            | Self::EnthalpyOfFusion
            | Self::EnthalpyOfVaporisation
            | Self::EnthalpyOfDissolution => Some(MolarEnergy),
            Self::StandardMolarEntropy => Some(MolarEntropy),
            Self::MeltingTemperature | Self::BoilingTemperature => Some(Temperature),
            Self::VapourPressure => Some(Pressure),
            Self::Other(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TransportRecord {
    pub id: String,
    pub species_id: String,
    pub phase: Phase,
    pub property: TransportProperty,
    pub quantity: NumericRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportProperty {
    Diffusivity,
    DynamicViscosity,
    ThermalConductivity,
    SurfaceTension,
    ElectricalConductivity,
    Other(String),
}

impl TransportProperty {
    pub fn expected_dimension(&self) -> Option<Dimension> {
        use Dimension::*;
        match self {
            Self::Diffusivity => Some(Diffusivity),
            Self::DynamicViscosity => Some(DynamicViscosity),
            Self::ThermalConductivity => Some(ThermalConductivity),
            Self::SurfaceTension => Some(SurfaceTension),
            Self::ElectricalConductivity => Some(ElectricalConductivity),
            Self::Other(_) => None,
        }
    }
}

/// Human-visible properties and, where available, quantitative spectra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpticalRecord {
    pub id: String,
    pub species_id: String,
    pub phase: Phase,
    #[serde(default)]
    pub appearance: Option<String>,
    /// Characteristic atomic-emission observation, kept distinct from the
    /// material's reflective or transmitted colour.
    #[serde(default)]
    pub flame_colour: Option<String>,
    /// `#RRGGBB`; encoded as text so an RGB triplet cannot become untraced
    /// scientific numeric data.
    #[serde(default)]
    pub reflective_srgb: Option<String>,
    #[serde(default)]
    pub spectrum: Vec<SpectralSample>,
    /// Evidence for qualitative appearance and encoded sRGB. Quantitative
    /// spectrum points carry their own evidence.
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectralSample {
    pub wavelength: NumericRecord,
    pub molar_absorptivity: NumericRecord,
}

/// Qualitative classifications plus quantitative safety limits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetyRecord {
    pub id: String,
    pub species_id: String,
    #[serde(default)]
    pub classifications: Vec<String>,
    #[serde(default)]
    pub statements: Vec<String>,
    #[serde(default)]
    pub limits: Vec<SafetyLimit>,
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SafetyLimit {
    pub kind: SafetyLimitKind,
    pub quantity: NumericRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SafetyLimitKind {
    ExposureConcentration,
    AcuteDose,
    FlashTemperature,
    AutoignitionTemperature,
    LowerExplosiveFraction,
    UpperExplosiveFraction,
    Other(String),
}

impl SafetyLimitKind {
    pub fn expected_dimension(&self) -> Option<Dimension> {
        use Dimension::*;
        match self {
            Self::ExposureConcentration => Some(MassConcentration),
            Self::AcuteDose => Some(MassPerMass),
            Self::FlashTemperature | Self::AutoignitionTemperature => Some(Temperature),
            Self::LowerExplosiveFraction | Self::UpperExplosiveFraction => Some(Dimensionless),
            Self::Other(_) => None,
        }
    }
}

/// Protonation, tautomeric, spin, oxidation, or conformational state that a
/// resolver may distinguish without pretending it is a separate identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MicrostateRecord {
    pub id: String,
    pub species_id: String,
    pub label: String,
    pub kind: MicrostateKind,
    pub formal_charge: NumericRecord,
    #[serde(default)]
    pub relative_energy: Option<NumericRecord>,
    #[serde(default)]
    pub equilibrium_fraction: Option<NumericRecord>,
    /// Evidence for the existence and classification of the microstate;
    /// numeric fields remain independently sourced.
    pub evidence: Evidence,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MicrostateKind {
    Protonation,
    Tautomer,
    Oxidation,
    Spin,
    Conformer,
    Other(String),
}

/// A model-specific number that is not an intrinsic species property.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelParameterRecord {
    pub id: String,
    pub subject: ModelSubject,
    pub model: String,
    pub parameter: String,
    pub quantity: NumericRecord,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum ModelSubject {
    Species(String),
    Reaction(String),
    Apparatus(String),
    Material(String),
}
