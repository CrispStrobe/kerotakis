//! USDA quarantine candidate emission, promotion policy, and canonical ledger reports.

use super::*;

// ── quarantine candidates ───────────────────────────────────────────────────

/// Field-name prefixes, so a policy and a reviewer agree on what a field is.
pub const FIELD_COMPONENT: &str = "component.";
pub const FIELD_UNRESOLVED: &str = "unresolved.";
pub const FIELD_MINERAL: &str = "mineral_element.";
pub const FIELD_SPREAD: &str = "spread.";

/// The metadata fields a promotion policy allowlists.
pub(super) const PROMOTABLE_METADATA: &[&str] =
    &["description", "basis", "food_category", "publication_date"];

/// The metadata fields a candidate carries but no policy admits: they describe
/// the *import*, not the material.
pub(super) const IMPORT_ONLY_METADATA: &[&str] = &[
    "data_type",
    "food_class",
    "ndb_number",
    "sample_input_foods",
];

pub(super) fn number(value: f64) -> Value {
    Number::from_f64(value).map_or(Value::Null, Value::Number)
}

pub(super) fn quantity(value: f64, source_field: &str) -> CandidateField {
    CandidateField::new(number(value), source_field, LICENCE).with_unit(BASIS_UNIT)
}

/// Turn reconciled compositions into quarantine candidates.
///
/// A food that does not reconcile is **not** here: it is in [`conflicts`]. A
/// composition whose own numbers do not add up is a report for a reviewer, not
/// a candidate for a pack.
pub fn candidates(compositions: &[FoodComposition]) -> Vec<QuarantinedCandidate> {
    compositions
        .iter()
        .filter(|composition| composition.reconciliation.reconciles())
        .map(candidate)
        .collect()
}

/// Every food whose ledger a reviewer must look at instead.
pub fn conflicts(compositions: &[FoodComposition]) -> Vec<&FoodComposition> {
    compositions
        .iter()
        .filter(|composition| !composition.reconciliation.reconciles())
        .collect()
}

pub(super) fn candidate(composition: &FoodComposition) -> QuarantinedCandidate {
    let record_id = format!("{SOURCE_ID}:{}", composition.fdc_id);
    let mut fields: BTreeMap<String, CandidateField> = BTreeMap::new();

    let text = |value: &str, source: &str| {
        CandidateField::new(Value::String(value.to_owned()), source, LICENCE)
    };

    fields.insert(
        "description".to_owned(),
        text(
            &composition.description,
            &format!("foods[fdcId={}].description", composition.fdc_id),
        ),
    );
    fields.insert(
        "basis".to_owned(),
        // The basis is Foundation Foods' own convention, not a measured
        // quantity, so it stays a phrase rather than a bare mass.
        text(
            &composition.basis,
            "FoodData Central: Foundation Foods amounts are per 100 g edible portion",
        ),
    );
    fields.insert(
        "data_type".to_owned(),
        text(
            &composition.data_type,
            &format!("foods[fdcId={}].dataType", composition.fdc_id),
        ),
    );
    if let Some(category) = &composition.food_category {
        fields.insert(
            "food_category".to_owned(),
            text(
                category,
                &format!(
                    "foods[fdcId={}].foodCategory.description",
                    composition.fdc_id
                ),
            ),
        );
    }
    if let Some(published) = &composition.publication_date {
        fields.insert(
            "publication_date".to_owned(),
            text(
                published,
                &format!("foods[fdcId={}].publicationDate", composition.fdc_id),
            ),
        );
    }
    if let Some(ndb) = &composition.ndb_number {
        fields.insert(
            "ndb_number".to_owned(),
            text(
                ndb,
                &format!("foods[fdcId={}].ndbNumber", composition.fdc_id),
            ),
        );
    }
    if !composition.sample_input_foods.is_empty() {
        fields.insert(
            "sample_input_foods".to_owned(),
            CandidateField::new(
                Value::Array(
                    composition
                        .sample_input_foods
                        .iter()
                        .map(|input| Value::String(input.clone()))
                        .collect(),
                ),
                format!(
                    "foods[fdcId={}].inputFoods[].foodDescription",
                    composition.fdc_id
                ),
                LICENCE,
            ),
        );
    }

    for component in &composition.components {
        let prefix = if component.is_resolved() {
            FIELD_COMPONENT
        } else {
            FIELD_UNRESOLVED
        };
        fields.insert(
            format!("{prefix}{}", component.label),
            quantity(component.grams_per_basis, &component.source_field),
        );
        if let Some(spread) = component.spread_grams {
            fields.insert(
                format!("{FIELD_SPREAD}{}", component.label),
                quantity(
                    spread,
                    &component.source_field.replace(".amount", ".(max-min)/2"),
                ),
            );
        }
    }

    for mineral in &composition.mineral_elements {
        fields.insert(
            format!("{FIELD_MINERAL}{}", mineral.element),
            quantity(mineral.grams_per_basis, &mineral.source_field),
        );
    }

    QuarantinedCandidate {
        adapter_id: ADAPTER_ID.to_owned(),
        source_record_id: record_id,
        external_record_id: composition.external_record_id(),
        // A food is not a chemical identity, so there is no InChIKey to join
        // on. The legacy NDB number is the one stable key two Foundation
        // records could collide on, and a collision is worth reporting.
        identity_key: composition
            .ndb_number
            .as_ref()
            .map(|ndb| format!("usda-ndb:{ndb}")),
        fields,
    }
}

