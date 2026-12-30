//! Portable PHASES blocks. Resolution stays conservative: database membership
//! is insufficient without matching solid identity, basis and equilibrium law.
use super::{derived, index_for, registry_solid_matching, DerivedPhase, DerivedRole, DB_TAGS};
use crate::{databases, dbindex::DbIndex};
use kerotakis_core::stoich::{parse_formula_with, Equation, Formula, FormulaDialect, Side};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, serde::Serialize)]
pub struct Transfer {
    pub donor: &'static str,
    pub reaction: String,
    pub waters: f64,
    pub constants: Vec<String>,
}

impl Transfer {
    fn block(&self, name: &str) -> String {
        format!(
            "PHASES\n    {name}\n        {}\n        {}\n",
            self.reaction,
            self.constants.join("\n        ")
        )
    }
}

/// The reviewed donor of a borrowed equilibrium definition, if any.
pub fn transfer(name: &str, db_tag: &str) -> Option<&'static Transfer> {
    static BORROWED: OnceLock<BTreeMap<&'static str, BTreeMap<String, Transfer>>> = OnceLock::new();
    BORROWED
        .get_or_init(|| {
            let homes = [
                ("wateq4f", databases::wateq4f()),
                ("minteq.v4", databases::minteq_v4()),
            ]
            .map(|(tag, bytes)| (tag, String::from_utf8_lossy(bytes)));
            let homes = homes
                .each_ref()
                .map(|(tag, text)| (*tag, phase_entries(text)));
            DB_TAGS
                .into_iter()
                .chain(["sit"])
                .map(|tag| {
                    let d = derived();
                    let routed = index_for(tag);
                    let mut out = BTreeMap::new();
                    for phase in &d.all_phases {
                        if routed.has_phase(&phase.name)
                            || d.db_best.contains_key(&(phase.species.to_string(), tag))
                            || kerotakis_core::solubility::row_for(phase.species).is_some()
                            || !matches!(
                                d.roles.get(phase.species),
                                Some(DerivedRole::Mineral { .. })
                            )
                        {
                            continue;
                        }
                        // Respect the original donor ordering. Never silently replace a
                        // rejected entry with a different thermodynamic reference.
                        if let Some((donor, entries)) = homes
                            .iter()
                            .find(|(source, _)| index_for(source).has_phase(&phase.name))
                        {
                            if let Some(entry) = entries
                                .get(phase.name.as_str())
                                .and_then(|lines| checked_transfer(phase, donor, lines, routed))
                            {
                                out.insert(phase.name.clone(), entry);
                            }
                        }
                    }
                    (tag, out)
                })
                .collect()
        })
        .get(db_tag)?
        .get(name)
}

/// A `PHASES` input block for a solid the routed database lacks under every
/// name, as the database that has it writes it.
///
/// A solid that cannot be posed is dissolved whole: 20 g of barium carbonate
/// vanished in a beaker of water on `pitzer.dat`, and 5 g of magnesium fluoride
/// on `wateq4f.dat`. A solubility product is a statement about ion activities,
/// so it carries over wherever the ions are the same species. That is the
/// condition here: the solid dissolves to nothing but ions both files have as
/// masters or explicitly linked by proton loss in the donor, with the
/// original temperature terms where supplied. Electron transfers
/// and complexes stay at home. Salts with a measured solubility
/// (`solubility-v1.toml`) are held to that instead.
pub fn foreign_phase_definition(name: &str, db_tag: &str) -> Option<String> {
    transfer(name, db_tag).map(|entry| entry.block(name))
}

