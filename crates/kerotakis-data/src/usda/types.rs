//! Pinned USDA FoodData Central snapshot, composition, and reconciliation types.

use super::*;

// ── the pinned snapshot ─────────────────────────────────────────────────────

/// One Foundation Foods record, in the projection `tools/fetch-usda-snapshot.py`
/// pins. Unknown fields are ignored rather than refused so that an upstream
/// addition shows up as a refresh diff instead of a parse failure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodRecord {
    #[serde(rename = "fdcId")]
    pub fdc_id: u64,
    pub description: String,
    #[serde(rename = "dataType")]
    pub data_type: String,
    #[serde(rename = "foodClass", default)]
    pub food_class: Option<String>,
    #[serde(rename = "publicationDate", default)]
    pub publication_date: Option<String>,
    #[serde(rename = "ndbNumber", default)]
    pub ndb_number: Option<Value>,
    #[serde(default)]
    pub footnote: Option<String>,
    #[serde(rename = "foodCategory", default)]
    pub food_category: Option<FoodCategory>,
    #[serde(rename = "foodNutrients", default)]
    pub food_nutrients: Vec<FoodNutrient>,
    #[serde(rename = "inputFoods", default)]
    pub input_foods: Vec<InputFood>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodCategory {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputFood {
    #[serde(rename = "foodDescription", default)]
    pub food_description: Option<String>,
    #[serde(rename = "inputFdcId", default)]
    pub input_fdc_id: Option<u64>,
    #[serde(rename = "inputDataType", default)]
    pub input_data_type: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodNutrient {
    pub nutrient: NutrientMeta,
    #[serde(default)]
    pub amount: Option<f64>,
    #[serde(rename = "dataPoints", default)]
    pub data_points: Option<u64>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
    #[serde(default)]
    pub median: Option<f64>,
    #[serde(default)]
    pub derivation: Option<Derivation>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NutrientMeta {
    pub id: u32,
    #[serde(default)]
    pub number: Option<String>,
    pub name: String,
    #[serde(rename = "unitName")]
    pub unit_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Derivation {
    #[serde(default)]
    pub code: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Parse a pinned snapshot. The caller verifies the
/// [`SnapshotManifest`](crate::SnapshotManifest) first; this refuses
/// anything that is not a Foundation Foods record so a mixed snapshot cannot
/// slip a Branded formulation into a candidate.
pub fn parse_snapshot(raw: &[u8]) -> Result<Vec<FoodRecord>, UsdaError> {
    let records: Vec<FoodRecord> =
        serde_json::from_slice(raw).map_err(|error| UsdaError::Malformed(error.to_string()))?;
    if records.is_empty() {
        return Err(UsdaError::EmptySnapshot);
    }
    let mut seen = BTreeSet::new();
    for record in &records {
        if record.data_type != ACCEPTED_DATA_TYPE {
            return Err(UsdaError::NotFoundationFood {
                fdc_id: record.fdc_id,
                data_type: record.data_type.clone(),
            });
        }
        if !seen.insert(record.fdc_id) {
            return Err(UsdaError::DuplicateRecord {
                fdc_id: record.fdc_id,
            });
        }
    }
    Ok(records)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsdaError {
    Malformed(String),
    EmptySnapshot,
    NotFoundationFood { fdc_id: u64, data_type: String },
    DuplicateRecord { fdc_id: u64 },
}

impl std::fmt::Display for UsdaError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(detail) => write!(formatter, "malformed USDA snapshot: {detail}"),
            Self::EmptySnapshot => write!(formatter, "USDA snapshot contains no records"),
            Self::NotFoundationFood { fdc_id, data_type } => write!(
                formatter,
                "record {fdc_id} is dataType {data_type}, not {ACCEPTED_DATA_TYPE}"
            ),
            Self::DuplicateRecord { fdc_id } => {
                write!(formatter, "record {fdc_id} appears twice in the snapshot")
            }
        }
    }
}

impl std::error::Error for UsdaError {}

// ── the reviewed nutrient map ───────────────────────────────────────────────

/// The named aggregates that stand in for populations no model resolves.
pub const AGGREGATE_PROTEIN: &str = "protein";
pub const AGGREGATE_FAT: &str = "fat";
pub const AGGREGATE_ASH: &str = "ash";
pub const AGGREGATE_FIBRE: &str = "dietary_fibre";
pub const AGGREGATE_OTHER_CARBOHYDRATE: &str = "other_carbohydrate";

// ── the mapped composition ──────────────────────────────────────────────────

/// What one component of a food is, in registry terms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "disposition", rename_all = "snake_case")]
pub enum ComponentDisposition {
    /// The adapter proposes this registry species id. Proposing is not
    /// promoting: whether the species exists is [`registry_gaps`]'s question.
    Species { species_id: String },
    /// Named, conserved, and explicitly not a molecule.
    NamedUnresolved { reason: UnresolvedReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnresolvedReason {
    /// USDA measured a population, not a compound: protein, fat, ash, fibre,
    /// and the carbohydrate no individual determination accounts for.
    AggregatePopulation,
    /// USDA named one compound, and Kerotakis has no species for it. The mass
    /// keeps that compound's name so a later review can resolve it.
    NoRegistrySpecies,
}

/// One line of a food's mass ledger, in grams per [`BASIS_GRAMS`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Component {
    pub label: String,
    #[serde(flatten)]
    pub disposition: ComponentDisposition,
    pub grams_per_basis: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_nutrient_id: Option<u32>,
    pub source_field: String,
    /// USDA's derivation code (`A` analytical, `AS` summed, `NC` calculated),
    /// or `adapter:residual` for the carbohydrate the adapter itself derives.
    pub derivation: String,
    /// Half the record's own `min..max` range, where it reports one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread_grams: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_points: Option<u64>,
}

impl Component {
    pub fn is_resolved(&self) -> bool {
        matches!(self.disposition, ComponentDisposition::Species { .. })
    }

    pub fn species_id(&self) -> Option<&str> {
        match &self.disposition {
            ComponentDisposition::Species { species_id } => Some(species_id.as_str()),
            ComponentDisposition::NamedUnresolved { .. } => None,
        }
    }
}

/// A mineral element inside `ash`. Never a species: see the module docs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MineralElement {
    pub element: String,
    pub grams_per_basis: f64,
    pub source_nutrient_id: u32,
    pub source_field: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub spread_grams: Option<f64>,
}

/// A nutrient the adapter did not read, and why. Every one is reported: an
/// importer that silently drops fields cannot be audited.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum NutrientRejection {
    /// A grouping row (`Proximates`, `Minerals`) that carries no amount.
    CategoryHeader { nutrient_id: u32, name: String },
    /// The determination is not a mass, so it cannot be part of a composition.
    /// The upstream spelling is preserved rather than guessed at.
    UnitIsNotAMass {
        nutrient_id: u32,
        name: String,
        unit: String,
    },
    /// The amount is absent, negative, or not finite.
    UnusableAmount {
        nutrient_id: u32,
        name: String,
        detail: String,
    },
    /// USDA reports the total mass of an element, never the salt or ion it was
    /// in. The element inventory is reported inside `ash` instead.
    ElementalTotalNotSpeciated {
        nutrient_id: u32,
        element: String,
        grams_per_basis: f64,
    },
    /// A total that restates something already in the ledger.
    DuplicateTotal {
        nutrient_id: u32,
        name: String,
        detail: String,
    },
    /// A mass with no reviewed component: individual fatty acids inside `fat`,
    /// amino acids inside `protein`, vitamins and sterols inside
    /// `other_carbohydrate`. Their mass is already carried by the aggregate
    /// that contains them, so reading them separately would double-count.
    NoReviewedComponent {
        nutrient_id: u32,
        name: String,
        unit: String,
        amount: f64,
    },
}

/// How the record closes its own mass balance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CarbohydrateClosure {
    /// `Carbohydrate, by difference` — upstream's own closure term, defined as
    /// 100 g minus water, protein, fat, ash and alcohol. A ledger built on it
    /// closes by construction; the reconciliation says so rather than claiming
    /// an independent check.
    ByDifference,
    /// `Carbohydrate, by summation` — an independent determination, so the
    /// ledger's closure is a real check.
    BySummation,
    /// No carbohydrate determination at all.
    Absent,
}

/// Why a food cannot be shipped as a candidate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "conflict", rename_all = "snake_case")]
pub enum ReconciliationConflict {
    /// The record does not state one of the five proximates. Absent is not
    /// zero: assuming it were would invent the missing mass.
    MissingProximate { missing: Vec<String> },
    /// The individually determined sugars, starch, fibre and organic acids add
    /// up to more carbohydrate than the record declares, by more than the
    /// record's own spread allows.
    CarbohydrateOverSubscribed {
        carbohydrate_grams: f64,
        subscribed_grams: f64,
        excess_grams: f64,
        tolerance_grams: f64,
    },
    /// The mineral elements outweigh the ash that is supposed to contain them.
    MineralsExceedAsh {
        mineral_grams: f64,
        ash_grams: f64,
        tolerance_grams: f64,
    },
    /// The ledger does not add up to the declared basis within the record's
    /// own stated uncertainty.
    ResidualOutsideUncertainty {
        residual_grams: f64,
        tolerance_grams: f64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reconciliation {
    pub basis_grams: f64,
    pub resolved_grams: f64,
    pub named_unresolved_grams: f64,
    pub total_grams: f64,
    /// `basis_grams - total_grams`. Positive means the ledger is short.
    pub residual_grams: f64,
    /// The sum of the record's own half-ranges, floored at
    /// [`MIN_TOLERANCE_GRAMS`].
    pub tolerance_grams: f64,
    pub closure: CarbohydrateClosure,
    /// The carbohydrate determinations over-subscribed the total, but by less
    /// than the record's own spread. The remainder was clamped to zero rather
    /// than carried negative.
    pub oversubscribed_within_uncertainty: bool,
    pub conflicts: Vec<ReconciliationConflict>,
}

impl Reconciliation {
    /// Whether this food may become a candidate at all.
    pub fn reconciles(&self) -> bool {
        self.conflicts.is_empty()
    }
}

/// One food, mapped.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodComposition {
    pub fdc_id: u64,
    pub description: String,
    pub data_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub food_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ndb_number: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub footnote: Option<String>,
    pub basis: String,
    pub basis_grams: f64,
    /// Whether the record determined any sugar individually. A `false` here is
    /// why a starchy or floury food keeps all of its carbohydrate unresolved.
    pub sugars_reported_individually: bool,
    pub components: Vec<Component>,
    pub mineral_elements: Vec<MineralElement>,
    pub sample_input_foods: Vec<String>,
    pub rejections: Vec<NutrientRejection>,
    pub reconciliation: Reconciliation,
}

impl FoodComposition {
    pub fn component(&self, label: &str) -> Option<&Component> {
        self.components
            .iter()
            .find(|component| component.label == label)
    }

    pub fn external_record_id(&self) -> String {
        self.fdc_id.to_string()
    }
}
