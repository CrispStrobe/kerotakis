//! What a salt becomes in water has the charge the salt had. A persulfate
//! read as two sulfates would be two electrons short, and the solution would
//! make up for them with acid that nobody added.

use kerotakis_core::{species, stoich};
use kerotakis_phreeqc::derived::{self, DerivedRole};

/// Electrons `key` lacks once its dissolved ions, water, H+ and OH- are taken
/// out of it; `None` when an ion has no formula to take.
fn electrons_short(key: &str, elements: &[(String, f64)]) -> Option<f64> {
    let whole = stoich::parse_formula(species::lookup_key(key)?.formula).ok()?;
    let of = |formula: &stoich::Formula, el: &str| formula.counts.get(el).copied().unwrap_or(0.0);
    let (mut h, mut o, mut charge) = (of(&whole, "H"), of(&whole, "O"), whole.charge);
    for (element, n) in elements {
        let ion = species::lookup_key(derived::booking_ion(element)?)?;
        let ion = stoich::parse_formula(ion.formula).ok()?;
        h -= n * of(&ion, "H");
        o -= n * of(&ion, "O");
        charge -= n * ion.charge;
    }
    Some(h - 2.0 * o - charge)
}

#[test]
fn what_dissolves_is_as_neutral_as_its_bottle() {
    let mut wrong = Vec::new();
    let mut seen = 0;
    for s in species::all_species() {
        let Some(DerivedRole::Dissolves(elements)) = derived::role(s.key) else {
            continue;
        };
        match electrons_short(s.key, elements) {
            Some(short) if short.abs() > 1e-9 => {
                wrong.push(format!("{} {short} {elements:?}", s.key))
            }
            Some(_) => seen += 1,
            None => println!("no ion: {} {elements:?}", s.key),
        }
    }
    println!("{seen}");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
