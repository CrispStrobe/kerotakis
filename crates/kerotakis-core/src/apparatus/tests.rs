use super::*;
use crate::units::{Kelvin, Seconds, Watts};
use crate::vessel::VesselId;

fn water_vessel(celsius: f64) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.temperature = Kelvin::from_celsius(celsius);
    v.deposit(SpeciesId::new("water"), Moles(5.5), Phase::Liquid);
    v
}

// ── APP-001: powered heat source ──────────────────────────────

#[test]
fn heat_source_raises_temperature() {
    let mut v = water_vessel(25.0);
    let source = HeatSource::new(Watts(100.0));
    let (energy_in, _, final_t) = source.apply(&mut v, Seconds(10.0));
    assert!(final_t.0 > Kelvin::from_celsius(25.0).0);
    assert!((energy_in.0 - 1000.0).abs() < 1e-10); // 100W * 10s = 1000J
}

#[test]
fn heat_source_with_loss_reaches_equilibrium() {
    let mut v = water_vessel(25.0);
    let source = HeatSource::new(Watts(100.0)).with_loss(10.0, Kelvin::from_celsius(25.0));
    // Equilibrium: P = h * (T_eq - T_amb) → T_eq = T_amb + P/h = 25 + 10 = 35°C
    source.apply(&mut v, Seconds(100000.0)); // very long time
    assert!(
        (v.temperature.to_celsius() - 35.0).abs() < 0.5,
        "should reach ~35°C, got {:.1}",
        v.temperature.to_celsius()
    );
}

#[test]
fn heat_source_zero_duration_no_change() {
    let mut v = water_vessel(25.0);
    let source = HeatSource::new(Watts(1000.0));
    source.apply(&mut v, Seconds(0.0));
    assert!((v.temperature.to_celsius() - 25.0).abs() < 1e-10);
}

// ── APP-002: condenser ────────────────────────────────────────

#[test]
fn condenser_transfers_matter() {
    let mut source = water_vessel(100.0);
    let mut receiver = Vessel::new(VesselId(1), "receiver");
    receiver.temperature = Kelvin::from_celsius(25.0);

    let condenser = Condenser::default();
    let transferred = condenser.distill(
        &mut source,
        &mut receiver,
        0.5, // 0.5 mol of vapour
        &[1.0],
        &[SpeciesId::new("water")],
    );

    assert!((transferred.0 - 0.5).abs() < 1e-15);
    // Source lost 0.5 mol
    let source_water: f64 = source
        .contents
        .iter()
        .filter(|p| p.species.0 == "water")
        .map(|p| p.moles.0)
        .sum();
    assert!((source_water - 5.0).abs() < 1e-10);
    // Receiver gained 0.5 mol
    let receiver_water: f64 = receiver
        .contents
        .iter()
        .filter(|p| p.species.0 == "water")
        .map(|p| p.moles.0)
        .sum();
    assert!((receiver_water - 0.5).abs() < 1e-10);
}

// ── APP-004: extraction ───────────────────────────────────────

#[test]
fn single_extraction() {
    let result = extract(0.1, 0.1, 0.1, 10.0);
    // K=10, V_aq=V_org → n_org = 10/(1+10) * 0.1 ≈ 0.0909
    assert!(result.efficiency > 0.9);
    assert!((result.aqueous_moles + result.organic_moles - 0.1).abs() < 1e-12);
}

#[test]
fn repeated_extraction_beats_single() {
    let total_organic = 0.3; // same total solvent
    let single = extract(0.1, 0.1, total_organic, 3.0);
    let repeated = extract_repeated(0.1, 0.1, total_organic / 3.0, 3.0, 3);
    assert!(
        repeated.efficiency > single.efficiency,
        "3 × {:.1} mL should beat 1 × {:.1} mL: {:.4} vs {:.4}",
        total_organic / 3.0 * 1000.0,
        total_organic * 1000.0,
        repeated.efficiency,
        single.efficiency
    );
}

#[test]
fn extraction_conserves_mass() {
    let result = extract_repeated(0.1, 0.1, 0.05, 5.0, 4);
    assert!(
        (result.aqueous_moles + result.organic_moles - 0.1).abs() < 1e-12,
        "mass not conserved: {} + {} ≠ 0.1",
        result.aqueous_moles,
        result.organic_moles
    );
}

