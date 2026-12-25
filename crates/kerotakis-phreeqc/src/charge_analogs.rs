//! Interaction coefficients for ions that have none of their own.
//!
//! With none, an ion in the brine dataset keeps only the electrostatic term,
//! which grows with the square of its charge and goes on falling where a
//! measured activity coefficient turns round. At 2 mol/kg that made
//! `AgCl4-3` a few thousand times too stable, and hydrochloric acid left
//! silver in solution. Ions of the same charge are much alike, so such an ion
//! takes the median coefficients of the salts of its charge type.
//!
//! The medians are of the salts in P. M. May, D. Rowland, G. Hefter and
//! E. Königsberger, J. Chem. Eng. Data 2011, 56, 5066, as tabulated in the
//! pyEQL property database (the paper itself was not read), and are computed
//! by `tools/pitzer_charge_analogs.py`. Each salt predicted from the others
//! misses its own log of the mean activity coefficient at 1 mol/kg by 0.06
//! (1:2), 0.09 (2:1) and 0.08 (3:1) in the median; with no coefficients the
//! misses are 0.17, 0.56 and 1.04. Two salts only stand behind 1:3.

use std::collections::BTreeSet;

/// Charge of the cation and of the anion, then B0, B1 and C0.
const MEDIANS: &[(i32, i32, [f64; 3])] = &[
    (1, 1, [0.0531, 0.2288, -0.001]),
    (1, 2, [0.0631, 1.147, 0.0002]),
    (1, 3, [0.2406, 5.4355, -0.068]),
    (2, 1, [0.3367, 1.6725, -0.0073]),
    (3, 1, [0.5904, 5.098, -0.0203]),
];

/// What a strong solution is made of.
pub(crate) const MAJOR: &[&str] = &[
    "H+", "Li+", "Na+", "K+", "NH4+", "Mg+2", "Ca+2", "Sr+2", "Ba+2", "Cl-", "Br-", "I-", "NO3-",
    "OH-", "HCO3-", "CO3-2", "SO4-2",
];

/// The largest charge the medians are trusted for beside other ions. Two salts
/// stand behind 1:3, and what an ion of charge three does among ions of its
/// own sign was not measured: silver chloride came out a hundred times too
/// soluble in hydrochloric acid, as `AgCl4-3`.
pub const LARGEST_CHARGE: i32 = 2;

/// The charge a species name ends in.
pub fn charge(name: &str) -> i32 {
    let Some(at) = name.rfind(['+', '-']) else {
        return 0;
    };
    let size = match &name[at + 1..] {
        "" => 1,
        digits => digits.parse().unwrap_or(0),
    };
    if name[at..].starts_with('+') {
        size
    } else {
        -size
    }
}

/// Whether measured salts say something of an ion of this charge: cations up
/// to three (the chlorides of aluminium, iron and chromium among them), anions
/// up to [`LARGEST_CHARGE`].
pub(crate) fn can_be_estimated(name: &str) -> bool {
    (-LARGEST_CHARGE..=3).contains(&charge(name))
}

/// Every line of the dataset with content, under its section's name.
fn lines(database: &[u8]) -> Vec<(&'static str, String)> {
    let text = String::from_utf8_lossy(database);
    let mut found = Vec::new();
    let mut section = "";
    for raw in text.lines() {
        let word = raw.split('#').next().unwrap_or("").trim();
        if word.is_empty() {
            continue;
        }
        if word.len() > 3 && word.chars().all(|c| c.is_ascii_uppercase() || c == '_') {
            section = match word {
                "SOLUTION_SPECIES" => "species",
                "PITZER" => "pitzer",
                _ => "",
            };
        } else {
            found.push((section, word.to_string()));
        }
    }
    found
}

/// The pairs of ions with a second virial coefficient.
pub(crate) fn measured_pairs(database: &[u8]) -> BTreeSet<(String, String)> {
    let mut found = BTreeSet::new();
    let mut second_virial = false;
    for (section, line) in lines(database) {
        if section != "pitzer" {
            second_virial = false;
        } else if line.starts_with('-') {
            second_virial = line.eq_ignore_ascii_case("-B0");
        } else if second_virial {
            let mut words = line.split_whitespace().map(str::to_string);
            found.extend(words.next().zip(words.next()));
        }
    }
    found
}

/// Every ion the dataset defines.
fn defined_ions(database: &[u8]) -> BTreeSet<String> {
    lines(database)
        .into_iter()
        .filter(|(section, _)| *section == "species")
        .filter_map(|(_, line)| {
            let (_, made) = line.split_once(" = ")?;
            let name = made
                .split_whitespace()
                .next()?
                .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.');
            (name != "e-" && charge(name) != 0).then(|| name.to_string())
        })
        .collect()
}

