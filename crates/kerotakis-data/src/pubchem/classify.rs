//! SMILES component parsing, structure classification, and synonym classification.

use super::*;

// ---------------------------------------------------------------------------
// Structure classification
// ---------------------------------------------------------------------------

/// One dot-separated component of a PubChem SMILES, with the formal charge
/// read off its bracket atoms.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmilesComponent {
    pub smiles: String,
    pub charge: i64,
}

impl SmilesComponent {
    /// PubChem writes water as a bare `O` (and heavy water with explicit
    /// isotope labels, which is a different component and stays one).
    pub fn is_water(&self) -> bool {
        self.charge == 0 && matches!(self.smiles.as_str(), "O" | "[OH2]" | "[H]O[H]")
    }
}

/// What a record's structure actually is, as opposed to what its name
/// suggests. A [`StructureClass::Mixture`] is the case BRD-010 must report
/// rather than quietly import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "structure", rename_all = "snake_case")]
pub enum StructureClass {
    /// One neutral component.
    Single,
    /// One component carrying a net charge — an ion, not a substance.
    Ion { charge: i64 },
    /// Several components, all charged, summing to neutral.
    Salt { components: usize },
    /// A salt or molecule written with explicit waters of crystallization.
    Hydrate { waters: usize, components: usize },
    /// Several neutral components: an alloy, a mixed acid, a formulation.
    /// PubChem answering a *name* with one of these is the hazard the
    /// acceptance calls out.
    Mixture { components: usize },
    /// The SMILES did not split cleanly. Never guessed at.
    Unparsed { detail: String },
}

/// Split a SMILES on its top-level `.` separators and read each component's
/// formal charge.
///
/// This is a lexer, not a chemistry parser: it tracks bracket and parenthesis
/// depth so a `.` inside `[...]` or `(...)` is not a separator, and reads the
/// `+`/`-` charge suffix of each bracket atom. It never infers bonds, valence
/// or aromaticity, and it never repairs input.
pub fn smiles_components(smiles: &str) -> Result<Vec<SmilesComponent>, String> {
    let trimmed = smiles.trim();
    if trimmed.is_empty() {
        return Err("empty SMILES".to_owned());
    }
    let mut components = Vec::new();
    let mut current = String::new();
    let mut charge = 0i64;
    let mut brackets = 0i32;
    let mut parens = 0i32;
    let mut characters = trimmed.chars().peekable();

    while let Some(character) = characters.next() {
        match character {
            '[' => {
                brackets += 1;
                current.push(character);
            }
            ']' => {
                brackets -= 1;
                if brackets < 0 {
                    return Err(format!("unbalanced ']' in {smiles:?}"));
                }
                current.push(character);
            }
            '(' => {
                parens += 1;
                current.push(character);
            }
            ')' => {
                parens -= 1;
                if parens < 0 {
                    return Err(format!("unbalanced ')' in {smiles:?}"));
                }
                current.push(character);
            }
            '+' | '-' if brackets > 0 => {
                current.push(character);
                let sign = if character == '+' { 1 } else { -1 };
                // `[Cu+2]` and the older `[Cu++]` both occur upstream.
                let mut magnitude = 0i64;
                while let Some(digit) = characters.peek().and_then(|c| c.to_digit(10)) {
                    magnitude = magnitude
                        .saturating_mul(10)
                        .saturating_add(i64::from(digit));
                    current.push(characters.next().expect("peeked"));
                }
                if magnitude == 0 {
                    magnitude = 1;
                    while characters.peek() == Some(&character) {
                        magnitude += 1;
                        current.push(characters.next().expect("peeked"));
                    }
                }
                charge = charge.saturating_add(sign * magnitude);
            }
            '.' if brackets == 0 && parens == 0 => {
                if current.is_empty() {
                    return Err(format!("empty component in {smiles:?}"));
                }
                components.push(SmilesComponent {
                    smiles: std::mem::take(&mut current),
                    charge,
                });
                charge = 0;
            }
            other => current.push(other),
        }
    }

    if brackets != 0 || parens != 0 {
        return Err(format!("unbalanced brackets in {smiles:?}"));
    }
    if current.is_empty() {
        return Err(format!("trailing separator in {smiles:?}"));
    }
    components.push(SmilesComponent {
        smiles: current,
        charge,
    });
    Ok(components)
}

/// Classify a record's structure from its SMILES.
pub fn classify_smiles(smiles: &str) -> StructureClass {
    let components = match smiles_components(smiles) {
        Ok(components) => components,
        Err(detail) => return StructureClass::Unparsed { detail },
    };
    let total: i64 = components.iter().map(|component| component.charge).sum();
    let waters = components
        .iter()
        .filter(|component| component.is_water())
        .count();
    let solutes: Vec<&SmilesComponent> = components
        .iter()
        .filter(|component| !component.is_water())
        .collect();

    if components.len() == 1 {
        return if total == 0 {
            StructureClass::Single
        } else {
            StructureClass::Ion { charge: total }
        };
    }
    if total != 0 {
        return StructureClass::Ion { charge: total };
    }
    let all_solutes_charged =
        !solutes.is_empty() && solutes.iter().all(|component| component.charge != 0);
    if waters > 0 && (all_solutes_charged || solutes.len() == 1) {
        return StructureClass::Hydrate {
            waters,
            components: components.len(),
        };
    }
    if waters == 0 && all_solutes_charged {
        return StructureClass::Salt {
            components: components.len(),
        };
    }
    StructureClass::Mixture {
        components: components.len(),
    }
}

