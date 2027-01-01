use super::*;
use crate::units::Liters;
use crate::VesselId;

fn vessel(t: f64, contents: &[(&str, f64, Phase)]) -> Vessel {
    let mut v = Vessel::new(VesselId(0), "tube");
    v.temperature = Kelvin(t);
    for (key, n, phase) in contents {
        v.deposit(SpeciesId::new(key), Moles(*n), *phase);
    }
    v
}

fn all(v: &Vessel, key: &str) -> f64 {
    held(
        v,
        key,
        &[Phase::Solid, Phase::Liquid, Phase::Gas, Phase::Aqueous],
    )
}

fn evolved(events: &[Event], key: &str) -> f64 {
    events
        .iter()
        .map(|e| match e {
            Event::GasEvolved { species, moles, .. } if species.0 == key => moles.0,
            _ => 0.0,
        })
        .sum()
}

fn atoms(v: &Vessel, events: &[Event]) -> std::collections::BTreeMap<String, f64> {
    let mut out = std::collections::BTreeMap::new();
    let mut count = |key: &str, n: f64| {
        let f = crate::stoich::parse_formula(crate::species::lookup_key(key).unwrap().formula);
        for (el, m) in f.unwrap().counts {
            *out.entry(el).or_insert(0.0) += n * m;
        }
    };
    for p in &v.contents {
        count(&p.species.0, p.moles.0);
    }
    for e in events {
        if let Event::GasEvolved { species, moles, .. } = e {
            count(&species.0, moles.0);
        }
    }
    out
}

#[test]
fn alcohol_on_hot_oxide_gives_its_own_carbonyl_and_keeps_every_atom() {
    for (alcohol, carbonyl) in [
        ("methanol", "formaldehyde"),
        ("ethanol", "acetaldehyde"),
        ("propan_1_ol", "propanal"),
        ("isopropanol", "propanone"),
    ] {
        let mut v = vessel(900.0, &[("CuO", 0.01, Phase::Solid)]);
        note_hot_contact(&mut v);
        v.temperature = Kelvin(350.0);
        v.deposit(SpeciesId::new(alcohol), Moles(0.05), Phase::Liquid);
        let before = atoms(&v, &[]);
        let mut events = Vec::new();
        assert!(apply(&mut v, &mut events), "{alcohol}");
        let copper = all(&v, "Cu");
        assert!(copper > 1e-3, "{alcohol}: {copper}");
        assert!((evolved(&events, carbonyl) - copper).abs() < 1e-9);
        for (el, n) in atoms(&v, &events) {
            assert!((n - before[&el]).abs() < 1e-9, "{alcohol} {el}");
        }
    }
}

#[test]
fn tightly_held_oxygen_tertiary_alcohol_and_a_cool_surface_all_refuse() {
    for (oxide, vapour, t) in [
        ("MgO", "ethanol", 1200.0),
        ("ZnO", "ethanol", 1200.0),
        ("Al2O3", "methanol", 1200.0),
        ("MgO", "H2", 1200.0),
        ("CuO", "tert_butanol", 900.0),
        ("CuO", "ethanol", 351.0),
    ] {
        let v = vessel(
            t,
            &[(oxide, 0.01, Phase::Solid), (vapour, 0.05, Phase::Gas)],
        );
        assert!(!fires(&v), "{oxide} + {vapour} at {t} K");
    }
}

#[test]
fn the_heat_in_the_solid_limits_what_a_cold_alcohol_can_reduce() {
    let copper = |t: f64| {
        let mut v = vessel(t, &[("CuO", 0.02, Phase::Solid)]);
        note_hot_contact(&mut v);
        v.temperature = Kelvin(340.0);
        v.deposit(SpeciesId::new("methanol"), Moles(0.1), Phase::Liquid);
        apply(&mut v, &mut Vec::new());
        all(&v, "Cu")
    };
    let (cool, warm) = (copper(450.0), copper(550.0));
    assert!(
        cool > 0.0 && warm > 2.0 * cool && warm < 0.02,
        "{cool} {warm}"
    );
}

#[test]
fn a_closed_vessel_stops_at_the_equilibrium_quotient() {
    // Magnetite and hydrogen stand near balance: neither all nor none.
    let mut v = vessel(
        900.0,
        &[("Fe3O4", 0.01, Phase::Solid), ("H2", 0.01, Phase::Gas)],
    );
    v.thermal_mode = ThermalMode::Thermostatted(Kelvin(900.0));
    v.headspace = Headspace::Sealed {
        volume: Liters(1.0),
    };
    assert!(apply(&mut v, &mut Vec::new()));
    let (steam, hydrogen) = (all(&v, "water"), all(&v, "H2"));
    let rx = reduction(&OXIDES[4], &REDUCTANTS[0]);
    let k = (-rx.gibbs_kj(900.0) * 1000.0 / (R_J * 900.0)).exp();
    assert!(
        (steam / hydrogen / k - 1.0).abs() < 1e-3,
        "{steam} {hydrogen} {k}"
    );
    assert!(!fires(&v), "settled");
}

#[test]
fn each_acid_salt_pair_starts_at_its_own_temperature_and_only_dry() {
    let pair = |salt: &'static str, t: f64| {
        vessel(
            t,
            &[(salt, 0.01, Phase::Solid), ("NaHSO4", 0.02, Phase::Solid)],
        )
    };
    assert!(!fires(&pair("NaCl", 365.0)) && fires(&pair("NaCl", 380.0)));
    assert!(!fires(&pair("NaBr", 410.0)) && fires(&pair("NaBr", 430.0)));
    assert!(!fires(&pair("KBr", 440.0)) && fires(&pair("KBr", 480.0)));
    let mut wet = pair("NaCl", 380.0);
    wet.deposit(SpeciesId::new("water"), Moles(0.1), Phase::Liquid);
    assert!(!fires(&wet));

    let mut v = pair("KBr", 900.0);
    v.thermal_mode = ThermalMode::Thermostatted(Kelvin(900.0));
    let before = atoms(&v, &[]);
    let mut events = Vec::new();
    apply(&mut v, &mut events);
    assert!((evolved(&events, "HBr") - 0.01).abs() < 1e-9);
    assert!((all(&v, "Na2SO4") - 0.005).abs() < 1e-9);
    for (el, n) in atoms(&v, &events) {
        assert!((n - before[&el]).abs() < 1e-9, "{el}");
    }
}
