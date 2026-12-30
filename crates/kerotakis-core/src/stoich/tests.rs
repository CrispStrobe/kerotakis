//! Formula parsing, equation balancing, and exercise marking tests.

use super::*;

#[cfg(test)]
mod exercise_tests {
    use super::*;

    fn report(equation: &str) -> BalanceReport {
        balance_report(equation).expect("balances")
    }

    /// The whole point of the split, stated as a property rather than a
    /// promise: nothing a host receives may be an answer, or one step of
    /// arithmetic from one.
    ///
    /// Checked on the *serialised* form, because that is what crosses the
    /// wire — a field added to `BalanceExercise` later would pass a check
    /// written against the struct's named fields and still leak.
    #[test]
    fn the_exercise_carries_no_route_to_the_answer() {
        for equation in [
            "H₂ + O₂ → H₂O",
            "Ag⁺ + Cl⁻ → AgCl",
            "C + O2 -> CO + CO2",
            "Fe + Cl2 -> FeCl3",
        ] {
            let json = serde_json::to_value(balance_exercise(equation).expect("balances"))
                .expect("serialises");
            let map = json.as_object().expect("an object");
            for forbidden in ["coefficients", "matrix", "basis", "elements"] {
                assert!(
                    !map.contains_key(forbidden),
                    "{equation}: the exercise carries `{forbidden}`, which answers it"
                );
            }
            // Belt and braces: no coefficient may appear in the question
            // text either. `skeleton` is written with every coefficient
            // stripped, so the only digits in it belong to formulas.
            let exercise = balance_exercise(equation).expect("balances");
            let answer = report(equation).coefficients;
            if answer.iter().any(|n| *n > 1) {
                for (species, n) in exercise.species.iter().zip(&answer) {
                    assert!(
                        !exercise.skeleton.contains(&format!("{n} {species}")),
                        "{equation}: the skeleton spells the answer for {species}"
                    );
                }
            }
        }
    }

    /// A balanced equation must set the same question as its bare
    /// skeleton, or the catalogue's own coefficients are the answer key.
    ///
    /// "The same question" is not "the same string": species are carried
    /// AS WRITTEN, so `O2` and `O₂` are two spellings of one question and
    /// stay that way. What must match is everything a learner is asked to
    /// supply — how many blanks, on which side of the arrow — and what
    /// must be gone from both is any coefficient at all.
    #[test]
    fn an_already_balanced_equation_asks_the_same_question() {
        let skeleton = balance_exercise("Mg + O2 -> MgO").expect("balances");
        let balanced = balance_exercise("2 Mg + O₂ → 2 MgO").expect("balances");
        assert_eq!(skeleton.species.len(), balanced.species.len());
        assert_eq!(skeleton.reactants, balanced.reactants);
        assert_eq!(skeleton.trivial, balanced.trivial);
        assert_eq!(skeleton.skeleton, "Mg + O2 → MgO");
        assert_eq!(balanced.skeleton, "Mg + O₂ → MgO");
    }

    /// `trivial` is the fact the drill needs in order to prefer a question
    /// worth asking, and it is a fact *about* the answer rather than the
    /// answer — which is exactly why it can be sent.
    #[test]
    fn trivial_marks_the_questions_with_nothing_to_work_out() {
        assert!(
            balance_exercise("H⁺ + OH⁻ → H₂O")
                .expect("balances")
                .trivial
        );
        assert!(!balance_exercise("H₂ + O₂ → H₂O").expect("balances").trivial);
    }

    /// A family is announced up front: a learner who finds one member is
    /// entitled to know the family exists rather than believe they found
    /// the answer.
    #[test]
    fn a_family_says_so_without_saying_which_member() {
        let family = balance_exercise("C + O2 -> CO + CO2").expect("balances");
        assert!(family.family);
        assert!(!balance_exercise("H₂ + O₂ → H₂O").expect("balances").family);
    }

