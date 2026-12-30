//! Balancing exercise reports, marking, skeleton splitting, and formatted answers.

use super::*;

/// One balancing exercise, and everything a host needs to mark **any**
/// answer to it (GUI-095).
///
/// The solver's own coefficients are not enough on their own. A learner who
/// writes `4 Mg + 2 O2 → 4 MgO` has balanced the reaction — it is simply not
/// the smallest whole-number ratio, and telling them *that* rather than
/// "wrong" is the lesson. And where the skeleton is underdetermined there is
/// no single right answer to compare against at all.
///
/// So the report carries the composition matrix as well: one row per element
/// (charge last), one column per species, right-hand species negated —
/// exactly the matrix `balance` takes the null space of. A coefficient
/// vector balances precisely when every row's dot product with it is zero,
/// which is a check a host can run on an answer the engine never saw, and
/// which also says *which* element is out and by how much.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BalanceReport {
    /// The species as written, reactants first, coefficients stripped.
    pub species: Vec<String>,
    /// How many leading entries of `species` are on the left of the arrow.
    pub reactants: usize,
    /// Row labels for `matrix`: the element symbols present, then `charge`.
    pub elements: Vec<String>,
    /// `elements.len()` rows of `species.len()` signed counts.
    pub matrix: Vec<Vec<f64>>,
    /// The smallest positive integer coefficients — or, when the skeleton is
    /// underdetermined, one all-positive particular solution.
    pub coefficients: Vec<i64>,
    /// Empty for a unique answer. Otherwise the remaining null-space basis,
    /// which is what makes the family a family.
    pub basis: Vec<Vec<i64>>,
    /// True where the arrow was written reversible (⇌). Balancing is the
    /// same either way; it is kept so a host can echo the equation back.
    pub reversible: bool,
}

impl BalanceReport {
    /// Whether the skeleton admits more than one independent reaction.
    pub fn is_family(&self) -> bool {
        !self.basis.is_empty()
    }

    /// Whether every coefficient is 1, so the blanks are already filled.
    ///
    /// Such an equation is a legitimate question and a poor one: there is
    /// nothing to work out. A drill can prefer another *without being told
    /// the answer*, which is the whole reason this is a flag on the
    /// exercise rather than a client-side test on the coefficients.
    pub fn is_trivial(&self) -> bool {
        self.coefficients.iter().all(|n| *n == 1)
    }

    /// The question, with no route back to the answer.
    pub fn exercise(&self) -> BalanceExercise {
        BalanceExercise {
            species: self.species.clone(),
            reactants: self.reactants,
            reversible: self.reversible,
            trivial: self.is_trivial(),
            family: self.is_family(),
            skeleton: blank_equation(self),
        }
    }
}

/// The balancing exercise as a *learner's host* may hold it: the question,
/// and nothing that answers it.
///
/// `BalanceReport` carries the solver's coefficients and the composition
/// matrix, because marking needs them. A browser does not: shipping the
/// matrix hands over the null space, and shipping `coefficients` hands over
/// the answer outright — anyone who opens the network pane has the exercise
/// solved without doing it. The client renders the exercise; the engine
/// marks it (`mark`) and, when the learner asks, reveals it
/// (`revealed_equation`).
///
/// What survives here is only what drawing the question needs: which
/// species and in what order, where the arrow goes, and two facts *about*
/// the answer that give nothing away — whether it is all ones (a question
/// worth skipping) and whether the skeleton is a family (several answers
/// are right, which the learner is entitled to know up front).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BalanceExercise {
    /// The species as written, reactants first, coefficients stripped.
    pub species: Vec<String>,
    /// How many leading entries of `species` are on the left of the arrow.
    pub reactants: usize,
    /// True where the arrow was written reversible (⇌).
    pub reversible: bool,
    /// True when every coefficient is 1 — nothing to work out.
    pub trivial: bool,
    /// True when the skeleton admits more than one independent reaction.
    pub family: bool,
    /// The question as one line, every coefficient stripped.
    pub skeleton: String,
}

/// What a marked answer turned out to be.
///
/// Spelled to match `BalanceVerdict` in the app's `balancing.ts` and the
/// CLI's drill: three surfaces, one vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Balances, in the smallest whole-number ratio.
    Correct,
    /// Balances, but every coefficient shares a factor. The actual lesson.
    Multiple,
    /// Does not conserve some element, or the charge.
    Unbalanced,
    /// Not yet an answer: a blank, a zero, a fraction, a negative.
    Incomplete,
}

