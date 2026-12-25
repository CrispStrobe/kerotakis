//! Metals that `pitzer.dat` lacks, for the little of them a brine may hold.
//!
//! A pinch of a copper salt used to move a whole strong solution to a dataset
//! for dilute water, whose activity model is wrong at that strength by far
//! more than the pinch matters. Here the brine dataset gets the metal instead.
//!
//! Nothing is chosen by hand: of the dataset for dilute water, every species
//! and every solid is taken whose reaction closes over the ions the brine
//! dataset has, the metal, and the species taken before it. What needs an ion
//! it lacks (sulfides, arsenates) or electrons is left where it is. Constants
//! and heats are the donor's own. Interaction coefficients are not known but
//! estimated from the charge (`charge_analogs`), so species of a charge no
//! measured salt has stay out, and `activity_range` admits a metal only as a trace.

use std::collections::{BTreeMap, BTreeSet};

use std::sync::OnceLock;

use crate::charge_analogs::{can_be_estimated, charge, MAJOR};

/// The metals: element, and the ion its reactions are written on. wateq4f is
/// asked first, as it is for dilute water; minteq.v4 gives the metals and the
/// complexes (acetate, citrate, sulfite) that wateq4f does not have. Tin(IV)
/// is not here: its ion of charge four would stay out, and what is left of it
/// is the hydroxide complex, which in acid is wrong.
const METALS: &[(&str, &str)] = &[
    ("Ag", "Ag+"),
    ("Al", "Al+3"),
    ("Cd", "Cd+2"),
    ("Co", "Co+2"),
    ("Cu", "Cu+2"),
    ("Ni", "Ni+2"),
    ("Pb", "Pb+2"),
    ("Sn", "Sn(OH)2"),
    ("Zn", "Zn+2"),
];

/// Metals `pitzer.dat` has, for the partners it says nothing about: it knows
/// calcium beside chloride and carbonate, not beside phosphate or citrate, and
/// iron(II) not even beside hydroxide.
const OWN: &[(&str, &str)] = &[
    ("Ba", "Ba+2"),
    ("Ca", "Ca+2"),
    ("Fe", "Fe+2"),
    ("Mg", "Mg+2"),
    ("Mn", "Mn+2"),
    ("Sr", "Sr+2"),
];

/// The charge the ions above stand for, where a dataset knows others too.
const STATES: &[&str] = &["Cu(+2)", "Co(2)", "Fe(2)", "Mn(2)"];

/// Other oxidation states of the metals, on the ions their datasets write them
/// on. Each is a component of its own ([`SEPARATE`]): nothing turns into another
/// here, and a mixture that would react is left to the datasets that have the
/// reaction (`aqueous`).
const OTHER_STATES: &[(&str, &str)] = &[
    ("Fe(3)", "Fe+3"),
    ("Cr(3)", "Cr(OH)2+"),
    ("Mn(3)", "Mn+3"),
    ("Mn(6)", "MnO4-2"),
    ("Mn(7)", "MnO4-"),
];

/// The metals with more than one state in the brine dataset.
pub const SEPARATE: &[&str] = &["Cr", "Fe", "Mn"];

/// Every element, or state of one, this module gives the brine dataset.
pub fn elements() -> impl Iterator<Item = &'static str> {
    METALS
        .iter()
        .chain(OTHER_STATES)
        .map(|(element, _)| *element)
}

/// The name of a state without the sign some datasets write: `Fe(+3)`.
fn unsigned(name: &str) -> String {
    name.replace("(+", "(")
}

static LEFT_OUT: OnceLock<BTreeSet<(String, String)>> = OnceLock::new();

/// Pairs of a metal and a ligand of which a species was left out for its
/// charge. Silver goes into thiosulfate as `Ag(S2O3)2-3`; without it the brine
/// dataset has no say in that. What a brine itself is made of is not counted:
/// chloride has the lower complexes too.
pub fn left_out() -> &'static BTreeSet<(String, String)> {
    crate::databases::pitzer();
    LEFT_OUT.get_or_init(BTreeSet::new)
}

