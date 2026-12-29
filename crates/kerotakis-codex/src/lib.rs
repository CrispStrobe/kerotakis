//! # kerotakis-codex
//!
//! The curated part: curriculum reactions with the concepts that explain
//! them, written at every register, each carrying its provenance.
//!
//! The codex is TOML because a chemistry editor has to be able to write it
//! without a build step. Its schema is deliberately small — an entry is a
//! *setup script*, the observations it claims, the words for each register,
//! and where the claim comes from.
//!
//! The point of the format is the check it enables. Because a setup is a
//! `.lab` script, `lint` can **replay every entry through the real
//! solvers** and confirm the claimed observations actually occur. A codex
//! entry that stops being true fails the build. Nothing else in this
//! project would catch a curation error; this does.

pub mod curiosity;
pub mod mechanism;
pub mod prose;
pub mod quest;
pub mod semantic;

mod audit;
mod event_match;

pub use audit::*;
pub use event_match::{event_matches, KNOWN_EVENT_KINDS};

use kerotakis_core::Register;
use serde::{Deserialize, Serialize};

/// Authored learning progress for catalogue discovery.
///
/// This is about the prerequisite structure and reasoning demanded by the
/// entry. Curriculum ages and handling hazards are deliberately unrelated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LearningProgress {
    Starter,
    Intermediate,
    Advanced,
}

/// One curated reaction.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// Stable slug, used by lessons and the concept graph.
    pub id: String,
    /// Required and authored: omission is a schema error, never a default.
    pub progress: LearningProgress,
    /// A **balanced chemical equation**, and nothing else.
    ///
    /// If this is present it is a claim, and the lint enforces it: the
    /// string must parse as an equation and must conserve both atoms and
    /// charge. Anything that is not an equation — a mass calculation, a
    /// phrase like "CH₃COOH / CH₃COO⁻ buffer", a description of an
    /// experiment where nothing reacts — belongs in `summary`.
    ///
    /// Splitting these apart was forced by evidence: with one field doing
    /// both jobs, 27 of 66 entries held prose here, and a checker cannot
    /// tell a deliberate summary from an equation someone got wrong. Now
    /// the schema says which is which, so silence is no longer ambiguous.
    #[serde(default)]
    pub equation: Option<String>,
    /// A plain-language or arithmetic characterisation, for entries whose
    /// point is not a reaction: a yield calculation, a null result, a
    /// measurement, a physical change. Never parsed, never checked.
    #[serde(default)]
    pub summary: Option<String>,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary_de: Option<String>,
    /// Concepts this reaction teaches; the difficulty ladder is built from
    /// these edges.
    #[serde(default)]
    pub concepts: Vec<String>,
    /// Concepts a learner needs first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Topics from the curriculum spine this entry covers. Our own
    /// `concepts` are the words we teach in; these are the anchors into
    /// somebody else's published taxonomy, which is what lets us measure
    /// coverage honestly rather than declaring ourselves complete.
    #[serde(default)]
    pub spine: Vec<String>,
    /// Where this sits in a curriculum. Several may apply: the same
    /// reaction is met at different depths in different systems, and the
    /// same system meets it more than once.
    #[serde(default)]
    pub curriculum: Vec<Placement>,
    /// Apparatus the experiment needs, by registry-independent name
    /// ("beaker", "burette", "crucible", "bunsen"). Drives what a UI puts
    /// on the bench and what a real teacher would have to fetch.
    #[serde(default)]
    pub apparatus: Vec<String>,
    /// Calculations a learner is expected to perform here
    /// ("moles-from-mass", "concentration", "titration-stoichiometry",
    /// "percentage-yield", "enthalpy-change").
    #[serde(default)]
    pub calculations: Vec<String>,
    /// Models a learner is expected to reason with ("particle-model",
    /// "ionic-bonding", "collision-theory", "equilibrium", "orbital").
    /// The same reaction is explained by different models at different
    /// levels, which is what makes a level more than a change of wording.
    #[serde(default)]
    pub models: Vec<String>,
    pub setup: Setup,
    pub expect: Expect,
    pub registers: Registers,
    pub provenance: Provenance,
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