/// The reviewed promotion allowlist for this adapter.
///
/// Composition, its uncertainty and the material's own description may be
/// promoted; import bookkeeping may not. Building it from the candidate set
/// is what keeps it exact — a policy naming a field no record carries, or a
/// record carrying a field no policy names, is precisely what
/// [`crate::lint_promotion`] and `review_candidates` are for.
pub fn promotion_policy(candidates: &[QuarantinedCandidate]) -> PromotionPolicy {
    let mut fields: BTreeMap<String, RuntimeFieldPolicy> = BTreeMap::new();
    let licences = [LICENCE];

    for candidate in candidates {
        for name in candidate.fields.keys() {
            if IMPORT_ONLY_METADATA.contains(&name.as_str()) {
                continue;
            }
            if PROMOTABLE_METADATA.contains(&name.as_str()) {
                fields.entry(name.clone()).or_insert_with(|| {
                    RuntimeFieldPolicy::new(format!("material.{name}"), licences)
                });
                continue;
            }
            for (prefix, target) in [
                (FIELD_COMPONENT, "material.component."),
                (FIELD_UNRESOLVED, "material.unresolved."),
                (FIELD_MINERAL, "material.mineral_element."),
                (FIELD_SPREAD, "material.spread."),
            ] {
                if let Some(rest) = name.strip_prefix(prefix) {
                    fields.entry(name.clone()).or_insert_with(|| {
                        RuntimeFieldPolicy::new(format!("{target}{rest}"), licences)
                            .with_dimension(Dimension::MassPerMass)
                    });
                    break;
                }
            }
        }
    }

    PromotionPolicy { fields }
}

/// The eligible-field lists a promotion dry run submits.
///
/// *Proposed*, not signed off: this is what the adapter would ask a reviewer
/// to approve — composition, its uncertainty, the mineral inventory, and the
/// material's own description. Import bookkeeping is not proposed at all, and
/// nothing here promotes anything.
pub fn proposed_eligible_fields(candidates: &[QuarantinedCandidate]) -> Vec<EligibleFieldList> {
    let policy = promotion_policy(candidates);
    candidates
        .iter()
        .map(|candidate| EligibleFieldList {
            adapter_id: candidate.adapter_id.clone(),
            external_record_id: candidate.external_record_id.clone(),
            fields: candidate
                .fields
                .keys()
                .filter(|field| policy.fields.contains_key(field.as_str()))
                .cloned()
                .collect(),
        })
        .collect()
}

