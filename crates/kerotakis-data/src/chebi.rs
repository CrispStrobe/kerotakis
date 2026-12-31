//! BRD-011: the ChEBI identity and ontology adapter.
//!
//! ChEBI (Chemical Entities of Biological Interest, EMBL-EBI) is a manually
//! annotated ontology of small molecules. This adapter reads a *pinned release
//! snapshot* — a curated subset of reviewed three-star entities, checksummed by
//! a [`SnapshotManifest`] — and turns it into [`QuarantinedCandidate`]s. It
//! stops at quarantine like every BRD-003 importer: nothing here writes a
//! runtime record.
//!
//! Four disciplines are load-bearing and each has a test:
//!
//! 1. **Reviewed material only.** Three stars *and* a reviewed status, on the
//!    entity and independently on every ontology relation. ChEBI's `SUBMITTED`
//!    rows are third-party deposits that no curator has checked; they do not
//!    become candidates.
//! 2. **Protonation and tautomer families are reported, never merged.** The
//!    cross-source join key is the *full* Standard InChIKey, so acetic acid and
//!    acetate stay two records with two keys. Their relationship is published
//!    separately as a [`ChebiRelatedForm`] — see [`relationship_report`].
//! 3. **Roles are search tags and nothing else.** ChEBI's `has role` slice is
//!    biological/application annotation, not hazard data and not chemistry.
//!    [`lint_role_firewall`] is default-deny: an ontology-derived field may
//!    only land on a tag target, and *no* ChEBI field may land on a safety or
//!    reactivity target. See [`RoleFirewallViolation`].
//! 4. **Attribution rides on the record.** ChEBI is CC BY 4.0, which obliges us
//!    to attribute per distributed record. Every candidate carries an
//!    `attribution` field naming the database, the pinned release and the
//!    licence, so the text survives into a compiled pack instead of living only
//!    in a build script.
//!
//! ### Licence note
//!
//! The `README` shipped in ChEBI's flat-file directory calls the terms
//! "CC Attribution-ShareAlike 4.0". The `LICENSE` file sitting beside it is the
//! verbatim text of **CC BY 4.0** and contains no ShareAlike condition. The
//! operative grant is the licence text, so this adapter records `CC-BY-4.0`;
//! `provenance/sources.toml` carries the same finding. That distinction
//! matters here: ROADMAP-Webapp.md's 2026-08-23 decision keeps ShareAlike data
//! out of store builds entirely, so a mis-read of that README would have
//! blocked ChEBI from the runtime lane for no reason.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::adapter::QuarantinedCandidate;
use crate::adapter::SnapshotManifest;

mod formula;
mod policy;

pub use formula::{
    inchi_charge, inchikey_family, normalize_chebi_label, recompute_formula_mass, FormulaIssue,
};
pub use policy::{
    chebi_candidates, chebi_promotion_policy, fields, lint_chebi_promotion, lint_role_firewall,
    ChebiLintReport, RoleFirewallViolation, ALLOWED_ONTOLOGY_TARGETS, ONTOLOGY_DERIVED_FIELDS,
    RESERVED_TARGET_MARKERS,
};

/// Adapter identifier. Matches the `adapter_id` in the pinned manifest.
pub const CHEBI_ADAPTER_ID: &str = "chebi-v1";
/// Source identifier, as used in `provenance/sources.toml`.
pub const CHEBI_SOURCE_ID: &str = "chebi";
/// SPDX expression for ChEBI content. See the licence note above.
pub const CHEBI_LICENCE: &str = "CC-BY-4.0";
/// Only fully reviewed ("three-star") entities are ingested.
pub const REVIEWED_STARS: u32 = 3;

/// ChEBI's curation statuses that count as reviewed. `SUBMITTED` is a
/// third-party deposit awaiting curation and is deliberately absent.
pub const REVIEWED_STATUSES: &[&str] = &["CHECKED", "OK"];

/// Name types ingested as aliases. `BRAND NAME` is excluded on purpose: those
/// are third-party trademarks, which a CC BY grant on the database does not
/// license us to reuse as product vocabulary.
pub const ALIAS_NAME_TYPES: &[&str] = &["SYNONYM", "IUPAC NAME", "INN", "UNIPROT NAME"];