#[test]
fn extraction_handles_zero_and_many_stages_without_nan_or_iteration() {
    let zero = extract(0.0, 0.1, 0.1, 5.0);
    assert_eq!(zero.efficiency, 0.0);
    assert!(zero.aqueous_moles.is_finite());

    let none = extract_repeated(0.1, 0.1, 0.05, 5.0, 0);
    assert_eq!(none.aqueous_moles, 0.1);
    assert_eq!(none.efficiency, 0.0);

    let many = extract_repeated(0.1, 0.1, 0.05, 5.0, 1_000_000);
    assert!(many.aqueous_moles >= 0.0);
    assert!((many.organic_moles - 0.1).abs() < 1e-12);
    assert_eq!(many.efficiency, 1.0);
}

#[test]
fn crystalline_reservoir_replenishes_each_stage_with_a_bounded_capacity() {
    let result =
        extract_repeated_with_aqueous_solubility(0.005, 0.036, 0.016, 85.0, 0.001_336_832, 4)
            .expect("four portions can dissolve this loading");
    let dissolved_only = extract_repeated(0.005, 0.036, 0.016, 85.0, 4);
    assert!(result.efficiency < dissolved_only.efficiency);
    assert!((result.aqueous_moles + result.organic_moles - 0.005).abs() < 1e-12);
    assert!(
        extract_repeated_with_aqueous_solubility(0.01, 0.036, 0.016, 85.0, 0.001_336_832, 4,)
            .is_none()
    );
}

// ── APP-005: recrystallization ────────────────────────────────

#[test]
fn recrystallization_recovers_excess() {
    let result = recrystallize(
        0.1,   // 0.1 mol dissolved
        1.0,   // hot solubility: 1.0 mol/L
        0.2,   // cold solubility: 0.2 mol/L
        0.1,   // 100 mL of solution
        418.0, // water Cp ≈ 418 J/K for 100 mL
        50.0,  // cooled by 50 K
    );
    // Can hold 0.2 * 0.1 = 0.02 mol cold → precipitate 0.08 mol
    assert!((result.recovered_moles - 0.08).abs() < 1e-12);
    assert!((result.mother_liquor_moles - 0.02).abs() < 1e-12);
    assert!((result.recovery - 0.8).abs() < 1e-12);
    assert!(result.cooling_energy_j > 0.0);
}

#[test]
fn recrystallization_nothing_if_undersaturated() {
    let result = recrystallize(
        0.01, // only 0.01 mol
        1.0,  // hot solubility
        0.5,  // cold solubility
        0.1,  // 100 mL → can hold 0.05 mol cold
        418.0, 50.0,
    );
    assert_eq!(result.recovered_moles, 0.0);
    assert_eq!(result.recovery, 0.0);
}

// ── KIN-012: batch and plug-flow reactor models ───────────────

#[test]
fn batch_reactor_conversion_increases_with_time() {
    // First-order: X = 1 - exp(-k*t)
    let x1 = batch_conversion(0.1, 1.0);
    let x2 = batch_conversion(0.1, 10.0);
    assert!(x2 > x1);
}

#[test]
fn pfr_conversion_equals_batch_for_first_order() {
    // For first-order reactions, batch and PFR give the same conversion
    // at the same k*tau product.
    let k = 0.1;
    let tau = 10.0;
    let x_batch = batch_conversion(k, tau);
    let x_pfr = pfr_conversion(k, tau);
    assert!(
        (x_batch - x_pfr).abs() < 1e-10,
        "batch {:.6} vs PFR {:.6}",
        x_batch,
        x_pfr
    );
}

#[test]
fn cstr_conversion_less_than_pfr() {
    // For the same residence time, CSTR gives less conversion than PFR
    let k = 0.5;
    let tau = 5.0;
    let x_pfr = pfr_conversion(k, tau);
    let x_cstr = cstr_conversion(k, tau);
    assert!(
        x_cstr < x_pfr,
        "CSTR {:.4} should be less than PFR {:.4}",
        x_cstr,
        x_pfr
    );
}
