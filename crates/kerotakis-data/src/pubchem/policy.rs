//! PubChem promotion policy, eligible fields, and identity cross-checks.

use super::*;

// ---------------------------------------------------------------------------
// Policy
// ---------------------------------------------------------------------------

/// The reviewed field allowlist for BRD-010.
///
/// Only PubChem's own computed/curated core is here. Read the absences as
/// decisions:
///
/// * `exact_mass` and the computed descriptors (`xlogp`, `tpsa`,
///   `complexity`, the counts) are database-model outputs, not measurements
///   the app can stand behind — the same call DATA-007 made about
///   `patent_count`.
/// * `cas_registry_numbers` is a proprietary identifier scheme.
/// * `depositor_supplied_synonyms` and `registry_identifiers` are depositor
///   material; PubChem does not license them onward.
/// * **No annotation field is allowlisted.** In the pinned snapshot, every
///   depositor that states a runtime-lane licence delivers its boiling point
///   as prose, and the one depositor that delivers a structured quantity
///   licenses it `CC-BY-NC-4.0`. So no experimental physical property from
///   PubChem is promotable today, and the import says so per source rather
///   than shipping a number whose terms have not been cleared.
pub fn pubchem_promotion_policy() -> PromotionPolicy {
    let licences = [PUBCHEM_CORE_LICENCE];
    let mut fields = BTreeMap::new();
    for (source_field, target_field) in [
        ("cid", "identifiers.pubchem_cid"),
        ("molecular_formula", "formula"),
        ("connectivity_smiles", "smiles_connectivity"),
        ("isomeric_smiles", "smiles_isomeric"),
        ("standard_inchi", "inchi"),
        ("standard_inchikey", "canonical_key"),
        ("iupac_name", "iupac_name"),
        ("pubchem_title", "display_name"),
        ("depositor_neutral_names", "synonyms"),
        ("formal_charge", "formal_charge"),
        ("structure_class", "structure_class"),
    ] {
        fields.insert(
            source_field.to_owned(),
            RuntimeFieldPolicy::new(target_field, licences),
        );
    }
    for (source_field, target_field) in [
        ("molar_mass", "molar_mass"),
        ("monoisotopic_mass", "monoisotopic_mass"),
    ] {
        fields.insert(
            source_field.to_owned(),
            RuntimeFieldPolicy::new(target_field, licences).with_dimension(Dimension::MolarMass),
        );
    }
    PromotionPolicy { fields }
}

/// The licences BRD-010's dry run admits.
///
/// This is [`default_runtime_data_licences`] plus [`PUBCHEM_CORE_LICENCE`],
/// and the difference is deliberate and narrow: BRD-010 produces **candidates**,
/// and a candidate lane has to be able to hold PubChem's core layer in order
/// for a reviewer to look at it at all. Adding `LicenseRef-PubChem-Public-Domain`
/// to the *runtime* set in `provenance.rs` is a licence decision about shipping,
/// and this task does not make it: nothing here promotes into
/// `registry-source-v1.json`.
pub fn pubchem_candidate_licences() -> BTreeSet<String> {
    let mut licences = default_runtime_data_licences();
    licences.insert(PUBCHEM_CORE_LICENCE.to_owned());
    licences
}