/// Absolute tolerance, in daltons, between ChEBI's stated average mass and the
/// mass recomputed from its own formula.
///
/// Calibrated against the pinned snapshot: the largest disagreement across all
/// 81 recomputable entities is 0.007 Da (sulfur and chlorine, whose standard
/// atomic weights were revised after the ChEBI values were computed). This
/// tolerance sits ~7x above that noise floor and far below the >=1 Da error a
/// genuinely wrong formula produces.
pub const MASS_TOLERANCE_DA: f64 = 0.05;
/// Relative tolerance, applied alongside [`MASS_TOLERANCE_DA`] for heavy
/// entities. The observed noise floor is 8.3e-5.
pub const MASS_TOLERANCE_RELATIVE: f64 = 1.0e-3;

// ---------------------------------------------------------------------------
// Pinned snapshot
// ---------------------------------------------------------------------------

/// A pinned ChEBI release snapshot.
///
/// The snapshot is the *raw* extract: it keeps ChEBI's own markup, statuses and
/// star ratings untouched, so the review discipline this module applies is
/// visible in the diff rather than baked into the fixture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChebiSnapshot {
    pub snapshot_schema: u32,
    pub database: String,
    /// ChEBI release number, e.g. `"253"`.
    pub release: String,
    pub release_date: String,
    pub retrieved: String,
    pub origin: String,
    pub licence: String,
    pub licence_url: String,
    /// The attribution string this release obliges us to carry.
    pub attribution: String,
    pub curation: String,
    pub source_tables: Vec<String>,
    pub entity_count: usize,
    pub entities: Vec<ChebiEntity>,
}

/// One ChEBI entity, as the pinned flat files describe it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChebiEntity {
    pub chebi_accession: String,
    /// ChEBI's display name, which carries presentation markup.
    pub name: String,
    #[serde(default)]
    pub ascii_name: Option<String>,
    #[serde(default)]
    pub definition: Option<String>,
    pub stars: u32,
    pub status: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub modified_on: Option<String>,
    #[serde(default)]
    pub formula: Option<String>,
    #[serde(default)]
    pub charge: Option<i64>,
    /// Average molecular mass in daltons.
    #[serde(default)]
    pub mass: Option<f64>,
    #[serde(default)]
    pub monoisotopic_mass: Option<f64>,
    #[serde(default)]
    pub chemical_data_autogenerated: Option<bool>,
    #[serde(default)]
    pub standard_inchi: Option<String>,
    #[serde(default)]
    pub standard_inchi_key: Option<String>,
    #[serde(default)]
    pub smiles: Option<String>,
    #[serde(default)]
    pub synonyms: Vec<ChebiSynonym>,
    #[serde(default)]
    pub relations: Vec<ChebiRelation>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChebiSynonym {
    pub name: String,
    #[serde(rename = "type")]
    pub name_type: String,
    pub status: String,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChebiRelation {
    /// One of `has_role`, `is_a`, `is_conjugate_acid_of`,
    /// `is_conjugate_base_of`, `is_tautomer_of`.
    pub relation: String,
    pub target: String,
    pub target_name: String,
    pub status: String,
}

impl ChebiEntity {
    /// Whether ChEBI's curators have reviewed this entity.
    #[must_use]
    pub fn is_reviewed(&self) -> bool {
        self.stars == REVIEWED_STARS && REVIEWED_STATUSES.contains(&self.status.as_str())
    }

    /// Relations of one kind that are themselves curator-reviewed.
    fn reviewed_relations<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = &'a ChebiRelation> {
        self.relations.iter().filter(move |relation| {
            relation.relation == kind && REVIEWED_STATUSES.contains(&relation.status.as_str())
        })
    }
}

