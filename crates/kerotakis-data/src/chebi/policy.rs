//! Quarantined candidate construction, promotion policy, and role firewall
//! linting for the ChEBI adapter.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapter::{
    CandidateField, PromotionPolicy, QuarantinedCandidate, RuntimeFieldPolicy, SnapshotManifest,
};
use crate::provenance::{
    lint_promotion, EligibleFieldList, PromotionLintInput, ProvenanceLintReport,
};
use crate::schema::Dimension;

use super::{
    conflict_report, normalize_chebi_label, relationship_report, ChebiConflict, ChebiEntity,
    ChebiRelationshipReport, ChebiSnapshot, ALIAS_NAME_TYPES, CHEBI_ADAPTER_ID, CHEBI_LICENCE,
    REVIEWED_STATUSES,
};

// ---------------------------------------------------------------------------
// Candidates
// ---------------------------------------------------------------------------

/// Candidate field names this adapter emits.
pub mod fields {
    pub const CHEBI_ID: &str = "chebi_id";
    pub const CANONICAL_NAME: &str = "canonical_name";
    pub const DEFINITION: &str = "definition";
    pub const SYNONYMS: &str = "synonyms";
    pub const FORMULA: &str = "formula";
    pub const CHARGE: &str = "charge";
    pub const AVERAGE_MASS: &str = "average_mass";
    pub const STANDARD_INCHI: &str = "standard_inchi";
    pub const STANDARD_INCHI_KEY: &str = "standard_inchi_key";
    /// Ontology-derived. Firewalled — see [`super::lint_role_firewall`].
    pub const SEARCH_TAGS_FROM_ROLES: &str = "search_tags_from_roles";
    /// Ontology-derived. Firewalled.
    pub const SEARCH_TAGS_FROM_PARENTS: &str = "search_tags_from_parents";
    pub const ATTRIBUTION: &str = "attribution";
}

/// The candidate fields derived from ChEBI's ontology graph.
///
/// Membership here is what [`lint_role_firewall`] gates. Adding a field to this
/// list without giving it a tag target is a refusal, by design.
pub const ONTOLOGY_DERIVED_FIELDS: &[&str] = &[
    fields::SEARCH_TAGS_FROM_ROLES,
    fields::SEARCH_TAGS_FROM_PARENTS,
];

/// The only runtime targets an ontology-derived field may reach.
pub const ALLOWED_ONTOLOGY_TARGETS: &[&str] = &["search_tags", "class_tags"];

/// Turn a verified snapshot into quarantined candidates.
///
/// One candidate per reviewed entity, in pinned-release order. Unreviewed
/// entities are dropped rather than marked, because a candidate is an offer to
/// promote and an unreviewed ChEBI deposit is not one.
///
/// The `identity_key` is the *full* Standard InChIKey. Entities without one —
/// ontology classes such as `D-glucose` — get `None` rather than a fabricated
/// key; [`conflict_report`] records each of them.
#[must_use]
pub fn chebi_candidates(snapshot: &ChebiSnapshot) -> Vec<QuarantinedCandidate> {
    let attribution = snapshot.attribution.clone();
    snapshot
        .reviewed()
        .map(|entity| candidate_for(snapshot, entity, &attribution))
        .collect()
}