fn checked_transfer(
    phase: &DerivedPhase,
    donor: &'static str,
    lines: &[&str],
    routed: &DbIndex,
) -> Option<Transfer> {
    let source = index_for(donor);
    let info = source.phases.get(&phase.name)?;
    if info.is_gas
        || info.electrons != 0.
        || info.waters != phase.waters
        || registry_solid_matching(&info.composition, info.waters) != Some(phase.species)
    {
        return None;
    }
    let (reaction, constants) = parse_entry(lines)?;
    let (left, right) = reaction.split_once('=')?;
    let mut lhs = left.split(" + ");
    if lhs.next()?.trim() != info.formula || right.trim().is_empty() {
        return None;
    }
    let mut solid = Formula {
        counts: info.composition.clone(),
        charge: 0.,
    };
    if info.waters > 0. {
        *solid.counts.entry("H".into()).or_default() += 2. * info.waters;
        *solid.counts.entry("O".into()).or_default() += info.waters;
    }
    let mut equation = Equation {
        lhs: Side(vec![(1., solid)]),
        rhs: Side::default(),
        reversible: true,
    };
    let mut ions = 0;
    for (term, is_product) in lhs
        .map(|t| (t, false))
        .chain(right.split(" + ").map(|t| (t, true)))
    {
        let (amount, ion) = term_parts(term)?;
        if !matches!(ion, "H2O" | "H+" | "OH-") {
            if ion == "e-"
                || !shared_basis(
                    donor_element(source, ion)?,
                    routed.species_element.get(ion)?,
                )
            {
                return None;
            }
            ions += 1;
        }
        let formula = parse_formula_with(ion, FormulaDialect::PhreeqcMaster).ok()?;
        let side = if is_product {
            &mut equation.rhs
        } else {
            &mut equation.lhs
        };
        side.0.push((amount, formula));
    }
    (ions > 0 && equation.is_balanced()).then_some(Transfer {
        donor,
        reaction,
        waters: info.waters,
        constants,
    })
}

// Keep the recipient's exact master requirement. A donor may spell
// unit charge explicitly (Cu+1) or define the same ion by proton loss
// (H2S = HS- + H+). The phase reaction itself is never rewritten.
fn donor_element<'a>(source: &'a DbIndex, ion: &str) -> Option<&'a str> {
    let masters = &source.species_element;
    masters
        .get(ion)
        .or_else(|| {
            if ion.ends_with(['+', '-']) {
                masters.get(&format!("{ion}1"))
            } else {
                None
            }
        })
        .or_else(|| source.conjugate_bases.get(ion))
        .map(String::as_str)
}

// A valence-free master on one side is compatible with a tagged master
// for the identical ion. Two explicitly different valences are not.
fn shared_basis(a: &str, b: &str) -> bool {
    a == b
        || a.split_once('(').is_some_and(|(base, _)| base == b)
        || b.split_once('(').is_some_and(|(base, _)| base == a)
}

fn term_parts(term: &str) -> Option<(f64, &str)> {
    let term = term.trim();
    let digits = term.find(|c: char| !c.is_ascii_digit() && c != '.')?;
    let n = if digits == 0 {
        1.
    } else {
        term[..digits].parse::<f64>().ok()?
    };
    let ion = term[digits..].trim();
    (n.is_finite() && n > 0. && !ion.is_empty() && !ion.contains(char::is_whitespace))
        .then_some((n, ion))
}

// A heat alone cannot set equilibrium. Read the final definition, matching
// database overrides, and never copy an unexamined inline statement.
fn phase_entries(database: &str) -> BTreeMap<&str, Vec<&str>> {
    let mut in_phases = false;
    let mut entries = BTreeMap::new();
    let mut active = None;
    for raw in database.lines() {
        let line = raw.split('#').next().unwrap().trim_end();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(char::is_whitespace) && !line.contains('=') {
            let word = line.split_whitespace().next().unwrap();
            if word == "END"
                || word.len() > 3 && word.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            {
                in_phases = word == "PHASES";
            }
            active = in_phases.then_some(word);
            if in_phases {
                entries.insert(word, Vec::new());
            }
        } else if let Some(name) = active {
            entries
                .get_mut(name)
                .unwrap()
                .extend(line.split(';').map(str::trim).filter(|s| !s.is_empty()));
        }
    }
    entries
}