    /// Marking from the equation and the answer alone reaches the same
    /// verdict as marking against a report held in hand — the property the
    /// stateless protocol rests on.
    #[test]
    fn stateless_marking_agrees_with_marking_in_hand() {
        let equation = "H₂ + O₂ → H₂O";
        let r = report(equation);
        for answer in [vec![2, 1, 2], vec![4, 2, 4], vec![1, 1, 1], vec![2, 1]] {
            assert_eq!(
                mark_answer(equation, &answer).expect("balances"),
                mark(&r, &answer),
                "{answer:?} marked differently by the two routes"
            );
        }
    }

    /// The reveal is a sentence, not a vector: one "show me" cannot be
    /// reused as a marking key.
    #[test]
    fn the_reveal_writes_the_answer_out() {
        assert_eq!(
            reveal_answer("H₂ + O₂ → H₂O").expect("balances"),
            "2 H₂ + O₂ → 2 H₂O"
        );
    }

    /// Prose is refused rather than balanced, on every entry point — a
    /// refusal on one and an answer on another would be a way in.
    #[test]
    fn prose_is_refused_by_every_entry_point() {
        let prose = "CH₃COOH / CH₃COO⁻ buffer";
        assert!(balance_exercise(prose).is_err());
        assert!(mark_answer(prose, &[1]).is_err());
        assert!(reveal_answer(prose).is_err());
    }
}

#[cfg(test)]
mod formula_and_balance_tests {
    use super::*;

    /// A fuzzer's crash, kept as a test.
    ///
    /// Found by the peer session's `stoich` target in under two minutes,
    /// and reachable from `kero balance` and the MCP balance tool, so it
    /// was a user-facing panic on crafted input rather than a curiosity.
    ///
    /// The skeleton is nonsense, which is the point: a degenerate element
    /// matrix has a null space that can throw out numbers of any size, and
    /// `as i64` saturates instead of wrapping, so one arriving at i64::MIN
    /// made the sign flip panic with "attempt to negate with overflow".
    ///
    /// Both harvested artifacts dedupe to this one site. The bytes below
    /// are the valid UTF-8 prefix of the smaller one — which is all
    /// libfuzzer's `&str` ever handed the parser.
    #[test]
    fn a_degenerate_skeleton_is_refused_rather_than_overflowing() {
        let data = "HHI  + H+=B0I  + IH\n*2I44444444444444444444";
        let (l, r) = data
            .split_once('=')
            .expect("the artifact contains an arrow");
        let lhs: Vec<&str> = l.split(" + ").map(str::trim).collect();
        let rhs: Vec<&str> = r.split(" + ").map(str::trim).collect();
        // The assertion is that this returns at all.
        assert!(
            balance(&lhs, &rhs).is_err(),
            "a skeleton with no sane coefficients must be refused, not balanced"
        );
    }

    fn f(s: &str) -> Formula {
        parse_formula(s).unwrap_or_else(|e| panic!("{s}: {e}"))
    }

    #[test]
    fn plain_formulas() {
        assert_eq!(f("H2O").counts["H"], 2.0);
        assert_eq!(f("H2O").counts["O"], 1.0);
        assert_eq!(f("CaCO3").counts["Ca"], 1.0);
        assert_eq!(f("CaCO3").counts["O"], 3.0);
    }

    #[test]
    fn unicode_subscripts_and_charges() {
        let s = f("SO₄²⁻");
        assert_eq!(s.counts["S"], 1.0);
        assert_eq!(s.counts["O"], 4.0);
        assert_eq!(s.charge, -2.0);
        assert_eq!(f("Ag⁺").charge, 1.0);
        assert_eq!(f("Ca²⁺").charge, 2.0);
        assert_eq!(f("NO₃⁻").charge, -1.0);
    }

    #[test]
    fn registry_style_charges_too() {
        assert_eq!(f("Ag+").charge, 1.0);
        assert_eq!(f("SO4-2").charge, -2.0);
        assert_eq!(f("Cu+2").charge, 2.0);
    }