/// One curriculum's placement of an entry.
///
/// Kept deliberately loose: a `system` string, a `stage` as that system
/// writes it, and an approximate age band so entries can be compared
/// across systems that number their years differently. The citation is
/// required — a placement claim is a claim about someone's document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Placement {
    /// e.g. "england-national-curriculum", "australian-curriculum-v9",
    /// "bayern-lehrplanplus", "openstax-chemistry-2e".
    pub system: String,
    /// The stage as that system names it: "KS3", "Year 10", "Jgst. 9",
    /// "Chapter 4.2".
    pub stage: String,
    /// Approximate age band, for cross-system comparison.
    #[serde(default)]
    pub ages: Option<Range>,
    /// Where the placement was read from, and under what licence.
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Setup {
    /// A `.lab` script: the same grammar the CLI and the browser run.
    pub script: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Expect {
    /// Events that must occur, as `kind` or `kind:species`, e.g.
    /// `precipitated:AgCl`, `gas_evolved:CO2`, `hazard_warning`.
    #[serde(default)]
    pub events: Vec<String>,
    /// Events that must *not* occur — the guard against a lesson quietly
    /// starting to lie in the other direction.
    #[serde(default)]
    pub absent: Vec<String>,
    /// A question put to the learner *before* the chemistry runs, with the
    /// answer the engine will give. Predict-observe-explain is the
    /// best-evidenced sequence in science education, and it only works if
    /// the prediction is committed before the reveal.
    #[serde(default)]
    pub predict: Option<Prediction>,
    /// Optional numeric checks on the final state of a vessel.
    #[serde(default)]
    pub ph: Option<Range>,
    #[serde(default)]
    pub temperature_c: Option<Range>,
    /// Relationships that must hold between states produced by the replay.
    /// Unlike `events`, these prove the advertised scientific relationship.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assertions: Vec<semantic::Assertion>,
}

/// A prediction the learner commits to before running the experiment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prediction {
    pub question: String,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_de: Option<String>,
    /// Plausible answers to choose between; exactly one is right, and the
    /// wrong ones should be the mistakes learners actually make, not
    /// strawmen.
    pub options: Vec<String>,
    /// Positional twin of `options`. Same length or ignored: the answer
    /// is an index into `options` and each diagnosis attaches by index,
    /// so a shorter array would mark the wrong answer correct.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options_de: Option<Vec<String>>,
    /// Index into `options`.
    pub answer: usize,
    /// Why the tempting wrong answer is tempting — the misconception this
    /// question exists to surface. A single note covering the whole
    /// question; `diagnosis` is the finer-grained form.
    #[serde(default)]
    pub misconception: Option<String>,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misconception_de: Option<String>,
    /// What each individual wrong answer reveals, and what to do about it.
    ///
    /// One blanket note per question is not enough to *teach* with. A
    /// learner who picks option 2 has a specific idea in their head, and it
    /// is rarely the same idea as the one that leads to option 3 — the
    /// evidence on conceptual change is that instruction works by eliciting
    /// the learner's own model and confronting it, which cannot be done
    /// with a single averaged explanation.
    ///
    /// These are cheap to source honestly: misconception *prevalence
    /// findings* are research facts rather than copyrightable expression,
    /// so the finding is cited and the option is written by us. That is
    /// also the better path, because a distractor has to match what this
    /// engine actually computes rather than what a textbook rounds to.
    #[serde(default)]
    pub diagnosis: Vec<Diagnosis>,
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

/// The same chemistry at each level of detail, keyed by level number
/// (`lv1`, `lv2`, `lv3`, …). A map rather than named fields so that adding
/// granularity later is a data change, not a schema change. Never
/// generated by a language model: written by a person, checked against the
/// solvers.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Registers(pub std::collections::BTreeMap<String, String>);

impl Registers {
    pub fn get(&self, level: u8) -> Option<&str> {
        self.0.get(&format!("lv{level}")).map(String::as_str)
    }

    /// Split a register key into its level and optional locale:
    /// `lv2` -> (`lv2`, None), `lv2_de` -> (`lv2`, Some("de")).
    ///
    /// German prose sits beside the English in the same map, following the
    /// `_de` sibling convention the rest of the catalogue uses, because it
    /// degrades one string at a time: a level nobody has translated yet
    /// falls back to English on its own, rather than the entry needing a
    /// complete German twin before any of it can ship.
    pub fn split_locale(key: &str) -> (&str, Option<&str>) {
        match key.rsplit_once('_') {
            Some((base, loc))
                if !base.is_empty()
                    && !loc.is_empty()
                    && loc.chars().all(|c| c.is_ascii_lowercase()) =>
            {
                (base, Some(loc))
            }
            _ => (key, None),
        }
    }

    /// The prose for a level in the reader's language, falling back to the
    /// English when that level has no translation yet.
    pub fn get_in(&self, level: u8, locale: &str) -> Option<&str> {
        self.0
            .get(&format!("lv{level}_{locale}"))
            .or_else(|| self.0.get(&format!("lv{level}")))
            .map(String::as_str)
    }

    /// Levels present, ascending.
    pub fn levels(&self) -> Vec<u8> {
        let mut out: Vec<u8> = self
            .0
            .keys()
            .filter_map(|k| k.trim_start_matches("lv").parse().ok())
            .collect();
        out.sort_unstable();
        out
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Provenance {
    /// Where the chemistry claim comes from.
    pub source: String,
    /// Licence of that source, where it is a dataset rather than common
    /// textbook knowledge.
    #[serde(default)]
    pub licence: Option<String>,
    /// What computed the numbers, if any were computed.
    #[serde(default)]
    pub computed_by: Option<String>,
}

/// One topic from the curriculum spine.
///
/// The spine is not ours: it is the openeduhub / WirLernenOnline topic
/// taxonomy, published **CC0**, extracted by
/// `tools/extract-oeh-topics.py`. Using someone else's vocabulary is the
/// point — it says what a German chemistry curriculum actually contains,
/// rather than what we happened to think of, and it turns "extend the
/// codex" from a guess into a checklist.
///
/// It carries no year mapping. Placing a topic in a school year is a
/// separate claim, made per curriculum on the entry itself.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Concept {
    pub id: String,
    pub label_de: String,
    #[serde(default)]
    pub definition_de: Option<String>,
    #[serde(default)]
    pub broader: Option<String>,
    /// The concept's id in the source vocabulary.
    pub oeh: String,
    pub source: String,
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

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Vocabulary {
    #[serde(default, rename = "concept")]
    pub concepts: Vec<Concept>,
}

impl Vocabulary {
    pub fn parse(text: &str) -> Result<Vocabulary, CodexError> {
        Ok(toml::from_str(text)?)
    }

    pub fn get(&self, id: &str) -> Option<&Concept> {
        self.concepts.iter().find(|c| c.id == id)
    }

    /// Spine topics no entry claims yet — the work list.
    pub fn gaps<'a>(&'a self, codex: &Codex) -> Vec<&'a Concept> {
        let claimed: Vec<&str> = codex
            .reactions
            .iter()
            .flat_map(|r| r.spine.iter().map(String::as_str))
            .collect();
        self.concepts
            .iter()
            .filter(|c| !claimed.contains(&c.id.as_str()))
            .collect()
    }
}

/// A model: the thing that explains, orders and systematises.
///
/// The codex treats models as first-class content rather than as
/// background to reactions, because that is the whole argument — school
/// chemistry overfeeds facts and underteaches the models that make facts
/// predictable. A fact learned inside a model is retained and can be
/// re-derived; a fact learned alone is a card in a deck.
///
/// The field that matters most is `fails_at`. A model without a stated
/// boundary is presented as truth, which is both false and the reason
/// learners are blindsided when the next model arrives. Knowing that the
/// particle model cannot explain *why* sodium and chlorine react — and
/// that this is exactly what the next model is for — is what makes the
/// sequence feel like inquiry rather than an arbitrary series of
/// replacements.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// German. The catalogue translates field by field into `_de`
    /// siblings so an untranslated string falls back to English on its
    /// own, rather than an entry needing a complete German twin before
    /// any of it can ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_de: Option<String>,
    /// What this model lets a learner *predict or order* that they could
    /// not before. Not "what it says" — what it buys.
    pub power: String,
    /// German, as `name_de`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power_de: Option<String>,
    /// Phenomena it accounts for.
    #[serde(default)]
    pub explains: Vec<String>,
    /// German, as `name_de`. Translated as a WHOLE array rather than
    /// element by element: a list rewritten wholesale cannot drift out of
    /// alignment with the English one item at a time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explains_de: Option<Vec<String>>,
    /// Where it stops working, in plain terms. The honest edge.
    pub fails_at: Vec<String>,
    /// German, as `explains_de`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fails_at_de: Option<Vec<String>>,
    /// The model that takes over, and why it is needed.
    #[serde(default)]
    pub superseded_by: Option<String>,
    /// Models a learner needs first.
    #[serde(default)]
    pub requires: Vec<String>,
    /// Where the *engine* stands on this model: which solver embodies it,
    /// so a learner can be shown the boundary rather than told about it.
    #[serde(default)]
    pub embodied_by: Option<String>,
    pub registers: Registers,
    pub provenance: Provenance,
    /// Translations into languages no field here names.
    ///
    /// `name_de` is a field; `name_fr` is not, and without somewhere to
    /// land it would be parsed and then silently discarded. That is not
    /// hypothetical — before these fields existed, EVERY German
    /// translation of a model was discarded exactly this way, which is
    /// why `models.toml` reported full coverage while `name`, `power`,
    /// `explains` and `fails_at` rendered in English.
    #[serde(
        flatten,
        default,
        skip_serializing_if = "std::collections::BTreeMap::is_empty"
    )]
    pub other_locales: std::collections::BTreeMap<String, toml::Value>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Codex {
    #[serde(default, rename = "reaction")]
    pub reactions: Vec<Entry>,
    #[serde(default, rename = "model")]
    pub models: Vec<Model>,
}

