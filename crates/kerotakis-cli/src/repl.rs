//! Interactive REPL loop, language/locale switching, and Session execution.

use super::*;

/// The language tags a `lang` directive may name, for the refusal that
/// says so. Read from the engine's own registry rather than written out,
/// so a language added to `Locale::available` is offered here the same
/// day.
pub(super) fn shipped_languages() -> String {
    kerotakis_core::Locale::available()
        .iter()
        .map(|locale| locale.code())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What language the lines being fed to the bench are typed in.
///
/// `--lang de` on the command line, else `KERO_LANG`, else English.
/// Anything unknown is English rather than an error: someone whose shell
/// is set to a language nobody has translated should get the bench they
/// had, not a refusal where the bench used to be.
///
/// The REPL and `run` share it, and sharing it is the point: a learner
/// who can type `zugeben v1 Wasser 100mL` at the prompt could not put
/// the same line in a file, because `run` hard-coded English. Nothing
/// about the default moves — every shipped `.lab`, the corpus and the
/// replay cache are canonical English, and stay so under any `--lang`,
/// because a line the English grammar already parses is never rewritten.
pub(super) fn typing_language() -> kerotakis_core::Locale {
    let args: Vec<String> = std::env::args().collect();
    let flag = args
        .iter()
        .position(|a| a == "--lang")
        .and_then(|i| args.get(i + 1).cloned())
        .or_else(|| {
            args.iter()
                .find_map(|a| a.strip_prefix("--lang=").map(str::to_string))
        })
        .or_else(|| std::env::var("KERO_LANG").ok());
    flag.map_or(kerotakis_core::Locale::EN, |tag| {
        kerotakis_core::Locale::parse(&tag)
    })
}

pub(super) fn repl() {
    println!("kerotakis 0.0.1 — the bench is ready. 'help' lists commands.");
    let mut session = Session {
        bench: Bench::new(),
        output_sequence: Default::default(),
        register: Register::default(),
        json: false,
        stack: build_stack(),
        paths: Default::default(),
        quests: Vec::new(),
        quest_states: Default::default(),
        aliases: Default::default(),
        masks: Vec::new(),
        cover_masks: Vec::new(),
        sealed_vessels: Default::default(),
        locale: typing_language(),
        script_locale: typing_language(),
        interactive: true,
    };
    let stdin = std::io::stdin();
    loop {
        print!("kero> ");
        std::io::stdout().flush().ok();
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let line = line.trim();
        if line == "quit" || line == "exit" {
            break;
        }
        // KID-17: a help text that names two thirds of the grammar teaches
        // that the other third does not exist. `magnet`, `smell`, `test`,
        // `chromatograph` and `react` were all landed, all working, and all
        // absent from every surface a reader has — the children's corpus in
        // KIDS.md lost four experiments to verbs that were already there.
        // The invariant is held by a test: every verb in `script::VERBS`
        // appears here.
        if line == "help" {
            println!(
                "put things in    add <v> <name> <amount><mol|g|mL> [@ <T>C] · stock <name> <amount>\n\
                 energy           wall <empty-v> auto|<capacity>J/K · heat/cool <v> <E><J|kJ> · ignite <v> · irradiate <v> <nm> <W/m2>\n\
                 time and mixing  wait <t><s|min|h> · stir <v> [<rpm> <s>] · grind <v> <name> <um>\n\
                 gas boundary     seal <v> <vol> · stopper <v> · plug <v> [cotton] · collect_gas <from> <to>\n\
                 \x20                pour_gas <from> <to> <frac> · regulate <v> <bar> <vol> · sweep <v> <bar> · open <v>\n\
                 move things      decant/filter/drain <from> <to> · dilute <v> <vol> · evaporate <v> <frac>\n\
                 \x20                extract <from> <to> <solvent> <amount> [stages <n>]\n\
                 \x20                distil <from> <to> <frac|energy> [stages <n>] · magnet <from> <to>\n\
                 \x20                centrifuge <v> <g> <s> · transport <v..> from <in> to <out> steps <n>\n\
                 \x20                skim <v> · wipe <from> <to> [frac] · dip <v> <water> · burn_spoon <v>\n\
                 look and measure look <v> · smell <v> · taste <v> · feel <v> · measure <v> <thermometer|balance|ph|…>\n\
                 \x20                test <v> <splint|limewater|…> · chromatograph <v> · particles [v]\n\
                 electrochemistry cell <v> <v> · electrolyse <v> <A> <t>   (each half-cell wants its metal)\n\
                 analysis         titrate <v> <name> [<c>M] <step><mL|L> until <ph <t>|pe <op> <v>|colour persists|colour disappears>\n\
                 named reactions  react <v> <esterification|saponification|alcohol-oxidation|respiration>\n\
                 the bench        new [beaker|flask|wide_flask|tube|cylinder|crucible] · discard <v> · remove <v>\n\
                 \x20                inspect [v]\n\
                 \x20                register <lv1|lv2|lv3> · lang <en|de> · explain [v] · quest · quit\n\
                 what is here     species (pure substances) · materials (household bottles) · find <word>\n\
                 your own words   kero repl --lang de · kero run --lang de FILE.lab · `lang de` as a\n\
                 \x20                file's first line · zugeben/erhitzen/messen — the bench logs the English"
            );
            continue;
        }
        if line == "species" {
            for s in species::REGISTRY {
                println!("  {:<10} {} ({})", s.key, s.name, s.formula);
            }
            println!(
                "  — {} species. `find <word>` searches these and the named materials.",
                species::REGISTRY.len()
            );
            continue;
        }
        // BRD-002: the cabinet is searchable. `species` lists several
        // hundred rows and no materials at all, which is a catalogue a
        // learner can scroll past rather than one they can use.
        if let Some(query) = line.strip_prefix("find ") {
            print_cabinet_search(query, &session.bench);
            continue;
        }
        if line == "find" {
            println!("  usage: find <word> — searches species keys, names, formulas and material aliases");
            continue;
        }
        if line == "materials" {
            print_materials();
            continue;
        }
        if let Err(e) = session.exec_line(line) {
            println!("  ! {e}");
        }
    }
}

impl Session {
    pub(super) fn exec_line(&mut self, line: &str) -> Result<(), String> {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            return Ok(());
        }
        let words: Vec<&str> = trimmed.split_whitespace().collect();
        match words[0] {
            "register" => {
                self.register = match words.get(1).and_then(|w| Register::parse(w)) {
                    Some(r) => r,
                    None => {
                        return Err(format!(
                            "unknown level {:?} — use lv1 (what you see), lv2 (equations), lv3 (full detail)",
                            words.get(1)
                        ))
                    }
                };
                Ok(())
            }
            // A German-authored lesson declares itself, the way it
            // declares its register. Without this a `.lab` written in
            // German is only runnable by someone who remembers to pass
            // `--lang de` on the command line, which makes the file's
            // language a property of how it was invoked rather than of
            // the file — and a lesson that is shared is invoked by
            // someone else. It belongs on the first line; it is accepted
            // wherever `register` is, because there is no reason for two
            // rules.
            //
            // What the DIRECTIVE changes is the PARSER and nothing else.
            // The bench still echoes, logs, saves and exports canonical
            // English, so a lesson with `lang de` at the top produces the
            // same transcript as its English twin — which is what lets a
            // German-authored lesson be shared with an English reader.
            // Typed at the prompt it means one thing more, because there
            // the person typing is the person reading: see the handler.
            "lang" => {
                let Some(tag) = words.get(1) else {
                    return Err(format!(
                        "lang: name a language — the bench ships {}",
                        shipped_languages()
                    ));
                };
                let locale = kerotakis_core::Locale::parse(tag);
                // `Locale::parse` answers English for anything it does not
                // ship, which is the right answer for an environment
                // variable someone else set and the wrong one for a line
                // an author wrote on purpose: silently parsing a lesson
                // written in a language we do not have as English fails
                // later, somewhere else, with a message about a verb.
                let primary = tag
                    .split(['-', '_'])
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if locale.code() != primary {
                    return Err(format!(
                        "unknown language {tag:?} — the bench ships {}",
                        shipped_languages()
                    ));
                }
                self.script_locale = locale;
                // `lang` in a FILE describes the file; `lang` at the
                // PROMPT describes the person. A shipped German-authored
                // lesson must still read back the same to an English
                // reader, so the directive moves the parser only — while
                // a learner who types it at the prompt is saying what
                // language they read in, and gets it.
                if self.interactive {
                    self.locale = locale;
                }
                Ok(())
            }
            "explain" => {
                let target = words
                    .get(1)
                    .map(|w| parse_vessel(w))
                    .transpose()?
                    .unwrap_or(VesselId(0));
                let paths = explanation_paths(
                    &self.bench,
                    target,
                    &mut self.paths,
                    optional_explanation_engine,
                )?;
                let text = explain_text(&self.bench, paths, target, self.locale)?;
                if self.json {
                    println!(
                        "{}",
                        self.mask_json(json_explain(self.bench.log.len(), target, &text))
                    );
                } else {
                    // Provenance prose names species too; sealed unknowns
                    // keep their mask on in `explain` like everywhere else.
                    print!("{}", self.mask_for(target, &text));
                }
                Ok(())
            }
            "particles" | "zoom" => {
                // The submicroscopic vertex of Johnstone's triangle. The
                // ratios are solved, not drawn — which is the whole reason
                // this is worth showing rather than illustrating.
                let target = words.get(1).map(|w| parse_vessel(w)).transpose()?;
                let vessels: Vec<&Vessel> = self
                    .bench
                    .vessels
                    .iter()
                    .filter(|v| target.is_none() || target == Some(v.id))
                    .collect();
                for v in vessels {
                    if self.json {
                        println!(
                            "{}",
                            self.mask_json(json_particles(self.bench.log.len(), v))
                        );
                    } else {
                        // The caption under the drawing went through
                        // the catalogue in `particles.rs`; the HEADER
                        // above it was a bare `println!`, so a German
                        // session read a German drawing under an English
                        // title.
                        println!(
                            "  {}",
                            self.locale.fill(
                                "repl.particles-header",
                                "{vessel} — what the particles are doing:",
                                &[("vessel", &v.id.to_string())],
                            )
                        );
                        // The census names ions the vessel line never
                        // shows; a sealed unknown's `Na+` row is the
                        // answer in a different font, so it wears the
                        // mask like every other rendered line.
                        print!(
                            "{}",
                            self.mask_for(
                                v.id,
                                &kerotakis_core::particles::census(v, 30)
                                    .render(self.register, self.locale)
                            )
                        );
                    }
                }
                Ok(())
            }
            "inspect" => {
                let target = words.get(1).map(|w| parse_vessel(w)).transpose()?;
                let vessels: Vec<&Vessel> = self
                    .bench
                    .vessels
                    .iter()
                    .filter(|v| target.is_none() || target == Some(v.id))
                    .collect();
                if self.json {
                    // The --json stream is the API contract: every line is a
                    // JSON object, inspect included.
                    println!(
                        "{}",
                        self.mask_json(json_inspect(self.bench.log.len(), &vessels))
                    );
                } else {
                    for v in vessels {
                        self.print_vessel(v);
                    }
                }
                Ok(())
            }
            "quest" => self.quest_command(&words[1..]),
            _ => {
                // Sealed unknowns: the learner types the alias; the parser
                // gets the truth. Whole-word substitution only.
                let mut used_alias = false;
                let unmasked = if self.aliases.is_empty() {
                    trimmed.to_string()
                } else {
                    trimmed
                        .split_whitespace()
                        .map(|w| match self.aliases.get(w) {
                            Some(real) => {
                                used_alias = true;
                                real.as_str()
                            }
                            None => w,
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                };
                let command = kerotakis_core::script::parse_command(&unmasked, self.script_locale)
                    .map_err(|e| e.detail)?;
                match command.operator {
                    Some(op) => {
                        // Sealing keys on the alias being typed, not on the
                        // species: `add v2 NaCl` from the learner's own
                        // shelf must not put v2 behind the covers just
                        // because NaCl is also this quest's secret.
                        if used_alias {
                            if let Operator::Add { vessel, .. } = &op {
                                self.sealed_vessels.insert(*vessel);
                            }
                        }
                        self.run_op(op)
                    }
                    None => Ok(()),
                }
            }
        }
    }

    /// Re-mask a rendered line for sealed unknowns: each masked species'
    /// key and display name both become the alias. Display-layer only.
    pub(super) fn mask(&self, line: &str) -> String {
        Self::apply_masks(&self.masks, line)
    }

    /// The mask plus the covers — for lines about a vessel the unknown
    /// has touched, where an ion row is the answer in a different font.
    pub(super) fn mask_covered(&self, line: &str) -> String {
        Self::apply_masks(&self.cover_masks, &Self::apply_masks(&self.masks, line))
    }

    /// The right mask for a line about one specific vessel.
    pub(super) fn mask_for(&self, vessel: VesselId, line: &str) -> String {
        if self.sealed_vessels.contains(&vessel) {
            self.mask_covered(line)
        } else {
            self.mask(line)
        }
    }

    /// The `--json` stream with sealed unknowns masked, and a declaration
    /// of what the placeholders mean.
    ///
    /// This was a KNOWN LIMIT rather than an oversight, and the reasoning
    /// against fixing it was sound as far as it went: hosts key rendering,
    /// colours and spectra off species ids, so rewriting those ids is a
    /// change hosts have to be told about. The conclusion — leave the true
    /// keys in — did not follow. The mask is the whole point of a sealed
    /// unknown, and a guarantee that holds in the REPL and not on the wire
    /// is not a guarantee; it is a guarantee plus a way around it, and
    /// `--json` is the easier of the two to read.
    ///
    /// So the ids *are* rewritten, and the change is additive in the way
    /// that matters: a `sealed` object on every line declares which
    /// vessels the unknown has touched and which ids in this line are
    /// placeholders rather than species. A host that ignores it sees ids
    /// it cannot look up and renders them as the unknowns they are, which
    /// is the correct behaviour; a host that reads it can say so
    /// deliberately. Neither is shown the answer.
    ///
    /// The rule is the text layer's rule, applied to a tree instead of a
    /// line: the unknown's own alias masks everywhere, because that
    /// species *is* the sealed sample wherever it turns up; the `covers`
    /// (its dissociation ions, which have no alias to type) join in only
    /// once some vessel is sealed, because chloride from a bottle of acid
    /// the learner poured themselves is not the sample's and must not be
    /// dressed as it. Object keys are masked as well as values — a
    /// speciation map keyed by species id would otherwise carry the answer
    /// in its keys.
    pub(super) fn mask_json(&self, mut value: serde_json::Value) -> serde_json::Value {
        if let Some(map) = value.as_object_mut() {
            let sequence = self.output_sequence.get();
            map.insert("output_sequence".into(), sequence.into());
            self.output_sequence.set(sequence + 1);
        }
        if self.masks.is_empty() {
            return value;
        }
        const NONE: &[(String, String)] = &[];
        let covers: &[(String, String)] = if self.sealed_vessels.is_empty() {
            NONE
        } else {
            &self.cover_masks
        };
        let mut masked = Self::mask_json_value(&self.masks, covers, value);
        if let Some(map) = masked.as_object_mut() {
            map.insert("sealed".into(), self.sealed_declaration());
        }
        masked
    }

    pub(super) fn mask_json_value(
        masks: &[(String, String)],
        covers: &[(String, String)],
        value: serde_json::Value,
    ) -> serde_json::Value {
        let mask = |text: &str| Self::apply_masks(covers, &Self::apply_masks(masks, text));
        match value {
            serde_json::Value::String(text) => serde_json::Value::String(mask(&text)),
            serde_json::Value::Array(items) => serde_json::Value::Array(
                items
                    .into_iter()
                    .map(|item| Self::mask_json_value(masks, covers, item))
                    .collect(),
            ),
            serde_json::Value::Object(map) => serde_json::Value::Object(
                map.into_iter()
                    .map(|(key, item)| (mask(&key), Self::mask_json_value(masks, covers, item)))
                    .collect(),
            ),
            other => other,
        }
    }

    /// What the placeholders in this line mean — the additive field.
    ///
    /// Deliberately not the mapping. Telling a host that `sample A` is
    /// really sodium chloride would be the leak with an extra step; what
    /// it is told is which ids are placeholders and which vessels the
    /// unknown has reached, which is everything it needs to render
    /// honestly and nothing it needs to give the game away.
    pub(super) fn sealed_declaration(&self) -> serde_json::Value {
        let mut vessels: Vec<usize> = self.sealed_vessels.iter().map(|v| v.0).collect();
        vessels.sort_unstable();
        let mut placeholders: Vec<&str> = self
            .masks
            .iter()
            .chain(self.cover_masks.iter())
            .map(|(_, alias)| alias.as_str())
            .collect();
        placeholders.sort_unstable();
        placeholders.dedup();
        serde_json::json!({ "vessels": vessels, "placeholders": placeholders })
    }

    pub(super) fn apply_masks(masks: &[(String, String)], line: &str) -> String {
        let mut out = line.to_string();
        for (real, alias) in masks {
            out = out.replace(real, alias);
            // Every spelling the registry knows for this species: the
            // level-1 census names ions by formula lookup, so the mask
            // matches by key OR formula and covers name and formula both.
            for d in kerotakis_core::species::registry()
                .iter()
                .filter(|d| d.key == real.as_str() || d.formula == real.as_str())
            {
                out = out.replace(d.name, alias);
                out = out.replace(d.formula, alias);
            }
        }
        out
    }

    /// One string a mask table must cover, as (real, alias). Tables stay
    /// longest-real-first so a compound's full name is rewritten before
    /// any of its fragments can shadow it.
    pub(super) fn add_mask(table: &mut Vec<(String, String)>, real: &str, alias: &str) {
        if table.iter().any(|(r, _)| r == real) {
            return;
        }
        table.push((real.to_string(), alias.to_string()));
        table.sort_by_key(|entry| std::cmp::Reverse(entry.0.len()));
    }

    pub(super) fn quest_command(&mut self, words: &[&str]) -> Result<(), String> {
        use kerotakis_codex::quest;
        if self.quests.is_empty() {
            if let Ok(specs) = quest::load_dir(std::path::Path::new("quests")) {
                self.quests = specs;
            }
        }
        match words.first().copied() {
            Some("list") | None => {
                if self.quests.is_empty() {
                    println!("  no quests found (looked in ./quests)");
                }
                for spec in &self.quests {
                    let state = self.quest_states.get(&spec.id);
                    let mark = match state {
                        Some(st) if st.complete => "done",
                        Some(_) => "active",
                        None => "     ",
                    };
                    println!(
                        "  {:6} {} — {}",
                        mark,
                        spec.id,
                        spec.title.at(self.register.level())
                    );
                }
                Ok(())
            }
            Some("start") => {
                let id = words.get(1).ok_or("usage: quest start <id>")?;
                let spec = self
                    .quests
                    .iter()
                    .find(|s| s.id == *id)
                    .ok_or_else(|| format!("no quest '{id}' — `quest list`"))?
                    .clone();
                self.quest_states.entry(spec.id.clone()).or_default();
                for (alias, real) in &spec.unknowns {
                    self.aliases.insert(alias.clone(), real.clone());
                    Self::add_mask(&mut self.masks, real, alias);
                }
                for (alias, keys) in &spec.covers {
                    for key in keys {
                        Self::add_mask(&mut self.cover_masks, key, alias);
                    }
                }
                println!("  quest started: {}", spec.title.at(self.register.level()));
                println!("  {}", spec.goal.at(self.register.level()));
                if !spec.unknowns.is_empty() {
                    let names: Vec<&str> = spec.unknowns.keys().map(String::as_str).collect();
                    println!(
                        "  sealed on your shelf: {} — add them like any reagent;                          name one with `quest answer <alias> <species>`",
                        names.join(", ")
                    );
                }
                Ok(())
            }
            Some("status") => {
                for spec in &self.quests {
                    let Some(state) = self.quest_states.get(&spec.id) else {
                        continue;
                    };
                    let done = spec
                        .claims
                        .iter()
                        .filter(|c| state.satisfied.contains(&c.id))
                        .count();
                    println!(
                        "  {} — {}/{} claims{}",
                        spec.id,
                        done,
                        spec.claims.len(),
                        if state.complete { " — COMPLETE" } else { "" }
                    );
                    for claim in &spec.claims {
                        let mark = if state.satisfied.contains(&claim.id) {
                            "✓"
                        } else {
                            "·"
                        };
                        println!("    {mark} {}", claim.title.at(self.register.level()));
                    }
                }
                Ok(())
            }
            Some("answer") => {
                let alias = words
                    .get(1)
                    .ok_or("usage: quest answer <alias> <species>")?;
                let guess = words
                    .get(2)
                    .ok_or("usage: quest answer <alias> <species>")?;
                match quest::answer(&self.quests, &mut self.quest_states, alias, guess) {
                    Ok(outputs) => {
                        self.print_quest_outputs(&outputs);
                        Ok(())
                    }
                    Err(msg) => {
                        println!("  {msg}");
                        Ok(())
                    }
                }
            }
            Some(other) => Err(format!(
                "unknown quest command '{other}' (list, start, status, answer)"
            )),
        }
    }

    pub(super) fn print_quest_outputs(&self, outputs: &[kerotakis_codex::quest::QuestOutput]) {
        use kerotakis_codex::quest::QuestOutput as Q;
        for o in outputs {
            match o {
                Q::Nudge { say, .. } => {
                    println!("  ❯ {}", self.mask(say.at(self.register.level())))
                }
                // Said, not enforced: the mistake is the lesson.
                Q::ConstraintViolated { say, .. } => {
                    println!("  ⚠ {}", self.mask(say.at(self.register.level())))
                }
                Q::ClaimSatisfied { title, .. } => {
                    println!("  ✓ {}", self.mask(title.at(self.register.level())))
                }
                Q::Completed { title, .. } => println!(
                    "  ★ quest complete: {}",
                    self.mask(title.at(self.register.level()))
                ),
            }
        }
    }

    pub(super) fn run_op(&mut self, op: Operator) -> Result<(), String> {
        let events = self
            .bench
            .step_with(
                op.clone(),
                &mut self.stack,
                &kerotakis_safety::ReactiveGroupScreen,
            )
            // I18N: `kero --lang de` refuses in German too. The refusal is
            // the one line a learner reads most often and it was the last
            // English one left in a German REPL.
            .map_err(|e| e.localize(self.locale))?;
        // The sealed set follows the matter: `exec_line` seals the vessel
        // an alias was added to, and every transfer out of a sealed
        // vessel seals the destination. Chemistry is untouched — this
        // only decides which lines the covers apply to.
        for event in &events {
            if let kerotakis_core::ops::Event::Transferred { from, to, .. } = event {
                if self.sealed_vessels.contains(from) {
                    self.sealed_vessels.insert(*to);
                }
            }
        }
        if self.json {
            println!(
                "{}",
                self.mask_json(json_step(
                    self.bench.log.len() - 1,
                    &op,
                    &events,
                    &self.bench.vessels
                ))
            );
        } else {
            // The ledger records everything; a person is shown what they
            // could notice, once each. Event lines are not scoped to one
            // vessel, so the covers join the mask as soon as any vessel
            // is sealed — conservative on purpose.
            let masker = if self.sealed_vessels.is_empty() {
                Self::mask
            } else {
                Self::mask_covered
            };
            // I18N: the reader's language, not the build's. `render_events`
            // is the English-only wrapper — calling it here was why a German
            // session read its own step back in English, and why it read
            // `+5.5343` where German writes `+5,5343`: the decimal separator
            // rides on the same locale, through `Locale::number`.
            for line in render_events_in(&events, self.register, self.locale) {
                println!("  {}", masker(self, &line));
            }
            // GUI-092: the equation the beaker actually ran, derived from
            // the solved speciation. Silent at lv1 and silent wherever no
            // solver characterised the solution.
            for line in kerotakis_core::render_ionic_for(
                &events,
                &self.bench.vessels,
                self.register,
                // The equation itself is chemical notation and is the same
                // in every language; the LABEL ("net ionic", "spectator
                // ions") is prose and was pinned to English here.
                self.locale,
            ) {
                println!("  {}", self.mask(&line));
            }
        }
        if !self.quest_states.is_empty() {
            let outputs = kerotakis_codex::quest::observe(
                &self.quests,
                &mut self.quest_states,
                &events,
                &self.bench,
            );
            self.print_quest_outputs(&outputs);
        }
        Ok(())
    }

    pub(super) fn print_vessel(&self, v: &Vessel) {
        // Through the mask: `inspect` on a sealed unknown was the one
        // window that printed the vessel's truth unmasked, which made
        // the identification quest a reading exercise.
        // I18N: same defect as `run_op` — the host held the reader's
        // language and handed the English-only wrapper the register alone.
        for line in render_vessel_in(v, self.register, self.locale) {
            println!("  {}", self.mask_for(v.id, &line));
        }
    }
}
