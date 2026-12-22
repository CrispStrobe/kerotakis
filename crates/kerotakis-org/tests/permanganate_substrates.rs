//! The permanganate substrate table lives in `kerotakis-core`, which cannot
//! see structures. Here it is held to them: every curated structure with an
//! aliphatic C-OH group has an entry, and every entry with a structure has
//! the group.

use kerotakis_core::permanganate::{Rate, SUBSTRATES};
use kerotakis_org::groups::perceive_groups;
use kerotakis_org::inchi_validate::CURATED_STRUCTURES;

fn has_alcohol(smiles: &str) -> bool {
    perceive_groups(smiles).iter().any(|g| g.name == "alcohol")
}

#[test]
fn every_curated_alcohol_and_sugar_is_a_permanganate_substrate() {
    let alcohols: Vec<&str> = CURATED_STRUCTURES
        .iter()
        .filter(|(_, smiles)| has_alcohol(smiles))
        .map(|(key, _)| *key)
        .collect();
    assert!(alcohols.contains(&"glucose") && alcohols.contains(&"ethanol"));
    for key in &alcohols {
        assert!(
            SUBSTRATES.iter().any(|s| s.species == *key),
            "{key} has a C-OH group and no entry in permanganate::SUBSTRATES"
        );
    }
    for substrate in SUBSTRATES {
        if let Some((_, smiles)) = CURATED_STRUCTURES
            .iter()
            .find(|(key, _)| *key == substrate.species)
        {
            assert!(has_alcohol(smiles), "{}", substrate.species);
        }
    }
}

#[test]
fn every_entry_names_a_registry_species_and_an_existing_row() {
    for substrate in SUBSTRATES {
        assert!(
            kerotakis_core::species::lookup_key(substrate.species).is_some(),
            "{}",
            substrate.species
        );
        if let Rate::Measured(id) | Rate::Estimated(id) = substrate.rate {
            let row = kerotakis_core::kinetics::lookup(id).expect("a rate row");
            assert!(row.reactants().any(|t| t.species == substrate.species));
        }
    }
}
