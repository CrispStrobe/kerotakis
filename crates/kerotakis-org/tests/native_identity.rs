//! CAP-13's contract: the registry's curated InChIKeys are recomputed
//! by the official IUPAC InChI library from a curated structure and
//! must match — a mismatch is a curation bug and fails the build.
//!
//! First tranche: every species with a hand-pinned SMILES below. The
//! count is pinned so the tranche can only grow deliberately; species
//! without a structural identity (minerals by formula unit, enzymes,
//! indicator dyes awaiting kekulisation care) join as their SMILES are
//! curated.

#![cfg(feature = "native-inchi")]

use kerotakis_core::species::{self, SpeciesId};
use kerotakis_org::inchi_validate::native_inchikey_from_smiles;

use kerotakis_org::inchi_validate::CURATED_STRUCTURES;

#[test]
fn registry_inchikeys_are_recomputed_and_match() {
    let mut failures = Vec::new();
    for (id, smiles) in CURATED_STRUCTURES {
        let expected = species::lookup(&SpeciesId::new(id))
            .unwrap_or_else(|| panic!("{id} must be in the registry"))
            .inchikey;
        match native_inchikey_from_smiles(smiles) {
            Ok(key) if key == expected => {}
            Ok(key) => failures.push(format!(
                "{id}: registry says {expected}, official InChI computes {key} from {smiles}"
            )),
            Err(e) => failures.push(format!("{id}: could not compute from {smiles}: {e}")),
        }
    }
    assert!(
        failures.is_empty(),
        "curation bugs — the registry key is not the identity of the \
         curated structure:\n{}",
        failures.join("\n")
    );
}

#[test]
fn the_tranche_only_grows_deliberately() {
    assert_eq!(
        CURATED_STRUCTURES.len(),
        // EXP-50 adds bromide/HBr/NaBr plus five selectivity substrates and
        // products; EXP-30 adds the four qualitative-analysis hydroxides;
        // BRD-012.S02 adds the three P0 school salts (NH4Cl, FeCl3,
        // Na2SO4) with the ammonium ion the databases book them against,
        // and the gated barium tranche (BaCl2, Ba(OH)2, Ba+2, BaSO4). The
        // CAP-13 spike adds the four bare bracket atoms the molfile bridge
        // could not spell (Mg, Pb, C, S) and phenolphthalein, whose
        // deferral was a wrong curated SMILES rather than a kekulisation
        // problem — see provenance/cap-13-chematic-molfile-spike.md.
        // EXP-39 adds oxalic acid, the permanganate titration's primary
        // standard. BRD-012.S03 then adds the food-chemistry tranche:
        // glucose and
        // fructose (D-configured, anomer unspecified), malic and citric
        // acid, and the citrate ion minteq.v4 books dissolved citrate
        // back as. Cellulose deliberately joins none of them — a polymer
        // has no molecular structure to curate. The hypochlorite work adds
        // `ClO-` and `HClO`, and they are here rather than deferred
        // BECAUSE of the trap they carry: hypochlorite's key is not its
        // acid's with the last character changed, which is what the
        // acetate and lactate pairs in this registry invite you to assume.
        // PubChem writes the anion as a charged skeleton, so the first
        // block differs and the suffix stays -N. Recomputing both from
        // their SMILES is what makes the registry rows checkable rather
        // than quoted. Three more rows join for that reason, and between
        // them they show the trap has no single shape. The borate pair,
        // `H3BO3` and `H2BO3-`: dihydrogenborate's first block is
        // URSLCTBXQMKCFE and boric acid's is KGBXLFKZBHKPEV, so the anion
        // is again NOT the acid's key with a character changed. And
        // `S2O3-2`, which fails the other way: PubChem's `thiosulfate` BY
        // NAME is the monoanion at -M while the dianion this bench books
        // is -L, and there the two first blocks ARE shared with the acid.
        // Two pairs, two opposite patterns, and no way to infer either
        // from the other - so every key is fetched and every one is
        // recomputed here.
        //
        // 113 -> 115 for sulfite's conjugate pair, `SO3-2` and `HSO3-`,
        // added with the borrow of llnl's `SO3-2 + H+ = HSO3-`. It is a
        // THIRD reading of the same trap: these two share their first
        // block, LSNNMFCWUKXFEE, and differ only in the suffix, which is
        // the thiosulfate pattern - but PubChem's bare name `sulfite`
        // returns the DIANION where `thiosulfate` returned the monoanion,
        // so even within one pattern the lookup does not behave the same
        // way twice. Both keys fetched (CID 1099 and CID 104748), neither
        // inferred from the other.
        //
        // 115 -> 117 for `I-` and `S4O6-2`, the iodide/thiosulfate lane:
        // both keys fetched from PubChem (CID 30165, CID 4657547).
        //
        // 117 -> 118 for `Na2S`, the reduced-sulfur lane: key
        // GRVFOGOEDUUMBP-UHFFFAOYSA-N fetched from PubChem (CID 14804).
        // Its booking ion `HS-` is an aqueous-basis row with no InChIKey,
        // as `SCN-` is, so it joins no tranche.
        //
        // 118 -> 120 for `methyl_acetate` and `cyclohexene` (WS-E): bulk
        // rows that reaction families must name; keys PubChem CID 6584
        // and CID 8079, recomputed here.
        //
        // 120 -> 132 for the esterification family, which refused an
        // alcohol or acid whose structure or ester nobody had curated:
        // isopropanol, 1-propanol, 1-butanol and 1-pentanol with their
        // acetates, propanoic acid with its ethyl ester, and salicylic
        // acid with its methyl ester (oil of wintergreen).
        //
        // 132 -> 136 for four more of that family: 2-butanol, butanoic
        // acid, isoamyl acetate and ethyl formate.
        //
        // 136 -> 138 for silicic acid, which books dissolved silica, and for
        // dissolved hydrogen fluoride.
        //
        // 138 -> 142 for bromine on double bonds: bromine, styrene and the two
        // dibromides, whose keys are PubChem's.
        142,
        "structures were added or removed — update this pin and say why \
         in the same commit"
    );
}

/// The aluminium correction, shown rather than asserted. The key the
/// registry carried until 2026-08-30 is the one the *hydride* has — which
/// is why nothing caught it: the identity gate reached the InChI library
/// through a V2000 molfile that could not say a bracket atom has no
/// hydrogens, so it recomputed AlH3 from `[Al]` and the two wrong answers
/// agreed with each other.
#[test]
fn the_aluminium_key_the_registry_used_to_carry_is_alumane() {
    assert_eq!(
        native_inchikey_from_smiles("[AlH3]").expect("alumane"),
        "AZDRQVAHHNSJOQ-UHFFFAOYSA-N",
        "the retired key is alumane's"
    );
    assert_eq!(
        native_inchikey_from_smiles("[Al]").expect("aluminium"),
        "XAGFODPZIPBFFR-UHFFFAOYSA-N",
        "the metal's own key (PubChem CID 5359268)"
    );
}
