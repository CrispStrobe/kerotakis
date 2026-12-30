use super::*;
use crate::units::Kelvin;
use crate::vessel::{Vessel, VesselId};

fn test_vessel() -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.temperature = Kelvin(298.15);
    v.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
    v.deposit(SpeciesId::new("NaCl"), Moles(0.1), Phase::Aqueous);
    v
}

#[test]
fn empty_delta_is_valid() {
    let v = test_vessel();
    let delta = StateDelta::new("test");
    assert!(delta.validate(&v).is_empty());
    assert!(delta.is_empty());
}

#[test]
fn deposit_delta_validates_and_applies() {
    let mut v = test_vessel();
    let delta = StateDelta::new("test").with_moles(SpeciesId::new("HCl"), Phase::Aqueous, 0.05);

    assert!(delta.validate(&v).is_empty());
    delta.apply(&mut v);

    let hcl = v.contents.iter().find(|p| p.species.0 == "HCl").unwrap();
    assert!((hcl.moles.0 - 0.05).abs() < 1e-15);
}

#[test]
fn withdrawal_within_limits_succeeds() {
    let mut v = test_vessel();
    let delta = StateDelta::new("test").with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.05);

    assert!(delta.validate(&v).is_empty());
    delta.commit(&mut v).unwrap();

    let nacl = v.contents.iter().find(|p| p.species.0 == "NaCl").unwrap();
    assert!((nacl.moles.0 - 0.05).abs() < 1e-15);
}

#[test]
fn withdrawal_beyond_limits_rejected() {
    let v = test_vessel();
    let delta = StateDelta::new("test").with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.2);

    let errors = delta.validate(&v);
    assert_eq!(errors.len(), 1);
    assert!(matches!(errors[0], DeltaError::Negativity { .. }));
}

#[test]
fn cumulative_bulk_overdraw_is_rejected() {
    let vessel = test_vessel();
    let delta = StateDelta::new("test")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.06)
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.06);
    assert!(matches!(
        delta.validate(&vessel).as_slice(),
        [DeltaError::Negativity { requested, .. }] if (*requested - 0.12).abs() < 1e-12
    ));
}

#[test]
fn one_inventory_scale_preserves_a_coupled_reaction() {
    let vessel = test_vessel();
    let delta = StateDelta::new("test")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.2)
        .with_moles(SpeciesId::new("HCl"), Phase::Aqueous, 0.4);
    let limited = delta.inventory_limited(&vessel).unwrap();
    assert!((limited.accepted_fraction - 0.5).abs() < 1e-12);
    assert!(
        (limited
            .delta
            .net_moles(&SpeciesId::new("NaCl"), Phase::Aqueous)
            + 0.1)
            .abs()
            < 1e-12
    );
    assert!(
        (limited
            .delta
            .net_moles(&SpeciesId::new("HCl"), Phase::Aqueous)
            - 0.2)
            .abs()
            < 1e-12
    );
}

fn zinc_electrode() -> crate::compartment::ElectrodeState {
    crate::compartment::ElectrodeState {
        label: "anode".into(),
        material: "Zn".into(),
        surface_preparation: None,
        substrate_moles: Some(0.01),
        area_m2: 0.001,
        roughness: 1.0,
        double_layer_capacitance_f_per_m2: None,
        interfacial_potential_v: None,
        interfacial_species: Vec::new(),
        diagnostics: None,
        deposits: Vec::new(),
    }
}

#[test]
fn electrode_and_bulk_changes_commit_as_one_conserved_delta() {
    let mut vessel = Vessel::new(VesselId(0), "cell");
    vessel.electrodes.push(zinc_electrode());
    let delta = StateDelta::new("electrode reaction")
        .with_electrode_moles("anode", ElectrodeInventory::Substrate, -0.002)
        .with_moles(SpeciesId::new("Zn+2"), Phase::Aqueous, 0.002);

    delta.commit_conserved(&mut vessel, 1e-12).unwrap();
    assert!((vessel.electrodes[0].substrate_moles.unwrap() - 0.008).abs() < 1e-12);
    assert!((vessel.moles_of(&SpeciesId::new("Zn+2")).0 - 0.002).abs() < 1e-12);
}

#[test]
fn electrodeposition_updates_conserved_matter_and_computed_geometry() {
    let mut vessel = Vessel::new(VesselId(0), "plating cell");
    let mut electrode = zinc_electrode();
    electrode.material = "Pt".into();
    electrode.substrate_moles = None;
    electrode.area_m2 = 0.01;
    vessel.electrodes.push(electrode);
    vessel.deposit(SpeciesId::new("Cu"), Moles(2e-6), Phase::Solid);
    let growth = crate::compartment::DepositGrowthModel::IslandCoalescence {
        molar_volume_m3_per_mol: 1e-5,
        coalescence_thickness_m: 1e-6,
    };
    let delta = StateDelta::new("plating")
        .with_moles(SpeciesId::new("Cu"), Phase::Solid, -2e-6)
        .with_electrode_moles(
            "anode",
            ElectrodeInventory::Deposit {
                species: SpeciesId::new("Cu"),
                growth: Some(growth),
                effect: Some(crate::electrochemistry::PassivationEffect::Conductive),
            },
            2e-6,
        );
    delta.commit_conserved(&mut vessel, 1e-12).unwrap();
    let deposit = &vessel.electrodes[0].deposits[0];
    assert!((deposit.thickness_m.unwrap() - 1e-6).abs() < 1e-15);
    assert!((deposit.coverage_fraction.unwrap() - 0.002).abs() < 1e-15);
    assert_eq!(
        deposit.effect,
        Some(crate::electrochemistry::PassivationEffect::Conductive)
    );
}

