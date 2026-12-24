//! CAP-13: Cross-validate InChI/InChIKey between the pure-Rust chematic
//! implementation and the official IUPAC InChI C library.
//!
//! The chematic-inchi crate provides wasm-compatible InChI generation.
//! The inchi crate wraps the official IUPAC C library (MIT since v1.07.1).
//! This module compares both outputs and flags any disagreement.

/// The curated structure claims (CAP-13): registry species with a
/// hand-pinned SMILES. Each one is recomputed by the official IUPAC
/// InChI library in the gate (`tests/native_identity.rs`) and must
/// reproduce the registry's `canonical_key` exactly. Species without a
/// molecular structure identity (minerals by formula unit, enzymes,
/// aromatic dyes awaiting kekulisation care) join as their SMILES are
/// curated.
pub const CURATED_STRUCTURES: &[(&str, &str)] = &[
    // --- small molecules & gases ---
    ("water", "O"),
    ("H2O2", "OO"),
    ("CO2", "O=C=O"),
    ("SO2", "O=S=O"),
    ("NH3", "N"),
    ("NH2Cl", "ClN"),
    ("O2", "O=O"),
    ("H2", "[H][H]"),
    ("N2", "N#N"),
    ("Cl2", "ClCl"),
    // --- acids ---
    ("HCl", "Cl"),
    ("H2SO4", "OS(=O)(=O)O"),
    ("H3PO4", "OP(=O)(O)O"),
    ("H4SiO4", "O[Si](O)(O)O"),
    ("HF", "F"),
    ("CH3COOH", "CC(=O)O"),
    // EXP-39's primary standard: the diacid whose two carboxyls are
    // bonded straight to each other, which is why it is a reductant.
    ("H2C2O4", "OC(=O)C(=O)O"),
    // --- bases ---
    ("NaOH", "[Na+].[OH-]"),
    ("Ca(OH)2", "O[Ca]O"),
    ("Mg(OH)2", "O[Mg]O"),
    ("Zn(OH)2", "O[Zn]O"),
    ("Fe(OH)2", "O[Fe]O"),
    ("Fe(OH)3", "O[Fe](O)O"),
    // --- organic solvents ---
    ("ethanol", "CCO"),
    ("methanol", "CO"),
    ("propanone", "CC(C)=O"),
    ("hexane", "CCCCCC"),
    ("ethyl_acetate", "CCOC(C)=O"),
    // WS-E (2026-12-04): Fischer esterification of methanol names its
    // ester; cyclohexene is the alkene of the bromine-water test.
    ("methyl_acetate", "COC(C)=O"),
    ("cyclohexene", "C1CCC=CC1"),
    ("styrene", "C=Cc1ccccc1"),
    ("Br2", "BrBr"),
    ("dibromocyclohexane", "BrC1CCCCC1Br"),
    ("styrene_dibromide", "BrCC(Br)c1ccccc1"),
    // The shelf's simple alcohols and acids and the esters they give.
    ("propan_1_ol", "CCCO"),
    ("butan_1_ol", "CCCCO"),
    ("butan_2_ol", "CCC(C)O"),
    ("pentan_1_ol", "CCCCCO"),
    ("propanoic_acid", "CCC(=O)O"),
    ("butanoic_acid", "CCCC(=O)O"),
    ("isopropyl_acetate", "CC(C)OC(C)=O"),
    ("propyl_acetate", "CCCOC(C)=O"),
    ("butyl_acetate", "CCCCOC(C)=O"),
    ("pentyl_acetate", "CCCCCOC(C)=O"),
    ("isoamyl_acetate", "CC(C)CCOC(C)=O"),
    ("ethyl_formate", "CCOC=O"),
    ("ethyl_propanoate", "CCOC(=O)CC"),
    ("isopropanol", "CC(C)O"),
    ("salicylic_acid", "OC(=O)c1ccccc1O"),
    ("methyl_salicylate", "COC(=O)c1ccccc1O"),
    // --- monatomic ions ---
    ("Na+", "[Na+]"),
    ("K+", "[K+]"),
    ("Br-", "[Br-]"),
    // Iodide (PubChem CID 30165) joins with the iodide/thiosulfate lane.
    ("I-", "[I-]"),
    ("Cl-", "[Cl-]"),
    ("Ca+2", "[Ca+2]"),
    ("Mg+2", "[Mg+2]"),
    ("Sr+2", "[Sr+2]"),
    ("Ag+", "[Ag+]"),
    ("Cu+2", "[Cu+2]"),
    ("Cu+1", "[Cu+1]"),
    ("Fe+2", "[Fe+2]"),
    ("Fe+3", "[Fe+3]"),
    ("Zn+2", "[Zn+2]"),
    ("Mn+2", "[Mn+2]"),
    // --- polyatomic ions ---
    ("CH3COO-", "CC(=O)[O-]"),
    ("NO3-", "[O-][N+](=O)[O-]"),
    ("SO4-2", "[O-]S(=O)(=O)[O-]"),
    ("HCO3-", "OC([O-])=O"),
    ("H2PO4-", "OP(=O)(O)[O-]"),
    // The bleach couple. Worth having in the gate rather than trusting the
    // fetched records: hypochlorite's key is NOT its acid's with the last
    // character changed — PubChem writes it as a charged skeleton, so the
    // first block differs and the suffix stays -N — and that is exactly the
    // shape of mistake a look at the acetate and lactate pairs invites.
    // Recomputing both from these SMILES is what makes the two rows in
    // `data/registry/registry-source-v1.json` checkable instead of quoted.
    ("ClO-", "[O-]Cl"),
    ("HClO", "OCl"),
    // The borate couple, and the same trap wearing different clothes.
    // Boric acid is KGBXLFKZBHKPEV-UHFFFAOYSA-N and dihydrogenborate is
    // URSLCTBXQMKCFE-UHFFFAOYSA-N: a DIFFERENT first block, because
    // PubChem writes the anion as a charged skeleton (`/q-1`) rather than
    // as the acid plus a `/p-1` layer. Both records were fetched (CID 7628
    // and CID 4035503) before either key was written down, and recomputing
    // them here is what turns the two registry rows into claims this gate
    // can check.
    ("H3BO3", "OB(O)O"),
    ("H2BO3-", "OB(O)[O-]"),
    // --- metals & non-metal elements ---
    // CAP-13 spike (2026-08-30): the bare bracket atoms joined once the
    // bridge stopped going through a V2000 molfile, which had no way to
    // say "this atom has no hydrogens" and turned them into MgH2, PbH2,
    // methane and hydrogen sulfide.
    ("Al", "[Al]"),
    ("Mg", "[Mg]"),
    ("Pb", "[Pb]"),
    ("C", "[C]"),
    ("S", "[S]"),
    ("Cu", "[Cu]"),
    ("Zn", "[Zn]"),
    ("Ag", "[Ag]"),
    ("Fe", "[Fe]"),
    // --- binary compounds & oxides ---
    ("NaCl", "[Na+].[Cl-]"),
    ("KCl", "[K+].[Cl-]"),
    ("AgCl", "[Ag+].[Cl-]"),
    ("CaO", "[Ca]=O"),
    ("MgO", "[Mg]=O"),
    ("CuO", "[Cu]=O"),
    ("MnO2", "O=[Mn]=O"),
    // --- salts ---
    ("NaOAc", "[Na+].CC(=O)[O-]"),
    ("NaOCl", "[Na+].[O-]Cl"),
    ("NaHCO3", "[Na+].OC([O-])=O"),
    ("Na2CO3", "[Na+].[Na+].[O-]C([O-])=O"),
    // Sodium sulfide: PubChem CID 14804, StdInChI 1S/2Na.S/q2*+1;-2.
    ("Na2S", "[Na+].[Na+].[S-2]"),
    ("Na2SO3", "[Na+].[Na+].[O-]S([O-])=O"),
    ("Na2S2O3", "[Na+].[Na+].[O-]S(=O)(=O)[S-]"),
    // The anion the bench now books dissolved hypo as, and the
    // conjugate-base trap in a third shape. PubChem's `thiosulfate` BY
    // NAME is the monoanion HS2O3- at -M (CID 439208); the dianion is CID
    // 1084 and takes -L, and here the first block IS shared with the acid
    // rather than different from it - the opposite of the hypochlorite
    // pair above. Neither pattern generalises, so both were fetched.
    ("S2O3-2", "[O-]S(=O)(=O)[S-]"),
    // Tetrathionate, the iodometric titration product (PubChem CID 4657547,
    // fetched by `tetrathionate(2-)`, -L suffix).
    ("S4O6-2", "[O-]S(=O)(=O)SSS(=O)(=O)[O-]"),
    // Sulfite's conjugate pair, both halves of the element the sulfite
    // borrow adds. The two keys share their first block and differ only in
    // the suffix letter - -L for the dianion, -M for the monoanion - which
    // is thiosulfate's pattern and the OPPOSITE of hypochlorite's, where
    // the acid and the anion differ in the first block. Neither pattern
    // generalises, so both were fetched from PubChem rather than one
    // derived from the other: CID 1099 for `SO3-2` and CID 104748 for
    // `HSO3-`. Asking for the bare name `sulfite` returns the DIANION
    // here, where the same question about thiosulfate returned the
    // monoanion - one more reason the suffix is never assumed.
    ("SO3-2", "[O-]S(=O)[O-]"),
    ("HSO3-", "OS(=O)[O-]"),
    ("AgNO3", "[Ag+].[O-][N+](=O)[O-]"),
    ("NaNO3", "[Na+].[O-][N+](=O)[O-]"),
    ("KNO3", "[K+].[O-][N+](=O)[O-]"),
    ("CaCl2", "[Ca+2].[Cl-].[Cl-]"),
    ("CaCO3", "[Ca+2].[O-]C([O-])=O"),
    ("MgSO4", "[Mg+2].[O-]S(=O)(=O)[O-]"),
    ("gypsum", "[Ca+2].[O-]S(=O)(=O)[O-].O.O"),
    ("CuSO4", "[Cu+2].[O-]S(=O)(=O)[O-]"),
    ("KMnO4", "[K+].[O-][Mn](=O)(=O)=O"),
    ("FeSO4", "[Fe+2].[O-]S(=O)(=O)[O-]"),
    ("ZnSO4", "[Zn+2].[O-]S(=O)(=O)[O-]"),
    // --- EXP-13: vitamin C iodine assay ---
    ("ascorbic_acid", "OCC(O)C1OC(=O)C(O)=C1O"),
    ("I2", "II"),
    ("dehydroascorbic_acid", "OCC(O)C1OC(=O)C(=O)C1=O"),
    ("HI", "I"),
    // --- EXP-14: amylase/starch hydrolysis ---
    ("maltose", "OCC1OC(OC2C(O)C(O)C(O)OC2CO)C(O)C(O)C1O"),
    // --- EXP-50: mechanistic selectivity (SN1/SN2/E1/E2) ---
    ("bromoethane", "CCBr"),
    ("tert_butyl_bromide", "CC(C)(C)Br"),
    ("NaBr", "[Na+].[Br-]"),
    ("ethene", "C=C"),
    ("tert_butanol", "CC(C)(C)O"),
    ("isobutylene", "CC(C)=C"),
    ("HBr", "Br"),
    // --- EXP-43: iodine-clock kinetics ---
    ("KI", "[K+].[I-]"),
    ("KIO3", "[K+].[O-][I](=O)=O"),
    ("NaHSO3", "[Na+].OS([O-])=O"),
    ("NaHSO4", "[Na+].OS(=O)(=O)[O-]"),
    // --- BRD-012.S02: school-essential salts and the barium pair ---
    ("NH4Cl", "[NH4+].[Cl-]"),
    ("NH4+", "[NH4+]"),
    ("FeCl3", "[Fe+3].[Cl-].[Cl-].[Cl-]"),
    ("Na2SO4", "[Na+].[Na+].[O-]S(=O)(=O)[O-]"),
    ("BaCl2", "[Ba+2].[Cl-].[Cl-]"),
    ("Ba(OH)2", "O[Ba]O"),
    ("Ba+2", "[Ba+2]"),
    ("BaSO4", "[Ba+2].[O-]S(=O)(=O)[O-]"),
    // --- indicator dyes ---
    // The registry's phenolphthalein is the closed lactone; the earlier
    // deferral blamed kekulisation, but the SMILES was the open acid form.
    (
        "phenolphthalein",
        "OC1=CC=C(C=C1)C1(OC(=O)C2=CC=CC=C12)C1=CC=C(O)C=C1",
    ),
    // --- BRD-012.S03: the food-chemistry tranche ---
    //
    // These structures deliberately carry the D configuration while leaving
    // the anomeric centre unspecified. The official InChI route preserves
    // those configured tetrahedral centres, so the registry keys distinguish
    // D from L without pretending to choose alpha or beta. Glucose and
    // fructose also remain distinct structural isomers.
    ("glucose", "OC[C@H]1OC(O)[C@H](O)[C@@H](O)[C@@H]1O"),
    ("fructose", "OCC1(O)OC[C@@H](O)[C@@H](O)[C@@H]1O"),
    // Malic acid is deliberately flat: fruit malic acid is L-(-) and
    // food-grade malic acid is the DL racemate, and the registry claims
    // neither. Citric acid has no stereocentre at all, so nothing is
    // being given up there.
    ("malic_acid", "OC(=O)CC(O)C(=O)O"),
    ("citric_acid", "OC(=O)CC(O)(CC(=O)O)C(=O)O"),
    ("C6H5O7-3", "[O-]C(=O)CC(O)(CC(=O)[O-])C(=O)[O-]"),
    // Cellulose is deliberately absent: (C6H10O5)n is not a molecule, so
    // it has no structural identity to curate and asserts no InChIKey —
    // the same position starch already holds.
];

