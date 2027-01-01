use super::*;
use crate::units::{Kelvin, Liters};
use crate::vessel::{Headspace, VesselId};

fn sealed_jar(headspace_l: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "jar");
    v.headspace = Headspace::Sealed {
        volume: Liters(headspace_l),
    };
    v
}

#[test]
fn only_species_the_registry_does_not_carry_as_gas_qualify() {
    assert!(
        coefficient_for("NH3").is_some(),
        "ammonia solution partitions"
    );
    for gas in ["CO2", "CO2(aq)", "O2", "N2", "H2"] {
        assert!(
            coefficient_for(gas).is_none(),
            "{gas} arrives as a gas and is PHREEQC's to dissolve"
        );
    }
    assert!(coefficient_for("water").is_none());
    assert!(coefficient_for("NaCl").is_none());
}

#[test]
fn ammonia_in_a_sealed_jar_reaches_the_headspace() {
    let mut v = sealed_jar(0.5);
    v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
    let parts = partitions(&v);
    assert_eq!(parts.len(), 1);
    let p = &parts[0];
    // 0.5 L / (0.082057 × 298.15) = 0.02044 mol/atm of headspace. The
    // liquid is the ammonia itself — 0.17 g at 0.898 g/mL is 0.190 mL,
    // × 57 mol/(L·atm) = 0.0108 mol/atm when all of it is still there,
    // and less as it leaves — so the fixed point sits far above the
    // 65.7% the closed form gives at the starting volume.
    let frac = p.gas_at_equilibrium / p.total;
    assert!(frac > 0.9 && frac < 1.0, "gas share {frac}");
    // Self-consistent: the share is the closed form AT the liquid volume
    // that share leaves behind.
    let r = crate::volatility::R_LITRE_ATM * v.temperature.0;
    let c = 0.5 / r;
    let v_liq_left = (p.total - p.gas_at_equilibrium) * 17.031 / 0.898 / 1000.0;
    let closed = p.total * c / (p.henry_mol_per_l_atm * v_liq_left + c);
    assert!(
        (closed - p.gas_at_equilibrium).abs() < 1e-9,
        "{closed} vs {}",
        p.gas_at_equilibrium
    );
    let events = settle(&mut v);
    assert_eq!(events.len(), 1);
    let gas: f64 = v
        .contents
        .iter()
        .filter(|q| q.phase == Phase::Gas && q.species.0 == "NH3")
        .map(|q| q.moles.0)
        .sum();
    assert!((gas - p.gas_at_equilibrium).abs() < 1e-12);
    let total: f64 = v
        .contents
        .iter()
        .filter(|q| q.species.0 == "NH3")
        .map(|q| q.moles.0)
        .sum();
    assert!((total - 0.01).abs() < 1e-12, "nothing created or lost");
    // Second pass: already at equilibrium, nothing to do.
    assert!(settle(&mut v).is_empty());
    assert!(!HeadspacePartitionEquilibrator.applies(&v));
}

#[test]
fn water_holds_ammonia_back() {
    let mut v = sealed_jar(0.5);
    v.deposit(SpeciesId::new("water"), Moles(27.75), Phase::Liquid); // 0.5 L
    v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Aqueous);
    let p = &partitions(&v)[0];
    // 57 × 0.5 = 28.5 mol/atm of water against 0.0204 of air.
    let frac = p.gas_at_equilibrium / p.total;
    assert!(frac < 1e-3, "dilute ammonia mostly stays dissolved: {frac}");
    assert!(frac > 1e-4, "but not entirely: {frac}");
    assert_eq!(p.condensed_phase, Phase::Aqueous);
}

#[test]
fn a_cooled_jar_takes_its_ammonia_back() {
    let mut v = sealed_jar(0.5);
    v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
    settle(&mut v);
    let warm_gas = partitions(&v)[0].gas_now;
    v.temperature = Kelvin(278.15);
    let events = settle(&mut v);
    assert!(matches!(
        events.as_slice(),
        [Event::HeadspacePartitioned { to_gas: false, .. }]
    ));
    let cold_gas = partitions(&v)[0].gas_now;
    assert!(cold_gas < warm_gas, "{cold_gas} < {warm_gas}");
    let liquid: f64 = v
        .contents
        .iter()
        .filter(|q| q.phase == Phase::Liquid && q.species.0 == "NH3")
        .map(|q| q.moles.0)
        .sum();
    assert!(liquid > 0.0, "it went back into the liquid it came from");
}

#[test]
fn an_open_vessel_is_left_alone() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("NH3"), Moles(0.01), Phase::Liquid);
    assert!(partitions(&v).is_empty());
    assert!(settle(&mut v).is_empty());
}

fn open_water_beaker() -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(5.55), Phase::Liquid);
    v
}

