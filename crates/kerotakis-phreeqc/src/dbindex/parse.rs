//! PHREEQC reaction-term, enthalpy, phase-equation, hydrate, and formula parsers.

use std::collections::BTreeMap;

use super::{DbIndex, PhaseInfo, SpeciesReaction};

/// One side of a PHREEQC reaction as `(coefficient, species)` terms.
/// Terms are joined by a `+` or `-` that stands apart (a bare `+` would split
/// `Na+`), and `sit.dat` begins many with one, `- H+ + H2O = OH-`. The
/// coefficient may stand apart (`10 H+`) or be written onto the name (`2H2O`).
pub(crate) fn reaction_terms(side: &str) -> Vec<(f64, String)> {
    let mut out = Vec::new();
    let mut coefficient = 1.0;
    for token in side.split_whitespace() {
        if token == "+" {
            continue;
        }
        if token == "-" {
            coefficient = -coefficient;
            continue;
        }
        if let Ok(n) = token.parse::<f64>() {
            coefficient *= n;
            continue;
        }
        let digits = token
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(0);
        let (n, name) = match token[..digits].parse::<f64>() {
            Ok(n) => (n, &token[digits..]),
            Err(_) => (1.0, token),
        };
        out.push((coefficient * n, name.to_string()));
        coefficient = 1.0;
    }
    out
}

/// Every species' enthalpy relative to the primary master basis — see
/// [`DbIndex::species_basis_h_kj`]. `H+`, `H2O` and `e-` are the zero of
/// PHREEQC's own convention; a species defined by an identity reaction is
/// a primary master; a listed master with no reaction of its own is too.
pub(super) fn basis_enthalpies(
    reactions: &BTreeMap<String, SpeciesReaction>,
    idx: &DbIndex,
) -> BTreeMap<String, f64> {
    fn resolve(
        name: &str,
        reactions: &BTreeMap<String, SpeciesReaction>,
        idx: &DbIndex,
        memo: &mut BTreeMap<String, Option<f64>>,
        depth: usize,
    ) -> Option<f64> {
        if matches!(name, "H+" | "H2O" | "e-") {
            return Some(0.0);
        }
        if let Some(known) = memo.get(name) {
            return *known;
        }
        let anchor = anchored_enthalpy(name, |ion| resolve(ion, reactions, idx, memo, depth + 1));
        // A cycle or an absurd chain is not a basis.
        if depth > 32 {
            return None;
        }
        let value = match reactions.get(name) {
            None => idx.species_element.contains_key(name).then_some(0.0),
            Some((lhs, rhs)) if rhs.is_empty() && lhs.len() == 1 && lhs[0].1 == name => Some(0.0),
            // A listed (secondary) master whose reaction states no
            // enthalpy is the zero `aqueous_enthalpy` already treats it as;
            // this keeps its family priced exactly as before.
            Some(_)
                if !idx.species_delta_h_kj.contains_key(name)
                    && idx.species_element.contains_key(name) =>
            {
                Some(0.0)
            }
            Some((lhs, rhs)) => idx.species_delta_h_kj.get(name).copied().and_then(|dh| {
                let mut h = dh;
                for (n, term) in lhs {
                    h += n * resolve(term, reactions, idx, memo, depth + 1)?;
                }
                for (n, term) in rhs {
                    h -= n * resolve(term, reactions, idx, memo, depth + 1)?;
                }
                h.is_finite().then_some(h)
            }),
        };
        let value = match (value, anchor) {
            (Some(h), Some(nbs)) if (h - nbs).abs() > 10.0 => Some(nbs),
            _ => value,
        };
        memo.insert(name.to_string(), value);
        value
    }
    let mut memo = BTreeMap::new();
    reactions
        .keys()
        .filter_map(|name| resolve(name, reactions, idx, &mut memo, 0).map(|h| (name.clone(), h)))
        .collect()
}

/// Species in another oxidation state than their element's basis ion: database
/// name, registry key, basis ion, atoms of the element, and the database's own
/// step in kJ/mol from the registry species to its spelling of it.
const ANCHORED: &[(&str, &str, &str, f64, f64)] = &[
    ("Hypochlorite-", "ClO-", "Cl-", 1.0, 0.0),
    ("Sulfite-2", "SO3-2", "SO4-2", 1.0, 0.0),
    ("Thiosulfate-2", "S2O3-2", "SO4-2", 2.0, 0.0),
    ("Tetrathionate-2", "S4O6-2", "SO4-2", 4.0, 0.0),
    ("HS-", "HS-", "SO4-2", 1.0, 0.0),
    ("MnO4-", "MnO4-", "Mn+2", 1.0, 0.0),
    ("Cr(OH)2+", "Cr+3", "CrO4-2", 1.0, 129.62),
];

