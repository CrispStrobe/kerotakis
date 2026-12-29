//! Translation-fit diagnostics, prediction-range checks, and codex audit summaries.

use super::*;

/// Write `value` at `<path>_<code>`, following the path through tables and
/// arrays. Numeric segments index arrays.
/// Why a translation did not fit its catalogue.
#[derive(Debug)]
pub enum Unfit {
    /// No entry with that id in this file. Expected, not a fault, when one
    /// sidecar covers a whole directory: the entry is in a sibling file.
    NoSuchEntry,
    /// The entry is here but the field it names is not. Always a fault —
    /// the English moved and this translation was left behind, which
    /// renders confidently and wrongly.
    NoSuchField(String),
}

impl std::fmt::Display for Unfit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unfit::NoSuchEntry => write!(f, "no entry with that id"),
            Unfit::NoSuchField(m) => write!(f, "{m}"),
        }
    }
}

pub(super) fn inject(
    doc: &mut toml::Value,
    path: &str,
    code: &str,
    value: toml::Value,
) -> Result<(), Unfit> {
    let parts: Vec<&str> = path.split('.').collect();
    let (last, rest) = parts
        .split_last()
        .ok_or_else(|| Unfit::NoSuchField(format!("empty path {path:?}")))?;

    // The first segment is an entry id, not a key: find the reaction or
    // model it names.
    let mut node =
        find_entry(doc, rest.first().copied().unwrap_or(last)).ok_or(Unfit::NoSuchEntry)?;

    for seg in rest.iter().skip(1) {
        // Reborrowing in place rather than reassigning: `node = node.get_mut()`
        // keeps the previous borrow alive for the whole loop.
        node = match node {
            toml::Value::Table(t) => t
                .get_mut(seg.to_string().as_str())
                .ok_or_else(|| Unfit::NoSuchField(format!("{path}: no field {seg:?}")))?,
            toml::Value::Array(a) => {
                let i: usize = seg
                    .parse()
                    .map_err(|_| Unfit::NoSuchField(format!("{path}: {seg:?} is not an index")))?;
                a.get_mut(i).ok_or_else(|| {
                    Unfit::NoSuchField(format!("{path}: index {i} is past the end"))
                })?
            }
            _ => {
                return Err(Unfit::NoSuchField(format!(
                    "{path}: {seg:?} is not a table or array"
                )))
            }
        };
    }

    let table = node.as_table_mut().ok_or_else(|| {
        Unfit::NoSuchField(format!("{path}: the parent of {last:?} is not a table"))
    })?;
    if !table.contains_key(*last) {
        return Err(Unfit::NoSuchField(format!(
            "{path}: there is no {last:?} to translate"
        )));
    }
    table.insert(format!("{last}_{code}"), value);
    Ok(())
}

/// The reaction or model with this id.
pub(super) fn find_entry<'a>(doc: &'a mut toml::Value, id: &str) -> Option<&'a mut toml::Value> {
    let table = doc.as_table_mut()?;
    // Which section holds it is decided by an IMMUTABLE pass first, so the
    // mutable borrow below is taken exactly once. Looping with `get_mut`
    // keeps every iteration's borrow alive, because the value returned
    // from inside the loop escapes it.
    let section = ["reaction", "model"].into_iter().find(|s| {
        table.get(*s).and_then(|v| v.as_array()).is_some_and(|a| {
            a.iter()
                .any(|e| e.get("id").and_then(|v| v.as_str()) == Some(id))
        })
    })?;
    table
        .get_mut(section)?
        .as_array_mut()?
        .iter_mut()
        .find(|e| e.get("id").and_then(|v| v.as_str()) == Some(id))
}

/// What one particular wrong answer tells you about the learner.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnosis {
    /// Index into `Prediction::options`.
    pub option: usize,
    /// The idea that leads here, stated as the learner would hold it.
    pub reveals: String,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reveals_de: Option<String>,
    /// What to do next: the experiment, comparison or question that puts
    /// pressure on exactly this idea. A diagnosis without a next move is
    /// a label, not teaching.
    #[serde(default)]
    pub next: Option<String>,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_de: Option<String>,
    /// Where the misconception is documented, if it is. Left absent rather
    /// than invented.
    #[serde(default)]
    pub source: Option<String>,
    /// Translations into languages no field here names.
    ///
    /// `summary_de` is a field; `summary_fr` is not, and without somewhere
    /// to land it would be parsed and then silently discarded. Adding a
    /// language is meant to be a data change — one sidecar file — so the
    /// types must not have to learn its name first.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    pub other_locales: std::collections::BTreeMap<String, toml::Value>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Range {
    pub min: f64,
    pub max: f64,
}

impl Range {
    pub fn contains(&self, v: f64) -> bool {
        v >= self.min && v <= self.max
    }
}