/// An ion of charge three or four has no type to take a median of, and
/// electrostatics alone is worst for it. Measured with one alkali metal, it
/// takes that value with the others too: potassium's for sodium.
fn own_values(
    brine: &[u8],
    pairs: &BTreeSet<(String, String)>,
    defined: &BTreeSet<String>,
) -> [String; 3] {
    const ALKALIS: [&str; 4] = ["K+", "Na+", "NH4+", "Li+"];
    let mut tables = [const { String::new() }; 3];
    for ion in defined.iter().filter(|ion| charge(ion) < -LARGEST_CHARGE) {
        let has = |cation: &str| pairs.contains(&(cation.to_string(), ion.clone()));
        let Some(known) = ALKALIS.iter().find(|cation| has(cation)) else {
            continue;
        };
        for (table, name) in tables.iter_mut().zip(["-B0", "-B1", "-C0"]) {
            let Some(value) = coefficient(brine, name, known, ion) else {
                continue;
            };
            for other in ALKALIS.iter().filter(|cation| !has(cation)) {
                table.push_str(&format!("  {other} {ion} {value}\n"));
            }
        }
    }
    tables
}

/// The value at 25 C of a pair, as the dataset writes it.
fn coefficient(database: &[u8], table: &str, cation: &str, anion: &str) -> Option<String> {
    let mut here = false;
    let mut found = None;
    for (section, line) in lines(database) {
        if section != "pitzer" {
            here = false;
        } else if line.starts_with('-') {
            here = line.eq_ignore_ascii_case(table);
        } else if here {
            let words: Vec<&str> = line.split_whitespace().collect();
            if words.len() > 2 && words[0] == cation && words[1] == anion {
                found = Some(words[2].to_string());
            }
        }
    }
    found
}

/// Give every ion without coefficients those of its charge type.
pub fn append_to(brine: &[u8]) -> Vec<u8> {
    let pairs = measured_pairs(brine);
    let measured: BTreeSet<String> = pairs
        .iter()
        .cloned()
        .flat_map(|(one, other)| [one, other])
        .collect();
    let defined = defined_ions(brine);
    let mut tables = own_values(brine, &pairs, &defined);
    for ion in defined.difference(&measured) {
        let own = charge(ion);
        for other in MAJOR.iter().filter(|other| charge(other) * own < 0) {
            let (cation, anion) = if own > 0 {
                (own, -charge(other))
            } else {
                (charge(other), -own)
            };
            let Some((.., values)) = MEDIANS.iter().find(|(c, a, _)| (*c, *a) == (cation, anion))
            else {
                continue;
            };
            for (table, value) in tables.iter_mut().zip(values) {
                table.push_str(&format!("  {ion} {other} {value}\n"));
            }
        }
    }
    let [b0, b1, c0] = tables;
    let block = format!("PITZER\n-B0\n{b0}-B1\n{b1}-C0\n{c0}");
    crate::complexation::insert_before_end(brine, &[block.as_bytes()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charges_are_read_from_names() {
        for (name, z) in [
            ("Ag+", 1),
            ("Cu(OH)4-2", -2),
            ("AgCl4-3", -3),
            ("H(Sulfite)-", -1),
            ("CuCl2", 0),
        ] {
            assert_eq!(charge(name), z, "{name}");
        }
    }

    /// Only an ion with nothing of its own is given anything.
    #[test]
    fn measured_ions_keep_their_own_coefficients() {
        let brine = crate::databases::pitzer();
        let text = String::from_utf8_lossy(brine);
        assert!(!text.contains("AgCl4-3"));
        assert!(text.contains("Cu(CO3)2-2 Na+ 0.0631"));
        assert!(text.contains("Sulfite-2 K+ 0.0631"));
        assert!(
            text.contains("Na+ Ferrocyanide-4 0.6452"),
            "potassium's value"
        );
        assert!(!text.contains("K+ Ferrocyanide-4 8.844\n  K+ Ferrocyanide-4"));
        for own in ["\n  SO4-2 ", "\n  HPO4-2 ", "\n  I- ", "\n  Citrate-3 "] {
            let given = text
                .lines()
                .filter(|line| format!("\n{line}").starts_with(own))
                .any(|line| line.ends_with(" 0.0631") || line.ends_with(" 0.2406"));
            assert!(!given, "{own}");
        }
    }
}