impl Verdict {
    pub fn tag(self) -> &'static str {
        match self {
            Verdict::Correct => "correct",
            Verdict::Multiple => "multiple",
            Verdict::Unbalanced => "unbalanced",
            Verdict::Incomplete => "incomplete",
        }
    }
}

/// One row of the composition matrix that does not cancel. `amount` is the
/// surplus on the LEFT, because the report negates right-hand species.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Miss {
    pub element: String,
    pub amount: f64,
}

/// The verdict on one answer, with the detail that makes it teachable.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Mark {
    pub verdict: Verdict,
    /// What does not cancel, worst first. Empty unless `unbalanced`.
    pub misses: Vec<Miss>,
    /// The shared factor, when the answer is a correct multiple.
    pub factor: i64,
    /// True when the skeleton admits more than one independent reaction.
    pub family: bool,
}

/// Rounding slack on a dot product of integers and small decimals.
pub(super) const MARK_TOLERANCE: f64 = 1e-6;

/// Mark an answer against the composition matrix the solver built.
///
/// Nothing here consults `report.coefficients`: an answer the solver never
/// produced is marked by the same arithmetic as one it did, which is what
/// makes the *correct multiple* and underdetermined cases honest rather
/// than special-cased. It is also what lets the answer stay behind the
/// engine — a host that cannot see the coefficients can still be told
/// precisely why its learner is wrong.
pub fn mark(report: &BalanceReport, answer: &[i64]) -> Mark {
    let family = report.is_family();
    if answer.len() != report.species.len() || answer.iter().any(|v| *v <= 0) {
        return Mark {
            verdict: Verdict::Incomplete,
            misses: Vec::new(),
            factor: 0,
            family,
        };
    }
    let mut misses: Vec<Miss> = Vec::new();
    for (index, row) in report.matrix.iter().enumerate() {
        let surplus: f64 = row
            .iter()
            .zip(answer)
            .map(|(count, n)| count * *n as f64)
            .sum();
        if surplus.abs() > MARK_TOLERANCE {
            misses.push(Miss {
                element: report
                    .elements
                    .get(index)
                    .cloned()
                    .unwrap_or_else(|| format!("row {index}")),
                amount: surplus,
            });
        }
    }
    if !misses.is_empty() {
        misses.sort_by(|a, b| {
            b.amount
                .abs()
                .partial_cmp(&a.amount.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        return Mark {
            verdict: Verdict::Unbalanced,
            misses,
            factor: 0,
            family,
        };
    }
    let factor = answer.iter().fold(0i64, |a, b| gcd(a, *b));
    Mark {
        verdict: if factor > 1 {
            Verdict::Multiple
        } else {
            Verdict::Correct
        },
        misses: Vec::new(),
        factor,
        family,
    }
}

/// The equation written out with these coefficients, a bare 1 left implicit
/// the way it is written by hand.
pub fn write_equation(report: &BalanceReport, coefficients: &[i64]) -> String {
    let term = |i: usize| -> String {
        let name = &report.species[i];
        match coefficients.get(i) {
            Some(1) | None => name.clone(),
            Some(n) => format!("{n} {name}"),
        }
    };
    let left: Vec<String> = (0..report.reactants).map(term).collect();
    let right: Vec<String> = (report.reactants..report.species.len()).map(term).collect();
    format!(
        "{} {} {}",
        left.join(" + "),
        if report.reversible { "⇌" } else { "→" },
        right.join(" + ")
    )
}

/// The skeleton as a question: no coefficients at all.
pub fn blank_equation(report: &BalanceReport) -> String {
    write_equation(report, &vec![1; report.species.len()])
}

/// The solver's own answer, written out — what "show me" is allowed to say.
///
/// Deliberately a *sentence* rather than the coefficient vector. A host that
/// has been given the answer to display has been given the answer; handing
/// it as prose keeps it out of the shape a client could quietly mark
/// against, and keeps one reveal from silently becoming an answer key for
/// the next question.
pub fn revealed_equation(report: &BalanceReport) -> String {
    write_equation(report, &report.coefficients)
}

/// Strip a leading stoichiometric coefficient from one written term.
///
/// The same rule `parse_side` uses: digits (and a decimal point) at the
/// front, unless they are the whole term — `2 H2O` loses its 2, `2` alone
/// does not become empty, and `H2O` is untouched.
pub(super) fn strip_coefficient(term: &str) -> String {
    let term = term.trim();
    let digits: String = term
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if digits.is_empty() || digits.len() == term.len() {
        term.to_string()
    } else {
        term[digits.len()..].trim().to_string()
    }
}

/// Split a skeleton into the species **as written**, reactants first.
///
/// `parse_equation` keeps counts and throws the text away, which is right
/// for checking a claim and wrong for setting an exercise: a learner is
/// shown the formulas the codex wrote, subscripts and all, not a
/// reconstruction of them from element counts.
pub fn split_skeleton(equation: &str) -> Result<(Vec<String>, Vec<String>, bool), ParseError> {
    let Some(arrow) = ARROWS.iter().find(|a| equation.contains(**a)) else {
        return Err(ParseError::NoArrow);
    };
    let reversible = matches!(*arrow, "⇌" | "⇄" | "<=>" | "↔");
    let (left, right) = equation.split_once(arrow).expect("arrow present");
    let side = |text: &str| -> Result<Vec<String>, ParseError> {
        // A spaced plus, because a bare one is also the charge on `Ag+`.
        let terms: Vec<String> = text
            .split(" + ")
            .map(strip_coefficient)
            .filter(|term| !term.is_empty())
            .collect();
        if terms.is_empty() {
            return Err(ParseError::EmptySide);
        }
        Ok(terms)
    };
    Ok((side(left)?, side(right)?, reversible))
}

/// The signed composition matrix: one row per element present, then charge.
///
/// Right-hand species enter negated, so a balanced coefficient vector is
/// exactly a vector this matrix sends to zero.
pub(super) fn composition(species: &[Formula], reactants: usize) -> (Vec<String>, Vec<Vec<f64>>) {
    let mut elements: Vec<String> = species
        .iter()
        .flat_map(|f| f.counts.keys().cloned())
        .collect();
    elements.sort();
    elements.dedup();
    let sign = |index: usize| if index < reactants { 1.0 } else { -1.0 };
    let mut matrix: Vec<Vec<f64>> = elements
        .iter()
        .map(|element| {
            species
                .iter()
                .enumerate()
                .map(|(index, f)| sign(index) * f.counts.get(element).copied().unwrap_or(0.0))
                .collect()
        })
        .collect();
    matrix.push(
        species
            .iter()
            .enumerate()
            .map(|(index, f)| sign(index) * f.charge)
            .collect(),
    );
    elements.push("charge".to_string());
    (elements, matrix)
}

/// Balance one written skeleton and report everything needed to mark it.
///
/// The equation may arrive with coefficients already on it (the codex's are
/// balanced) or without them (a learner's blank). They are stripped either
/// way: the exercise is the coefficients, so they can never be part of the
/// question.
pub fn balance_report(equation: &str) -> Result<BalanceReport, BalanceError> {
    let (lhs, rhs, reversible) = split_skeleton(equation).map_err(BalanceError::Parse)?;
    let names: Vec<String> = lhs.iter().chain(rhs.iter()).cloned().collect();
    let parsed: Vec<Formula> = names
        .iter()
        .map(|name| parse_formula(name))
        .collect::<Result<_, _>>()
        .map_err(BalanceError::Parse)?;
    let lref: Vec<&str> = lhs.iter().map(String::as_str).collect();
    let rref: Vec<&str> = rhs.iter().map(String::as_str).collect();
    let solved = balance(&lref, &rref)?;
    let (elements, matrix) = composition(&parsed, lhs.len());
    let (coefficients, basis) = match solved {
        BalanceResult::Unique(coefficients) => (coefficients, Vec::new()),
        BalanceResult::Family { particular, basis } => (particular, basis),
    };
    Ok(BalanceReport {
        species: names,
        reactants: lhs.len(),
        elements,
        matrix,
        coefficients,
        basis,
        reversible,
    })
}

/// The question alone, for a host that must not be handed the answer.
///
/// The solve is identical — the exercise is a *projection* of the report,
/// not a second implementation — so a client cannot be shown one question
/// and marked against another.
pub fn balance_exercise(equation: &str) -> Result<BalanceExercise, BalanceError> {
    Ok(balance_report(equation)?.exercise())
}

/// Mark one answer to a skeleton, from the skeleton and the answer alone.
///
/// The route for a host that holds no matrix: it sends back the equation it
/// was asked and the numbers its learner wrote, and the engine re-derives
/// what it needs. Re-solving is cheap next to a round trip, and it keeps
/// the marking state-free — nothing has to be remembered between drawing a
/// question and marking it, so nothing can go stale or be replayed.
pub fn mark_answer(equation: &str, answer: &[i64]) -> Result<Mark, BalanceError> {
    Ok(mark(&balance_report(equation)?, answer))
}

/// The solver's answer to one skeleton, written out. See
/// [`revealed_equation`].
pub fn reveal_answer(equation: &str) -> Result<String, BalanceError> {
    Ok(revealed_equation(&balance_report(equation)?))
}