fn candidate_for(
    snapshot: &ChebiSnapshot,
    entity: &ChebiEntity,
    attribution: &str,
) -> QuarantinedCandidate {
    let accession = &entity.chebi_accession;
    // Source paths are keyed by accession, not by array index: a later release
    // reorders entities, and a provenance path that drifts is worse than none.
    let path = |leaf: &str| format!("entities[{accession}].{leaf}");

    // (candidate field, source leaf, value, source unit spelling).
    let mut entries: Vec<(&str, &str, Value, Option<&str>)> = vec![
        (
            fields::CHEBI_ID,
            "chebi_accession",
            Value::String(accession.clone()),
            None,
        ),
        (
            fields::CANONICAL_NAME,
            "name",
            Value::String(normalize_chebi_label(&entity.name)),
            None,
        ),
    ];
    if let Some(definition) = entity.definition.as_deref() {
        entries.push((
            fields::DEFINITION,
            "definition",
            Value::String(normalize_chebi_label(definition)),
            None,
        ));
    }

    let synonyms: Vec<Value> = entity
        .synonyms
        .iter()
        .filter(|synonym| {
            ALIAS_NAME_TYPES.contains(&synonym.name_type.as_str())
                && REVIEWED_STATUSES.contains(&synonym.status.as_str())
        })
        .map(|synonym| {
            json!({
                "name": normalize_chebi_label(&synonym.name),
                "name_type": synonym.name_type,
                "language": synonym.language,
            })
        })
        .collect();
    if !synonyms.is_empty() {
        entries.push((fields::SYNONYMS, "synonyms", Value::Array(synonyms), None));
    }

    if let Some(formula) = entity.formula.as_deref() {
        entries.push((
            fields::FORMULA,
            "formula",
            Value::String(formula.to_owned()),
            None,
        ));
    }
    if let Some(charge) = entity.charge {
        entries.push((fields::CHARGE, "charge", Value::from(charge), None));
    }
    if let Some(mass) = entity.mass {
        // ChEBI states average molecular mass in daltons; the unit spelling is
        // recorded verbatim and normalized at review, never rewritten here.
        entries.push((fields::AVERAGE_MASS, "mass", Value::from(mass), Some("Da")));
    }
    if let Some(inchi) = entity.standard_inchi.as_deref() {
        entries.push((
            fields::STANDARD_INCHI,
            "standard_inchi",
            Value::String(inchi.to_owned()),
            None,
        ));
    }
    if let Some(key) = entity.standard_inchi_key.as_deref() {
        entries.push((
            fields::STANDARD_INCHI_KEY,
            "standard_inchi_key",
            Value::String(key.to_owned()),
            None,
        ));
    }

    let roles = ontology_tags(entity, "has_role");
    if !roles.is_empty() {
        entries.push((
            fields::SEARCH_TAGS_FROM_ROLES,
            "relations[has_role]",
            Value::Array(roles),
            None,
        ));
    }
    let parents = ontology_tags(entity, "is_a");
    if !parents.is_empty() {
        entries.push((
            fields::SEARCH_TAGS_FROM_PARENTS,
            "relations[is_a]",
            Value::Array(parents),
            None,
        ));
    }

    // CC BY obliges attribution on every distributed record, so it travels as
    // an ordinary promotable field rather than as build-script trivia.
    entries.push((
        fields::ATTRIBUTION,
        "attribution",
        Value::String(attribution.to_owned()),
        None,
    ));

    let fields = entries
        .into_iter()
        .map(|(name, leaf, value, unit)| {
            let mut field = CandidateField::new(value, path(leaf), CHEBI_LICENCE);
            if let Some(unit) = unit {
                field = field.with_unit(unit);
            }
            (name.to_owned(), field)
        })
        .collect();

    QuarantinedCandidate {
        adapter_id: CHEBI_ADAPTER_ID.to_owned(),
        source_record_id: format!("{}:{}", snapshot.release, accession),
        external_record_id: accession.clone(),
        identity_key: entity
            .standard_inchi_key
            .as_deref()
            .filter(|key| !key.is_empty())
            .map(str::to_owned),
        fields,
    }
}

fn ontology_tags(entity: &ChebiEntity, kind: &str) -> Vec<Value> {
    entity
        .reviewed_relations(kind)
        .map(|relation| {
            json!({
                "chebi_id": relation.target,
                "label": normalize_chebi_label(&relation.target_name),
            })
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Promotion policy and the role firewall
// ---------------------------------------------------------------------------

/// The reviewed promotion policy for ChEBI candidates.
///
/// Ontology-derived fields land on tag targets only. Nothing here reaches a
/// safety or reactivity target, and [`lint_role_firewall`] enforces that
/// independently of this function so a later edit cannot quietly widen it.
#[must_use]
pub fn chebi_promotion_policy() -> PromotionPolicy {
    let licences = || [CHEBI_LICENCE];
    let mut policy = PromotionPolicy::default();
    let mut add = |source: &str, target: &str| {
        policy.fields.insert(
            source.to_owned(),
            RuntimeFieldPolicy::new(target, licences()),
        );
    };

    add(fields::CHEBI_ID, "external_identifier_chebi");
    add(fields::CANONICAL_NAME, "name");
    add(fields::DEFINITION, "description");
    add(fields::SYNONYMS, "aliases");
    add(fields::FORMULA, "formula");
    add(fields::CHARGE, "charge");
    add(fields::STANDARD_INCHI, "standard_inchi");
    add(fields::STANDARD_INCHI_KEY, "standard_inchi_key");
    add(fields::SEARCH_TAGS_FROM_ROLES, "search_tags");
    add(fields::SEARCH_TAGS_FROM_PARENTS, "class_tags");
    add(fields::ATTRIBUTION, "attribution");

    policy.fields.insert(
        fields::AVERAGE_MASS.to_owned(),
        RuntimeFieldPolicy::new("molar_mass", licences()).with_dimension(Dimension::MolarMass),
    );
    policy
}

/// Runtime target names ChEBI data must never reach.
///
/// Matched as substrings so a variant spelling — `safety_flags`,
/// `ghs_hazard_class`, `reactivity_notes` — is caught rather than slipping past
/// a fixed list. ChEBI carries no hazard assessment and no kinetics; a role
/// such as "neurotoxin" is a curated biological annotation, and turning it into
/// a safety claim or a reaction rule would invent an authority ChEBI never
/// asserted.
pub const RESERVED_TARGET_MARKERS: &[&str] = &[
    "safety",
    "hazard",
    "ghs",
    "precaution",
    "toxicity",
    "reactivity",
    "reaction_rule",
    "incompat",
    "flammab",
    "pictogram",
];

/// A refusal from the role firewall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "violation", rename_all = "snake_case")]
pub enum RoleFirewallViolation {
    /// An ontology-derived field is aimed somewhere other than a tag target.
    /// Default-deny: the target does not have to look dangerous to be refused.
    OntologyFieldTargetsNonTag {
        source_field: String,
        target_field: String,
        allowed_targets: Vec<String>,
    },
    /// Any ChEBI field aimed at a safety or reactivity target.
    ReservedTargetFromChebi {
        source_field: String,
        target_field: String,
        marker: String,
    },
    /// A tag target fed by something that is not an ontology-derived field.
    /// Keeps the tag lane honest in the other direction: if a mass could land
    /// on `search_tags`, the firewall's guarantee would be about field names
    /// rather than about data.
    TagTargetFromNonOntologyField {
        source_field: String,
        target_field: String,
    },
}

impl std::fmt::Display for RoleFirewallViolation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OntologyFieldTargetsNonTag {
                source_field,
                target_field,
                allowed_targets,
            } => write!(
                formatter,
                "ontology-derived field {source_field} targets {target_field}; \
                 ChEBI ontology may only reach {}",
                allowed_targets.join(", ")
            ),
            Self::ReservedTargetFromChebi {
                source_field,
                target_field,
                marker,
            } => write!(
                formatter,
                "field {source_field} targets {target_field}, a reserved \
                 safety/reactivity target (matched {marker:?}); ChEBI asserts no \
                 hazard or kinetic claim"
            ),
            Self::TagTargetFromNonOntologyField {
                source_field,
                target_field,
            } => write!(
                formatter,
                "non-ontology field {source_field} targets tag field {target_field}"
            ),
        }
    }
}

