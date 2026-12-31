//! Label normalization, independent formula-mass/charge recomputation, and
//! InChIKey family extraction for the ChEBI adapter.

use serde::{Deserialize, Serialize};

// ---------------------------------------------------------------------------
// Label normalization
// ---------------------------------------------------------------------------

/// Strip ChEBI's presentation markup and normalize its typographic dashes.
///
/// ChEBI names carry HTML for display — `<small>D</small>-glucose`,
/// `NAD<small><sup>+</small></sup>` — and use U+2212 MINUS SIGN and U+2012
/// FIGURE DASH in charge suffixes such as `citrate(3−)`. Both would make an
/// otherwise-identical name compare unequal to anything a user types, so they
/// are folded to ASCII `-` here.
///
/// Everything else is preserved deliberately: Greek letters (`α`, `β`), arrows
/// (`(1→4)-β-D-glucan`) and umlauts in the German synonyms are part of the
/// chemistry or the language, not presentation.
#[must_use]
pub fn normalize_chebi_label(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => {}
            // U+2212 MINUS SIGN, U+2012 FIGURE DASH, U+2013 EN DASH.
            '\u{2212}' | '\u{2012}' | '\u{2013}' => out.push('-'),
            _ => out.push(ch),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------------
// Independent identity recomputation
// ---------------------------------------------------------------------------

/// Standard atomic weights (IUPAC 2021, conventional values) for the elements
/// the pinned snapshot uses.
///
/// Deliberately local and deliberately *not* ChEBI's own table: the point of
/// recomputing a mass is to disagree with the source when the source is wrong,
/// which a shared table could not do. It is scoped to the fixture's elements so
/// an entity outside that scope is reported as unrecomputable rather than
/// silently mis-massed.
const ATOMIC_WEIGHTS: &[(&str, f64)] = &[
    ("H", 1.008),
    ("C", 12.011),
    ("N", 14.007),
    ("O", 15.999),
    ("Na", 22.989_769_28),
    ("Mg", 24.305),
    ("P", 30.973_761_998),
    ("S", 32.06),
    ("Cl", 35.45),
    ("K", 39.098_3),
    ("Ca", 40.078),
];

fn atomic_weight(symbol: &str) -> Option<f64> {
    ATOMIC_WEIGHTS
        .iter()
        .find(|(element, _)| *element == symbol)
        .map(|(_, weight)| *weight)
}

/// Why a ChEBI formula could not be turned back into a mass.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "issue", rename_all = "snake_case")]
pub enum FormulaIssue {
    /// The formula contains an indeterminate repeat count, as polymers do:
    /// `(C6H10O5)n`. No finite mass follows from it.
    IndeterminateRepeat,
    /// An element outside this adapter's reviewed weight table.
    UnknownElement { symbol: String },
    /// The string is not a formula this parser accepts.
    Malformed { detail: String },
}

impl std::fmt::Display for FormulaIssue {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::IndeterminateRepeat => {
                write!(formatter, "indeterminate repeat count (polymer formula)")
            }
            Self::UnknownElement { symbol } => {
                write!(formatter, "no reviewed atomic weight for element {symbol}")
            }
            Self::Malformed { detail } => write!(formatter, "malformed formula: {detail}"),
        }
    }
}

/// Recompute an average molecular mass from a ChEBI formula.
///
/// Accepts ChEBI's flat-file dialect: dot-separated components (`Cl.Na`,
/// `CO3.Ca`), parenthesised groups with a repeat count, and an optional leading
/// component multiplier (`2H2O`).
///
/// # Errors
/// Returns the [`FormulaIssue`] describing why no finite mass follows.
pub fn recompute_formula_mass(formula: &str) -> Result<f64, FormulaIssue> {
    let mut total = 0.0;
    for component in formula.split('.') {
        if component.is_empty() {
            return Err(FormulaIssue::Malformed {
                detail: "empty component".into(),
            });
        }
        total += component_mass(component)?;
    }
    Ok(total)
}