#[test]
fn h6_open_vessel_sulfur_dioxide_dissolves_below_its_bubble_threshold() {
    let mut v = open_water_beaker();
    v.deposit(SpeciesId::new("SO2"), Moles(0.003), Phase::Gas);
    let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), 0.003)]);
    assert!(events.is_empty(), "{events:?}");
    let aq: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "SO2" && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum();
    assert!((aq - 0.003).abs() < 1e-15);
    assert!(!v.contents.iter().any(|p| p.phase == Phase::Gas));
}

#[test]
fn h6_only_the_excess_over_the_threshold_escapes() {
    let mut v = open_water_beaker();
    let litres = v.solvent_volume().0;
    let capacity = henry_at_t(henry_lookup("SO2").unwrap(), v.temperature.0).value
        * litres
        * crate::gas_boundary::bubble_pressure_atm(&v);
    let made = capacity + 0.05;
    v.deposit(SpeciesId::new("SO2"), Moles(made), Phase::Gas);
    let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), made)]);
    let escaped: f64 = events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { moles, .. } => moles.0,
            _ => 0.0,
        })
        .sum();
    assert!((escaped - 0.05).abs() < 1e-9, "{escaped}");
    let total: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "SO2")
        .map(|p| p.moles.0)
        .sum();
    assert!((total - capacity).abs() < 1e-9);
}

#[test]
fn h6_sparingly_soluble_gases_escape_carbon_dioxide_is_the_tails_and_dry_vessels_vent() {
    // O2's Henry constant is 1.3e-3 mol/(L atm) (Sander 2015) and it has
    // no aqueous owner here: made over an open beaker, it leaves whole.
    let mut v = open_water_beaker();
    v.deposit(SpeciesId::new("O2"), Moles(0.001), Phase::Gas);
    let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("O2"), 0.001)]);
    assert!(matches!(
        events.as_slice(),
        [Event::GasEvolved { moles, .. }] if (moles.0 - 0.001).abs() < 1e-15
    ));
    assert!(!v.contents.iter().any(|p| p.species.0 == "O2"));
    // CO2 is owned by the carbonate tail's exchange with the room.
    v.deposit(SpeciesId::new("CO2"), Moles(0.001), Phase::Gas);
    assert!(settle_open_vessel_gas(&mut v, &[(SpeciesId::new("CO2"), 0.001)]).is_empty());

    let mut dry = Vessel::new(VesselId(0), "crucible");
    dry.deposit(SpeciesId::new("SO2"), Moles(0.002), Phase::Gas);
    let events = settle_open_vessel_gas(&mut dry, &[(SpeciesId::new("SO2"), 0.002)]);
    assert_eq!(events.len(), 1);
    assert!(dry.contents.is_empty());
}

#[test]
fn h6_a_closed_boundary_keeps_what_it_makes() {
    let mut v = open_water_beaker();
    v.headspace = crate::vessel::Headspace::Sealed {
        volume: crate::units::Liters(0.5),
    };
    v.deposit(SpeciesId::new("SO2"), Moles(0.003), Phase::Gas);
    let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("SO2"), 0.003)]);
    assert!(events.is_empty());
    assert!(v
        .contents
        .iter()
        .any(|p| p.species.0 == "SO2" && p.phase == Phase::Gas));
}

#[test]
fn hydrogen_sulfide_dissolves_as_its_basis_key_up_to_the_bubble_threshold() {
    // 100 mL holds 0.1013 mol/(L atm) x 0.1 L = 10.1 mmol at one
    // atmosphere: a 2 mmol dose dissolves whole, as H2S(aq).
    let mut v = open_water_beaker();
    v.deposit(SpeciesId::new("hydrogen_sulfide"), Moles(0.002), Phase::Gas);
    let events = settle_open_vessel_gas(&mut v, &[(SpeciesId::new("hydrogen_sulfide"), 0.002)]);
    assert!(events.is_empty(), "{events:?}");
    let aq: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "H2S(aq)" && p.phase == Phase::Aqueous)
        .map(|p| p.moles.0)
        .sum();
    assert!((aq - 0.002).abs() < 1e-12, "{aq}");
    assert!(!v.contents.iter().any(|p| p.species.0 == "hydrogen_sulfide"));
    // Far above the threshold only the excess escapes, as the gas key.
    let mut v = open_water_beaker();
    let litres = v.solvent_volume().0;
    let capacity = henry_at_t(henry_lookup("H2S").unwrap(), v.temperature.0).value
        * litres
        * crate::gas_boundary::bubble_pressure_atm(&v);
    v.deposit(
        SpeciesId::new("hydrogen_sulfide"),
        Moles(3.0 * capacity),
        Phase::Gas,
    );
    let events = settle_open_vessel_gas(
        &mut v,
        &[(SpeciesId::new("hydrogen_sulfide"), 3.0 * capacity)],
    );
    let escaped: f64 = events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "hydrogen_sulfide" => moles.0,
            _ => 0.0,
        })
        .sum();
    assert!(
        (escaped - 2.0 * capacity).abs() < 1e-9 * capacity,
        "{escaped} vs {capacity}"
    );
}