/// Split an `equation` string into the clauses that might be equations.
///
/// The field carries more than equations in practice: annotations after a
/// spaced middot, a parenthesised aside, a ΔH, or two reactions separated
/// by a semicolon. Splitting is deliberately conservative — anything that
/// does not come out as a chemical equation is reported as unverified
/// rather than silently passed.
pub fn equation_clauses(equation: &str) -> Vec<String> {
    const ARROWS: [&str; 8] = ["⇌", "⟶", "→", "->", "<=>", "=>", "⇄", "↔"];
    let mut out = Vec::new();
    for part in equation.split(';') {
        // A spaced middot introduces prose; a flush one is a hydrate.
        let mut head = part.split("  ·  ").next().unwrap_or(part);
        head = head.split(" · ").next().unwrap_or(head);
        head = match head.find("   Δ") {
            Some(i) => &head[..i],
            None => head,
        };
        let mut clause = head.trim().to_string();
        // Trailing asides: "(saturated at ≈6.1 mol/kgw)", "(K_sp ≈ …)".
        // A parenthetical containing a space is prose; state labels like
        // "(aq)" never do, and are handled by the formula parser. This runs
        // *before* the comma split below, because an aside may itself
        // contain a comma — "(open to the atmosphere, log pCO₂ = −3.408)"
        // was being cut in half and taking a real equation with it.
        while clause.ends_with(')') {
            let Some(open) = clause.rfind('(') else { break };
            if !clause[open..].contains(' ') {
                break;
            }
            clause = clause[..open].trim_end().to_string();
        }
        // A comma never appears inside a formula, so what follows one is
        // prose: "AgCl ⇌ Ag⁺ + Cl⁻, suppressed by added Cl⁻".
        clause = clause
            .split(", ")
            .next()
            .unwrap_or(&clause)
            .trim()
            .to_string();
        if clause.is_empty() {
            continue;
        }
        // A chain of equilibria — "H₃PO₄ ⇌ H⁺ + H₂PO₄⁻ ⇌ 2 H⁺ + HPO₄²⁻" —
        // is several equations sharing their intermediate terms. Check each
        // consecutive pair rather than reading the first arrow and treating
        // the rest of the chain as one enormous right-hand side.
        let mut segments: Vec<String> = vec![clause.clone()];
        for arrow in ARROWS {
            if clause.contains(arrow) {
                segments = clause.split(arrow).map(|s| s.trim().to_string()).collect();
                if segments.len() > 2 {
                    for pair in segments.windows(2) {
                        out.push(format!("{} {arrow} {}", pair[0], pair[1]));
                    }
                    break;
                }
                segments = vec![clause.clone()];
                break;
            }
        }
        if segments.len() == 1 {
            out.push(clause);
        }
    }
    out
}

/// How much of the codex's equation field is actually verifiable.
///
/// Returned rather than logged so the caller can print it: a checker that
/// silently ignores what it cannot parse claims a clean bill of health it
/// has not earned.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PredictionAudit {
    pub predictions: usize,
    /// Wrong options across all predictions.
    pub distractors: usize,
    /// Wrong options that say what believing them reveals.
    pub diagnosed: usize,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct EquationAudit {
    /// Equation clauses that parsed and balanced, atoms and charge.
    pub balanced: usize,
    /// Entries that declare a `summary` instead of an equation — a
    /// deliberate statement that this entry is not about a reaction, not a
    /// gap in checking.
    pub summary_only: usize,
}

impl Codex {
    /// How much of the prediction layer actually diagnoses.
    ///
    /// Reported rather than enforced: requiring a diagnosis on every
    /// distractor would be right and would also fail the build on entries
    /// written before the field existed. A visible count is the honest
    /// middle — it is a work list, not a pass mark.
    pub fn prediction_audit(&self) -> PredictionAudit {
        let mut audit = PredictionAudit::default();
        for r in &self.reactions {
            let Some(p) = &r.expect.predict else { continue };
            audit.predictions += 1;
            audit.distractors += p.options.len().saturating_sub(1);
            audit.diagnosed += p
                .diagnosis
                .iter()
                .filter(|d| d.option != p.answer && d.option < p.options.len())
                .count();
        }
        audit
    }

    pub fn equation_audit(&self) -> EquationAudit {
        let mut audit = EquationAudit::default();
        for r in &self.reactions {
            match &r.equation {
                Some(e) => {
                    for clause in equation_clauses(e) {
                        if let Ok(eq) = kerotakis_core::stoich::parse_equation(&clause) {
                            if eq.is_balanced() {
                                audit.balanced += 1;
                            }
                        }
                    }
                }
                None => audit.summary_only += 1,
            }
        }
        audit
    }
}