#[derive(Debug, thiserror::Error)]
pub enum CodexError {
    #[error("could not parse the codex: {0}")]
    Parse(#[from] toml::de::Error),
    /// A sidecar key names a path the catalogue does not have. Its own
    /// error, not a parse error: the file is valid TOML and the problem is
    /// that the English it translates has moved or gone.
    #[error("translation does not fit the catalogue: {0}")]
    Translation(String),
}

impl Codex {
    pub fn parse(text: &str) -> Result<Codex, CodexError> {
        Ok(toml::from_str(text)?)
    }

    /// Every `*.toml` in a codex directory, with `<dir>/i18n/*.toml`
    /// folded in as translations.
    ///
    /// Here rather than in each caller because the layout is the codex's
    /// business. The CLI and the export snapshot each walked the directory
    /// themselves, and each would have had to learn where translations
    /// live — which is how two loaders drift until one of them quietly
    /// renders English.
    pub fn load_dir(dir: &std::path::Path) -> Result<Codex, CodexError> {
        let mut sidecars: Vec<(String, String)> = Vec::new();
        let i18n = dir.join("i18n");
        if i18n.is_dir() {
            let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&i18n)
                .map_err(|e| CodexError::Translation(format!("{}: {e}", i18n.display())))?
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| p.extension().is_some_and(|x| x == "toml"))
                .collect();
            files.sort();
            for file in files {
                let code = file
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default()
                    .to_string();
                let text = std::fs::read_to_string(&file)
                    .map_err(|e| CodexError::Translation(format!("{}: {e}", file.display())))?;
                sidecars.push((code, text));
            }
        }
        let borrowed: Vec<(&str, &str)> = sidecars
            .iter()
            .map(|(c, t)| (c.as_str(), t.as_str()))
            .collect();

