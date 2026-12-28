//! C1 audit class "nothing crystallises on evaporation; no melting or
//! sublimation" (2026-11-24).
//!
//! Two defects shared one shape — the absence of a model reported as an
//! observation:
//!
//! * a solution taken to dryness kept its ions filed aqueous in a beaker
//!   with no water, even where the residue is uniquely decidable (one
//!   cation, or one anion, or a neutral molecular solute);
//! * sulfur, iodine, sodium hydroxide and borax had melting points and no
//!   latent heat, so they stood as solids far above them; naphthalene and
//!   iodine had boiling points and no latent heat, so they stood as liquids
//!   at any temperature, silently.
//!
//! Positive and negative cases for both.

use kerotakis_core::dryness::{crystallise_to_dryness, salt_of};
use kerotakis_core::phase_route::PhaseRouteEquilibrator;
use kerotakis_core::species::Phase;
use kerotakis_core::*;

fn vessel_with(contents: &[(&str, f64, Phase)]) -> vessel::Vessel {
    let mut v = vessel::Vessel::new(VesselId(0), "test");
    for (key, moles, phase) in contents {
        v.deposit(SpeciesId::new(key), Moles(*moles), *phase);
    }
    v
}

fn amount(v: &vessel::Vessel, key: &str, phase: Phase) -> f64 {
    v.contents
        .iter()
        .filter(|p| p.species.0 == key && p.phase == phase)
        .map(|p| p.moles.0)
        .sum()
}

/// Element totals (and net charge) over every portion, any phase.
fn elements(v: &vessel::Vessel) -> std::collections::BTreeMap<String, f64> {
    let mut out = std::collections::BTreeMap::new();
    for p in &v.contents {
        let data = species::lookup(&p.species).expect("registry species");
        let f = stoich::parse_formula(data.formula).expect("formula");
        for (el, n) in f.counts {
            *out.entry(el).or_insert(0.0) += n * p.moles.0;
        }
        *out.entry("charge".to_string()).or_insert(0.0) += f.charge * p.moles.0;
    }
    out
}

fn assert_conserved(before: &vessel::Vessel, after: &vessel::Vessel) {
    let (a, b) = (elements(before), elements(after));
    for (el, n) in &a {
        let m = b.get(el).copied().unwrap_or(0.0);
        assert!((n - m).abs() < 1e-12, "{el}: {n} before, {m} after");
    }
}

fn note_keys(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::NotYetModeled {
                reason: Some(r), ..
            } => Some(r.key.clone()),
            _ => None,
        })
        .collect()
}

// ---------------------------------------------------------------- dryness

#[test]
fn salt_lookup_is_by_formula_and_charge_balance() {
    assert_eq!(salt_of("Na+", "Cl-"), Some(("NaCl", 1.0, 1.0)));
    assert_eq!(salt_of("Na+", "SO4-2"), Some(("Na2SO4", 2.0, 1.0)));
    assert_eq!(salt_of("K+", "NO3-"), Some(("KNO3", 1.0, 1.0)));
    // No solid hydrochloric acid: H+ is not a salt-forming cation here.
    assert_eq!(salt_of("H+", "Cl-"), None);
    // Wrong way round is not a salt.
    assert_eq!(salt_of("Cl-", "Na+"), None);
}

#[test]
fn brine_dried_leaves_sodium_chloride_not_aqueous_ions() {
    // An audited script: 0.0183 mol of each ion and no water.
    let mut v = vessel_with(&[
        ("Na+", 0.0183, Phase::Aqueous),
        ("Cl-", 0.0183, Phase::Aqueous),
    ]);
    let before = v.clone();
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "NaCl", Phase::Solid) - 0.0183).abs() < 1e-12);
    assert_eq!(amount(&v, "Na+", Phase::Aqueous), 0.0);
    assert_eq!(amount(&v, "Cl-", Phase::Aqueous), 0.0);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert!(residue.events.iter().any(|e| matches!(
        e,
        Event::Precipitated { species, .. } if species.0 == "NaCl"
    )));
    assert!(note_keys(&residue.events)
        .iter()
        .any(|k| k == "not-modeled.dry-residue-anhydrous"));
    assert_conserved(&before, &v);
}

