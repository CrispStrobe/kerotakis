//! Crystallisation heat on cooling (TH-007 family), through
//! `kerotakis_core::hmix::let_crystals_out`: one energy ledger for the
//! sensible cooling and the crystallisation it drives.
//!
//! The dissolution enthalpy registered here is the one the routed engine
//! supplies once PR #867 lands: llnl.dat `Niter`, `KNO3 = K+ + NO3-`,
//! `-delta_H 35.4794 kJ/mol` (LLNL thermo.com.V8.R6.230, public domain),
//! which #867's `reference:llnl.dat:Niter` route extracts. Registered as a
//! pricer, exactly as the phreeqc stack will, not copied into the module.

use kerotakis_core::*;

fn niter_pricer(salt: &str) -> Option<f64> {
    (salt == "KNO3").then_some(35.4794)
}

const WATER_MOL: f64 = 2.775_464_890_369_136_6; // 50 g
const KNO3_MOL: f64 = 0.296_726_513_107_399_17; // 30 g

fn solution(t_k: f64, salt_mol: f64, extra: &[(&str, f64)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(WATER_MOL), Phase::Liquid);
    v.deposit(SpeciesId::new("K+"), Moles(salt_mol), Phase::Aqueous);
    v.deposit(SpeciesId::new("NO3-"), Moles(salt_mol), Phase::Aqueous);
    for (key, n) in extra {
        v.deposit(SpeciesId::new(key), Moles(*n), Phase::Aqueous);
    }
    v.temperature = Kelvin(t_k);
    // What a solution of this strength holds against endless dilution.
    let held = hmix::settled_heat(&v).unwrap();
    v.set_solution_heat(held);
    v
}

#[derive(Debug)]
struct Cooled {
    final_k: f64,
    moles: f64,
    heat_j: f64,
    end: Vessel,
}

/// `v` after giving up `joules`, if crystals come out on the way.
fn cool(v: &Vessel, joules: f64) -> Option<Cooled> {
    crystallisation::register_dissolution_pricer(niter_pricer);
    let mut end = v.clone();
    end.temperature = Kelvin(v.temperature_after(-joules));
    let crystals = hmix::let_crystals_out(&mut end);
    let moles: f64 = crystals.iter().map(|out| out.moles.0).sum();
    (!crystals.is_empty()).then_some(Cooled {
        final_k: end.temperature.0,
        moles,
        heat_j: moles * 35_479.4,
        end,
    })
}

/// The dose: what the contents gave up in cooling, the crystals' heat, and
/// what the strong solution held against endless dilution.
fn paid(v: &Vessel, cooled: &Cooled) -> f64 {
    let standard = Kelvin::STANDARD.0;
    let warmth = |v: &Vessel| v.energy_between(standard, v.temperature.0) + v.excess_enthalpy_j;
    warmth(v) - warmth(&cooled.end) + cooled.heat_j
}

/// Moles of KNO3 the water holds at `k` by the Berkeley curve.
fn capacity(k: f64) -> f64 {
    let water_g = WATER_MOL * species::lookup_key("water").unwrap().molar_mass;
    crystallisation::curve_for("KNO3")
        .unwrap()
        .capacity_mol(water_g, k)
        .unwrap()
}

/// TH-007 after #867's dissolution cooling: 321.76 K, then `cool 12kJ`.
#[test]
fn kno3_cooling_crystallises_releases_heat_and_stops_where_the_ledger_closes() {
    let v = solution(321.76, KNO3_MOL, &[]);
    let owned = cool(&v, 12_000.0).expect("saturating");
    // Independent hand balance (water Cp 75.3 J/mol/K, solid KNO3 96.4,
    // ions 0, Berkeley curve, 35.48 kJ/mol): 291.35 K, 0.147 mol.
    assert!((289.0..294.0).contains(&owned.final_k), "{owned:?}");
    assert!((0.13..0.16).contains(&owned.moles), "{owned:?}");
    assert!(owned.moles < KNO3_MOL);
    // Pure sensible cooling of the same dose goes far colder: the crystals
    // paid part of the bill.
    assert!(owned.final_k > v.temperature_after(-12_000.0) + 10.0);
    // One ledger: sensible + crystallisation heat == the dose.
    let dose = paid(&v, &owned);
    assert!((dose - 12_000.0).abs() < 1e-3, "{dose}");
    // ...and the solution it leaves is exactly saturated.
    assert!((KNO3_MOL - owned.moles - capacity(owned.final_k)).abs() < 1e-8);
    // Element and charge closure of the move.
    let mut end = owned.end.clone();
    let k: f64 = end
        .contents
        .iter()
        .filter(|p| p.species.0 == "K+" || p.species.0 == "KNO3")
        .map(|p| p.moles.0)
        .sum();
    assert!((k - KNO3_MOL).abs() < 1e-12);
    // Admitted at runtime (S6): at the temperature the ledger closed at the
    // solution is saturated, so its crystals are held back from the aqueous
    // engine rather than re-dissolved on the next step...
    end.temperature = Kelvin(owned.final_k);
    assert!(crystallisation::holds_solid(&end, "KNO3"));
    // ...and released again once the solution is warm enough to take them.
    end.temperature = Kelvin(321.76);
    assert!(!crystallisation::holds_solid(&end, "KNO3"));
}

