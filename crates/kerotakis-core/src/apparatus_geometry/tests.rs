use super::*;
use crate::vessel::VesselId;

#[test]
fn cardboard_cover_soaks_through_over_time() {
    let mut v = Vessel::new(VesselId(0), "inverted_tube");
    v.deposit(SpeciesId::new("water"), Moles(1.1), Phase::Liquid);
    set_porous_cover(&mut v, "cardboard", 10.0);
    assert!(clauses(&v)
        .iter()
        .any(|p| p.key == "look.inverted-tube-cardboard"));
    let mut events = Vec::new();
    after_step(
        std::slice::from_mut(&mut v),
        &Operator::Wait { seconds: 12.0 },
        &[],
        &mut events,
    );
    assert!(clauses(&v)
        .iter()
        .any(|p| p.key == "look.inverted-cover-soak-failure"));
}

#[test]
fn inverted_water_column_rise_uses_pressure_drop() {
    let mut v = Vessel::new(VesselId(0), "inverted_tube");
    v.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
    v.headspace = Headspace::Sealed {
        volume: crate::Liters(0.060),
    };
    v.deposit(SpeciesId::new("N2"), Moles(1.9e-3), Phase::Gas);
    v.pressure = crate::Pascal(80_000.0);
    assert!(clauses(&v)
        .iter()
        .any(|p| p.key == "look.inverted-tube-water-level-rise"));
}

#[test]
fn transient_oil_dispersion_recoalesces_on_wait() {
    let mut v = Vessel::new(VesselId(0), "tube");
    v.deposit(SpeciesId::new("water"), Moles(0.28), Phase::Liquid);
    v.unresolved_materials
        .push(crate::vessel::UnresolvedMaterialPortion {
            material: "vegetable_oil".into(),
            recipe_id: "household/vegetable-oil-surrogate".into(),
            recipe_version: 1,
            basis: crate::material::MaterialBasis::MassFraction,
            amount: 1.84,
            protein_denatured_fraction: 0.0,
            protein_extracted_fraction: 0.0,
            enzyme_hydrolysis: None,
        });
    let mut events = Vec::new();
    after_step(
        std::slice::from_mut(&mut v),
        &Operator::Stir {
            vessel: VesselId(0),
            rpm: 500.0,
            seconds: 10.0,
        },
        &[],
        &mut events,
    );
    assert!(clauses(&v)
        .iter()
        .any(|p| p.key == "look.oil-temporary-dispersion"));
    after_step(
        std::slice::from_mut(&mut v),
        &Operator::Wait { seconds: 90.0 },
        &[],
        &mut events,
    );
    assert!(clauses(&v)
        .iter()
        .any(|p| p.key == "look.oil-droplets-rise"));
}