#[test]
fn a_common_cation_decides_every_salt() {
    let mut v = vessel_with(&[
        ("Na+", 0.03, Phase::Aqueous),
        ("Cl-", 0.01, Phase::Aqueous),
        ("SO4-2", 0.01, Phase::Aqueous),
    ]);
    let before = v.clone();
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "NaCl", Phase::Solid) - 0.01).abs() < 1e-12);
    assert!((amount(&v, "Na2SO4", Phase::Solid) - 0.01).abs() < 1e-12);
    assert!(residue.stranded.is_empty());
    assert_conserved(&before, &v);
}

#[test]
fn a_molecular_solute_dries_to_its_own_solid() {
    // An audited script: sugar water evaporated.
    let mut v = vessel_with(&[("sucrose", 0.0146, Phase::Aqueous)]);
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "sucrose", Phase::Solid) - 0.0146).abs() < 1e-12);
    assert_eq!(amount(&v, "sucrose", Phase::Aqueous), 0.0);
    assert!(residue.stranded.is_empty());
}

#[test]
fn a_nonvolatile_acid_anion_dries_to_its_solid_acid() {
    // Lemon juice / citrate residue: C6H5O7-3 + 3 H+ -> citric acid(s),
    // matched by formula and charge, not by a user-facing name.
    let mut v = vessel_with(&[
        ("C6H5O7-3", 0.01, Phase::Aqueous),
        ("H+", 0.03, Phase::Aqueous),
    ]);
    let before = v.clone();
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "citric_acid", Phase::Solid) - 0.01).abs() < 1e-12);
    assert_eq!(amount(&v, "C6H5O7-3", Phase::Aqueous), 0.0);
    assert_eq!(amount(&v, "H+", Phase::Aqueous), 0.0);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert_conserved(&before, &v);
}

#[test]
fn a_volatile_neutral_liquid_leaves_rather_than_stranding() {
    // Acetic acid left after vinegar dries is a volatile neutral liquid with
    // curated vaporisation data, so it leaves through the gas boundary.
    let mut v = vessel_with(&[("CH3COOH", 0.01, Phase::Aqueous)]);
    let before = v.clone();
    let residue = crystallise_to_dryness(&mut v);
    assert_eq!(amount(&v, "CH3COOH", Phase::Aqueous), 0.0);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert!(
        residue.events.iter().any(|e| matches!(
            e,
            Event::GasEvolved { species, moles, .. }
                if species.0 == "CH3COOH" && (moles.0 - 0.01).abs() < 1e-12
        )),
        "{:#?}",
        residue.events
    );
    // The escaped vapour is accounted by the GasEvolved event rather than
    // remaining in the vessel; check the carbon moves there.
    let evolved_carbon: f64 = residue
        .events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == "CH3COOH" => {
                Some(moles.0 * 2.0)
            }
            _ => None,
        })
        .sum();
    let before_c = *elements(&before).get("C").unwrap();
    let after_c = *elements(&v).get("C").unwrap_or(&0.0) + evolved_carbon;
    assert!((before_c - after_c).abs() < 1e-12);
}

#[test]
fn neutral_base_protonates_then_pairs_to_its_solid_salt() {
    // Total ammonia (NH3(aq)) beside sulfuric acid dries as ammonium
    // sulfate: exact-formula protonation of NH3 -> NH4+ feeds the same
    // common-ion salt pairing as any other cation.
    let mut v = vessel_with(&[
        ("NH3", 0.01, Phase::Aqueous),
        ("H+", 0.01, Phase::Aqueous),
        ("SO4-2", 0.005, Phase::Aqueous),
    ]);
    let before = v.clone();
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "(NH4)2SO4", Phase::Solid) - 0.005).abs() < 1e-12);
    assert_eq!(amount(&v, "NH3", Phase::Aqueous), 0.0);
    assert_eq!(amount(&v, "H+", Phase::Aqueous), 0.0);
    assert_eq!(amount(&v, "SO4-2", Phase::Aqueous), 0.0);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert_conserved(&before, &v);
}

#[test]
fn a_reciprocal_salt_system_is_not_guessed() {
    // Na+/K+/Cl-/NO3- can dry to NaCl + KNO3 or KCl + NaNO3.
    let mut v = vessel_with(&[
        ("Na+", 0.01, Phase::Aqueous),
        ("K+", 0.01, Phase::Aqueous),
        ("Cl-", 0.01, Phase::Aqueous),
        ("NO3-", 0.01, Phase::Aqueous),
    ]);
    let residue = crystallise_to_dryness(&mut v);
    assert!(residue.events.is_empty(), "{:#?}", residue.events);
    assert_eq!(residue.stranded.len(), 4);
    assert!(!v.contents.iter().any(|p| p.phase == Phase::Solid));
}