/// A start already SUPERSATURATED (a dissolution step cooled the solution
/// past its own saturation point, as the 2026-11-28 sweep's t29 did) closes
/// its ledger ABOVE the start: the crystals it owes pay back heat.
#[test]
fn a_supersaturated_start_crystallises_and_warms_toward_saturation() {
    // 0.2967 mol in 50 g water saturates near 48 C; start it at 25 C.
    let v = solution(298.15, KNO3_MOL, &[]);
    let owned = cool(&v, 100.0).expect("saturated");
    assert!(owned.final_k > 298.15, "{owned:?}");
    assert!(owned.moles > 0.0 && owned.moles < KNO3_MOL, "{owned:?}");
    // One ledger, even when the sensible part is negative.
    let dose = paid(&v, &owned);
    assert!((dose - 100.0).abs() < 1e-3, "{dose}");
    // Exactly saturated where it stopped.
    assert!((KNO3_MOL - owned.moles - capacity(owned.final_k)).abs() < 1e-8);
}

#[test]
fn an_unsaturated_solution_cools_without_a_phase_change() {
    // 0.05 mol in 50 g water saturates near 5 C; 2 kJ from 50 C does not
    // get there.
    let v = solution(323.15, 0.05, &[]);
    assert!(cool(&v, 2_000.0).is_none());
}

/// Below the lowest reading the solubility there stands, down to where ice
/// joins the crystals; the state solver takes it on from there.
#[test]
fn a_dose_past_the_measured_curve_leaves_the_crystals_of_its_lowest_reading() {
    let v = solution(321.76, KNO3_MOL, &[]);
    let owned = cool(&v, 40_000.0).expect("saturating");
    assert!(owned.final_k < 273.55, "{owned:?}");
    let left = KNO3_MOL - owned.moles;
    assert!(left <= capacity(273.55), "{left}");
    assert!((paid(&v, &owned) - 40_000.0).abs() < 1e-3);
}

/// Saltpetre comes out beside table salt too, as much as in pure water: the
/// two share no ion. The table salt stays dissolved.
#[test]
fn saltpetre_comes_out_of_a_mixture() {
    let alone = cool(&solution(321.76, KNO3_MOL, &[]), 12_000.0).unwrap();
    let v = solution(321.76, KNO3_MOL, &[("Na+", 0.1), ("Cl-", 0.1)]);
    let mixed = cool(&v, 12_000.0).expect("saturating");
    assert!((mixed.moles - alone.moles).abs() < 0.02, "{mixed:?}");
    let solid = |p: &&Portion| p.phase == Phase::Solid;
    let solids = mixed.end.contents.iter().filter(solid);
    assert!(solids.into_iter().all(|p| p.species.0 == "KNO3"));
}

/// The brine-freezing route of #852/#857 is untouched: no curve owns NaCl,
/// so a cold brine never enters this module and keeps its ice plateau
/// (`tests/brine_phase_energy.rs`).
#[test]
fn nacl_brine_is_not_claimed_by_the_crystallisation_ledger() {
    let mut v = Vessel::new(VesselId(0), "beaker");
    v.deposit(SpeciesId::new("water"), Moles(WATER_MOL), Phase::Liquid);
    v.deposit(SpeciesId::new("Na+"), Moles(0.2), Phase::Aqueous);
    v.deposit(SpeciesId::new("Cl-"), Moles(0.2), Phase::Aqueous);
    v.temperature = Kelvin(275.0);
    assert!(crystallisation::binary_solution(&v).is_none());
    assert!(cool(&v, 30_000.0).is_none());
}