    #[test]
    fn a_digit_before_a_trailing_sign_is_a_subscript() {
        // The conflict that matters: in `MnO4-` the 4 is a subscript and
        // the charge is -1. Reading it as the charge magnitude gave "MnO
        // with charge -4", and permanganate then failed to balance against
        // anything.
        let p = f("MnO4-");
        assert_eq!(p.counts["O"], 4.0);
        assert_eq!(p.counts["Mn"], 1.0);
        assert_eq!(p.charge, -1.0);
        for (formula, o, q) in [
            ("NO3-", 3.0, -1.0),
            ("HCO3-", 3.0, -1.0),
            ("CrO4-2", 4.0, -2.0),
        ] {
            let x = f(formula);
            assert_eq!(x.counts["O"], o, "{formula}");
            assert_eq!(x.charge, q, "{formula}");
        }
        // Repeated signs still carry magnitude, which is how to write a
        // divalent cation without the PHREEQC suffix.
        assert_eq!(f("Ca++").charge, 2.0);
    }

    fn unique(r: Result<BalanceResult, BalanceError>) -> Vec<i64> {
        match r {
            Ok(BalanceResult::Unique(v)) => v,
            other => panic!("expected Unique, got {other:?}"),
        }
    }

    #[test]
    fn permanganate_half_reaction_balances() {
        // The case the notation bug broke. Textbook answer:
        // MnO4- + 5 Fe2+ + 8 H+ -> Mn2+ + 5 Fe3+ + 4 H2O
        let n = unique(balance(&["MnO4-", "Fe+2", "H+"], &["Mn+2", "Fe+3", "H2O"]));
        assert_eq!(n, vec![1, 5, 8, 1, 5, 4]);
    }

    #[test]
    fn parenthesised_groups() {
        let c = f("Ca(OH)2");
        assert_eq!(c.counts["Ca"], 1.0);
        assert_eq!(c.counts["O"], 2.0);
        assert_eq!(c.counts["H"], 2.0);
    }

    #[test]
    fn hydrates() {
        let g = f("CaSO₄·2H₂O");
        assert_eq!(g.counts["Ca"], 1.0);
        assert_eq!(g.counts["S"], 1.0);
        assert_eq!(g.counts["O"], 6.0);
        assert_eq!(g.counts["H"], 4.0);
    }

    #[test]
    fn state_labels_are_not_elements() {
        // "(aq)" must not parse as a group of "a" and "q".
        let a = f("AgCl(s)");
        assert_eq!(a.counts.len(), 2);
        assert!(a.counts.contains_key("Ag") && a.counts.contains_key("Cl"));
    }

    #[test]
    fn prose_is_not_a_formula() {
        assert!(parse_formula("buffer").is_err());
        assert!(parse_formula("1.43 g theoretical").is_err());
        assert!(parse_formula("no precipitate").is_err());
    }

    #[test]
    fn balanced_equations_are_recognised() {
        let e = parse_equation("2 Mg + O₂ → 2 MgO").unwrap();
        assert!(e.is_balanced(), "{:?}", e.element_imbalance());
        let ionic = parse_equation("Ag⁺ + Cl⁻ → AgCl(s)").unwrap();
        assert!(ionic.is_balanced(), "{:?}", ionic.element_imbalance());
    }

    #[test]
    fn unbalanced_equations_are_caught() {
        let e = parse_equation("Mg + O₂ → MgO").unwrap();
        assert!(!e.is_balanced());
        assert_eq!(e.element_imbalance(), vec![("O".to_string(), -1.0)]);
    }

    #[test]
    fn charge_is_checked_not_just_atoms() {
        // Atoms conserve; charge does not. A common student error, and the
        // reason charge gets its own row in the matrix.
        let e = parse_equation("Fe²⁺ → Fe³⁺").unwrap();
        assert!(e.element_imbalance().is_empty());
        assert_eq!(e.charge_imbalance(), 1.0);
        assert!(!e.is_balanced());
    }