#[derive(Default, Clone)]
struct Entry {
    /// The line that names a solid; none for a species.
    name: Option<String>,
    equation: String,
    options: Vec<String>,
}

/// The entries without those a later one with the same key replaces.
fn last_of_each(entries: Vec<Entry>, key: impl Fn(&Entry) -> Option<String>) -> Vec<Entry> {
    let mut seen = BTreeSet::new();
    let mut kept: Vec<Entry> = entries
        .into_iter()
        .rev()
        .filter(|entry| key(entry).is_none_or(|key| seen.insert(key)))
        .collect();
    kept.reverse();
    kept
}

/// Species names of one side of a reaction, without their coefficients.
fn terms(side: &str) -> Vec<String> {
    side.split_whitespace()
        .filter(|token| *token != "+")
        .filter_map(|token| {
            let bare = token.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
            (!bare.is_empty()).then(|| bare.to_string())
        })
        .collect()
}

/// (masters as (element, line), species, solids) of a dataset.
fn read(database: &[u8]) -> (Vec<(String, String)>, Vec<Entry>, Vec<Entry>) {
    let text = String::from_utf8_lossy(database);
    let (mut masters, mut species, mut solids) = (Vec::new(), Vec::new(), Vec::new());
    let mut section = "";
    let mut name: Option<String> = None;
    for raw in text.lines() {
        let line = raw.split('#').next().unwrap_or("").trim_end();
        let word = line.trim();
        if word.is_empty() {
            continue;
        }
        if word.len() > 3
            && word.chars().all(|c| c.is_ascii_uppercase() || c == '_')
            && !line.starts_with(char::is_whitespace)
        {
            section = match word {
                "SOLUTION_MASTER_SPECIES" => "masters",
                "SOLUTION_SPECIES" => "species",
                "PHASES" => "solids",
                _ => "",
            };
            name = None;
            continue;
        }
        let entries = match section {
            "masters" => {
                if let Some(element) = word.split_whitespace().next() {
                    masters.push((element.to_string(), word.to_string()));
                }
                continue;
            }
            "species" => &mut species,
            "solids" => &mut solids,
            _ => continue,
        };
        if word.contains(" = ") {
            entries.push(Entry {
                name: name.take(),
                equation: word.to_string(),
                options: Vec::new(),
            });
        } else if section == "solids" && !line.starts_with(char::is_whitespace) {
            name = word.split_whitespace().next().map(str::to_string);
        } else if let Some(last) = entries.last_mut() {
            last.options.push(word.to_string());
        }
    }
    // The engine uses the last definition of a species or solid: a file that
    // corrects a constant comes after the one it corrects.
    let made = |entry: &Entry| sides(&entry.equation).1.into_iter().next();
    let named = |entry: &Entry| entry.name.as_ref().map(|name| name.to_lowercase());
    (
        masters,
        last_of_each(species, made),
        last_of_each(solids, named),
    )
}

fn sides(equation: &str) -> (Vec<String>, Vec<String>) {
    let (left, right) = equation.split_once(" = ").unwrap_or((equation, ""));
    (terms(left), terms(right))
}

/// The ion each species is made of by adding or taking protons and water:
/// `CO3-2` for `HCO3-`. Hydroxide stands for water itself.
fn roots(species: &[Entry]) -> BTreeMap<String, String> {
    let mut roots: BTreeMap<String, String> = [("H2O", "OH-"), ("OH-", "OH-")]
        .map(|(a, b)| (a.into(), b.into()))
        .into();
    for entry in species {
        let (from, to) = sides(&entry.equation);
        let Some(made) = to.first() else { continue };
        let mut others = from
            .iter()
            .filter(|term| !matches!(term.as_str(), "H+" | "H2O" | "OH-"));
        if let (Some(one), None) = (others.next(), others.next()) {
            let root = roots.get(one).cloned().unwrap_or_else(|| one.clone());
            roots.entry(made.clone()).or_insert(root);
        }
    }
    roots
}

