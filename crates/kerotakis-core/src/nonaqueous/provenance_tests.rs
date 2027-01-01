use super::*;
use crate::VesselId;

fn ethanol() -> Vessel {
    let mut vessel = Vessel::new(VesselId(0), "provenance");
    vessel.deposit(SpeciesId::new("ethanol"), Moles(1.0), Phase::Liquid);
    vessel
}

#[test]
fn every_unvalidated_pair_reports_one_boundary_for_split_phases() {
    assert_eq!(ORGANIC_SOLUBILITY.len(), 66);
    assert_eq!(
        ORGANIC_SOLUBILITY
            .iter()
            .filter(|row| row.provenance == SolubilityProvenance::Withdrawn)
            .count(),
        64
    );
    assert_eq!(
        ORGANIC_SOLUBILITY
            .iter()
            .filter(|row| row.provenance == SolubilityProvenance::EditorialEstimate)
            .count(),
        1
    );
    for row in ORGANIC_SOLUBILITY
        .iter()
        .filter(|row| row.provenance != SolubilityProvenance::Measured)
    {
        let mut vessel = Vessel::new(VesselId(0), "all legacy pairs");
        vessel.deposit(SpeciesId::new(row.solvent), Moles(1.0), Phase::Liquid);
        vessel.deposit(SpeciesId::new(row.solute), Moles(0.001), Phase::Solid);
        vessel.deposit(SpeciesId::new(row.solute), Moles(0.001), Phase::Liquid);
        let events = solubility_boundaries(&vessel, row.solvent);
        let expected_key = match row.provenance {
            SolubilityProvenance::Withdrawn => "not-modeled.withdrawn-organic-solubility",
            SolubilityProvenance::EditorialEstimate => "not-modeled.editorial-organic-solubility",
            SolubilityProvenance::Measured => unreachable!(),
        };
        assert_eq!(events.len(), 1, "{} in {}", row.solute, row.solvent);
        assert!(matches!(&events[0], Event::NotYetModeled {
                cause: crate::ops::NotModelledCause::ModelBoundary, reason: Some(reason), ..
            } if reason.key == expected_key
                && reason.render(Locale::parse("de")) != reason.render(Locale::EN)
                && reason.render(Locale::parse("fr")) != reason.render(Locale::EN)
                && reason.text_slot("solute") == Some(row.solute)
                && reason.text_slot("solvent") == Some(row.solvent)));
    }
}

#[test]
fn liquid_only_residue_still_reports_and_inert_metal_does_not() {
    let mut vessel = ethanol();
    vessel.deposit(SpeciesId::new("NaCl"), Moles(0.001), Phase::Liquid);
    let mut solver = NonAqueousEquilibrator;
    assert!(solver.applies(&vessel));
    let before = vessel.contents.clone();
    assert_eq!(solver.equilibrate(&mut vessel).unwrap().len(), 1);
    assert_eq!(vessel.contents, before);
    let mut metal = ethanol();
    metal.deposit(SpeciesId::new("Zn"), Moles(0.001), Phase::Solid);
    assert!(solubility_boundaries(&metal, "ethanol").is_empty());
    assert!(matches!(
        &solver.equilibrate(&mut metal).unwrap()[0],
        Event::InertInSolvent { .. }
    ));
}

#[test]
fn curated_boundary_survives_complete_reagent_consumption() {
    let mut vessel = ethanol();
    vessel.deposit(SpeciesId::new("NaCl"), Moles(0.001), Phase::Liquid);
    vessel.deposit(SpeciesId::new("AgNO3"), Moles(0.001), Phase::Liquid);
    let events = crate::curated::CuratedEquilibrator
        .equilibrate(&mut vessel)
        .unwrap();
    assert_eq!(vessel.moles_of(&SpeciesId::new("NaCl")).0, 0.0);
    assert_eq!(vessel.moles_of(&SpeciesId::new("AgNO3")).0, 0.0);
    assert_eq!(vessel.moles_of(&SpeciesId::new("AgCl")).0, 0.001);
    let reaction_index = events
        .iter()
        .position(|event| matches!(event, Event::ReactionOccurred { .. }))
        .unwrap();
    assert_eq!(
        events[..reaction_index]
            .iter()
            .filter(|event| matches!(event, Event::NotYetModeled { .. }))
            .count(),
        2
    );
}
