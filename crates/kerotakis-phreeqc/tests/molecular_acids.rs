//! Carboxylic acids that dissolve as molecules: either their protons are in
//! the pH, or the bench says that they are not. A silent 7.00 is neither.

use kerotakis_core::species::{all_species, Phase};
use kerotakis_phreeqc::derived;

#[test]
fn every_acid_that_can_be_poured_is_speciated_or_named() {
    let silent: Vec<_> = all_species()
        .into_iter()
        .filter(|s| s.name.contains("acid") && !s.formula.contains(['+', '-']))
        .filter(|s| {
            s.standard_phase != Phase::Solid
                || s.dissolves_without_speciation
                || s.aqueous_solubility_at(298.15).is_some_and(|g| g >= 1.0)
        })
        // A lactone: the oxidised form of ascorbic acid has no acid proton
        // in the bench range, whatever its name says.
        .filter(|s| s.key != "dehydroascorbic_acid")
        .filter(|s| derived::role(s.key).is_none())
        .filter(|s| !derived::UNSPECIATED_ACIDS.iter().any(|(k, _)| *k == s.key))
        .map(|s| s.key)
        .collect();
    assert!(silent.is_empty(), "{silent:?} would leave water at pH 7.00");
}