#[test]
fn cumulative_electrode_overdraw_is_atomic() {
    let mut vessel = Vessel::new(VesselId(0), "cell");
    vessel.electrodes.push(zinc_electrode());
    let delta = StateDelta::new("bad electrode reaction")
        .with_electrode_moles("anode", ElectrodeInventory::Substrate, -0.006)
        .with_electrode_moles("anode", ElectrodeInventory::Substrate, -0.006);

    assert!(matches!(
        delta.commit(&mut vessel),
        Err(errors) if errors.iter().any(|error| matches!(error, DeltaError::ElectrodeNegativity { .. }))
    ));
    assert_eq!(vessel.electrodes[0].substrate_moles, Some(0.01));
}

#[test]
fn commit_rejects_invalid_delta() {
    let mut v = test_vessel();
    let delta = StateDelta::new("test").with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.2);

    let result = delta.commit(&mut v);
    assert!(result.is_err());
    // Vessel should be unchanged
    let nacl = v.contents.iter().find(|p| p.species.0 == "NaCl").unwrap();
    assert!((nacl.moles.0 - 0.1).abs() < 1e-15);
}

#[test]
fn thermal_delta_changes_temperature() {
    let mut v = test_vessel();
    let delta = StateDelta::new("test").with_thermal(ThermalDelta::SetTemperature(Kelvin(373.15)));

    delta.commit(&mut v).unwrap();
    assert!((v.temperature.0 - 373.15).abs() < 1e-10);
}

#[test]
fn reaction_delta_with_conservation() {
    // A -> B, 0.01 mol: withdraw 0.01 A, deposit 0.01 B
    let mut v = test_vessel();
    v.deposit(SpeciesId::new("A"), Moles(0.1), Phase::Aqueous);

    let delta = StateDelta::new("reaction")
        .with_moles(SpeciesId::new("A"), Phase::Aqueous, -0.01)
        .with_moles(SpeciesId::new("B"), Phase::Aqueous, 0.01);

    delta.commit(&mut v).unwrap();

    let a_moles: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "A")
        .map(|p| p.moles.0)
        .sum();
    let b_moles: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "B")
        .map(|p| p.moles.0)
        .sum();
    assert!((a_moles - 0.09).abs() < 1e-15);
    assert!((b_moles - 0.01).abs() < 1e-15);
}

// ── ARCH-009: transactional commit/rollback tests ──────────────

#[test]
fn commit_conserved_accepts_balanced_reaction() {
    // NaCl dissolution: NaCl -> Na+ + Cl-
    // Elements: Na:1,Cl:1 -> Na:1 + Cl:1 — balanced
    let mut v = test_vessel();

    let delta = StateDelta::new("dissolution")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.01)
        .with_moles(SpeciesId::new("Na+"), Phase::Aqueous, 0.01)
        .with_moles(SpeciesId::new("Cl-"), Phase::Aqueous, 0.01);

    let result = delta.commit_conserved(&mut v, 1e-8);
    assert!(
        result.is_ok(),
        "balanced reaction should commit: {:?}",
        result
    );

    let nacl: f64 = v
        .contents
        .iter()
        .filter(|p| p.species.0 == "NaCl")
        .map(|p| p.moles.0)
        .sum();
    assert!((nacl - 0.09).abs() < 1e-14);
}

#[test]
fn commit_conserved_rejects_unbalanced_and_rolls_back() {
    // Unbalanced: withdraw NaCl but deposit only Na+ (Cl lost)
    let mut v = test_vessel();
    let before = v.clone();

    let delta = StateDelta::new("broken")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.01)
        .with_moles(SpeciesId::new("Na+"), Phase::Aqueous, 0.01);
    // Missing Cl- deposit → Cl element conservation violation

    let result = delta.commit_conserved(&mut v, 1e-8);
    assert!(result.is_err(), "unbalanced should fail");

    // Vessel must be byte-equivalent to pre-step state
    assert_eq!(v.contents.len(), before.contents.len());
    for (a, b) in v.contents.iter().zip(before.contents.iter()) {
        assert_eq!(a.species, b.species);
        assert_eq!(a.moles.0, b.moles.0);
        assert_eq!(a.phase, b.phase);
    }
}

#[test]
fn commit_conserved_rejects_negativity_without_applying() {
    let mut v = test_vessel();
    let before = v.clone();

    // Withdraw more NaCl than available
    let delta = StateDelta::new("overdraw")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.2)
        .with_moles(SpeciesId::new("Na+"), Phase::Aqueous, 0.2)
        .with_moles(SpeciesId::new("Cl-"), Phase::Aqueous, 0.2);

    let result = delta.commit_conserved(&mut v, 1e-8);
    assert!(result.is_err());

    // Vessel unchanged
    for (a, b) in v.contents.iter().zip(before.contents.iter()) {
        assert_eq!(a.moles.0, b.moles.0);
    }
}

#[test]
fn rollback_preserves_temperature() {
    let mut v = test_vessel();
    let original_temp = v.temperature;

    // Unbalanced delta with thermal change
    let delta = StateDelta::new("broken")
        .with_moles(SpeciesId::new("NaCl"), Phase::Aqueous, -0.01)
        .with_thermal(ThermalDelta::SetTemperature(Kelvin(500.0)));

    let result = delta.commit_conserved(&mut v, 1e-8);
    assert!(result.is_err());

    // Temperature must be restored
    assert_eq!(v.temperature, original_temp);
}
