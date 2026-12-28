//! Dry metal nitrates decompose by cation class (2026-11-28 sweep, S2/S3).
//!
//! Group 1 except lithium: nitrate → nitrite + O2. Lithium, group 2,
//! transition and post-transition metals: nitrate → oxide + NO2 + O2. Noble
//! metals: nitrate → metal + NO2 + O2. Onsets and reaction enthalpies are
//! cited in `kerotakis_core::nitrate_decomposition`; these tests hold the
//! products, the gases, and the conservation of mass and of every element.

use std::collections::BTreeMap;

use kerotakis_core::nitrate_decomposition::decomposition;
use kerotakis_core::*;

fn stack() -> SolverStack {
    SolverStack::new(vec![
        Box::new(MixingEquilibrator),
        Box::new(CuratedEquilibrator),
        Box::new(HonestyEquilibrator),
    ])
}

const V: VesselId = VesselId(0);

fn add(bench: &mut Bench, stack: &mut SolverStack, key: &str, moles: f64) -> Vec<Event> {
    bench
        .step_with(
            Operator::Add {
                vessel: V,
                species: SpeciesId::new(key),
                moles: Moles(moles),
                at: None,
            },
            stack,
            &PermissiveScreen,
        )
        .expect("add")
}

fn heat(bench: &mut Bench, stack: &mut SolverStack, joules: f64) -> Vec<Event> {
    bench
        .step_with(
            Operator::Heat {
                vessel: V,
                energy: Joules(joules),
                source: None,
            },
            stack,
            &PermissiveScreen,
        )
        .expect("heat")
}

fn elements(key: &str) -> BTreeMap<String, f64> {
    let data = species::lookup_key(key).unwrap_or_else(|| panic!("{key} is a registry species"));
    stoich::parse_formula(data.formula)
        .unwrap_or_else(|e| panic!("{key}: {e:?}"))
        .counts
}

fn molar_mass(key: &str) -> f64 {
    species::lookup_key(key).unwrap().molar_mass
}

fn evolved(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .filter_map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => Some(moles.0),
            _ => None,
        })
        .sum()
}

/// Every element, and the mass, in the vessel plus everything that left as
/// gas must equal what was put in.
fn assert_conserved(bench: &Bench, events: &[Event], nitrate: &str, n: f64) {
    let vessel = bench.vessel(V).unwrap();
    let mut out: BTreeMap<String, f64> = BTreeMap::new();
    let mut mass = 0.0;
    let mut book = |key: &str, moles: f64| {
        for (el, count) in elements(key) {
            *out.entry(el).or_insert(0.0) += count * moles;
        }
        mass += moles * molar_mass(key);
    };
    for p in &vessel.contents {
        book(&p.species.0, p.moles.0);
    }
    for e in events {
        if let Event::GasEvolved { species, moles, .. } = e {
            book(&species.0, moles.0);
        }
    }
    for (el, count) in elements(nitrate) {
        let got = out.get(&el).copied().unwrap_or(0.0);
        assert!(
            (got - count * n).abs() < 1e-12,
            "{nitrate}: {el} {got} vs {} — {out:?}",
            count * n
        );
    }
    assert_eq!(out.len(), elements(nitrate).len(), "{out:?}");
    let want = n * molar_mass(nitrate);
    // Registry molar masses are rounded per species; allow their rounding.
    assert!(
        (mass - want).abs() / want < 1e-4,
        "{nitrate}: {mass} g vs {want} g"
    );
}

/// Heat enough to reach the onset and pay the whole reaction, plus margin:
/// each pass leaves the contents just below the onset (the residue's heat
/// capacity is smaller than the salt's), and that sensible heat is spent
/// without buying any reaction.
fn full_dose(bench: &Bench, nitrate: &str, n: f64) -> f64 {
    let d = decomposition(nitrate).unwrap();
    let v = bench.vessel(V).unwrap();
    v.energy_between(v.temperature.0, d.onset_k) + 1.5 * n * d.heat_j_per_mol + 50.0
}

fn decomposes(nitrate: &str, n: f64) -> (Bench, Vec<Event>) {
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, nitrate, n);
    // In portions, and no more of them once the nitrate is gone: a nitrite
    // left behind falls apart too, not far above.
    let portion = full_dose(&bench, nitrate, n) / 40.0;
    let mut events = Vec::new();
    for _ in 0..40 {
        if moles(&bench, nitrate) < 1e-12 {
            break;
        }
        events.extend(heat(&mut bench, &mut s, portion));
    }
    (bench, events)
}

fn moles(bench: &Bench, key: &str) -> f64 {
    bench.vessel(V).unwrap().moles_of(&SpeciesId::new(key)).0
}