/// The fields of each candidate that the allowlist would actually promote.
///
/// A reviewer signs off an [`EligibleFieldList`] by hand in general; this
/// builds the mechanical maximum — every allowlisted field the record really
/// carries — so the dry run exercises the full width of the policy rather
/// than a convenient subset.
pub fn pubchem_eligible_fields(
    candidates: &[QuarantinedCandidate],
    policy: &PromotionPolicy,
) -> Vec<EligibleFieldList> {
    candidates
        .iter()
        .map(|candidate| EligibleFieldList {
            adapter_id: candidate.adapter_id.clone(),
            external_record_id: candidate.external_record_id.clone(),
            fields: candidate
                .fields
                .keys()
                .filter(|field| policy.fields.contains_key(*field))
                .cloned()
                .collect(),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// Identity cross-check
// ---------------------------------------------------------------------------

/// What happened when the record's Standard InChIKey was recomputed from its
/// structure by the official IUPAC library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum IdentityOutcome {
    /// The recomputed key equals the one PubChem published.
    Agrees,
    /// It does not. This is never resolved here: the record keeps both keys
    /// and the disagreement travels to the review report.
    Conflicts { recomputed: String },
    /// No key could be recomputed — the structure is outside what the
    /// toolchain reads (bare metals, isotopic labels, multi-component
    /// systems). Not a conflict, and not silently an agreement either.
    NotRecomputed { detail: String },
    /// The snapshot itself has no InChIKey or no structure to check against.
    NoSnapshotIdentity,
}

/// One record's identity check, along both independent routes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityCrossCheck {
    pub external_record_id: String,
    pub cid: u64,
    pub smiles: String,
    pub snapshot_inchi: String,
    pub snapshot_inchikey: String,
    /// The official library's key for PubChem's **own** published InChI
    /// string. A conflict here is a claim about the upstream record: its
    /// published key does not hash from its published structure.
    pub from_published_inchi: IdentityOutcome,
    /// The official library's key for the record's structure, taken the long
    /// way round: SMILES → molfile → InChI → key. A conflict here can equally
    /// be a limitation of that bridge, so it is reported separately and never
    /// conflated with the check above.
    pub from_structure: IdentityOutcome,
}

/// How one route scored across the fixture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityCheckSummary {
    pub agreements: usize,
    pub conflicts: usize,
    pub not_recomputed: usize,
    pub no_snapshot_identity: usize,
}

impl IdentityCheckSummary {
    fn tally(outcomes: impl Iterator<Item = IdentityOutcome>) -> Self {
        let mut summary = Self::default();
        for outcome in outcomes {
            match outcome {
                IdentityOutcome::Agrees => summary.agreements += 1,
                IdentityOutcome::Conflicts { .. } => summary.conflicts += 1,
                IdentityOutcome::NotRecomputed { .. } => summary.not_recomputed += 1,
                IdentityOutcome::NoSnapshotIdentity => summary.no_snapshot_identity += 1,
            }
        }
        summary
    }
}

/// The whole fixture's identity check, in a shape that can be checked in and
/// diffed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdentityCrossCheckReport {
    pub adapter_id: String,
    pub checked: usize,
    /// The record's own published InChI, re-keyed. This is the check that
    /// speaks about PubChem.
    pub from_published_inchi: IdentityCheckSummary,
    /// The record's structure, round-tripped. This check also exercises our
    /// own SMILES bridge, so a conflict is not by itself an upstream fault.
    pub from_structure: IdentityCheckSummary,
    pub records: Vec<IdentityCrossCheck>,
}

impl IdentityCrossCheckReport {
    /// Every disagreement, as BRD-003 [`IdentityConflict`](crate::IdentityConflict)
    /// rows, so they land in the same review report as every other identity
    /// disagreement instead of in a PubChem-shaped side channel.
    ///
    /// Both routes are reported. `differing_fields` names which one spoke, so
    /// a reviewer can tell "PubChem's record disagrees with itself" from "our
    /// structure bridge did not reproduce it" without reading the code.
    pub fn identity_conflicts(&self) -> Vec<crate::IdentityConflict> {
        let mut conflicts = Vec::new();
        for record in &self.records {
            for (route, outcome) in [
                (
                    "standard_inchikey/from_published_inchi",
                    &record.from_published_inchi,
                ),
                ("standard_inchikey/from_structure", &record.from_structure),
            ] {
                if let IdentityOutcome::Conflicts { recomputed } = outcome {
                    conflicts.push(crate::IdentityConflict {
                        identity_key: record.snapshot_inchikey.clone(),
                        records: vec![
                            record.external_record_id.clone(),
                            format!("official-inchi:{recomputed}"),
                        ],
                        differing_fields: vec![route.to_owned()],
                    });
                }
            }
        }
        conflicts
    }

