//! Grammar localisation and inventory tests for `crate::script`.

#[cfg(test)]
mod localised_grammar {
    use std::collections::{HashMap, HashSet};

    use super::super::aliases::{claim, Phrases};
    use super::super::*;

    #[test]
    fn amount_suffix_split_preserves_scientific_notation() {
        assert_eq!(split_unit("8e-05mol"), Ok((8e-5, "mol")));
        assert_eq!(split_unit("1.25E+2mL"), Ok((125.0, "mL")));
        assert_eq!(split_unit("0.004mol"), Ok((0.004, "mol")));
    }

    fn de() -> Locale {
        Locale::parse("de")
    }

    /// Everything before `#[cfg(test)]`. The fixtures below build error
    /// strings on purpose and are not refusals anybody reads.
    fn without_test_module(src: &str) -> &str {
        match src.find("\n#[cfg(test)]") {
            Some(at) => &src[..at],
            None => src,
        }
    }

    /// A usage line is the reader's words around canonical syntax.
    ///
    /// Every shipped language, and driven off the catalogue: the verb
    /// becomes that language's first alias, `<vessel>` becomes its word
    /// for a vessel, and the unit list `<mol|g|mL>` is left exactly as it
    /// is because those are tokens the learner types.
    #[test]
    fn a_usage_line_is_syntax_with_the_readers_words_in_it() {
        for locale in Locale::available() {
            if locale.is_english() {
                continue;
            }
            let error = parse_command("add v1", locale)
                .expect_err("an `add` with no species is a usage refusal");
            let code = locale.code();
            assert!(
                error.detail.contains("<mol|g|mL>"),
                "{code}: the unit list must survive verbatim: {}",
                error.detail
            );
            assert!(
                !error.detail.contains("usage: add "),
                "{code}: still the canonical verb: {}",
                error.detail
            );
            if let Some(word) = locale.lookup("syntax.vessel") {
                assert!(
                    error.detail.contains(word),
                    "{code}: `<vessel>` was not put in the reader's words: {}",
                    error.detail
                );
            }
        }
    }

    /// Not one refusal in the grammar answers in English only.
    ///
    /// The tranche this closes: `parse_amount`, `split_unit`, the unit
    /// readers and the rest travelled as `error.unkeyed` so they still
    /// reached the reader while they waited. `unkeyed` is gone, and this
    /// is the gate that keeps it gone — a new `Err(format!(…))` in this
    /// file fails here rather than reaching a reader in the wrong
    /// language.
    #[test]
    fn the_grammar_has_no_unkeyed_refusal_left() {
        let src = [include_str!("../script.rs"), include_str!("aliases.rs")]
            .map(without_test_module)
            .join("\n");
        // FOUR shapes. I first wrote this with the two I had converted —
        // `Err(format!(` and `Err("` — and the compiler then found
        // seventeen more behind `map_err` and `ok_or_else`, which the
        // gate would have let back in. A guard that knows only the cases
        // its author happened to fix is the same silence, one layer up.
        for marker in [
            "Err(format!(",
            "Err(\"",
            "map_err(|_| format!(",
            "ok_or_else(|| format!(",
        ] {
            assert!(
                !src.contains(marker),
                "`{marker}…` is back in the grammar — a refusal written that \
                 way carries no key and reaches every reader in English"
            );
        }
        assert!(
            !src.contains("error.unkeyed"),
            "error.unkeyed is back; every refusal here has a key of its own"
        );
    }

    /// The refusal travels as a key, so the reader's language is chosen
    /// at render time rather than scraped back out of the English.
    #[test]
    fn a_grammar_refusal_carries_its_key() {
        let error = parse_command("add v1", Locale::EN).expect_err("usage refusal");
        let refusal = error.refusal.expect("the grammar keys its refusals");
        assert_eq!(refusal.key, "error.usage");
        assert_eq!(error.detail, refusal.render(Locale::EN));
    }