impl ChebiSnapshot {
    /// Parse pinned snapshot bytes.
    ///
    /// # Errors
    /// Returns [`ChebiError::Malformed`] if the bytes are not a snapshot
    /// document, and [`ChebiError::UnsupportedSnapshotSchema`] if they describe
    /// a schema this build does not implement.
    pub fn parse(raw: &[u8]) -> Result<Self, ChebiError> {
        let snapshot: Self = serde_json::from_slice(raw)
            .map_err(|error| ChebiError::Malformed(error.to_string()))?;
        if snapshot.snapshot_schema != CHEBI_SNAPSHOT_SCHEMA {
            return Err(ChebiError::UnsupportedSnapshotSchema {
                found: snapshot.snapshot_schema,
                expected: CHEBI_SNAPSHOT_SCHEMA,
            });
        }
        Ok(snapshot)
    }

    /// Verify the snapshot against its manifest, then parse it.
    ///
    /// This is the entry point an importer should use: it refuses bytes whose
    /// checksum does not match the pinned release before interpreting them.
    ///
    /// # Errors
    /// Returns [`ChebiError::Manifest`] when the manifest rejects the bytes,
    /// [`ChebiError::AdapterMismatch`] when the manifest belongs to a different
    /// adapter, and the parse errors above otherwise.
    pub fn verified(manifest: &SnapshotManifest, raw: &[u8]) -> Result<Self, ChebiError> {
        manifest
            .verify(raw)
            .map_err(|error| ChebiError::Manifest(error.to_string()))?;
        if manifest.adapter_id != CHEBI_ADAPTER_ID {
            return Err(ChebiError::AdapterMismatch {
                found: manifest.adapter_id.clone(),
                expected: CHEBI_ADAPTER_ID,
            });
        }
        Self::parse(raw)
    }

    /// The reviewed entities, in pinned-release order.
    pub fn reviewed(&self) -> impl Iterator<Item = &ChebiEntity> {
        self.entities.iter().filter(|entity| entity.is_reviewed())
    }
}

/// Snapshot document schema this build understands.
pub const CHEBI_SNAPSHOT_SCHEMA: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChebiError {
    Malformed(String),
    UnsupportedSnapshotSchema {
        found: u32,
        expected: u32,
    },
    Manifest(String),
    AdapterMismatch {
        found: String,
        expected: &'static str,
    },
}

impl std::fmt::Display for ChebiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Malformed(detail) => write!(formatter, "malformed ChEBI snapshot: {detail}"),
            Self::UnsupportedSnapshotSchema { found, expected } => write!(
                formatter,
                "unsupported ChEBI snapshot schema {found}; expected {expected}"
            ),
            Self::Manifest(detail) => write!(formatter, "ChEBI snapshot manifest: {detail}"),
            Self::AdapterMismatch { found, expected } => write!(
                formatter,
                "snapshot manifest is for adapter {found}, not {expected}"
            ),
        }
    }
}

impl std::error::Error for ChebiError {}

/// How a pair of ChEBI entities is known to be related.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RelatedFormEvidence {
    /// ChEBI asserts the relation and the structures agree.
    OntologyAndStructure,
    /// ChEBI asserts the relation; no shared structural family confirms it,
    /// usually because one side has no single defined structure.
    OntologyOnly,
    /// The InChIKeys place both in one family but ChEBI asserts no *direct*
    /// relation — typical of a multi-step protonation chain such as citric
    /// acid to citrate(3-), which ChEBI links through the intermediates.
    StructureOnly,
}

/// A reported relationship between two distinct ChEBI identities.
///
/// This type exists so a protonation or tautomer pair has somewhere to go
/// *other* than a merge. Both members keep their own ChEBI ID and their own
/// InChIKey; this records that a reviewer should look at them together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChebiRelatedForm {
    /// The two accessions, ordered so the report is stable.
    pub left: String,
    pub right: String,
    pub left_name: String,
    pub right_name: String,
    /// The InChIKeys, which differ — that difference is the point.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left_identity_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right_identity_key: Option<String>,
    /// The ChEBI relation names asserted between them, if any.
    pub asserted_relations: Vec<String>,
    pub evidence: RelatedFormEvidence,
}

/// The related-form report for a snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChebiRelationshipReport {
    pub adapter_id: String,
    pub source_revision: String,
    pub related_forms: Vec<ChebiRelatedForm>,
}