/// Pairs of a cation and the root of an anion the dataset already describes,
/// by an interaction coefficient or a complex of its own.
fn described(database: &[u8], species: &[Entry]) -> BTreeSet<(String, String)> {
    let roots = roots(species);
    let root = |ion: &str| roots.get(ion).cloned().unwrap_or_else(|| ion.to_string());
    let mut found: BTreeSet<(String, String)> = crate::charge_analogs::measured_pairs(database)
        .into_iter()
        .map(|(one, other)| {
            let (cation, anion) = if charge(&one) > 0 {
                (one, other)
            } else {
                (other, one)
            };
            (cation, root(&anion))
        })
        .collect();
    for entry in species {
        let (from, _) = sides(&entry.equation);
        for metal in from.iter().filter(|term| charge(term) > 0 && *term != "H+") {
            for ligand in from.iter().filter(|term| *term != metal && *term != "H+") {
                // `B(OH)3 + H2O` binds the borate, not a hydroxide.
                if ligand != "H2O" || from.len() == 2 {
                    found.insert((metal.clone(), root(ligand)));
                }
            }
        }
    }
    found
}

/// What `donor` says of `metals`, as far as `brine` can hold it and does not
/// have it already: of a metal and a partner it describes in its own way,
/// nothing is added, or their binding would count twice.
fn taken_from(
    donor: &[u8],
    brine: &[u8],
    metals: &[(&str, &str)],
    described: &BTreeSet<(String, String)>,
    left_out: &mut BTreeSet<(String, String)>,
) -> Vec<u8> {
    let (brine_masters, brine_species, brine_solids) = read(brine);
    let (masters, species, solids) = read(donor);
    let mut known: BTreeSet<String> = ["H2O", "H+"].map(str::to_string).into();
    for entry in &brine_species {
        known.extend(sides(&entry.equation).1.into_iter().take(1));
    }
    // Datasets define the electron like an ion. With it copper(II) would turn
    // into copper(I) chloride and acid with nothing there to reduce it.
    known.remove("e-");
    let roots = roots(&brine_species);
    // The partners of a metal in a reaction, by their roots.
    let partners = |from: &[String], to: &[String]| -> Vec<(String, String)> {
        let metal_ions = metals.iter().map(|(_, ion)| *ion);
        let present: Vec<&str> = metal_ions
            .filter(|ion| from.iter().chain(to).any(|term| term == ion))
            .collect();
        let others: Vec<&String> = from
            .iter()
            .chain(to)
            .filter(|term| roots.contains_key(*term) && *term != "H+" && *term != "H2O")
            .filter(|term| !present.contains(&term.as_str()))
            .collect();
        let mut found = Vec::new();
        for ion in present {
            for term in &others {
                found.push((ion.to_string(), roots[*term].clone()));
            }
            if others.is_empty() {
                found.push((ion.to_string(), "OH-".to_string()));
            }
        }
        found
    };
    let named: BTreeSet<&str> = brine_solids
        .iter()
        .filter_map(|entry| entry.name.as_deref())
        .collect();
    // The same solid under another name would be offered twice.
    let formulas: BTreeSet<String> = brine_solids
        .iter()
        .filter_map(|entry| sides(&entry.equation).0.into_iter().next())
        .collect();
    let mut metal_species: BTreeSet<String> = BTreeSet::new();
    let mut out = String::from("\nSOLUTION_MASTER_SPECIES\n");
    let mut identities = String::new();
    for (element, ion) in metals {
        if brine_masters.iter().any(|(name, _)| name == element) {
            metal_species.insert(ion.to_string());
            if let Some(state) = STATES.iter().find(|state| state.starts_with(element)) {
                if !brine_masters.iter().any(|(name, _)| name == state) {
                    out.push_str(&format!("    {state} {ion} 0 {element}\n"));
                }
            }
            continue;
        }
        let Some(line) = masters.iter().find(|(name, _)| unsigned(name) == *element) else {
            continue;
        };
        if let Some((base, _)) = element.split_once('(') {
            // Defined from the state the dataset has, with electrons. The
            // reaction names the state; it is never run (`redox_isolation`).
            let couple = species.iter().find(|entry| {
                let (from, to) = sides(&entry.equation);
                to.first().is_some_and(|made| made == ion)
                    && from.iter().chain(&to[1..]).any(|term| term == "e-")
                    && from
                        .iter()
                        .chain(&to[1..])
                        .all(|term| term == "e-" || known.contains(term))
            });
            if let Some(couple) = couple {
                out.push_str(&format!("    {element} {ion} 0 {base}\n"));
                identities.push_str(&format!("{}\n", couple.equation));
                for option in &couple.options {
                    identities.push_str(&format!("    {option}\n"));
                }
                known.insert(ion.to_string());
                metal_species.insert(ion.to_string());
            }
            continue;
        }
        let weight = line.1.split_whitespace().last().expect("a formula weight");
        out.push_str(&format!("    {element} {ion} 0 {weight} {weight}\n"));
        // Metals with more than one charge are asked for by it.
        if let Some(state) = STATES.iter().find(|state| state.starts_with(element)) {
            out.push_str(&format!("    {state} {ion} 0 {element}\n"));
        }
        identities.push_str(&format!("{ion} = {ion}\n    log_k 0\n"));
        known.insert(ion.to_string());
        metal_species.insert(ion.to_string());
    }
    out.push_str("SOLUTION_SPECIES\n");
    out.push_str(&identities);
    let write = |out: &mut String, entry: &Entry| {
        if let Some(name) = &entry.name {
            out.push_str(name);
            out.push('\n');
        }
        out.push_str(&format!("    {}\n", entry.equation));
        for option in &entry.options {
            out.push_str(&format!("    {option}\n"));
        }
    };
    // A complex may be written on another one, so go on until none is added.
    let mut left: Vec<&Entry> = species.iter().collect();
    loop {
        let before = left.len();
        left.retain(|entry| {
            let (from, to) = sides(&entry.equation);
            let Some(made) = to.first() else {
                return true;
            };
            let closes = !known.contains(made)
                && !partners(&from, &[])
                    .iter()
                    .any(|pair| described.contains(pair))
                && can_be_estimated(made)
                && from.iter().any(|term| metal_species.contains(term))
                && from.iter().chain(&to[1..]).all(|term| known.contains(term));
            if closes {
                write(&mut out, entry);
                known.insert(made.clone());
                metal_species.insert(made.clone());
            }
            !closes
        });
        if left.len() == before {
            break;
        }
    }
    for entry in left {
        let (from, to) = sides(&entry.equation);
        let too_charged = to
            .first()
            .is_some_and(|made| !known.contains(made) && !can_be_estimated(made));
        if !too_charged || !from.iter().all(|term| known.contains(term)) {
            continue;
        }
        let metal = metals
            .iter()
            .find(|(_, ion)| from.iter().any(|term| term == ion));
        let ligand = brine_masters.iter().find(|(_, line)| {
            line.split_whitespace().nth(1).is_some_and(|ion| {
                charge(ion) != 0
                    && !metals.iter().any(|(_, metal)| *metal == ion)
                    && !MAJOR.contains(&ion)
                    && from.iter().any(|term| term == ion)
            })
        });
        if let (Some((metal, _)), Some((ligand, _))) = (metal, ligand) {
            left_out.insert((metal.to_string(), ligand.clone()));
        }
    }
    out.push_str("PHASES\n");
    for entry in &solids {
        let (from, to) = sides(&entry.equation);
        let name = entry.name.as_deref().unwrap_or("");
        let closes = !name.is_empty()
            && !name.ends_with("(g)")
            && !named.contains(name)
            && from
                .first()
                .is_none_or(|formula| !formulas.contains(formula))
            // Clays written `(HNaK)0.09…` cannot be counted by their states.
            && from
                .first()
                .is_none_or(|formula| crate::redox_isolation::composition(formula).is_some())
            && to.iter().any(|term| metal_species.contains(term))
            && !partners(&[], &to)
                .iter()
                .all(|pair| described.contains(pair))
            && from
                .iter()
                .skip(1)
                .chain(&to)
                .all(|term| known.contains(term));
        if closes {
            write(&mut out, entry);
        }
    }
    out.into_bytes()
}