/// Result of cross-validating one species' InChIKey.
#[derive(Debug, Clone, serde::Serialize)]
pub struct InchiValidation {
    pub species_key: String,
    pub smiles: String,
    pub chematic_inchikey: Option<String>,
    #[cfg(feature = "native-inchi")]
    pub native_inchikey: Option<String>,
    pub match_status: MatchStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStatus {
    /// Both implementations agree.
    Match,
    /// Only one implementation produced a result.
    Partial,
    /// Both produced results but they disagree.
    Mismatch,
    /// Neither produced a result.
    BothFailed,
}

/// Standard InChIKey hashed by the official IUPAC library directly from an
/// InChI string, with no structure round-trip in between.
///
/// BRD-010 uses this to separate two very different questions about an
/// imported record: "is the upstream record internally consistent — does its
/// own published key hash from its own published InChI?" (this function) and
/// "does re-deriving the key from the structure reproduce it?"
/// ([`native_inchikey_from_smiles`]). Only the first is a claim about the
/// source.
#[cfg(feature = "native-inchi")]
pub fn native_inchikey_from_inchi(inchi: &str) -> Result<String, crate::OrgError> {
    inchi::inchikey(inchi).map_err(|e| crate::OrgError::InchiFailed(format!("InChIKey: {e}")))
}

/// Standard InChIKey from the official IUPAC library. This is the
/// identity authority; chematic's own key is a canonical key of a
/// different algorithm and is expected to differ (adopting the official
/// key everywhere is the rest of CAP-13).
///
/// The structure is handed to the library through its own 0D input
/// rather than a molfile — see [`crate::native_inchi`] for why the
/// molfile detour could not carry a bare metal atom, an isotope, or any
/// stereocentre.
#[cfg(feature = "native-inchi")]
pub fn native_inchikey_from_smiles(smiles: &str) -> Result<String, crate::OrgError> {
    crate::native_inchi::native_inchikey_from_smiles(smiles)
}

/// The bridge CAP-13 shipped first: chematic's V2000 molfile writer, then
/// the official library's molfile reader. Kept because the gate's
/// before/after table is the evidence that replacing it was necessary —
/// see `tests/native_identity.rs`. Not the identity authority.
#[cfg(feature = "native-inchi")]
pub fn molfile_route_inchikey_from_smiles(smiles: &str) -> Result<String, crate::OrgError> {
    let mol = chematic::smiles::parse(smiles)
        .map_err(|e| crate::OrgError::InchiFailed(format!("SMILES parse: {e}")))?;
    let molfile = chematic::mol::write_mol(&mol, &chematic::mol::MolMetadata::default());
    let out = inchi::from_molfile(&molfile, ())
        .map_err(|e| crate::OrgError::InchiFailed(format!("official InChI: {e}")))?;
    inchi::inchikey(out.inchi()).map_err(|e| crate::OrgError::InchiFailed(format!("InChIKey: {e}")))
}

/// Cross-validate a SMILES string against both InChI implementations.
pub fn validate_smiles(species_key: &str, smiles: &str) -> InchiValidation {
    // Pure-Rust path (chematic)
    let chematic_key = {
        let mol = chematic::smiles::parse(smiles).ok();
        mol.and_then(|m| {
            let inchi_str = chematic::inchi::inchi(&m);
            if inchi_str.is_empty() {
                None
            } else {
                Some(chematic::inchi::inchi_key(&inchi_str))
            }
        })
    };

    #[cfg(feature = "native-inchi")]
    let native_key = native_inchikey_from_smiles(smiles).ok();

    #[cfg(not(feature = "native-inchi"))]
    let native_key: Option<String> = None;

    let status = match (&chematic_key, &native_key) {
        (Some(a), Some(b)) if a == b => MatchStatus::Match,
        (Some(_), Some(_)) => MatchStatus::Mismatch,
        (Some(_), None) | (None, Some(_)) => MatchStatus::Partial,
        (None, None) => MatchStatus::BothFailed,
    };

    InchiValidation {
        species_key: species_key.to_string(),
        smiles: smiles.to_string(),
        chematic_inchikey: chematic_key,
        #[cfg(feature = "native-inchi")]
        native_inchikey: native_key,
        match_status: status,
    }
}

/// Validate all curated registry species.
pub fn validate_registry() -> Vec<InchiValidation> {
    CURATED_STRUCTURES
        .iter()
        .map(|(key, smiles)| validate_smiles(key, smiles))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn water_validates() {
        let result = validate_smiles("water", "O");
        assert!(
            result.chematic_inchikey.is_some(),
            "chematic should produce InChIKey for water"
        );
        // Without native-inchi the status is Partial (chematic only).
        // With native-inchi it is Mismatch, and that is *correct*:
        // chematic's canonical key is not the standard InChIKey. The
        // standard-identity contract lives in tests/native_identity.rs.
        assert_ne!(result.match_status, MatchStatus::BothFailed);
    }

    #[test]
    fn registry_cross_validation_runs() {
        let results = validate_registry();
        assert!(results.len() >= 65, "should validate all curated species");

        // chematic's canonical key is not the standard InChIKey, so with
        // the official library attached a Mismatch is the *expected*
        // status — the standard-identity contract lives in
        // tests/native_identity.rs, where the official key must equal
        // the registry's curated canonical_key. Here we only require
        // that every species yields a chematic key at all.
        assert!(
            results.iter().all(|r| r.chematic_inchikey.is_some()),
            "chematic failed to produce a key for: {:?}",
            results
                .iter()
                .filter(|r| r.chematic_inchikey.is_none())
                .map(|r| &r.species_key)
                .collect::<Vec<_>>()
        );
    }
}