/// Such a species' enthalpy on the element's basis, from the NBS formation
/// enthalpies. It replaces a database value more than 10 kJ/mol away:
/// minteq.v4 gives hypochlorite, sulfite and thiosulfate a zero of their own
/// and prints hydrosulfide's kilocalories as kilojoules, its chromium(III) is
/// 268 kJ/mol off chromate, and wateq4f's permanganate is 84 kJ/mol too low. Everything written in terms of the
/// species follows.
pub(crate) fn anchored_enthalpy(
    name: &str,
    ion_price: impl FnOnce(&str) -> Option<f64>,
) -> Option<f64> {
    use kerotakis_core::{formation, species, stoich};
    let (_, key, ion, atoms, own_step) = ANCHORED.iter().find(|row| row.0 == name)?;
    let aqueous = |k: &str| formation::enthalpy_kj(k, species::Phase::Aqueous);
    let oxygens = |k: &str| {
        let formula = stoich::parse_formula(species::lookup_key(k)?.formula).ok()?;
        Some(formula.counts.get("O").copied().unwrap_or(0.0))
    };
    let waters = oxygens(key)? - atoms * oxygens(ion)?;
    let water = formation::enthalpy_kj("water", species::Phase::Liquid)?;
    let step = aqueous(key)? - atoms * aqueous(ion)? - waters * water;
    Some(step + own_step + atoms * ion_price(ion)?)
}

/// A PHREEQC `delta_h` line's value in kJ/mol.
///
/// The unit is optional and the databases disagree: minteq.v4 writes
/// `delta_h 4.06 kJ`, wateq4f writes `delta_h 3.72 kcal`. PHREEQC's own
/// default when none is given is kilojoules, so that is what an absent
/// unit means here too — getting this wrong is a silent factor of 4.184,
/// which is exactly the size of error that looks like a plausible number.
pub(crate) fn parse_delta_h(tokens: &[&str]) -> Option<f64> {
    let value: f64 = tokens.get(1)?.parse().ok()?;
    let unit = tokens
        .get(2)
        .map(|u| u.trim_end_matches("/mol").to_ascii_lowercase());
    let kj = match unit.as_deref() {
        None | Some("") | Some("kj") => value,
        Some("kcal") => value * 4.184,
        Some("cal") => value * 4.184e-3,
        Some("j") => value * 1e-3,
        // A unit we do not know is not a unit we may guess at.
        Some(_) => return None,
    };
    kj.is_finite().then_some(kj)
}

/// ΔH at 25 °C from a PHREEQC `-analytic` log K expression, kJ/mol.
///
/// Some databases state no `delta_h` at all and give the temperature
/// dependence of log K directly — pitzer does this for nearly everything,
/// including water's own dissociation. The enthalpy is still in there; it
/// is the slope. Van 't Hoff:
///
/// ```text
///     log K = A1 + A2 T + A3/T + A4 log10(T) + A5/T^2 + A6 T^2
///     dH    = R T^2 ln(10) [ A2 - A3/T^2 + A4/(T ln10) - 2 A5/T^3 + 2 A6 T ]
/// ```
///
/// Checked against the engine, which is the only honest way to trust it:
/// pitzer's `OH-` comes out at 56.359 kJ/mol here and PHREEQC's own
/// `species_delta_h` answers 56.36.
///
/// This is what lets the heat balance behave identically in a browser,
/// where there is no engine to ask. Deriving it from the shipped file
/// instead of querying a linked library is the difference between a
/// cache-only replay matching a live run and diverging from it.
pub(super) fn delta_h_from_analytic(tokens: &[&str]) -> Option<f64> {
    let mut a = [0.0f64; 6];
    let mut seen = 0;
    for (i, slot) in a.iter_mut().enumerate() {
        match tokens.get(i + 1) {
            Some(t) => match t.parse::<f64>() {
                Ok(v) => {
                    *slot = v;
                    seen += 1;
                }
                Err(_) => break,
            },
            None => break,
        }
    }
    // Fewer than two coefficients cannot express a slope.
    if seen < 2 {
        return None;
    }
    const R: f64 = 8.314_462_618_153_24;
    let t = 298.15_f64;
    let ln10 = std::f64::consts::LN_10;
    let dlog_k =
        a[1] - a[2] / (t * t) + a[3] / (t * ln10) - 2.0 * a[4] / (t * t * t) + 2.0 * a[5] * t;
    let kj = R * t * t * ln10 * dlog_k / 1000.0;
    kj.is_finite().then_some(kj)
}