impl ChebiRelationshipReport {
    /// Related forms involving a given accession.
    pub fn involving<'a>(
        &'a self,
        accession: &'a str,
    ) -> impl Iterator<Item = &'a ChebiRelatedForm> {
        self.related_forms
            .iter()
            .filter(move |form| form.left == accession || form.right == accession)
    }
}

/// Report protonation and tautomer families without merging any of them.
///
/// Two independent signals are combined: ChEBI's own
/// `is_conjugate_acid_of` / `is_conjugate_base_of` / `is_tautomer_of`
/// assertions, and shared [`inchikey_family`] membership. Where they disagree
/// the report says so via [`RelatedFormEvidence`] rather than picking a winner.
#[must_use]
pub fn relationship_report(snapshot: &ChebiSnapshot) -> ChebiRelationshipReport {
    const FAMILY_RELATIONS: &[&str] = &[
        "is_conjugate_acid_of",
        "is_conjugate_base_of",
        "is_tautomer_of",
    ];

    let reviewed: Vec<&ChebiEntity> = snapshot.reviewed().collect();
    let in_set: BTreeSet<&str> = reviewed
        .iter()
        .map(|entity| entity.chebi_accession.as_str())
        .collect();

    // Pair -> asserted relation names.
    let mut asserted: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for entity in &reviewed {
        for kind in FAMILY_RELATIONS {
            for relation in entity.reviewed_relations(kind) {
                if !in_set.contains(relation.target.as_str()) {
                    continue;
                }
                let pair = ordered_pair(&entity.chebi_accession, &relation.target);
                asserted.entry(pair).or_default().insert((*kind).to_owned());
            }
        }
    }

    // Structural families by shared InChIKey prefix.
    let mut families: BTreeMap<&str, Vec<&ChebiEntity>> = BTreeMap::new();
    for entity in &reviewed {
        if let Some(family) = entity
            .standard_inchi_key
            .as_deref()
            .and_then(inchikey_family)
        {
            families.entry(family).or_default().push(entity);
        }
    }
    let mut structural: BTreeSet<(String, String)> = BTreeSet::new();
    for members in families.values() {
        for (index, left) in members.iter().enumerate() {
            for right in &members[index + 1..] {
                structural.insert(ordered_pair(&left.chebi_accession, &right.chebi_accession));
            }
        }
    }

    let by_accession: BTreeMap<&str, &ChebiEntity> = reviewed
        .iter()
        .map(|entity| (entity.chebi_accession.as_str(), *entity))
        .collect();

    let mut pairs: BTreeSet<(String, String)> = asserted.keys().cloned().collect();
    pairs.extend(structural.iter().cloned());

    let related_forms = pairs
        .into_iter()
        .filter_map(|pair| {
            let left = by_accession.get(pair.0.as_str())?;
            let right = by_accession.get(pair.1.as_str())?;
            let relations = asserted.get(&pair);
            let evidence = match (relations.is_some(), structural.contains(&pair)) {
                (true, true) => RelatedFormEvidence::OntologyAndStructure,
                (true, false) => RelatedFormEvidence::OntologyOnly,
                (false, true) => RelatedFormEvidence::StructureOnly,
                (false, false) => return None,
            };
            Some(ChebiRelatedForm {
                left: pair.0.clone(),
                right: pair.1.clone(),
                left_name: normalize_chebi_label(&left.name),
                right_name: normalize_chebi_label(&right.name),
                left_identity_key: left.standard_inchi_key.clone(),
                right_identity_key: right.standard_inchi_key.clone(),
                asserted_relations: relations
                    .map(|set| set.iter().cloned().collect())
                    .unwrap_or_default(),
                evidence,
            })
        })
        .collect();

    ChebiRelationshipReport {
        adapter_id: CHEBI_ADAPTER_ID.to_owned(),
        source_revision: snapshot.release.clone(),
        related_forms,
    }
}

fn ordered_pair(left: &str, right: &str) -> (String, String) {
    if left <= right {
        (left.to_owned(), right.to_owned())
    } else {
        (right.to_owned(), left.to_owned())
    }
}

// ---------------------------------------------------------------------------
// Conflict report
// ---------------------------------------------------------------------------