#[test]
fn an_ion_with_no_solid_partner_dries_as_volatile_acid() {
    // Excess hydrochloric acid beside brine: NaCl crystallises and the
    // remaining H+/Cl- leaves as volatile HCl gas rather than an invented
    // solid or a stranded aqueous ion in a dry tube.
    let mut v = vessel_with(&[
        ("Na+", 0.01, Phase::Aqueous),
        ("H+", 0.005, Phase::Aqueous),
        ("Cl-", 0.015, Phase::Aqueous),
    ]);
    let residue = crystallise_to_dryness(&mut v);
    assert!((amount(&v, "NaCl", Phase::Solid) - 0.01).abs() < 1e-12);
    assert!(amount(&v, "H+", Phase::Aqueous) < 1e-12);
    assert!(amount(&v, "Cl-", Phase::Aqueous) < 1e-12);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert!(
        residue.events.iter().any(|e| matches!(
            e,
            Event::GasEvolved { species, moles, .. }
                if species.0 == "HCl" && (moles.0 - 0.005).abs() < 1e-12
        )),
        "{:#?}",
        residue.events
    );

    // Pure acid: no solid is booked, HCl leaves as gas, nothing is stranded.
    let mut acid = vessel_with(&[("H+", 0.01, Phase::Aqueous), ("Cl-", 0.01, Phase::Aqueous)]);
    let residue = crystallise_to_dryness(&mut acid);
    assert!(residue.stranded.is_empty(), "{:?}", residue.stranded);
    assert!(!acid.contents.iter().any(|p| p.phase == Phase::Solid));
    assert!(
        residue.events.iter().any(|e| matches!(
            e,
            Event::GasEvolved { species, moles, .. }
                if species.0 == "HCl" && (moles.0 - 0.01).abs() < 1e-12
        )),
        "{:#?}",
        residue.events
    );
}

#[test]
fn evaporating_to_dryness_on_the_bench_books_the_residue() {
    let mut bench = Bench::new();
    let mut s = SolverStack::new(vec![
        Box::new(MixingEquilibrator) as Box<dyn Equilibrator>,
        Box::new(HonestyEquilibrator),
    ]);
    bench
        .step_with(
            Operator::Add {
                vessel: VesselId(0),
                species: SpeciesId::new("water"),
                moles: Moles(1.0),
                at: None,
            },
            &mut s,
            &PermissiveScreen,
        )
        .expect("add water");
    bench.vessels[0].deposit(SpeciesId::new("Na+"), Moles(0.01), Phase::Aqueous);
    bench.vessels[0].deposit(SpeciesId::new("Cl-"), Moles(0.01), Phase::Aqueous);
    let events = bench
        .step_with(
            Operator::Evaporate {
                vessel: VesselId(0),
                fraction: 1.0,
            },
            &mut s,
            &PermissiveScreen,
        )
        .expect("evaporate");
    let v = bench.vessel(VesselId(0)).unwrap();
    assert!(
        (amount(v, "NaCl", Phase::Solid) - 0.01).abs() < 1e-12,
        "{:#?}",
        v.contents
    );
    assert!(
        !events.iter().any(|e| matches!(
            e,
            Event::NotYetModeled { what, .. } if what.contains("the last of the water is gone")
        )),
        "nothing is left stranded: {events:#?}"
    );
}

// ------------------------------------------------------- melting / boiling

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(StateEquilibrator),
        Box::new(PhaseRouteEquilibrator),
        Box::new(HonestyEquilibrator),
    ])
}

fn add(bench: &mut Bench, s: &mut SolverStack, key: &str, n: f64) {
    bench
        .step_with(
            Operator::Add {
                vessel: VesselId(0),
                species: SpeciesId::new(key),
                moles: Moles(n),
                at: None,
            },
            s,
            &PermissiveScreen,
        )
        .expect("add");
}

fn heat(bench: &mut Bench, s: &mut SolverStack, joules: f64) -> Vec<Event> {
    bench
        .step_with(
            Operator::Heat {
                vessel: VesselId(0),
                energy: Joules(joules),
                source: None,
            },
            s,
            &PermissiveScreen,
        )
        .expect("heat")
}

fn total(bench: &Bench, key: &str, phase: Phase) -> f64 {
    amount(bench.vessel(VesselId(0)).unwrap(), key, phase)
}