    #[test]
    fn balancing_finds_the_coefficients() {
        assert_eq!(unique(balance(&["Mg", "O2"], &["MgO"])), vec![2, 1, 2]);
        assert_eq!(
            unique(balance(&["CH4", "O2"], &["CO2", "H2O"])),
            vec![1, 2, 1, 2]
        );
        assert_eq!(
            unique(balance(&["Fe2O3", "C"], &["Fe", "CO2"])),
            vec![2, 3, 4, 3]
        );
    }

    #[test]
    fn balancing_respects_charge() {
        assert_eq!(unique(balance(&["Ag+", "Cl-"], &["AgCl"])), vec![1, 1, 1]);
        assert_eq!(
            unique(balance(&["Ca+2", "PO4-3"], &["Ca3(PO4)2"])),
            vec![3, 2, 1]
        );
    }

    /// The matrix a report carries must be the one the solver balanced
    /// against, or a host marking answers with it would mark them against
    /// something else. Checked by sending the solver's own answer through
    /// the reported matrix and requiring zero on every row.
    #[test]
    fn the_reported_matrix_annihilates_the_reported_answer() {
        for equation in [
            "Mg + O2 → MgO",
            "2 Mg + O2 → 2 MgO",
            "CH4 + O2 → CO2 + H2O",
            "Ag⁺ + Cl⁻ → AgCl(s)",
            "MnO4- + H2O2 + H+ → Mn+2 + O2 + H2O",
        ] {
            let report = balance_report(equation).unwrap_or_else(|e| panic!("{equation}: {e}"));
            assert_eq!(report.matrix.len(), report.elements.len(), "{equation}");
            for (row, element) in report.matrix.iter().zip(&report.elements) {
                assert_eq!(row.len(), report.species.len(), "{equation}");
                let sum: f64 = row
                    .iter()
                    .zip(&report.coefficients)
                    .map(|(count, c)| count * *c as f64)
                    .sum();
                assert!(sum.abs() < 1e-9, "{equation}: {element} does not cancel");
            }
        }
    }

    /// The question may never leak its answer: an exercise built from the
    /// codex's already-balanced equation must present the same species as
    /// one built from the bare skeleton, and the same coefficients.
    #[test]
    fn a_balanced_equation_and_its_skeleton_set_the_same_exercise() {
        let bare = balance_report("Mg + O2 → MgO").unwrap();
        let balanced = balance_report("2 Mg + O₂ → 2 MgO").unwrap();
        assert_eq!(bare.species, vec!["Mg", "O2", "MgO"]);
        assert_eq!(balanced.species, vec!["Mg", "O₂", "MgO"]);
        assert_eq!(bare.coefficients, vec![2, 1, 2]);
        assert_eq!(bare.coefficients, balanced.coefficients);
        assert_eq!(bare.reactants, 2);
        assert!(!bare.is_family());
        assert!(!bare.reversible);
    }

    /// Charge is a row like any element, and the report has to say so —
    /// a host that only saw the element rows would mark `Fe²⁺ → Fe³⁺` as
    /// balanced.
    #[test]
    fn charge_is_the_last_row_of_the_reported_matrix() {
        let report = balance_report("Ag⁺ + Cl⁻ → AgCl").unwrap();
        assert_eq!(report.elements.last().map(String::as_str), Some("charge"));
        assert_eq!(*report.matrix.last().unwrap(), vec![1.0, -1.0, 0.0]);
    }

    /// An underdetermined skeleton reports its family rather than
    /// pretending one member of it is the answer.
    #[test]
    fn an_underdetermined_skeleton_reports_its_basis() {
        let report = balance_report("C + O2 → CO + CO2").unwrap();
        assert!(report.is_family(), "{report:?}");
        assert!(report.coefficients.iter().all(|&c| c > 0));
        for vector in &report.basis {
            assert_eq!(vector.len(), report.species.len());
            for row in &report.matrix {
                let sum: f64 = row
                    .iter()
                    .zip(vector)
                    .map(|(count, c)| count * *c as f64)
                    .sum();
                assert!(
                    sum.abs() < 1e-9,
                    "basis vector {vector:?} is not in the null space"
                );
            }
        }
    }

