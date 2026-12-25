//! What an ion pair is made of.
//!
//! In a strong solution most of an anion can sit in pairs with the cation:
//! in 7 molal sodium chromate nearly all of the chromium is `NaCrO4-`. The
//! bench has no name for a pair and books its parts, and which part it is
//! matters: `NaCrO4-` is chromate and `NaHCO3` hydrogen carbonate, however
//! little of either is left free.
//!
//! The databases say so themselves. Every species is defined by a reaction,
//! and the protons in it count off which form of the acid went in. An ion of
//! several units may hold two forms: `B4O5(OH)4-2` gave off two protons for
//! four borons, so it is two boric acids and two borates.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::dbindex::reaction_terms;
use crate::{derived, ligand_routing};

/// A species that holds one of the forms of a protonation split.
#[derive(Debug, Clone, PartialEq)]
pub struct IonPair {
    /// The database's name of it.
    pub name: String,
    /// The registry's key of each form it holds, and how many of them.
    pub holds: Vec<(&'static str, f64)>,
    /// What else has to be in the solution for it to form.
    others: Vec<String>,
}

impl IonPair {
    /// Whether everything it is made of is there.
    pub fn can_form(&self, elements: &[String]) -> bool {
        self.others.iter().all(|other| {
            elements
                .iter()
                .any(|e| ligand_routing::base(e) == ligand_routing::base(other))
        })
    }
}

/// Atoms per species by master element, and protons.
#[derive(Debug, Clone, Default)]
struct Makeup {
    elements: BTreeMap<String, f64>,
    protons: f64,
}

fn makeups(tag: &str) -> BTreeMap<String, Makeup> {
    let index = derived::index_for(tag);
    let text = String::from_utf8_lossy(ligand_routing::database_bytes(tag)).into_owned();
    let mut out: BTreeMap<String, Makeup> = index
        .species_element
        .iter()
        .filter(|(name, _)| name.as_str() != "H+")
        .map(|(name, element)| {
            let elements = BTreeMap::from([(element.clone(), 1.0)]);
            (
                name.clone(),
                Makeup {
                    elements,
                    protons: 0.0,
                },
            )
        })
        .collect();
    let masters: Vec<String> = out.keys().cloned().collect();
    let mut in_species = false;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("");
        let first = line.split_whitespace().next().unwrap_or("");
        if first.is_empty() {
            continue;
        }
        if !line.starts_with([' ', '\t'])
            && first.len() > 3
            && first.chars().all(|c| c.is_ascii_uppercase() || c == '_')
        {
            in_species = first == "SOLUTION_SPECIES";
            continue;
        }
        let Some((lhs, rhs)) = line.split_once('=').filter(|_| in_species) else {
            continue;
        };
        let mut right = reaction_terms(rhs).into_iter();
        let Some((_, name)) = right.next() else {
            continue;
        };
        if masters.contains(&name) {
            continue;
        }
        let mut made = Makeup::default();
        let known = reaction_terms(lhs)
            .into_iter()
            .chain(right.map(|(n, term)| (-n, term)))
            .all(|(n, term)| match term.as_str() {
                "H2O" => true,
                "H+" => {
                    made.protons += n;
                    true
                }
                // Made by reduction or oxidation, not out of its parts.
                "e-" => false,
                _ => out.get(&term).cloned().is_some_and(|part| {
                    made.protons += n * part.protons;
                    for (element, atoms) in part.elements {
                        *made.elements.entry(element).or_default() += n * atoms;
                    }
                    true
                }),
            });
        if known {
            made.elements.retain(|_, n| n.abs() > 1e-9);
            out.insert(name, made);
        }
    }
    out
}