#[test]
fn sulfur_melts_on_its_plateau_and_pays_the_latent_heat() {
    // An audited script. 0.1 mol S: 25 -> 118.85 C is about 0.1 x 22.6 x 93.85 =
    // 212 J; melting it all costs 0.1 x 1728 = 173 J. 300 J lands on the
    // plateau with both phases present.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "S", 0.1);
    let events = heat(&mut bench, &mut s, 300.0);
    let t = bench.vessel(VesselId(0)).unwrap().temperature.0;
    assert!((t - 392.0).abs() < 0.5, "on the plateau: {t} K");
    assert!(total(&bench, "S", Phase::Liquid) > 1e-6);
    assert!(total(&bench, "S", Phase::Solid) > 1e-6);
    assert!(!note_keys(&events)
        .iter()
        .any(|k| k == "not-modeled.melting-not-modelled"));
    // Enough heat melts all of it.
    heat(&mut bench, &mut s, 400.0);
    assert!(total(&bench, "S", Phase::Solid) < 1e-9);
}

#[test]
fn sodium_hydroxide_and_borax_melt() {
    for (key, n, joules) in [("NaOH", 0.05, 6_000.0), ("Na2B4O7", 0.001, 400.0)] {
        let mut bench = Bench::new();
        let mut s = stack();
        add(&mut bench, &mut s, key, n);
        let events = heat(&mut bench, &mut s, joules);
        assert!(
            total(&bench, key, Phase::Liquid) > 1e-6,
            "{key}: {events:#?}"
        );
        assert!(
            !note_keys(&events)
                .iter()
                .any(|k| k == "not-modeled.melting-not-modelled"),
            "{key}"
        );
    }
}

#[test]
fn naphthalene_and_iodine_boil_instead_of_standing_as_liquids() {
    // An audited script heated 1.56 mmol naphthalene to 1500 C and kept it liquid.
    for key in ["naphthalene", "I2"] {
        let mut bench = Bench::new();
        let mut s = stack();
        add(&mut bench, &mut s, key, 0.002);
        let events = heat(&mut bench, &mut s, 2_000.0);
        assert!(
            total(&bench, key, Phase::Liquid) < 1e-9,
            "{key} still liquid: {events:#?}"
        );
        assert!(
            !note_keys(&events)
                .iter()
                .any(|k| k == "not-modeled.boiling-not-modelled"),
            "{key}"
        );
    }
}

#[test]
fn concentrated_sulfuric_acid_boils_at_its_janaf_point() {
    // An audited script heated 0.05 mol H2SO4 (with copper) to 947 C and kept the
    // acid liquid. NSRDS-NBS 37 gives Tb = 608.6 K, Delta-Hv = 13.39
    // kcal/mol: 0.05 mol from 25 C needs ~0.05 x 155 x 310 = 2.4 kJ of
    // sensible heat plus 0.05 x 56.02 = 2.8 kJ to boil it all.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "H2SO4", 0.05);
    let events = heat(&mut bench, &mut s, 3_500.0);
    let t = bench.vessel(VesselId(0)).unwrap().temperature.0;
    // Part boiled: the vessel sits on the 608.6 K plateau, not above it.
    assert!(
        (t - 608.6).abs() < 0.5,
        "on the boiling plateau: {t} K {events:#?}"
    );
    let liquid = total(&bench, "H2SO4", Phase::Liquid);
    assert!(liquid > 1e-4 && liquid < 0.05, "partly boiled: {liquid}");
    assert!(!note_keys(&events)
        .iter()
        .any(|k| k == "not-modeled.boiling-not-modelled"));
    // Enough heat boils all of it; none is left as a liquid above 608.6 K.
    heat(&mut bench, &mut s, 6_000.0);
    assert!(total(&bench, "H2SO4", Phase::Liquid) < 1e-9);
}

#[test]
fn sulfuric_acid_below_its_boiling_point_stays_liquid() {
    // Negative control: 0.05 mol warmed by 1 kJ (~150 C) does not boil.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "H2SO4", 0.05);
    heat(&mut bench, &mut s, 1_000.0);
    let t = bench.vessel(VesselId(0)).unwrap().temperature.0;
    assert!(t < 600.0 && t > 350.0, "{t} K");
    assert!((total(&bench, "H2SO4", Phase::Liquid) - 0.05).abs() < 1e-9);
}