/// A disagreement between what ChEBI states and what its own data implies.
///
/// These are reported, not repaired. An importer that "fixed" a mass by
/// overwriting it would destroy the evidence that the pinned release needs a
/// curator's attention.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "conflict", rename_all = "snake_case")]
pub enum ChebiConflict {
    /// The stated average mass disagrees with the mass recomputed from the
    /// stated formula, beyond the atomic-weight-revision tolerance.
    MassDisagreesWithFormula {
        chebi_id: String,
        formula: String,
        stated_mass: f64,
        recomputed_mass: f64,
        difference: f64,
        tolerance: f64,
    },
    /// A mass is stated but the formula yields none — a polymer's
    /// indeterminate repeat, or an element outside the reviewed table. The
    /// stated number cannot be corroborated, so it must not be promoted as if
    /// it had been.
    MassNotRecomputable {
        chebi_id: String,
        formula: String,
        stated_mass: f64,
        issue: FormulaIssue,
    },
    /// The stated charge disagrees with the charge implied by the Standard
    /// InChI's `/q` and `/p` layers.
    ChargeDisagreesWithStructure {
        chebi_id: String,
        stated_charge: i64,
        structural_charge: i64,
    },
    /// The entity carries no Standard InChIKey, so it has no cross-source join
    /// key. Typical of an ontology class such as `D-glucose`, which covers
    /// several defined structures rather than being one.
    NoIdentityKey { chebi_id: String, name: String },
    /// The entity carries no formula or mass at all.
    NoChemicalData { chebi_id: String, name: String },
}

impl ChebiConflict {
    /// The accession this conflict is about.
    #[must_use]
    pub fn chebi_id(&self) -> &str {
        match self {
            Self::MassDisagreesWithFormula { chebi_id, .. }
            | Self::MassNotRecomputable { chebi_id, .. }
            | Self::ChargeDisagreesWithStructure { chebi_id, .. }
            | Self::NoIdentityKey { chebi_id, .. }
            | Self::NoChemicalData { chebi_id, .. } => chebi_id,
        }
    }
}

/// Cross-check every reviewed entity's stated identity against a recomputation
/// of it, in pinned-release order.
#[must_use]
pub fn conflict_report(snapshot: &ChebiSnapshot) -> Vec<ChebiConflict> {
    let mut conflicts = Vec::new();
    for entity in snapshot.reviewed() {
        let chebi_id = entity.chebi_accession.clone();

        match (&entity.formula, entity.mass) {
            (Some(formula), Some(stated_mass)) => match recompute_formula_mass(formula) {
                Ok(recomputed_mass) => {
                    let difference = (recomputed_mass - stated_mass).abs();
                    let tolerance =
                        MASS_TOLERANCE_DA.max(stated_mass.abs() * MASS_TOLERANCE_RELATIVE);
                    if difference > tolerance {
                        conflicts.push(ChebiConflict::MassDisagreesWithFormula {
                            chebi_id: chebi_id.clone(),
                            formula: formula.clone(),
                            stated_mass,
                            recomputed_mass,
                            difference,
                            tolerance,
                        });
                    }
                }
                Err(issue) => conflicts.push(ChebiConflict::MassNotRecomputable {
                    chebi_id: chebi_id.clone(),
                    formula: formula.clone(),
                    stated_mass,
                    issue,
                }),
            },
            (None, None) => conflicts.push(ChebiConflict::NoChemicalData {
                chebi_id: chebi_id.clone(),
                name: normalize_chebi_label(&entity.name),
            }),
            _ => {}
        }

        if let (Some(stated_charge), Some(structural_charge)) = (
            entity.charge,
            entity.standard_inchi.as_deref().and_then(inchi_charge),
        ) {
            if stated_charge != structural_charge {
                conflicts.push(ChebiConflict::ChargeDisagreesWithStructure {
                    chebi_id: chebi_id.clone(),
                    stated_charge,
                    structural_charge,
                });
            }
        }

        if entity
            .standard_inchi_key
            .as_deref()
            .unwrap_or("")
            .is_empty()
        {
            conflicts.push(ChebiConflict::NoIdentityKey {
                chebi_id,
                name: normalize_chebi_label(&entity.name),
            });
        }
    }
    conflicts
}