        let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| CodexError::Translation(format!("{}: {e}", dir.display())))?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "toml"))
            .collect();
        files.sort();

        let mut all = Codex::default();
        for file in files {
            let text = std::fs::read_to_string(&file)
                .map_err(|e| CodexError::Translation(format!("{}: {e}", file.display())))?;
            // A sidecar covers the whole catalogue, so a key for another
            // file's entry is not an error HERE — it belongs to a sibling.
            // Only a key matching no entry in ANY file is stale, and that
            // is checked once at the end.
            let mut c = Codex::parse_with_translations_for_file(&text, &borrowed)?;
            all.reactions.append(&mut c.reactions);
            all.models.append(&mut c.models);
        }
        Ok(all)
    }

    /// Parse the English source and fold in per-language sidecars.
    ///
    /// Each sidecar is a flat table of `"<entry-id>.<path>" = "…"`, where
    /// the path names the ENGLISH field being translated. The value is
    /// written back as that field's `_<code>` sibling, which is the shape
    /// the structs and the export already use — so nothing downstream
    /// needs to know translations arrived from a different file.
    ///
    /// One file per language is the point. It is what lets a French
    /// translation and a Japanese one be worked on at the same time
    /// without their authors colliding, and it keeps the English source
    /// from growing a full copy per language.
    ///
    /// A key naming a path that does not exist is an error. That means the
    /// English moved and the translation is describing something that is
    /// no longer there — worse than a missing translation, because it
    /// renders confidently.
    pub fn parse_with_translations(
        text: &str,
        sidecars: &[(&str, &str)],
    ) -> Result<Codex, CodexError> {
        Self::merge(text, sidecars, true)
    }

    /// As `parse_with_translations`, but a key whose entry is not in THIS
    /// file is skipped rather than refused: one sidecar covers the whole
    /// directory, so most of its keys belong to sibling files.
    pub fn parse_with_translations_for_file(
        text: &str,
        sidecars: &[(&str, &str)],
    ) -> Result<Codex, CodexError> {
        Self::merge(text, sidecars, false)
    }

    fn merge(
        text: &str,
        sidecars: &[(&str, &str)],
        strict_entries: bool,
    ) -> Result<Codex, CodexError> {
        let mut doc: toml::Value = toml::from_str(text)?;
        for (code, sidecar) in sidecars {
            let table: toml::Value = toml::from_str(sidecar)?;
            let Some(map) = table.as_table() else {
                continue;
            };
            for (path, value) in map {
                match inject(&mut doc, path, code, value.clone()) {
                    Ok(()) => {}
                    Err(Unfit::NoSuchEntry) if !strict_entries => {}
                    Err(e) => {
                        // The PATH belongs in the message: "no entry with that
                        // id" without saying which id is a worse error
                        // than the String one this replaced.
                        return Err(CodexError::Translation(format!("{code}.toml: {path}: {e}")));
                    }
                }
            }
        }
        Ok(doc.try_into()?)
    }

    /// Structural problems that need no solver: duplicate ids, empty
    /// registers, missing provenance, dangling prerequisites.
    pub fn structural_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        let taught: Vec<&str> = self
            .reactions
            .iter()
            .flat_map(|r| r.concepts.iter().map(String::as_str))
            .collect();
        for r in &self.reactions {
            if seen.contains(&r.id.as_str()) {
                problems.push(format!("{}: duplicate id", r.id));
            }
            seen.push(&r.id);
            match (&r.equation, &r.summary) {
                (None, None) => problems.push(format!(
                    "{}: neither an equation nor a summary — say what happens",
                    r.id
                )),
                (Some(e), _) if e.trim().is_empty() => {
                    problems.push(format!("{}: empty equation", r.id))
                }
                _ => {}
            }
            // `equation` is a claim, so it is enforced: it must parse as
            // chemistry and it must balance. Prose belongs in `summary`,
            // and the schema now lets an entry say so — which means an
            // unparseable equation is an error rather than a shrug.
            if let Some(equation) = &r.equation {
                let clauses = equation_clauses(equation);
                let mut parsed_any = false;
                for clause in &clauses {
                    match kerotakis_core::stoich::parse_equation(clause) {
                        Ok(eq) => {
                            parsed_any = true;
                            let bad = eq.element_imbalance();
                            if !bad.is_empty() {
                                let detail: Vec<String> =
                                    bad.iter().map(|(el, d)| format!("{el} {d:+.0}")).collect();
                                problems.push(format!(
                                    "{}: equation does not balance ({}): {clause}",
                                    r.id,
                                    detail.join(", ")
                                ));
                            } else if eq.charge_imbalance().abs() > 1e-6 {
                                problems.push(format!(
                                    "{}: equation conserves atoms but not charge ({:+.0}): {clause}",
                                    r.id,
                                    eq.charge_imbalance()
                                ));
                            }
                        }
                        Err(_) => continue,
                    }
                }
                if !parsed_any && !equation.trim().is_empty() {
                    problems.push(format!(
                        "{}: `equation` does not parse as chemistry — put prose in `summary` instead: {equation}",
                        r.id
                    ));
                }
            }
            if r.setup.script.trim().is_empty() {
                problems.push(format!("{}: no setup script — nothing to verify", r.id));
            }
            if let Some(p) = &r.expect.predict {
                if p.answer >= p.options.len() {
                    problems.push(format!("{}: prediction answer is out of range", r.id));
                }
                for d in &p.diagnosis {
                    if d.option >= p.options.len() {
                        problems.push(format!(
                            "{}: diagnosis points at option {} of {}",
                            r.id,
                            d.option,
                            p.options.len()
                        ));
                    }
                    if d.option == p.answer {
                        problems.push(format!(
                            "{}: a diagnosis is for a wrong answer; option {} is the right one",
                            r.id, d.option
                        ));
                    }
                }
                let mut seen_options: Vec<usize> = Vec::new();
                for d in &p.diagnosis {
                    if seen_options.contains(&d.option) {
                        problems.push(format!("{}: two diagnoses for option {}", r.id, d.option));
                    }
                    seen_options.push(d.option);
                }
                if p.options.len() < 2 {
                    problems.push(format!(
                        "{}: a prediction with one option is not a prediction",
                        r.id
                    ));
                }
            }
            if r.expect.events.is_empty()
                && r.expect.ph.is_none()
                && r.expect.temperature_c.is_none()
                && r.expect.assertions.is_empty()
            {
                problems.push(format!(
                    "{}: claims nothing checkable; an entry the solvers cannot verify is a story, not chemistry",
                    r.id
                ));
            }
            // Every entry must speak at the three established levels; more
            // are welcome and need no code change.
            for level in [1u8, 2, 3] {
                match r.registers.get(level) {
                    Some(t) if !t.trim().is_empty() => {}
                    _ => problems.push(format!("{}: nothing written at lv{level}", r.id)),
                }
            }
            for key in r.registers.0.keys() {
                let (base, locale) = Registers::split_locale(key);
                if Register::parse(base).is_none() {
                    problems.push(format!(
                        "{}: register key '{key}' is not a level (use lv1, lv2, … or lv1_de)",
                        r.id
                    ));
                } else if locale.is_some() && !r.registers.0.contains_key(base) {
                    // A translation of a level that does not exist would
                    // fall back to English forever, silently.
                    problems.push(format!(
                        "{}: register key '{key}' translates '{base}', which is not written",
                        r.id
                    ));
                }
            }
            // A codex entry that declares `reacted:<id>` has bound its
            // prose to a rate law by name, which is exactly the binding
            // `mechanism` needs. The same staleness that hit the
            // iodine-clock quest reaches here by the same road: re-key a
            // law onto the ion and every register that named the bottle
            // goes quietly wrong. Note the reach honestly — most codex
            // prose is written in common names and `c(...)` notation, and
            // this check cannot see any of that.
            //
            // Only an unambiguous binding is used. An entry expecting two
            // reactions has prose about both, and blaming one of them for
            // the other's species would be a false alarm.
            let mut bound: Option<&str> = None;
            let mut bindings = 0usize;
            for event in &r.expect.events {
                if let Some(id) = mechanism::bound_reaction(event) {
                    bindings += 1;
                    bound = Some(id);
                }
            }
            let bound = if bindings == 1 { bound } else { None };
            for (key, text) in &r.registers.0 {
                for detail in mechanism::problems(bound, text) {
                    problems.push(format!("{}: {key} {detail}", r.id));
                }
            }
            if let Some(summary) = &r.summary {
                for detail in mechanism::problems(bound, summary) {
                    problems.push(format!("{}: summary {detail}", r.id));
                }
            }
            if r.provenance.source.trim().is_empty() {
                problems.push(format!("{}: no provenance", r.id));
            }
            if r.concepts.is_empty() {
                problems.push(format!("{}: teaches no named concept", r.id));
            }
            for p in &r.curriculum {
                if p.source.trim().is_empty() {
                    problems.push(format!(
                        "{}: placement in '{}' cites no source — a placement is a claim about someone's document",
                        r.id, p.system
                    ));
                }
            }
            for need in &r.requires {
                if !taught.contains(&need.as_str()) {
                    problems.push(format!(
                        "{}: requires '{need}', which no entry teaches",
                        r.id
                    ));
                } else if !self.reactions.iter().any(|provider| {
                    provider.concepts.contains(need) && provider.progress <= r.progress
                }) {
                    problems.push(format!(
                        "{}: progress {:?} requires '{need}', but every teaching entry is later",
                        r.id, r.progress
                    ));
                }
            }
        }
        problems.extend(self.model_problems());
        problems
    }

    /// Structural checks on `[[model]]` entries.
    ///
    /// A model entry cannot be replayed through a solver the way a reaction
    /// can — there is no beaker to look into. What *can* be enforced is that
    /// it states the two things a model entry exists to state: what it buys
    /// (`power`) and where it stops (`fails_at`). An entry missing either is
    /// a definition dressed as a model, which is the failure mode this whole
    /// file is against.
    pub fn model_problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let known: Vec<&str> = self.models.iter().map(|m| m.id.as_str()).collect();
        let mut seen: Vec<&str> = Vec::new();
        for m in &self.models {
            if seen.contains(&m.id.as_str()) {
                problems.push(format!("{}: duplicate model id", m.id));
            }
            seen.push(&m.id);
            if m.name.trim().is_empty() {
                problems.push(format!("{}: no name", m.id));
            }
            if m.power.trim().is_empty() {
                problems.push(format!(
                    "{}: states no power — a model that does not say what it lets you predict is a definition, not a model",
                    m.id
                ));
            }
            if m.fails_at.iter().all(|f| f.trim().is_empty()) {
                problems.push(format!(
                    "{}: states no boundary — a model presented without `fails_at` is presented as truth",
                    m.id
                ));
            }
            for level in [1u8, 2, 3] {
                match m.registers.get(level) {
                    Some(t) if !t.trim().is_empty() => {}
                    _ => problems.push(format!("{}: nothing written at lv{level}", m.id)),
                }
            }
            for key in m.registers.0.keys() {
                let (base, locale) = Registers::split_locale(key);
                if Register::parse(base).is_none() {
                    problems.push(format!(
                        "{}: register key '{key}' is not a level (use lv1, lv2, … or lv1_de)",
                        m.id
                    ));
                } else if locale.is_some() && !m.registers.0.contains_key(base) {
                    // A translation of a level that does not exist would
                    // fall back to English forever, silently.
                    problems.push(format!(
                        "{}: register key '{key}' translates '{base}', which is not written",
                        m.id
                    ));
                }
            }
            if m.provenance.source.trim().is_empty() {
                problems.push(format!("{}: no provenance", m.id));
            }
            for need in &m.requires {
                if !known.contains(&need.as_str()) {
                    problems.push(format!(
                        "{}: requires '{need}', which no model entry defines",
                        m.id
                    ));
                }
            }
            if let Some(next) = &m.superseded_by {
                if !known.contains(&next.as_str()) {
                    problems.push(format!(
                        "{}: superseded by '{next}', which no model entry defines",
                        m.id
                    ));
                }
            }
        }
        problems
    }

    /// Model progressions, as chains of `superseded_by`.
    ///
    /// The chain is the pedagogy: each link is a model that failed at
    /// something specific and the model that was built to survive it.
    pub fn model_chains(&self) -> Vec<Vec<&str>> {
        let succeeds: Vec<&str> = self
            .models
            .iter()
            .filter_map(|m| m.superseded_by.as_deref())
            .collect();
        let mut chains = Vec::new();
        for m in self
            .models
            .iter()
            .filter(|m| !succeeds.contains(&m.id.as_str()))
        {
            let mut chain = vec![m.id.as_str()];
            let mut cursor = m;
            while let Some(next) = cursor.superseded_by.as_deref() {
                match self.models.iter().find(|c| c.id == next) {
                    Some(c) if !chain.contains(&next) => {
                        chain.push(next);
                        cursor = c;
                    }
                    _ => break,
                }
            }
            if chain.len() > 1 {
                chains.push(chain);
            }
        }
        chains
    }

    /// Entries placed in a curriculum system, ordered by stage as that
    /// system writes it.
    pub fn by_system(&self, system: &str) -> Vec<(&str, &Entry)> {
        let mut out: Vec<(&str, &Entry)> = self
            .reactions
            .iter()
            .filter_map(|r| {
                r.curriculum
                    .iter()
                    .find(|p| p.system == system)
                    .map(|p| (p.stage.as_str(), r))
            })
            .collect();
        out.sort_by_key(|(stage, _)| stage.to_string());
        out
    }

    /// Coverage: what the codex teaches, grouped so gaps are visible.
    pub fn coverage(&self) -> Coverage {
        let mut c = Coverage::default();
        for r in &self.reactions {
            for x in &r.concepts {
                push_unique(&mut c.concepts, x);
            }
            for x in &r.apparatus {
                push_unique(&mut c.apparatus, x);
            }
            for x in &r.calculations {
                push_unique(&mut c.calculations, x);
            }
            for x in &r.models {
                push_unique(&mut c.models, x);
            }
            for p in &r.curriculum {
                push_unique(&mut c.systems, &p.system);
            }
        }
        c
    }

    /// A teaching order derived from prerequisites, not from school years.
    ///
    /// School years are an artefact of national administration; the
    /// dependency structure of the ideas is not. Topological order over
    /// `requires` gives a sequence that is defensible from the subject
    /// itself, and curriculum placements remain on each entry so a learner
    /// who *does* need to find their syllabus topic still can.
    ///
    /// Entries whose prerequisites are missing come last rather than
    /// vanishing: a broken chain should be visible, not silently dropped.
    pub fn teaching_order(&self) -> Vec<&Entry> {
        let mut placed: Vec<&str> = Vec::new();
        let mut out: Vec<&Entry> = Vec::new();
        let mut pending: Vec<&Entry> = self.reactions.iter().collect();
        loop {
            let (ready, rest): (Vec<&Entry>, Vec<&Entry>) = pending
                .into_iter()
                .partition(|e| e.requires.iter().all(|r| placed.contains(&r.as_str())));
            if ready.is_empty() {
                out.extend(rest);
                return out;
            }
            for e in &ready {
                for c in &e.concepts {
                    if !placed.contains(&c.as_str()) {
                        placed.push(c);
                    }
                }
            }
            out.extend(ready);
            pending = rest;
            if pending.is_empty() {
                return out;
            }
        }
    }

    /// Every concept the codex teaches, with the entries that teach it.
    pub fn concept_index(&self) -> Vec<(String, Vec<String>)> {
        let mut index: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for r in &self.reactions {
            for c in &r.concepts {
                index.entry(c.clone()).or_default().push(r.id.clone());
            }
        }
        index.into_iter().collect()
    }
}

/// The full codex payload for the web app: entries, models, and the
/// concepts graph in a single JSON file. The shape is the serde of
/// the existing structs — Rust is the source of truth.
#[derive(Debug, Serialize, Deserialize)]
pub struct CodexExport {
    pub reactions: Vec<Entry>,
    pub models: Vec<Model>,
    pub concepts: Vec<Concept>,
}

impl CodexExport {
    pub fn build(codex: &Codex, vocabulary: &Vocabulary) -> Self {
        Self {
            reactions: codex.reactions.clone(),
            models: codex.models.clone(),
            concepts: vocabulary.concepts.clone(),
        }
    }
}

/// What the codex covers, for seeing what it does not.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Coverage {
    pub concepts: Vec<String>,
    pub apparatus: Vec<String>,
    pub calculations: Vec<String>,
    pub models: Vec<String>,
    pub systems: Vec<String>,
}

fn push_unique(v: &mut Vec<String>, item: &str) {
    if !v.iter().any(|e| e == item) {
        v.push(item.to_string());
    }
}

#[cfg(test)]
mod tests;
