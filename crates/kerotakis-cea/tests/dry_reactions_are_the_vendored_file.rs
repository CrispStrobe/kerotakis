//! The formation values the bench's dry reactions are decided by are the
//! vendored NASA CEA records, and holding them constant with temperature is
//! close to what the records' own heat capacities give.

use kerotakis_cea::nasa9::{self, Species};
use kerotakis_core::dry_reactions::{
    metal_reduction, reduction, Reaction, ACID_SALTS, FORMATION, METAL_OXIDES, METAL_REDUCTANTS,
    OXIDES, REDUCTANTS, VOLATILE_ACID_SALTS,
};

/// The parsed record a row names, unless the file holds two under that name
/// (iron either side of its lambda point): only the hotter one is kept then.
fn record(key: &str) -> Option<&'static Species> {
    let row = FORMATION.iter().find(|f| f.key == key)?;
    let record = nasa9::db().species.get(row.source)?;
    (record.t_range()?.0 <= 300.0).then_some(record)
}

#[test]
fn every_row_is_the_record_it_names() {
    let mut checked = 0;
    for row in FORMATION {
        let Some(record) = record(row.key) else {
            continue;
        };
        let (h, s) = (
            record.h(298.15).unwrap() / 1000.0,
            record.s(298.15).unwrap(),
        );
        assert!((h - row.enthalpy_kj).abs() < 0.02, "{}: {h}", row.key);
        assert!((s - row.entropy_j).abs() < 0.02, "{}: {s}", row.key);
        checked += 1;
    }
    assert!(
        checked >= FORMATION.len() - 5,
        "only {checked} rows checked"
    );
}

fn curved_gibbs_kj(rx: &Reaction, t: f64) -> Option<f64> {
    rx.terms.iter().try_fold(0.0, |sum, (key, n, _)| {
        Some(sum + n * record(key)?.g(t)? / 1000.0)
    })
}

#[test]
fn constant_enthalpy_and_entropy_follow_the_full_curves() {
    let mut checked = 0;
    for oxide in OXIDES {
        for r in REDUCTANTS {
            let rx = reduction(oxide, r);
            for t in [423.15, 573.15, 800.0, 1100.0] {
                let Some(full) = curved_gibbs_kj(&rx, t) else {
                    continue;
                };
                let held = rx.gibbs_kj(t);
                assert!(
                    (held - full).abs() < 13.0,
                    "{} + {} at {t} K: {held:.1} against {full:.1}",
                    oxide.key,
                    r.key
                );
                checked += 1;
            }
        }
    }
    assert!(checked > 80, "only {checked} points checked");
}

#[test]
fn every_dry_reaction_has_formation_data_and_balances() {
    use kerotakis_core::dry_reactions::displacement;
    let mut all: Vec<Reaction> = Vec::new();
    for oxide in OXIDES {
        all.extend(REDUCTANTS.iter().map(|r| reduction(oxide, r)));
    }
    for oxide in METAL_OXIDES {
        all.extend(METAL_REDUCTANTS.iter().map(|m| metal_reduction(oxide, m)));
    }
    for salt in VOLATILE_ACID_SALTS {
        all.extend(ACID_SALTS.iter().map(|a| displacement(*salt, *a)));
    }
    for rx in &all {
        assert!(rx.gibbs_kj(500.0).is_finite());
        let mut atoms = std::collections::BTreeMap::<String, f64>::new();
        for (key, n, _) in &rx.terms {
            let formula = kerotakis_core::species::lookup_key(key)
                .unwrap_or_else(|| panic!("{key} is not registered"))
                .formula;
            for (el, m) in kerotakis_core::stoich::parse_formula(formula)
                .unwrap()
                .counts
            {
                *atoms.entry(el).or_default() += n * m;
            }
        }
        assert!(atoms.values().all(|n| n.abs() < 1e-9), "{rx:?}: {atoms:?}");
    }
}