pub(super) fn parse_phase_equation(line: &str, idx: &DbIndex, name: &str) -> Option<PhaseInfo> {
    let (lhs, rhs) = line.split_once('=')?;
    // The formula is the first LHS term (coefficient 1 by convention).
    // Terms are separated by " + " — a bare '+' split would break charged
    // species like Na+.
    let formula = lhs.split(" + ").next()?.trim().to_string();
    if formula.is_empty() {
        return None;
    }
    let (base, waters) = split_hydrate(&formula);
    let composition = parse_formula(&base)?;

    // Elements moved into solution: read the RHS master species.
    let mut elements: Vec<(String, f64)> = Vec::new();
    let mut products: Vec<(String, f64)> = Vec::new();
    for (coeff, species) in reaction_terms(rhs) {
        let species = species.as_str();
        // `H+` and `OH-` are real products and are priced (H+ at zero,
        // being a master species; OH- is not), even though they carry no
        // ELEMENT into solution. Water and electrons are the basis.
        if !matches!(species, "H2O" | "e-") {
            match products.iter_mut().find(|(s, _)| s == species) {
                Some(entry) => entry.1 += coeff,
                None => products.push((species.to_string(), coeff)),
            }
        }
        if matches!(species, "H2O" | "H+" | "OH-" | "e-") {
            continue;
        }
        if let Some(el) = idx.species_element.get(species) {
            if let Some(entry) = elements.iter_mut().find(|(e, _)| e == el) {
                entry.1 += coeff;
            } else {
                elements.push((el.clone(), coeff));
            }
        }
    }

    // Electrons on either side: `S + 2 e- = S-2` (wateq4f's Sulfur) has
    // them on the left, where the product loop above does not look.
    let electrons: f64 = lhs
        .split(" + ")
        .chain(rhs.split(" + "))
        .filter_map(|term| {
            let mut parts = term.split_whitespace();
            match (parts.next(), parts.next()) {
                (Some("e-"), None) => Some(1.0),
                (Some(c), Some("e-")) => c.parse::<f64>().ok(),
                _ => None,
            }
        })
        .sum();

    Some(PhaseInfo {
        formula,
        composition,
        waters,
        electrons,
        products,
        elements,
        log_k: None,
        delta_h_kj: None,
        is_gas: name.ends_with("(g)"),
    })
}

/// Split "CaSO4:2H2O" → ("CaSO4", 2.0). Also accepts "·" as used in
/// registry formulas.
pub fn split_hydrate(formula: &str) -> (String, f64) {
    for sep in [':', '·'] {
        if let Some((base, hydrate)) = formula.split_once(sep) {
            let digits: String = hydrate
                .chars()
                .take_while(|c| c.is_ascii_digit() || *c == '.')
                .collect();
            if hydrate.ends_with("H2O") {
                let n = if digits.is_empty() {
                    1.0
                } else {
                    digits.parse().unwrap_or(1.0)
                };
                return (base.to_string(), n);
            }
        }
    }
    (formula.to_string(), 0.0)
}

/// Element counts of a simple formula (charge suffixes ignored, one level
/// of parentheses supported). Returns None on anything unparseable.
pub fn parse_formula(formula: &str) -> Option<BTreeMap<String, f64>> {
    // OPT-8: this used to be a second, independent formula parser. The
    // 2026-08-23 differential over all 641 formulas in the shipped
    // databases found zero numeric disagreements with stoich's parser
    // and exactly one dialect difference — PHREEQC's pseudo-element
    // master species — so the second implementation died and this is
    // now an adapter over the one parser, asked in the PhreeqcMaster
    // dialect. tests/formula_parser_diff.rs holds the corpus.
    let f = kerotakis_core::stoich::parse_formula_with(
        formula,
        kerotakis_core::stoich::FormulaDialect::PhreeqcMaster,
    )
    .ok()?;
    if f.counts.is_empty() {
        return None;
    }
    Some(f.counts)
}