#[test]
fn sodium_nitrate_gives_nitrite_and_oxygen_and_no_sodium() {
    // S2 acceptance: about 5.9 mmol O2 from 1 g NaNO3, and no sodium metal.
    let n = 1.0 / molar_mass("NaNO3");
    let (bench, events) = decomposes("NaNO3", n);
    assert!(moles(&bench, "NaNO3") < 1e-12, "{events:#?}");
    assert!((moles(&bench, "NaNO2") - n).abs() < 1e-12);
    let o2 = evolved(&events, "O2");
    assert!((o2 - n / 2.0).abs() < 1e-12, "{o2}");
    assert!((o2 - 0.0059).abs() < 0.0001, "{o2}");
    assert_eq!(evolved(&events, "NO2"), 0.0);
    assert_eq!(moles(&bench, "Na"), 0.0);
    assert!(events.iter().any(|e| matches!(e,
        Event::ReactionOccurred { equation, .. } if equation == "2 NaNO₃ →Δ 2 NaNO₂ + O₂↑")));
    assert_conserved(&bench, &events, "NaNO3", n);
}

/// Stern (1972), pp. 763 and 767: 2 MNO2 = M2O + N2 + 3/2 O2. The bench kept
/// both nitrites as melts at 1500 C.
#[test]
fn a_nitrite_leaves_its_oxide_and_no_oxides_of_nitrogen() {
    for (nitrite, oxide, celsius) in [("NaNO2", "Na2O", 750.0), ("KNO2", "K2O", 800.0)] {
        let n = 0.01;
        let mut bench = Bench::new();
        let mut s = stack();
        add(&mut bench, &mut s, nitrite, n);
        let mut events = heat(&mut bench, &mut s, 1500.0);
        // Some of it has gone, and what is left holds the temperature.
        let at = bench.vessel(V).unwrap().temperature.to_celsius();
        let left = moles(&bench, nitrite);
        assert!(left > 0.0 && left < n, "{nitrite}: {left}");
        assert!((at - celsius).abs() < 1.0, "{nitrite}: {at}");
        events.extend(heat(&mut bench, &mut s, 3000.0));
        assert!(moles(&bench, nitrite) < 1e-12, "{nitrite}");
        assert!((moles(&bench, oxide) - n / 2.0).abs() < 1e-12, "{oxide}");
        assert!((evolved(&events, "N2") - n / 2.0).abs() < 1e-12);
        assert!((evolved(&events, "O2") - 0.75 * n).abs() < 1e-12);
        assert_eq!(evolved(&events, "NO2") + evolved(&events, "NO"), 0.0);
        assert_conserved(&bench, &events, nitrite, n);
    }
}

#[test]
fn potassium_nitrate_gives_nitrite_and_oxygen() {
    let n = 0.01;
    let (bench, events) = decomposes("KNO3", n);
    assert!(moles(&bench, "KNO3") < 1e-12, "{events:#?}");
    assert!((moles(&bench, "KNO2") - n).abs() < 1e-12);
    assert!((evolved(&events, "O2") - n / 2.0).abs() < 1e-12);
    assert_eq!(evolved(&events, "NO2"), 0.0);
    assert_eq!(moles(&bench, "K"), 0.0);
    assert_conserved(&bench, &events, "KNO3", n);
}

#[test]
fn copper_nitrate_gives_black_oxide_brown_gas_and_oxygen() {
    // S3 acceptance: 2 Cu(NO3)2 → 2 CuO + 4 NO2 + O2.
    let n = 1.0 / molar_mass("Cu(NO3)2");
    let (bench, events) = decomposes("Cu(NO3)2", n);
    assert!(moles(&bench, "Cu(NO3)2") < 1e-12, "{events:#?}");
    assert!((moles(&bench, "CuO") - n).abs() < 1e-12);
    assert!((evolved(&events, "NO2") - 2.0 * n).abs() < 1e-12);
    assert!((evolved(&events, "O2") - n / 2.0).abs() < 1e-12);
    assert_conserved(&bench, &events, "Cu(NO3)2", n);
    let look = appearance::observe(bench.vessel(V).unwrap()).words;
    assert!(look.contains("black"), "{look}");
}

#[test]
fn anhydrous_copper_nitrate_is_drawn_blue_green() {
    // S3: the salt was drawn "white" because its curated appearance had no
    // reflectance behind it.
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "Cu(NO3)2", 0.005);
    let look = appearance::observe(bench.vessel(V).unwrap()).words;
    assert!(look.contains("blue-green"), "{look}");
    assert!(!look.contains("white"), "{look}");
}

#[test]
fn silver_nitrate_gives_the_metal() {
    let n = 0.005;
    let (bench, events) = decomposes("AgNO3", n);
    assert!(moles(&bench, "AgNO3") < 1e-12, "{events:#?}");
    assert!((moles(&bench, "Ag") - n).abs() < 1e-12);
    assert!((evolved(&events, "NO2") - n).abs() < 1e-12);
    assert!((evolved(&events, "O2") - n / 2.0).abs() < 1e-12);
    assert_conserved(&bench, &events, "AgNO3", n);
}