fn build(tag: &str) -> BTreeMap<&'static str, Vec<IonPair>> {
    let makeups = makeups(tag);
    let mut out = BTreeMap::new();
    for (state, split) in derived::PROTONATION_SPLITS {
        let atoms = |made: &Makeup| made.elements.get(*state).copied().unwrap_or(0.0);
        // The free forms: atoms of the element, protons, registry key.
        let forms: Vec<(f64, f64, &'static str)> = split
            .iter()
            .filter_map(|(species, key)| {
                derived::native_spellings(species)
                    .find_map(|spelling| makeups.get(spelling))
                    .map(|made| (atoms(made), made.protons, *key))
            })
            .collect();
        let free: Vec<&str> = split
            .iter()
            .flat_map(|(species, _)| derived::native_spellings(species))
            .collect();
        let pairs = makeups
            .iter()
            .filter(|(name, made)| atoms(made) > 0.0 && !free.contains(&name.as_str()))
            .filter_map(|(name, made)| {
                let n = atoms(made);
                let same = |a: f64, b: f64| (a - b).abs() < 1e-9;
                let whole = forms
                    .iter()
                    .find(|(atoms, protons, _)| same(*atoms, n) && same(*protons, made.protons))
                    .map(|form| vec![(form.2, 1.0)]);
                let several = || {
                    let mut single: Vec<_> = forms.iter().filter(|f| same(f.0, 1.0)).collect();
                    single.sort_by(|a, b| a.1.total_cmp(&b.1));
                    let each = made.protons / n;
                    if let Some(form) = single.iter().find(|form| same(form.1, each)) {
                        return Some(vec![(form.2, n)]);
                    }
                    let above = single.iter().position(|form| form.1 > each)?;
                    let (less, more) = (single[above.checked_sub(1)?], single[above]);
                    let share = (each - less.1) / (more.1 - less.1);
                    Some(vec![(less.2, n * (1.0 - share)), (more.2, n * share)])
                };
                let holds = whole.or_else(several)?;
                let others = made.elements.keys().filter(|e| e != state).cloned();
                Some(IonPair {
                    name: name.clone(),
                    holds,
                    others: others.collect(),
                })
            })
            .collect();
        out.insert(*state, pairs);
    }
    out
}

/// The pairs of database `tag` that hold a form of `state`.
pub fn holding(tag: &str, state: &str) -> &'static [IonPair] {
    static PAIRS: OnceLock<BTreeMap<&'static str, BTreeMap<&'static str, Vec<IonPair>>>> =
        OnceLock::new();
    PAIRS
        .get_or_init(|| {
            derived::DB_TAGS
                .iter()
                .map(|tag| (*tag, build(tag)))
                .collect()
        })
        .get(tag)
        .and_then(|states| states.get(state))
        .map_or(&[], Vec::as_slice)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(tag: &str, state: &str, name: &str) -> Option<(&'static str, f64)> {
        let pair = holding(tag, state).iter().find(|pair| pair.name == name)?;
        assert_eq!(pair.holds.len(), 1, "{name}");
        Some(pair.holds[0])
    }

    #[test]
    fn a_polyborate_is_part_acid_and_part_borate() {
        for (name, acid, borate) in [("B3O3(OH)4-", 2.0, 1.0), ("B4O5(OH)4-2", 2.0, 2.0)] {
            let pair = holding("pitzer", "B")
                .iter()
                .find(|pair| pair.name == name)
                .unwrap_or_else(|| panic!("{name}"));
            for (form, count) in [("H3BO3", acid), ("H2BO3-", borate)] {
                let has = pair.holds.iter().find(|(key, _)| *key == form).unwrap().1;
                assert!((has - count).abs() < 1e-9, "{name}: {has} of {form}");
            }
        }
    }

    #[test]
    fn the_protons_tell_which_form_went_in() {
        for tag in ["wateq4f", "minteq.v4"] {
            assert_eq!(held(tag, "C", "CaCO3"), Some(("CO3-2", 1.0)), "{tag}");
            assert_eq!(held(tag, "C", "NaHCO3"), Some(("HCO3-", 1.0)), "{tag}");
            assert_eq!(held(tag, "C", "CaHCO3+"), Some(("HCO3-", 1.0)), "{tag}");
            assert_eq!(held(tag, "P", "NaHPO4-"), Some(("HPO4-2", 1.0)), "{tag}");
            assert_eq!(held(tag, "P", "CaPO4-"), Some(("PO4-3", 1.0)), "{tag}");
            assert_eq!(held(tag, "P", "CaH2PO4+"), Some(("H2PO4-", 1.0)), "{tag}");
        }
        assert_eq!(held("minteq.v4", "Cr(6)", "NaCrO4-"), Some(("CrO4-2", 1.0)));
        assert_eq!(held("minteq.v4", "N(-3)", "Ag(NH3)2+"), Some(("NH3", 2.0)));
        assert_eq!(held("pitzer", "B", "CaB(OH)4+"), Some(("H2BO3-", 1.0)));
    }

    #[test]
    fn a_free_form_or_a_stranger_is_no_pair() {
        assert_eq!(held("minteq.v4", "Cr(6)", "Cr2O7-2"), None);
        // Fully protonated chromic acid has no key of its own.
        assert_eq!(held("minteq.v4", "Cr(6)", "H2CrO4"), None);
        assert_eq!(held("wateq4f", "C", "CO3-2"), None);
    }

    #[test]
    fn a_pair_needs_its_other_half() {
        let pair = holding("wateq4f", "C")
            .iter()
            .find(|pair| pair.name == "NaHCO3")
            .unwrap();
        assert!(pair.can_form(&["C".into(), "Na".into()]));
        assert!(!pair.can_form(&["C".into(), "Ca".into()]));
    }
}