    /// A name made of several words is still one name.
    ///
    /// Every shipped language, and driven off the catalogue rather than
    /// a hand-written list, because the words differ per language and
    /// the CLAIM does not: whatever `[species]` shows for a substance,
    /// a learner must be able to type.
    #[test]
    fn a_species_name_of_several_words_resolves() {
        let mut total = 0;
        for locale in Locale::available() {
            if locale.is_english() {
                continue;
            }
            let mut checked = 0;
            for data in species::registry() {
                let Some(name) = locale.lookup(&format!("species.{}", data.name)) else {
                    continue;
                };
                if !name.contains(' ') || material::lookup(name, None).is_some() {
                    continue;
                }
                // Only the names this locale's index actually claims: a
                // word dropped for colliding with English or with
                // another token is a different rule, tested elsewhere.
                if alias_index(locale)
                    .words
                    .get(&name.to_lowercase())
                    .map(String::as_str)
                    != Some(data.key)
                {
                    continue;
                }
                checked += 1;
                let line = format!("add v1 {name} 0.01mol");
                let canonical = canonical_line_in(&line, locale)
                    .unwrap_or_else(|| panic!("{}: {line} was left alone", locale.code()));
                assert_eq!(
                    canonical,
                    format!("add v1 {} 0.01mol", data.key),
                    "{}: {name}",
                    locale.code()
                );
            }
            total += checked;
        }
        // Across the languages, not within one. German compounds —
        // `Natriumchlorid` is a single token — so it contributes NOTHING
        // to this gate and a per-language minimum failed on it, which is
        // the gate accusing a language of a hole it cannot have. What has
        // to stay true is that SOME shipped language still exercises the
        // phrase path; the day none does, this is measuring nothing and
        // should say so.
        assert!(
            total > 5,
            "only {total} multi-word names across every shipped language — \
             the catalogues moved and this gate is measuring almost nothing"
        );
    }

    /// And the phrase wins over its own first word.
    ///
    /// `eau de chaux` is the limewater test. Taken one token at a time it
    /// is water, then two words nobody claimed — which is what the bench
    /// answered before: `unknown gas test 'water'`.
    #[test]
    fn a_phrase_outranks_the_word_it_starts_with() {
        let fr = Locale::parse("fr");
        if fr.is_english() {
            return;
        }
        let canonical = canonical_line_in("test v1 eau de chaux", fr);
        assert_eq!(canonical.as_deref(), Some("test v1 limewater"));
    }

    /// A usage line names the verb the learner typed, not `add`.
    ///
    /// Found in a browser, not here: typing `ajouter v1` at a French
    /// prompt answered `usage: add <vessel> <species> …`. The command
    /// was right and the answer named a word French never asks for.
    ///
    /// It used to assert the line STARTS WITH `usage: {alias}`, which
    /// stopped being true the moment the framing word was translated
    /// too — German now opens `Aufruf:`. What has to hold is that the
    /// learner's verb is in the line and the canonical one is not.
    #[test]
    fn a_usage_line_names_the_verb_the_learner_typed() {
        for locale in Locale::available() {
            if locale.is_english() {
                continue;
            }
            let Some(alias) = first_verb_alias("add", locale) else {
                continue;
            };
            let error = parse_command(&format!("{alias} v1"), locale)
                .expect_err("an `add` with no species is a usage refusal");
            assert!(
                error.detail.contains(&alias),
                "{}: the learner's verb is not in it: {}",
                locale.code(),
                error.detail
            );
            assert!(
                !error.detail.contains("usage: add "),
                "{}: still names the canonical verb: {}",
                locale.code(),
                error.detail
            );
        }
    }

    /// English is untouched: its canonical verb IS the word it shows.
    #[test]
    fn an_english_usage_line_is_unchanged() {
        let error = parse_command("add v1", Locale::EN).expect_err("usage refusal");
        assert!(error.detail.starts_with("usage: add "), "{}", error.detail);
    }