#[test]
fn molecular_liquids_without_a_reviewed_row_boil_at_their_boiling_point() {
    // Dodecane and toluene hold no reviewed enthalpy: toluene has measured
    // vapour pressures, dodecane only its boiling point (Trouton's rule).
    for (key, boiling_k) in [("dodecane", 489.41), ("toluene", 383.8)] {
        let mut bench = Bench::new();
        let mut s = stack();
        add(&mut bench, &mut s, key, 0.05);
        let mut highest = 0.0_f64;
        for _ in 0..12 {
            let events = heat(&mut bench, &mut s, 1_500.0);
            assert!(!note_keys(&events)
                .iter()
                .any(|k| k == "not-modeled.boiling-not-modelled"));
            if total(&bench, key, Phase::Liquid) > 1e-6 {
                highest = highest.max(bench.vessel(VesselId(0)).unwrap().temperature.0);
            }
        }
        assert!((highest - boiling_k).abs() < 0.5, "{key}: {highest} K");
        assert!(total(&bench, key, Phase::Liquid) < 1e-6, "{key}");
    }
}

#[test]
fn sulfur_boils_at_445_degrees() {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "S", 2.0 / 32.06);
    // About 0.7 kJ to reach the boil and 0.55 kJ to finish it.
    heat(&mut bench, &mut s, 1_000.0);
    let t = bench.vessel(VesselId(0)).unwrap().temperature.0;
    let liquid = total(&bench, "S", Phase::Liquid);
    assert!((t - 718.2).abs() < 0.5, "{t} K with {liquid} mol liquid");
    assert!(liquid > 1e-4 && liquid < 0.0623, "{liquid}");
}

#[test]
fn a_liquid_with_no_sourced_boil_is_refused_not_kept_silently() {
    // Molten salt has a reviewed 1738 K boiling point and no enthalpy of
    // vaporisation on this bench: past that it must be said.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "NaCl", 0.01);
    let events = heat(&mut bench, &mut s, 20_000.0);
    assert!(bench.vessel(VesselId(0)).unwrap().temperature.0 > 1738.0);
    assert!(
        note_keys(&events)
            .iter()
            .any(|k| k == "not-modeled.boiling-not-modelled"),
        "{events:#?}"
    );
}

/// A bath at 60 °C pays for the melting. The melt had cooled the vessel in it
/// to 50 °C, and gone on from there.
#[test]
fn a_bath_melts_and_freezes_without_a_change_of_temperature() {
    for (celsius, from, to) in [
        (60.0, Phase::Solid, Phase::Liquid),
        (30.0, Phase::Liquid, Phase::Solid),
    ] {
        let at = Kelvin(celsius + 273.15);
        let mut vessel = Vessel::new(VesselId(0), "tube in a bath");
        vessel.deposit(SpeciesId::new("phenol"), Moles(0.4), from);
        vessel.temperature = at;
        vessel.thermal_mode = ThermalMode::Thermostatted(at);
        PhaseRouteEquilibrator.equilibrate(&mut vessel).unwrap();
        assert_eq!(vessel.temperature, at);
        assert_eq!(vessel.contents.len(), 1, "{:?}", vessel.contents);
        assert_eq!(vessel.contents[0].phase, to);
    }
}

#[test]
fn a_solid_with_no_sourced_fusion_still_says_so() {
    // Lithium sulfate (1132 K) keeps its refusal: no row was invented.
    // (Potassium iodide stood here until its heat was found, 2026-12-28.)
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "Li2SO4", 0.01);
    let events = heat(&mut bench, &mut s, 10_000.0);
    assert!(
        note_keys(&events)
            .iter()
            .any(|k| k == "not-modeled.melting-not-modelled"),
        "{events:#?}"
    );
}

#[test]
fn boiling_brine_dry_books_sodium_chloride() {
    // The boiling branch of the state solver takes the water away; it books
    // the same residue `evaporate` does.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "water", 0.5);
    add(&mut bench, &mut s, "Na+", 0.01);
    add(&mut bench, &mut s, "Cl-", 0.01);
    let events = heat(&mut bench, &mut s, 30_000.0);
    assert!(total(&bench, "water", Phase::Liquid) < 1e-9);
    let salt = total(&bench, "NaCl", Phase::Solid) + total(&bench, "NaCl", Phase::Liquid);
    assert!((salt - 0.01).abs() < 1e-9, "{events:#?}");
    assert!(total(&bench, "Na+", Phase::Aqueous) < 1e-12);
    assert!(total(&bench, "Cl-", Phase::Aqueous) < 1e-12);
}