/// `brine` with the metals of the two datasets for dilute water.
pub fn append_to(brine: &[u8], wateq4f: &[u8], minteq: &[u8]) -> Vec<u8> {
    let mut out = brine.to_vec();
    let mut left_out = BTreeSet::new();
    let described = described(brine, &read(brine).1);
    let metals = [METALS, OWN, OTHER_STATES].concat();
    for donor in [wateq4f, minteq] {
        let block = taken_from(donor, &out, &metals, &described, &mut left_out);
        out = crate::complexation::insert_before_end(&out, &[&block]);
    }
    let _ = LEFT_OUT.set(left_out);
    let (masters, ..) = read(&out);
    for (element, _) in METALS.iter().chain(OTHER_STATES) {
        assert!(
            masters.iter().any(|(name, _)| name == element),
            "no dataset for dilute water has {element}"
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_metal_brings_what_closes_and_nothing_else() {
        let brine = b"SOLUTION_MASTER_SPECIES\nCl Cl- 0 35 35\nSOLUTION_SPECIES\ne- = e-\n log_k 0\nCl- = Cl-\n log_k 0\nH2O = OH- + H+\n log_k -14\nEND\n";
        let donor = b"SOLUTION_MASTER_SPECIES\nCu Cu+2 0 63.5 63.5\nSOLUTION_SPECIES\nCu+2 + 2 Cl- = CuCl2\n log_k 1 # why\nCuCl2 + Cl- = CuCl3-\n log_k 2\nCu+2 + HS- = CuHS+\n log_k 9\nCu+2 + e- = Cu+\n log_k 2.7\nCu+ + 2 Cl- = CuCl2-\n log_k 5.5\nPHASES\nCuMetal\n Cu = Cu+2 + 2 e-\n log_k -11\nTolbachite\n CuCl2 = Cu+2 + 2 Cl-\n log_k 3\nCovellite\n CuS + H+ = Cu+2 + HS-\n log_k -22\nEND\n";
        let text = String::from_utf8(taken_from(
            donor,
            brine,
            &[("Cu", "Cu+2")],
            &BTreeSet::new(),
            &mut BTreeSet::new(),
        ))
        .unwrap();
        for wanted in [
            "Cu Cu+2 0 63.5 63.5",
            "= CuCl2\n",
            "= CuCl3-\n",
            "Tolbachite",
        ] {
            assert!(text.contains(wanted), "{wanted} in {text}");
        }
        for foreign in ["HS-", "e-", "CuCl2-", "CuMetal", "Covellite", "why"] {
            assert!(!text.contains(foreign), "{foreign} in {text}");
        }
    }

    /// A metal keeps its charge in the finished dataset.
    #[test]
    fn no_metal_of_the_brines_changes_its_charge() {
        let (_, species, solids) = read(crate::databases::pitzer());
        for entry in species.iter().chain(&solids) {
            let (from, to) = sides(&entry.equation);
            let all: Vec<_> = from.iter().chain(&to).collect();
            let has_metal = METALS
                .iter()
                .any(|(_, ion)| all.iter().any(|term| *term == ion));
            assert!(
                !has_metal || all.iter().all(|term| *term != "e-"),
                "{}",
                entry.equation
            );
        }
        for reduced in ["Cu+", "CuCl3-2", "Co+3", "Sn+4"] {
            assert!(
                species
                    .iter()
                    .all(|entry| !sides(&entry.equation).1.iter().any(|t| t == reduced)),
                "{reduced}"
            );
        }
    }

    /// Every constant of a metal is the one its donor calculates with. The
    /// USBM's fourth copper ammine (11.8) beside the NBS tables' fifth halved
    /// the deep blue one.
    #[test]
    fn a_corrected_constant_is_the_one_taken() {
        let (_, species, _) = read(crate::databases::pitzer());
        let constant = |made: &str| {
            let entry = species
                .iter()
                .find(|entry| sides(&entry.equation).1.first().is_some_and(|t| t == made))
                .unwrap();
            entry
                .options
                .iter()
                .find_map(|option| option.strip_prefix("log_k"))
                .unwrap()
                .trim()
                .to_string()
        };
        assert_eq!(constant("Cu(NH3)4+2"), "12.36");
        assert_eq!(constant("Cu(NH3)5+2"), "11.76");
    }

    /// An anion of the brines has every acid it has in the dilute datasets:
    /// nitrite without nitrous acid left all acid free, pH 0.9 for 3.3.
    #[test]
    fn every_anion_of_the_brines_has_its_acids() {
        let (_, species, _) = read(crate::databases::pitzer());
        let made: BTreeSet<String> = species
            .iter()
            .flat_map(|entry| sides(&entry.equation).1)
            .collect();
        let mut missing = BTreeSet::new();
        for donor in [crate::databases::wateq4f(), crate::databases::minteq_v4()] {
            for entry in read(donor).1 {
                let (from, to) = sides(&entry.equation);
                let anion = from.iter().find(|term| charge(term) < 0);
                let (Some(anion), true, Some(acid)) =
                    (anion, from.iter().any(|t| t == "H+"), to.first())
                else {
                    continue;
                };
                let only = from.iter().all(|t| t == "H+" || t == "H2O" || t == anion);
                if only && made.contains(anion) && !made.contains(acid) {
                    missing.insert(format!("{anion}: {acid}"));
                }
            }
        }
        // Known otherwise: carbonic acid is CO2 here, the electron is no
        // anion, and fluoride follows wateq4f, which joins no two HF.
        for other in ["CO3-2: H2CO3", "e-: H2", "F-: H2F2"] {
            missing.remove(other);
        }
        assert!(missing.is_empty(), "{missing:?}");
    }

    /// What the dataset describes by its own coefficients gets no complex too.
    #[test]
    fn no_pair_is_counted_twice() {
        let (_, species, solids) = read(crate::databases::pitzer());
        let made: BTreeSet<String> = species
            .iter()
            .flat_map(|entry| sides(&entry.equation).1.into_iter().take(1))
            .collect();
        for wanted in ["CaHPO4", "Mg(Citrate)-", "Fe(Acetate)+", "FeOH+", "MnCO3"] {
            assert!(made.contains(wanted), "{wanted}");
        }
        for twice in [
            "CaCO3", "CaHCO3+", "CaSO4", "CaOH+", "MgSO4", "FeSO4", "MnCl+",
        ] {
            assert!(!made.contains(twice), "{twice}");
        }
        for wanted in ["Vivianite", "Fe(OH)2", "Rhodochrosite", "Whewellite"] {
            assert!(
                solids
                    .iter()
                    .any(|entry| entry.name.as_deref() == Some(wanted)),
                "{wanted}"
            );
        }
    }

    /// `tools/registry_solid_coverage.py` reads the solids from this file.
    /// `KERO_BLESS_COVERAGE=1` rewrites it.
    #[test]
    fn the_solids_of_the_brines_are_listed() {
        let (.., shipped) = read(include_bytes!(
            "../../../vendor/iphreeqc/database/pitzer.dat"
        ));
        let shipped: BTreeSet<_> = shipped.into_iter().filter_map(|entry| entry.name).collect();
        let mut list = String::from(
            "# Solids the brine dataset has beyond pitzer.dat, written by the test\n\
             # the_solids_of_the_brines_are_listed (brine_metals.rs). Not read at run time.\n\
             PHASES\n",
        );
        for entry in read(crate::databases::pitzer()).2 {
            let name = entry.name.unwrap_or_default();
            if !shipped.contains(&name) && !name.ends_with("(g)") {
                list.push_str(&format!("{name}\n    {}\n", entry.equation));
            }
        }
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/brine-solids-pitzer.dat"
        );
        if std::env::var_os("KERO_BLESS_COVERAGE").is_some() {
            std::fs::write(path, &list).unwrap();
        }
        let held = std::fs::read_to_string(path).unwrap_or_default();
        assert_eq!(held, list, "stale; rerun with KERO_BLESS_COVERAGE=1");
    }
}