    /// A canonical line for every verb an alias table may name — the
    /// inventory's own example where there is one, and a written line for
    /// the synonyms the inventory deliberately does not list twice.
    fn example_for(verb: &str) -> String {
        if let Some((_, example)) = VERBS.iter().find(|(name, _)| *name == verb) {
            return (*example).to_string();
        }
        match verb {
            "look" | "observe" | "waft" | "zoom" => format!("{verb} v1"),
            "mix" => "mix v1 0.5 v2 0.5 into v3".to_string(),
            "distill" => "distill v1 v2 0.5".to_string(),
            "electrolyze" => "electrolyze v1 0.5A 30min".to_string(),
            "voltmeter" => "voltmeter v1 v2".to_string(),
            "pour" => "pour v1 v2".to_string(),
            other => panic!("no example line for '{other}'"),
        }
    }

    /// The property the whole layer rests on: an English line means the
    /// same thing in every language, byte for byte.
    ///
    /// Every shipped lesson, the corpus, the operator log and the replay
    /// cache are English lines. If a translation could rewrite one of
    /// them, a German learner would replay a different script from an
    /// English one — so the rewrite refuses to touch a word this grammar
    /// already spends, and this walks the inventory to prove it.
    #[test]
    fn a_canonical_line_is_never_rewritten() {
        for locale in Locale::available() {
            for (_, example) in VERBS {
                assert_eq!(
                    canonical_line_in(example, locale),
                    None,
                    "{} rewrote the canonical line '{example}'",
                    locale.code()
                );
            }
        }
    }

    /// Every alias parses to the operator its canonical verb does, and
    /// reports the canonical line back.
    #[test]
    fn every_german_verb_alias_means_its_canonical_verb() {
        let de = de();
        let rows = de.section("script-verb");
        assert!(!rows.is_empty(), "the German catalogue lists no verbs");
        for (verb, list) in rows {
            let example = example_for(verb);
            let expected = parse_op(&example).expect("the example parses");
            let mut used = 0;
            for alias in split_aliases(list) {
                let mut words: Vec<&str> = example.split_whitespace().collect();
                words[0] = alias;
                let line = words.join(" ");
                let command = parse_command(&line, de)
                    .unwrap_or_else(|e| panic!("'{line}' did not parse: {e}"));
                assert_eq!(command.operator, expected, "'{line}' is not '{example}'");
                assert_eq!(command.canonical, example, "'{line}' logged the wrong line");
                used += 1;
            }
            assert!(used > 0, "[script-verb] {verb} lists no usable alias");
        }
    }

    /// An instrument, a gas test, a flame and a glassware kind, each named
    /// in German after a German verb.
    #[test]
    fn german_reaches_past_the_verb() {
        let de = de();
        for (typed, canonical) in [
            ("messen v1 waage", "measure v1 balance"),
            ("messen v1 ph-wert", "measure v1 ph"),
            ("prüfen v1 kalkwasser", "test v1 limewater"),
            ("erhitzen v1 10kJ auf kerze", "heat v1 10kJ on candle"),
            ("neu reagenzglas", "new tube"),
        ] {
            let command =
                parse_command(typed, de).unwrap_or_else(|e| panic!("'{typed}' did not parse: {e}"));
            assert_eq!(command.canonical, canonical, "'{typed}'");
            assert_eq!(
                command.operator,
                parse_op(canonical).expect("the canonical line parses"),
                "'{typed}' is not '{canonical}'"
            );
        }
    }

    /// A species by its German name, and a material by its German alias.
    /// Both land on the canonical key, so the log is the same script an
    /// English learner would have written.
    #[test]
    fn german_names_resolve_to_the_canonical_key() {
        let de = de();
        let water = parse_command("zugeben v1 Wasser 100mL", de).expect("German water");
        assert_eq!(water.canonical, "add v1 water 100mL");
        assert_eq!(water.operator, parse_op("add v1 water 100mL").unwrap());

        let salt = parse_command("zugeben v1 Natriumchlorid 1g", de).expect("German salt");
        assert_eq!(salt.canonical, "add v1 NaCl 1g");

        let milk = parse_command("zugeben v1 Milch 100mL", de).expect("German milk");
        assert_eq!(milk.canonical, "add v1 whole_milk@1 100mL");
        assert_eq!(milk.operator, parse_op("add v1 whole_milk 100mL").unwrap());
    }

