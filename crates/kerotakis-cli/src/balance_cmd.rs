//! `kero balance` and balance-exercise CLI formatting.

pub(crate) const ARROWS: [&str; 4] = ["->", "→", "=", "⇌"];

/// Everything `kero balance` says, as a string — shared by the CLI arm and
/// the MCP `balance` tool so the two cannot disagree.
pub(crate) fn balance_text(equation: &str) -> Result<String, String> {
    use std::fmt::Write as _;
    let Some((l, r)) = ARROWS.iter().find_map(|a| equation.split_once(a)) else {
        return Err(format!("no reaction arrow in '{equation}'"));
    };
    let strip = |t: &str| -> String {
        let t = t.trim();
        let digits: String = t.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() || digits.len() == t.len() {
            t.to_string()
        } else {
            t[digits.len()..].trim().to_string()
        }
    };
    // A spaced plus: a bare one is also the charge on `Ca+2`.
    let lhs: Vec<String> = l.split(" + ").map(strip).collect();
    let rhs: Vec<String> = r.split(" + ").map(strip).collect();
    let lref: Vec<&str> = lhs.iter().map(String::as_str).collect();
    let rref: Vec<&str> = rhs.iter().map(String::as_str).collect();

    let mut out = String::new();
    if let Ok(eq) = kerotakis_core::stoich::parse_equation(equation) {
        if eq.is_balanced() {
            return Ok("already balanced\n".into());
        }
        for (el, d) in eq.element_imbalance() {
            writeln!(out, "  {el}: {d:+} on the right as written").unwrap();
        }
        let c = eq.charge_imbalance();
        if c.abs() > 1e-6 {
            writeln!(out, "  charge: {c:+} on the right as written").unwrap();
        }
    }
    let show = |names: &[&str], coeffs: &[i64]| -> String {
        names
            .iter()
            .zip(coeffs)
            .map(|(s, c)| {
                if *c == 1 {
                    (*s).to_string()
                } else {
                    format!("{c} {s}")
                }
            })
            .collect::<Vec<_>>()
            .join(" + ")
    };
    let show_signed = |names: &[&str], coeffs: &[i64]| -> String {
        names
            .iter()
            .zip(coeffs)
            .map(|(s, c)| {
                if *c == 0 {
                    String::new()
                } else if *c == 1 {
                    format!("+{s}")
                } else if *c == -1 {
                    format!("-{s}")
                } else {
                    format!("{c:+} {s}")
                }
            })
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    match kerotakis_core::stoich::balance(&lref, &rref) {
        Ok(kerotakis_core::stoich::BalanceResult::Unique(n)) => {
            writeln!(
                out,
                "{} → {}",
                show(&lref, &n[..lref.len()]),
                show(&rref, &n[lref.len()..])
            )
            .unwrap();
            Ok(out)
        }
        Ok(kerotakis_core::stoich::BalanceResult::Family { particular, basis }) => {
            let all: Vec<&str> = lref.iter().chain(rref.iter()).copied().collect();
            writeln!(
                out,
                "under-determined: {} independent reactions\n",
                basis.len() + 1
            )
            .unwrap();
            writeln!(
                out,
                "particular solution:\n  {} → {}",
                show(&lref, &particular[..lref.len()]),
                show(&rref, &particular[lref.len()..])
            )
            .unwrap();
            for (i, bv) in basis.iter().enumerate() {
                writeln!(
                    out,
                    "\nbasis vector {}:\n  {}",
                    i + 1,
                    show_signed(&all, bv)
                )
                .unwrap();
            }
            writeln!(
                out,
                "\nany non-negative integer combination (particular + k₁·v₁ + …) \
                 with all coefficients > 0 is a valid balanced equation."
            )
            .unwrap();
            Ok(out)
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Everything `kero balance exercise` says, as a string (GUI-095).
///
/// The headless half of the balancing drill: the browser panel and this
/// share the engine's `balance_report` and the marking rule it makes
/// possible, so a reaction that drills one way drills the other.
pub(crate) fn balance_exercise_text(args: &[String]) -> Result<String, String> {
    use crate::balance_exercise::{blank_equation, mark, pool, write_equation, Verdict};
    use std::fmt::Write as _;

    let flag = |name: &str| -> Option<&str> {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map(String::as_str)
    };
    // Positionals: everything that is neither a flag nor a flag's value.
    let mut positional: Vec<&str> = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip = true;
            continue;
        }
        positional.push(a.as_str());
    }

    let usage = "usage: kero balance exercise list|unusable|show|check|answer \
                 [--dir codex] [--limit N]";
    let Some(sub) = positional.first().copied() else {
        return Err(usage.to_string());
    };
    let dir = flag("--dir").unwrap_or("codex");
    let limit: usize = match flag("--limit") {
        Some(n) => n
            .parse()
            .map_err(|_| format!("--limit {n:?} is not a number"))?,
        None => 20,
    };

    let p = pool(dir);
    let find = |id: &str| {
        p.exercises
            .iter()
            .find(|e| e.id == id)
            .ok_or_else(|| format!("no exercise {id:?} — try `kero balance exercise list`"))
    };

    let mut out = String::new();
    match sub {
        "list" => {
            for e in p.exercises.iter().take(limit) {
                writeln!(out, "{}\t{}", e.id, blank_equation(&e.report)).expect("string");
            }
            writeln!(
                out,
                "\n{} exercises, {} shown; {} equations could not be drilled",
                p.exercises.len(),
                p.exercises.len().min(limit),
                p.unusable.len()
            )
            .expect("string");
        }
        "unusable" => {
            // The other half of the audit: what the field carries that is
            // not an equation is counted, never quietly skipped.
            for (id, why) in p.unusable.iter().take(limit) {
                writeln!(out, "{id}\t{why}").expect("string");
            }
            writeln!(out, "\n{} could not be drilled", p.unusable.len()).expect("string");
        }
        "show" => {
            let id = positional
                .get(1)
                .copied()
                .ok_or("usage: kero balance exercise show <id>")?;
            let e = find(id)?;
            writeln!(out, "{}", e.id).expect("string");
            writeln!(out, "  as shipped: {}", e.source).expect("string");
            writeln!(out, "  skeleton:   {}", blank_equation(&e.report)).expect("string");
            // The answer's positions, so a coefficient list is unambiguous
            // — and no more than that: the answer itself is not shown.
            let order: Vec<String> = e
                .report
                .species
                .iter()
                .enumerate()
                .map(|(i, name)| format!("{}={name}", i + 1))
                .collect();
            writeln!(out, "  order:      {}", order.join("  ")).expect("string");
            if !e.report.basis.is_empty() {
                writeln!(
                    out,
                    "  note:       underdetermined — {} independent reactions share these species",
                    e.report.basis.len() + 1
                )
                .expect("string");
            }
            writeln!(
                out,
                "  answer with: kero balance exercise check {id} {}",
                vec!["1"; e.report.species.len()].join(",")
            )
            .expect("string");
        }
        "answer" => {
            let id = positional
                .get(1)
                .copied()
                .ok_or("usage: kero balance exercise answer <id>")?;
            let e = find(id)?;
            writeln!(out, "{}", write_equation(&e.report, &e.report.coefficients)).expect("string");
        }
        "check" => {
            let id = positional
                .get(1)
                .copied()
                .ok_or("usage: kero balance exercise check <id> <c1,c2,…>")?;
            let e = find(id)?;
            let text = positional
                .get(2)
                .copied()
                .ok_or("usage: kero balance exercise check <id> <c1,c2,…>")?;
            let answer: Vec<i64> = text
                .split([',', ' '])
                .filter(|t| !t.is_empty())
                .map(|t| {
                    t.parse::<i64>()
                        .map_err(|_| format!("{t:?} is not a whole number"))
                })
                .collect::<Result<_, _>>()?;
            let m = mark(&e.report, &answer);
            writeln!(out, "{}", m.verdict.tag()).expect("string");
            match m.verdict {
                Verdict::Correct => {
                    writeln!(out, "  {}", write_equation(&e.report, &answer)).expect("string");
                    writeln!(
                        out,
                        "  every element and the charge cancel, in the smallest whole numbers"
                    )
                    .expect("string");
                }
                Verdict::Multiple => {
                    let simplest: Vec<i64> = answer.iter().map(|c| c / m.factor).collect();
                    writeln!(
                        out,
                        "  balanced, but every coefficient is {} times larger than it needs to be",
                        m.factor
                    )
                    .expect("string");
                    writeln!(
                        out,
                        "  divide through: {}",
                        write_equation(&e.report, &simplest)
                    )
                    .expect("string");
                }
                Verdict::Unbalanced => {
                    // `amount` is the surplus on the LEFT: the report
                    // negates right-hand species so a balanced answer is
                    // exactly one the matrix sends to zero.
                    for miss in &m.misses {
                        let side = if miss.amount > 0.0 { "left" } else { "right" };
                        // The magnitude only: "too many on the right"
                        // already carries the direction, and a `+` in
                        // front of it reads as a second, contradictory one.
                        writeln!(
                            out,
                            "  {}: {} too many on the {side}",
                            miss.element,
                            miss.amount.abs()
                        )
                        .expect("string");
                    }
                }
                Verdict::Incomplete => {
                    writeln!(
                        out,
                        "  this skeleton takes {} whole coefficients of at least 1; got {}",
                        e.report.species.len(),
                        answer.len()
                    )
                    .expect("string");
                }
            }
            if m.family {
                writeln!(
                    out,
                    "  (underdetermined: more than one independent reaction balances this)"
                )
                .expect("string");
            }
        }
        other => return Err(format!("unknown subcommand {other:?}\n{usage}")),
    }
    Ok(out)
}
