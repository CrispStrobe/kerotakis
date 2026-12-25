//! Its own test binary on purpose: no dissolution pricer is registered
//! here, so the registry's curated `dissolution_enthalpy_kj` is the only
//! price — and KNO3 has none on main. A curve salt without a price must
//! stay dissolved rather than crystallise heat-free.

use kerotakis_core::*;
use kerotakis_core::{crystallisation, hmix};

#[test]
fn a_curve_salt_with_no_priced_dissolution_heat_refuses() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(
        SpeciesId::new("water"),
        Moles(2.775_464_890_369_136_6),
        Phase::Liquid,
    );
    v.deposit(
        SpeciesId::new("K+"),
        Moles(0.296_726_513_107_399_17),
        Phase::Aqueous,
    );
    v.deposit(
        SpeciesId::new("NO3-"),
        Moles(0.296_726_513_107_399_17),
        Phase::Aqueous,
    );
    v.temperature = Kelvin(321.76);
    assert!(crystallisation::dissolution_enthalpy_kj("KNO3").is_none());
    v.temperature = Kelvin(v.temperature_after(-12_000.0));
    let chilled = v.clone();
    assert!(hmix::let_crystals_out(&mut v).is_empty());
    assert_eq!(v.contents, chilled.contents);
    assert_eq!(v.temperature, chilled.temperature);
}