    /// The ambiguity policy, both halves.
    ///
    /// `magnet` and `voltmeter` are spelt the same in German, so the
    /// German spelling never registers — and never has to. A word claimed
    /// by two canonical tokens is dropped rather than guessed at.
    #[test]
    fn english_wins_and_a_word_claimed_twice_is_dropped() {
        let de = de();
        assert_eq!(canonical_line_in("magnet v1 v2", de), None);
        assert_eq!(
            canonical_line_in("magnetisieren v1 v2", de).as_deref(),
            Some("magnet v1 v2")
        );

        let mut index = HashMap::new();
        let mut dropped = HashSet::new();
        claim(
            &mut index,
            &mut dropped,
            "probe",
            "ph",
            |_| false,
            Phrases::No,
            &mut 0,
        );
        claim(
            &mut index,
            &mut dropped,
            "probe",
            "balance",
            |_| false,
            Phrases::No,
            &mut 0,
        );
        assert_eq!(index.get("probe"), None, "a word claimed twice must go");
        claim(
            &mut index,
            &mut dropped,
            "probe",
            "ph",
            |_| false,
            Phrases::No,
            &mut 0,
        );
        assert_eq!(index.get("probe"), None, "and must not come back");
        claim(
            &mut index,
            &mut dropped,
            "waage",
            "balance",
            |_| true,
            Phrases::No,
            &mut 0,
        );
        assert_eq!(index.get("waage"), None, "English wins");
    }

    /// A first word nobody knows is refused in the learner's language,
    /// naming the verbs rather than an English help screen.
    #[test]
    fn the_unknown_verb_refusal_speaks_german() {
        let error = parse_command("blubbern v1 wasser", de()).unwrap_err();
        assert!(
            error.detail.contains("unbekannter Befehl 'blubbern'"),
            "{}",
            error.detail
        );
        assert!(
            error.detail.contains("zugeben (add)"),
            "the German refusal must name the German verbs: {}",
            error.detail
        );
        // English is untouched.
        assert_eq!(
            parse_command("blubbern v1 wasser", Locale::EN)
                .unwrap_err()
                .detail,
            "unknown command 'blubbern' (try 'help')"
        );
    }

    /// An English line still parses for a German learner: the rewrite is
    /// tried first, and the raw line still gets its turn.
    #[test]
    fn english_still_works_in_a_german_session() {
        let de = de();
        for (_, example) in VERBS {
            let command = parse_command(example, de)
                .unwrap_or_else(|e| panic!("'{example}' did not parse in German: {e}"));
            assert_eq!(command.canonical, *example);
            assert_eq!(command.operator, parse_op(example).unwrap());
        }
    }

    /// Every hint a UI may offer is a line the parser takes, and it means
    /// exactly the example it was made from.
    ///
    /// A command bar that suggests `zugeben v1 Wasser 100mL` and then
    /// refuses it would be worse than one that suggested nothing, so the
    /// round trip is gated rather than trusted.
    #[test]
    fn every_hint_is_a_line_the_parser_takes() {
        let de = de();
        let mut localised = 0;
        for (_, example) in VERBS {
            let Some(hint) = example_in(example, de) else {
                continue;
            };
            localised += 1;
            assert_eq!(
                canonical_line_in(&hint, de).as_deref(),
                Some(*example),
                "the hint '{hint}' does not mean '{example}'"
            );
            let command =
                parse_command(&hint, de).unwrap_or_else(|e| panic!("'{hint}' was refused: {e}"));
            assert_eq!(command.canonical, *example);
        }
        assert!(
            localised > 20,
            "only {localised} of the inventory's examples have a German form"
        );
    }

    /// The tables the alias layer reads the English out of must be the
    /// English the parser actually accepts.
    #[test]
    fn the_english_tables_are_what_the_parser_takes() {
        for (word, instrument) in INSTRUMENT_WORDS {
            match parse_op(&format!("measure v1 {word}")) {
                Ok(Some(Operator::Measure {
                    instrument: got, ..
                })) => {
                    assert_eq!(got, *instrument, "measure v1 {word}");
                }
                other => panic!("measure v1 {word}: {other:?}"),
            }
        }
        for word in GAS_TEST_WORDS {
            parse_op(&format!("test v1 {word}")).unwrap_or_else(|e| panic!("test v1 {word}: {e}"));
        }
        for word in HEAT_SOURCE_WORDS {
            parse_op(&format!("heat v1 1kJ on {word}"))
                .unwrap_or_else(|e| panic!("heat v1 1kJ on {word}: {e}"));
        }
    }
}

