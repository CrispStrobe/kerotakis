//! The phreeqc stack hands the core crystallisation ledger the SAME
//! dissolution enthalpy its own heat balance charges (#867 `solid_route`),
//! so crystallisation heat and dissolution heat cannot disagree.

use kerotakis_core::crystallisation;
use kerotakis_phreeqc::enthalpy;

#[test]
fn constructing_the_stack_registers_the_routed_dissolution_pricer() {
    let _stack = kerotakis_phreeqc::PhreeqcEquilibrator::new();
    // KNO3 has no curated registry enthalpy; its price is #867's reviewed
    // llnl.dat Niter reference (-delta_H 35.4794 kJ/mol).
    let kno3 = crystallisation::dissolution_enthalpy_kj("KNO3").expect("KNO3 priced");
    assert!((kno3 - 35.4794).abs() < 0.05, "{kno3}");
    assert_eq!(Some(kno3), enthalpy::dissolution_enthalpy_kj("KNO3"));
    // A curated salt comes back as its registry enthalpy of dissolution.
    let nacl = enthalpy::dissolution_enthalpy_kj("NaCl").expect("NaCl priced");
    assert!((nacl - 3.88).abs() < 1e-6, "{nacl}");
    // Nothing is invented for an unpriced solid.
    assert!(enthalpy::dissolution_enthalpy_kj("sucrose").is_none());
}

/// With the routed price in place, a dose of cooling along the Berkeley curve
/// releases crystallisation heat at that price.
#[test]
fn the_curve_mechanism_charges_the_routed_price() {
    use kerotakis_core::*;
    let _stack = kerotakis_phreeqc::PhreeqcEquilibrator::new();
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
    v.set_solution_heat(hmix::settled_heat(&v).unwrap());
    let standard = Kelvin::STANDARD.0;
    let warmth = |v: &Vessel| v.energy_between(standard, v.temperature.0) + v.excess_enthalpy_j;
    let mut end = v.clone();
    end.temperature = Kelvin(v.temperature_after(-12_000.0));
    let moles: f64 = hmix::let_crystals_out(&mut end)
        .iter()
        .map(|out| out.moles.0)
        .sum();
    let price = enthalpy::dissolution_enthalpy_kj("KNO3").unwrap();
    let paid = warmth(&v) - warmth(&end) + moles * price * 1000.0;
    assert!((paid - 12_000.0).abs() < 1e-3, "{paid}");
    assert!((289.0..294.0).contains(&end.temperature.0), "{end:?}");
}