// ---------------------------------------------------------------------------
// Synonyms
// ---------------------------------------------------------------------------

/// How one entry of PubChem's depositor-supplied synonym list reads.
///
/// Every variant is refused for promotion — the list is depositor material as
/// a whole. The classification exists so the refusal report distinguishes "a
/// proprietary registry number" from "somebody's product name", which is what
/// a reviewer needs in order to decide whether a *different* name source is
/// worth acquiring.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "synonym_class", rename_all = "snake_case")]
pub enum SynonymClass {
    /// A CAS Registry Number whose check digit validates. Proprietary.
    CasRegistryNumber,
    /// An identifier from some other registry, or a structure string.
    RegistryIdentifier { scheme: String },
    /// A name a depositor supplied. Could be a common name, could be a trade
    /// name; telling them apart by shape would be a guess, so the adapter
    /// does not try and promotes neither.
    DepositorSuppliedName,
}

/// Whether a CAS-shaped string is really a CAS Registry Number.
///
/// The last digit is a check digit: the sum of each preceding digit times its
/// position from the right, modulo 10.
pub(super) fn cas_check_digit_valid(text: &str) -> bool {
    let mut parts = text.split('-');
    let (Some(first), Some(second), Some(third), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    if !(2..=7).contains(&first.len()) || second.len() != 2 || third.len() != 1 {
        return false;
    }
    let all_digits = first
        .chars()
        .chain(second.chars())
        .chain(third.chars())
        .all(|character| character.is_ascii_digit());
    if !all_digits {
        return false;
    }
    if first.starts_with('0') {
        return false;
    }
    let digits: Vec<u32> = first
        .chars()
        .chain(second.chars())
        .filter_map(|c| c.to_digit(10))
        .collect();
    let Some(check) = third.chars().next().and_then(|c| c.to_digit(10)) else {
        return false;
    };
    let sum: u32 = digits
        .iter()
        .rev()
        .enumerate()
        .map(|(index, digit)| (u32::try_from(index).unwrap_or(u32::MAX).saturating_add(1)) * digit)
        .sum();
    sum % 10 == check
}

/// Registry prefixes that mark a synonym as somebody's identifier rather than
/// a name. This list only has to be good enough to make the *rejected* list
/// readable — nothing here is on a promotion path, so a miss costs report
/// quality and never data.
pub(super) const REGISTRY_PREFIXES: &[&str] = &[
    "CHEBI:",
    "CHEMBL",
    "SCHEMBL",
    "DTXSID",
    "DTXCID",
    "UNII",
    "MFCD",
    "EINECS",
    "NSC",
    "HSDB",
    "AKOS",
    "CCRIS",
    "BRN ",
    "EC ",
    "UN ",
    "CAS-",
    "NCGC",
    "ZINC",
    "BDBM",
    "FT-",
    "CS-",
    "DB-",
    "AI3-",
    "WLN:",
    "EPA PESTICIDE",
];

pub(super) fn registry_scheme(text: &str) -> Option<String> {
    let upper = text.to_ascii_uppercase();
    // Structure strings are identifiers, not names.
    if upper.starts_with("INCHI=") {
        return Some("inchi".to_owned());
    }
    if is_inchikey(text) {
        return Some("inchikey".to_owned());
    }
    // A Wikidata QID, but not every word beginning in Q.
    if let Some(digits) = upper.strip_prefix('Q') {
        if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
            return Some("wikidata".to_owned());
        }
    }
    if let Some(prefix) = REGISTRY_PREFIXES
        .iter()
        .find(|prefix| upper.starts_with(**prefix))
    {
        return Some(
            prefix
                .trim_end_matches([':', ' ', '-'])
                .to_ascii_lowercase(),
        );
    }
    // A bare EC number, `231-598-3`.
    let segments: Vec<&str> = text.split('-').collect();
    if segments.len() == 3
        && segments[0].len() == 3
        && segments[1].len() == 3
        && segments[2].len() == 1
        && segments
            .iter()
            .all(|segment| segment.chars().all(|c| c.is_ascii_digit()))
    {
        return Some("ec-number".to_owned());
    }
    None
}

pub(super) fn is_inchikey(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 27
        && bytes[14] == b'-'
        && bytes[25] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 14 || index == 25 || byte.is_ascii_uppercase())
}

/// Read one depositor-supplied synonym.
pub fn classify_synonym(synonym: &str) -> SynonymClass {
    let text = synonym.trim();
    if cas_check_digit_valid(text) {
        return SynonymClass::CasRegistryNumber;
    }
    if let Some(scheme) = registry_scheme(text) {
        return SynonymClass::RegistryIdentifier { scheme };
    }
    SynonymClass::DepositorSuppliedName
}