    /// Prose in an equation field is refused rather than balanced — the
    /// same three-valued honesty the codex lint depends on.
    #[test]
    fn a_report_refuses_what_is_not_an_equation() {
        assert!(balance_report("CH₃COOH / CH₃COO⁻ buffer").is_err());
        assert!(balance_report("H2O → NaCl").is_err());
    }

    #[test]
    fn an_impossible_skeleton_is_refused() {
        assert!(matches!(
            balance(&["H2O"], &["NaCl"]),
            Err(BalanceError::Impossible)
        ));
    }

    #[test]
    fn underdetermined_carbon_oxidation_returns_family() {
        // C + O₂ → CO + CO₂ admits two independent reactions:
        //   2C + O₂ → 2CO     (partial oxidation)
        //   C + O₂ → CO₂      (complete oxidation)
        let r = balance(&["C", "O2"], &["CO", "CO2"]).unwrap();
        match r {
            BalanceResult::Family {
                particular, basis, ..
            } => {
                assert!(
                    particular.iter().all(|&c| c > 0),
                    "particular solution must be all-positive: {particular:?}"
                );
                assert!(
                    !basis.is_empty(),
                    "underdetermined system must have at least one basis vector"
                );
                // Verify the particular solution actually balances.
                let lhs_formulas = ["C", "O2"];
                let rhs_formulas = ["CO", "CO2"];
                verify_balances(&lhs_formulas, &rhs_formulas, &particular);
            }
            BalanceResult::Unique(_) => {
                panic!("C + O₂ → CO + CO₂ is underdetermined, expected Family");
            }
        }
    }

    #[test]
    fn underdetermined_permanganate_peroxide() {
        // MnO₄⁻ + H₂O₂ + H⁺ → Mn²⁺ + O₂ + H₂O
        // Underdetermined because both MnO₄⁻ and H₂O₂ can provide oxygen.
        let r = balance(&["MnO4-", "H2O2", "H+"], &["Mn+2", "O2", "H2O"]).unwrap();
        match r {
            BalanceResult::Family {
                particular, basis, ..
            } => {
                assert!(
                    particular.iter().all(|&c| c > 0),
                    "particular solution must be all-positive: {particular:?}"
                );
                assert!(!basis.is_empty());
                let lhs_formulas = ["MnO4-", "H2O2", "H+"];
                let rhs_formulas = ["Mn+2", "O2", "H2O"];
                verify_balances(&lhs_formulas, &rhs_formulas, &particular);
            }
            BalanceResult::Unique(_) => {
                panic!("expected underdetermined");
            }
        }
    }

    fn verify_balances(lhs: &[&str], rhs: &[&str], coeffs: &[i64]) {
        let all_formulas: Vec<Formula> = lhs
            .iter()
            .chain(rhs.iter())
            .map(|s| parse_formula(s).unwrap())
            .collect();
        let mut elements: Vec<String> = all_formulas
            .iter()
            .flat_map(|f| f.counts.keys().cloned())
            .collect();
        elements.sort();
        elements.dedup();
        for el in &elements {
            let mut sum = 0i64;
            for (i, f) in all_formulas.iter().enumerate() {
                let sign = if i < lhs.len() { 1 } else { -1 };
                let count = f.counts.get(el).copied().unwrap_or(0.0) as i64;
                sum += sign * coeffs[i] * count;
            }
            assert_eq!(sum, 0, "element {el} does not balance");
        }
        let mut charge_sum = 0i64;
        for (i, f) in all_formulas.iter().enumerate() {
            let sign = if i < lhs.len() { 1 } else { -1 };
            charge_sum += sign * coeffs[i] * f.charge as i64;
        }
        assert_eq!(charge_sum, 0, "charge does not balance");
    }
}