/// Refuse any promotion policy that would let a ChEBI role escape the tag lane.
///
/// Deterministic in policy order, so a report can be diffed.
#[must_use]
pub fn lint_role_firewall(policy: &PromotionPolicy) -> Vec<RoleFirewallViolation> {
    let mut violations = Vec::new();
    for (source_field, rule) in &policy.fields {
        let target = rule.target_field.as_str();
        let ontology_derived = ONTOLOGY_DERIVED_FIELDS.contains(&source_field.as_str());
        let tag_target = ALLOWED_ONTOLOGY_TARGETS.contains(&target);

        if let Some(marker) = RESERVED_TARGET_MARKERS
            .iter()
            .find(|marker| target.to_ascii_lowercase().contains(**marker))
        {
            violations.push(RoleFirewallViolation::ReservedTargetFromChebi {
                source_field: source_field.clone(),
                target_field: rule.target_field.clone(),
                marker: (*marker).to_owned(),
            });
        }

        if ontology_derived && !tag_target {
            violations.push(RoleFirewallViolation::OntologyFieldTargetsNonTag {
                source_field: source_field.clone(),
                target_field: rule.target_field.clone(),
                allowed_targets: ALLOWED_ONTOLOGY_TARGETS
                    .iter()
                    .map(|target| (*target).to_owned())
                    .collect(),
            });
        }
        if tag_target && !ontology_derived {
            violations.push(RoleFirewallViolation::TagTargetFromNonOntologyField {
                source_field: source_field.clone(),
                target_field: rule.target_field.clone(),
            });
        }
    }
    violations
}

/// The full ChEBI promotion verdict: the BRD-003 lint plus this adapter's
/// firewall and identity cross-checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChebiLintReport {
    pub provenance: ProvenanceLintReport,
    pub role_firewall: Vec<RoleFirewallViolation>,
    /// Reported for a reviewer's attention; these do not by themselves refuse.
    pub conflicts: Vec<ChebiConflict>,
    pub related_forms: ChebiRelationshipReport,
}

impl ChebiLintReport {
    /// Whether promotion must stop.
    ///
    /// Conflicts and related forms are *reports*: a protonation pair is normal
    /// chemistry, not an error. A provenance violation or a firewall breach is
    /// a refusal.
    #[must_use]
    pub fn refuses(&self) -> bool {
        self.provenance.refuses() || !self.role_firewall.is_empty()
    }
}

/// Run the complete ChEBI promotion dry run over a pinned snapshot.
///
/// Composes [`lint_promotion`] — which owns checksum, licence-lane, unit and
/// eligible-field checking — with the ChEBI-specific role firewall, so neither
/// check restates the other.
#[must_use]
pub fn lint_chebi_promotion(
    manifest: &SnapshotManifest,
    raw_snapshot: &[u8],
    snapshot: &ChebiSnapshot,
    candidates: &[QuarantinedCandidate],
    policy: &PromotionPolicy,
    allowed_runtime_licences: &BTreeSet<String>,
    eligible_fields: &[EligibleFieldList],
) -> ChebiLintReport {
    let provenance = lint_promotion(&PromotionLintInput {
        manifest,
        raw_snapshot,
        candidates,
        policy,
        allowed_runtime_licences,
        eligible_fields,
    });
    ChebiLintReport {
        provenance,
        role_firewall: lint_role_firewall(policy),
        conflicts: conflict_report(snapshot),
        related_forms: relationship_report(snapshot),
    }
}