// ── the import report ───────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FoodLedgerRow {
    pub fdc_id: u64,
    pub description: String,
    pub resolved_grams: f64,
    pub named_unresolved_grams: f64,
    pub total_grams: f64,
    pub residual_grams: f64,
    pub tolerance_grams: f64,
    pub closure: CarbohydrateClosure,
    pub sugars_reported_individually: bool,
    pub resolved_species: Vec<String>,
    pub named_unresolved: Vec<String>,
    pub conflicts: Vec<ReconciliationConflict>,
}

/// The deterministic artifact a reviewer reads: one row per food, and every
/// rejection class with its count.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImportReport {
    pub schema: u32,
    pub adapter_id: String,
    pub source_id: String,
    pub licence: String,
    pub basis: String,
    pub food_count: usize,
    pub candidate_count: usize,
    pub conflict_count: usize,
    pub ledger: Vec<FoodLedgerRow>,
    pub rejection_counts: BTreeMap<String, usize>,
}

/// The deterministic ledger artifact.
///
/// It deliberately says nothing about the registry: it is a function of the
/// pinned snapshot alone, so it can be checked in and byte-compared without
/// breaking every time a species lands on another branch. The registry side
/// of the story is [`registry_gaps`], which is written beside it and is
/// expected to move.
pub fn import_report(compositions: &[FoodComposition]) -> ImportReport {
    let mut rejection_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut ledger = Vec::new();
    for composition in compositions {
        for rejection in &composition.rejections {
            *rejection_counts
                .entry(rejection_class(rejection).to_owned())
                .or_default() += 1;
        }
        ledger.push(FoodLedgerRow {
            fdc_id: composition.fdc_id,
            description: composition.description.clone(),
            resolved_grams: composition.reconciliation.resolved_grams,
            named_unresolved_grams: composition.reconciliation.named_unresolved_grams,
            total_grams: composition.reconciliation.total_grams,
            residual_grams: composition.reconciliation.residual_grams,
            tolerance_grams: composition.reconciliation.tolerance_grams,
            closure: composition.reconciliation.closure,
            sugars_reported_individually: composition.sugars_reported_individually,
            resolved_species: composition
                .components
                .iter()
                .filter_map(|component| component.species_id().map(str::to_owned))
                .collect(),
            named_unresolved: composition
                .components
                .iter()
                .filter(|component| !component.is_resolved())
                .map(|component| component.label.clone())
                .collect(),
            conflicts: composition.reconciliation.conflicts.clone(),
        });
    }

    ImportReport {
        schema: ADAPTER_SCHEMA_VERSION,
        adapter_id: ADAPTER_ID.to_owned(),
        source_id: SOURCE_ID.to_owned(),
        licence: LICENCE.to_owned(),
        basis: format!("{BASIS_GRAMS:.0} g edible portion"),
        food_count: compositions.len(),
        candidate_count: compositions
            .iter()
            .filter(|composition| composition.reconciliation.reconciles())
            .count(),
        conflict_count: compositions
            .iter()
            .filter(|composition| !composition.reconciliation.reconciles())
            .count(),
        ledger,
        rejection_counts,
    }
}

pub(super) fn rejection_class(rejection: &NutrientRejection) -> &'static str {
    match rejection {
        NutrientRejection::CategoryHeader { .. } => "category_header",
        NutrientRejection::UnitIsNotAMass { .. } => "unit_is_not_a_mass",
        NutrientRejection::UnusableAmount { .. } => "unusable_amount",
        NutrientRejection::ElementalTotalNotSpeciated { .. } => "elemental_total_not_speciated",
        NutrientRejection::DuplicateTotal { .. } => "duplicate_total",
        NutrientRejection::NoReviewedComponent { .. } => "no_reviewed_component",
    }
}

/// Stable bytes for a checked-in report artifact.
pub fn canonical_report_bytes<T: Serialize>(report: &T) -> Result<Vec<u8>, serde_json::Error> {
    let mut bytes = serde_json::to_vec_pretty(report)?;
    bytes.push(b'\n');
    Ok(bytes)
}