#[cfg(test)]
mod grammar_inventory {
    use super::super::*;

    /// Every inventory row's example must parse to an operator, and its
    /// first word must be the row's verb — the inventory cannot claim a
    /// grammar the parser does not have.
    #[test]
    fn every_verb_example_parses() {
        for (verb, example) in VERBS {
            assert_eq!(
                example.split_whitespace().next(),
                Some(*verb),
                "inventory row '{verb}' must exemplify its own verb"
            );
            match parse_op(example) {
                Ok(Some(_)) => {}
                other => panic!("VERBS example '{example}' did not parse: {other:?}"),
            }
        }
    }

    /// Glassware kinds parse into the vessel label, and an unknown kind
    /// is refused with the list.
    #[test]
    fn vessel_kinds_parse_and_unknowns_refuse() {
        match parse_op("new tube") {
            Ok(Some(Operator::NewVessel { kind: Some(k) })) => assert_eq!(k, "tube"),
            other => panic!("new tube: {other:?}"),
        }
        let err = parse_op("new saucepan").unwrap_err();
        assert!(err.contains("beaker"), "refusal lists kinds: {err}");
    }

    #[test]
    fn adjustable_flask_dimensions_are_canonical_and_bounded() {
        let line = "new flask_18_30_45";
        let command = parse_command(line, Locale::EN).unwrap();
        let replay = parse_legacy_command(&command.canonical, Locale::EN).unwrap();
        assert_eq!(command.canonical, line);
        assert_eq!(replay, command);
        assert_eq!(
            command.operator,
            Some(Operator::NewVessel {
                kind: Some("flask_18_30_45".into()),
            })
        );
        for bad in [
            "11_30_45",
            "43_30_45",
            "18_09_45",
            "18_46_45",
            "18_30_09",
            "18_30_61",
            "018_30_45",
            "+18_30_45",
            "18_30",
            "18_30_45_",
            "18_30_45_250_125",
            "18_30_45_500",
            "18_30_45_500_050",
            "18_30_45_0500_200",
            "18_30_45_500_200_1",
            "18_30_45 extra",
        ] {
            assert!(parse_op(&format!("new flask_{bad}")).is_err(), "{bad}");
        }
    }

    /// The inventory is unique and non-trivial.
    #[test]
    fn the_inventory_is_well_formed() {
        let mut seen = std::collections::HashSet::new();
        for (verb, _) in VERBS {
            assert!(seen.insert(verb), "duplicate inventory verb '{verb}'");
        }
        assert!(
            VERBS.len() >= 25,
            "the inventory lost verbs: {}",
            VERBS.len()
        );
    }

    #[test]
    fn a_share_reads_as_a_fraction_or_as_a_percentage() {
        let fraction = |line: &str| match parse_op(line) {
            Ok(Some(Operator::Decant { fraction, .. })) => fraction,
            other => panic!("not a decant: {other:?}"),
        };
        assert_eq!(fraction("decant v1 v2 50%"), fraction("decant v1 v2 0.5"));
        assert_eq!(fraction("pour v1 v2 25%"), 0.25);
        assert!(parse_op("decant v1 v2 half%").is_err());
    }

    #[test]
    fn typed_errors_distinguish_identity_reaction_and_grammar_gaps() {
        assert_eq!(
            parse_op_typed("add v1 dragon-slime 1g").unwrap_err().kind,
            ParseErrorKind::UnknownSpecies
        );
        assert_eq!(
            parse_op_typed("react v1 transmutation").unwrap_err().kind,
            ParseErrorKind::UnknownReaction
        );
        assert_eq!(
            parse_op_typed("heat v1 eventually").unwrap_err().kind,
            ParseErrorKind::InvalidSyntax
        );
        assert!(matches!(
            parse_op_typed("add v1 water 10mL"),
            Ok(Some(Operator::Add { .. }))
        ));
    }
}