#[test]
fn lead_nitrate_gives_yellow_oxide_brown_gas_and_oxygen() {
    // 2 Pb(NO3)2 → 2 PbO + 4 NO2 + O2 (Stern 1972, p. 758-759). Until
    // 2026-11-30 PbO was not a registry species and the salt was refused
    // with a typed note; it now decomposes like any other oxide-class salt.
    let n = 0.003;
    let (bench, events) = decomposes("Pb(NO3)2", n);
    assert!(moles(&bench, "Pb(NO3)2") < 1e-12, "{events:#?}");
    assert!((moles(&bench, "PbO") - n).abs() < 1e-12);
    assert!((evolved(&events, "NO2") - 2.0 * n).abs() < 1e-12);
    assert!((evolved(&events, "O2") - n / 2.0).abs() < 1e-12);
    assert_eq!(moles(&bench, "Pb"), 0.0);
    assert!(events.iter().any(|e| matches!(e,
        Event::ReactionOccurred { equation, .. } if equation == "2 Pb(NO₃)₂ →Δ 2 PbO + 4 NO₂↑ + O₂↑")),
        "{events:#?}");
    assert!(!events.iter().any(|e| matches!(e,
        Event::NotYetModeled { reason: Some(r), .. }
            if r.key == "not-modeled.nitrate-decomposition-residue-missing")));
    assert_conserved(&bench, &events, "Pb(NO3)2", n);
    let look = appearance::observe(bench.vessel(V).unwrap()).words;
    assert!(look.contains("yellow"), "{look}");
}

#[test]
fn nothing_decomposes_below_the_onset() {
    for (nitrate, n) in [
        ("NaNO3", 0.01),
        ("KNO3", 0.01),
        ("Cu(NO3)2", 0.005),
        ("AgNO3", 0.005),
        ("Pb(NO3)2", 0.003),
    ] {
        let d = decomposition(nitrate).unwrap();
        let mut bench = Bench::new();
        let mut s = stack();
        add(&mut bench, &mut s, nitrate, n);
        let v = bench.vessel(V).unwrap();
        let target = d.onset_k - 20.0;
        let dose = v.energy_between(v.temperature.0, target);
        let events = heat(&mut bench, &mut s, dose);
        let t = bench.vessel(V).unwrap().temperature.0;
        assert!(t < d.onset_k, "{nitrate}: {t} K");
        assert!(
            (moles(&bench, nitrate) - n).abs() < 1e-12,
            "{nitrate}: {events:#?}"
        );
        assert_eq!(evolved(&events, "O2"), 0.0, "{nitrate}");
        assert_eq!(evolved(&events, "NO2"), 0.0, "{nitrate}");
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, Event::ReactionOccurred { .. })),
            "{nitrate}: {events:#?}"
        );
    }
}

#[test]
fn the_reaction_is_paid_from_the_heat_above_the_onset() {
    // Half the reaction heat above the onset decomposes half the salt and
    // leaves the contents at the onset. The reaction heat there is the one at
    // 25 °C, plus what warms the products and less what warmed the nitrate
    // (Kirchhoff's law).
    let n = 0.01;
    let d = decomposition("NaNO3").unwrap();
    let mut bench = Bench::new();
    let mut s = stack();
    add(&mut bench, &mut s, "NaNO3", n);
    let v = bench.vessel(V).unwrap();
    let warmth = |key: &str, phase| {
        let data = species::lookup_key(key).unwrap();
        kerotakis_core::states::enthalpy_between(data, phase, 298.15, d.onset_k)
    };
    let at_onset = d.heat_j_per_mol
        + warmth("NaNO2", species::Phase::Solid)
        + 0.5 * warmth("O2", species::Phase::Gas)
        - warmth("NaNO3", species::Phase::Solid);
    let dose = v.energy_between(v.temperature.0, d.onset_k) + 0.5 * n * at_onset;
    let events = heat(&mut bench, &mut s, dose);
    let left = moles(&bench, "NaNO3");
    assert!((left - 0.5 * n).abs() < 1e-4 * n, "{left}: {events:#?}");
    let t = bench.vessel(V).unwrap().temperature.0;
    assert!((t - d.onset_k).abs() < 0.01, "{t}");
    assert_eq!(moles(&bench, "Na"), 0.0);
}

#[test]
fn a_dissolved_nitrate_is_not_this_route() {
    // In water the salt is in solution and the aqueous engine owns it.
    let mut v = Vessel::new(V, "beaker");
    v.deposit(SpeciesId::new("water"), Moles(1.0), species::Phase::Liquid);
    v.deposit(SpeciesId::new("NaNO3"), Moles(0.01), species::Phase::Solid);
    v.temperature = Kelvin(900.0);
    assert!(!nitrate_decomposition::fires(&v));
}