fn parse_entry(lines: &[&str]) -> Option<(String, Vec<String>)> {
    let (&reaction, rest) = lines.split_first()?;
    let mut constants = Vec::new();
    let mut law = false;
    for &line in rest {
        let tokens: Vec<_> = line.split_whitespace().collect();
        let (key, values) = tokens.split_first()?;
        let keyword = key.strip_prefix('-').unwrap_or(key).to_ascii_lowercase();
        let finite = |s: &&str| s.parse::<f64>().is_ok_and(f64::is_finite);
        match keyword.as_str() {
            "log_k" if values.len() == 1 && values.iter().all(finite) => law = true,
            "analytic" | "analytical" | "analytical_expression"
                if (1..=6).contains(&values.len()) && values.iter().all(finite) =>
            {
                law = true
            }
            "delta_h"
                if (1..=2).contains(&values.len())
                    && crate::dbindex::parse_delta_h(&tokens).is_some() => {}
            "vm" | "v_m" => continue,
            _ => return None,
        }
        constants.push(line.to_string());
    }
    (reaction.contains('=') && law).then(|| (reaction.to_string(), constants))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::{all_phases, phase_by_name};

    fn phase_entry(text: &str, name: &str) -> Option<(String, Vec<String>)> {
        parse_entry(phase_entries(text).get(name)?)
    }

    #[test]
    fn missing_equilibrium_constant_cannot_be_borrowed() {
        let header = "PHASES\nCalcite\n    CaCO3 = Ca+2 + CO3-2\n    ";
        for terms in [
            "delta_h -9.61 kJ",
            "log_k NaN",
            "log_k -8; delta_h 100 unknown",
            "log_k inf",
            "log_k",
            "log_k_suffix 2",
            "log_k -8; -add_logk Unknown 1",
            "-analytical 1 2 NaN",
        ] {
            assert!(
                phase_entry(&format!("{header}{terms}\nEND\n"), "Calcite").is_none(),
                "{terms}"
            );
        }
        let source = format!(
            "{header}log_k -9\n{header}log_k -8.44; -delta_h -2.94 kcal # ; log_k 9\nEND\n"
        );
        assert_eq!(
            phase_entry(&source, "Calcite").unwrap().1,
            ["log_k -8.44", "-delta_h -2.94 kcal"]
        );
        let lost = format!("{source}{header}delta_h 1 kJ\n");
        assert!(phase_entry(&lost, "Calcite").is_none());
    }

    #[test]
    fn unsupported_terms_cannot_hide_behind_the_last_ion() {
        let calcite = phase_by_name("Calcite").unwrap();
        let check = |reaction: &str, db: &DbIndex| {
            let text = format!("PHASES\nCalcite\n    {reaction}\n    log_k -8.48\nEND\n");
            checked_transfer(calcite, "wateq4f", &phase_entries(&text)["Calcite"], db).is_some()
        };
        let mut target = DbIndex::default();
        for ion in ["Ca+2", "CO3-2"] {
            target.species_element.insert(
                ion.into(),
                index_for("wateq4f").species_element[ion].clone(),
            );
        }
        let valid = "CaCO3 = Ca+2 + CO3-2";
        assert!(check(valid, &target));
        for rx in [
            "CaCO3 = Missing+2  CO3-2",
            "CaCO3 = Ca+2 + CO3-2 + H2O",
            "CaCO3 = Ca+2 + CO3-2 + e-",
            "CaCO3:2H2O = Ca+2 + CO3-2 + 2 H2O",
            "CaCO3 = Ca+2 + 0.5 CO3-2",
            "CaCO3 = Ca+2 + CO3-2 +",
        ] {
            assert!(!check(rx, &target), "{rx}");
        }
        target.species_element.insert("Ca+2".into(), "Mg".into());
        assert!(!check(valid, &target));
        assert!(shared_basis("Fe", "Fe(2)"));
        assert!(!shared_basis("Fe(2)", "Fe(3)"));
    }

    #[test]
    fn transfer_inventory() {
        for (tag, expected) in [
            ("wateq4f", 10),
            ("minteq.v4", 0),
            ("pitzer", 5),
            ("sit", 68),
        ] {
            let mut count = 0;
            for phase in all_phases() {
                if let Some(t) = transfer(&phase.name, tag) {
                    count += 1;
                    assert!(!index_for(tag).has_phase(&phase.name));
                    assert_eq!(t.waters, phase.waters);
                }
            }
            assert_eq!(count, expected, "review changed transfers into {tag}");
        }
        assert_eq!(transfer("Ca4H(PO4)3:3H2O", "wateq4f").unwrap().waters, 3.);
        // WATEQ4F spells the master Cu+1 and defines HS- from H2S.
        for name in ["CuI", "Sphalerite"] {
            assert_eq!(transfer(name, "sit").unwrap().donor, "wateq4f");
        }
    }

    #[cfg(feature = "engine")]
    #[test]
    fn native_log_k_matches_for_every_transfer_at_three_temperatures() {
        use std::fmt::Write;
        for (tag, target) in [
            ("wateq4f", databases::wateq4f()),
            ("minteq.v4", databases::minteq_v4()),
            ("pitzer", databases::pitzer()),
            ("sit", databases::sit()),
        ] {
            for (donor, source) in [
                ("minteq.v4", databases::minteq_v4()),
                ("wateq4f", databases::wateq4f()),
            ] {
                let mut blocks = String::new();
                let mut names = Vec::new();
                let mut punch = String::new();
                for phase in all_phases() {
                    let name = &phase.name;
                    if let Some(t) = transfer(name, tag).filter(|t| t.donor == donor) {
                        blocks.push_str(&t.block(name));
                        names.push(name);
                        writeln!(punch, "{} PUNCH LK_PHASE(\"{name}\")", names.len() * 10).unwrap();
                    }
                }
                if names.is_empty() {
                    continue;
                }
                let mut original = crate::Phreeqc::with_database(source).unwrap();
                let mut routed = crate::Phreeqc::with_database(target).unwrap();
                let headers = (0..names.len())
                    .map(|i| format!("k{i}"))
                    .collect::<Vec<_>>()
                    .join(" ");
                for temp in [10, 25, 40] {
                    let input=format!("SOLUTION 1\n temp {temp}\nSELECTED_OUTPUT\n -reset false\n -high_precision true\nUSER_PUNCH\n -headings {headers}\n{punch}END\n");
                    original.run(&input).unwrap();
                    routed.run(&format!("{blocks}{input}")).unwrap();
                    for (i, name) in names.iter().enumerate() {
                        let column = format!("k{i}");
                        let a = original.last_value(&column).unwrap();
                        let b = routed.last_value(&column).unwrap();
                        assert!(
                            a > -900. && (a - b).abs() < 1e-8,
                            "{name} {donor} -> {tag} at {temp} C: {a} vs {b}"
                        );
                    }
                }
            }
        }
    }

    #[cfg(feature = "engine")]
    #[test]
    fn ferrous_hydroxide_saturation_uses_the_donor_law_on_each_activity_basis() {
        let block = foreign_phase_definition("Fe(OH)2", "wateq4f").unwrap();
        for (database, prefix) in [
            (databases::minteq_v4(), ""),
            (databases::wateq4f(), block.as_str()),
        ] {
            let mut engine = crate::Phreeqc::with_database(database).unwrap();
            for ph in [6., 8.] {
                engine.run(&format!("{prefix}SOLUTION 1\n    temp 25\n    pH {ph}\n    pe -4\n    Fe(2) 0.1\n    Cl 0.2\nSELECTED_OUTPUT\n    -reset false\n    -high_precision true\n    -activities Fe+2 H2O H+\n    -saturation_indices Fe(OH)2\nEND\n")).unwrap();
                let output = engine.selected_output();
                let row = output.last().unwrap();
                let read = |i: usize| row[i].parse::<f64>().unwrap();
                // MINTEQ: Fe(OH)2 + 2 H+ = Fe+2 + 2 H2O, log K = 13.564.
                let expected = read(0) + 2. * read(1) - 2. * read(2) - 13.564;
                assert!((read(2) + ph).abs() < 1e-7 && read(0) > -40.);
                assert!(
                    (expected - read(3)).abs() < 1e-7,
                    "{output:?}, expected {expected}"
                );
            }
        }
    }
}