fn component_mass(component: &str) -> Result<f64, FormulaIssue> {
    let chars: Vec<char> = component.chars().collect();
    let mut index = 0;

    // Optional leading multiplier, e.g. the `2` in `2H2O`.
    let mut multiplier = 1.0;
    let digits = take_digits(&chars, &mut index);
    if !digits.is_empty() {
        multiplier = digits.parse::<f64>().map_err(|_| FormulaIssue::Malformed {
            detail: format!("component multiplier {digits}"),
        })?;
    }

    // Parenthesised groups nest, so accumulate on a stack.
    let mut stack = vec![0.0_f64];
    while index < chars.len() {
        match chars[index] {
            '(' => {
                stack.push(0.0);
                index += 1;
            }
            ')' => {
                index += 1;
                let count = take_count(&chars, &mut index)?;
                let group = stack.pop().ok_or_else(|| FormulaIssue::Malformed {
                    detail: "unbalanced ')'".into(),
                })?;
                let outer = stack.last_mut().ok_or_else(|| FormulaIssue::Malformed {
                    detail: "unbalanced ')'".into(),
                })?;
                *outer += group * count;
            }
            ch if ch.is_ascii_uppercase() => {
                let mut symbol = String::from(ch);
                index += 1;
                if index < chars.len() && chars[index].is_ascii_lowercase() {
                    symbol.push(chars[index]);
                    index += 1;
                }
                let weight =
                    atomic_weight(&symbol).ok_or(FormulaIssue::UnknownElement { symbol })?;
                let count = take_count(&chars, &mut index)?;
                *stack.last_mut().expect("stack always has a frame") += weight * count;
            }
            other => {
                return Err(FormulaIssue::Malformed {
                    detail: format!("unexpected character {other:?}"),
                })
            }
        }
    }

    if stack.len() != 1 {
        return Err(FormulaIssue::Malformed {
            detail: "unclosed '('".into(),
        });
    }
    Ok(stack[0] * multiplier)
}

fn take_digits(chars: &[char], index: &mut usize) -> String {
    let start = *index;
    while *index < chars.len() && chars[*index].is_ascii_digit() {
        *index += 1;
    }
    chars[start..*index].iter().collect()
}

/// A subscript: an integer, an absent one meaning 1, or `n` — the polymer
/// marker that makes the whole formula indeterminate.
fn take_count(chars: &[char], index: &mut usize) -> Result<f64, FormulaIssue> {
    if *index < chars.len() && chars[*index] == 'n' {
        return Err(FormulaIssue::IndeterminateRepeat);
    }
    let digits = take_digits(chars, index);
    if digits.is_empty() {
        return Ok(1.0);
    }
    digits.parse::<f64>().map_err(|_| FormulaIssue::Malformed {
        detail: format!("subscript {digits}"),
    })
}

/// Net charge implied by a Standard InChI's `/q` and `/p` layers.
///
/// `/q` is the per-component formal charge and `/p` the proton
/// added/removed count; both are `;`-separated across the components of a
/// multi-component InChI and may carry a `count*value` multiplier. Sodium
/// chloride, `InChI=1S/ClH.Na/h1H;/q;+1/p-1`, nets to zero only when both
/// layers are read — which is exactly why this is an independent check on
/// ChEBI's stated charge rather than a restatement of it.
#[must_use]
pub fn inchi_charge(inchi: &str) -> Option<i64> {
    let mut total = 0;
    let mut seen = false;
    for prefix in ["/q", "/p"] {
        let Some(start) = inchi.find(prefix) else {
            continue;
        };
        let rest = &inchi[start + prefix.len()..];
        let layer = rest.split('/').next().unwrap_or("");
        seen = true;
        for part in layer.split(';') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (repeat, value) = match part.split_once('*') {
                Some((count, value)) => (count.parse::<i64>().ok()?, value),
                None => (1, part),
            };
            total += repeat * value.parse::<i64>().ok()?;
        }
    }
    seen.then_some(total)
}

// ---------------------------------------------------------------------------
// Protonation / tautomer families — reported, never merged
// ---------------------------------------------------------------------------

/// The InChIKey prefix shared by every protonation and tautomer state of one
/// structure: the 14-character skeleton block *and* the 10-character
/// stereo/isotope block.
///
/// Using the skeleton block alone would be wrong, and the pinned fixture proves
/// it: maltose and lactose share `GUBGYTABKSRVRQ` but differ in the second
/// block because they are diastereomers, not protonation states of one
/// another. So do cellulose and amylose. Requiring both blocks separates the
/// 14 genuine families from those two look-alikes.
#[must_use]
pub fn inchikey_family(key: &str) -> Option<&str> {
    let bytes = key.as_bytes();
    if bytes.len() != 27 || bytes[14] != b'-' || bytes[25] != b'-' {
        return None;
    }
    Some(&key[..25])
}