    /// Conflicts where the recomputed key shares the record's skeleton block —
    /// the same connectivity, a different stereo/isotope layer. Triage only:
    /// it explains a conflict, it never excuses one.
    pub fn skeleton_preserving_conflicts(&self) -> usize {
        self.records
            .iter()
            .filter(|record| match &record.from_structure {
                IdentityOutcome::Conflicts { recomputed } => {
                    skeleton(recomputed) == skeleton(&record.snapshot_inchikey)
                }
                _ => false,
            })
            .count()
    }
}

/// The first block of an InChIKey: the connectivity hash.
pub(super) fn skeleton(key: &str) -> &str {
    key.split('-').next().unwrap_or(key)
}

/// Recompute every record's Standard InChIKey along both routes and report
/// agreement per record.
///
/// The two recomputations are supplied by the caller because the official
/// IUPAC library is a C dependency that `kerotakis-data` deliberately does not
/// take; `kerotakis-org`'s `native-inchi` feature provides the real ones.
///
/// * `rekey_published_inchi` hashes the record's own published Standard InChI
///   string. Nothing of ours stands between the record and the answer, so a
///   conflict here is a statement about the upstream record.
/// * `recompute_from_structure` goes SMILES → molfile → InChI → key. It is the
///   stronger check and also the more fragile one, because it exercises our
///   own bridge.
///
/// A recomputation that fails is [`IdentityOutcome::NotRecomputed`], never an
/// assumed agreement. Nothing is ever resolved here.
pub fn cross_check_identity(
    import: &PubchemImport,
    mut recompute_from_structure: impl FnMut(&str) -> Result<String, String>,
    mut rekey_published_inchi: impl FnMut(&str) -> Result<String, String>,
) -> IdentityCrossCheckReport {
    let verdict = |result: Result<String, String>, published: &str| match result {
        Ok(recomputed) if recomputed == published => IdentityOutcome::Agrees,
        Ok(recomputed) => IdentityOutcome::Conflicts { recomputed },
        Err(detail) => IdentityOutcome::NotRecomputed { detail },
    };

    let mut records = Vec::new();
    for summary in &import.records {
        let (Some(key), Some(smiles)) = (&summary.inchikey, &summary.isomeric_smiles) else {
            records.push(IdentityCrossCheck {
                external_record_id: format!("CID{}", summary.cid),
                cid: summary.cid,
                smiles: summary.isomeric_smiles.clone().unwrap_or_default(),
                snapshot_inchi: summary.inchi.clone().unwrap_or_default(),
                snapshot_inchikey: summary.inchikey.clone().unwrap_or_default(),
                from_published_inchi: IdentityOutcome::NoSnapshotIdentity,
                from_structure: IdentityOutcome::NoSnapshotIdentity,
            });
            continue;
        };
        let from_published_inchi = match &summary.inchi {
            Some(inchi) if !inchi.is_empty() => verdict(rekey_published_inchi(inchi), key),
            _ => IdentityOutcome::NoSnapshotIdentity,
        };
        records.push(IdentityCrossCheck {
            external_record_id: format!("CID{}", summary.cid),
            cid: summary.cid,
            smiles: smiles.clone(),
            snapshot_inchi: summary.inchi.clone().unwrap_or_default(),
            snapshot_inchikey: key.clone(),
            from_published_inchi,
            from_structure: verdict(recompute_from_structure(smiles), key),
        });
    }

    IdentityCrossCheckReport {
        adapter_id: import.adapter_id.clone(),
        checked: records.len(),
        from_published_inchi: IdentityCheckSummary::tally(
            records.iter().map(|r| r.from_published_inchi.clone()),
        ),
        from_structure: IdentityCheckSummary::tally(
            records.iter().map(|r| r.from_structure.clone()),
        ),
        records,
    }
}
